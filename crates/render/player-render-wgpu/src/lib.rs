//! WGPU software-upload presenter for desktop runtime experiments and examples.
//!
//! This crate owns desktop window/surface rendering, RGB/YUV texture uploads,
//! viewport calculation, and overlay composition for the basic-player path. It
//! is an internal desktop adapter rather than a shared native-frame pipeline
//! core: decoder, processor, frame lease, and platform-native presenter
//! lifecycle remain outside this crate.

#![deny(unsafe_code)]

mod hdr;
mod pipeline;
mod playback_ui;
mod pq_output;
mod renderer;
mod shaders;
mod types;
mod upload;
mod validation;
mod viewport;
mod window;

pub use hdr::{HDR_COLOR_WGSL, output_space as hdr_output_space, parameters as hdr_parameters};
pub use playback_ui::{
    PLAYBACK_RATES, PlaybackControl, PlaybackLayoutMetrics, PlaybackOverlayPrimitive, PlaybackRect,
    PlaybackSeekPreview, PlaybackSeekRange, PlaybackTimelineKind, PlaybackUiAction,
    PlaybackUiLayout, PlaybackUiViewModel,
};
pub use pq_output::ENCODE_PQ_WGSL;
pub use renderer::VideoRenderer;
pub use types::{
    DisplayRect, HdrPrimaries, HdrTransfer, HdrVideoFrame, RenderFrameOutcome, RenderMode,
    RenderSurfaceConfig, RgbaOverlayFrame, RgbaVideoFrame, VideoFrameTexture, Yuv420pVideoFrame,
};
pub use window::{default_window_attributes, preferred_backends};

#[cfg(test)]
mod hdr_output_test;
