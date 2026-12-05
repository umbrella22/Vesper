import AppKit
import CoreImage
import FlutterMacOS
import Metal
import QuartzCore

/// The geometry channel outlives individual listeners without retaining the view.
final class DesktopEvents: NSObject, FlutterStreamHandler {
    var sink: FlutterEventSink?
    var onListen: (() -> Void)?

    func onListen(withArguments arguments: Any?, eventSink events: @escaping FlutterEventSink) -> FlutterError? {
        sink = events
        onListen?()
        return nil
    }

    func onCancel(withArguments arguments: Any?) -> FlutterError? {
        sink = nil
        return nil
    }
}

private final class VideoDevice {
    static let shared = VideoDevice()
    let device = MTLCreateSystemDefaultDevice()
    let queue: MTLCommandQueue?
    let context: CIContext?
    init() {
        queue = device?.makeCommandQueue()
        context = device.map { CIContext(mtlDevice: $0, options: [.cacheIntermediates: false]) }
    }
}

final class DesktopVideoView: NSView {
    private weak var player: DesktopPlayer?
    private let metal = CAMetalLayer()
    private let geometry = DesktopEvents()
    private let channel: FlutterEventChannel
    private var picture: DesktopPicture?
    private var lastRect: CGRect?
    private var lastBounds: CGSize?
    private var attachedWindowID: ObjectIdentifier?
    private var screenObserver: NSObjectProtocol?
    private var currentDisplay: CGDirectDisplayID?
    private var lastHeadroom: CGFloat = 0
    private var generation = 0
    private var presentedState: String?

    init(player: DesktopPlayer?, id: Int64, messenger: FlutterBinaryMessenger) {
        self.player = player
        channel = FlutterEventChannel(name: "\(desktopChannel)/views/\(id)/geometry", binaryMessenger: messenger)
        super.init(frame: .zero)
        wantsLayer = true
        layer?.backgroundColor = NSColor.black.cgColor
        metal.device = VideoDevice.shared.device
        metal.framebufferOnly = false
        metal.isOpaque = true
        metal.isHidden = true
        metal.actions = ["bounds": NSNull(), "position": NSNull(), "hidden": NSNull(), "contents": NSNull()]
        layer?.addSublayer(metal)
        geometry.onListen = { [weak self] in self?.emitGeometry() }
        channel.setStreamHandler(geometry)
    }

    required init?(coder: NSCoder) { nil }

    deinit {
        channel.setStreamHandler(nil)
        if let screenObserver { NotificationCenter.default.removeObserver(screenObserver) }
    }

    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        // Flutter can reparent the platform view within the same window on each frame.
        let windowID = window.map(ObjectIdentifier.init)
        guard attachedWindowID != windowID else { return }
        attachedWindowID = windowID
        if let screenObserver { NotificationCenter.default.removeObserver(screenObserver) }
        screenObserver = nil
        if let window {
            player?.attach(self)
            screenObserver = NotificationCenter.default.addObserver(
                forName: NSWindow.didChangeScreenNotification, object: window, queue: .main
            ) { [weak self] _ in self?.updateDisplay() }
        } else {
            player?.detach(self)
        }
        updateDisplay()
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        needsLayout = true
        updateDisplay()
    }

    override func layout() {
        super.layout()
        if updateGeometry() { drawPicture() }
    }

    func updateDisplay() {
        let screen = window?.screen
        let display = (screen?.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value
        let headroom = screen?.maximumExtendedDynamicRangeColorComponentValue ?? 1
        if display != currentDisplay || headroom != lastHeadroom {
            currentDisplay = display
            lastHeadroom = headroom
            invalidateObservation()
        } else if presentedState != nil || window?.occlusionState.contains(.visible) != true {
            return
        }
        // A paused view can become drawable after attachment without receiving another frame.
        drawPicture()
    }

    private func invalidateObservation() {
        generation += 1
        presentedState = nil
        player?.invalidateOutput(self)
    }

    func show(_ next: DesktopPicture?) {
        if next == nil || next?.hdr != picture?.hdr || next?.image.extent.size != picture?.image.extent.size {
            invalidateObservation()
        }
        picture = next
        metal.isHidden = next == nil
        _ = updateGeometry()
        drawPicture()
    }

    @discardableResult private func updateGeometry() -> Bool {
        let size = bounds.size
        var rect: CGRect?
        if let extent = picture?.image.extent, size.width > 0, size.height > 0 {
            let scale = min(size.width / extent.width, size.height / extent.height)
            let w = extent.width * scale, h = extent.height * scale
            rect = CGRect(x: (size.width - w) / 2, y: (size.height - h) / 2, width: w, height: h)
        }
        let changed = lastRect != rect || lastBounds != size
        lastRect = rect
        lastBounds = size
        var drawableChanged = false
        if let rect {
            metal.frame = rect
            let scale = window?.backingScaleFactor ?? 1
            let target = CGSize(width: max(1, (rect.width * scale).rounded()),
                                height: max(1, (rect.height * scale).rounded()))
            drawableChanged = metal.drawableSize != target
            metal.contentsScale = scale
            metal.drawableSize = target
        }
        if changed { emitGeometry() }
        return changed || drawableChanged
    }

    private func emitGeometry() {
        guard let r = lastRect, window != nil else { geometry.sink?(nil); return }
        geometry.sink?(["width": bounds.width, "height": bounds.height, "contentRect": [
            "left": r.minX, "top": bounds.height - r.maxY, "width": r.width, "height": r.height
        ]])
    }

    private func metalTrace(_ line: String) { FileHandle.standardError.write(Data((line + "\n").utf8)) }
    private var debugDraws = 0
    private func drawPicture() {
        guard let picture, let screen = window?.screen, let display = currentDisplay,
              lastRect != nil, let context = VideoDevice.shared.context,
              let queue = VideoDevice.shared.queue else { return }
        debugDraws += 1
        let sample = debugDraws == 1 || debugDraws % 90 == 0
        if sample { metalTrace("Metal render attempt=\(debugDraws) generation=\(generation) size=\(metal.drawableSize) hidden=\(metal.isHidden)") }
        let extended = picture.hdr && screen.maximumPotentialExtendedDynamicRangeColorComponentValue > 1
        metal.wantsExtendedDynamicRangeContent = extended
        let format: MTLPixelFormat = extended ? .rgba16Float : .bgra8Unorm
        let name = extended ? CGColorSpace.extendedLinearDisplayP3 : CGColorSpace.sRGB
        guard let colorSpace = CGColorSpace(name: name) else { return }
        if metal.pixelFormat != format { metal.pixelFormat = format }
        metal.colorspace = colorSpace
        guard let drawable = metal.nextDrawable(), let buffer = queue.makeCommandBuffer() else { return }
        if sample {
            metalTrace("Metal drawable acquired id=\(drawable.drawableID)")
            buffer.addCompletedHandler { [weak self] completed in self?.metalTrace("Metal buffer status=\(completed.status.rawValue) error=\(String(describing: completed.error))") }
        }
        var source = picture.image
        if picture.hdr, #available(macOS 15.0, *) {
            source = source.applyingFilter("CIToneMapHeadroom", parameters: [
                "inputTargetHeadroom": max(1, extended ? lastHeadroom : 1)
            ])
        }
        let target = CGRect(origin: .zero, size: metal.drawableSize)
        let scaled = source.transformed(by: CGAffineTransform(scaleX: target.width / source.extent.width,
                                                               y: target.height / source.extent.height))
        context.render(scaled, to: drawable.texture, commandBuffer: buffer, bounds: target, colorSpace: colorSpace)
        let state = extended && lastHeadroom > 1 ? "hdr" : "sdr"
        if presentedState != state {
            let expected = generation
            drawable.addPresentedHandler { [weak self] drawable in
                let time = drawable.presentedTime
                if sample { self?.metalTrace("Metal callback displayTime=\(time) now=\(CACurrentMediaTime())") }
                guard time > 0 else { return }
                DispatchQueue.main.async {
                    guard let self, expected == self.generation, self.presentedState != state,
                          self.window?.screen == screen else { return }
                    self.presentedState = state
                    self.player?.didPresent(self, state: state, display: display, at: time)
                }
            }
        }
        buffer.present(drawable)
        buffer.commit()
    }
}
