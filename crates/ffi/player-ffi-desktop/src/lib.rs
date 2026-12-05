//! Experimental native bridge to the same libmpv runtime used by the desktop player.
//! A host owns each session exclusively after its cancellable open completes.
#![warn(clippy::undocumented_unsafe_blocks)]

mod downloads;
mod texture;
mod wire;

use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use anyhow::{Result, bail};
use player_host_desktop::{MpvPlaybackSource, MpvWindowVideo, open_mpv_window_source};
use player_render_wgpu::{HdrPrimaries, HdrTransfer, VideoFrameTexture};
use player_runtime::PlayerRuntime;
use serde_json::{Value, json};

pub struct DesktopOpen(Arc<AtomicBool>);
pub struct DesktopSession {
    runtime: PlayerRuntime,
    video: MpvWindowVideo,
    source: MpvPlaybackSource,
    volume_percent: u8,
    muted: bool,
}

struct Wake {
    context: *mut c_void,
    ready: extern "C" fn(*mut c_void),
    release: extern "C" fn(*mut c_void),
}
// SAFETY: the caller provides thread-safe callbacks and transfers a retained context.
unsafe impl Send for Wake {}
// SAFETY: the immutable callbacks and context support calls from the render worker.
unsafe impl Sync for Wake {}
impl Wake {
    fn notify(&self) {
        (self.ready)(self.context);
    }
}
impl Drop for Wake {
    fn drop(&mut self) {
        (self.release)(self.context);
    }
}

#[repr(C)]
#[derive(Default)]
pub struct DesktopFrame {
    pub bytes: *mut u8,
    pub len: usize,
    pub width: u32,
    pub height: u32,
    pub transfer: u8,
    pub primaries: u8,
}

fn string(value: String) -> *mut c_char {
    CString::new(value.replace('\0', "\u{fffd}"))
        .expect("NULs replaced")
        .into_raw()
}

#[unsafe(no_mangle)]
pub extern "C" fn vesper_desktop_open_token() -> *mut DesktopOpen {
    Box::into_raw(Box::new(DesktopOpen(Arc::new(AtomicBool::new(false)))))
}

/// # Safety
/// The token stays live through the call. Cancellation can run concurrently with open.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_desktop_cancel(token: *const DesktopOpen) {
    // SAFETY: the owner retains the token until open and cancel have returned.
    if let Some(token) = unsafe { token.as_ref() } {
        token.0.store(true, Ordering::Release);
    }
}

/// # Safety
/// Release an open token exactly once after every open/cancel operation finishes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_desktop_free_token(token: *mut DesktopOpen) {
    if !token.is_null() {
        // SAFETY: the caller transfers the allocation from vesper_desktop_open_token.
        drop(unsafe { Box::from_raw(token) });
    }
}

/// # Safety
/// Supply a live token, a UTF-8 C string, writable error output, and a retained
/// thread-safe callback context. Its release callback runs once, including after failed opens.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_desktop_open(
    token: &DesktopOpen,
    source: *const c_char,
    context: *mut c_void,
    ready: extern "C" fn(*mut c_void),
    release: extern "C" fn(*mut c_void),
    error: &mut *mut c_char,
) -> *mut DesktopSession {
    // SAFETY: the caller supplies the same live arguments; the empty JSON object is static.
    unsafe {
        vesper_desktop_open_with_options(
            token,
            source,
            c"{}".as_ptr(),
            context,
            ready,
            release,
            error,
        )
    }
}

/// Opens a source with its own media headers and external subtitle declarations.
///
/// # Safety
/// Same ownership contract as vesper_desktop_open. Both source and options are
/// borrowed UTF-8 C strings through this call. Options is a JSON object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_desktop_open_with_options(
    token: &DesktopOpen,
    source: *const c_char,
    options: *const c_char,
    context: *mut c_void,
    ready: extern "C" fn(*mut c_void),
    release: extern "C" fn(*mut c_void),
    error: &mut *mut c_char,
) -> *mut DesktopSession {
    *error = ptr::null_mut();
    let wake = Wake {
        context,
        ready,
        release,
    };
    let result = (|| {
        // SAFETY: the source C string is valid until open returns.
        let source = unsafe { CStr::from_ptr(source) }.to_str()?;
        // SAFETY: the caller keeps the options JSON alive until open returns.
        let options = serde_json::from_slice(unsafe { CStr::from_ptr(options) }.to_bytes())
            .map_err(|_| anyhow::anyhow!("invalid desktop playback source options"))?;
        DesktopSession::open(source, options, token.0.clone(), move || wake.notify())
    })();
    match result {
        Ok(session) => Box::into_raw(Box::new(session)),
        Err(e) => {
            *error = string(format!("{e:#}"));
            ptr::null_mut()
        }
    }
}

impl DesktopSession {
    fn open(
        uri: &str,
        options: player_host_desktop::MpvSourceOptions,
        cancelled: Arc<AtomicBool>,
        ready: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self> {
        let source = MpvPlaybackSource::prepare_with_cancellation(uri, options, cancelled.clone())?;
        let (bootstrap, video) = open_mpv_window_source(&source, &cancelled, ready)?;
        Ok(Self {
            runtime: bootstrap.runtime,
            video,
            source,
            volume_percent: 100,
            muted: false,
        })
    }

    fn request(&mut self, name: &str, arguments: &[u8]) -> Result<Option<Value>> {
        self.runtime.advance()?;
        let changed = !self.runtime.drain_events().is_empty();
        match name {
            "poll" if !changed => Ok(None),
            "poll" | "refreshPlayer" => Ok(Some(wire::snapshot(self))),
            "sampleTimeline" => Ok(Some(
                json!({"timeline": wire::timeline(&self.runtime), "changed": changed}),
            )),
            _ => {
                wire::apply_command(self, name, serde_json::from_slice(arguments)?)?;
                Ok(Some(wire::snapshot(self)))
            }
        }
    }
}

/// # Safety
/// Transfer a live, exclusively owned session from open exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_desktop_close(session: *mut DesktopSession) {
    if !session.is_null() {
        // SAFETY: no other operation may access the session after close.
        drop(unsafe { Box::from_raw(session) });
    }
}

/// # Safety
/// The caller serializes access to the live session and supplies valid C strings.
/// Free each non-null result using vesper_desktop_free_string. An idle poll returns null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_desktop_request(
    session: &mut DesktopSession,
    name: *const c_char,
    arguments: *const c_char,
) -> *mut c_char {
    let mut run = || -> Result<Option<Value>> {
        // SAFETY: both strings are borrowed for this synchronous call only.
        let name = unsafe { CStr::from_ptr(name) }.to_str()?;
        // SAFETY: the caller supplied a borrowed NUL-terminated JSON object.
        let arguments = unsafe { CStr::from_ptr(arguments) }.to_bytes();
        session.request(name, arguments)
    };
    let value = match run() {
        Ok(value) => value,
        Err(e) => Some(json!({"error": format!("{e:#}")})),
    };
    value.map_or(ptr::null_mut(), |json| string(json.to_string()))
}

/// # Safety
/// The caller owns the live session exclusively and supplies an empty frame output.
/// Free any returned pixels exactly once, independently of the session lifetime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_desktop_take_frame(
    session: &mut DesktopSession,
    out: &mut DesktopFrame,
) -> *mut c_char {
    *out = DesktopFrame::default();
    let take = || -> Result<Option<DesktopFrame>> {
        let Some(frame) = session.video.take_frame()? else {
            return Ok(None);
        };
        let (bytes, width, height, transfer, primaries) = match frame {
            VideoFrameTexture::Rgba(f) => (f.bytes, f.width, f.height, 0, 0),
            VideoFrameTexture::Hdr(f) => {
                let transfer = match f.transfer {
                    HdrTransfer::Pq => 1,
                    HdrTransfer::Hlg => 2,
                };
                let primaries = match f.primaries {
                    HdrPrimaries::Bt709 => 0,
                    HdrPrimaries::Bt2020 => 1,
                    HdrPrimaries::DisplayP3 => 2,
                };
                (f.bytes, f.width, f.height, transfer, primaries)
            }
            VideoFrameTexture::Yuv420p(_) => bail!("unexpected planar desktop frame"),
        };
        let len = bytes.len();
        let bytes = Box::into_raw(bytes.into_boxed_slice()).cast::<u8>();
        Ok(Some(DesktopFrame {
            bytes,
            len,
            width,
            height,
            transfer,
            primaries,
        }))
    };
    match take() {
        Ok(Some(frame)) => {
            *out = frame;
            ptr::null_mut()
        }
        Ok(None) => ptr::null_mut(),
        Err(e) => string(format!("{e:#}")),
    }
}

/// # Safety
/// Return the exact pointer and length received from vesper_desktop_take_frame, once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_desktop_free_pixels(bytes: *mut u8, len: usize) {
    if !bytes.is_null() {
        // SAFETY: the caller transfers the original boxed slice and its length.
        drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(bytes, len)) });
    }
}

/// # Safety
/// Return a string allocated by this library exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vesper_desktop_free_string(value: *mut c_char) {
    if !value.is_null() {
        // SAFETY: the caller owns a CString from string().
        drop(unsafe { CString::from_raw(value) });
    }
}
