//! A single libmpv software render context feeding the host's WGPU texture.

use std::ffi::{c_int, c_void};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, Thread};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use player_render_wgpu::{
    HdrPrimaries, HdrTransfer, HdrVideoFrame, RgbaVideoFrame, VideoFrameTexture,
};

use super::{MpvClient, MpvLibrary, load_symbol};

// mpv/render.h uses a zero-terminated array of (enum, void*) pairs.
#[repr(C)]
struct Param(c_int, *mut c_void);
const END: Param = Param(0, ptr::null_mut());
const API_TYPE: c_int = 1;
const BLOCK_FOR_TARGET_TIME: c_int = 12;
const SW_SIZE: c_int = 17;
const SW_FORMAT: c_int = 18;
const SW_STRIDE: c_int = 19;
const SW_POINTER: c_int = 20;
const UPDATE_FRAME: u64 = 1;

type Create = unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut Param) -> c_int;
type Notify = unsafe extern "C" fn(*mut c_void);
type SetCallback = unsafe extern "C" fn(*mut c_void, Option<Notify>, *mut c_void);
type Update = unsafe extern "C" fn(*mut c_void) -> u64;
type Render = unsafe extern "C" fn(*mut c_void, *mut Param) -> c_int;
type Free = unsafe extern "C" fn(*mut c_void);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct OutputSize(u32, u32);

impl OutputSize {
    pub(super) fn for_display(width: u32, height: u32) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        // Bound the CPU surface to a 1080p frame, including portrait video.
        let (long, short) = (width.max(height), width.min(height));
        let scale = (1920.0 / f64::from(long))
            .min(1080.0 / f64::from(short))
            .min(1.0);
        Some(Self(
            (f64::from(width) * scale).round().max(1.0) as u32,
            (f64::from(height) * scale).round().max(1.0) as u32,
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RenderTarget {
    pub size: OutputSize,
    pub color: Option<(HdrTransfer, HdrPrimaries)>,
}

struct WindowOutput {
    wakeup: Box<dyn Fn() + Send + Sync>,
    extended: AtomicBool,
}

/// One source's latest window frame. Slow windows replace pending frames instead of queuing them.
#[derive(Clone)]
pub struct MpvWindowVideo {
    shared: Arc<Mutex<RenderState>>,
    output: Arc<WindowOutput>,
}

impl MpvWindowVideo {
    /// Transfers the newest decoded frame and its color metadata to the presenter.
    /// Taking it drains the single slot and allows the next ready notification.
    pub fn take_frame(&self) -> Result<Option<VideoFrameTexture>> {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .latest
            .take()
            .transpose()
    }

    pub fn has_pending_frame(&self) -> bool {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .latest
            .is_some()
    }

    pub fn set_extended_output(&self, active: bool) {
        self.output.extended.store(active, Ordering::Relaxed);
    }

    pub fn replaced_frames(&self) -> u64 {
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replaced
    }
}

struct RenderContext {
    handle: NonNull<c_void>,
    callback: SetCallback,
    update: Update,
    render: Render,
    free: Free,
    library: MpvLibrary,
    // The callback borrows this stable allocation until unregistered in Drop.
    wakeup: Option<Box<Thread>>,
}

// SAFETY: libmpv v2 permits serialized thread migration of software render
// contexts. Only the worker uses this context after initialization.
unsafe impl Send for RenderContext {}

impl RenderContext {
    fn new(client: &MpvClient) -> Result<Self> {
        let library = client.library.clone();
        let symbols = &library._library;
        let create: Create = load_symbol(symbols, "mpv_render_context_create")?;
        let callback = load_symbol(symbols, "mpv_render_context_set_update_callback")?;
        let update = load_symbol(symbols, "mpv_render_context_update")?;
        let render = load_symbol(symbols, "mpv_render_context_render")?;
        let free = load_symbol(symbols, "mpv_render_context_free")?;
        let mut handle = ptr::null_mut();
        let mut params = [Param(API_TYPE, c"sw".as_ptr().cast_mut().cast()), END];
        // SAFETY: the initialized client and input array are live for the call.
        // VideoSession keeps the client alive until the render worker exits.
        let code = unsafe { create(&mut handle, client.ctx, params.as_mut_ptr()) };
        client.check_code("create software render context", code)?;
        Ok(Self {
            handle: NonNull::new(handle).context("libmpv returned a null render context")?,
            callback,
            update,
            render,
            free,
            library,
            wakeup: None,
        })
    }

    fn run(mut self, shared: &Mutex<RenderState>, output: &WindowOutput) {
        let wakeup = self.wakeup.insert(Box::new(thread::current()));
        // SAFETY: wakeup stays allocated until Drop unregisters the callback.
        unsafe {
            (self.callback)(
                self.handle.as_ptr(),
                Some(wake),
                ptr::from_ref(&**wakeup).cast_mut().cast(),
            )
        };
        let mut last_size = None;
        let mut failed = false;
        let mut frame_pending = false;
        loop {
            // unpark coalesces frame notifications and remembers a wake before park.
            thread::park();
            let size = {
                let state = shared.lock().unwrap_or_else(|e| e.into_inner());
                if state.retiring_client.is_some() {
                    break;
                }
                state.size
            };
            if failed {
                continue;
            }
            // SAFETY: only this worker accesses the live render context.
            let flags = unsafe { (self.update)(self.handle.as_ptr()) };
            frame_pending |= flags & UPDATE_FRAME != 0;
            let Some(size) = size else { continue };
            // Retain an early frame notification until the display size arrives.
            // A size notification alone cannot produce the first video frame.
            if !frame_pending && (last_size.is_none() || last_size == Some(size)) {
                continue;
            }
            let frame = self.frame(size);
            frame_pending = false;
            failed = frame.is_err();
            let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
            // At most one pending frame; a slow or occluded window cannot build a backlog.
            let publish = failed || state.size == Some(size);
            let notify = publish && state.latest.is_none();
            if publish && state.latest.replace(frame).is_some() {
                state.replaced = state.replaced.saturating_add(1);
            }
            drop(state);
            if notify {
                (output.wakeup)();
            }
            last_size = Some(size);
        }
    }

    fn frame(&self, target: RenderTarget) -> Result<VideoFrameTexture> {
        let OutputSize(width, height) = target.size;
        // Some fast swscale paths to x2bgr10 quantize to 8 bits internally.
        // The normalized 16-bit WGPU upload retains the original code values.
        let (format, pixel_bytes) = if target.color.is_some() {
            (c"rgba64", 8)
        } else {
            (c"rgb0", 4)
        };
        let mut dimensions = [width as c_int, height as c_int];
        let mut stride = width as usize * pixel_bytes;
        let len = stride * height as usize;
        let mut bytes = vec![0u8; len + pixel_bytes - 1];
        let offset = bytes.as_ptr().align_offset(pixel_bytes);
        // This worker is independent of the playback/UI thread and can wait for the media PTS.
        let mut block: c_int = 1;
        let mut params = [
            Param(SW_SIZE, dimensions.as_mut_ptr().cast()),
            Param(SW_FORMAT, format.as_ptr().cast_mut().cast()),
            Param(SW_STRIDE, ptr::from_mut(&mut stride).cast()),
            Param(SW_POINTER, bytes[offset..].as_mut_ptr().cast()),
            Param(BLOCK_FOR_TARGET_TIME, ptr::from_mut(&mut block).cast()),
            END,
        ];
        // SAFETY: every parameter has the type specified in mpv/render.h and
        // the aligned buffer spans stride * height writable bytes for this call.
        let code = unsafe { (self.render)(self.handle.as_ptr(), params.as_mut_ptr()) };
        ensure!(
            code >= 0,
            "libmpv render failed: {}",
            self.library.error_message(code)
        );
        if offset != 0 {
            bytes.copy_within(offset..offset + len, 0);
        }
        bytes.truncate(len);
        if let Some((transfer, primaries)) = target.color {
            Ok(VideoFrameTexture::Hdr(HdrVideoFrame {
                width,
                height,
                bytes,
                transfer,
                primaries,
            }))
        } else {
            for pixel in bytes.as_chunks_mut::<4>().0 {
                pixel[3] = 255;
            }
            Ok(VideoFrameTexture::Rgba(RgbaVideoFrame {
                width,
                height,
                bytes,
            }))
        }
    }
}

unsafe extern "C" fn wake(data: *mut c_void) {
    // SAFETY: registered only with a live, boxed Thread. No libmpv call or
    // application lock is allowed in this callback.
    unsafe { &*data.cast::<Thread>() }.unpark();
}

impl Drop for RenderContext {
    fn drop(&mut self) {
        // SAFETY: the owning client is alive and the context has a single owner.
        // Unregister before releasing either the callback allocation or the context.
        unsafe {
            (self.callback)(self.handle.as_ptr(), None, ptr::null_mut());
            (self.free)(self.handle.as_ptr());
        }
    }
}

#[derive(Default)]
struct RenderState {
    retiring_client: Option<MpvClient>,
    size: Option<RenderTarget>,
    latest: Option<Result<VideoFrameTexture>>,
    replaced: u64,
}

pub(super) struct VideoSession {
    pub(super) client: MpvClient,
    output: Arc<WindowOutput>,
    shared: Arc<Mutex<RenderState>>,
    worker: Thread,
    retired: mpsc::Receiver<()>,
}

impl VideoSession {
    pub(super) fn new(
        library: MpvLibrary,
        wakeup: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self> {
        let output = Arc::new(WindowOutput {
            wakeup: Box::new(wakeup),
            extended: AtomicBool::new(false),
        });
        let client = MpvClient::new(
            library,
            &[
                ("vo", "libmpv"),
                ("hwdec", "auto-copy"),
                // WGPU scales the stage. Keep libmpv's copy-back conversion within a 120 Hz frame budget.
                ("sws-scaler", "bilinear"),
                ("sws-fast", "yes"),
                // swscale converts YCbCr matrix/range without changing the transfer function.
                // The window shader owns the EOTF, gamut conversion and display tone mapping.
                ("sws-allow-zimg", "no"),
                ("pause", "yes"),
                ("idle", "yes"),
                ("keep-open", "yes"),
                ("config", "no"),
                ("load-scripts", "no"),
                ("network-timeout", "10"),
            ],
        )?;
        let context = RenderContext::new(&client)?;
        let shared = Arc::new(Mutex::new(RenderState::default()));
        let state = Arc::clone(&shared);
        let (done, retired) = mpsc::sync_channel(1);
        let notifications = output.clone();
        let worker = thread::Builder::new()
            .name("libmpv-video".into())
            .spawn(move || {
                // run consumes and frees the render context before terminating
                // its owning client. Native teardown never holds the frame lock.
                context.run(&state, &notifications);
                let client = state
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .retiring_client
                    .take();
                drop(client);
                let _ = done.send(());
            })?;
        Ok(Self {
            client,
            output,
            shared,
            worker: worker.thread().clone(),
            retired,
        })
    }

    pub(super) fn set_target(&self, size: RenderTarget) {
        let mut state = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        if state.size == Some(size) {
            return;
        }
        state.size = Some(size);
        state.latest = None;
        drop(state);
        self.worker.unpark();
    }

    pub(super) fn window(&self) -> MpvWindowVideo {
        MpvWindowVideo {
            shared: self.shared.clone(),
            output: self.output.clone(),
        }
    }

    pub(super) fn extended_output(&self) -> bool {
        self.output.extended.load(Ordering::Relaxed)
    }

    pub(super) fn first_frame_size(&self) -> Result<Option<(u32, u32)>> {
        let mut state = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        match state.latest.as_ref() {
            Some(Ok(VideoFrameTexture::Rgba(f))) => Ok(Some((f.width, f.height))),
            Some(Ok(VideoFrameTexture::Hdr(f))) => Ok(Some((f.width, f.height))),
            Some(Ok(VideoFrameTexture::Yuv420p(_))) => {
                anyhow::bail!("unexpected YUV frame from libmpv")
            }
            Some(Err(_)) => {
                state.latest.take().transpose()?;
                Ok(None)
            }
            None => Ok(None),
        }
    }
}

impl Drop for VideoSession {
    fn drop(&mut self) {
        if let Some(registration) = &self.client.registration {
            registration.close();
        }
        let retired = MpvClient {
            library: self.client.library.clone(),
            ctx: std::mem::replace(&mut self.client.ctx, ptr::null_mut()),
            initialized: std::mem::take(&mut self.client.initialized),
            registration: self.client.registration.take(),
        };
        self.shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retiring_client = Some(retired);
        self.worker.unpark();
        // Give local audio a chance to close before replacement. A slow native
        // output can finish on its worker without holding up the host window.
        if self
            .retired
            .recv_timeout(Duration::from_millis(200))
            .is_err()
        {
            tracing::debug!("libmpv teardown continuing after host close");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OutputSize;

    #[test]
    fn bounds_the_render_target_and_preserves_display_aspect() {
        assert_eq!(OutputSize::for_display(0, 480), None);
        assert_eq!(
            OutputSize::for_display(960, 432),
            Some(OutputSize(960, 432))
        );
        assert_eq!(
            OutputSize::for_display(2160, 3840),
            Some(OutputSize(1080, 1920))
        );
        assert_eq!(
            OutputSize::for_display(u32::MAX, 1),
            Some(OutputSize(1920, 1))
        );
    }
}
