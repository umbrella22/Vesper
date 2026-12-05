import AppKit
import FlutterMacOS
import QuartzCore

typealias WireMap = [String: Any]

func desktopError(_ code: String, _ message: String, category: String = "platform") -> FlutterError {
    FlutterError(code: code, message: message, details: [
        "message": message, "code": code, "category": category, "retriable": false
    ])
}

struct DesktopSource {
    enum Unsupported: Error { case drm, adaptiveHeaders, uri }
    let uri: String
    let label: String
    let optionsJSON: String
    init(_ map: WireMap) throws {
        guard let raw = map["uri"] as? String, !raw.isEmpty, !raw.utf8.contains(0) else {
            throw DesktopFailure("A media path or URL is required.")
        }
        guard map["drmConfiguration"] == nil else { throw Unsupported.drm }
        if let url = URL(string: raw), url.isFileURL {
            guard (url.host ?? "").isEmpty || url.host?.lowercased() == "localhost",
                  !url.path.utf8.contains(0), url.path.hasPrefix("/") else { throw Unsupported.uri }
            uri = url.path
        } else if raw.hasPrefix("/") || ["http", "https"].contains(URL(string: raw)?.scheme?.lowercased() ?? "") {
            uri = raw
        } else {
            throw Unsupported.uri
        }
        label = map["label"] as? String ?? raw
        var options = map.filter { $0.key == "headers" || $0.key == "externalSubtitles" }
        let family = map["protocol"] as? String ?? ""
        if family == "dash" && uri.hasPrefix("/") {
            options["localDash"] = true
        } else if let headers = map["headers"] as? WireMap, !headers.isEmpty, ["hls", "dash", "flv"].contains(family) {
            throw Unsupported.adaptiveHeaders
        }
        optionsJSON = String(decoding: try JSONSerialization.data(withJSONObject: options), as: UTF8.self)
    }
}

final class DesktopPlayer {
    let id = UUID().uuidString
    private var source: DesktopSource?
    private var native: NativePlayback?
    private var trackSwitch: DispatchGroup?
    private var opening: OpenAttempt?
    private var openReply: FlutterResult?
    private var pendingTransport: String?
    private var volume = 1.0
    private var muted = false
    private var timer: Timer?
    private weak var view: DesktopVideoView?
    private var picture: DesktopPicture?
    private var runtime: WireMap = [:] { didSet { syncDisplayActivity() } }
    private var requestedSubtitle: WireMap?
    private var confirmedSubtitle: WireMap?
    private var subtitleSelectionError: WireMap?
    var keepScreenOn: Bool { didSet { syncDisplayActivity() } }
    private var displayActivity: NSObjectProtocol?
    private var viewport: WireMap?
    private var viewportHint: WireMap?
    private var hdr: WireMap = ["state": "unknown"]
    private var revision = 0
    private var loadStartedAt: CFTimeInterval = 0
    private var firstFrame: WireMap?
    private var firstFrameDelivered = false
    private var outputGeneration = 0
    private var closed = false
    private let eventSink: () -> FlutterEventSink?

    init(source: DesktopSource?, keepScreenOn: Bool, eventSink: @escaping () -> FlutterEventSink?) {
        self.source = source
        self.keepScreenOn = keepScreenOn
        self.eventSink = eventSink
    }

    deinit {
        opening?.cancel()
        timer?.invalidate()
        if let displayActivity { ProcessInfo.processInfo.endActivity(displayActivity) }
    }

    private func syncDisplayActivity() {
        let needed = keepScreenOn && runtime["playbackState"] as? String == "playing" && view?.window != nil
        if needed && displayActivity == nil {
            displayActivity = ProcessInfo.processInfo.beginActivity(options: .idleDisplaySleepDisabled, reason: "Video playback")
        } else if !needed, let activity = displayActivity {
            ProcessInfo.processInfo.endActivity(activity)
            displayActivity = nil
        }
    }

    var snapshot: WireMap {
        var map = runtime
        map["title"] = source?.label ?? "Vesper"
        map["sourceLabel"] = source?.label ?? ""
        map["volume"] = volume
        map["muted"] = muted
        map["backendFamily"] = "macosFfi"
        map["capabilities"] = [
            "isExperimental": true, "supportsLocalFiles": true, "supportsRemoteUrls": true,
            "supportsTrackCatalog": true, "supportsAudioTrackSelection": true, "supportsVideoTrackSelection": true,
            "supportsDashStaticVod": runtime["hasDashManifestTracks"] as? Bool ?? false,
            "supportsDashManifestTrackCatalog": runtime["hasDashManifestTracks"] as? Bool ?? false,
            "supportsSubtitleTrackSelection": true, "supportsPlaybackRate": true,
            "supportsSessionVolume": true
        ]
        map["hasVideoSurface"] = view?.window != nil
        map["viewport"] = viewport
        map["viewportHint"] = viewportHint
        map["hdrOutput"] = hdr
        var diagnostics: WireMap = ["playbackEpoch": revision]
        diagnostics["firstFrame"] = firstFrame
        map["playbackDiagnostics"] = diagnostics
        if var selection = map["trackSelection"] as? WireMap {
            if let requestedSubtitle { selection["subtitle"] = requestedSubtitle }
            if let confirmedSubtitle { selection["confirmedSubtitle"] = confirmedSubtitle }
            map["trackSelection"] = selection
        }
        if let error = subtitleSelectionError, var state = map["subtitleState"] as? WireMap {
            state["selectionState"] = "failed"
            state["selectionError"] = error
            map["subtitleState"] = state
        }
        if let image = picture?.image {
            map["videoPresentation"] = ["displayWidth": image.extent.width, "displayHeight": image.extent.height]
        }
        return map
    }

    func publish() {
        guard !closed, let sink = eventSink() else { return }
        sink(["playerId": id, "type": "snapshot", "snapshot": snapshot])
        if let firstFrame, !firstFrameDelivered {
            firstFrameDelivered = true
            sink(["playerId": id, "type": "firstFrame", "observation": firstFrame])
        }
    }

    func setViewport(_ value: WireMap?, hint: WireMap?) {
        viewport = value
        viewportHint = hint
        publish()
    }

    func initialize(_ result: @escaping FlutterResult) {
        guard native == nil, let source else { publish(); result(nil); return }
        open(source, result)
    }

    func open(_ next: DesktopSource, _ result: @escaping FlutterResult) {
        retire()
        source = next
        revision += 1
        loadStartedAt = CACurrentMediaTime()
        firstFrame = nil
        firstFrameDelivered = false
        let epoch = revision
        resetOutput()
        publish()
        let attempt = OpenAttempt { [weak self] in
            guard let self, self.revision == epoch, !self.closed else { return }
            self.receivePicture()
        }
        opening = attempt
        openReply = result
        attempt.run(next) { [weak self, weak attempt] outcome in
            guard let self, !self.closed, self.revision == epoch,
                  let attempt, self.opening === attempt, let reply = self.openReply else { return }
            self.openReply = nil
            self.opening = nil
            do {
                let native = try outcome.get()
                // New libmpv sessions open paused. Apply the controller's audio
                // settings before releasing a queued play request.
                if self.muted { _ = try native.request("setMuted", ["muted": true]) }
                if self.volume != 1 { _ = try native.request("setVolume", ["volume": self.volume]) }
                self.native = native
                self.runtime = try native.request(self.pendingTransport ?? "refreshPlayer") ?? [:]
                self.pendingTransport = nil
                try self.presentLatest()
                self.publish()
                let timer = Timer(timeInterval: 0.15, repeats: true) { [weak self] _ in self?.poll() }
                RunLoop.main.add(timer, forMode: .common)
                self.timer = timer
                reply(nil)
            } catch {
                self.retire()
                self.publish()
                let fileAccess = (error as NSError).domain == NSPOSIXErrorDomain
                reply(desktopError(fileAccess ? "invalidSource" : "backendFailure",
                                   error.localizedDescription, category: fileAccess ? "source" : "platform"))
            }
        }
    }

    private func receivePicture() {
        do { try presentLatest() } catch { fail(error) }
    }

    private func presentLatest() throws {
        guard trackSwitch == nil, let native, view?.window != nil else { return }
        if let frame = try native.takeFrame() {
            let changed = picture?.image.extent != frame.image.extent
            picture = frame
            view?.show(frame)
            if changed { publish() }
        }
    }

    func attach(_ newView: DesktopVideoView) {
        if view !== newView {
            view?.show(nil)
            view = newView
            resetOutput()
        }
        newView.show(picture)
        receivePicture()
        syncDisplayActivity()
        publish()
    }

    func detach(_ oldView: DesktopVideoView) {
        guard view === oldView else { return }
        view = nil
        oldView.show(nil)
        syncDisplayActivity()
        resetOutput()
        publish()
    }

    private func resetOutput() {
        outputGeneration += 1
        hdr = ["state": "unknown", "playerId": id, "sourceRevision": revision, "outputGeneration": outputGeneration]
    }

    func invalidateOutput(_ sender: DesktopVideoView) {
        guard sender === view else { return }
        resetOutput()
        publish()
    }

    func didPresent(_ sender: DesktopVideoView, state: String, display: CGDirectDisplayID, at time: CFTimeInterval) {
        guard sender === view, native != nil, time >= loadStartedAt else { return }
        hdr = ["state": state, "format": "unknown", "displayId": String(display),
               "playerId": id, "sourceRevision": revision, "outputGeneration": outputGeneration,
               "evidence": "metalDrawablePresented"]
        if firstFrame == nil {
            firstFrame = ["playbackEpoch": revision, "kind": "metalDrawablePresented",
                          "elapsedSinceLoadStartMs": Int((time - loadStartedAt) * 1000)]
        }
        publish()
    }

    private func poll() {
        guard trackSwitch == nil, let native else { return }
        do {
            if let updated = try native.request("poll") { runtime = updated; publish() }
            view?.updateDisplay()
        } catch { fail(error) }
    }

    private func fail(_ error: Error) {
        retire()
        resetOutput()
        let detail: WireMap = ["code": "backendFailure", "category": "playback", "retriable": false,
                               "message": error.localizedDescription]
        runtime["lastError"] = detail
        eventSink()?(["playerId": id, "type": "error", "error": detail, "snapshot": snapshot])
    }

    func setVolume(_ value: Double, _ result: @escaping FlutterResult) {
        if afterTrackSwitch(result, { self.setVolume(value, result) }) { return }
        do {
            let applied = try native?.request("setVolume", ["volume": value])
            volume = applied?["volume"] as? Double ?? (value * 100).rounded() / 100
            publish()
            result(nil)
        } catch { result(desktopError("backendFailure", error.localizedDescription)) }
    }

    func setMuted(_ value: Bool, _ result: @escaping FlutterResult) {
        if afterTrackSwitch(result, { self.setMuted(value, result) }) { return }
        do {
            _ = try native?.request("setMuted", ["muted": value])
            muted = value
            publish()
            result(nil)
        } catch { result(desktopError("backendFailure", error.localizedDescription)) }
    }

    func request(_ method: String, _ args: WireMap, _ result: @escaping FlutterResult) {
        if afterTrackSwitch(result, { self.request(method, args, result) }) { return }
        guard let native else {
            if opening != nil && ["play", "pause", "togglePause"].contains(method) {
                pendingTransport = method == "togglePause" ? (pendingTransport == "play" ? "pause" : "play") : method
                result(nil)
            } else if method == "refreshPlayer" { publish(); result(nil) }
            else if method == "sampleTimeline" { result(nil) }
            else { result(desktopError("invalidState", "Open media before issuing this command.")) }
            return
        }
        if method == "setSubtitleTrackSelection", let selection = args["selection"] as? WireMap {
            selectSubtitle(selection, on: native, result)
            return
        }
        if runtime["hasDashManifestTracks"] as? Bool == true &&
            (method == "setVideoTrackSelection" || method == "setAudioTrackSelection") {
            // Opening the selected representation may wait on its CDN. Only the worker owns
            // this native handle until the request completes. AppKit keeps its current frame.
            let group = DispatchGroup()
            let epoch = revision
            trackSwitch = group
            group.enter()
            DispatchQueue.global(qos: .userInitiated).async {
                let outcome = Result { try native.request(method, args) }
                DispatchQueue.main.async {
                    defer { group.leave() }
                    guard self.native === native, !self.closed else { result(self.obsoleteCommand(epoch)); return }
                    self.trackSwitch = nil
                    do {
                        if let update = try outcome.get() { self.runtime = update }
                        try self.presentLatest()
                        self.publish()
                        result(nil)
                    } catch { result(desktopError("backendFailure", error.localizedDescription)) }
                }
            }
            return
        }
        do {
            if let update = try native.request(method, args) {
                if method == "sampleTimeline" {
                    if update["changed"] as? Bool == true {
                        runtime = try native.request("refreshPlayer") ?? runtime
                        publish()
                    } else {
                        // A later view or display event publishes this cached snapshot.
                        runtime["timeline"] = update["timeline"]
                    }
                    result(runtime["timeline"])
                    return
                }
                runtime = update
                if method == "stop" { resetSubtitleSelection() }
                publish()
            }
            result(nil)
        } catch { result(desktopError("backendFailure", error.localizedDescription)) }
    }

    private func selectSubtitle(_ selection: WireMap, on native: NativePlayback, _ result: FlutterResult) {
        let id = selection["trackId"] as? String
        let mode = selection["mode"] as? String
        requestedSubtitle = selection
        do {
            guard let update = try native.request("setSubtitleTrackSelection", ["selection": selection]),
                  let tracks = update["trackSelection"] as? WireMap else {
                throw DesktopFailure("The player did not confirm the subtitle selection.")
            }
            let effective = tracks["effectiveSubtitleTrackId"] as? String
            guard mode == "auto" || (mode == "disabled" && effective == nil) ||
                  (mode == "track" && id != nil && effective == id) else {
                throw DesktopFailure("The player did not select the requested subtitle.")
            }
            runtime = update
            confirmedSubtitle = selection
            subtitleSelectionError = nil
            publish()
            result(nil)
        } catch {
            let tracks = (runtime["trackCatalog"] as? WireMap)?["tracks"] as? [WireMap] ?? []
            let missing = id.map { id in !tracks.contains { $0["kind"] as? String == "subtitle" && $0["id"] as? String == id } } ?? false
            var details: WireMap = ["code": missing ? "subtitle_track_not_found" : "subtitle_selection_mismatch",
                                    "phase": "selection", "message": missing ? "Subtitle track is absent from this source." : error.localizedDescription,
                                    "sourceEpoch": revision, "retriable": false]
            details["trackId"] = id
            subtitleSelectionError = details
            publish()
            result(FlutterError(code: "vesper_subtitle_error", message: details["message"] as? String, details: details))
        }
    }

    private func resetSubtitleSelection() {
        requestedSubtitle = nil
        confirmedSubtitle = nil
        subtitleSelectionError = nil
    }

    private func afterTrackSwitch(_ result: @escaping FlutterResult, _ run: @escaping () -> Void) -> Bool {
        guard let group = trackSwitch else { return false }
        let epoch = revision
        group.notify(queue: .main) {
            if !self.closed, self.revision == epoch { run() } else { result(self.obsoleteCommand(epoch)) }
        }
        return true
    }

    private func obsoleteCommand(_ epoch: Int) -> FlutterError {
        FlutterError(code: "cancelled", message: "The media source changed before the command completed.", details: [
            "code": "cancelled", "category": "playback", "retriable": false,
            "details": ["commandId": epoch, "sourceEpoch": epoch,
                        "commandReason": "source_changed", "obsolete": true]
        ])
    }

    private func retire() {
        opening?.cancel()
        opening = nil
        if let reply = openReply {
            openReply = nil
            reply(obsoleteCommand(revision))
        }
        pendingTransport = nil
        timer?.invalidate()
        timer = nil
        resetSubtitleSelection()
        native?.cancelRequests()
        if let native, trackSwitch == nil { _ = try? native.request("stop") }
        trackSwitch = nil
        native = nil
        runtime = [:]
        picture = nil
        view?.show(nil)
    }

    func dispose() {
        guard !closed else { return }
        closed = true
        retire()
        view = nil
    }
}
