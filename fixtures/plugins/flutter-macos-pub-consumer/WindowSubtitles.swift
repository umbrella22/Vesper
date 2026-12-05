import Cocoa
import FlutterMacOS
import ScreenCaptureKit
import Vision
import Metal

/// Coordinates of the active CAMetalLayer inside an own-window capture, in points from its top left.
private func videoRect(in view: NSView, window: NSWindow) -> CGRect? {
    if String(describing: type(of: view)) == "DesktopVideoView",
       let metal = view.layer?.sublayers?.first(where: { $0 is CAMetalLayer && !$0.isHidden }),
       let layer = view.layer {
        let fromBottom = view.convert(layer.convert(metal.bounds, from: metal), to: nil)
        return CGRect(x: fromBottom.minX, y: window.frame.height - fromBottom.maxY,
                      width: fromBottom.width, height: fromBottom.height)
    }
    for subview in view.subviews {
        if let rect = videoRect(in: subview, window: window) { return rect }
    }
    return nil
}

/// Installed only in the generated consumer. Capture this app's ordinary window,
/// including its native Metal surface, and return the text visible in the video.
func registerSubtitleWindowProbe(_ window: NSWindow, _ messenger: FlutterBinaryMessenger) {
    DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
        let gpu = MTLCreateSystemDefaultDevice()?.name ?? "none"
        let text = "Window visible=\(window.isVisible) occlusion=\(window.occlusionState.rawValue) " +
            "screens=\(NSScreen.screens.count) screen=\(window.screen != nil) " +
            "active=\(NSApp.isActive) gpu=\(gpu) size=\(window.frame.size)\n"
        FileHandle.standardError.write(Data(text.utf8))
    }
    let channel = FlutterMethodChannel(name: "vesper.preview/window", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak window] call, reply in
        guard ["visibleWords", "capturePNG"].contains(call.method) else { reply(FlutterMethodNotImplemented); return }
        guard let window, !window.styleMask.contains(.fullScreen) else {
            reply(FlutterError(code: "window", message: "Expected an ordinary player window.", details: nil))
            return
        }
        guard #available(macOS 14.4, *) else {
            reply(FlutterError(code: "window", message: "Window verification requires macOS 14.4.", details: nil))
            return
        }
        let id = CGWindowID(window.windowNumber)
        Task { @MainActor in
            do {
                let content = try await SCShareableContent.currentProcess
                guard let ownWindow = content.windows.first(where: { $0.windowID == id }) else {
                    reply(FlutterError(code: "window", message: "Test window is unavailable.", details: nil))
                    return
                }
                let config = SCStreamConfiguration()
                config.width = Int(ownWindow.frame.width)
                config.height = Int(ownWindow.frame.height)
                config.captureResolution = .nominal
                config.scalesToFit = true
                config.ignoreShadowsSingleWindow = true
                config.showsCursor = false
                let image = try await SCScreenshotManager.captureImage(
                    contentFilter: SCContentFilter(desktopIndependentWindow: ownWindow), configuration: config
                )
                if call.method == "capturePNG" {
                    reply(NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
                        .map { FlutterStandardTypedData(bytes: $0) })
                    return
                }
                guard let contentView = window.contentView, let rect = videoRect(in: contentView, window: window) else {
                    reply(FlutterError(code: "window", message: "Native video surface is unavailable.", details: nil))
                    return
                }
                let scale = CGFloat(image.width) / ownWindow.frame.width
                let band = CGRect(x: rect.minX * scale, y: (rect.minY + 0.60 * rect.height) * scale,
                                  width: rect.width * scale, height: 0.40 * rect.height * scale)
                guard let caption = image.cropping(to: band.integral) else {
                    reply(FlutterError(code: "window", message: "Subtitle area is outside the window.", details: nil))
                    return
                }
                let request = VNRecognizeTextRequest()
                request.recognitionLevel = .accurate
                request.recognitionLanguages = ["en-US"]
                request.usesLanguageCorrection = false
                try VNImageRequestHandler(cgImage: caption).perform([request])
                reply(request.results?.compactMap { $0.topCandidates(1).first?.string }.joined(separator: " ") ?? "")
            } catch {
                reply(FlutterError(code: "window", message: error.localizedDescription, details: nil))
            }
        }
    }
}
