import CoreImage
import Darwin
import Foundation
import VesperDesktop

struct DesktopFailure: LocalizedError {
    let errorDescription: String?
    init(_ message: String) { errorDescription = message }
}

func takeString(_ pointer: UnsafeMutablePointer<CChar>) -> String {
    defer { vesper_desktop_free_string(pointer) }
    return String(cString: pointer)
}

final class OpenAttempt {
    private let token = vesper_desktop_open_token()!
    private let frameReady: () -> Void

    init(frameReady: @escaping () -> Void) { self.frameReady = frameReady }

    func cancel() { vesper_desktop_cancel(token) }
    deinit { vesper_desktop_free_token(token) }

    /// Open runs off the platform thread. The render worker retains this ticket
    /// until it can no longer call back, including on cancellation and errors.
    func run(_ source: DesktopSource, completion: @escaping (Result<NativePlayback, Error>) -> Void) {
        DispatchQueue.global(qos: .userInitiated).async { [self] in
            // File access can wait for a macOS removable-volume consent dialog.
            // Resolve that permission before starting the decoder's first-frame deadline.
            if source.uri.hasPrefix("/") {
                let fd = Darwin.open(source.uri, O_RDONLY | O_NONBLOCK | O_CLOEXEC)
                guard fd >= 0 else {
                    let error = NSError(domain: NSPOSIXErrorDomain, code: Int(errno))
                    DispatchQueue.main.async { completion(.failure(error)) }
                    return
                }
                Darwin.close(fd)
            }
            let retained = Unmanaged.passRetained(self).toOpaque()
            var error: UnsafeMutablePointer<CChar>?
            let raw = vesper_desktop_open_with_options(token, source.uri, source.optionsJSON, retained, { pointer in
                let ticket = Unmanaged<OpenAttempt>.fromOpaque(pointer!).takeUnretainedValue()
                DispatchQueue.main.async { ticket.frameReady() }
            }, { pointer in
                Unmanaged<OpenAttempt>.fromOpaque(pointer!).release()
            }, &error)
            let result: Result<NativePlayback, Error>
            if let raw = raw {
                result = .success(NativePlayback(raw, owner: self))
            } else {
                result = .failure(DesktopFailure(error.map(takeString) ?? "Could not open media."))
            }
            DispatchQueue.main.async { completion(result) }
        }
    }
}

final class NativePlayback {
    private let raw: OpaquePointer
    private let owner: OpenAttempt
    init(_ raw: OpaquePointer, owner: OpenAttempt) { self.raw = raw; self.owner = owner }

    func cancelRequests() { owner.cancel() }

    deinit {
        // mpv releases the audio device and render worker off the platform thread.
        let handle = raw
        DispatchQueue.global(qos: .userInitiated).async { vesper_desktop_close(handle) }
    }

    func request(_ name: String, _ arguments: [String: Any] = [:]) throws -> [String: Any]? {
        let args = arguments.isEmpty ? "{}" :
            String(decoding: try JSONSerialization.data(withJSONObject: arguments), as: UTF8.self)
        guard let result = vesper_desktop_request(raw, name, args) else { return nil }
        let data = Data(takeString(result).utf8)
        guard let map = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw DesktopFailure("Invalid desktop session response.")
        }
        if let error = map["error"] as? String { throw DesktopFailure(error) }
        return map
    }

    func takeFrame() throws -> DesktopPicture? {
        var rawFrame = DesktopFrame()
        if let error = vesper_desktop_take_frame(raw, &rawFrame) {
            throw DesktopFailure(takeString(error))
        }
        guard let bytes = rawFrame.bytes else { return nil }
        let data = Data(bytesNoCopy: bytes, count: rawFrame.len, deallocator: .custom {
            vesper_desktop_free_pixels($0.assumingMemoryBound(to: UInt8.self), $1)
        })
        let name: CFString
        switch (rawFrame.transfer, rawFrame.primaries) {
        case (0, 0): name = CGColorSpace.sRGB
        case (1, 0): name = CGColorSpace.itur_709_PQ
        case (1, 1): name = CGColorSpace.itur_2100_PQ
        case (1, 2): name = CGColorSpace.displayP3_PQ
        case (2, 0): name = CGColorSpace.itur_709_HLG
        case (2, 1): name = CGColorSpace.itur_2100_HLG
        case (2, 2): name = CGColorSpace.displayP3_HLG
        default: throw DesktopFailure("Unknown desktop frame color space.")
        }
        guard let space = CGColorSpace(name: name) else { throw DesktopFailure("Unavailable input color space.") }
        let hdr = rawFrame.transfer != 0
        let size = CGSize(width: Int(rawFrame.width), height: Int(rawFrame.height))
        let image = CIImage(bitmapData: data, bytesPerRow: Int(rawFrame.width) * (hdr ? 8 : 4),
                            size: size, format: hdr ? .RGBA16 : .RGBA8, colorSpace: space)
        return DesktopPicture(image: image, hdr: hdr)
    }
}

struct DesktopPicture {
    let image: CIImage
    let hdr: Bool
}
