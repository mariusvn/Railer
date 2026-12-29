//! Chooses what each view draws: the camera, and each shadow map. A compute shader tests every record
//! of the draw groups and writes the draw commands of the visible ones, without changing their
//! order.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Vec2, Vec3, Vec4};

use super::draw_group::{DrawGroup, DrawRecord};
use super::frame_uniforms::GridPosition;
use super::fullscreen_pass::create_bind_group;
use super::pipelines::BindGroupLayouts;
use super::shadows::MOST_CASCADES;
use super::static_mesh::Frustum;

/// The camera, then the cascades.
pub const VIEW_COUNT: usize = 1 + MOST_CASCADES;
pub const CAMERA_VIEW: usize = 0;
/// For `DrawRecord::views`, which has one bit per view.
pub const IN_CAMERA: u32 = 1 << CAMERA_VIEW;
pub const IN_EVERY_VIEW: u32 = (1 << VIEW_COUNT) - 1;
/// Views culled at the same time. Must match shaders/culling.wgsl.
const VIEWS_PER_BATCH: usize = 4;

/// Pixels across. What is smaller on the screen is not drawn.
const LEAST_SIZE_ON_SCREEN: f32 = 0.5;

/// Must match shaders/culling.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct CullView {
    /// Normals pointing inwards, and the distance from the camera to each plane.
    planes: [Vec4; 5],
    camera_cell: IVec3,
    /// Of the view, among `VIEW_COUNT`.
    index: u32,
    camera_offset: Vec3,
    /// Metres. Smaller objects are left out: a fixed radius, plus one for each metre of distance.
    least_radius: f32,
    least_radius_per_metre: f32,
    padding: [u32; 3],
}

impl CullView {
    pub fn camera(
        frustum: &Frustum,
        camera: &GridPosition,
        vertical_field_of_view: f32,
        resolution: Vec2,
    ) -> Self {
        let pixel_size_at_one_metre = 2.0 * (vertical_field_of_view * 0.5).tan() / resolution.y;
        Self {
            planes: frustum.planes(),
            camera_cell: camera.cell,
            index: CAMERA_VIEW as u32,
            camera_offset: camera.offset,
            least_radius: 0.0,
            least_radius_per_metre: LEAST_SIZE_ON_SCREEN * 0.5 * pixel_size_at_one_metre,
            padding: [0; 3],
        }
    }

    /// Without what is smaller than a texel.
    pub fn cascade(
        cascade: usize,
        volume: &Frustum,
        camera: &GridPosition,
        texel_size: f32,
    ) -> Self {
        Self {
            planes: volume.planes(),
            camera_cell: camera.cell,
            index: (1 + cascade) as u32,
            camera_offset: camera.offset,
            least_radius: texel_size * 0.5,
            least_radius_per_metre: 0.0,
            padding: [0; 3],
        }
    }

    pub fn index(&self) -> usize {
        self.index as usize
    }

    pub fn position(&self) -> GridPosition {
        GridPosition {
            cell: self.camera_cell,
            offset: self.camera_offset,
        }
    }

    /// The same test as `is_visible` in shaders/culling.wgsl.
    pub fn shows(&self, record: &DrawRecord) -> bool {
        let center = record.sphere_center_from(&self.position());
        let radius = record.sphere_radius;
        record.index_count > 0
            && (record.views >> self.index) & 1 != 0
            && radius >= self.least_radius + self.least_radius_per_metre * center.length()
            && self
                .planes
                .iter()
                .all(|plane| plane.truncate().dot(center) + plane.w >= -radius)
    }
}

/// To be created again when the shaders change.
pub struct CullingPipelines {
    test_visibility: wgpu::ComputePipeline,
    compact_draws: wgpu::ComputePipeline,
}

impl CullingPipelines {
    pub fn new(
        device: &wgpu::Device,
        layouts: &BindGroupLayouts,
        module: &wgpu::ShaderModule,
    ) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("culling"),
            bind_group_layouts: &[Some(&layouts.cull_batch), Some(&layouts.draw_group)],
            immediate_size: 0,
        });
        let create_pipeline = |entry_point| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&layout),
                module,
                entry_point: Some(entry_point),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        Self {
            test_visibility: create_pipeline("test_visibility"),
            compact_draws: create_pipeline("compact_draws"),
        }
    }
}

/// Views that are culled together. Each batch is written once per submission.
#[derive(Clone, Copy)]
pub enum ViewBatch {
    Camera,
    ShadowMaps,
}

struct BatchUniforms {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

pub struct Culling {
    /// False when the graphics card cannot count its draws by itself.
    pub is_on_gpu: bool,
    /// One per `ViewBatch`.
    batches: [BatchUniforms; 2],
}

impl Culling {
    pub fn new(device: &wgpu::Device, layouts: &BindGroupLayouts) -> Self {
        let is_on_gpu = device
            .features()
            .contains(wgpu::Features::MULTI_DRAW_INDIRECT_COUNT);
        if !is_on_gpu {
            log::warn!("this graphics card cannot count its draws: culling on the processor");
        }
        Self {
            is_on_gpu,
            batches: std::array::from_fn(|_| {
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("culled views"),
                    size: size_of::<[CullView; VIEWS_PER_BATCH]>() as wgpu::BufferAddress,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                BatchUniforms {
                    bind_group: create_bind_group(
                        device,
                        "culled views",
                        &layouts.cull_batch,
                        &[buffer.as_entire_binding()],
                    ),
                    buffer,
                }
            }),
        }
    }

    /// Before the render passes that draw these views.
    #[expect(
        clippy::too_many_arguments,
        reason = "each one comes from a different place"
    )]
    pub fn encode(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &CullingPipelines,
        groups: &mut [DrawGroup],
        batch: ViewBatch,
        views: &[CullView],
        timestamp_writes: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        // Also begun without any work, for its timestamps.
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("culling"),
            timestamp_writes,
        });
        if !self.is_on_gpu {
            for group in groups {
                group.cull_on_processor(queue, views);
            }
            return;
        }
        let batch = &self.batches[batch as usize];
        queue.write_buffer(&batch.buffer, 0, bytemuck::cast_slice(views));
        compute_pass.set_bind_group(0, &batch.bind_group, &[]);
        for pipeline in [&pipelines.test_visibility, &pipelines.compact_draws] {
            compute_pass.set_pipeline(pipeline);
            for group in groups.iter().filter(|group| group.word_count() > 0) {
                compute_pass.set_bind_group(1, group.bind_group(), &[]);
                compute_pass.dispatch_workgroups(group.word_count() as u32, views.len() as u32, 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use glam::{DVec3, Mat3, Quat};

    use super::*;

    #[test]
    fn views_have_the_layout_of_the_shader() {
        assert_eq!(std::mem::offset_of!(CullView, camera_cell), 80);
        assert_eq!(std::mem::offset_of!(CullView, least_radius), 108);
        assert_eq!(size_of::<CullView>(), 128);
    }

    #[test]
    fn far_from_the_origin_only_what_can_be_seen_is_drawn() {
        let camera_position = DVec3::new(748_000.25, 3.5, -6_260_000.75);
        let camera = GridPosition::new(camera_position);
        let record_at = |offset: DVec3, sphere_radius: f32, views: u32| {
            let place = GridPosition::new(camera_position + offset);
            DrawRecord {
                sphere_center: place.offset.to_array(),
                sphere_radius,
                index_count: 3,
                views,
                cell: place.cell.to_array(),
                ..DrawRecord::zeroed()
            }
        };

        let frustum = Frustum::new(Quat::IDENTITY, FRAC_PI_2, 1.0);
        let view = CullView::camera(&frustum, &camera, FRAC_PI_2, Vec2::splat(1000.0));
        let ahead = record_at(DVec3::NEG_Z * 100.0, 1.0, IN_CAMERA);
        assert!(view.shows(&ahead));
        assert!(
            ahead
                .sphere_center_from(&camera)
                .abs_diff_eq(Vec3::NEG_Z * 100.0, 1e-5)
        );
        assert!(!view.shows(&record_at(DVec3::Z * 100.0, 1.0, IN_CAMERA)));
        // A quarter of a pixel across, then one pixel.
        assert!(!view.shows(&record_at(DVec3::NEG_Z * 100.0, 0.025, IN_CAMERA)));
        assert!(view.shows(&record_at(DVec3::NEG_Z * 100.0, 0.1, IN_CAMERA)));
        assert!(!view.shows(&DrawRecord::zeroed()));

        let volume = Frustum::orthographic(Mat3::IDENTITY, Vec3::ZERO, Vec3::splat(50.0));
        let view = CullView::cascade(0, &volume, &camera, 0.1);
        // Towards the sun, far beyond the volume.
        assert!(view.shows(&record_at(DVec3::Z * 900.0, 1.0, IN_EVERY_VIEW)));
        assert!(!view.shows(&record_at(DVec3::NEG_Z * 900.0, 1.0, IN_EVERY_VIEW)));
        assert!(!view.shows(&record_at(DVec3::ZERO, 1.0, IN_CAMERA)));
        assert!(!view.shows(&record_at(DVec3::ZERO, 0.04, IN_EVERY_VIEW)));
    }
}
