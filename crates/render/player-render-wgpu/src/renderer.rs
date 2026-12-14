use std::sync::Arc;

use anyhow::{Context, Result};
use winit::dpi::PhysicalSize;
use winit::window::Window;

use crate::pipeline::VideoPipelines;
use crate::types::{
    DisplayRect, RenderFrameOutcome, RenderMode, RgbaOverlayFrame, VideoFrameTexture,
    Yuv420pVideoFrame,
};
use crate::types::{HdrPrimaries, HdrTransfer};
use crate::upload::{
    UploadedVideoFrame, create_rgba_texture_and_bind_group, create_yuv420p_textures_and_bind_group,
    extent_from_size, write_plane_texture,
};
use crate::validation::{
    TextureInputLimits, validate_rgba_upload, validate_texture_dimensions, validate_yuv420p_upload,
};
use crate::viewport::compute_display_rect;
use crate::window::{preferred_backend_label, preferred_backends, preferred_surface_format};

pub struct VideoRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    texture_input_limits: TextureInputLimits,
    rgba_texture_bind_group_layout: wgpu::BindGroupLayout,
    yuv420p_texture_bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    adapter: wgpu::Adapter,
    pipelines: VideoPipelines,
    pq_output: Option<crate::pq_output::PqOutput>,
    color_layout: wgpu::BindGroupLayout,
    color_group: wgpu::BindGroup,
    color_uniform: wgpu::Buffer,
    input_color: Option<(HdrTransfer, HdrPrimaries)>,
    color_params: Option<[f32; 4]>,
    video_binding: UploadedVideoFrame,
    overlay_bind_group: Option<wgpu::BindGroup>,
    overlay_texture: Option<wgpu::Texture>,
    overlay_texture_size: Option<wgpu::Extent3d>,
    video_frame_size: (u32, u32),
    render_mode: RenderMode,
    video_viewport: Option<DisplayRect>,
}

impl VideoRenderer {
    pub async fn new(window: Arc<Window>, frame_size: (u32, u32)) -> Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: preferred_backends(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let surface = instance
            .create_surface(window.clone())
            .context("failed to create wgpu surface")?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                apply_limit_buckets: false,
            })
            .await
            .with_context(|| {
                format!(
                    "failed to request a {} wgpu adapter",
                    preferred_backend_label()
                )
            })?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Vesper device"),
                required_features: adapter.features() & wgpu::Features::TEXTURE_FORMAT_16BIT_NORM,
                required_limits: wgpu::Limits::default(),
                default_queue: wgpu::QueueDescriptor::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await
            .context("failed to request a wgpu device")?;

        let initial_size = window.inner_size();
        let initial_width = initial_size.width.max(1);
        let initial_height = initial_size.height.max(1);
        let device_limits = device.limits();
        let texture_input_limits = TextureInputLimits::for_device(
            device_limits.max_texture_dimension_2d,
            device_limits.max_buffer_size,
        );
        validate_texture_dimensions(
            "initial render surface",
            initial_width,
            initial_height,
            texture_input_limits.max_dimension_2d,
        )?;
        let capabilities = surface.get_capabilities(&adapter);
        let default_format = preferred_surface_format(&capabilities.formats);
        let (format, color_space) = match default_format {
            Some(format) => (format, wgpu::SurfaceColorSpace::Auto),
            None if capabilities
                .color_spaces(wgpu::TextureFormat::Rgb10a2Unorm)
                .contains(wgpu::SurfaceColorSpaces::BT2100_PQ) =>
            {
                (
                    wgpu::TextureFormat::Rgb10a2Unorm,
                    wgpu::SurfaceColorSpace::Bt2100Pq,
                )
            }
            None => anyhow::bail!("window offers no supported SDR or PQ surface"),
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space,
            width: initial_width,
            height: initial_height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            desired_maximum_frame_latency: 2,
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let rgba_texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("rgba texture bind group layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let yuv420p_texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("yuv420p texture bind group layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let color_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HDR color parameters"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let color_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HDR display uniforms"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let color_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &color_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: color_uniform.as_entire_binding(),
            }],
        });
        let pipelines = VideoPipelines::new(
            &device,
            composition_format(&config),
            &rgba_texture_bind_group_layout,
            &yuv420p_texture_bind_group_layout,
            &color_layout,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("texture sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        validate_texture_dimensions(
            "initial video frame",
            frame_size.0,
            frame_size.1,
            texture_input_limits.max_dimension_2d,
        )?;
        let video_texture_size = extent_from_size(1, 1);
        let (video_texture, video_bind_group) = create_rgba_texture_and_bind_group(
            &device,
            &rgba_texture_bind_group_layout,
            &sampler,
            video_texture_size,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            "video texture",
        );

        let pq_output = (config.color_space == wgpu::SurfaceColorSpace::Bt2100Pq).then(|| {
            crate::pq_output::PqOutput::new(
                &device,
                &config,
                &rgba_texture_bind_group_layout,
                &sampler,
            )
        });
        Ok(Self {
            pq_output,
            surface,
            device,
            queue,
            config,
            texture_input_limits,
            rgba_texture_bind_group_layout,
            yuv420p_texture_bind_group_layout,
            sampler,
            adapter,
            pipelines,
            color_layout,
            color_group,
            color_uniform,
            input_color: None,
            color_params: None,
            video_binding: UploadedVideoFrame::Rgba {
                bind_group: video_bind_group,
                texture: video_texture,
                texture_size: video_texture_size,
            },
            overlay_bind_group: None,
            overlay_texture: None,
            overlay_texture_size: None,
            video_frame_size: frame_size,
            render_mode: RenderMode::Fit,
            video_viewport: None,
        })
    }

    pub fn set_render_mode(&mut self, render_mode: RenderMode) {
        self.render_mode = render_mode;
    }

    pub fn set_video_viewport(&mut self, viewport: Option<DisplayRect>) {
        self.video_viewport = viewport;
    }

    pub fn render_mode(&self) -> RenderMode {
        self.render_mode
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) -> Result<()> {
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        validate_texture_dimensions(
            "render surface",
            size.width,
            size.height,
            self.texture_input_limits.max_dimension_2d,
        )?;

        self.config.width = size.width;
        self.config.height = size.height;
        self.update_pq_output();
        self.surface.configure(&self.device, &self.config);
        Ok(())
    }

    pub fn video_display_rect(&self) -> DisplayRect {
        let viewport = self.video_viewport.unwrap_or(DisplayRect {
            x: 0,
            y: 0,
            width: self.config.width,
            height: self.config.height,
        });
        let mut rect = compute_display_rect(
            viewport.width,
            viewport.height,
            self.video_frame_size.0,
            self.video_frame_size.1,
            self.render_mode,
        );
        rect.x = rect.x.saturating_add(viewport.x);
        rect.y = rect.y.saturating_add(viewport.y);
        rect
    }

    pub fn upload_frame(&mut self, frame: &VideoFrameTexture) -> Result<()> {
        let color = match frame {
            VideoFrameTexture::Hdr(frame) => Some((frame.transfer, frame.primaries)),
            _ => None,
        };
        if color != self.input_color {
            self.input_color = color;
            self.refresh_display_color();
        }
        match frame {
            VideoFrameTexture::Rgba(frame) => self.upload_packed_frame(
                frame.width,
                frame.height,
                &frame.bytes,
                wgpu::TextureFormat::Rgba8UnormSrgb,
            ),
            VideoFrameTexture::Hdr(frame) => {
                if self
                    .device
                    .features()
                    .contains(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM)
                {
                    self.upload_packed_frame(
                        frame.width,
                        frame.height,
                        &frame.bytes,
                        wgpu::TextureFormat::Rgba16Unorm,
                    )
                } else {
                    let layout = crate::validation::packed_texture_layout(
                        "RGBA16 video",
                        frame.width,
                        frame.height,
                        8,
                        self.texture_input_limits,
                    )?;
                    anyhow::ensure!(
                        frame.bytes.len() == layout.expected_len,
                        "invalid RGBA16 video payload length"
                    );
                    let packed = crate::hdr::pack_hdr_rgb10(&frame.bytes);
                    self.upload_packed_frame(
                        frame.width,
                        frame.height,
                        &packed,
                        wgpu::TextureFormat::Rgb10a2Unorm,
                    )
                }
            }
            VideoFrameTexture::Yuv420p(frame) => self.upload_yuv420p_video_frame(frame),
        }
    }

    /// Returns whether a change in monitor, HDR mode or headroom requires a repaint.
    pub fn refresh_display_color(&mut self) -> bool {
        if self.input_color.is_none() && !self.extended_output() {
            return false;
        }
        let caps = self.surface.get_capabilities(&self.adapter);
        let info = self.surface.display_hdr_info(&self.adapter);
        let linear = caps
            .color_spaces(wgpu::TextureFormat::Rgba16Float)
            .contains(wgpu::SurfaceColorSpaces::EXTENDED_SRGB_LINEAR);
        let pq = caps
            .color_spaces(wgpu::TextureFormat::Rgb10a2Unorm)
            .contains(wgpu::SurfaceColorSpaces::BT2100_PQ);
        let mut space = self.input_color.map_or(wgpu::SurfaceColorSpace::Auto, |_| {
            crate::hdr::output_space(&info, linear, pq)
        });
        let format = match space {
            wgpu::SurfaceColorSpace::ExtendedSrgbLinear => wgpu::TextureFormat::Rgba16Float,
            wgpu::SurfaceColorSpace::Bt2100Pq => wgpu::TextureFormat::Rgb10a2Unorm,
            _ => match preferred_surface_format(&caps.formats) {
                Some(format) => format,
                None if pq => {
                    space = wgpu::SurfaceColorSpace::Bt2100Pq;
                    wgpu::TextureFormat::Rgb10a2Unorm
                }
                None => return false,
            },
        };
        let changed = self.config.color_space != space || self.config.format != format;
        if changed {
            self.config.format = format;
            self.config.color_space = space;
            self.surface.configure(&self.device, &self.config);
            self.update_pq_output();
            self.pipelines = VideoPipelines::new(
                &self.device,
                composition_format(&self.config),
                &self.rgba_texture_bind_group_layout,
                &self.yuv420p_texture_bind_group_layout,
                &self.color_layout,
            );
        }
        if let Some((transfer, primaries)) = self.input_color {
            let params = crate::hdr::parameters(transfer, primaries, &info, space);
            if changed || self.color_params != Some(params) {
                self.queue.write_buffer(
                    &self.color_uniform,
                    0,
                    &params.map(f32::to_ne_bytes).concat(),
                );
                self.color_params = Some(params);
                tracing::info!(?transfer, ?primaries, surface = ?self.config.format, color_space = ?self.config.color_space, headroom = params[2], "desktop HDR output");
                return true;
            }
        } else {
            self.color_params = None;
        }
        changed
    }

    pub fn extended_output(&self) -> bool {
        self.config.color_space.is_hdr()
    }

    fn update_pq_output(&mut self) {
        self.pq_output =
            (self.config.color_space == wgpu::SurfaceColorSpace::Bt2100Pq).then(|| {
                crate::pq_output::PqOutput::new(
                    &self.device,
                    &self.config,
                    &self.rgba_texture_bind_group_layout,
                    &self.sampler,
                )
            });
    }

    fn upload_packed_frame(
        &mut self,
        width: u32,
        height: u32,
        bytes: &[u8],
        format: wgpu::TextureFormat,
    ) -> Result<()> {
        let pixel_bytes = if format == wgpu::TextureFormat::Rgba16Unorm {
            8
        } else {
            4
        };
        let layout = crate::validation::packed_texture_layout(
            "packed video",
            width,
            height,
            pixel_bytes,
            self.texture_input_limits,
        )?;
        anyhow::ensure!(
            bytes.len() == layout.expected_len,
            "invalid packed video payload length"
        );
        let size = extent_from_size(layout.width, layout.height);
        let needs_recreate = !matches!(
            &self.video_binding,
            UploadedVideoFrame::Rgba { texture_size, texture, .. } if *texture_size == size && texture.format() == format
        );
        if needs_recreate {
            let (texture, bind_group) = create_rgba_texture_and_bind_group(
                &self.device,
                &self.rgba_texture_bind_group_layout,
                &self.sampler,
                size,
                format,
                "video texture",
            );
            self.video_binding = UploadedVideoFrame::Rgba {
                bind_group,
                texture,
                texture_size: size,
            };
        }

        let UploadedVideoFrame::Rgba { texture, .. } = &self.video_binding else {
            anyhow::bail!("renderer RGBA binding was not installed before upload");
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(layout.bytes_per_row),
                rows_per_image: Some(layout.height),
            },
            size,
        );
        self.video_frame_size = (layout.width, layout.height);
        Ok(())
    }

    fn upload_yuv420p_video_frame(&mut self, frame: &Yuv420pVideoFrame) -> Result<()> {
        let layout = validate_yuv420p_upload(
            "YUV420p video frame",
            frame.width,
            frame.height,
            frame.bytes.len(),
            self.texture_input_limits,
        )?;
        let y_size = extent_from_size(layout.width, layout.height);
        let uv_size = extent_from_size(layout.uv_width, layout.uv_height);

        let needs_recreate = !matches!(
            &self.video_binding,
            UploadedVideoFrame::Yuv420p {
                y_size: current_y_size,
                uv_size: current_uv_size,
                ..
            } if *current_y_size == y_size && *current_uv_size == uv_size
        );
        if needs_recreate {
            let (y_texture, u_texture, v_texture, bind_group) =
                create_yuv420p_textures_and_bind_group(
                    &self.device,
                    &self.yuv420p_texture_bind_group_layout,
                    &self.sampler,
                    y_size,
                    uv_size,
                    "yuv420p video texture",
                    "yuv420p video texture bind group",
                );
            self.video_binding = UploadedVideoFrame::Yuv420p {
                bind_group,
                y_texture,
                u_texture,
                v_texture,
                y_size,
                uv_size,
            };
        }

        let UploadedVideoFrame::Yuv420p {
            y_texture,
            u_texture,
            v_texture,
            ..
        } = &self.video_binding
        else {
            anyhow::bail!("renderer YUV420p binding was not installed before upload");
        };

        let y_plane = &frame.bytes[..layout.y_plane_len];
        let u_plane = &frame.bytes[layout.y_plane_len..layout.y_plane_len + layout.uv_plane_len];
        let v_plane = &frame.bytes[layout.y_plane_len + layout.uv_plane_len..layout.expected_len];

        write_plane_texture(&self.queue, y_texture, y_plane, layout.width, layout.height);
        write_plane_texture(
            &self.queue,
            u_texture,
            u_plane,
            layout.uv_width,
            layout.uv_height,
        );
        write_plane_texture(
            &self.queue,
            v_texture,
            v_plane,
            layout.uv_width,
            layout.uv_height,
        );
        self.video_frame_size = (layout.width, layout.height);
        Ok(())
    }

    pub fn upload_overlay(&mut self, overlay: &RgbaOverlayFrame) -> Result<()> {
        let layout = validate_rgba_upload(
            "RGBA overlay",
            overlay.width,
            overlay.height,
            overlay.bytes.len(),
            self.texture_input_limits,
        )?;
        let size = extent_from_size(layout.width, layout.height);
        if self.overlay_texture_size != Some(size) {
            let (texture, bind_group) = create_rgba_texture_and_bind_group(
                &self.device,
                &self.rgba_texture_bind_group_layout,
                &self.sampler,
                size,
                wgpu::TextureFormat::Rgba8UnormSrgb,
                "overlay texture",
            );
            self.overlay_texture = Some(texture);
            self.overlay_bind_group = Some(bind_group);
            self.overlay_texture_size = Some(size);
        }

        if let Some(texture) = self.overlay_texture.as_ref() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &overlay.bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(layout.bytes_per_row),
                    rows_per_image: Some(layout.height),
                },
                size,
            );
            Ok(())
        } else {
            anyhow::bail!("renderer overlay binding was not installed before upload");
        }
    }

    pub fn clear_overlay(&mut self) {
        self.overlay_bind_group = None;
        self.overlay_texture = None;
        self.overlay_texture_size = None;
    }

    pub fn render(&mut self) -> Result<()> {
        self.render_with_outcome().map(|_| ())
    }

    pub fn render_with_outcome(&mut self) -> Result<RenderFrameOutcome> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout => {
                return Ok(RenderFrameOutcome::Timeout);
            }
            wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(RenderFrameOutcome::Occluded);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Ok(RenderFrameOutcome::SurfaceReconfigured);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                anyhow::bail!("surface texture acquisition failed with validation error");
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("video renderer command encoder"),
            });

        {
            let color_attachment = Some(wgpu::RenderPassColorAttachment {
                view: self.pq_output.as_ref().map_or(&view, |out| &out.scene),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.02,
                        g: 0.02,
                        b: 0.03,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            });
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("video renderer pass"),
                color_attachments: &[color_attachment],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            let video_rect = self.video_display_rect();
            match &self.video_binding {
                UploadedVideoFrame::Rgba { bind_group, .. } => {
                    if self.input_color.is_some() {
                        render_pass.set_pipeline(&self.pipelines.hdr);
                        render_pass.set_bind_group(1, &self.color_group, &[]);
                    } else {
                        render_pass.set_pipeline(&self.pipelines.rgba);
                    }
                    render_pass.set_bind_group(0, bind_group, &[]);
                }
                UploadedVideoFrame::Yuv420p { bind_group, .. } => {
                    render_pass.set_pipeline(&self.pipelines.yuv);
                    render_pass.set_bind_group(0, bind_group, &[]);
                }
            }
            render_pass.set_viewport(
                video_rect.x as f32,
                video_rect.y as f32,
                video_rect.width.max(1) as f32,
                video_rect.height.max(1) as f32,
                0.0,
                1.0,
            );
            render_pass.draw(0..3, 0..1);

            if let (Some(bind_group), Some(size)) =
                (self.overlay_bind_group.as_ref(), self.overlay_texture_size)
            {
                render_pass.set_pipeline(&self.pipelines.overlay);
                render_pass.set_bind_group(0, bind_group, &[]);
                render_pass.set_viewport(
                    0.0,
                    0.0,
                    self.config.width as f32,
                    self.config.height as f32,
                    0.0,
                    1.0,
                );
                if size.width > 0 && size.height > 0 {
                    render_pass.draw(0..3, 0..1);
                }
            }
        }

        if let Some(output) = &self.pq_output {
            output.encode(&mut encoder, &view);
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        Ok(RenderFrameOutcome::Presented)
    }
}

fn composition_format(config: &wgpu::SurfaceConfiguration) -> wgpu::TextureFormat {
    if config.color_space == wgpu::SurfaceColorSpace::Bt2100Pq {
        wgpu::TextureFormat::Rgba16Float
    } else {
        config.format
    }
}
