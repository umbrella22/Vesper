//! libmpv borrows the registration until client teardown. Each open gets a separate cursor.
use std::{
    cell::UnsafeCell,
    ffi::{CStr, c_char, c_int, c_void},
    io::{Cursor, Read},
    slice,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::Result;

use super::{
    MpvClient, MpvHandle,
    http::HttpStream,
    load_symbol,
    source::{MEDIA_STREAM, Resources},
};

const ERROR_LOADING_FAILED: i32 = -13;
const ERROR_UNSUPPORTED: i64 = -18;
const ERROR_GENERIC: i64 = -20;

type OpenFn = unsafe extern "C" fn(*mut c_void, *mut c_char, *mut StreamInfo) -> c_int;
type AddProtocol =
    unsafe extern "C" fn(*mut MpvHandle, *const c_char, *mut c_void, OpenFn) -> c_int;

#[repr(C)]
struct StreamInfo {
    cookie: *mut c_void,
    read: unsafe extern "C" fn(*mut c_void, *mut c_char, u64) -> i64,
    seek: Option<unsafe extern "C" fn(*mut c_void, i64) -> i64>,
    size: unsafe extern "C" fn(*mut c_void) -> i64,
    close: unsafe extern "C" fn(*mut c_void),
    cancel: unsafe extern "C" fn(*mut c_void),
}

pub(super) struct Registration {
    pub resources: Arc<Resources>,
    closing: Arc<SessionCancellation>,
}

struct SessionCancellation {
    retired: AtomicBool,
    source: Arc<AtomicBool>,
}

impl SessionCancellation {
    fn is_cancelled(&self) -> bool {
        self.retired.load(Ordering::Acquire) || self.source.load(Ordering::Acquire)
    }
}

impl Registration {
    pub(super) fn close(&self) {
        self.closing.retired.store(true, Ordering::Release);
    }

    pub(super) fn register(client: &MpvClient, resources: Arc<Resources>) -> Result<Box<Self>> {
        let mut registration = Box::new(Self {
            closing: Arc::new(SessionCancellation {
                retired: AtomicBool::new(false),
                source: resources.closing.clone(),
            }),
            resources,
        });
        let add: AddProtocol = load_symbol(&client.library._library, "mpv_stream_cb_add_ro")?;
        // SAFETY: the box has a stable address and is retained by the client through mpv_terminate_destroy.
        let result = unsafe {
            add(
                client.ctx,
                c"vesper-input".as_ptr(),
                (&raw mut *registration).cast(),
                open,
            )
        };
        client.check_code("register media stream", result)?;
        Ok(registration)
    }
}

enum Input {
    Media(Box<HttpStream>),
    Subtitle(Cursor<Arc<[u8]>>),
}

struct Stream {
    // mpv serializes open/read/size/seek/close. Only cancel may run on another thread.
    input: UnsafeCell<Input>,
    cancelled: AtomicBool,
    closing: Arc<SessionCancellation>,
}

impl Stream {
    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire) || self.closing.is_cancelled()
    }
}

unsafe extern "C" fn open(data: *mut c_void, uri: *mut c_char, info: *mut StreamInfo) -> c_int {
    // SAFETY: mpv supplies a registered context, a C string and writable stream info for this call.
    let (registration, uri) = unsafe {
        (
            &*data.cast::<Registration>(),
            CStr::from_ptr(uri).to_bytes(),
        )
    };
    let resources = &registration.resources;
    let media = if uri == MEDIA_STREAM.as_bytes() {
        resources.media.as_ref().map(slice::from_ref)
    } else {
        uri.strip_prefix(super::dash::STREAM_PREFIX.as_bytes())
            .and_then(|index| std::str::from_utf8(index).ok()?.parse::<usize>().ok())
            .and_then(|index| resources.dash.as_ref()?.tracks.get(index))
            .map(|track| track.resources.as_slice())
    };
    let input = if let Some(media) = media {
        let deadline = std::time::Instant::now() + super::playback::OPEN_TIMEOUT;
        let cancelled =
            || registration.closing.is_cancelled() || std::time::Instant::now() >= deadline;
        // Each MPD BaseURL is an independent location for the same representation.
        // A redirect keeps its own header scope; retry only origins declared by the manifest.
        let Some(stream) = media
            .iter()
            .take_while(|_| !cancelled())
            .find_map(|candidate| HttpStream::open(candidate.clone(), cancelled).ok())
        else {
            return ERROR_LOADING_FAILED;
        };
        Input::Media(Box::new(stream))
    } else {
        let Some(bytes) = registration
            .resources
            .subtitles
            .iter()
            .find(|s| s.stream_uri.as_bytes() == uri)
            .and_then(|s| s.data.clone())
        else {
            return ERROR_LOADING_FAILED;
        };
        Input::Subtitle(Cursor::new(bytes))
    };
    let seekable = match &input {
        Input::Subtitle(_) => true,
        Input::Media(media) => media.seekable,
    };
    let stream = Box::new(Stream {
        input: UnsafeCell::new(input),
        cancelled: AtomicBool::new(false),
        closing: registration.closing.clone(),
    });
    // SAFETY: mpv takes ownership of the cookie on success and releases it once via close.
    unsafe {
        info.write(StreamInfo {
            cookie: Box::into_raw(stream).cast(),
            read,
            seek: seekable.then_some(seek),
            size,
            close,
            cancel,
        })
    };
    0
}

unsafe extern "C" fn read(data: *mut c_void, dest: *mut c_char, len: u64) -> i64 {
    let Ok(len) = isize::try_from(len) else {
        return -1;
    };
    if len == 0 {
        return 0;
    }
    // SAFETY: the cookie is live and mpv provides len writable bytes. Cancel only touches the atomic.
    let (stream, dest) = unsafe {
        (
            &*data.cast::<Stream>(),
            slice::from_raw_parts_mut(dest.cast::<u8>(), len as usize),
        )
    };
    if stream.cancelled() {
        return -1;
    }
    // SAFETY: mpv serializes all callbacks accessing input, aside from cancel which never accesses it.
    let result = match unsafe { &mut *stream.input.get() } {
        Input::Subtitle(cursor) => cursor.read(dest).ok(),
        Input::Media(media) => media.read(dest, || stream.cancelled()).ok(),
    };
    result.map_or(-1, |n| n as i64)
}

unsafe extern "C" fn seek(data: *mut c_void, offset: i64) -> i64 {
    let Ok(position) = u64::try_from(offset) else {
        return ERROR_GENERIC;
    };
    // SAFETY: the live cookie's cursor is only accessed from serialized mpv callbacks.
    let stream = unsafe { &*data.cast::<Stream>() };
    if stream.cancelled() {
        return ERROR_GENERIC;
    }
    // SAFETY: mpv excludes concurrent reads/seeks and cancel only updates the atomic flag.
    match unsafe { &mut *stream.input.get() } {
        Input::Subtitle(cursor) if position <= cursor.get_ref().len() as u64 => {
            cursor.set_position(position);
            offset
        }
        Input::Media(media) => media
            .seek(position, || stream.cancelled())
            .map_or(ERROR_GENERIC, |()| offset),
        _ => ERROR_GENERIC,
    }
}

unsafe extern "C" fn size(data: *mut c_void) -> i64 {
    // SAFETY: mpv serializes size with reads/seeks on this live stream.
    let input = unsafe { &*(*data.cast::<Stream>()).input.get() };
    match input {
        Input::Subtitle(cursor) => i64::try_from(cursor.get_ref().len()).ok(),
        Input::Media(media) => media.size.and_then(|n| i64::try_from(n).ok()),
    }
    .unwrap_or(ERROR_UNSUPPORTED)
}

unsafe extern "C" fn cancel(data: *mut c_void) {
    // SAFETY: mpv keeps the cookie alive throughout cancel, including while a read is running.
    unsafe {
        (*data.cast::<Stream>())
            .cancelled
            .store(true, Ordering::Release)
    };
}

unsafe extern "C" fn close(data: *mut c_void) {
    // SAFETY: mpv has finished all callbacks on the cookie and returns its allocation exactly once.
    drop(unsafe { Box::from_raw(data.cast::<Stream>()) });
}
