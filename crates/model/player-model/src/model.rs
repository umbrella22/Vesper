use std::time::Duration;

use url::{Host, Url};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaSourceKind {
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaSourceProtocol {
    Unknown,
    File,
    Content,
    Progressive,
    Hls,
    Dash,
    /// Real-Time Messaging Protocol live stream.
    Rtmp,
    /// Real-Time Streaming Protocol live stream.
    Rtsp,
    /// HTTP-FLV live stream.
    Flv,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct MediaSource {
    uri: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaTrackKind {
    Video,
    Audio,
    Subtitle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaTrackSupportStatus {
    Supported,
    ExceedsCapabilities,
    Unsupported,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaTrackSupportReason {
    None,
    FormatExceedsCapabilities,
    UnsupportedType,
    UnsupportedSubtype,
    UnsupportedDrm,
    RouteUnavailable,
    PresentationUnavailable,
    RuntimeFailure,
    #[default]
    PlatformUnknown,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MediaTrackSupportSource {
    RuntimeTrackCatalog,
    CapabilityProbe,
    RuntimeFailure,
    #[default]
    Unavailable,
    Unknown,
}

/// Bounded platform evidence associated with one track support result.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaTrackSupportDiagnostics {
    pub decoder_name: Option<String>,
    pub surface_kind: Option<String>,
    pub hdr_type: Option<String>,
    pub secure_decoder_required: Option<bool>,
    pub secure_output_required: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTrackSupport {
    pub status: MediaTrackSupportStatus,
    pub reason: MediaTrackSupportReason,
    pub source: MediaTrackSupportSource,
    pub status_raw_value: Option<String>,
    pub reason_raw_value: Option<String>,
    pub source_raw_value: Option<String>,
    pub playback_path: Option<String>,
    pub format_support_raw_value: Option<String>,
    pub diagnostics: MediaTrackSupportDiagnostics,
}

impl MediaTrackSupport {
    pub fn can_attempt_explicit_selection(&self) -> bool {
        matches!(
            self.status,
            MediaTrackSupportStatus::Supported | MediaTrackSupportStatus::Unknown
        )
    }
}

impl Default for MediaTrackSupport {
    fn default() -> Self {
        Self {
            status: MediaTrackSupportStatus::Unknown,
            reason: MediaTrackSupportReason::PlatformUnknown,
            source: MediaTrackSupportSource::Unavailable,
            status_raw_value: None,
            reason_raw_value: None,
            source_raw_value: None,
            playback_path: None,
            format_support_raw_value: None,
            diagnostics: MediaTrackSupportDiagnostics::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaTrack {
    pub id: String,
    pub kind: MediaTrackKind,
    pub label: Option<String>,
    pub language: Option<String>,
    pub codec: Option<String>,
    pub bit_rate: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<f64>,
    pub channels: Option<u16>,
    pub sample_rate: Option<u32>,
    pub is_default: bool,
    pub is_forced: bool,
    pub support: MediaTrackSupport,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaTrackCatalog {
    pub tracks: Vec<MediaTrack>,
    pub adaptive_video: bool,
    pub adaptive_audio: bool,
    /// Monotonic within the active playback session. Zero means unavailable.
    pub catalog_revision: u64,
    /// Stable identifier for the active playback implementation.
    pub playback_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaTrackSelectionMode {
    Auto,
    Disabled,
    Track,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTrackSelection {
    pub mode: MediaTrackSelectionMode,
    pub track_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaAbrMode {
    Auto,
    Constrained,
    FixedTrack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAbrPolicy {
    pub mode: MediaAbrMode,
    pub track_id: Option<String>,
    pub max_bit_rate: Option<u64>,
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaTrackSelectionSnapshot {
    pub video: MediaTrackSelection,
    pub audio: MediaTrackSelection,
    pub subtitle: MediaTrackSelection,
    pub abr_policy: MediaAbrPolicy,
}

impl MediaSource {
    pub fn new(uri: impl Into<String>) -> Self {
        Self { uri: uri.into() }
    }

    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Returns whether this source should be treated as local or remote.
    ///
    /// `file://`, `content://`, loopback HTTP(S), absolute paths, relative
    /// paths, Windows drive paths, and bare strings without a URI scheme are
    /// classified as local.
    pub fn kind(&self) -> MediaSourceKind {
        classify_media_source_kind(&self.uri)
    }

    /// Returns the coarse protocol family inferred from the URI string.
    ///
    /// Bare absolute or relative paths are treated as file sources. Unknown URI
    /// schemes remain `Unknown` instead of being rewritten to a streaming
    /// protocol.
    pub fn protocol(&self) -> MediaSourceProtocol {
        classify_media_source_protocol(&self.uri)
    }
}

impl MediaTrackSelection {
    pub fn auto() -> Self {
        Self {
            mode: MediaTrackSelectionMode::Auto,
            track_id: None,
        }
    }

    pub fn disabled() -> Self {
        Self {
            mode: MediaTrackSelectionMode::Disabled,
            track_id: None,
        }
    }

    pub fn track(track_id: impl Into<String>) -> Self {
        Self {
            mode: MediaTrackSelectionMode::Track,
            track_id: Some(track_id.into()),
        }
    }
}

impl Default for MediaTrackSelection {
    fn default() -> Self {
        Self::auto()
    }
}

impl Default for MediaAbrPolicy {
    fn default() -> Self {
        Self {
            mode: MediaAbrMode::Auto,
            track_id: None,
            max_bit_rate: None,
            max_width: None,
            max_height: None,
        }
    }
}

impl Default for MediaTrackSelectionSnapshot {
    fn default() -> Self {
        Self {
            video: MediaTrackSelection::auto(),
            audio: MediaTrackSelection::auto(),
            subtitle: MediaTrackSelection::disabled(),
            abr_policy: MediaAbrPolicy::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackState {
    Idle,
    Loading,
    Ready,
    Playing,
    Paused,
    Stopped,
}

#[derive(Debug, Clone)]
pub struct DecodedVideoFrame {
    pub presentation_time: Duration,
    pub width: u32,
    pub height: u32,
    pub bytes_per_row: u32,
    pub pixel_format: VideoPixelFormat,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoPixelFormat {
    Rgba8888,
    Yuv420p,
}

/// Minimal subtitle styling options.
///
/// The stable cross-platform contract is intentionally small: font scale and
/// visibility. Per-cue typography, animation, and layout remain platform- or
/// content-specific concerns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MediaSubtitleStyle {
    /// Text scale factor relative to the platform default. `1.0` keeps the
    /// platform default; `0.0` is treated as `1.0`.
    pub font_scale: f32,
    /// Whether subtitle rendering is visible.
    pub visible: bool,
}

impl Default for MediaSubtitleStyle {
    fn default() -> Self {
        Self {
            font_scale: 1.0,
            visible: true,
        }
    }
}

impl MediaSubtitleStyle {
    /// Builds a style with the given font scale and visibility enabled.
    pub fn with_scale(font_scale: f32) -> Self {
        Self {
            font_scale,
            visible: true,
        }
    }
}

fn classify_media_source_kind(uri: &str) -> MediaSourceKind {
    if is_loopback_http_uri(uri)
        || uri.starts_with("file://")
        || uri.starts_with("content://")
        || is_likely_local_file_path(uri)
    {
        MediaSourceKind::Local
    } else {
        MediaSourceKind::Remote
    }
}

fn classify_media_source_protocol(uri: &str) -> MediaSourceProtocol {
    let lower = uri.to_ascii_lowercase();
    let lower_without_fragment = lower
        .split_once('#')
        .map(|(path, _)| path)
        .unwrap_or(lower.as_str());
    let lower_path = lower_without_fragment
        .split_once('?')
        .map(|(path, _)| path)
        .unwrap_or(lower_without_fragment);

    if is_loopback_http_uri(uri) {
        return MediaSourceProtocol::Progressive;
    }

    if lower.starts_with("file://") {
        return MediaSourceProtocol::File;
    }

    if lower.starts_with("content://") {
        return MediaSourceProtocol::Content;
    }

    if is_likely_local_file_path(uri) {
        return MediaSourceProtocol::File;
    }

    if lower.starts_with("rtmp://") || lower.starts_with("rtmps://") {
        return MediaSourceProtocol::Rtmp;
    }

    if lower.starts_with("rtsp://") || lower.starts_with("rtsps://") {
        return MediaSourceProtocol::Rtsp;
    }

    if lower_path.ends_with(".m3u8") {
        return MediaSourceProtocol::Hls;
    }

    if lower_path.ends_with(".mpd") {
        return MediaSourceProtocol::Dash;
    }

    if lower.starts_with("http://") || lower.starts_with("https://") {
        return MediaSourceProtocol::Progressive;
    }

    MediaSourceProtocol::Unknown
}

fn is_loopback_http_uri(uri: &str) -> bool {
    let Ok(parsed) = Url::parse(uri) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    match parsed.host() {
        Some(Host::Domain(host)) => host.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

fn is_likely_local_file_path(uri: &str) -> bool {
    if uri.is_empty() {
        return false;
    }

    if uri.starts_with('/') || uri.starts_with("./") || uri.starts_with("../") {
        return true;
    }

    if uri.starts_with("\\\\") || uri.starts_with(".\\") || uri.starts_with("..\\") {
        return true;
    }

    let bytes = uri.as_bytes();
    if bytes.len() >= 3
        && bytes[1] == b':'
        && bytes[0].is_ascii_alphabetic()
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        return true;
    }

    !uri.contains("://") && !uri.starts_with("content:")
}

#[cfg(test)]
mod tests {
    use super::{
        MediaAbrMode, MediaSource, MediaSourceKind, MediaSourceProtocol, MediaSubtitleStyle,
        MediaTrackSelection, MediaTrackSelectionMode, MediaTrackSelectionSnapshot,
    };

    #[test]
    fn classifies_local_sources() {
        let file_source = MediaSource::new("file:///tmp/video.mp4");
        assert_eq!(file_source.kind(), MediaSourceKind::Local);
        assert_eq!(file_source.protocol(), MediaSourceProtocol::File);

        let content_source = MediaSource::new("content://media/external/video/1");
        assert_eq!(content_source.kind(), MediaSourceKind::Local);
        assert_eq!(content_source.protocol(), MediaSourceProtocol::Content);

        let unix_path = MediaSource::new("/tmp/video.mp4");
        assert_eq!(unix_path.kind(), MediaSourceKind::Local);
        assert_eq!(unix_path.protocol(), MediaSourceProtocol::File);

        let relative_path = MediaSource::new("fixtures/video.mp4");
        assert_eq!(relative_path.kind(), MediaSourceKind::Local);
        assert_eq!(relative_path.protocol(), MediaSourceProtocol::File);

        let loopback = MediaSource::new("http://127.0.0.1:49152/normalized.mp4");
        assert_eq!(loopback.kind(), MediaSourceKind::Local);
        assert_eq!(loopback.protocol(), MediaSourceProtocol::Progressive);
    }

    #[test]
    fn classifies_remote_streaming_sources() {
        let hls = MediaSource::new("https://example.com/master.m3u8");
        assert_eq!(hls.kind(), MediaSourceKind::Remote);
        assert_eq!(hls.protocol(), MediaSourceProtocol::Hls);

        let dash = MediaSource::new("https://example.com/manifest.mpd");
        assert_eq!(dash.protocol(), MediaSourceProtocol::Dash);

        let hls_with_query = MediaSource::new("https://example.com/master.m3u8?token=abc");
        assert_eq!(hls_with_query.protocol(), MediaSourceProtocol::Hls);

        let dash_with_fragment =
            MediaSource::new("https://example.com/manifest.mpd#representation");
        assert_eq!(dash_with_fragment.protocol(), MediaSourceProtocol::Dash);

        let progressive = MediaSource::new("https://example.com/video.mp4");
        assert_eq!(progressive.protocol(), MediaSourceProtocol::Progressive);
    }

    #[test]
    fn loopback_http_classification_uses_the_parsed_host() {
        for uri in [
            "http://localhost/video.mp4",
            "https://user@localhost:49152/video.mp4",
            "http://127.0.0.2/video.mp4",
            "http://[::1]:49152/video.mp4",
        ] {
            assert_eq!(
                MediaSource::new(uri).kind(),
                MediaSourceKind::Local,
                "{uri}"
            );
        }

        for uri in [
            "http://localhost:80@evil.example/video.mp4",
            "http://localhost.example/video.mp4",
            "ftp://localhost/video.mp4",
        ] {
            assert_eq!(
                MediaSource::new(uri).kind(),
                MediaSourceKind::Remote,
                "{uri}"
            );
        }
    }

    #[test]
    fn classifies_live_streaming_protocols() {
        let rtmp = MediaSource::new("rtmp://example.com/live/stream");
        assert_eq!(rtmp.protocol(), MediaSourceProtocol::Rtmp);

        let rtmps = MediaSource::new("rtmps://example.com/live/stream");
        assert_eq!(rtmps.protocol(), MediaSourceProtocol::Rtmp);

        let rtsp = MediaSource::new("rtsp://example.com/live/stream");
        assert_eq!(rtsp.protocol(), MediaSourceProtocol::Rtsp);

        let flv = MediaSource::new("https://example.com/video/movie.flv");
        assert_eq!(flv.protocol(), MediaSourceProtocol::Progressive);

        let flv_with_query = MediaSource::new("https://example.com/video/movie.flv?token=abc");
        assert_eq!(flv_with_query.protocol(), MediaSourceProtocol::Progressive);
    }

    #[test]
    fn subtitle_style_defaults_and_helpers() {
        let default = MediaSubtitleStyle::default();
        assert_eq!(default.font_scale, 1.0);
        assert!(default.visible);

        let scaled = MediaSubtitleStyle::with_scale(1.5);
        assert_eq!(scaled.font_scale, 1.5);
        assert!(scaled.visible);
    }

    #[test]
    fn track_selection_helpers_build_expected_modes() {
        assert_eq!(
            MediaTrackSelection::auto().mode,
            MediaTrackSelectionMode::Auto
        );
        assert_eq!(
            MediaTrackSelection::disabled().mode,
            MediaTrackSelectionMode::Disabled
        );

        let selected = MediaTrackSelection::track("video-main");
        assert_eq!(selected.mode, MediaTrackSelectionMode::Track);
        assert_eq!(selected.track_id.as_deref(), Some("video-main"));
    }

    #[test]
    fn default_track_selection_snapshot_starts_in_auto_mode() {
        let snapshot = MediaTrackSelectionSnapshot::default();

        assert_eq!(snapshot.video.mode, MediaTrackSelectionMode::Auto);
        assert_eq!(snapshot.audio.mode, MediaTrackSelectionMode::Auto);
        assert_eq!(snapshot.subtitle.mode, MediaTrackSelectionMode::Disabled);
        assert_eq!(snapshot.abr_policy.mode, MediaAbrMode::Auto);
    }
}
