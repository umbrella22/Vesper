use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, Result};
use wgpu::util::DeviceExt;

#[test]
#[ignore = "requires a native GPU adapter for HDR pixel readback"]
fn pq_video_reaches_the_composited_output_above_reference_white() -> Result<()> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let config = wgpu::SurfaceConfiguration {
        format: wgpu::TextureFormat::Rgb10a2Unorm,
        color_space: wgpu::SurfaceColorSpace::Bt2100Pq,
        width: 2,
        height: 1,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 2,
        alpha_mode: wgpu::CompositeAlphaMode::Auto,
        view_formats: vec![],
    };
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(crate::hdr::video_shader().into()),
    });
    let attributes = [Some(wgpu::ColorTargetState {
        format: wgpu::TextureFormat::Rgba16Float,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_hdr"),
            compilation_options: Default::default(),
            targets: &attributes,
        }),
        multiview_mask: None,
        cache: None,
    });
    // Explicit layouts can be reused for the resolve pass; auto layouts are private to their pipeline.
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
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
    let sampler = device.create_sampler(&Default::default());
    let output = crate::pq_output::PqOutput::new(&device, &config, &layout, &sampler);
    let size = crate::upload::extent_from_size(2, 1);
    let (input, samples) = crate::upload::create_rgba_texture_and_bind_group(
        &device,
        &pipeline.get_bind_group_layout(0),
        &sampler,
        size,
        config.format,
        "10-bit test samples",
    );
    // 100 and 1000 nits, independently encoded in ST 2084 (10-bit full range).
    let pixels = [520u32, 769]
        .map(|code| (code | (code << 10) | (code << 20)).to_le_bytes())
        .concat();
    queue.write_texture(
        input.as_image_copy(),
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(8),
            rows_per_image: None,
        },
        size,
    );
    let params = crate::hdr::parameters(
        crate::HdrTransfer::Pq,
        crate::HdrPrimaries::Bt2020,
        &Default::default(),
        config.color_space,
    );
    let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &params.map(f32::to_ne_bytes).concat(),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let uniforms = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(1),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: config.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &output.scene,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &samples, &[]);
        pass.set_bind_group(1, &uniforms, &[]);
        pass.draw(0..3, 0..1);
    }
    output.encode(&mut encoder, &target.create_view(&Default::default()));
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: None,
            },
        },
        size,
    );
    let submission = queue.submit([encoder.finish()]);
    let (tx, rx) = mpsc::sync_channel(1);
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
    device.poll(wgpu::PollType::Wait {
        submission_index: submission,
        timeout: Some(Duration::from_secs(5)),
    })?;
    rx.recv_timeout(Duration::from_secs(1))
        .context("GPU readback timed out")??;
    let view = readback.slice(..).get_mapped_range()?;
    let pixels: Vec<_> = view[..8]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| u32::from_le_bytes(*bytes) & 1023)
        .collect();
    assert!(pixels[0].abs_diff(520) <= 3, "100-nit patch: {pixels:?}");
    assert!(
        pixels[1] > 680 && pixels[1] <= 769,
        "HDR highlight lost: {pixels:?}"
    );
    Ok(())
}
