//! Draws whose list changes at the same time, sorted into buckets: the draws of a bucket use the same
//! pipeline and the same buffers, so one command is enough for all of them.

use std::collections::BTreeMap;
use std::mem::offset_of;

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Vec3};
use wgpu::util::DrawIndexedIndirectArgs;

use super::culling::{CullView, VIEW_COUNT};
use super::frame_uniforms::GridPosition;
use super::fullscreen_pass::create_bind_group;
use super::model::Material;
use railer_scenery::mesh::Vertex;

/// Culled together by the shader, in one bit each. Must match shaders/culling.wgsl.
const SLOTS_PER_WORD: usize = 32;
const LEAST_WORD_CAPACITY: usize = 16;
const LEAST_BUCKET_CAPACITY: usize = 8;

/// One drawn primitive, read as per-instance vertex data and by the culling. Must match
/// shaders/culling.wgsl. It does not depend on the camera: what does not move is only written once.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct DrawRecord {
    /// Stored by rows. To axes parallel to the world, from `cell`.
    pub transform: [[f32; 4]; 3],
    /// Where the object was in the previous image, from the same `cell`.
    pub previous_transform: [[f32; 4]; 3],
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emitted_luminance: f32,
    pub lamp_illuminance: f32,
    /// See `GridPosition`.
    pub cell: [i32; 3],
    /// Given by `MaterialTextures`.
    pub texture: u32,
    /// From `cell`.
    pub sphere_center: [f32; 3],
    pub sphere_radius: f32,
    pub first_index: u32,
    pub index_count: u32,
    pub base_vertex: i32,
    /// Set by the group.
    pub bucket: u32,
    /// One bit for each view that can show it, see culling.rs. A reduced level can be left to the
    /// distant shadow maps.
    pub views: u32,
    /// See `Surface::record`. Zeros without a surface.
    pub surface: [u32; 3],
}

impl DrawRecord {
    /// The caller completes it with the texture, the sphere and the indices.
    pub fn new(
        cell: IVec3,
        transform: Mat4,
        previous_transform: Mat4,
        material: &Material,
        lamp_illuminance: f32,
    ) -> Self {
        Self {
            transform: rows_of(transform),
            previous_transform: rows_of(previous_transform),
            base_color: material.base_color,
            metallic: material.metallic,
            roughness: material.roughness,
            emitted_luminance: material.emitted_luminance,
            lamp_illuminance,
            cell: cell.to_array(),
            surface: material
                .surface
                .map_or([0; 3], |surface| surface.record(false)),
            ..Self::zeroed()
        }
    }

    pub fn sphere_center_from(&self, camera: &GridPosition) -> Vec3 {
        (IVec3::from(self.cell) - camera.cell).as_vec3()
            + (Vec3::from(self.sphere_center) - camera.offset)
    }
}

/// As the shaders read a transform: without its last row.
pub fn rows_of(matrix: Mat4) -> [[f32; 4]; 3] {
    let [x, y, z, _] = matrix.transpose().to_cols_array_2d();
    [x, y, z]
}

const fn record_attribute(
    shader_location: u32,
    format: wgpu::VertexFormat,
    offset: usize,
) -> wgpu::VertexAttribute {
    wgpu::VertexAttribute {
        format,
        offset: offset as wgpu::BufferAddress,
        shader_location,
    }
}

const ROW: wgpu::VertexFormat = wgpu::VertexFormat::Float32x4;
const ROW_SIZE: usize = size_of::<[f32; 4]>();

const DEPTH_ONLY_ATTRIBUTES: [wgpu::VertexAttribute; 4] = [
    record_attribute(1, ROW, 0),
    record_attribute(2, ROW, ROW_SIZE),
    record_attribute(3, ROW, 2 * ROW_SIZE),
    record_attribute(
        4,
        wgpu::VertexFormat::Sint32x3,
        offset_of!(DrawRecord, cell),
    ),
];

const MESH_ATTRIBUTES: [wgpu::VertexAttribute; 11] = [
    record_attribute(1, ROW, 0),
    record_attribute(2, ROW, ROW_SIZE),
    record_attribute(3, ROW, 2 * ROW_SIZE),
    record_attribute(8, ROW, 3 * ROW_SIZE),
    record_attribute(9, ROW, 4 * ROW_SIZE),
    record_attribute(10, ROW, 5 * ROW_SIZE),
    record_attribute(11, ROW, offset_of!(DrawRecord, base_color)),
    // With the three numbers that follow it.
    record_attribute(12, ROW, offset_of!(DrawRecord, metallic)),
    record_attribute(
        13,
        wgpu::VertexFormat::Sint32x3,
        offset_of!(DrawRecord, cell),
    ),
    record_attribute(
        14,
        wgpu::VertexFormat::Uint32,
        offset_of!(DrawRecord, texture),
    ),
    // The last place that every graphics card has.
    record_attribute(
        15,
        wgpu::VertexFormat::Uint32x3,
        offset_of!(DrawRecord, surface),
    ),
];

pub const DEPTH_ONLY_VERTEX_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3],
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<DrawRecord>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &DEPTH_ONLY_ATTRIBUTES,
    }),
];

pub const MESH_VERTEX_BUFFERS: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3,
            4 => Float32x3,
            5 => Float32x2,
            6 => Float32x3,
            7 => Float32,
        ],
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<DrawRecord>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &MESH_ATTRIBUTES,
    }),
];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DrawKind {
    SingleSided,
    DoubleSided,
    /// Wires and rails: solid where they are at least one pixel wide, blended elsewhere.
    Thin,
    SingleSidedGlass,
    DoubleSidedGlass,
}

impl DrawKind {
    pub fn is_glass(self) -> bool {
        matches!(self, Self::SingleSidedGlass | Self::DoubleSidedGlass)
    }
}

/// What the draws of a bucket share. Buckets are drawn in this order.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct BucketKey {
    pub kind: DrawKind,
    /// Of the geometry store.
    pub geometry_block: usize,
    /// For `MaterialTextures::bind_group`.
    pub texture_bucket: usize,
}

pub struct Bucket {
    pub key: BucketKey,
    first_word: usize,
    word_count: usize,
}

struct GroupBuffers {
    word_capacity: usize,
    bucket_capacity: usize,
    records: wgpu::Buffer,
    bucket_ranges: wgpu::Buffer,
    draw_arguments: wgpu::Buffer,
    draw_counts: wgpu::Buffer,
    /// For the culling shader, which has a buffer of its own in addition.
    bind_group: wgpu::BindGroup,
}

pub struct DrawGroup {
    draws: BTreeMap<BucketKey, Vec<DrawRecord>>,
    /// Those of each bucket in turn, in the order they were added. Every bucket starts a new word,
    /// and the end of its last word is filled with records without any triangle.
    records: Vec<DrawRecord>,
    buckets: Vec<Bucket>,
    buffers: GroupBuffers,
    /// Only used without culling on the graphics card: one per view and bucket.
    visible_counts: Vec<u32>,
}

impl GroupBuffers {
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        word_capacity: usize,
        bucket_capacity: usize,
    ) -> Self {
        let slot_capacity = word_capacity * SLOTS_PER_WORD;
        let create_buffer = |label, size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::STORAGE | usage,
                mapped_at_creation: false,
            })
        };
        let written = wgpu::BufferUsages::COPY_DST;
        let read_by_draws = wgpu::BufferUsages::INDIRECT | written;
        let records = create_buffer(
            "draw records",
            slot_capacity * size_of::<DrawRecord>(),
            wgpu::BufferUsages::VERTEX | written,
        );
        let bucket_ranges = create_buffer(
            "draw buckets",
            bucket_capacity * size_of::<[u32; 2]>(),
            written,
        );
        let visibility = create_buffer(
            "draw visibility",
            VIEW_COUNT * word_capacity * size_of::<u32>(),
            wgpu::BufferUsages::empty(),
        );
        let draw_arguments = create_buffer(
            "draw arguments",
            VIEW_COUNT * slot_capacity * size_of::<DrawIndexedIndirectArgs>(),
            read_by_draws,
        );
        let draw_counts = create_buffer(
            "draw counts",
            VIEW_COUNT * bucket_capacity * size_of::<u32>(),
            read_by_draws,
        );
        let resources = [
            &records,
            &bucket_ranges,
            &visibility,
            &draw_arguments,
            &draw_counts,
        ]
        .map(wgpu::Buffer::as_entire_binding);
        Self {
            bind_group: create_bind_group(device, "draw group", layout, &resources),
            word_capacity,
            bucket_capacity,
            records,
            bucket_ranges,
            draw_arguments,
            draw_counts,
        }
    }
}

impl DrawGroup {
    pub fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> Self {
        Self {
            draws: BTreeMap::new(),
            records: Vec::new(),
            buckets: Vec::new(),
            buffers: GroupBuffers::new(device, layout, LEAST_WORD_CAPACITY, LEAST_BUCKET_CAPACITY),
            visible_counts: Vec::new(),
        }
    }

    /// Nothing changes on the screen before the next `upload`.
    pub fn clear(&mut self) {
        self.draws.values_mut().for_each(Vec::clear);
    }

    pub fn push(&mut self, key: BucketKey, record: DrawRecord) {
        self.draws.entry(key).or_default().push(record);
    }

    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
    ) {
        lay_out(&self.draws, &mut self.records, &mut self.buckets);
        if self.buckets.is_empty() {
            return;
        }
        let (word_count, bucket_count) = (self.word_count(), self.buckets.len());
        if word_count > self.buffers.word_capacity || bucket_count > self.buffers.bucket_capacity {
            self.buffers = GroupBuffers::new(
                device,
                layout,
                word_count
                    .next_power_of_two()
                    .max(self.buffers.word_capacity),
                bucket_count
                    .next_power_of_two()
                    .max(self.buffers.bucket_capacity),
            );
        }
        let bucket_ranges: Vec<[u32; 2]> = self
            .buckets
            .iter()
            .map(|bucket| [bucket.first_word as u32, bucket.word_count as u32])
            .collect();
        let buffers = &self.buffers;
        queue.write_buffer(&buffers.records, 0, bytemuck::cast_slice(&self.records));
        queue.write_buffer(
            &buffers.bucket_ranges,
            0,
            bytemuck::cast_slice(&bucket_ranges),
        );
    }

    /// For the culling shader, which goes through one word per workgroup.
    pub fn word_count(&self) -> usize {
        self.records.len() / SLOTS_PER_WORD
    }

    /// For the culling shader.
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.buffers.bind_group
    }

    /// Does the work of the shader, for a graphics card that cannot count its draws by itself.
    pub fn cull_on_processor(&mut self, queue: &wgpu::Queue, views: &[CullView]) {
        let GroupBuffers {
            word_capacity,
            bucket_capacity,
            draw_arguments,
            ..
        } = &self.buffers;
        self.visible_counts.resize(VIEW_COUNT * bucket_capacity, 0);
        for view in views {
            for (index, bucket) in self.buckets.iter().enumerate() {
                let arguments: Vec<DrawIndexedIndirectArgs> = bucket
                    .slots()
                    .filter(|slot| view.shows(&self.records[*slot]))
                    .map(|slot| {
                        let record = &self.records[slot];
                        DrawIndexedIndirectArgs {
                            index_count: record.index_count,
                            instance_count: 1,
                            first_index: record.first_index,
                            base_vertex: record.base_vertex,
                            first_instance: slot as u32,
                        }
                    })
                    .collect();
                queue.write_buffer(
                    draw_arguments,
                    argument_offset(view.index(), *word_capacity, bucket),
                    bytemuck::cast_slice(&arguments),
                );
                self.visible_counts[view.index() * bucket_capacity + index] =
                    arguments.len() as u32;
            }
        }
    }

    /// With the number of each one.
    pub fn buckets(&self) -> impl Iterator<Item = (usize, &Bucket)> {
        self.buckets.iter().enumerate()
    }

    /// Sets the vertex buffer 1.
    pub fn bind_records(&self, render_pass: &mut wgpu::RenderPass<'_>) {
        render_pass.set_vertex_buffer(1, self.buffers.records.slice(..));
    }

    /// What the last culling of this view left of a bucket, in the order of the bucket. The caller
    /// sets the pipeline, the bind groups and the vertex and index buffers.
    pub fn draw_bucket(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        bucket_index: usize,
        is_culled_on_gpu: bool,
    ) {
        let buffers = &self.buffers;
        let bucket = &self.buckets[bucket_index];
        let offset = argument_offset(view, buffers.word_capacity, bucket);
        let count_index = view * buffers.bucket_capacity + bucket_index;
        if is_culled_on_gpu {
            render_pass.multi_draw_indexed_indirect_count(
                &buffers.draw_arguments,
                offset,
                &buffers.draw_counts,
                (count_index * size_of::<u32>()) as wgpu::BufferAddress,
                (bucket.word_count * SLOTS_PER_WORD) as u32,
            );
            return;
        }
        let visible_count = self.visible_counts[count_index];
        if visible_count > 0 {
            render_pass.multi_draw_indexed_indirect(&buffers.draw_arguments, offset, visible_count);
        }
    }

    /// The glass that a view shows: its bucket, its slot and its distance to the camera.
    pub fn visible_glass(&self, view: &CullView) -> impl Iterator<Item = (BucketKey, usize, f32)> {
        self.buckets
            .iter()
            .filter(|bucket| bucket.key.kind.is_glass())
            .flat_map(|bucket| bucket.slots().map(move |slot| (bucket.key, slot)))
            .filter(move |(_, slot)| view.shows(&self.records[*slot]))
            .map(move |(key, slot)| {
                let center = self.records[slot].sphere_center_from(&view.position());
                (key, slot, center.length())
            })
    }

    /// Whatever the view shows. The caller sets everything else.
    pub fn draw_slot(&self, render_pass: &mut wgpu::RenderPass<'_>, slot: usize) {
        let record = &self.records[slot];
        let instance = slot as u32;
        render_pass.draw_indexed(
            record.first_index..record.first_index + record.index_count,
            record.base_vertex,
            instance..instance + 1,
        );
    }
}

impl Bucket {
    fn slots(&self) -> std::ops::Range<usize> {
        self.first_word * SLOTS_PER_WORD..(self.first_word + self.word_count) * SLOTS_PER_WORD
    }
}

/// Of the draws of a bucket for one view, in bytes. The shader uses the same places.
fn argument_offset(view: usize, word_capacity: usize, bucket: &Bucket) -> wgpu::BufferAddress {
    let first_slot = (view * word_capacity + bucket.first_word) * SLOTS_PER_WORD;
    (first_slot * size_of::<DrawIndexedIndirectArgs>()) as wgpu::BufferAddress
}

fn lay_out(
    draws: &BTreeMap<BucketKey, Vec<DrawRecord>>,
    records: &mut Vec<DrawRecord>,
    buckets: &mut Vec<Bucket>,
) {
    records.clear();
    buckets.clear();
    for (key, draws) in draws.iter().filter(|(_, draws)| !draws.is_empty()) {
        let bucket = buckets.len() as u32;
        buckets.push(Bucket {
            key: *key,
            first_word: records.len() / SLOTS_PER_WORD,
            word_count: draws.len().div_ceil(SLOTS_PER_WORD),
        });
        records.extend(draws.iter().map(|record| DrawRecord { bucket, ..*record }));
        records.resize(
            records.len().next_multiple_of(SLOTS_PER_WORD),
            DrawRecord::zeroed(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_have_the_layout_of_the_shader() {
        assert_eq!(offset_of!(DrawRecord, base_color), 96);
        assert_eq!(offset_of!(DrawRecord, cell), 128);
        assert_eq!(offset_of!(DrawRecord, sphere_center), 144);
        assert_eq!(offset_of!(DrawRecord, first_index), 160);
        assert_eq!(offset_of!(DrawRecord, views), 176);
        assert_eq!(size_of::<DrawRecord>(), 192);
    }

    #[test]
    fn every_bucket_starts_a_word_and_keeps_its_order() {
        let key = |kind| BucketKey {
            kind,
            geometry_block: 0,
            texture_bucket: 0,
        };
        let draw = |first_index| DrawRecord {
            first_index,
            index_count: 3,
            ..DrawRecord::zeroed()
        };
        let draws = BTreeMap::from([
            (key(DrawKind::Thin), (0..33).map(draw).collect()),
            (key(DrawKind::DoubleSided), Vec::new()),
            (key(DrawKind::SingleSided), vec![draw(100)]),
        ]);
        let (mut records, mut buckets) = (Vec::new(), Vec::new());
        lay_out(&draws, &mut records, &mut buckets);

        let kinds: Vec<DrawKind> = buckets.iter().map(|bucket| bucket.key.kind).collect();
        assert_eq!(kinds, [DrawKind::SingleSided, DrawKind::Thin]);
        assert_eq!(buckets[1].slots(), 32..96);
        assert_eq!(records.len(), 96);
        for (index, bucket) in buckets.iter().enumerate() {
            // The shader reads the number of the bucket in the first record of each word.
            for word in bucket.slots().step_by(SLOTS_PER_WORD) {
                assert_eq!(records[word].bucket, index as u32);
            }
        }
        let thin_draws: Vec<u32> = records[buckets[1].slots()]
            .iter()
            .filter(|record| record.index_count > 0)
            .map(|record| record.first_index)
            .collect();
        assert!(thin_draws.iter().copied().eq(0..33));
    }
}
