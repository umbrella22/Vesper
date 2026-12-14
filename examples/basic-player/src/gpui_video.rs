use crate::display_cadence::DisplayCadence;
use crate::playback::SourceVideo;
use anyhow::{Context, Result, ensure};
use player_render_wgpu::{HdrPrimaries, HdrTransfer, VideoFrameTexture};
use std::sync::{Arc, Mutex, mpsc::SyncSender};
use std::time::Instant;
use wgpui::{WgpuSurfaceHandle, WgpuWindowOutput, Window};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameInfo {
    pub size: (u32, u32),
    pub color: Option<(HdrTransfer, HdrPrimaries)>,
}

impl FrameInfo {
    pub fn from_frame(frame: &VideoFrameTexture) -> Self {
        let size = match frame {
            VideoFrameTexture::Rgba(f) => (f.width, f.height),
            VideoFrameTexture::Hdr(f) => (f.width, f.height),
            VideoFrameTexture::Yuv420p(f) => (f.width, f.height),
        };
        let color = match frame {
            VideoFrameTexture::Hdr(f) => Some((f.transfer, f.primaries)),
            _ => None,
        };
        Self { size, color }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Settings {
    headroom: f32,
    space: wgpu::SurfaceColorSpace,
    refresh: Option<u32>,
    fps: Option<f64>,
}

#[derive(Clone)]
pub struct VideoStatus {
    pub info: FrameInfo,
    pub consumed: u64,
    pub replaced: u64,
    pub error: Option<String>,
}

struct Shared {
    settings: Settings,
    status: VideoStatus,
}

pub struct Video {
    pub surface: WgpuSurfaceHandle,
    signal: SyncSender<()>,
    state: Arc<Mutex<Shared>>,
    white: f32,
}

impl Drop for Video {
    fn drop(&mut self) {
        self.surface.close();
        let _ = self.signal.try_send(());
    }
}

impl Video {
    pub fn start(
        window: &Window,
        source: SourceVideo,
        first: VideoFrameTexture,
        wake: flume::Sender<()>,
    ) -> Result<Self> {
        let info = FrameInfo::from_frame(&first);
        let surface = window
            .create_wgpu_surface(info.size.0, info.size.1, wgpu::TextureFormat::Rgba16Float)
            .context("GPUI could not create the video element")?;
        let settings = Settings {
            headroom: 1.,
            space: wgpu::SurfaceColorSpace::Auto,
            refresh: None,
            fps: None,
        };
        let status = VideoStatus {
            info,
            consumed: 0,
            replaced: 0,
            error: None,
        };
        let mut video = Self {
            surface,
            signal: source.signal.clone(),
            state: Arc::new(Mutex::new(Shared { settings, status })),
            white: 1.,
        };
        video.configure(window, info, None, None)?;
        let handle = video.surface.clone();
        let state = video.state.clone();
        std::thread::Builder::new()
            .name("desktop-video-upload".into())
            .spawn(move || {
                if let Err(error) = present(&handle, source, first, &state, &wake) {
                    state.lock().unwrap_or_else(|e| e.into_inner()).status.error =
                        Some(format!("{error:#}"));
                    let _ = wake.try_send(());
                }
            })?;
        Ok(video)
    }

    pub fn status(&self) -> VideoStatus {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .status
            .clone()
    }

    pub fn configure(
        &mut self,
        window: &Window,
        info: FrameInfo,
        refresh: Option<u32>,
        fps: Option<f64>,
    ) -> Result<()> {
        let mut next = Settings {
            headroom: 1.,
            space: wgpu::SurfaceColorSpace::Auto,
            refresh,
            fps,
        };
        let mut white = 1.;
        if let Some((transfer, primaries)) = info.color
            && let Some((caps, display)) = window.wgpu_output_info()
        {
            let linear = caps
                .color_spaces(wgpu::TextureFormat::Rgba16Float)
                .contains(wgpu::SurfaceColorSpaces::EXTENDED_SRGB_LINEAR);
            let pq = caps
                .color_spaces(wgpu::TextureFormat::Rgb10a2Unorm)
                .contains(wgpu::SurfaceColorSpaces::BT2100_PQ);
            next.space = player_render_wgpu::hdr_output_space(&display, linear, pq);
            let params =
                player_render_wgpu::hdr_parameters(transfer, primaries, &display, next.space);
            next.headroom = params[2];
            white = params[3];
        }
        let previous = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .settings;
        if next.space != previous.space || white != self.white {
            let output = next
                .space
                .is_hdr()
                .then(|| output_transform(self.surface.device(), next.space, white));
            if !window.set_wgpu_output(output) {
                ensure!(
                    window.set_wgpu_output(None),
                    "could not restore SDR window output"
                );
                next.space = wgpu::SurfaceColorSpace::Auto;
                next.headroom = 1.;
                white = 1.;
            }
            self.white = white;
        }
        if previous != next {
            self.state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .settings = next;
            let _ = self.signal.try_send(());
        }
        if info.color.is_some()
            && (previous.space != next.space || previous.headroom != next.headroom)
        {
            tracing::info!(color = ?info.color, color_space = ?next.space, headroom = next.headroom, white, "desktop HDR output");
        }
        Ok(())
    }

    pub fn extended_output(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .settings
            .space
            .is_hdr()
    }
}

fn output_transform(
    device: &wgpu::Device,
    space: wgpu::SurfaceColorSpace,
    white: f32,
) -> WgpuWindowOutput {
    let (format, result) = if space == wgpu::SurfaceColorSpace::Bt2100Pq {
        (
            wgpu::TextureFormat::Rgb10a2Unorm,
            "encode_display_pq(linear)".to_owned(),
        )
    } else {
        (
            wgpu::TextureFormat::Rgba16Float,
            format!("linear * {white:?}"),
        )
    };
    let source = format!(
        "{}\n{}\nreturn vec4<f32>({}, 1.0); }}",
        player_render_wgpu::ENCODE_PQ_WGSL,
        include_str!("window_output.wgsl"),
        result
    );
    WgpuWindowOutput {
        format,
        color_space: space,
        shader: device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("desktop window output"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        }),
    }
}

fn present(
    surface: &WgpuSurfaceHandle,
    source: SourceVideo,
    mut frame: VideoFrameTexture,
    shared: &Mutex<Shared>,
    wake: &flume::Sender<()>,
) -> Result<()> {
    let mut pass = VideoPass::new(surface.device(), surface.format());
    let mut cadence = DisplayCadence::default();
    let mut previous = None;
    let mut extent = surface.size();
    let mut new_frame = true;
    loop {
        if surface.is_closed() {
            break;
        }
        let settings = shared.lock().unwrap_or_else(|e| e.into_inner()).settings;
        source.output.set_extended_output(settings.space.is_hdr());
        cadence.configure(settings.refresh, settings.fps);
        let now = Instant::now();
        // Leave faster-than-display video in mpv's single replaceable slot until due.
        if source.output.has_pending_frame()
            && cadence.ready(now)
            && let Some(latest) = source.output.take_frame()?
        {
            frame = latest;
            new_frame = true;
        }
        let repaint = previous
            .is_none_or(|p: Settings| p.space != settings.space || p.headroom != settings.headroom);
        previous = Some(settings);
        if new_frame || repaint {
            let info = FrameInfo::from_frame(&frame);
            if extent != info.size {
                surface.resize(info.size.0, info.size.1, true);
                extent = info.size;
            }
            let Some(target) = surface.back_buffer_view() else {
                break;
            };
            pass.draw(surface, &target, &frame, settings.headroom)?;
            surface.present();
            surface.wait_for_present();
            if surface.is_closed() {
                break;
            }
            let notify = {
                let mut state = shared.lock().unwrap_or_else(|e| e.into_inner());
                let notify = state.status.consumed == 0 || info != state.status.info;
                state.status.info = info;
                state.status.consumed += u64::from(new_frame);
                state.status.replaced = source.output.replaced_frames();
                notify
            };
            if notify {
                let _ = wake.try_send(());
            }
            if new_frame {
                cadence.consumed(now);
            }
            new_frame = false;
        }
        if let Some(deadline) = cadence.waiting_until.take() {
            let _ = source
                .ready
                .recv_timeout(deadline.saturating_duration_since(Instant::now()));
        } else if source.ready.recv().is_err() {
            break;
        }
    }
    Ok(())
}

struct VideoPass {
    sdr: wgpu::RenderPipeline,
    hdr: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    input: Option<(wgpu::Texture, wgpu::BindGroup)>,
}

impl VideoPass {
    fn new(device: &wgpu::Device, target: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Vesper embedded video"),
            source: wgpu::ShaderSource::Wgsl(
                [
                    player_render_wgpu::HDR_COLOR_WGSL,
                    include_str!("video.wgsl"),
                ]
                .concat()
                .into(),
            ),
        });
        let pipeline = |entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            sdr: pipeline("sdr"),
            hdr: pipeline("hdr_to_scene"),
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Vesper video tone map"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            input: None,
        }
    }

    fn draw(
        &mut self,
        surface: &WgpuSurfaceHandle,
        target: &wgpu::TextureView,
        frame: &VideoFrameTexture,
        headroom: f32,
    ) -> Result<()> {
        let (width, height) = FrameInfo::from_frame(frame).size;
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let device = surface.device();
        let queue = surface.queue();
        let (format, bytes, pipeline, binding, bpp) = match frame {
            VideoFrameTexture::Rgba(f) => {
                (wgpu::TextureFormat::Rgba8Unorm, &f.bytes, &self.sdr, 0, 4)
            }
            VideoFrameTexture::Hdr(f) => {
                let transfer = match f.transfer {
                    HdrTransfer::Pq => 0.,
                    HdrTransfer::Hlg => 1.,
                };
                let primaries = match f.primaries {
                    HdrPrimaries::Bt2020 => 0.,
                    HdrPrimaries::Bt709 => 1.,
                    HdrPrimaries::DisplayP3 => 2.,
                };
                queue.write_buffer(
                    &self.uniform,
                    0,
                    [transfer, primaries, headroom, 1.]
                        .map(f32::to_ne_bytes)
                        .as_flattened(),
                );
                (wgpu::TextureFormat::Rgba16Uint, &f.bytes, &self.hdr, 1, 8)
            }
            VideoFrameTexture::Yuv420p(_) => {
                anyhow::bail!("the libmpv window route expects packed RGB frames")
            }
        };
        let stride = width.checked_mul(bpp).context("video row overflow")?;
        ensure!(
            width > 0 && height > 0 && u64::from(stride) * u64::from(height) == bytes.len() as u64,
            "invalid packed frame dimensions"
        );
        if self
            .input
            .as_ref()
            .is_none_or(|(t, _)| t.size() != size || t.format() != format)
        {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("libmpv frame"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            let mut entries = vec![wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(&view),
            }];
            if binding == 1 {
                entries.push(wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.uniform.as_entire_binding(),
                });
            }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("libmpv frame"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            });
            self.input = Some((texture, group));
        }
        let (texture, group) = self.input.as_ref().context("missing upload texture")?;
        queue.write_texture(
            texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(height),
            },
            size,
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Vesper embedded video"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        Ok(())
    }
}
