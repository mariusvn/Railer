//! Dry grass around the camera, in square patches made when the camera comes near them.

use std::collections::BTreeMap;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{DVec2, DVec3};

use super::noise::{RandomValues, hash, smooth_noise};
use super::obstacles::Obstacles;
use super::placement::{Planter, TilePlants, water_depth};
use crate::terrain::{DisplayedTile, TILE_SIZE, Terrain, TileCoordinates};

/// Metres, on each side.
pub const GRASS_PATCH_SIZE: f64 = 16.0;
const CLUMPS_PER_SIDE: usize = 45;
pub const GRASS_CLUMPS_PER_PATCH: usize = CLUMPS_PER_SIDE * CLUMPS_PER_SIDE;
/// Along one side of a tile, in the mask.
const MASK_CELLS: usize = 250;
/// Metres from the axis of a track: the foot of the ballast.
const TRACK_CLEARANCE: f64 = 3.0;
const WALL_CLEARANCE: f64 = 0.2;
/// Metres from the tracks within which there is grass.
const CORRIDOR: f64 = 200.0;

/// As the graphics card reads it. Must match shaders/grass.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GrassClump {
    /// From the origin of its patch.
    pub position: [f32; 3],
    /// As shares of the largest height.
    pub height: u8,
    /// When grass is thinned out, the highest ranks disappear first.
    pub rank: u8,
    pub dryness: u8,
    /// Place of the patch, set by the renderer.
    pub patch: u8,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct PatchCoordinates {
    pub east: i32,
    pub south: i32,
}

pub struct GrassPatch {
    /// World position its clumps are relative to.
    pub origin: DVec3,
    /// Sorted by rank.
    pub clumps: Vec<GrassClump>,
}

/// How much grass grows in each square of a tile, from 0 to 255.
pub struct GrassMask(Vec<u8>);

/// Where grass grows on the loaded tiles.
pub struct GrassField {
    obstacles: Arc<Obstacles>,
    masks: BTreeMap<TileCoordinates, GrassMask>,
}

pub fn has_grass(tile: &DisplayedTile, obstacles: &Obstacles) -> bool {
    let corner = tile.coordinates.corner();
    !obstacles
        .near(corner, corner + TILE_SIZE, CORRIDOR)
        .is_empty()
}

impl PatchCoordinates {
    /// `position` is x and z in the world.
    pub fn containing(position: DVec2) -> Self {
        let patch = (position / GRASS_PATCH_SIZE).floor();
        Self {
            east: patch.x as i32,
            south: patch.y as i32,
        }
    }

    /// The north-west corner, as x and z in the world.
    pub fn corner(self) -> DVec2 {
        DVec2::new(f64::from(self.east), f64::from(self.south)) * GRASS_PATCH_SIZE
    }
}

impl GrassMask {
    /// `share_at` tells how much the plants of a place leave to the grass, from 0 to 1.
    pub fn new(tile: &DisplayedTile, share_at: impl Fn(DVec2) -> f64) -> Self {
        let corner = tile.coordinates.corner();
        let cell_size = TILE_SIZE / MASK_CELLS as f64;
        let mut shares = Vec::with_capacity(MASK_CELLS * MASK_CELLS);
        for row in 0..MASK_CELLS {
            for column in 0..MASK_CELLS {
                let start = corner + DVec2::new(column as f64, row as f64) * cell_size;
                let middle = start + cell_size / 2.0;
                let is_wet = [DVec2::ZERO, DVec2::X, DVec2::Y, DVec2::ONE]
                    .into_iter()
                    .map(|offset| start + offset * cell_size)
                    .chain([middle])
                    .any(|position| water_depth(tile, position) > 0.0);
                let share = if is_wet {
                    0.0
                } else {
                    let noise =
                        smooth_noise(middle, 24.0, 1) * 0.6 + smooth_noise(middle, 7.0, 2) * 0.4;
                    share_at(middle) * ((noise - 0.15) * 2.2).clamp(0.12, 1.0)
                };
                shares.push((share * 255.0).round() as u8);
            }
        }
        Self(shares)
    }

    /// `position` is relative to the corner of the tile.
    fn share_at(&self, position: DVec2) -> f64 {
        let place = position / TILE_SIZE * MASK_CELLS as f64 - 0.5;
        let first = place.floor();
        let progress = place - first;
        let last = MASK_CELLS as i32 - 1;
        let share = |east: i32, south: i32| {
            let column = (first.x as i32 + east).clamp(0, last) as usize;
            let row = (first.y as i32 + south).clamp(0, last) as usize;
            f64::from(self.0[row * MASK_CELLS + column]) / 255.0
        };
        let mix = |start: f64, end: f64, share: f64| start + (end - start) * share;
        mix(
            mix(share(0, 0), share(1, 0), progress.x),
            mix(share(0, 1), share(1, 1), progress.x),
            progress.y,
        )
    }
}

impl GrassField {
    pub fn new(planter: &Planter) -> Self {
        Self {
            obstacles: Arc::clone(&planter.obstacles),
            masks: BTreeMap::new(),
        }
    }

    /// After a change of the track or of the buildings. The tiles keep their grass until they are
    /// planted again.
    pub fn change_planter(&mut self, planter: &Planter) {
        self.obstacles = Arc::clone(&planter.obstacles);
    }

    /// Takes the grass of a tile, once its plants are uploaded.
    pub fn insert(&mut self, plants: TilePlants) {
        match plants.grass {
            Some(mask) => self.masks.insert(plants.coordinates, mask),
            None => self.masks.remove(&plants.coordinates),
        };
    }

    /// Nothing when the ground of the patch is not loaded.
    pub fn grow(&self, patch: PatchCoordinates, terrain: &Terrain) -> Option<GrassPatch> {
        let corner = patch.corner();
        let ground_height = |position: DVec2| terrain.ground_height(position.x, -position.y);
        let middle_height = ground_height(corner + GRASS_PATCH_SIZE / 2.0)?;
        let obstacles = self
            .obstacles
            .near(corner, corner + GRASS_PATCH_SIZE, TRACK_CLEARANCE);
        let spacing = GRASS_PATCH_SIZE / CLUMPS_PER_SIDE as f64;
        let mut clumps = Vec::new();
        for index in 0..GRASS_CLUMPS_PER_PATCH {
            let seed = hash([
                i64::from(patch.east),
                i64::from(patch.south),
                index as i64,
                3,
            ]);
            let mut random = RandomValues::new(seed);
            let cell = DVec2::new(
                (index % CLUMPS_PER_SIDE) as f64,
                (index / CLUMPS_PER_SIDE) as f64,
            );
            let offset = (cell + DVec2::new(random.draw(), random.draw())) * spacing;
            let position = corner + offset;
            let tile = TileCoordinates::containing(position);
            let share = self
                .masks
                .get(&tile)
                .map_or(0.0, |mask| mask.share_at(position - tile.corner()));
            if random.draw() >= share
                || !obstacles.is_clear(position, TRACK_CLEARANCE, WALL_CLEARANCE)
            {
                continue;
            }
            let Some(height) = ground_height(position) else {
                continue;
            };
            // Taller where it is dense.
            let size = 0.35 + 0.35 * share + 0.3 * random.draw();
            let dryness = 0.25 + 0.6 * smooth_noise(position, 11.0, 4) + 0.15 * random.draw();
            let to_byte = |value: f64| (value * 255.0).round() as u8;
            clumps.push(GrassClump {
                position: DVec3::new(offset.x, height - middle_height, offset.y)
                    .as_vec3()
                    .to_array(),
                height: to_byte(size),
                rank: to_byte(random.draw()),
                dryness: to_byte(dryness),
                patch: 0,
            });
        }
        clumps.sort_by_key(|clump| clump.rank);
        Some(GrassPatch {
            origin: DVec3::new(corner.x, middle_height, corner.y),
            clumps,
        })
    }
}
