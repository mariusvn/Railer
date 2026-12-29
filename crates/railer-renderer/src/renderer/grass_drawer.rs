//! Draws the grass around the camera, and orders the patches that come into view.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use glam::{DVec2, DVec3, Vec3, Vec4};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use super::detail_focus::DetailMetric;
use super::fullscreen_pass::create_bind_group;
use super::passes::{
    BASE_COLOR_FORMAT, DEPTH_FORMAT, MATERIAL_FORMAT, MOTION_FORMAT, NORMAL_FORMAT,
};
use super::quality::VegetationDetail;
use super::static_mesh::Frustum;
use railer_scenery::terrain::Terrain;
use railer_scenery::vegetation::{
    GRASS_LEVELS, GrassField, GrassGrower, GrassInstance, GrassPatch, MOST_BLADES,
    PatchCoordinates, TUFTS_PER_PATCH, TileGrass, grass_blades,
};

pub const LEVEL_COUNT: usize = GRASS_LEVELS.len();
/// Metres before a patch is seen, for each level: more than 0.2 s at 400 km/h.
const PATCH_MARGINS: [f64; LEVEL_COUNT] = [23.0, 25.0, 30.0, 40.0];
/// Metres more before a patch is forgotten.
const FORGETTING_MARGIN: f32 = 10.0;
/// With their margins, about 120 of each level, and 150 at the ultra quality level.
const MOST_PATCHES: usize = 704;
/// Sent to the graphics card, 20 KB each. 400 km/h needs 4 at 60 images per second.
const NEW_PATCHES_PER_FRAME: usize = 10;
/// Metres above the ground of a patch, for its tallest stems.
const TALLEST_GRASS: f32 = 1.0;
/// Metres, more than between the ground and any camera that shows grass.
const ANY_HEIGHT: f64 = 1000.0;

const INSTANCE_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<GrassInstance>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Uint32x4],
};

struct ShownPatch {
    coordinates: PatchCoordinates,
    /// Out of date when its tile has another one.
    ground: Arc<TileGrass>,
    origin: DVec3,
    height_range: f32,
    /// Sorted.
    ranks: Vec<u8>,
}

struct GrassDraw {
    level: usize,
    /// Given by the detail focus.
    distance: f32,
    instances: Range<u32>,
}

/// From where the grass is seen.
pub struct GrassView<'a> {
    pub camera: DVec3,
    pub metric: &'a DetailMetric,
    /// Whether the metric is that of a detail focus.
    pub has_focus: bool,
    pub detail: &'a VegetationDetail,
}

pub struct GrassDrawer {
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    /// Each patch has room for `TUFTS_PER_PATCH`: the shader finds its patch from its number.
    instance_buffer: wgpu::Buffer,
    origin_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    /// Of the mesh of each level, in the index buffer.
    index_ranges: [Range<u32>; LEVEL_COUNT],
    grower: GrassGrower,
    patches: Vec<Option<ShownPatch>>,
    /// Shown, or being made.
    known_patches: HashSet<PatchCoordinates>,
    ordered_count: usize,
    had_focus: bool,
    draws: Vec<GrassDraw>,
}

impl GrassDrawer {
    /// `uniform_buffer` is the one of vegetation_air.wgsl.
    pub fn new(device: &wgpu::Device, uniform_buffer: &wgpu::Buffer) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let read_only = wgpu::BufferBindingType::Storage { read_only: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass"),
            entries: &[
                entry(0, wgpu::BufferBindingType::Uniform),
                entry(1, read_only),
                entry(2, read_only),
            ],
        });
        let create_buffer = |label, size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as wgpu::BufferAddress,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let origin_buffer = create_buffer(
            "grass patches",
            MOST_PATCHES * size_of::<Vec4>(),
            wgpu::BufferUsages::STORAGE,
        );
        let blade_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("blades of grass"),
            contents: bytemuck::cast_slice(&grass_blades()),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let (indices, index_ranges) = mesh_indices();
        Self {
            bind_group: create_bind_group(
                device,
                "grass",
                &layout,
                &[
                    uniform_buffer.as_entire_binding(),
                    origin_buffer.as_entire_binding(),
                    blade_buffer.as_entire_binding(),
                ],
            ),
            layout,
            instance_buffer: create_buffer(
                "grass",
                MOST_PATCHES * TUFTS_PER_PATCH * size_of::<GrassInstance>(),
                wgpu::BufferUsages::VERTEX,
            ),
            origin_buffer,
            index_buffer: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("grass"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            index_ranges,
            grower: GrassGrower::start(),
            patches: Vec::new(),
            known_patches: HashSet::new(),
            ordered_count: 0,
            had_focus: false,
            draws: Vec::new(),
        }
    }

    /// `module` ends with grass.wgsl.
    pub fn create_pipeline(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        module: &wgpu::ShaderModule,
    ) -> wgpu::RenderPipeline {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("grass"),
            bind_group_layouts: &[Some(frame_layout), Some(&self.layout)],
            immediate_size: 0,
        });
        let targets = [
            BASE_COLOR_FORMAT,
            NORMAL_FORMAT,
            MATERIAL_FORMAT,
            MOTION_FORMAT,
        ]
        .map(|format| Some(wgpu::ColorTargetState::from(format)));
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("grass"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vertex_grass"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(INSTANCE_BUFFER)],
            },
            // Blades are seen from both sides.
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fragment_grass"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// The patches being made are not known any more: they are dropped when they come.
    pub fn clear(&mut self) {
        self.patches.clear();
        self.known_patches.clear();
        self.draws.clear();
    }

    /// Orders the patches that will soon be seen, and sends those that are ready. Once per frame.
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        view: &GrassView<'_>,
        field: &GrassField,
        terrain: &Terrain,
    ) {
        let GrassView {
            camera,
            metric,
            has_focus,
            detail,
        } = *view;
        let altitude = terrain
            .ground_height(camera.x, -camera.z)
            .map_or(0.0, |height| (camera.y - height).abs());
        let is_current = |coordinates: PatchCoordinates, ground: &Arc<TileGrass>| {
            let current = field.tile(coordinates.tile());
            current.is_some_and(|current| Arc::ptr_eq(current, ground))
        };
        for patch in &mut self.patches {
            let forgotten = patch.take_if(|known| {
                let level = known.coordinates.level;
                let farthest = farthest_order(level, detail) + FORGETTING_MARGIN;
                patch_distance(known.coordinates, camera, metric) > farthest
                    || altitude > seen_range(level, detail)
                    || !is_current(known.coordinates, &known.ground)
            });
            if let Some(forgotten) = forgotten {
                self.known_patches.remove(&forgotten.coordinates);
            }
        }

        // After a jump, or into or out of a view from the front of the train, everything is needed at
        // once.
        let is_arriving = self.known_patches.is_empty() || has_focus != self.had_focus;
        self.had_focus = has_focus;
        for level in 0..LEVEL_COUNT {
            if altitude > seen_range(level, detail) {
                continue;
            }
            let farthest = farthest_order(level, detail);
            let mut missing: Vec<(f32, PatchCoordinates)> =
                patches_around(level, camera, metric, farthest)
                    .filter(|(_, patch)| !self.known_patches.contains(patch))
                    .collect();
            missing.sort_by(|(first, _), (second, _)| first.total_cmp(second));
            for (_, patch) in missing {
                if let Some(ground) = field.tile(patch.tile()) {
                    self.known_patches.insert(patch);
                    self.ordered_count += 1;
                    self.grower.order(patch, ground);
                }
            }
        }

        let mut shown_count = 0;
        while is_arriving || shown_count < NEW_PATCHES_PER_FRAME {
            let grown = if is_arriving && self.ordered_count > 0 {
                self.grower.wait_for_grown()
            } else {
                self.grower.take_grown()
            };
            let Some(patch) = grown else { break };
            self.ordered_count = self.ordered_count.saturating_sub(1);
            if !self.known_patches.contains(&patch.coordinates) {
                continue;
            }
            if is_current(patch.coordinates, &patch.ground) {
                self.show(queue, patch);
                shown_count += 1;
            } else {
                // Its tile changed meanwhile.
                self.known_patches.remove(&patch.coordinates);
            }
        }
    }

    fn show(&mut self, queue: &wgpu::Queue, patch: GrassPatch) {
        let is_shown = |known: &Option<ShownPatch>| {
            known
                .as_ref()
                .is_some_and(|known| known.coordinates == patch.coordinates)
        };
        if self.patches.iter().any(is_shown) {
            return;
        }
        let place = self
            .patches
            .iter()
            .position(Option::is_none)
            .unwrap_or_else(|| {
                self.patches.push(None);
                self.patches.len() - 1
            });
        if place >= MOST_PATCHES {
            self.patches.pop();
            self.known_patches.remove(&patch.coordinates);
            return;
        }
        let offset = place * TUFTS_PER_PATCH * size_of::<GrassInstance>();
        queue.write_buffer(
            &self.instance_buffer,
            offset as wgpu::BufferAddress,
            bytemuck::cast_slice(&patch.instances),
        );
        self.patches[place] = Some(ShownPatch {
            coordinates: patch.coordinates,
            ground: patch.ground,
            origin: patch.origin,
            height_range: patch.height_range,
            ranks: patch
                .instances
                .iter()
                .map(|instance| instance.rank)
                .collect(),
        });
    }

    pub fn forget_draws(&mut self) {
        self.draws.clear();
    }

    /// `values` are those of `level_values`.
    pub fn prepare_frame(
        &mut self,
        queue: &wgpu::Queue,
        camera: DVec3,
        metric: &DetailMetric,
        values: &[[f32; 4]; LEVEL_COUNT],
        frustum: &Frustum,
    ) {
        self.draws.clear();
        let mut origins = vec![Vec4::ZERO; self.patches.len()];
        for (place, patch) in self.patches.iter().enumerate() {
            let Some(patch) = patch else { continue };
            let level = patch.coordinates.level;
            let origin = (patch.origin - camera).as_vec3();
            origins[place] = origin.extend(level as f32);

            let half_side = PatchCoordinates::size(level) as f32 / 2.0;
            let half_height = (patch.height_range + TALLEST_GRASS) / 2.0;
            let half_extents = Vec3::new(half_side, half_height, half_side);
            // One metre more for the tufts that stand at the edge.
            let radius = half_extents.length() + 1.0;
            let middle = origin + half_extents;
            if !frustum.touches_sphere(middle, radius) {
                continue;
            }
            let distance = patch_distance(patch.coordinates, camera, metric);
            let share = level_share(distance, values[level]);
            let count = patch
                .ranks
                .partition_point(|rank| f32::from(*rank) / 255.0 < share * 1.25);
            if count > 0 {
                let first = (place * TUFTS_PER_PATCH) as u32;
                self.draws.push(GrassDraw {
                    level,
                    distance,
                    instances: first..first + count as u32,
                });
            }
        }
        // The nearest ones hide the others.
        self.draws
            .sort_by(|first, second| first.distance.total_cmp(&second.distance));
        queue.write_buffer(&self.origin_buffer, 0, bytemuck::cast_slice(&origins));
    }

    /// The caller sets the frame in group 0.
    pub fn draw(&self, render_pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        if self.draws.is_empty() {
            return;
        }
        render_pass.set_pipeline(pipeline);
        render_pass.set_bind_group(1, &self.bind_group, &[]);
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
        render_pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
        for draw in &self.draws {
            render_pass.draw_indexed(
                self.index_ranges[draw.level].clone(),
                0,
                draw.instances.clone(),
            );
        }
    }
}

/// For the shader: metres to which a level is dense, to which it is seen, from which it is seen, and
/// segments of its blades. The distances are those of the detail focus. Speed, in metres per second,
/// only makes it less dense.
pub fn level_values(
    speed: f32,
    focus_strength: f32,
    detail: &VegetationDetail,
) -> [[f32; 4]; LEVEL_COUNT] {
    let focused_share = 1.0 + (detail.focused_grass_density - 1.0) * focus_strength;
    // A level must not end before the finer ones are dense.
    let dense_share = detail.grass_range * detail.grass_density * focused_share;
    std::array::from_fn(|index| {
        let level = &GRASS_LEVELS[index];
        [
            level.dense_range * dense_share / (1.0 + speed / level.speed_of_half),
            level.range * detail.grass_range,
            level.nearest * dense_share,
            f32::from(level.segments),
        ]
    })
}

/// Share of the tufts that are left at a distance. Never grows with it. Same as in shaders/grass.wgsl.
fn level_share(distance: f32, [dense_range, range, ..]: [f32; 4]) -> f32 {
    let thinned = (dense_range / distance.max(0.1)).min(1.0);
    thinned * ((range - distance) / (range * 0.35)).clamp(0.0, 1.0)
}

/// Metres from the camera to which a level is seen.
fn seen_range(level: usize, detail: &VegetationDetail) -> f64 {
    f64::from(GRASS_LEVELS[level].range * detail.grass_range)
}

/// Distance, given by the detail focus, to which the patches of a level are made.
fn farthest_order(level: usize, detail: &VegetationDetail) -> f32 {
    (seen_range(level, detail) + PATCH_MARGINS[level]) as f32
}

/// To its nearest place, given by the detail focus. Its height does not count.
fn patch_distance(patch: PatchCoordinates, camera: DVec3, metric: &DetailMetric) -> f32 {
    let half_side = PatchCoordinates::size(patch.level) / 2.0;
    let middle = patch.corner() + half_side - DVec2::new(camera.x, camera.z);
    metric.least_distance(
        DVec3::new(middle.x, 0.0, middle.y).as_vec3(),
        DVec3::new(half_side, ANY_HEIGHT, half_side).as_vec3(),
    )
}

/// With their distance.
fn patches_around(
    level: usize,
    camera: DVec3,
    metric: &DetailMetric,
    farthest: f32,
) -> impl Iterator<Item = (f32, PatchCoordinates)> {
    let viewer = DVec2::new(camera.x, camera.z);
    let reach = f64::from(metric.farthest_reach(farthest));
    let first = PatchCoordinates::containing(level, viewer - reach);
    let last = PatchCoordinates::containing(level, viewer + reach);
    (first.south..=last.south)
        .flat_map(move |south| {
            (first.east..=last.east).map(move |east| PatchCoordinates { level, east, south })
        })
        .map(move |patch| (patch_distance(patch, camera, metric), patch))
        .filter(move |(distance, _)| *distance <= farthest)
}

/// Of the mesh of each level: along each blade, two corners at each height, then the tip.
fn mesh_indices() -> (Vec<u16>, [Range<u32>; LEVEL_COUNT]) {
    let mut indices = Vec::new();
    let ranges = std::array::from_fn(|index| {
        let level = &GRASS_LEVELS[index];
        debug_assert!(level.blades <= MOST_BLADES);
        let first_index = indices.len() as u32;
        let vertices_per_blade = 2 * level.segments + 1;
        for blade in 0..level.blades as u16 {
            let first = blade * vertices_per_blade;
            for segment in 0..level.segments - 1 {
                let corner = first + 2 * segment;
                indices.extend([
                    corner,
                    corner + 1,
                    corner + 3,
                    corner,
                    corner + 3,
                    corner + 2,
                ]);
            }
            let tip = first + vertices_per_blade - 1;
            indices.extend([tip - 2, tip - 1, tip]);
        }
        first_index..indices.len() as u32
    });
    (indices, ranges)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::QUALITY_LEVELS;
    use crate::scene::DetailFocus;

    #[test]
    fn grass_reaches_as_far_at_any_speed_and_fades_out() {
        for quality in &QUALITY_LEVELS {
            for (speed, focus_strength) in [(0.0, 0.0), (44.0, 0.0), (44.0, 1.0), (111.0, 1.0)] {
                let levels = level_values(speed, focus_strength, &quality.vegetation);
                for values in levels {
                    let shares: Vec<f32> = (0..=400)
                        .map(|distance| level_share(distance as f32, values))
                        .collect();
                    let [_, range, ..] = values;
                    assert!(shares.is_sorted_by(|near, far| near >= far));
                    assert!(level_share(range * 0.9, values) > 0.0);
                    assert_eq!(level_share(range, values), 0.0);
                }
                // A level never ends where the next one is not dense yet.
                for pair in levels.windows(2) {
                    assert!(pair[0][1] > pair[1][2]);
                }
            }
        }
    }

    #[test]
    fn every_patch_in_view_has_room() {
        for viewer in [
            DVec3::ZERO,
            DVec3::new(7.8, 2.0, -31.3),
            DVec3::new(-499.0, 2.0, 733.0),
        ] {
            for quality in &QUALITY_LEVELS {
                let needed = [0.0, 1.0].map(|strength| {
                    let focus = DetailFocus {
                        origin: viewer,
                        strength,
                        ..DetailFocus::default()
                    };
                    let metric = DetailMetric::new(&focus, &quality.focus, viewer);
                    (0..LEVEL_COUNT)
                        .map(|level| {
                            let farthest =
                                farthest_order(level, &quality.vegetation) + FORGETTING_MARGIN;
                            patches_around(level, viewer, &metric, farthest).count()
                        })
                        .sum::<usize>()
                });
                assert!(
                    needed.iter().all(|count| *count <= MOST_PATCHES),
                    "{needed:?}"
                );
            }
        }
    }
}
