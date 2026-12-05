import Foundation
import FlutterMacOS
import VesperDesktop

private final class DownloadPlanning {
    let token = vesper_desktop_open_token()!
    deinit { vesper_desktop_free_token(token) }
}

private final class DownloadCollection {
    let id = UUID().uuidString
    let raw: OpaquePointer
    var plans: [UUID: DownloadPlanning] = [:]
    var timer: DispatchSourceTimer?

    init(_ path: String, autoStart: Bool) throws {
        var error: UnsafeMutablePointer<CChar>?
        guard let raw = vesper_downloads_open(path, autoStart, &error) else {
            throw DesktopFailure(error.map(takeString) ?? "Could not open the download collection.")
        }
        self.raw = raw
    }

    func stop() {
        timer?.cancel()
        timer = nil
        for plan in plans.values { vesper_desktop_cancel(plan.token) }
        plans.removeAll()
    }

    deinit {
        stop()
        vesper_downloads_close(raw)
    }
}

final class MacDownloads {
    let events = DesktopEvents()
    private let queue = DispatchQueue(label: "vesper.desktop.downloads", qos: .utility)
    private var collections: [String: DownloadCollection] = [:]

    init() {
        events.onListen = { [weak self] in self?.refreshListeners() }
    }

    private func refreshListeners() {
        queue.async {
            for collection in self.collections.values {
                do { _ = try self.refresh(collection, publish: true) }
                catch { self.report(error, collection.id) }
            }
        }
    }

    func handles(_ method: String) -> Bool {
        switch method {
        case "createDownloadManager", "disposeDownloadManager", "refreshDownloadManager",
             "createDownloadTask", "startDownloadTask", "pauseDownloadTask", "resumeDownloadTask", "removeDownloadTask": return true
        default: return false
        }
    }

    func handle(_ method: String, _ args: WireMap, _ reply: @escaping FlutterResult) {
        let finish: FlutterResult = { value in DispatchQueue.main.async { reply(value) } }
        queue.async { [self] in
            do {
                if method == "createDownloadManager" {
                    let config = args["configuration"] as? WireMap ?? [:]
                    guard config["restoreTasksOnStartup"] as? Bool != false,
                          config["resumePartialDownloads"] as? Bool != false,
                          !(args["hasStaleResourceRecovery"] as? Bool ?? false),
                          (config["postDownloadPluginReferences"] as? [Any] ?? []).isEmpty,
                          !(config["rangeChunkBytes"] is NSNumber),
                          (config["minProgressBytes"] as? Int ?? 524288) == 524288,
                          (config["minProgressIntervalMs"] as? Int ?? 250) == 250 else {
                        finish(desktopError("unsupported", "Unsupported desktop download configuration.", category: "capability"))
                        return
                    }
                    let root: URL
                    if let path = config["baseDirectory"] as? String {
                        guard path.hasPrefix("/") else { throw DesktopFailure("Expected an absolute download directory.") }
                        root = URL(fileURLWithPath: path, isDirectory: true)
                    } else {
                        root = try FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
                            .appendingPathComponent(Bundle.main.bundleIdentifier ?? "Vesper")
                            .appendingPathComponent("Downloads")
                    }
                    let collection = try DownloadCollection(root.path, autoStart: config["autoStart"] as? Bool ?? true)
                    let snapshot = try self.refresh(collection, publish: false)
                    self.collections[collection.id] = collection
                    let timer = DispatchSource.makeTimerSource(queue: self.queue)
                    timer.schedule(deadline: .now() + .milliseconds(250), repeating: .milliseconds(250), leeway: .milliseconds(50))
                    timer.setEventHandler { [weak self, weak collection] in
                        guard let self, let collection else { return }
                        do { _ = try self.decode(vesper_downloads_request(collection.raw, "poll", 0), collection.id) }
                        catch { self.report(error, collection.id) }
                    }
                    collection.timer = timer
                    timer.resume()
                    finish(["downloadId": collection.id, "snapshot": snapshot])
                    return
                }
                guard let id = args["downloadId"] as? String, let collection = self.collections[id] else {
                    if method == "disposeDownloadManager" { finish(nil) }
                    else { finish(desktopError("invalidState", "The download manager is closed.")) }
                    return
                }
                switch method {
                case "disposeDownloadManager":
                    collection.stop()
                    self.collections.removeValue(forKey: id)
                    finish(nil)
                case "refreshDownloadManager":
                    _ = try self.refresh(collection, publish: true)
                    finish(nil)
                case "createDownloadTask":
                    let data = try JSONSerialization.data(withJSONObject: args)
                    self.prepare(String(decoding: data, as: UTF8.self), collection: collection, finish: finish)
                default:
                    guard let task = args["taskId"] as? NSNumber, task.int64Value > 0 else { finish(false); return }
                    finish(try self.decode(vesper_downloads_request(collection.raw, method, task.uint64Value), id))
                }
            } catch { finish(desktopError("backendFailure", error.localizedDescription)) }
        }
    }

    private func prepare(_ json: String, collection: DownloadCollection, finish: @escaping FlutterResult) {
        let id = collection.id
        let ticket = UUID()
        let plan = DownloadPlanning()
        collection.plans[ticket] = plan
        DispatchQueue.global(qos: .utility).async {
            var error: UnsafeMutablePointer<CChar>?
            let prepared = vesper_downloads_plan(json, plan.token, &error)
            let message = error.map(takeString)
            self.queue.async {
                guard let active = self.collections[id], active.plans.removeValue(forKey: ticket) != nil else {
                    if let prepared { vesper_downloads_discard_plan(prepared) }
                    finish(desktopError("cancelled", "Download planning was cancelled."))
                    return
                }
                guard let prepared else { finish(desktopError("invalidSource", message ?? "Download planning failed.", category: "source")); return }
                do { finish(try self.decode(vesper_downloads_create(active.raw, prepared), id)) }
                catch { finish(desktopError("backendFailure", error.localizedDescription)) }
            }
        }
    }

    private func refresh(_ collection: DownloadCollection, publish: Bool) throws -> WireMap {
        let snapshot = try decode(vesper_downloads_request(collection.raw, "refreshDownloadManager", 0), collection.id) as? WireMap ?? ["tasks":[]]
        if publish { emit(["type":"initialSnapshot", "snapshot":snapshot], collection.id) }
        return snapshot
    }

    private func decode(_ raw: UnsafeMutablePointer<CChar>?, _ id: String) throws -> Any? {
        guard let raw else { return nil }
        let data = Data(takeString(raw).utf8)
        guard let response = try JSONSerialization.jsonObject(with: data) as? WireMap else { throw DesktopFailure("Invalid download response.") }
        if let error = response["error"] as? String { throw DesktopFailure(error) }
        for event in response["events"] as? [WireMap] ?? [] { emit(event, id) }
        return response["value"]
    }

    private func emit(_ event: WireMap, _ id: String) {
        var message = event
        message["downloadId"] = id
        DispatchQueue.main.async { self.events.sink?(message) }
    }

    private func report(_ error: Error, _ id: String) {
        // A stream error preserves the Dart manager's last usable snapshot.
        let value = desktopError("backendFailure", error.localizedDescription)
        DispatchQueue.main.async { self.events.sink?(value) }
    }
}
