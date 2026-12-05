#![warn(clippy::undocumented_unsafe_blocks)]
#![allow(
    clippy::result_large_err,
    reason = "Desktop host APIs return shared PlayerError values"
)]

//! Desktop playback with libmpv and shared window helpers.

mod mpv_runtime;
use anyhow::{Context, Result};
use player_render_wgpu::RenderSurfaceConfig;
use player_runtime::PlayerMediaInfo;
use std::path::Path;

pub use mpv_runtime::{
    MpvExternalSubtitle, MpvPlaybackSource, MpvSourceOptions, MpvWindowVideo,
    open_mpv_window_runtime, open_mpv_window_source,
};

pub fn normalize_desktop_host_source_uri(source: impl AsRef<str>) -> Result<String> {
    let source = source.as_ref();
    if is_remote_or_virtual_source_uri(source) {
        return Ok(source.to_owned());
    }

    canonical_desktop_host_local_path(Path::new(source))
}

pub fn canonical_desktop_host_local_path(path: &Path) -> Result<String> {
    let canonical_path = path
        .canonicalize()
        .with_context(|| format!("failed to resolve media source at {}", path.display()))?;

    Ok(canonical_path.to_string_lossy().into_owned())
}

pub fn render_config_from_media_info(media_info: &PlayerMediaInfo) -> RenderSurfaceConfig {
    media_info
        .best_video
        .as_ref()
        .map(|video| RenderSurfaceConfig {
            width: video.width.max(640),
            height: video.height.max(360),
        })
        .unwrap_or_default()
}

fn is_remote_or_virtual_source_uri(source: &str) -> bool {
    let lower = source.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower.starts_with("content://")
}
