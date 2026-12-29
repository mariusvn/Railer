//! The ground: natural terrain from real data, and the terrain displayed, which follows the track.
//!
//! Everything here runs on the CPU, on any thread. `renderer/terrain_drawer.rs` draws the result.

mod building;
mod displayed;
mod distant;
mod files;
mod ground_track;
mod land;
mod layer_shapes;
mod layers;
mod loader;
mod natural;
mod paving;
mod shore;
mod source;
mod textures;
mod water;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::thread;

use std::path::{Path, PathBuf};

use glam::{DVec2, DVec3};
use railer_sim::format::track::SegmentId;
use railer_sim::track::Track;

pub use building::{Elevation, build_natural_tiles};
pub use displayed::{DisplayedTile, LevelLayout, TrackGround, finest_level, levels};
pub use distant::DISTANT_RANGE;
pub use files::TerrainFolder;
pub use ground_track::{EarthworkSlopes, GroundTrack};
pub use land::{KnownTree, LAND_FADE, LAND_SIDE, LandKind, TileLand};
pub use layer_shapes::{CurvePlace, effect_outline, outline, path_curve};
pub use layers::TerrainLayers;
pub use loader::TerrainLoader;
pub use natural::NaturalTile;
pub use paving::{GroundSurface, PavedArea, PavedSource, Road, RoadPiece, TilePaving};
pub use source::{LoadedTile, TerrainSource};
pub use textures::{AerialImage, TOWN_SIDE, texture_level_count};
pub use water::WaterShapes;

use crate::processor_cores::{give_way, loading_thread_count};
use crate::track_mesh::BALLAST_FOOT;
use ground_track::lowest_foot_height;

/// Metres, on each side.
pub const TILE_SIZE: f64 = 1000.0;
/// Between the samples along one side of the most detailed tiles. A power of 2, so that each level
/// of detail keeps one sample out of two, and so that sample positions are exact in `f32`.
pub const FINEST_INTERVALS: usize = 1024;
/// Metres between two samples of the finest level. Each level doubles it.
pub const SAMPLE_SPACING: f64 = TILE_SIZE / FINEST_INTERVALS as f64;
/// A single block covers a whole tile there.
pub const COARSEST_LEVEL: usize = 6;
/// Along one side of the blocks in which tiles are drawn, at every level.
pub const BLOCK_QUADS: usize = 16;

/// Across the ballast, on each side, to check that the ground stays below it.
const CHECKED_OFFSETS_PER_SIDE: i32 = 4;
/// Below this, starting threads takes longer than the work.
const LEAST_PARALLEL_LENGTH: usize = 100_000;

/// Position of a tile, counted in tiles from the origin of the route.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TileCoordinates {
    pub east: i32,
    pub south: i32,
}

impl TileCoordinates {
    /// `position` is x and z in the world: east and south.
    pub fn containing(position: DVec2) -> Self {
        let tile = (position / TILE_SIZE).floor();
        Self {
            east: tile.x as i32,
            south: tile.y as i32,
        }
    }

    /// The north-west corner, as x and z in the world.
    pub fn corner(self) -> DVec2 {
        DVec2::new(f64::from(self.east), f64::from(self.south)) * TILE_SIZE
    }

    /// Metres from the nearest point of the tile, zero inside. `position` is x and z in the world.
    pub fn distance_to(self, position: DVec2) -> f64 {
        let corner = self.corner();
        position.distance(position.clamp(corner, corner + TILE_SIZE))
    }

    /// To the north, south, west and east.
    fn direct_neighbours(self) -> [Self; 4] {
        [(0, -1), (0, 1), (-1, 0), (1, 0)].map(|(east, south)| Self {
            east: self.east + east,
            south: self.south + south,
        })
    }
}

/// The displayed tiles in memory.
#[derive(Default)]
pub struct Terrain {
    tiles: BTreeMap<TileCoordinates, DisplayedTile>,
}

/// A place where the ground rises above the foot of the ballast.
#[derive(Clone, Copy, Debug)]
pub struct PlatformFault {
    pub segment: SegmentId,
    pub distance: f64,
    pub level: usize,
    /// Metres above the foot of the ballast.
    pub rise: f64,
}

impl Terrain {
    /// Replaces the previous version of the tile.
    pub fn insert(&mut self, tile: DisplayedTile) {
        self.tiles.insert(tile.coordinates, tile);
    }

    pub fn remove(&mut self, coordinates: TileCoordinates) {
        self.tiles.remove(&coordinates);
    }

    pub fn tile(&self, coordinates: TileCoordinates) -> Option<&DisplayedTile> {
        self.tiles.get(&coordinates)
    }

    /// What is seen from close by, surface of the water included. Nothing outside the loaded tiles.
    pub fn ground_height(&self, east: f64, north: f64) -> Option<f64> {
        let position = DVec2::new(east, -north);
        let tile = self.tiles.get(&TileCoordinates::containing(position))?;
        tile.height_at(finest_level(tile.intervals), position)
    }

    /// Checks every level of detail under every track on the ground, each metre. Returns the worst
    /// place of each segment and level, or nothing when all is well. Tiles that are not loaded are
    /// skipped.
    pub fn platform_faults(&self, ground_track: &GroundTrack, track: &Track) -> Vec<PlatformFault> {
        let mut faults: BTreeMap<(SegmentId, usize), PlatformFault> = BTreeMap::new();
        for run in ground_track.runs() {
            let Some(segment) = track.segment(run.segment) else {
                continue;
            };
            let step_count = (run.end_distance - run.start_distance).ceil() as usize;
            for step in 0..=step_count {
                let distance = (run.start_distance + step as f64).min(run.end_distance);
                let pose = segment.pose_at(distance);
                let foot_height = lowest_foot_height(&pose);
                for side_step in -CHECKED_OFFSETS_PER_SIDE..=CHECKED_OFFSETS_PER_SIDE {
                    let offset =
                        BALLAST_FOOT.x * f64::from(side_step) / f64::from(CHECKED_OFFSETS_PER_SIDE);
                    let point =
                        pose.position + pose.orientation * DVec3::new(offset, BALLAST_FOOT.y, 0.0);
                    let position = DVec2::new(point.x, point.z);
                    let Some(tile) = self.tiles.get(&TileCoordinates::containing(position)) else {
                        continue;
                    };
                    for level in finest_level(tile.intervals)..=COARSEST_LEVEL {
                        let Some(height) = tile.height_at(level, position) else {
                            continue;
                        };
                        let rise = height - foot_height;
                        let is_worse = faults
                            .get(&(run.segment, level))
                            .is_none_or(|worst| rise > worst.rise);
                        if rise > 0.0 && is_worse {
                            let fault = PlatformFault {
                                segment: run.segment,
                                distance,
                                level,
                                rise,
                            };
                            faults.insert((run.segment, level), fault);
                        }
                    }
                }
            }
        }
        faults.into_values().collect()
    }
}

/// Height of the two triangles drawn between four samples. `column` and `row` are counted in
/// samples, from the north-west corner of a grid of `intervals` quads on each side.
pub fn surface_height(heights: &[f32], intervals: usize, column: f64, row: f64) -> f64 {
    let west = (column as usize).min(intervals - 1);
    let north = (row as usize).min(intervals - 1);
    let (eastwards, southwards) = (column - west as f64, row - north as f64);
    let sample = |row: usize, column: usize| f64::from(heights[row * (intervals + 1) + column]);
    let north_west = sample(north, west);
    let south_east = sample(north + 1, west + 1);
    let third_corner = if eastwards > southwards {
        sample(north, west + 1)
    } else {
        sample(north + 1, west)
    };
    north_west
        + (third_corner - north_west) * eastwards.max(southwards)
        + (south_east - third_corner) * eastwards.min(southwards)
}

thread_local! {
    static STAYS_ON_ONE_CORE: Cell<bool> = const { Cell::new(false) };
}

/// For a thread that works behind the game: what it calls no longer takes the other cores, which the
/// frames need.
pub fn stay_on_one_core() {
    STAYS_ON_ONE_CORE.set(true);
}

/// Shares the rows of a grid between the processor cores. `work` receives several rows, each with its
/// number.
fn for_each_row<T: Send>(
    rows: &mut [T],
    row_length: usize,
    work: impl Fn(&mut dyn Iterator<Item = (usize, &mut [T])>) + Sync,
) {
    if rows.len() < LEAST_PARALLEL_LENGTH || STAYS_ON_ONE_CORE.get() {
        return work(&mut rows.chunks_mut(row_length).enumerate());
    }
    let row_count = rows.len() / row_length;
    let thread_count = loading_thread_count();
    let rows_per_thread = row_count.div_ceil(thread_count).max(1);
    let work = &work;
    thread::scope(|scope| {
        for (group, group_rows) in rows.chunks_mut(rows_per_thread * row_length).enumerate() {
            scope.spawn(move || {
                give_way();
                let first_row = group * rows_per_thread;
                work(
                    &mut group_rows
                        .chunks_mut(row_length)
                        .enumerate()
                        .map(|(row, content)| (first_row + row, content)),
                );
            });
        }
    });
}

pub mod test_support;
#[cfg(test)]
mod tests;

/// Of a route, in the content packs.
pub fn terrain_directory(route: &str) -> PathBuf {
    Path::new("content-packs/routes")
        .join(route)
        .join("terrain")
}
