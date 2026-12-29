//! Local exposure: brightens the dark parts of the image and dims the bright ones, so that the cab
//! and the landscape are both readable. See shaders/local_exposure.wgsl.
//!
//! The automatic exposure is chosen before, and does not depend on it.

use bytemuck::{Pod, Zeroable};

use super::fullscreen_pass::{FullscreenPass, create_bind_group};
use super::passes::COLOR_FORMAT;
use super::timings::PassTimer;

/// Height of the image in cells.
const CELL_ROWS: u32 = 18;
// These must match shaders/local_exposure.wgsl.
const BIN_COUNT: u32 = 16;
const FILL_WORKGROUP_SIZE: u32 = 8;
const BLUR_WORKGROUP_SIZE: u32 = 4;

/// From 0, where nothing changes, to 1.
#[derive(Clone, Copy)]
pub struct LocalExposureSettings {
    pub shadows: f32,
    pub highlights: f32,
    /// Stops chosen by the player, which this must not take back.
    pub compensation: f32,
}

impl LocalExposureSettings {
    pub fn is_neutral(self) -> bool {
        self.shadows <= 0.0 && self.highlights <= 0.0
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LocalExposureUniforms {
    shadows: f32,
    highlights: f32,
    cell_size: u32,
    compensation: f32,
}

pub struct LocalExposurePipelines {
    pub fill: wgpu::ComputePipeline,
    pub blur: wgpu::ComputePipeline,
    pub apply: wgpu::RenderPipeline,
}

struct Grid {
    size: wgpu::Extent3d,
    filled: wgpu::TextureView,
    blurred: wgpu::TextureView,
}

pub struct LocalExposure {
    uniform_buffer: wgpu::Buffer,
    sampler: wgpu::Sampler,
    grid_layout: wgpu::BindGroupLayout,
    apply_layout: wgpu::BindGroupLayout,
    grid: Option<Grid>,
}

impl LocalExposure {
    pub fn new(device: &wgpu::Device) -> Self {
        let create_layout = |visibility, last_type| {
            let image_type = |view_dimension| wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension,
                multisampled: false,
            };
            let types = [
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                image_type(wgpu::TextureViewDimension::D2),
                image_type(wgpu::TextureViewDimension::D3),
                last_type,
            ];
            let entries: Vec<_> = (0..)
                .zip(types)
                .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility,
                    ty,
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("local exposure"),
                entries: &entries,
            })
        };
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("local exposure"),
                size: size_of::<LocalExposureUniforms>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("local exposure"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            grid_layout: create_layout(
                wgpu::ShaderStages::COMPUTE,
                wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: COLOR_FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D3,
                },
            ),
            apply_layout: create_layout(
                wgpu::ShaderStages::FRAGMENT,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
            grid: None,
        }
    }

    /// Of the last step, which is a full-screen pass.
    pub fn apply_layout(&self) -> &wgpu::BindGroupLayout {
        &self.apply_layout
    }

    /// `module` holds local_exposure_grid.wgsl, after local_exposure.wgsl.
    pub fn create_grid_pipeline(
        &self,
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        entry_point: &str,
    ) -> wgpu::ComputePipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("local exposure"),
            bind_group_layouts: &[Some(&self.grid_layout)],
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
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "each one comes from a different place"
    )]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &LocalExposurePipelines,
        color: &wgpu::TextureView,
        settings: LocalExposureSettings,
        output: &wgpu::TextureView,
        timer: Option<PassTimer<'_>>,
    ) {
        let image_size = color.texture().size();
        let cell_size = image_size.height.div_ceil(CELL_ROWS);
        let uniforms = LocalExposureUniforms {
            shadows: settings.shadows,
            highlights: settings.highlights,
            cell_size,
            compensation: settings.compensation,
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        let grid_size = wgpu::Extent3d {
            width: image_size.width.div_ceil(cell_size),
            height: image_size.height.div_ceil(cell_size),
            depth_or_array_layers: BIN_COUNT,
        };
        let grid = match self.grid.take() {
            Some(grid) if grid.size == grid_size => grid,
            _ => Grid::new(device, grid_size),
        };
        let bind = |layout, source, last_resource| {
            create_bind_group(
                device,
                "local exposure",
                layout,
                &[
                    self.uniform_buffer.as_entire_binding(),
                    wgpu::BindingResource::TextureView(color),
                    wgpu::BindingResource::TextureView(source),
                    last_resource,
                ],
            )
        };
        // The first step reads no grid, but one must still be bound.
        let fill_bind_group = bind(
            &self.grid_layout,
            &grid.blurred,
            wgpu::BindingResource::TextureView(&grid.filled),
        );
        let blur_bind_group = bind(
            &self.grid_layout,
            &grid.filled,
            wgpu::BindingResource::TextureView(&grid.blurred),
        );
        let apply_bind_group = bind(
            &self.apply_layout,
            &grid.blurred,
            wgpu::BindingResource::Sampler(&self.sampler),
        );

        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("local exposure grid"),
            timestamp_writes: timer.and_then(|timer| timer.compute(true, false)),
        });
        compute_pass.set_pipeline(&pipelines.fill);
        compute_pass.set_bind_group(0, &fill_bind_group, &[]);
        compute_pass.dispatch_workgroups(
            grid_size.width.div_ceil(FILL_WORKGROUP_SIZE),
            grid_size.height.div_ceil(FILL_WORKGROUP_SIZE),
            1,
        );
        compute_pass.set_pipeline(&pipelines.blur);
        compute_pass.set_bind_group(0, &blur_bind_group, &[]);
        compute_pass.dispatch_workgroups(
            grid_size.width.div_ceil(BLUR_WORKGROUP_SIZE),
            grid_size.height.div_ceil(BLUR_WORKGROUP_SIZE),
            BIN_COUNT.div_ceil(BLUR_WORKGROUP_SIZE),
        );
        drop(compute_pass);

        FullscreenPass {
            label: "local exposure",
            pipeline: &pipelines.apply,
            bind_groups: &[&apply_bind_group],
            outputs: &[output],
            timestamp_writes: timer.and_then(|timer| timer.render(false, true)),
        }
        .encode(encoder);
        self.grid = Some(grid);
    }
}

impl Grid {
    fn new(device: &wgpu::Device, size: wgpu::Extent3d) -> Self {
        let create_view = || {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("local exposure grid"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: COLOR_FORMAT,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            size,
            filled: create_view(),
            blurred: create_view(),
        }
    }
}
