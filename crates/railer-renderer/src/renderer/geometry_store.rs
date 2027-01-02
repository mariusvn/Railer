//! Vertices and indices of every mesh, in a few large buffers: a single draw command can then go
//! through many meshes.

use std::ops::Range;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::range_allocator::RangeAllocator;
use super::surface_gate::submit_aside;
use railer_scenery::mesh::Vertex;
use railer_scenery::processor_cores::give_way;

/// 50 MB. A larger mesh gets a block of its own.
const VERTICES_PER_BLOCK: u32 = 1 << 20;
const INDICES_PER_BLOCK: u32 = 3 << 20;

/// Always free, so that a mesh hardly ever waits for a new block.
const SPARE_VERTICES: u32 = VERTICES_PER_BLOCK / 2;
const SPARE_INDICES: u32 = INDICES_PER_BLOCK / 2;
/// Between two new blocks.
const BLOCK_PAUSE: Duration = Duration::from_millis(5);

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
pub struct GeometryStore {
    blocks: Vec<GeometryBlock>,
    /// Made by another thread.
    ready_blocks: (mpsc::Sender<GeometryBlock>, mpsc::Receiver<GeometryBlock>),
    /// Those that are not ready yet.
    expected_count: usize,
}

impl Default for GeometryStore {
    fn default() -> Self {
        Self {
            blocks: Vec::new(),
            ready_blocks: mpsc::channel(),
            expected_count: 0,
        }
    }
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
    /// Makes room for what will come. A new block takes tens of milliseconds, and a long route needs
    /// tens of them: another thread makes them, and `add` takes those that are there.
    pub fn reserve(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertex_count: u32,
        index_count: u32,
    ) {
        self.take_ready_blocks();
        let free = |allocator: fn(&GeometryBlock) -> &RangeAllocator| -> u32 {
            let blocks = self.blocks.iter();
            blocks.map(|block| allocator(block).free_length()).sum()
        };
        let missing_vertices = vertex_count.saturating_sub(free(|block| &block.vertices));
        let missing_indices = index_count.saturating_sub(free(|block| &block.indices));
        let block_count = missing_vertices
            .div_ceil(VERTICES_PER_BLOCK)
            .max(missing_indices.div_ceil(INDICES_PER_BLOCK)) as usize;
        if block_count <= self.expected_count {
            return;
        }
        let new_count = block_count - self.expected_count;
        self.expected_count = block_count;
        let sender = self.ready_blocks.0.clone();
        let (device, queue) = (device.clone(), queue.clone());
        thread::spawn(move || {
            give_way();
            for _ in 0..new_count {
                let block = GeometryBlock::new(&device, 0, 0);
                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("geometry"),
                });
                // A first use: otherwise, the graphics card would only prepare the memory later.
                encoder.clear_buffer(&block.vertex_buffer, 0, None);
                encoder.clear_buffer(&block.index_buffer, 0, None);
                submit_aside(&queue, Some(encoder.finish()));
                if sender.send(block).is_err() {
                    break;
                }
                // The frames also need the graphics card.
                thread::sleep(BLOCK_PAUSE);
            }
        });
    }

    fn take_ready_blocks(&mut self) {
        let known_count = self.blocks.len();
        self.blocks.extend(self.ready_blocks.1.try_iter());
        let ready_count = self.blocks.len() - known_count;
        self.expected_count -= ready_count;
    }

    /// The indices count from the first of these vertices.
    pub fn add(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertices: &[Vertex],
        indices: &[u32],
    ) -> StoredGeometry {
        // There is always a block ahead.
        self.reserve(device, queue, SPARE_VERTICES, SPARE_INDICES);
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
