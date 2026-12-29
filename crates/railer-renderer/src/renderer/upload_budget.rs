//! What the threads that prepare tiles may send to the graphics card during each frame. The memory
//! they fill is copied by the graphics card at the next submission, so too much of it at once would
//! make a frame late.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use railer_scenery::terrain::texture_level_count;

/// 240 MB per second at 60 frames per second, twenty times what 400 km/h needs.
const BYTES_PER_FRAME: u64 = 4 << 20;
/// Written at once. wgpu keeps the frames waiting during the copy: a fraction of a millisecond.
const BYTES_PER_BAND: usize = 1 << 20;

pub struct UploadBudget {
    state: Mutex<BudgetState>,
    refilled: Condvar,
}

struct BudgetState {
    available_bytes: u64,
    is_unlimited: bool,
    sent_bytes: u64,
}

impl Default for UploadBudget {
    fn default() -> Self {
        Self::new()
    }
}

impl UploadBudget {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(BudgetState {
                available_bytes: 0,
                is_unlimited: false,
                sent_bytes: 0,
            }),
            refilled: Condvar::new(),
        }
    }

    fn state(&self) -> MutexGuard<'_, BudgetState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for the next frame when this one already has enough. Never on the thread of the frames.
    pub fn take(&self, bytes: u64) {
        let mut state = self
            .refilled
            .wait_while(self.state(), |state| {
                !state.is_unlimited && state.available_bytes == 0
            })
            .unwrap_or_else(PoisonError::into_inner);
        state.available_bytes = state.available_bytes.saturating_sub(bytes);
        state.sent_bytes += bytes;
    }

    pub fn begin_frame(&self) {
        self.state().available_bytes = BYTES_PER_FRAME;
        self.refilled.notify_all();
    }

    /// While the frames wait for the tiles, behind a loading screen.
    pub fn set_unlimited(&self, is_unlimited: bool) {
        self.state().is_unlimited = is_unlimited;
        self.refilled.notify_all();
    }

    /// Since the start of the game.
    pub fn sent_bytes(&self) -> u64 {
        self.state().sent_bytes
    }
}

/// `texels` holds all the levels, down to one texel, or only the largest one for a texture without
/// smaller levels. Without a budget, everything is sent at once.
pub fn create_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    budget: Option<&UploadBudget>,
    label: &str,
    format: wgpu::TextureFormat,
    side: usize,
    texels: &[u8],
) -> wgpu::TextureView {
    let extent = |width: usize, height: usize| wgpu::Extent3d {
        width: width as u32,
        height: height as u32,
        depth_or_array_layers: 1,
    };
    // One texel for the formats without blocks. Blocks are square.
    let block_side = format.block_dimensions().0 as usize;
    let block_size = format.block_copy_size(None).unwrap_or(1) as usize;
    let level_count = if texels.len() == side.div_ceil(block_side).pow(2) * block_size {
        1
    } else {
        texture_level_count(side)
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent(side, side),
        mip_level_count: level_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut remaining = texels;
    for mip_level in 0..level_count {
        // A level smaller than a block is copied as a whole block. Rows are rows of blocks.
        let blocks_per_side = (side >> mip_level).div_ceil(block_side);
        let row_size = blocks_per_side * block_size;
        let rows_per_band = (BYTES_PER_BAND / row_size).max(1);
        for first_row in (0..blocks_per_side).step_by(rows_per_band) {
            let row_count = rows_per_band.min(blocks_per_side - first_row);
            let (band, rest) = remaining.split_at(row_count * row_size);
            remaining = rest;
            if let Some(budget) = budget {
                budget.take(band.len() as u64);
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: (first_row * block_side) as u32,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                band,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_size as u32),
                    rows_per_image: None,
                },
                extent(blocks_per_side * block_side, row_count * block_side),
            );
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
