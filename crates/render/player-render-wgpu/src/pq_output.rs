use crate::pipeline::create_pipeline;
use crate::shaders::RGBA_VIDEO_SHADER;

/// Composites video and controls in linear light before the final HDR10 swapchain encoding.
pub(super) struct PqOutput {
    pub scene: wgpu::TextureView,
    binding: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
}

/// Encode linear BT.709 display-white units (203 nits) into BT.2100 PQ.
pub const ENCODE_PQ_WGSL: &str = r#"
fn encode_display_pq(scene: vec3<f32>) -> vec3<f32> {
    let bt2020 = mat3x3<f32>(vec3<f32>(0.627404,0.069097,0.016391),
        vec3<f32>(0.329283,0.919540,0.088013), vec3<f32>(0.043313,0.011362,0.895595)) * scene;
    let p = pow(clamp(bt2020 * (203.0 / 10000.0), vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2610.0 / 16384.0));
    let pq = pow((3424.0/4096.0 + (2413.0/128.0)*p) / (1.0 + (2392.0/128.0)*p), vec3<f32>(2523.0/32.0));
    return pq;
}
"#;

const ENCODE: &str = r#"
@fragment
fn fs_encode_pq(input: VertexOutput) -> @location(0) vec4<f32> {
    let rgb = textureLoad(video_texture, vec2<i32>(input.position.xy), 0).rgb;
    return vec4<f32>(encode_display_pq(rgb), 1.0);
}
"#;

impl PqOutput {
    pub fn new(
        device: &wgpu::Device,
        config: &wgpu::SurfaceConfiguration,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
    ) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("linear HDR composition"),
            size: crate::upload::extent_from_size(config.width, config.height),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let scene = texture.create_view(&Default::default());
        let binding = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("linear HDR scene"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&scene),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("linear scene to BT.2100 PQ"),
            source: wgpu::ShaderSource::Wgsl(
                [RGBA_VIDEO_SHADER, ENCODE_PQ_WGSL, ENCODE].concat().into(),
            ),
        });
        let pipeline = create_pipeline(
            device,
            &pipeline_layout,
            &shader,
            config.format,
            None,
            "PQ window encoding",
            "fs_encode_pq",
        );
        Self {
            scene,
            binding,
            pipeline,
        }
    }

    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("PQ output"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.binding, &[]);
        pass.draw(0..3, 0..1);
    }
}
