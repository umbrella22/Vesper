import FlutterMacOS
import AppKit

let desktopChannel = "io.github.umbrella22.vesper_player"

public final class VesperPlayerMacosPlugin: NSObject, FlutterPlugin, FlutterPlatformViewFactory {
    private var players: [String: DesktopPlayer] = [:]
    private let events = DesktopEvents()
    private let downloads = MacDownloads()
    private let messenger: FlutterBinaryMessenger

    private init(_ messenger: FlutterBinaryMessenger) { self.messenger = messenger }

    public static func register(with registrar: FlutterPluginRegistrar) {
        let plugin = VesperPlayerMacosPlugin(registrar.messenger)
        let methods = FlutterMethodChannel(name: desktopChannel, binaryMessenger: registrar.messenger)
        registrar.addMethodCallDelegate(plugin, channel: methods)
        FlutterEventChannel(name: desktopChannel + "/events", binaryMessenger: registrar.messenger)
            .setStreamHandler(plugin.events)
        FlutterEventChannel(name: desktopChannel + "/download_events", binaryMessenger: registrar.messenger)
            .setStreamHandler(plugin.downloads.events)
        registrar.register(plugin, withId: desktopChannel + "/platform_view")
        plugin.events.onListen = { [weak plugin] in plugin?.players.values.forEach { $0.publish() } }
    }

    public func createArgsCodec() -> (FlutterMessageCodec & NSObjectProtocol)? {
        FlutterStandardMessageCodec.sharedInstance()
    }

    public func create(withViewIdentifier viewId: Int64, arguments args: Any?) -> NSView {
        let id = (args as? WireMap)?["playerId"] as? String ?? ""
        return DesktopVideoView(player: players[id], id: viewId, messenger: messenger)
    }

    public func handle(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
        let args = call.arguments as? WireMap ?? [:]
        if downloads.handles(call.method) {
            downloads.handle(call.method, args, result)
            return
        }
        do {
            if call.method == "createPlayer" {
                let optional = ["sourceNormalizer", "frameProcessor", "nativeFramePipeline",
                                "benchmarkConfiguration", "preloadBudgetPolicy", "trackPreferencePolicy"]
                if let option = optional.first(where: { args[$0] != nil }) {
                    result(unsupported(option))
                    return
                }
                if let policy = args["resiliencePolicy"] as? [String: WireMap],
                   policy.values.contains(where: { section in
                       section.contains { key, value in
                           !(value is NSNull) && !(key == "preset" && value as? String == "defaultPreset")
                       }
                   }) {
                    result(unsupported("resiliencePolicy"))
                    return
                }
                let source = try (args["initialSource"] as? WireMap).map(DesktopSource.init)
                let player = DesktopPlayer(source: source, keepScreenOn: args["keepScreenOnDuringPlayback"] as? Bool ?? true) {
                    [weak self] in self?.events.sink
                }
                players[player.id] = player
                result(["playerId": player.id, "snapshot": player.snapshot])
                return
            }
            if call.method == "disposePlayer" {
                if let id = args["playerId"] as? String { players.removeValue(forKey: id)?.dispose() }
                result(nil)
                return
            }
            if call.method == "getSystemPlaybackPermissionStatus" || call.method == "requestSystemPlaybackPermissions" {
                result("notRequired")
                return
            }
            guard let id = args["playerId"] as? String else {
                result(unsupported(call.method))
                return
            }
            guard let player = players[id] else {
                result(desktopError("invalidState", "The desktop player has been disposed."))
                return
            }
            switch call.method {
            case "initialize": player.initialize(result)
            case "selectSource": player.open(try DesktopSource(args["source"] as? WireMap ?? [:]), result)
            case "play", "pause", "togglePause", "stop", "setPlaybackRate", "seekBy", "seekToRatio",
                 "setVideoTrackSelection", "setAudioTrackSelection", "setSubtitleTrackSelection", "refreshPlayer", "sampleTimeline":
                player.request(call.method, args, result)
            case "setVolume":
                guard let value = args["volume"] as? NSNumber, CFGetTypeID(value) != CFBooleanGetTypeID(),
                      (0.0...1.0).contains(value.doubleValue) else {
                    result(desktopError("invalidArgument", "Expected volume in 0..1."))
                    return
                }
                player.setVolume(value.doubleValue, result)
            case "setMuted":
                guard let value = args["muted"] as? NSNumber, CFGetTypeID(value) == CFBooleanGetTypeID() else {
                    result(desktopError("invalidArgument", "Expected a boolean mute state."))
                    return
                }
                player.setMuted(value.boolValue, result)
            case "updateViewport", "clearViewport":
                player.setViewport(args["viewport"] as? WireMap, hint: args["viewportHint"] as? WireMap)
                result(nil)
            case "isPictureInPictureAvailable":
                result(["isAvailable": false, "error": ["code": "pictureInPictureNotSupported"]])
            case "setPictureInPictureConfiguration":
                let configuration = args["configuration"] as? WireMap
                if configuration?["enabled"] as? Bool == false {
                    result(nil)
                } else {
                    result(unsupported(call.method))
                }
            case "clearSystemPlayback": result(nil)
            case "setKeepScreenOnDuringPlayback":
                player.keepScreenOn = args["enabled"] as? Bool ?? true
                result(nil)
            default: result(unsupported(call.method))
            }
        } catch DesktopSource.Unsupported.drm {
            result(unsupported("DRM"))
        } catch DesktopSource.Unsupported.adaptiveHeaders {
            result(unsupported("Custom HTTP headers for adaptive or live sources"))
        } catch DesktopSource.Unsupported.uri {
            result(desktopError("unsupported", "Select a local file or an HTTP(S) video URL.", category: "capability"))
        } catch { result(desktopError("invalidSource", error.localizedDescription, category: "source")) }
    }

    private func unsupported(_ method: String) -> FlutterError {
        desktopError("unsupported", "\(method) is unavailable on the experimental macOS backend.", category: "capability")
    }
}
