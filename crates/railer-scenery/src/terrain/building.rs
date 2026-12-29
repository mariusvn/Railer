//! Builds natural tiles from imported elevations, and from the water of the map.

use std::collections::BTreeMap;

use anyhow::ensure;
use glam::DVec2;

use super::files::HEIGHT_STEPS;
use super::natural::{NaturalTile, Water};
use super::water::{Grid, WaterLevels, WaterShapes, WaterSurvey};
use super::{TILE_SIZE, TileCoordinates};

/// Estimated, as nothing measures it: the bed goes down slowly from the shore.
const DEPTH_AT_SHORE: f64 = 0.2;
const BED_SLOPE: f64 = 0.03;
const LARGEST_DEPTH: f64 = 3.0;
/// In steps of an elevation: closer to one of its points, the others do not count.
const POINT_TOLERANCE: f64 = 1e-6;

/// Heights at regular points, rows from north to south, NaN in the holes. Same content as the
/// `ElevationGrid` of `railer-import`, which the game does not depend on.
pub struct Elevation<'a> {
    /// Position of the first point.
    pub west: f64,
    pub north: f64,
    pub spacing: f64,
    pub columns: usize,
    pub rows: usize,
    pub heights: &'a [f32],
}

impl Elevation<'_> {
    fn covers(&self, low: DVec2, high: DVec2) -> bool {
        let width = (self.columns - 1) as f64 * self.spacing;
        let height = (self.rows - 1) as f64 * self.spacing;
        self.west <= high.x
            && self.west + width >= low.x
            && self.north >= low.y
            && self.north - height <= high.y
    }

    /// Nothing outside, and next to a hole. `position` is east and north.
    fn height_at(&self, position: DVec2) -> Option<f64> {
        // Two neighbouring points and the way between them. On a point, the other one is the same.
        let place = |steps: f64, count: usize| {
            let nearest = steps.round();
            let steps = if (steps - nearest).abs() < POINT_TOLERANCE {
                nearest
            } else {
                steps
            };
            if !(0.0..=(count - 1) as f64).contains(&steps) {
                return None;
            }
            let first = steps.floor();
            Some((first as usize, steps.ceil() as usize, steps - first))
        };
        let (west, east, eastwards) = place((position.x - self.west) / self.spacing, self.columns)?;
        let (north, south, southwards) =
            place((self.north - position.y) / self.spacing, self.rows)?;
        let along_row = |row: usize| {
            let start = f64::from(self.heights[row * self.columns + west]);
            start + (f64::from(self.heights[row * self.columns + east]) - start) * eastwards
        };
        let start = along_row(north);
        let height = start + (along_row(south) - start) * southwards;
        height.is_finite().then_some(height)
    }
}

/// Builds each tile with its number of intervals, a power of 2. `grounds` starts with the most
/// detailed: each place takes the height of the first one that knows it, so that two neighbours find
/// the same one along their common edge, whatever their details. Tiles where nothing is known are
/// left out.
pub fn build_natural_tiles(
    grounds: &[Elevation<'_>],
    water: &WaterShapes,
    tiles: &BTreeMap<TileCoordinates, usize>,
    mut write: impl FnMut(TileCoordinates, NaturalTile) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    // A body crosses many tiles: its level is only known after all of them.
    let mut survey = WaterSurvey::default();
    for (&coordinates, &intervals) in tiles {
        let grid = tile_grid(coordinates, intervals, 0);
        let ground = ground_heights(grounds, &grid);
        survey.add(&grid, &water.labels(&grid), &ground);
    }
    let levels = survey.levels();

    let mut tile_count = 0;
    for (&coordinates, &intervals) in tiles {
        let ground = ground_heights(grounds, &tile_grid(coordinates, intervals, 0));
        if let Some(tile) = natural_tile(coordinates, intervals, ground, water, &levels) {
            write(coordinates, tile)?;
            tile_count += 1;
        }
    }
    ensure!(tile_count > 0, "there is no elevation in this area");
    Ok(())
}

/// The samples of a tile, with more of them on each side.
fn tile_grid(coordinates: TileCoordinates, intervals: usize, apron: usize) -> Grid {
    let corner = coordinates.corner();
    let spacing = TILE_SIZE / intervals as f64;
    let margin = apron as f64 * spacing;
    let side = intervals + 1 + 2 * apron;
    Grid {
        west: corner.x - margin,
        north: margin - corner.y,
        spacing,
        columns: side,
        rows: side,
    }
}

fn ground_heights(grounds: &[Elevation<'_>], grid: &Grid) -> Vec<f32> {
    let count = grid.columns * grid.rows;
    let (first, last) = (grid.position(0), grid.position(count - 1));
    let near: Vec<&Elevation<'_>> = grounds
        .iter()
        .filter(|ground| ground.covers(first.min(last), first.max(last)))
        .collect();
    (0..count)
        .map(|index| {
            let position = grid.position(index);
            near.iter()
                .find_map(|ground| ground.height_at(position))
                .map_or(f32::NAN, rounded)
        })
        .collect()
}

fn natural_tile(
    coordinates: TileCoordinates,
    intervals: usize,
    mut heights: Vec<f32>,
    water: &WaterShapes,
    levels: &WaterLevels,
) -> Option<NaturalTile> {
    // The bed depends on the shores around the tile too.
    let spacing = TILE_SIZE / intervals as f64;
    let apron = ((LARGEST_DEPTH - DEPTH_AT_SHORE) / BED_SLOPE / spacing).ceil() as usize;
    let grid = tile_grid(coordinates, intervals, apron);
    let water_levels: Vec<Option<f32>> = water
        .labels(&grid)
        .into_iter()
        .enumerate()
        .map(|(index, label)| levels.at(label, grid.position(index)))
        .collect();
    let distances = if water_levels.iter().any(Option::is_some) {
        shore_distances(&grid, &water_levels)
    } else {
        Vec::new()
    };
    let row_length = intervals + 1;
    let in_grid = |index: usize| {
        let (row, column) = (index / row_length, index % row_length);
        (row + apron) * grid.columns + column + apron
    };

    let mut tile_levels: Vec<f32> = Vec::new();
    let mut bodies = vec![0; heights.len()];
    for (index, height) in heights.iter_mut().enumerate() {
        if let Some(level) = water_levels[in_grid(index)] {
            *height = level;
            bodies[index] = level_index(&mut tile_levels, level) + 1;
        }
    }
    fill_holes(&mut heights, row_length);
    if heights[0].is_nan() {
        return None;
    }
    for (index, height) in heights.iter_mut().enumerate() {
        if bodies[index] > 0 {
            let depth = DEPTH_AT_SHORE + BED_SLOPE * distances[in_grid(index)];
            *height = rounded(f64::from(*height) - depth.min(LARGEST_DEPTH));
        }
    }
    Some(NaturalTile {
        intervals,
        heights,
        water: (!tile_levels.is_empty()).then_some(Water {
            levels: tile_levels,
            bodies,
            shares: Vec::new(),
        }),
    })
}

/// A file holds at most 255 levels per tile: beyond, the nearest one is taken.
pub(super) fn level_index(levels: &mut Vec<f32>, level: f32) -> u8 {
    let difference = |known: f32| (known - level).abs();
    let nearest = (0..levels.len())
        .min_by(|first, second| difference(levels[*first]).total_cmp(&difference(levels[*second])));
    match nearest {
        Some(index) if levels[index] == level || levels.len() == usize::from(u8::MAX) => {
            index as u8
        }
        _ => {
            levels.push(level);
            (levels.len() - 1) as u8
        }
    }
}

/// Metres to the nearest dry point, for each point in the water. Infinite when the grid has none.
fn shore_distances(grid: &Grid, water_levels: &[Option<f32>]) -> Vec<f64> {
    let mut distances: Vec<f64> = water_levels
        .iter()
        .map(|level| level.map_or(0.0, |_| f64::INFINITY))
        .collect();
    let columns = grid.columns as isize;
    let rows = grid.rows as isize;
    let mut visit = |row: isize, column: isize, direction: isize| {
        let index = (row * columns + column) as usize;
        for (row_step, column_step, steps) in [
            (0, -1, 1.0),
            (-1, 0, 1.0),
            (-1, -1, std::f64::consts::SQRT_2),
            (-1, 1, std::f64::consts::SQRT_2),
        ] {
            let other_row = row + row_step * direction;
            let other_column = column + column_step * direction;
            if (0..rows).contains(&other_row) && (0..columns).contains(&other_column) {
                let other = distances[(other_row * columns + other_column) as usize];
                distances[index] = distances[index].min(other + steps * grid.spacing);
            }
        }
    };
    for row in 0..rows {
        for column in 0..columns {
            visit(row, column, 1);
        }
    }
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            visit(row, column, -1);
        }
    }
    distances
}

/// Spreads the known heights over the points where no source has data.
// shortcut: this leaves flat bands. Average them when an import without distant ground, which
// normally fills the holes of the detailed one, has to look good.
fn fill_holes(heights: &mut [f32], row_length: usize) {
    for index in 1..heights.len() {
        if heights[index].is_nan() {
            let is_first = index % row_length == 0;
            let west = if is_first {
                f32::NAN
            } else {
                heights[index - 1]
            };
            let north = index
                .checked_sub(row_length)
                .map_or(f32::NAN, |north| heights[north]);
            heights[index] = if west.is_nan() { north } else { west };
        }
    }
    for index in (0..heights.len() - 1).rev() {
        if heights[index].is_nan() {
            let is_last = (index + 1) % row_length == 0;
            let east = if is_last {
                f32::NAN
            } else {
                heights[index + 1]
            };
            let south = heights.get(index + row_length).copied();
            heights[index] = if east.is_nan() {
                south.unwrap_or(f32::NAN)
            } else {
                east
            };
        }
    }
}

/// To a height that a file can hold.
fn rounded(height: f64) -> f32 {
    ((height * HEIGHT_STEPS).round() / HEIGHT_STEPS) as f32
}
