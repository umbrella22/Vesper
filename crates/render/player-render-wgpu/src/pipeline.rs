pub(crate) fn create_pipeline(
    device: &wgpu::Device,
    pipeline_layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    surface_format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    label: &str,
    fragment_entry: &str,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(pipeline_layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(crate) struct VideoPipelines {
    pub rgba: wgpu::RenderPipeline,
    pub yuv: wgpu::RenderPipeline,
    pub hdr: wgpu::RenderPipeline,
    pub overlay: wgpu::RenderPipeline,
}

impl VideoPipelines {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        rgba: &wgpu::BindGroupLayout,
        yuv: &wgpu::BindGroupLayout,
        color: &wgpu::BindGroupLayout,
    ) -> Self {
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let rgba_layout = layout(&[Some(rgba)]);
        let yuv_layout = layout(&[Some(yuv)]);
        let hdr_layout = layout(&[Some(rgba), Some(color)]);
        let shader = |source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let rgb = shader(crate::hdr::video_shader());
        let yuv = shader(crate::shaders::YUV420P_VIDEO_SHADER.into());
        Self {
            rgba: create_pipeline(
                device,
                &rgba_layout,
                &rgb,
                format,
                None,
                "RGBA video",
                "fs_main",
            ),
            yuv: create_pipeline(
                device,
                &yuv_layout,
                &yuv,
                format,
                None,
                "YUV video",
                "fs_main",
            ),
            hdr: create_pipeline(
                device,
                &hdr_layout,
                &rgb,
                format,
                None,
                "HDR video",
                "fs_hdr",
            ),
            overlay: create_pipeline(
                device,
                &rgba_layout,
                &rgb,
                format,
                Some(wgpu::BlendState::ALPHA_BLENDING),
                "SDR overlay",
                "fs_main",
            ),
        }
    }
}
