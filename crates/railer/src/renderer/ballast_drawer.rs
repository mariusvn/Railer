//! Draws the ballast at three distances: real stones around the camera, a relief simulated in the
//! texture, then the plain texture. Also draws the sleepers, which end up in the texture too.

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec3, Vec4};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use super::ballast_shapes::{
    SleeperVertex, StoneVertex, build_sleeper, build_stones, read_stone_shapes,
};
use super::fullscreen_pass::create_bind_group;
use super::passes::{
    BASE_COLOR_FORMAT, DEPTH_FORMAT, MATERIAL_FORMAT, MOTION_FORMAT, NORMAL_FORMAT,
};
use super::range_allocator::RangeAllocator;
use super::scene_drawer::FrameContent;
use super::static_mesh::{Frustum, TrackPart};

// Metres from the camera. These must match shaders/ballast.wgsl.
const SLEEPER_RANGE: f32 = 250.0;
const FASTENING_RANGE: f32 = 35.0;
const STONE_RANGE: f32 = 14.0;

/// Slices of ballast with different stones, used in turns.
const STONE_VARIANT_COUNT: usize = 4;
/// Around the middle of a slice.
const SLICE_RADIUS: f32 = 2.8;
/// Metres per second between which stones get fewer: at speed, they only make the image flicker.
const THINNING_SPEEDS: (f64, f64) = (10.0, 50.0);
const LEAST_STONE_SHARE: f32 = 0.1;
/// Seconds that the measured speed takes to follow the real one.
const SPEED_SMOOTHING: f64 = 0.5;
/// Metres in one frame. Beyond, the camera did not move but jumped somewhere else.
const LARGEST_MOVEMENT: f64 = 30.0;
/// Doubles when the track gets longer.
const LEAST_CHUNK_CAPACITY: u32 = 2048;

/// A stretch of track. Positions are relative to its origin.
pub struct BedChunk {
    pub origin: DVec3,
    pub vertices: Vec<BedVertex>,
    /// Counter-clockwise seen from above.
    pub indices: Vec<u32>,
    pub sleepers: Vec<Sleeper>,
    /// Slices of ballast around the rails of a track that lies on the sleepers of another one, in a
    /// switch.
    pub shared_slices: Vec<Sleeper>,
}

impl Hash for BedChunk {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Self {
            origin,
            vertices,
            indices,
            sleepers,
            shared_slices,
        } = self;
        origin.to_array().map(f64::to_bits).hash(state);
        bytemuck::cast_slice::<BedVertex, u8>(vertices).hash(state);
        indices.hash(state);
        bytemuck::cast_slice::<Sleeper, u8>(sleepers).hash(state);
        bytemuck::cast_slice::<Sleeper, u8>(shared_slices).hash(state);
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct BedVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Metres to the left of the middle of the track, and along it.
    pub track_position: [f32; 2],
    /// Right and left ends of the sleepers around, and half of the gap between their two blocks.
    pub sleeper: [f32; 3],
}

/// A sleeper, and the slice of ballast around it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Sleeper {
    pub position: [f32; 3],
    /// Place of the origin of its chunk, set by the drawer.
    pub chunk: u32,
    /// Quaternion, from track axes to the world.
    pub orientation: [f32; 4],
    /// To the left of the middle of the track, like the next two.
    pub right_end: f32,
    pub left_end: f32,
    /// Middle of the other track of a switch, or `NO_NEIGHBOUR`.
    pub neighbour_offset: f32,
    /// Along the track, like `BedVertex::track_position`.
    pub distance: f32,
}

impl Sleeper {
    /// Metres. Too far for the stones to care.
    pub const NO_NEIGHBOUR: f32 = 1000.0;
}

const BED_VERTEX_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<BedVertex>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Float32x3,
    ],
};
const SLEEPER_VERTEX_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<SleeperVertex>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Uint32],
};
const STONE_VERTEX_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<StoneVertex>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm16x2, 2 => Unorm8x4],
};
const SLEEPER_INSTANCE_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<Sleeper>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![
        5 => Float32x3,
        6 => Uint32,
        7 => Float32x4,
        8 => Float32x4,
    ],
};

/// To be created again when the shaders change.
pub struct BallastPipelines {
    bed: wgpu::RenderPipeline,
    bed_shadow: wgpu::RenderPipeline,
    sleepers: wgpu::RenderPipeline,
    stones: wgpu::RenderPipeline,
}

/// Part of the buffers of a mesh with 16-bit indices.
struct MeshPart {
    indices: Range<u32>,
    base_vertex: i32,
}

/// The shapes that are repeated along the track.
struct RepeatedShapes {
    sleeper_vertices: wgpu::Buffer,
    sleeper_indices: wgpu::Buffer,
    concrete: Range<u32>,
    fastenings: Range<u32>,
    stone_vertices: wgpu::Buffer,
    stone_indices: wgpu::Buffer,
    /// Empty when the shapes of the stones could not be read.
    stone_variants: Vec<MeshPart>,
}

/// Of one part of the track.
struct Bed {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    sleeper_buffer: wgpu::Buffer,
    chunks: Vec<UploadedChunk>,
    /// One per chunk, among the origins.
    places: Range<u32>,
    visible: VisibleBallast,
}

/// Of the chunks of all the beds: a single write per frame.
struct ChunkOrigins {
    /// Relative to the camera.
    values: Vec<Vec4>,
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

struct UploadedChunk {
    origin: DVec3,
    /// Around its ballast, relative to the origin.
    sphere_center: Vec3,
    sphere_radius: f32,
    indices: Range<u32>,
    base_vertex: i32,
    sleepers: Range<u32>,
    /// The sleepers, then the shared slices.
    slices: Range<u32>,
    /// Relative to the origin, in the order of `slices`.
    slice_positions: Vec<Vec3>,
}

/// What the current frame draws of a bed.
#[derive(Default)]
struct VisibleBallast {
    /// Places in its list.
    chunks: Vec<usize>,
    /// Instances.
    sleepers: Vec<Range<u32>>,
    fastenings: Vec<Range<u32>>,
    /// Variant and instance.
    stones: Vec<(usize, u32)>,
}

pub struct BallastDrawer {
    chunk_layout: wgpu::BindGroupLayout,
    shapes: RepeatedShapes,
    beds: BTreeMap<TrackPart, Bed>,
    origins: ChunkOrigins,
    free_places: RangeAllocator,
    last_view: Option<(DVec3, Instant)>,
    /// Of the camera, in metres per second.
    speed: f64,
}

impl BallastDrawer {
    pub fn new(device: &wgpu::Device) -> Self {
        let chunk_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ballast chunks"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        Self {
            origins: ChunkOrigins::new(device, &chunk_layout, LEAST_CHUNK_CAPACITY),
            free_places: RangeAllocator::new(LEAST_CHUNK_CAPACITY),
            chunk_layout,
            shapes: RepeatedShapes::new(device),
            beds: BTreeMap::new(),
            last_view: None,
            speed: 0.0,
        }
    }

    /// `projection_layout` is the group 0 of the shadow maps.
    pub fn create_pipelines(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        projection_layout: &wgpu::BindGroupLayout,
        material_layout: &wgpu::BindGroupLayout,
        module: &wgpu::ShaderModule,
    ) -> BallastPipelines {
        let targets = [
            BASE_COLOR_FORMAT,
            NORMAL_FORMAT,
            MATERIAL_FORMAT,
            MOTION_FORMAT,
        ]
        .map(|format| Some(wgpu::ColorTargetState::from(format)));
        let create_pipeline =
            |label,
             first_layout,
             vertex_entry_point,
             fragment_entry_point: Option<&str>,
             buffers: &[Option<wgpu::VertexBufferLayout<'_>>]| {
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(label),
                    bind_group_layouts: &[
                        Some(first_layout),
                        Some(&self.chunk_layout),
                        Some(material_layout),
                    ],
                    immediate_size: 0,
                });
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module,
                        entry_point: Some(vertex_entry_point),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers,
                    },
                    primitive: wgpu::PrimitiveState {
                        cull_mode: fragment_entry_point.map(|_| wgpu::Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        // The shadow maps have the same format.
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::Greater),
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState::default(),
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: fragment_entry_point.map(|entry_point| wgpu::FragmentState {
                        module,
                        entry_point: Some(entry_point),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &targets,
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
        BallastPipelines {
            bed: create_pipeline(
                "ballast bed",
                frame_layout,
                "vertex_bed",
                Some("fragment_bed"),
                &[Some(BED_VERTEX_BUFFER)],
            ),
            bed_shadow: create_pipeline(
                "ballast bed shadow",
                projection_layout,
                "vertex_bed_shadow",
                None,
                &[Some(BED_VERTEX_BUFFER)],
            ),
            sleepers: create_pipeline(
                "sleepers",
                frame_layout,
                "vertex_sleeper",
                Some("fragment_sleeper"),
                &[Some(SLEEPER_VERTEX_BUFFER), Some(SLEEPER_INSTANCE_BUFFER)],
            ),
            stones: create_pipeline(
                "ballast stones",
                frame_layout,
                "vertex_stone",
                Some("fragment_stone"),
                &[Some(STONE_VERTEX_BUFFER), Some(SLEEPER_INSTANCE_BUFFER)],
            ),
        }
    }

    /// Replaces the ballast of a part of the track. An empty list removes it.
    pub fn set_chunks(&mut self, device: &wgpu::Device, part: TrackPart, chunks: &[BedChunk]) {
        if let Some(previous) = self.beds.remove(&part) {
            self.free_places.release(previous.places);
        }
        if chunks.is_empty() {
            return;
        }
        let places = loop {
            if let Some(places) = self.free_places.allocate(chunks.len() as u32) {
                break places;
            }
            // Every origin is written again before the next image.
            let capacity = self.origins.values.len() as u32;
            self.origins = ChunkOrigins::new(device, &self.chunk_layout, capacity * 2);
            self.free_places.release(capacity..capacity * 2);
        };
        self.beds.insert(part, Bed::new(device, chunks, places));
    }

    pub fn clear(&mut self) {
        for bed in std::mem::take(&mut self.beds).into_values() {
            self.free_places.release(bed.places);
        }
    }

    /// Chooses what the passes of the frame will draw.
    pub fn prepare_frame(&mut self, queue: &wgpu::Queue, content: &FrameContent<'_>) {
        let camera = &content.scene.camera;
        if content.is_remembered {
            self.measure_speed(camera.position);
        }
        if self.beds.is_empty() {
            return;
        }
        let frustum = Frustum::new(
            camera.orientation(),
            camera.vertical_field_of_view,
            content.resolution.x / content.resolution.y,
        );
        let stone_share = stone_share(self.speed);
        for bed in self.beds.values_mut() {
            let Bed {
                chunks,
                places,
                visible,
                ..
            } = bed;
            visible.clear();
            for (index, (chunk, place)) in chunks.iter().zip(places.clone()).enumerate() {
                let origin = (chunk.origin - camera.position).as_vec3();
                self.origins.values[place as usize] = origin.extend(stone_share);
                let sphere_center = origin + chunk.sphere_center;
                if content.is_material_test
                    || !frustum.touches_sphere(sphere_center, chunk.sphere_radius)
                {
                    continue;
                }
                visible.chunks.push(index);
                let distance = sphere_center.length() - chunk.sphere_radius;
                // A very short track has a bed, but no sleeper.
                if distance < SLEEPER_RANGE && !chunk.slices.is_empty() {
                    visible.sleepers.push(chunk.sleepers.clone());
                }
                if distance < FASTENING_RANGE {
                    visible.fastenings.push(chunk.slices.clone());
                }
                if distance < STONE_RANGE && !self.shapes.stone_variants.is_empty() {
                    for (instance, position) in chunk.slices.clone().zip(&chunk.slice_positions) {
                        let center = origin + *position;
                        if center.length() < STONE_RANGE + SLICE_RADIUS
                            && frustum.touches_sphere(center, SLICE_RADIUS)
                        {
                            let variant = instance as usize % self.shapes.stone_variants.len();
                            visible.stones.push((variant, instance));
                        }
                    }
                }
            }
        }
        queue.write_buffer(
            &self.origins.buffer,
            0,
            bytemuck::cast_slice(&self.origins.values),
        );
    }

    fn measure_speed(&mut self, position: DVec3) {
        let now = Instant::now();
        if let Some((last_position, last_time)) = self.last_view {
            let elapsed = now.duration_since(last_time).as_secs_f64();
            let movement = position.distance(last_position);
            if elapsed > 0.0 && movement < LARGEST_MOVEMENT {
                let progress = (elapsed / SPEED_SMOOTHING).min(1.0);
                self.speed += (movement / elapsed - self.speed) * progress;
            }
        }
        self.last_view = Some((position, now));
    }

    /// The caller sets the frame in group 0 and the materials in group 2.
    pub fn draw_geometry(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &BallastPipelines,
    ) {
        if self.beds.is_empty() {
            return;
        }
        let shapes = &self.shapes;
        render_pass.set_bind_group(1, &self.origins.bind_group, &[]);

        render_pass.set_pipeline(&pipelines.sleepers);
        render_pass.set_vertex_buffer(0, shapes.sleeper_vertices.slice(..));
        render_pass.set_index_buffer(shapes.sleeper_indices.slice(..), wgpu::IndexFormat::Uint16);
        for bed in self.beds.values() {
            // The fastenings are only seen where the sleepers are.
            if bed.visible.sleepers.is_empty() {
                continue;
            }
            render_pass.set_vertex_buffer(1, bed.sleeper_buffer.slice(..));
            for instances in &bed.visible.sleepers {
                render_pass.draw_indexed(shapes.concrete.clone(), 0, instances.clone());
            }
            for instances in &bed.visible.fastenings {
                render_pass.draw_indexed(shapes.fastenings.clone(), 0, instances.clone());
            }
        }

        let has_stones = |bed: &&Bed| !bed.visible.stones.is_empty();
        if self.beds.values().any(|bed| has_stones(&bed)) {
            render_pass.set_pipeline(&pipelines.stones);
            render_pass.set_vertex_buffer(0, shapes.stone_vertices.slice(..));
            render_pass.set_index_buffer(shapes.stone_indices.slice(..), wgpu::IndexFormat::Uint16);
            for bed in self.beds.values().filter(has_stones) {
                render_pass.set_vertex_buffer(1, bed.sleeper_buffer.slice(..));
                for &(variant, instance) in &bed.visible.stones {
                    let MeshPart {
                        indices,
                        base_vertex,
                    } = &shapes.stone_variants[variant];
                    render_pass.draw_indexed(indices.clone(), *base_vertex, instance..instance + 1);
                }
            }
        }

        render_pass.set_pipeline(&pipelines.bed);
        for bed in self.beds.values() {
            bed.draw(render_pass, bed.visible.chunks.iter().copied());
        }
    }

    /// The caller sets the projection of the shadow map in group 0 and the materials in group 2.
    pub fn draw_depth_only(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &BallastPipelines,
        volume: &Frustum,
    ) {
        if self.beds.is_empty() {
            return;
        }
        render_pass.set_pipeline(&pipelines.bed_shadow);
        render_pass.set_bind_group(1, &self.origins.bind_group, &[]);
        for bed in self.beds.values() {
            let origins = &self.origins.values[bed.places.start as usize..bed.places.end as usize];
            let casters = bed
                .chunks
                .iter()
                .zip(origins)
                .enumerate()
                .filter(|(_, (chunk, origin))| {
                    let center = origin.truncate() + chunk.sphere_center;
                    volume.touches_sphere(center, chunk.sphere_radius)
                })
                .map(|(index, _)| index);
            bed.draw(render_pass, casters);
        }
    }
}

impl VisibleBallast {
    fn clear(&mut self) {
        self.chunks.clear();
        self.sleepers.clear();
        self.fastenings.clear();
        self.stones.clear();
    }
}

impl RepeatedShapes {
    fn new(device: &wgpu::Device) -> Self {
        let create_buffer = |contents: &[u8], usage| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some("ballast shapes"),
                contents,
                usage,
            })
        };
        let sleeper = build_sleeper();
        let mut stone_vertices = Vec::new();
        let mut stone_indices = Vec::new();
        let mut stone_variants = Vec::new();
        match read_stone_shapes() {
            Ok(shapes) => {
                for variant in 0..STONE_VARIANT_COUNT {
                    let (vertices, indices) = build_stones(&shapes, variant as u64);
                    let first_index = stone_indices.len() as u32;
                    stone_variants.push(MeshPart {
                        indices: first_index..first_index + indices.len() as u32,
                        base_vertex: stone_vertices.len() as i32,
                    });
                    stone_vertices.extend(vertices);
                    stone_indices.extend(indices);
                }
            }
            Err(error) => log::error!("the ballast has no stones: {error:#}"),
        }
        Self {
            sleeper_vertices: create_buffer(
                bytemuck::cast_slice(&sleeper.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            sleeper_indices: create_buffer(
                bytemuck::cast_slice(&sleeper.indices),
                wgpu::BufferUsages::INDEX,
            ),
            concrete: 0..sleeper.concrete_index_count,
            fastenings: sleeper.concrete_index_count..sleeper.indices.len() as u32,
            stone_vertices: create_buffer(
                bytemuck::cast_slice(&stone_vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            stone_indices: create_buffer(
                bytemuck::cast_slice(&stone_indices),
                wgpu::BufferUsages::INDEX,
            ),
            stone_variants,
        }
    }
}

impl ChunkOrigins {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, capacity: u32) -> Self {
        let values = vec![Vec4::ZERO; capacity as usize];
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ballast chunks"),
            size: size_of_val(values.as_slice()) as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            bind_group: create_bind_group(
                device,
                "ballast chunks",
                layout,
                &[buffer.as_entire_binding()],
            ),
            values,
            buffer,
        }
    }
}

impl Bed {
    /// `places` has one origin for each chunk.
    fn new(device: &wgpu::Device, chunks: &[BedChunk], places: Range<u32>) -> Self {
        let mut vertices: Vec<BedVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut sleepers: Vec<Sleeper> = Vec::new();
        let mut uploaded = Vec::new();
        for (chunk, place) in chunks.iter().zip(places.clone()) {
            let positions = || {
                chunk
                    .vertices
                    .iter()
                    .map(|vertex| Vec3::from(vertex.position))
            };
            let minimum = positions().fold(Vec3::INFINITY, Vec3::min);
            let maximum = positions().fold(Vec3::NEG_INFINITY, Vec3::max);
            let sphere_center = (minimum + maximum) * 0.5;
            let first_index = indices.len() as u32;
            let base_vertex = vertices.len() as i32;
            vertices.extend(&chunk.vertices);
            indices.extend(&chunk.indices);

            let first_sleeper = sleepers.len() as u32;
            let slices = chunk.sleepers.iter().chain(&chunk.shared_slices);
            sleepers.extend(slices.clone().map(|sleeper| Sleeper {
                chunk: place,
                ..*sleeper
            }));
            uploaded.push(UploadedChunk {
                origin: chunk.origin,
                sphere_center,
                sphere_radius: positions()
                    .map(|position| position.distance(sphere_center))
                    .fold(0.0, f32::max),
                indices: first_index..indices.len() as u32,
                base_vertex,
                sleepers: first_sleeper..first_sleeper + chunk.sleepers.len() as u32,
                slices: first_sleeper..sleepers.len() as u32,
                slice_positions: slices.map(|sleeper| Vec3::from(sleeper.position)).collect(),
            });
        }

        let create_buffer = |contents: &[u8], usage| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some("ballast bed"),
                contents,
                usage,
            })
        };
        Self {
            vertex_buffer: create_buffer(
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            index_buffer: create_buffer(bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            sleeper_buffer: create_buffer(
                bytemuck::cast_slice(&sleepers),
                wgpu::BufferUsages::VERTEX,
            ),
            chunks: uploaded,
            places,
            visible: VisibleBallast::default(),
        }
    }

    /// The caller sets the pipeline. The instance number tells the shader which chunk it draws.
    fn draw(&self, render_pass: &mut wgpu::RenderPass<'_>, chunks: impl Iterator<Item = usize>) {
        let mut chunks = chunks.peekable();
        if chunks.peek().is_none() {
            return;
        }
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        for index in chunks {
            let chunk = &self.chunks[index];
            let instance = self.places.start + index as u32;
            render_pass.draw_indexed(
                chunk.indices.clone(),
                chunk.base_vertex,
                instance..instance + 1,
            );
        }
    }
}

/// How many of the stones are shown, from 0 to 1.
fn stone_share(speed: f64) -> f32 {
    let (start, end) = THINNING_SPEEDS;
    let progress = ((speed - start) / (end - start)).clamp(0.0, 1.0) as f32;
    1.0 - (1.0 - LEAST_STONE_SHARE) * progress
}
