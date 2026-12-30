//! A layer of clouds over the sky. Their shadow is in shaders/weather_model.wgsl, with their map.

use super::depth_attachment;
use super::fullscreen_pass::update_attachment;
use super::passes::{COLOR_FORMAT, DEPTH_FORMAT};

/// `module` holds clouds.wgsl, after what it needs.
pub fn create_cloud_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("clouds"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vertex_fullscreen"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            // The triangle is at infinity, like the sky: anything else hides it.
            depth_compare: Some(wgpu::CompareFunction::Equal),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fragment_clouds"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub fn encode_clouds(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    bind_groups: [&wgpu::BindGroup; 2],
    color: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
) {
    let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("clouds"),
        color_attachments: &[Some(update_attachment(color))],
        // The pipeline writes no depth. But wgpu stores even a read-only one at the end of the pass, and
        // then does not wait for it before the next image: a hazard for Vulkan.
        depth_stencil_attachment: Some(depth_attachment(depth, wgpu::LoadOp::Load)),
        timestamp_writes,
        ..Default::default()
    });
    render_pass.set_pipeline(pipeline);
    for (index, bind_group) in (0..).zip(bind_groups) {
        render_pass.set_bind_group(index, bind_group, &[]);
    }
    render_pass.draw(0..3, 0..1);
}
