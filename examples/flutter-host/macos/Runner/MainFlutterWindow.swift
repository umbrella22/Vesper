import Cocoa
import FlutterMacOS

private final class MediaDropView: NSView {
  var openFiles: (([String]) -> Void)?
  var dragStateChanged: ((Bool) -> Void)?

  private func hasDropFiles(_ sender: NSDraggingInfo) -> Bool {
    sender.draggingPasteboard.canReadObject(
      forClasses: [NSURL.self],
      options: [.urlReadingFileURLsOnly: true]
    )
  }

  override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation {
    guard hasDropFiles(sender) else { return [] }
    dragStateChanged?(true)
    return .copy
  }

  override func draggingExited(_ sender: NSDraggingInfo?) {
    dragStateChanged?(false)
  }

  override func draggingEnded(_ sender: NSDraggingInfo) {
    dragStateChanged?(false)
  }

  override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
    dragStateChanged?(false)
    let urls = sender.draggingPasteboard.readObjects(
      forClasses: [NSURL.self],
      options: [.urlReadingFileURLsOnly: true]
    ) as? [URL] ?? []
    let files = urls.filter { (try? $0.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile) == true }
    guard !files.isEmpty else { return false }
    openFiles?(files.map(\.absoluteString))
    return true
  }
}

class MainFlutterWindow: NSWindow {
  private var fullscreenObservers: [NSObjectProtocol] = []

  deinit {
    let center = NotificationCenter.default
    for observer in fullscreenObservers {
      center.removeObserver(observer)
    }
  }

  override func awakeFromNib() {
    let controller = FlutterViewController()
    let windowFrame = frame
    let host = NSViewController()
    let drop = MediaDropView(frame: contentView?.bounds ?? windowFrame)
    host.view = drop
    host.addChild(controller)
    controller.view.frame = drop.bounds
    controller.view.autoresizingMask = [.width, .height]
    drop.addSubview(controller.view)
    drop.registerForDraggedTypes([.fileURL])
    contentViewController = host
    setFrame(windowFrame, display: true)
    RegisterGeneratedPlugins(registry: controller)

    let picker = FlutterMethodChannel(
      name: "io.github.umbrella22.vesper.example.flutter_host/media_picker",
      binaryMessenger: controller.engine.binaryMessenger
    )
    drop.openFiles = { urls in picker.invokeMethod("openFiles", arguments: urls) }
    drop.dragStateChanged = { active in picker.invokeMethod("dragStateChanged", arguments: active) }

    let center = NotificationCenter.default
    fullscreenObservers.append(
      center.addObserver(
        forName: NSWindow.willEnterFullScreenNotification,
        object: self,
        queue: .main
      ) { _ in
        picker.invokeMethod("fullscreenChanged", arguments: true)
      }
    )
    fullscreenObservers.append(
      center.addObserver(
        forName: NSWindow.didExitFullScreenNotification,
        object: self,
        queue: .main
      ) { _ in
        picker.invokeMethod("fullscreenChanged", arguments: false)
      }
    )

    picker.setMethodCallHandler { [weak self] call, result in
      switch call.method {
      case "pickVideo":
        guard let self else { result(nil); return }
        let panel = NSOpenPanel()
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        panel.beginSheetModal(for: self) { response in
          guard response == .OK, let url = panel.url else { result(nil); return }
          result(["uri": url.absoluteString, "label": url.lastPathComponent])
        }
      case "readRecent":
        result(UserDefaults.standard.array(forKey: "VesperRecentMedia") ?? [])
      case "saveRecent":
        guard let items = call.arguments as? [[String: Any]] else {
          result(FlutterMethodNotImplemented)
          return
        }
        UserDefaults.standard.set(items, forKey: "VesperRecentMedia")
        result(nil)
      case "revealFile":
        guard let path = call.arguments as? String, FileManager.default.fileExists(atPath: path) else {
          result(
            FlutterError(
              code: "file_missing",
              message: "The downloaded file could not be found.",
              details: nil
            )
          )
          return
        }
        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)])
        result(nil)
      case "startWindowDrag":
        if let self, let event = NSApp.currentEvent {
          self.performDrag(with: event)
        }
        result(nil)
      case "zoomWindow":
        self?.performZoom(nil)
        result(nil)
      case "toggleFullscreen":
        self?.toggleFullScreen(nil)
        result(nil)
      case "isFullscreen":
        result(self?.styleMask.contains(.fullScreen) ?? false)
      default:
        result(FlutterMethodNotImplemented)
      }
    }

    super.awakeFromNib()
    title = "Vesper"
    appearance = NSAppearance(named: .darkAqua)
    backgroundColor = NSColor(srgbRed: 0x14 / 255.0, green: 0x15 / 255.0, blue: 0x14 / 255.0, alpha: 1.0)
    titlebarAppearsTransparent = true
    titleVisibility = .hidden
    styleMask.insert(.fullSizeContentView)
    isMovableByWindowBackground = false
    minSize = NSSize(width: 720, height: 460)
  }
}
