//! Fog lit by the sun and the sky, with the shadows of the scene in it. It is computed in a coarse
//! grid in front of the camera, which the other shaders read with the haze.
//!
//! Shader modules: fog_scattering.wgsl after all that lights the scene, and fog_accumulation.wgsl
//! after common.wgsl and fog_grid.wgsl.

use bytemuck::{Pod, Zeroable};

use super::fullscreen_pass::create_bind_group;
use super::timings::PassTimer;

const FOG_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SCATTERING_WORKGROUP_SIZE: u32 = 4;
const ACCUMULATION_WORKGROUP_SIZE: u32 = 8;
/// Share of each new image. About the last twenty images count.
const WINDOW_WEIGHT: f32 = 0.1;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FogUniforms {
    current_weight: f32,
    history_scale: f32,
    padding: [f32; 2],
}

pub struct FogPipelines {
    scattering: wgpu::ComputePipeline,
    accumulation: wgpu::ComputePipeline,
}

/// The last image of the window with fog.
#[derive(Clone, Copy)]
struct FogHistory {
    grid: usize,
    frame_index: u32,
    exposure: f32,
}

pub struct VolumetricFog {
    uniform_buffer: wgpu::Buffer,
    scattering_layout: wgpu::BindGroupLayout,
    accumulation_layout: wgpu::BindGroupLayout,
    /// The one being written, and that of the previous image.
    scattering_grids: [wgpu::TextureView; 2],
    /// Columns, rows and slices.
    grid_size: [u32; 3],
    history: Option<FogHistory>,
}

pub struct FogPass<'a> {
    pub pipelines: &'a FogPipelines,
    pub frame_bind_group: &'a wgpu::BindGroup,
    pub atmosphere_bind_group: &'a wgpu::BindGroup,
    pub shadow_bind_group: &'a wgpu::BindGroup,
    pub frame_index: u32,
    pub exposure: f32,
    /// False for a screenshot, which must not depend on the previous images.
    pub is_window: bool,
    /// Read by shaders/weather_light.wgsl.
    pub output: &'a wgpu::TextureView,
    pub timer: Option<PassTimer<'a>>,
}

impl VolumetricFog {
    pub fn new(device: &wgpu::Device, grid_size: [u32; 3]) -> Self {
        let create_layout = |label, types: &[wgpu::BindingType]| {
            let entries: Vec<_> = (0..)
                .zip(types)
                .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: *ty,
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let uniforms = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let read_grid = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D3,
            multisampled: false,
        };
        let written_grid = wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: FOG_FORMAT,
            view_dimension: wgpu::TextureViewDimension::D3,
        };
        let [width, height, depth_or_array_layers] = grid_size;
        let create_grid = || {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("fog scattering"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: FOG_FORMAT,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fog"),
                size: size_of::<FogUniforms>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            scattering_layout: create_layout(
                "fog scattering",
                &[uniforms, read_grid, written_grid],
            ),
            accumulation_layout: create_layout("fog accumulation", &[read_grid, written_grid]),
            scattering_grids: [create_grid(), create_grid()],
            grid_size,
            history: None,
        }
    }

    /// The first module is for the scattering, and the second one for the accumulation.
    pub fn create_pipelines(
        &self,
        device: &wgpu::Device,
        [frame_layout, atmosphere_layout, shadow_layout]: [&wgpu::BindGroupLayout; 3],
        [scattering_module, accumulation_module]: [&wgpu::ShaderModule; 2],
    ) -> FogPipelines {
        let create_pipeline = |module, entry_point, layouts: &[&wgpu::BindGroupLayout]| {
            let layouts: Vec<_> = layouts.iter().map(|layout| Some(*layout)).collect();
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry_point),
                bind_group_layouts: &layouts,
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&layout),
                module,
                entry_point: Some(entry_point),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        FogPipelines {
            scattering: create_pipeline(
                scattering_module,
                "compute_scattering",
                &[
                    frame_layout,
                    atmosphere_layout,
                    shadow_layout,
                    &self.scattering_layout,
                ],
            ),
            accumulation: create_pipeline(
                accumulation_module,
                "accumulate_fog",
                &[frame_layout, &self.accumulation_layout],
            ),
        }
    }

    /// To be called when the camera jumps somewhere else.
    pub fn forget_history(&mut self) {
        self.history = None;
    }

    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pass: FogPass<'_>,
    ) {
        // The grid of the last window image is never overwritten by a screenshot.
        let written = self.history.map_or(0, |history| 1 - history.grid);
        let usable_history = self.history.filter(|history| {
            pass.is_window && history.frame_index.wrapping_add(1) == pass.frame_index
        });
        let uniforms = FogUniforms {
            current_weight: usable_history.map_or(1.0, |_| WINDOW_WEIGHT),
            history_scale: usable_history.map_or(1.0, |history| pass.exposure / history.exposure),
            padding: [0.0; 2],
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        let written_grid = &self.scattering_grids[written];
        let scattering_bind_group = create_bind_group(
            device,
            "fog scattering",
            &self.scattering_layout,
            &[
                self.uniform_buffer.as_entire_binding(),
                wgpu::BindingResource::TextureView(&self.scattering_grids[1 - written]),
                wgpu::BindingResource::TextureView(written_grid),
            ],
        );
        let accumulation_bind_group = create_bind_group(
            device,
            "fog accumulation",
            &self.accumulation_layout,
            &[
                wgpu::BindingResource::TextureView(written_grid),
                wgpu::BindingResource::TextureView(pass.output),
            ],
        );

        let [width, height, depth] = self.grid_size;
        // Two passes: the bind group of the atmosphere reads the grid that the second one writes.
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("fog scattering"),
            timestamp_writes: pass.timer.and_then(|timer| timer.compute(true, false)),
        });
        compute_pass.set_pipeline(&pass.pipelines.scattering);
        compute_pass.set_bind_group(0, pass.frame_bind_group, &[]);
        compute_pass.set_bind_group(1, pass.atmosphere_bind_group, &[]);
        compute_pass.set_bind_group(2, pass.shadow_bind_group, &[]);
        compute_pass.set_bind_group(3, &scattering_bind_group, &[]);
        compute_pass.dispatch_workgroups(
            width.div_ceil(SCATTERING_WORKGROUP_SIZE),
            height.div_ceil(SCATTERING_WORKGROUP_SIZE),
            depth.div_ceil(SCATTERING_WORKGROUP_SIZE),
        );
        drop(compute_pass);

        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("fog accumulation"),
            timestamp_writes: pass.timer.and_then(|timer| timer.compute(false, true)),
        });
        compute_pass.set_pipeline(&pass.pipelines.accumulation);
        compute_pass.set_bind_group(0, pass.frame_bind_group, &[]);
        compute_pass.set_bind_group(1, &accumulation_bind_group, &[]);
        compute_pass.dispatch_workgroups(
            width.div_ceil(ACCUMULATION_WORKGROUP_SIZE),
            height.div_ceil(ACCUMULATION_WORKGROUP_SIZE),
            1,
        );
        drop(compute_pass);

        if pass.is_window {
            self.history = Some(FogHistory {
                grid: written,
                frame_index: pass.frame_index,
                exposure: pass.exposure,
            });
        }
    }
}
