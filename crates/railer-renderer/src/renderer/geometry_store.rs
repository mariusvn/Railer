//! Vertices and indices of every mesh, in a few large buffers: a single draw command can then go
//! through many meshes.

use std::ops::Range;

use super::range_allocator::RangeAllocator;
use railer_scenery::mesh::Vertex;

/// 50 MB. A larger mesh gets a block of its own.
const VERTICES_PER_BLOCK: u32 = 1 << 20;
const INDICES_PER_BLOCK: u32 = 3 << 20;

struct GeometryBlock {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    vertices: RangeAllocator,
    indices: RangeAllocator,
}

/// Where a mesh is. To be given back to `GeometryStore::remove`.
pub struct StoredGeometry {
    pub block: usize,
    pub vertices: Range<u32>,
    pub indices: Range<u32>,
}

/// Blocks are kept when they become empty: the next route or the next version of the track fills
/// them again.
#[derive(Default)]
pub struct GeometryStore {
    blocks: Vec<GeometryBlock>,
}

impl GeometryBlock {
    fn new(device: &wgpu::Device, vertex_count: u32, index_count: u32) -> Self {
        let vertex_capacity = vertex_count.max(VERTICES_PER_BLOCK);
        let index_capacity = index_count.max(INDICES_PER_BLOCK);
        let create_buffer = |element_size: usize, capacity: u32, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("geometry"),
                size: element_size as wgpu::BufferAddress * wgpu::BufferAddress::from(capacity),
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            vertex_buffer: create_buffer(
                size_of::<Vertex>(),
                vertex_capacity,
                wgpu::BufferUsages::VERTEX,
            ),
            index_buffer: create_buffer(
                size_of::<u32>(),
                index_capacity,
                wgpu::BufferUsages::INDEX,
            ),
            vertices: RangeAllocator::new(vertex_capacity),
            indices: RangeAllocator::new(index_capacity),
        }
    }

    fn allocate(
        &mut self,
        vertex_count: u32,
        index_count: u32,
    ) -> Option<(Range<u32>, Range<u32>)> {
        let vertices = self.vertices.allocate(vertex_count)?;
        match self.indices.allocate(index_count) {
            Some(indices) => Some((vertices, indices)),
            None => {
                self.vertices.release(vertices);
                None
            }
        }
    }
}

impl GeometryStore {
    /// Makes room now, behind a loading screen, for what will come: a new block takes tens of
    /// milliseconds.
    pub fn reserve(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertex_count: u32,
        index_count: u32,
    ) {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("geometry"),
        });
        let has_room = |blocks: &[GeometryBlock]| {
            let free_vertices: u32 = blocks
                .iter()
                .map(|block| block.vertices.free_length())
                .sum();
            let free_indices: u32 = blocks.iter().map(|block| block.indices.free_length()).sum();
            free_vertices >= vertex_count && free_indices >= index_count
        };
        while !has_room(&self.blocks) {
            let block = GeometryBlock::new(device, 0, 0);
            // Also a first use: otherwise, the graphics card would only prepare the memory later.
            encoder.clear_buffer(&block.vertex_buffer, 0, None);
            encoder.clear_buffer(&block.index_buffer, 0, None);
            self.blocks.push(block);
        }
        queue.submit([encoder.finish()]);
    }

    /// The indices count from the first of these vertices.
    pub fn add(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertices: &[Vertex],
        indices: &[u32],
    ) -> StoredGeometry {
        let (vertex_count, index_count) = (vertices.len() as u32, indices.len() as u32);
        let place = self
            .blocks
            .iter_mut()
            .enumerate()
            .find_map(|(index, block)| Some((index, block.allocate(vertex_count, index_count)?)));
        let (block, (vertex_range, index_range)) = place.unwrap_or_else(|| {
            let mut block = GeometryBlock::new(device, vertex_count, index_count);
            let ranges = block
                .allocate(vertex_count, index_count)
                .expect("a new block has room for the mesh it is made for");
            self.blocks.push(block);
            (self.blocks.len() - 1, ranges)
        });
        let GeometryBlock {
            vertex_buffer,
            index_buffer,
            ..
        } = &self.blocks[block];
        let offset = |start: u32, size: usize| {
            wgpu::BufferAddress::from(start) * size as wgpu::BufferAddress
        };
        queue.write_buffer(
            vertex_buffer,
            offset(vertex_range.start, size_of::<Vertex>()),
            bytemuck::cast_slice(vertices),
        );
        queue.write_buffer(
            index_buffer,
            offset(index_range.start, size_of::<u32>()),
            bytemuck::cast_slice(indices),
        );
        StoredGeometry {
            block,
            vertices: vertex_range,
            indices: index_range,
        }
    }

    /// The frames already submitted still draw it: whatever takes its place is written after them.
    pub fn remove(&mut self, geometry: StoredGeometry) {
        let block = &mut self.blocks[geometry.block];
        block.vertices.release(geometry.vertices);
        block.indices.release(geometry.indices);
    }

    /// Sets the vertex buffer 0 and the index buffer.
    pub fn bind(&self, render_pass: &mut wgpu::RenderPass<'_>, block: usize) {
        let block = &self.blocks[block];
        render_pass.set_vertex_buffer(0, block.vertex_buffer.slice(..));
        render_pass.set_index_buffer(block.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
    }
}
