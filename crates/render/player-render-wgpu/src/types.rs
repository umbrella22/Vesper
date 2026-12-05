#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSurfaceConfig {
    pub width: u32,
    pub height: u32,
}

impl Default for RenderSurfaceConfig {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderMode {
    #[default]
    Fit,
    Fill,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct RgbaVideoFrame {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Yuv420pVideoFrame {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdrTransfer {
    Pq,
    Hlg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdrPrimaries {
    Bt2020,
    Bt709,
    DisplayP3,
}

/// Full-range transfer-encoded RGBA, with four native-endian 16-bit channels per pixel.
#[derive(Debug, Clone)]
pub struct HdrVideoFrame {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
    pub transfer: HdrTransfer,
    pub primaries: HdrPrimaries,
}

#[derive(Debug, Clone)]
pub enum VideoFrameTexture {
    Rgba(RgbaVideoFrame),
    Hdr(HdrVideoFrame),
    Yuv420p(Yuv420pVideoFrame),
}

#[derive(Debug, Clone)]
pub struct RgbaOverlayFrame {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderFrameOutcome {
    Presented,
    Timeout,
    Occluded,
    SurfaceReconfigured,
}
