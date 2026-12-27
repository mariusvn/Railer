use bytemuck::{Pod, Zeroable};

use super::DEPTH_FORMAT;
use super::model::Vertex;

const VERTEX_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
};

/// One drawn primitive. Read as per-instance vertex data.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct DrawInstance {
    /// From node space to axes parallel to the world, centred on the camera.
    pub transform: [[f32; 4]; 4],
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
}

const DRAW_INSTANCE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<DrawInstance>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![
        2 => Float32x4,
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x4,
        6 => Float32x3,
        7 => Float32x2,
    ],
};

pub struct Pipelines {
    pub single_sided_mesh: wgpu::RenderPipeline,
    pub double_sided_mesh: wgpu::RenderPipeline,
    pub ground: wgpu::RenderPipeline,
}

impl Pipelines {
    pub fn new(
        device: &wgpu::Device,
        frame_bind_group_layout: &wgpu::BindGroupLayout,
        color_format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("scene.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[Some(frame_bind_group_layout)],
            immediate_size: 0,
        });
        let create_pipeline = |label: &str,
                               vertex_entry_point: &str,
                               fragment_entry_point: &str,
                               vertex_buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                               cull_mode: Option<wgpu::Face>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex_entry_point),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: vertex_buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    // Reversed depth: 1 at the near plane, 0 at infinity.
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment_entry_point),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(color_format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let mesh_buffers = [Some(VERTEX_LAYOUT), Some(DRAW_INSTANCE_LAYOUT)];

        Self {
            single_sided_mesh: create_pipeline(
                "single-sided mesh",
                "vertex_mesh",
                "fragment_mesh",
                &mesh_buffers,
                Some(wgpu::Face::Back),
            ),
            double_sided_mesh: create_pipeline(
                "double-sided mesh",
                "vertex_mesh",
                "fragment_mesh",
                &mesh_buffers,
                None,
            ),
            ground: create_pipeline("ground", "vertex_ground", "fragment_ground", &[], None),
        }
    }
}
