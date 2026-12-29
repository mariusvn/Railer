//! Keeps the sky visibility of the tiles around the camera on the graphics card, for
//! shaders/sky_visibility.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::{DVec2, DVec3, IVec2, Vec2, Vec3};

use railer_scenery::sky_visibility::{SKY_CELLS_PER_SIDE, SkyCell, SkyGrid};
use railer_scenery::terrain::TileCoordinates;

/// Must match the shader. The place of a tile only depends on its coordinates: two tiles closer than
/// `SKY_RANGE` to the camera never have the same.
const TILES_PER_SIDE: i32 = 4;
const TILE_COUNT: usize = (TILES_PER_SIDE * TILES_PER_SIDE) as usize;
/// Metres from the camera to the nearest point of the tiles that the shader needs.
pub const SKY_RANGE: f64 = 1500.0;
const HAS_ROOFS: u32 = 1;
const HAS_CANOPIES: u32 = 2;
/// Those near the camera, whose air is dark. Must match the shader.
const MOST_DARK_AREAS: usize = 4;
/// Metres from the camera to an area. Farther, its air cannot be told from the haze in front of it.
const DARK_AREA_RANGE: f64 = 1000.0;
/// Metres. The areas go down to below any ground.
const DARK_AREA_DEPTH: f64 = 1000.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SkyTile {
    coordinates: IVec2,
    base: f32,
    /// Never zero for a tile that is shown.
    content: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DarkAreaUniforms {
    low: Vec3,
    padding_0: f32,
    high: Vec3,
    padding_1: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SkyWindow {
    camera_tile: IVec2,
    camera_in_tile: Vec2,
    tiles: [SkyTile; TILE_COUNT],
    dark_areas: [DarkAreaUniforms; MOST_DARK_AREAS],
    dark_area_count: u32,
    padding: [u32; 3],
}

/// A box in the world.
#[derive(Clone, Copy)]
struct WorldArea {
    low: DVec3,
    high: DVec3,
}

pub struct SkyVisibility {
    window: SkyWindow,
    /// Of the shown tiles, in the same order.
    dark_areas: [Option<WorldArea>; TILE_COUNT],
    pub uniform_buffer: wgpu::Buffer,
    cell_texture: wgpu::Texture,
    pub cells: wgpu::TextureView,
    canopy_texture: wgpu::Texture,
    pub canopies: wgpu::TextureView,
}

impl SkyVisibility {
    pub fn new(device: &wgpu::Device) -> Self {
        let create_texture = |label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: SKY_CELLS_PER_SIDE as u32,
                    height: SKY_CELLS_PER_SIDE as u32,
                    depth_or_array_layers: TILE_COUNT as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let create_view = |texture: &wgpu::Texture| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        let cell_texture = create_texture("sky visibility");
        let canopy_texture = create_texture("canopies");
        Self {
            window: SkyWindow::zeroed(),
            dark_areas: [None; TILE_COUNT],
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sky visibility"),
                size: size_of::<SkyWindow>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            cells: create_view(&cell_texture),
            cell_texture,
            canopies: create_view(&canopy_texture),
            canopy_texture,
        }
    }

    /// For a change of route.
    pub fn clear(&mut self) {
        self.window = SkyWindow::zeroed();
        self.dark_areas = [None; TILE_COUNT];
    }

    /// Does nothing for a tile that is already there.
    pub fn show_tile(&mut self, queue: &wgpu::Queue, tile: TileCoordinates, grid: &SkyGrid) {
        let layer = tile.south.rem_euclid(TILES_PER_SIDE) * TILES_PER_SIDE
            + tile.east.rem_euclid(TILES_PER_SIDE);
        let shown = &mut self.window.tiles[layer as usize];
        let coordinates = IVec2::new(tile.east, tile.south);
        if shown.content != 0 && shown.coordinates == coordinates {
            return;
        }
        let mut content = 0;
        for (texture, cells, flag) in [
            (&self.cell_texture, &grid.cells, HAS_ROOFS),
            (&self.canopy_texture, &grid.canopies, HAS_CANOPIES),
        ] {
            if !cells.is_empty() {
                content |= flag;
                write_layer(queue, texture, layer as u32, cells);
            }
        }
        *shown = SkyTile {
            coordinates,
            base: grid.base as f32,
            content,
        };
        let corner = tile.corner();
        self.dark_areas[layer as usize] = grid.dark_area.map(|area| WorldArea {
            low: DVec3::new(
                corner.x + f64::from(area.low.x),
                grid.base - DARK_AREA_DEPTH,
                corner.y + f64::from(area.low.y),
            ),
            high: DVec3::new(
                corner.x + f64::from(area.high.x),
                grid.base + f64::from(area.top),
                corner.y + f64::from(area.high.y),
            ),
        });
    }

    pub fn prepare_frame(&mut self, queue: &wgpu::Queue, camera: DVec3) {
        let position = DVec2::new(camera.x, camera.z);
        let tile = TileCoordinates::containing(position);
        self.window.camera_tile = IVec2::new(tile.east, tile.south);
        self.window.camera_in_tile = (position - tile.corner()).as_vec2();

        let mut near_areas: Vec<(f64, WorldArea)> = self
            .dark_areas
            .iter()
            .flatten()
            .map(|area| (camera.clamp(area.low, area.high).distance(camera), *area))
            .filter(|(distance, _)| *distance < DARK_AREA_RANGE)
            .collect();
        near_areas.sort_by(|(first, _), (second, _)| first.total_cmp(second));
        near_areas.truncate(MOST_DARK_AREAS);
        self.window.dark_area_count = near_areas.len() as u32;
        for (shown, (_, area)) in self.window.dark_areas.iter_mut().zip(near_areas) {
            shown.low = (area.low - camera).as_vec3();
            shown.high = (area.high - camera).as_vec3();
        }
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&self.window));
    }
}

fn write_layer(queue: &wgpu::Queue, texture: &wgpu::Texture, layer: u32, cells: &[SkyCell]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer,
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(cells),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some((SKY_CELLS_PER_SIDE * size_of::<SkyCell>()) as u32),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: SKY_CELLS_PER_SIDE as u32,
            height: SKY_CELLS_PER_SIDE as u32,
            depth_or_array_layers: 1,
        },
    );
}
