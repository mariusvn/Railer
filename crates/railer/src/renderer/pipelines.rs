use anyhow::anyhow;
use bytemuck::{Pod, Zeroable};

use super::model::Vertex;
use super::passes::{COLOR_FORMAT, DEPTH_FORMAT};
use super::shaders::{ShaderFile, ShaderSources};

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

/// What the pipelines expect to be given. Fixed, so that a reloaded shader that needs something else
/// is refused when its pipeline is created, and not in the middle of a frame.
pub struct BindGroupLayouts {
    pub scene: wgpu::BindGroupLayout,
    /// The input image of a full-screen pass.
    pub input_image: wgpu::BindGroupLayout,
}

impl BindGroupLayouts {
    pub fn new(device: &wgpu::Device, scene_uniforms_size: wgpu::BufferSize) -> Self {
        let create_layout = |label, visibility, ty| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility,
                    ty,
                    count: None,
                }],
            })
        };
        Self {
            scene: create_layout(
                "scene",
                wgpu::ShaderStages::VERTEX_FRAGMENT,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: Some(scene_uniforms_size),
                },
            ),
            input_image: create_layout(
                "input image",
                wgpu::ShaderStages::FRAGMENT,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
        }
    }
}

pub struct Pipelines {
    pub single_sided_mesh: wgpu::RenderPipeline,
    pub double_sided_mesh: wgpu::RenderPipeline,
    pub ground: wgpu::RenderPipeline,
    pub safety_net: wgpu::RenderPipeline,
    pub agx_tone_mapping: wgpu::RenderPipeline,
    pub clamp_tone_mapping: wgpu::RenderPipeline,
}

impl Pipelines {
    /// Reports a broken shader as an error, where wgpu would otherwise stop the game.
    // shortcut: compiles everything when one shader changes, compile only its pipelines once a
    // reload takes more than a moment.
    pub fn compile(
        device: &wgpu::Device,
        layouts: &BindGroupLayouts,
        display_format: wgpu::TextureFormat,
        sources: &ShaderSources,
    ) -> anyhow::Result<Self> {
        let validation_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal_scope = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let pipelines = Self::create(device, layouts, display_format, sources);
        let internal_error = pollster::block_on(internal_scope.pop());
        let validation_error = pollster::block_on(validation_scope.pop());
        match validation_error.or(internal_error) {
            Some(error) => Err(anyhow!("{error}")),
            None => Ok(pipelines),
        }
    }

    fn create(
        device: &wgpu::Device,
        layouts: &BindGroupLayouts,
        display_format: wgpu::TextureFormat,
        sources: &ShaderSources,
    ) -> Self {
        let create_module = |shader: &ShaderFile| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(shader.name),
                source: wgpu::ShaderSource::Wgsl(shader.source.clone()),
            })
        };
        let create_layout = |label, bind_group_layout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(bind_group_layout)],
                immediate_size: 0,
            })
        };

        let scene_shader = create_module(&sources.scene);
        let scene_layout = create_layout("scene", &layouts.scene);
        let create_scene_pipeline =
            |label: &str,
             vertex_entry_point: &str,
             fragment_entry_point: &str,
             vertex_buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
             cull_mode: Option<wgpu::Face>| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&scene_layout),
                    vertex: wgpu::VertexState {
                        module: &scene_shader,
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
                        module: &scene_shader,
                        entry_point: Some(fragment_entry_point),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[Some(COLOR_FORMAT.into())],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
        let mesh_buffers = [Some(VERTEX_LAYOUT), Some(DRAW_INSTANCE_LAYOUT)];

        let fullscreen_shader = create_module(&sources.fullscreen);
        let fullscreen_layout = create_layout("full screen", &layouts.input_image);
        let create_fullscreen_pipeline =
            |shader: &wgpu::ShaderModule,
             fragment_entry_point: &str,
             output_format: wgpu::TextureFormat| {
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(fragment_entry_point),
                    layout: Some(&fullscreen_layout),
                    vertex: wgpu::VertexState {
                        module: &fullscreen_shader,
                        entry_point: Some("vertex_fullscreen"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: shader,
                        entry_point: Some(fragment_entry_point),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[Some(output_format.into())],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
        let safety_net_shader = create_module(&sources.safety_net);
        let tone_mapping_shader = create_module(&sources.tone_mapping);

        Self {
            single_sided_mesh: create_scene_pipeline(
                "single-sided mesh",
                "vertex_mesh",
                "fragment_mesh",
                &mesh_buffers,
                Some(wgpu::Face::Back),
            ),
            double_sided_mesh: create_scene_pipeline(
                "double-sided mesh",
                "vertex_mesh",
                "fragment_mesh",
                &mesh_buffers,
                None,
            ),
            ground: create_scene_pipeline("ground", "vertex_ground", "fragment_ground", &[], None),
            safety_net: create_fullscreen_pipeline(
                &safety_net_shader,
                "fragment_safety_net",
                COLOR_FORMAT,
            ),
            agx_tone_mapping: create_fullscreen_pipeline(
                &tone_mapping_shader,
                "fragment_agx",
                display_format,
            ),
            clamp_tone_mapping: create_fullscreen_pipeline(
                &tone_mapping_shader,
                "fragment_clamp",
                display_format,
            ),
        }
    }
}
