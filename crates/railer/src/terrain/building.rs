//! Builds natural tiles from an imported elevation, whose holes are water or missing data.

use std::collections::VecDeque;

use anyhow::ensure;
use glam::DVec2;

use super::files::HEIGHT_STEPS;
use super::natural::{NaturalTile, Water};
use super::{TILE_SIZE, TileCoordinates};

/// Square metres. LiDAR gives nothing on water, but it also misses small places elsewhere.
const SMALLEST_WATER_AREA: f64 = 500.0;
/// The shore is a little above the water, and some of it is much higher: the level is the height that
/// one tenth of the shore does not reach.
const SHORE_BELOW_LEVEL: usize = 10;
/// Estimated, as nothing measures it: the bed goes down slowly from the shore.
const DEPTH_AT_SHORE: f32 = 0.2;
const BED_SLOPE: f32 = 0.03;
const LARGEST_DEPTH: f32 = 3.0;
/// Enough to erase the marks of the filling in the largest hole that is not water.
const SMOOTHING_PASSES: usize = 60;
const NO_BODY: u32 = u32::MAX;

/// Heights at regular points, rows from north to south, NaN in the holes. Same content as the
/// `ElevationGrid` of `railer-import`, which the game does not depend on.
pub struct Elevation {
    /// Position of the first point.
    pub west: f64,
    pub north: f64,
    pub spacing: f64,
    pub columns: usize,
    pub rows: usize,
    pub heights: Vec<f32>,
}

/// The four direct neighbours of a sample.
fn neighbours(columns: usize, rows: usize, index: usize) -> impl Iterator<Item = usize> {
    let (row, column) = (index / columns, index % columns);
    [
        (row > 0).then(|| index - columns),
        (column > 0).then(|| index - 1),
        (column + 1 < columns).then(|| index + 1),
        (row + 1 < rows).then(|| index + columns),
    ]
    .into_iter()
    .flatten()
}

/// The tiles that the elevation covers completely. `intervals` is their detail, a power of 2: the
/// spacing of the elevation is best `TILE_SIZE / intervals`, with its points on those of the tiles.
///
/// Large holes become water. Import a coarser source first where the detailed one has no data, for
/// example beyond a border, or it would be taken for the sea.
pub fn build_natural_tiles(
    mut elevation: Elevation,
    intervals: usize,
) -> anyhow::Result<Vec<(TileCoordinates, NaturalTile)>> {
    ensure!(
        elevation.columns > 1
            && elevation.rows > 1
            && elevation.heights.len() == elevation.columns * elevation.rows,
        "elevation: expected {} x {} heights, got {}",
        elevation.columns,
        elevation.rows,
        elevation.heights.len()
    );
    ensure!(
        elevation.heights.iter().any(|height| height.is_finite()),
        "elevation: there is no data in this area"
    );
    let (levels, bodies) = fill_holes(&mut elevation);

    let first_corner = DVec2::new(elevation.west, -elevation.north);
    let size =
        DVec2::new((elevation.columns - 1) as f64, (elevation.rows - 1) as f64) * elevation.spacing;
    let tolerance = 1e-6;
    let first_tile = (first_corner / TILE_SIZE - tolerance).ceil().as_ivec2();
    let end_tile = ((first_corner + size) / TILE_SIZE + tolerance)
        .floor()
        .as_ivec2();
    let mut tiles = Vec::new();
    for south in first_tile.y..end_tile.y {
        for east in first_tile.x..end_tile.x {
            let coordinates = TileCoordinates { east, south };
            let offset = (coordinates.corner() - first_corner) / elevation.spacing;
            let step = TILE_SIZE / intervals as f64 / elevation.spacing;
            let tile = cut_tile(&elevation, &levels, &bodies, offset, step, intervals)?;
            tiles.push((coordinates, tile));
        }
    }
    Ok(tiles)
}

/// `offset` and `step` are counted in points of the elevation.
fn cut_tile(
    elevation: &Elevation,
    levels: &[f32],
    bodies: &[u32],
    offset: DVec2,
    step: f64,
    intervals: usize,
) -> anyhow::Result<NaturalTile> {
    let &Elevation { columns, rows, .. } = elevation;
    let sample_count = (intervals + 1).pow(2);
    let mut heights = Vec::with_capacity(sample_count);
    let mut tile_levels: Vec<f32> = Vec::new();
    let mut tile_bodies = Vec::with_capacity(sample_count);
    for row in 0..=intervals {
        for column in 0..=intervals {
            let position = (offset + DVec2::new(column as f64, row as f64) * step).max(DVec2::ZERO);
            let west = (position.x as usize).min(columns - 2);
            let north = (position.y as usize).min(rows - 2);
            let eastwards = (position.x - west as f64).min(1.0);
            let southwards = (position.y - north as f64).min(1.0);
            let along_row = |row: usize| {
                let first = row * columns + west;
                let start = f64::from(elevation.heights[first]);
                start + (f64::from(elevation.heights[first + 1]) - start) * eastwards
            };
            let (start, end) = (along_row(north), along_row(north + 1));
            heights.push(rounded(start + (end - start) * southwards));

            let nearest = (north + usize::from(southwards >= 0.5)) * columns
                + west
                + usize::from(eastwards >= 0.5);
            tile_bodies.push(match levels.get(bodies[nearest] as usize) {
                None => 0,
                Some(level) => {
                    let known = tile_levels.iter().position(|known| known == level);
                    let index = known.unwrap_or_else(|| {
                        tile_levels.push(*level);
                        tile_levels.len() - 1
                    });
                    ensure!(
                        index < usize::from(u8::MAX),
                        "more than {} water levels in one tile",
                        u8::MAX
                    );
                    index as u8 + 1
                }
            });
        }
    }
    Ok(NaturalTile {
        intervals,
        heights,
        water: (!tile_levels.is_empty()).then_some(Water {
            levels: tile_levels,
            bodies: tile_bodies,
        }),
    })
}

/// To a height that a file can hold.
fn rounded(height: f64) -> f32 {
    ((height * HEIGHT_STEPS).round() / HEIGHT_STEPS) as f32
}

/// Replaces every NaN. Returns the level of each body of water, and the body of each point.
// shortcut: one level per hole, wrong by the fall of the river along a long one, until the editor can
// cut a river into reaches.
fn fill_holes(elevation: &mut Elevation) -> (Vec<f32>, Vec<u32>) {
    let &mut Elevation {
        spacing,
        columns,
        rows,
        ref mut heights,
        ..
    } = elevation;
    let mut levels = Vec::new();
    let mut bodies = vec![NO_BODY; heights.len()];
    let mut is_visited: Vec<bool> = heights.iter().map(|height| !height.is_nan()).collect();
    for first in 0..heights.len() {
        if is_visited[first] {
            continue;
        }
        is_visited[first] = true;
        let mut hole = vec![first];
        let mut shore = Vec::new();
        let mut next = 0;
        while let Some(&index) = hole.get(next) {
            next += 1;
            for neighbour in neighbours(columns, rows, index) {
                if !is_visited[neighbour] {
                    is_visited[neighbour] = true;
                    hole.push(neighbour);
                } else if !heights[neighbour].is_nan() {
                    shore.push((neighbour, heights[neighbour]));
                }
            }
        }
        if (hole.len() as f64) * spacing * spacing < SMALLEST_WATER_AREA {
            fill_smoothly(heights, columns, rows, &hole);
            continue;
        }
        shore.sort_by(|(_, first), (_, second)| first.total_cmp(second));
        let level = rounded(f64::from(shore[shore.len() / SHORE_BELOW_LEVEL].1));
        let body = levels.len() as u32;
        levels.push(level);
        for &index in &hole {
            bodies[index] = body;
        }
        dig_bed(heights, columns, rows, spacing as f32, level, &shore);
    }
    (levels, bodies)
}

/// Spreads the heights around the hole inwards, then averages them.
fn fill_smoothly(heights: &mut [f32], columns: usize, rows: usize, hole: &[usize]) {
    let known_average = |heights: &[f32], index: usize| {
        let (sum, count) = neighbours(columns, rows, index)
            .map(|neighbour| heights[neighbour])
            .filter(|height| !height.is_nan())
            .fold((0.0, 0), |(sum, count), height| (sum + height, count + 1));
        (count > 0).then_some(sum / count as f32)
    };
    let mut unknown = hole.to_vec();
    while !unknown.is_empty() {
        let found: Vec<(usize, f32)> = unknown
            .iter()
            .filter_map(|&index| known_average(heights, index).map(|height| (index, height)))
            .collect();
        for (index, height) in found {
            heights[index] = height;
        }
        unknown.retain(|&index| heights[index].is_nan());
    }
    for _ in 0..SMOOTHING_PASSES {
        for &index in hole {
            if let Some(height) = known_average(heights, index) {
                heights[index] = height;
            }
        }
    }
}

/// The hole still holds NaN. The depth follows the number of steps from the shore.
fn dig_bed(
    heights: &mut [f32],
    columns: usize,
    rows: usize,
    spacing: f32,
    level: f32,
    shore: &[(usize, f32)],
) {
    let mut queue: VecDeque<(usize, f32)> = shore.iter().map(|&(index, _)| (index, 0.0)).collect();
    while let Some((index, distance)) = queue.pop_front() {
        for neighbour in neighbours(columns, rows, index) {
            if heights[neighbour].is_nan() {
                let depth = (DEPTH_AT_SHORE + BED_SLOPE * distance).min(LARGEST_DEPTH);
                heights[neighbour] = level - depth;
                queue.push_back((neighbour, distance + spacing));
            }
        }
    }
}
