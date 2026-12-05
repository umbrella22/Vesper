//! Host-local libmpv client and video playback adapter.
//!
//! The module intentionally owns all C ABI details. It loads libmpv at runtime,
//! keeps the library mapped until the client has been terminated, and converts
//! borrowed mpv events into owned Rust values. The desktop runtime receives
//! playback observations. The window consumes owned SDR and HDR frames.

use std::ffi::{CStr, CString, NulError};
use std::fmt;
use std::os::raw::{c_char, c_int, c_ulong, c_void};
use std::path::{Path, PathBuf};
use std::ptr;
use std::time::Duration;

use libloading::Library;

mod dash;
mod http;
mod playback;
mod source;
mod stream;
mod tracks;
mod video_output;
pub use playback::{open_mpv_window_runtime, open_mpv_window_source};
pub use source::{MpvExternalSubtitle, MpvPlaybackSource, MpvSourceOptions};
pub use video_output::MpvWindowVideo;

const MPV_CLIENT_API_MAJOR: u64 = 2;
const MPV_CLIENT_API_MINOR: u64 = 5;

const MPV_EVENT_NONE: c_int = 0;
const MPV_EVENT_SHUTDOWN: c_int = 1;
const MPV_EVENT_END_FILE: c_int = 7;
const MPV_EVENT_FILE_LOADED: c_int = 8;
const MPV_EVENT_VIDEO_RECONFIG: c_int = 17;
const MPV_EVENT_AUDIO_RECONFIG: c_int = 18;
const MPV_EVENT_PLAYBACK_RESTART: c_int = 21;
const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;
const TRACK_LIST_OBSERVER: u64 = 1;
const MPV_EVENT_QUEUE_OVERFLOW: c_int = 24;
const MPV_ERROR_SUCCESS: c_int = 0;

type MpvHandle = c_void;

type ClientApiVersion = unsafe extern "C" fn() -> c_ulong;
type ErrorString = unsafe extern "C" fn(c_int) -> *const c_char;
type Free = unsafe extern "C" fn(*mut c_void);
type Create = unsafe extern "C" fn() -> *mut MpvHandle;
type Initialize = unsafe extern "C" fn(*mut MpvHandle) -> c_int;
type SetOptionString = unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int;
type Command = unsafe extern "C" fn(*mut MpvHandle, *const *const c_char) -> c_int;
type GetPropertyString = unsafe extern "C" fn(*mut MpvHandle, *const c_char) -> *mut c_char;
type ObserveProperty = unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, c_int) -> c_int;
type WaitEvent = unsafe extern "C" fn(*mut MpvHandle, f64) -> *const MpvEventRaw;
type TerminateDestroy = unsafe extern "C" fn(*mut MpvHandle);

#[repr(C)]
#[derive(Clone, Copy)]
struct MpvEventRaw {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MpvEventEndFileRaw {
    reason: c_int,
    error: c_int,
    playlist_entry_id: i64,
    playlist_insert_id: i64,
    playlist_insert_num_entries: c_int,
}

#[derive(Debug)]
enum MpvRuntimeError {
    OpenLibrary {
        path: String,
        message: String,
    },
    MissingSymbol {
        symbol: &'static str,
        message: String,
    },
    ApiMismatch {
        raw: u64,
        major: u64,
        minor: u64,
    },
    CString {
        value: String,
    },
    Create,
    NotInitialized,
    AlreadyTerminated,
    Api {
        operation: &'static str,
        code: c_int,
        message: String,
    },
    NullEvent,
    InvalidTimeout,
    InvalidNumber {
        operation: &'static str,
    },
    SourceRequired,
}

impl fmt::Display for MpvRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OpenLibrary { path, message } => {
                write!(f, "failed to open libmpv at {path}: {message}")
            }
            Self::MissingSymbol { symbol, message } => {
                write!(f, "failed to resolve libmpv symbol {symbol}: {message}")
            }
            Self::ApiMismatch { raw, major, minor } => write!(
                f,
                "unsupported libmpv client API {major}.{minor} (raw {raw:#x})"
            ),
            Self::CString { value } => write!(f, "value contains an interior NUL byte: {value:?}"),
            Self::Create => f.write_str("mpv_create returned a null handle"),
            Self::NotInitialized => f.write_str("mpv client is not initialized"),
            Self::AlreadyTerminated => f.write_str("mpv client is already terminated"),
            Self::Api {
                operation,
                code,
                message,
            } => write!(f, "libmpv {operation} failed ({code}): {message}"),
            Self::NullEvent => f.write_str("mpv_wait_event returned a null event"),
            Self::InvalidTimeout => {
                f.write_str("event wait timeout must be finite and non-negative")
            }
            Self::InvalidNumber { operation } => {
                write!(f, "libmpv {operation} value is invalid")
            }
            Self::SourceRequired => f.write_str("mpv playback source is required"),
        }
    }
}

impl std::error::Error for MpvRuntimeError {}

impl From<NulError> for MpvRuntimeError {
    fn from(error: NulError) -> Self {
        Self::CString {
            value: error.to_string(),
        }
    }
}

#[derive(Clone)]
struct MpvLibrary {
    api: MpvApi,
    // The Arc is deliberately retained even though calls use copied function
    // pointers: unloading libmpv before mpv_terminate_destroy would be UB.
    _library: std::sync::Arc<Library>,
}

#[derive(Clone, Copy)]
struct MpvApi {
    client_api_version: ClientApiVersion,
    error_string: ErrorString,
    free: Free,
    create: Create,
    initialize: Initialize,
    set_option_string: SetOptionString,
    command: Command,
    get_property_string: GetPropertyString,
    observe_property: ObserveProperty,
    wait_event: WaitEvent,
    terminate_destroy: TerminateDestroy,
}

impl MpvLibrary {
    /// Loads and validates libmpv from an explicit path.
    fn load(path: impl AsRef<Path>) -> Result<Self, MpvRuntimeError> {
        let library = open_library(path.as_ref())?;
        let library = std::sync::Arc::new(library);

        let api = MpvApi {
            client_api_version: load_symbol(&library, "mpv_client_api_version")?,
            error_string: load_symbol(&library, "mpv_error_string")?,
            free: load_symbol(&library, "mpv_free")?,
            create: load_symbol(&library, "mpv_create")?,
            initialize: load_symbol(&library, "mpv_initialize")?,
            set_option_string: load_symbol(&library, "mpv_set_option_string")?,
            command: load_symbol(&library, "mpv_command")?,
            get_property_string: load_symbol(&library, "mpv_get_property_string")?,
            observe_property: load_symbol(&library, "mpv_observe_property")?,
            wait_event: load_symbol(&library, "mpv_wait_event")?,
            terminate_destroy: load_symbol(&library, "mpv_terminate_destroy")?,
        };
        // SAFETY: the function pointer came from the just-opened library and
        // uses the exact `unsigned long` signature in mpv/client.h.
        let raw = raw_api_version(unsafe { (api.client_api_version)() });
        let major = raw >> 16;
        let minor = raw & 0xffff;
        if major != MPV_CLIENT_API_MAJOR || minor < MPV_CLIENT_API_MINOR {
            return Err(MpvRuntimeError::ApiMismatch { raw, major, minor });
        }
        Ok(Self {
            api,
            _library: library,
        })
    }

    /// Loads a configured path, or a conservative set of platform names.
    fn load_default() -> Result<Self, MpvRuntimeError> {
        if let Some(path) = std::env::var_os("VESPER_LIBMPV_PATH") {
            return Self::load(path);
        }

        let mut last_open_error = None;
        for path in candidate_library_paths() {
            match Self::load(&path) {
                Ok(library) => return Ok(library),
                Err(error @ MpvRuntimeError::OpenLibrary { .. }) => {
                    last_open_error = Some(error);
                }
                Err(error) => return Err(error),
            }
        }
        Err(
            last_open_error.unwrap_or_else(|| MpvRuntimeError::OpenLibrary {
                path: "<no libmpv candidates>".to_owned(),
                message: "set VESPER_LIBMPV_PATH".to_owned(),
            }),
        )
    }

    fn error_message(&self, code: c_int) -> String {
        // SAFETY: mpv returns a static NUL-terminated string for every error.
        let ptr = unsafe { (self.api.error_string)(code) };
        c_string_lossy(ptr)
    }
}

fn open_library(path: &Path) -> Result<Library, MpvRuntimeError> {
    let open_error = |message: String| MpvRuntimeError::OpenLibrary {
        path: path.display().to_string(),
        message,
    };
    #[cfg(target_os = "windows")]
    {
        use libloading::os::windows::{
            LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            Library as WindowsLibrary,
        };
        let absolute = path
            .canonicalize()
            .map_err(|error| open_error(error.to_string()))?;
        // SAFETY: The configured path or executable directory supplies the library.
        // The search flags exclude the working directory from dependency lookup.
        // MpvLibrary keeps the returned handle alive for all resolved symbols.
        unsafe {
            WindowsLibrary::load_with_flags(
                absolute,
                LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            )
        }
        .map(Library::from)
        .map_err(|error| open_error(error.to_string()))
    }
    #[cfg(not(target_os = "windows"))]
    {
        // SAFETY: The configured path or platform loader supplies the library.
        // MpvLibrary keeps the returned handle alive for all resolved symbols.
        unsafe { Library::new(path) }.map_err(|error| open_error(error.to_string()))
    }
}

fn load_symbol<T: Copy>(library: &Library, symbol: &'static str) -> Result<T, MpvRuntimeError> {
    // SAFETY: symbol signatures are copied from mpv/client.h and the library
    // is retained by the returned `MpvLibrary`.
    let value = unsafe { library.get::<T>(symbol.as_bytes()) }.map_err(|error| {
        MpvRuntimeError::MissingSymbol {
            symbol,
            message: error.to_string(),
        }
    })?;
    Ok(*value)
}

/// Returns platform-specific default library locations.
fn candidate_library_paths() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        [
            "@executable_path/../Frameworks/libmpv.2.dylib",
            "/opt/homebrew/opt/mpv/lib/libmpv.2.dylib",
            "/usr/local/opt/mpv/lib/libmpv.2.dylib",
            "libmpv.2.dylib",
            "libmpv.dylib",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect()
    }
    #[cfg(target_os = "windows")]
    {
        let Ok(executable) = std::env::current_exe() else {
            return Vec::new();
        };
        let Some(directory) = executable.parent() else {
            return Vec::new();
        };
        ["libmpv-2.dll", "mpv-2.dll", "mpv.dll"]
            .into_iter()
            .map(|name| directory.join(name))
            .collect()
    }
    #[cfg(target_os = "linux")]
    {
        ["libmpv.so.2", "libmpv.so"]
            .into_iter()
            .map(PathBuf::from)
            .collect()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        vec![PathBuf::from("libmpv")]
    }
}

struct MpvClient {
    ctx: *mut MpvHandle,
    library: MpvLibrary,
    initialized: bool,
    registration: Option<Box<stream::Registration>>,
}

// SAFETY: client API v2 allows moving an mpv handle between threads. Ownership
// moves with the library and event cursor. The client remains non-Sync so two
// threads cannot poll the same borrowed event storage concurrently.
unsafe impl Send for MpvClient {}

impl MpvClient {
    fn new(library: MpvLibrary, options: &[(&str, &str)]) -> Result<Self, MpvRuntimeError> {
        // SAFETY: validated mpv_create pointer and live library.
        let ctx = unsafe { (library.api.create)() };
        if ctx.is_null() {
            return Err(MpvRuntimeError::Create);
        }
        let mut client = Self {
            ctx,
            library,
            initialized: false,
            registration: None,
        };
        for (name, value) in options {
            client.set_option(name, value)?;
        }
        // SAFETY: ctx was returned by mpv_create and remains exclusively owned
        // by this client; initialization is serialized on this owner.
        let code = unsafe { (client.library.api.initialize)(client.ctx) };
        if code < MPV_ERROR_SUCCESS {
            let error = client.api_error("initialize", code);
            client.terminate();
            return Err(error);
        }
        client.initialized = true;
        Ok(client)
    }

    fn set_option(&mut self, name: &str, value: &str) -> Result<(), MpvRuntimeError> {
        if self.ctx.is_null() {
            return Err(MpvRuntimeError::AlreadyTerminated);
        }
        let name = CString::new(name)?;
        let value = CString::new(value)?;
        // SAFETY: C strings are NUL-terminated and ctx is a live pre-init handle.
        let code = unsafe {
            (self.library.api.set_option_string)(self.ctx, name.as_ptr(), value.as_ptr())
        };
        self.check_code("set_option_string", code)
    }

    fn command(&self, command: MpvCommand<'_>) -> Result<(), MpvRuntimeError> {
        command.validate()?;
        self.command_args(&command.args())
    }

    fn load_file(&self, source: &str) -> Result<(), MpvRuntimeError> {
        let input = if let Some(dash) = self.dash() {
            dash.primary().stream_uri.as_str()
        } else if self
            .registration
            .as_ref()
            .is_some_and(|r| r.resources.media.is_some())
        {
            source::MEDIA_STREAM
        } else {
            source
        };
        self.command(MpvCommand::LoadFile(input))
    }

    fn subtitles(&self) -> &[source::Subtitle] {
        self.registration
            .as_ref()
            .map_or(&[], |r| &r.resources.subtitles)
    }
    fn dash(&self) -> Option<&dash::DashInput> {
        self.registration.as_ref()?.resources.dash.as_ref()
    }
    fn play(&self) -> Result<(), MpvRuntimeError> {
        self.command(MpvCommand::Play)
    }
    fn pause(&self, paused: bool) -> Result<(), MpvRuntimeError> {
        self.command(MpvCommand::Pause(paused))
    }
    fn stop(&self) -> Result<(), MpvRuntimeError> {
        self.command(MpvCommand::Stop)
    }
    fn seek_seconds(&self, seconds: f64) -> Result<(), MpvRuntimeError> {
        self.command(MpvCommand::Seek(seconds))
    }
    fn set_speed(&self, speed: f64) -> Result<(), MpvRuntimeError> {
        self.command(MpvCommand::Speed(speed))
    }

    fn set_property(&self, name: &str, value: &str) -> Result<(), MpvRuntimeError> {
        self.command_args(&["set".into(), name.into(), value.into()])
    }

    fn observe_tracks(&self) -> Result<(), MpvRuntimeError> {
        // SAFETY: the initialized client owns the event cursor. MPV_FORMAT_NONE
        // requests change notifications, so the event carries no borrowed track data.
        let code = unsafe {
            (self.library.api.observe_property)(
                self.ctx,
                TRACK_LIST_OBSERVER,
                c"track-list".as_ptr(),
                0,
            )
        };
        self.check_code("observe track-list", code)
    }

    fn command_args(&self, args: &[String]) -> Result<(), MpvRuntimeError> {
        if self.ctx.is_null() {
            return Err(MpvRuntimeError::AlreadyTerminated);
        }
        if !self.initialized {
            return Err(MpvRuntimeError::NotInitialized);
        }
        let strings = args
            .iter()
            .map(|arg| CString::new(arg.as_str()))
            .collect::<Result<Vec<_>, _>>()?;
        let mut pointers = strings.iter().map(|arg| arg.as_ptr()).collect::<Vec<_>>();
        pointers.push(ptr::null());
        // SAFETY: pointers reference live CStrings for the duration of the call
        // and are terminated by a null pointer as required by mpv_command.
        let code = unsafe { (self.library.api.command)(self.ctx, pointers.as_ptr()) };
        self.check_code("command", code)
    }

    fn property_string(&self, name: &str) -> Result<Option<String>, MpvRuntimeError> {
        if self.ctx.is_null() {
            return Err(MpvRuntimeError::AlreadyTerminated);
        }
        if !self.initialized {
            return Err(MpvRuntimeError::NotInitialized);
        }
        let name = CString::new(name)?;
        // SAFETY: name is a valid C string and returned memory is released by
        // mpv_free immediately after copying it into an owned Rust String.
        let value = unsafe { (self.library.api.get_property_string)(self.ctx, name.as_ptr()) };
        if value.is_null() {
            // mpv_get_property_string intentionally exposes no error code. A
            // NULL result therefore means unavailable/unknown to this narrow
            // string-only ABI proof; callers must not treat it as a confirmed
            // property-not-found diagnosis.
            return Ok(None);
        }
        let result = c_string_lossy(value);
        // SAFETY: mpv_get_property_string documents mpv_free as its release API.
        unsafe { (self.library.api.free)(value.cast()) };
        Ok(Some(result))
    }

    fn poll_event(&self, timeout: Duration) -> Result<MpvRuntimeEventKind, MpvRuntimeError> {
        if self.ctx.is_null() {
            return Err(MpvRuntimeError::AlreadyTerminated);
        }
        if !self.initialized {
            return Err(MpvRuntimeError::NotInitialized);
        }
        let seconds = timeout.as_secs_f64();
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(MpvRuntimeError::InvalidTimeout);
        }
        // SAFETY: only this owner calls mpv_wait_event; the returned event is
        // copied before any subsequent API call invalidates its borrowed data.
        let event = unsafe { (self.library.api.wait_event)(self.ctx, seconds) };
        if event.is_null() {
            return Err(MpvRuntimeError::NullEvent);
        }
        // SAFETY: mpv_wait_event guarantees a valid event pointer until the next
        // wait call; copy its fixed ABI fields immediately.
        let event = unsafe { *event };
        Ok(Self::convert_event(event))
    }

    fn convert_event(event: MpvEventRaw) -> MpvRuntimeEventKind {
        match event.event_id {
            MPV_EVENT_NONE => MpvRuntimeEventKind::None,
            MPV_EVENT_SHUTDOWN => MpvRuntimeEventKind::Shutdown,
            MPV_EVENT_FILE_LOADED => MpvRuntimeEventKind::FileLoaded,
            MPV_EVENT_VIDEO_RECONFIG => MpvRuntimeEventKind::VideoReconfig,
            MPV_EVENT_AUDIO_RECONFIG => MpvRuntimeEventKind::AudioReconfig,
            MPV_EVENT_PLAYBACK_RESTART => MpvRuntimeEventKind::PlaybackRestart,
            MPV_EVENT_PROPERTY_CHANGE if event.reply_userdata == TRACK_LIST_OBSERVER => {
                MpvRuntimeEventKind::TracksChanged
            }
            MPV_EVENT_END_FILE => {
                let value = if event.data.is_null() {
                    None
                } else {
                    // SAFETY: END_FILE data uses the exact repr(C) layout from
                    // mpv/client.h and remains valid for this event lifetime.
                    Some(unsafe { *(event.data.cast::<MpvEventEndFileRaw>()) })
                };
                MpvRuntimeEventKind::EndFile {
                    reason: value
                        .map(|v| MpvEndFileReason::from_raw(v.reason))
                        .unwrap_or(MpvEndFileReason::Unknown(-1)),
                    error: value.map(|v| v.error).unwrap_or(event.error),
                }
            }
            MPV_EVENT_QUEUE_OVERFLOW => MpvRuntimeEventKind::QueueOverflow,
            id => MpvRuntimeEventKind::Unknown {
                event_id: id,
                error: event.error,
            },
        }
    }

    fn check_code(&self, operation: &'static str, code: c_int) -> Result<(), MpvRuntimeError> {
        if code >= MPV_ERROR_SUCCESS {
            Ok(())
        } else {
            Err(self.api_error(operation, code))
        }
    }

    fn api_error(&self, operation: &'static str, code: c_int) -> MpvRuntimeError {
        MpvRuntimeError::Api {
            operation,
            code,
            message: self.library.error_message(code),
        }
    }

    fn terminate(&mut self) {
        if !self.ctx.is_null() {
            // SAFETY: ctx is owned by this client; termination is performed once
            // before the containing library handle is dropped.
            unsafe { (self.library.api.terminate_destroy)(self.ctx) };
            self.ctx = ptr::null_mut();
            self.initialized = false;
        }
    }
}

impl Drop for MpvClient {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[derive(Clone, Debug, PartialEq)]
enum MpvCommand<'a> {
    LoadFile(&'a str),
    Play,
    Pause(bool),
    Stop,
    Seek(f64),
    Speed(f64),
}

impl<'a> MpvCommand<'a> {
    fn validate(&self) -> Result<(), MpvRuntimeError> {
        match self {
            Self::LoadFile("") => Err(MpvRuntimeError::SourceRequired),
            Self::Seek(value) if !value.is_finite() => {
                Err(MpvRuntimeError::InvalidNumber { operation: "seek" })
            }
            Self::Speed(value) if !value.is_finite() || *value <= 0.0 => {
                Err(MpvRuntimeError::InvalidNumber { operation: "speed" })
            }
            _ => Ok(()),
        }
    }

    fn args(&self) -> Vec<String> {
        match self {
            Self::LoadFile(source) => vec![
                "loadfile".to_owned(),
                (*source).to_owned(),
                "replace".to_owned(),
            ],
            Self::Play => vec!["set".to_owned(), "pause".to_owned(), "no".to_owned()],
            Self::Pause(value) => vec![
                "set".to_owned(),
                "pause".to_owned(),
                if *value { "yes" } else { "no" }.to_owned(),
            ],
            Self::Stop => vec!["stop".to_owned()],
            Self::Seek(value) => vec![
                "seek".to_owned(),
                value.to_string(),
                "absolute+exact".to_owned(),
            ],
            Self::Speed(value) => vec!["set".to_owned(), "speed".to_owned(), value.to_string()],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MpvEndFileReason {
    Eof,
    Stop,
    Quit,
    Error,
    Redirect,
    Unknown(c_int),
}

impl MpvEndFileReason {
    fn from_raw(value: c_int) -> Self {
        match value {
            0 => Self::Eof,
            2 => Self::Stop,
            3 => Self::Quit,
            4 => Self::Error,
            5 => Self::Redirect,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MpvRuntimeEventKind {
    None,
    FileLoaded,
    VideoReconfig,
    AudioReconfig,
    TracksChanged,
    PlaybackRestart,
    EndFile {
        reason: MpvEndFileReason,
        error: c_int,
    },
    Shutdown,
    QueueOverflow,
    Unknown {
        event_id: c_int,
        error: c_int,
    },
}

fn c_string_lossy(value: *const c_char) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY: libmpv documents these pointers as NUL-terminated strings valid
    // for the current API call/event. We copy them before returning.
    unsafe { CStr::from_ptr(value).to_string_lossy().into_owned() }
}

#[cfg(target_os = "windows")]
fn raw_api_version(value: c_ulong) -> u64 {
    u64::from(value)
}

#[cfg(all(not(target_os = "windows"), target_pointer_width = "64"))]
fn raw_api_version(value: c_ulong) -> u64 {
    value
}

#[cfg(all(not(target_os = "windows"), target_pointer_width = "32"))]
fn raw_api_version(value: c_ulong) -> u64 {
    u64::from(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn header_layout_matches_expected_64_bit_abi() {
        assert_eq!(std::mem::size_of::<MpvEventRaw>(), 24);
        assert_eq!(std::mem::align_of::<MpvEventRaw>(), 8);
        assert_eq!(std::mem::size_of::<MpvEventEndFileRaw>(), 32);
    }

    #[test]
    fn event_conversion_preserves_unknown_values() {
        let event = MpvEventRaw {
            event_id: 99,
            error: -4,
            reply_userdata: 7,
            data: ptr::null_mut(),
        };
        assert_eq!(
            MpvClient::convert_event(event),
            MpvRuntimeEventKind::Unknown {
                event_id: 99,
                error: -4
            }
        );
        assert_eq!(
            MpvEndFileReason::from_raw(42),
            MpvEndFileReason::Unknown(42)
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_default_candidates_are_sibling_paths() {
        let executable = std::env::current_exe().expect("test executable path");
        let candidates = candidate_library_paths();
        assert!(!candidates.is_empty());
        assert!(
            candidates
                .iter()
                .all(|path| path.is_absolute() && path.parent() == executable.parent())
        );
    }

    #[test]
    fn missing_library_returns_typed_open_error() {
        let result = MpvLibrary::load("/definitely/missing/libmpv-for-test.dylib");
        assert!(matches!(result, Err(MpvRuntimeError::OpenLibrary { .. })));
    }

    #[test]
    fn command_mapping_is_stable() {
        assert_eq!(
            MpvCommand::LoadFile("a").args(),
            vec!["loadfile", "a", "replace"]
        );
        assert_eq!(MpvCommand::Pause(true).args(), vec!["set", "pause", "yes"]);
    }

    #[test]
    fn command_validation_rejects_invalid_values() {
        assert!(matches!(
            MpvCommand::LoadFile("").validate(),
            Err(MpvRuntimeError::SourceRequired)
        ));
        assert!(matches!(
            MpvCommand::Seek(f64::NAN).validate(),
            Err(MpvRuntimeError::InvalidNumber { operation: "seek" })
        ));
        assert!(matches!(
            MpvCommand::Speed(0.0).validate(),
            Err(MpvRuntimeError::InvalidNumber { operation: "speed" })
        ));
        assert!(MpvCommand::Seek(-1.0).validate().is_ok());
    }

    #[test]
    fn property_string_copy_is_owned_before_source_release() {
        let source = std::ffi::CString::new("12.5").unwrap_or_else(|_| unreachable!());
        let copied = c_string_lossy(source.as_ptr());
        drop(source);
        assert_eq!(copied, "12.5");
    }
}
