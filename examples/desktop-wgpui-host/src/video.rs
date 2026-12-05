use std::sync::{Arc, Mutex, mpsc::Receiver};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use player_host_desktop::MpvWindowVideo;
use player_render_wgpu::{HdrPrimaries, HdrTransfer, VideoFrameTexture};
use wgpui::WgpuSurfaceHandle;

use crate::probe::Measurements;

pub fn dimensions(frame: &VideoFrameTexture) -> (u32, u32) {
    match frame {
        VideoFrameTexture::Rgba(f) => (f.width, f.height),
        VideoFrameTexture::Hdr(f) => (f.width, f.height),
        VideoFrameTexture::Yuv420p(f) => (f.width, f.height),
    }
}

/// The worker owns uploads. Waiting for the UI compositor never blocks its event loop.
pub fn run(
    surface: WgpuSurfaceHandle,
    output: MpvWindowVideo,
    first: VideoFrameTexture,
    ready: Receiver<()>,
    measurements: Arc<Mutex<Measurements>>,
) -> Result<()> {
    let mut gpu = VideoPass::new(surface.device(), surface.format());
    let mut next = Some(first);
    while !surface.is_closed() {
        if let Some(frame) = next.take() {
            let Some(target) = surface.back_buffer_view() else {
                break;
            };
            gpu.draw(&surface, &target, &frame)?;
            surface.present();
            surface.wait_for_present();
            if surface.is_closed() {
                break;
            }
            let consumed = Instant::now();
            measurements
                .lock()
                .unwrap()
                .consumed(consumed, &frame, output.replaced_frames());
        }
        match ready.recv_timeout(Duration::from_millis(200)) {
            Ok(()) => next = output.take_frame()?,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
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
            hdr: pipeline("hdr_to_sdr"),
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Vesper SDR tone map"),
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
    ) -> Result<()> {
        let (width, height) = dimensions(frame);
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
                // The stock window is SDR: use the same one-white headroom as Vesper's SDR path.
                queue.write_buffer(
                    &self.uniform,
                    0,
                    [transfer, primaries, 1., 1.]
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
