//! The light under roofs so wide that the sky is hardly seen: a station under a slab, a covered cutting,
//! a very wide bridge. What little light there is comes from the side, through the openings and the ends,
//! and from the ground that it reaches.
//!
//! A cell that sees no sky can also be inside a closed building, where nobody goes. So these places are
//! found from the tracks, one free step after the other.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::sky_visibility::{
    CELL_SIZE, Cover, ObstacleTree, RoofCell, SKY_CELLS_PER_SIDE, cell_at, cell_center, neighbours,
};

/// Metres above the floor at which a step from one cell to the next must be free, and to each side.
/// Larger than a window.
const PASSAGE_HEIGHTS: [f32; 3] = [0.9, 1.6, 2.3];
const PASSAGE_HALF_WIDTH: f32 = 0.6;
/// Metres between two levels of a building: what is higher is another roof, above people.
const LEAST_ROOM_HEIGHT: f32 = 2.5;
/// In cells, to tell the ceiling from a sign that hangs below it.
const CEILING_REACH: usize = 2;

/// Directions in which the light from the side is looked for.
const SIDE_TURNS: usize = 24;
const SIDE_ELEVATIONS: usize = 16;
const HEIGHT_ABOVE_FLOOR: f32 = 1.5;
/// In cells.
const FARTHEST_OPENING: usize = 100;
/// Share of the light from the side that a floor receives.
const FLOOR_SHARE_OF_SIDE: f32 = 0.15;

/// Metres from the floor to the ceiling, for the light that goes from one to the other.
const USUAL_CEILING: f32 = 5.0;
/// In cells.
const BOUNCE_REACH: usize = 12;

/// Under the roofs of a tile.
pub(super) struct RoofSpace<'a, G> {
    pub tree: &'a ObstacleTree,
    pub ground: G,
    /// Heights of all that is above each covered cell.
    pub covers: &'a BTreeMap<usize, Vec<f32>>,
    /// Those that see a part of the sky, covered or beside a roof, then those that do not.
    pub roofs: &'a BTreeMap<usize, RoofCell>,
    pub closed: &'a BTreeMap<usize, RoofCell>,
}

/// The cells of the dark places that a track goes through, with the light on the ground around each. In
/// them, the visibility near the underside is that of the light from the side. Nothing when the tracks
/// see the sky everywhere.
pub(super) fn light_dark_places<G: Fn(Vec2) -> f32>(
    space: &RoofSpace<'_, G>,
    tracks: &[Vec2],
) -> BTreeMap<usize, (RoofCell, f32)> {
    let places = space.find_places(tracks);
    let directions = side_directions();
    let lit: BTreeMap<usize, RoofCell> = places
        .iter()
        .filter_map(|&cell| {
            let known = space.cell(cell)?;
            let mut lit = *known;
            if known.is_covered {
                lit.cover = space.ceiling_around(cell, &places);
                lit.near_underside = space.light_from_side(cell, &directions);
            }
            Some((cell, lit))
        })
        .collect();

    let mut result: BTreeMap<usize, (RoofCell, f32)> = lit
        .iter()
        .map(|(&cell, own)| {
            let (near_floor, near_underside) = smoothed(&lit, cell);
            let smooth = RoofCell {
                near_floor,
                near_underside,
                ..*own
            };
            (cell, (smooth, light_around(&lit, cell)))
        })
        .collect();
    for (cell, beyond) in space.cells_behind_walls(&lit, &result) {
        result.insert(cell, beyond);
    }
    result
}

impl<G: Fn(Vec2) -> f32> RoofSpace<'_, G> {
    fn cell(&self, cell: usize) -> Option<&RoofCell> {
        self.roofs.get(&cell).or_else(|| self.closed.get(&cell))
    }

    /// From the dark cells of the tracks to all those that can be reached under the same roof, and the
    /// first ones beside it.
    fn find_places(&self, tracks: &[Vec2]) -> BTreeSet<usize> {
        let mut places: BTreeSet<usize> = tracks
            .iter()
            .filter_map(|track| cell_at(*track))
            .filter(|cell| self.closed.get(cell).is_some_and(|roof| roof.is_covered))
            .collect();
        let mut waiting: VecDeque<usize> = places.iter().copied().collect();
        while let Some(cell) = waiting.pop_front() {
            if !self.cell(cell).is_some_and(|roof| roof.is_covered) {
                continue;
            }
            for (neighbour, steps) in neighbours(cell, 1) {
                if steps == 1
                    && !places.contains(&neighbour)
                    && self.cell(neighbour).is_some()
                    && self.is_passage(cell, neighbour)
                {
                    places.insert(neighbour);
                    waiting.push_back(neighbour);
                }
            }
        }
        places
    }

    fn is_passage(&self, from: usize, to: usize) -> bool {
        let (start, end) = (cell_center(from), cell_center(to));
        let way = end - start;
        let aside = way.normalize().perp() * PASSAGE_HALF_WIDTH;
        let floor = (self.ground)(start).max((self.ground)(end));
        // Never along an axis.
        let ray = Vec3::new(way.x, 0.0, way.y) + 1e-4;
        PASSAGE_HEIGHTS.iter().all(|height| {
            [-1.0, 0.0, 1.0].iter().all(|side| {
                let place = start + aside * *side;
                let origin = Vec3::new(place.x, floor + height, place.y);
                !self.tree.is_hit(origin, ray, 1.0)
            })
        })
    }

    /// The one that most of the cells around have.
    fn ceiling_around(&self, cell: usize, places: &BTreeSet<usize>) -> Cover {
        let mut ceilings: Vec<Cover> = neighbours(cell, CEILING_REACH)
            .filter(|(neighbour, _)| places.contains(neighbour))
            .filter_map(|(neighbour, _)| Some(lowest_level(self.covers.get(&neighbour)?)))
            .collect();
        ceilings.sort_unstable_by(|one, other| one.underside.total_cmp(&other.underside));
        // The cell itself has one.
        ceilings[ceilings.len() / 2]
    }

    /// Share of what a wall sees that is outside of the roof, on average over the walls that face each
    /// way.
    fn light_from_side(&self, cell: usize, directions: &[Vec3]) -> f32 {
        let center = cell_center(cell);
        let origin = Vec3::new(
            center.x,
            (self.ground)(center) + HEIGHT_ABOVE_FLOOR,
            center.y,
        );
        let open_count = directions
            .iter()
            .filter(|&&direction| self.leaves_roof(origin, direction))
            .count();
        open_count as f32 / directions.len() as f32
    }

    fn leaves_roof(&self, origin: Vec3, direction: Vec3) -> bool {
        let ray_per_cell = CELL_SIZE / direction.xz().length().max(1e-3);
        let mut distance = 0.0;
        for _ in 0..FARTHEST_OPENING {
            distance += ray_per_cell;
            let place = origin + direction * distance;
            if place.y < (self.ground)(place.xz()) {
                return false;
            }
            // Nothing is known of the roofs beyond the tile, but their triangles stop the ray.
            if cell_at(place.xz()).is_some_and(|cell| !self.covers.contains_key(&cell)) {
                break;
            }
        }
        !self.tree.is_hit(origin, direction, distance)
    }

    /// The shader mixes neighbouring cells, and those on the other side of a wall must not light the
    /// place: they take its darkness.
    fn cells_behind_walls(
        &self,
        lit: &BTreeMap<usize, RoofCell>,
        smooth: &BTreeMap<usize, (RoofCell, f32)>,
    ) -> Vec<(usize, (RoofCell, f32))> {
        let mut dark_neighbours: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &cell in lit.keys().filter(|cell| self.closed.contains_key(cell)) {
            for (neighbour, _) in neighbours(cell, 1) {
                if !lit.contains_key(&neighbour) {
                    dark_neighbours.entry(neighbour).or_default().push(cell);
                }
            }
        }
        dark_neighbours
            .into_iter()
            .filter(|(cell, dark)| !dark.iter().any(|dark| self.is_passage(*dark, *cell)))
            .map(|(cell, dark)| {
                let count = dark.len() as f32;
                let average = |value: fn(&(RoofCell, f32)) -> f32| {
                    dark.iter().map(|dark| value(&smooth[dark])).sum::<f32>() / count
                };
                let roof = RoofCell {
                    near_floor: average(|(roof, _)| roof.near_floor),
                    near_underside: average(|(roof, _)| roof.near_underside),
                    floor: average(|(roof, _)| roof.floor),
                    cover: Cover {
                        underside: average(|(roof, _)| roof.cover.underside),
                        top: average(|(roof, _)| roof.cover.top),
                    },
                    is_covered: self.covers.contains_key(&cell),
                };
                (cell, (roof, average(|(_, light)| *light)))
            })
            .collect()
    }
}

/// Without the roofs that are above other people.
fn lowest_level(heights: &[f32]) -> Cover {
    let mut sorted = heights.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    let mut top = sorted[0];
    for &height in &sorted {
        if height - top >= LEAST_ROOM_HEIGHT {
            break;
        }
        top = height;
    }
    Cover {
        underside: sorted[0],
        top,
    }
}

/// Spread so that each one brings as much light to a wall, on average over the walls that face each way.
fn side_directions() -> Vec<Vec3> {
    (0..SIDE_TURNS)
        .flat_map(|turn| {
            // Other elevations in each direction: an opening far away is only a few degrees high.
            let shift = (turn as f32 * 0.618_034).fract();
            (0..SIDE_ELEVATIONS).map(move |step| {
                let elevation = elevation_at((step as f32 + shift) / SIDE_ELEVATIONS as f32);
                let angle = (turn as f32 + 0.25 + 0.5 * (step % 2) as f32) / SIDE_TURNS as f32;
                let (south, east) = (angle * TAU).sin_cos();
                let (up, level) = elevation.sin_cos();
                Vec3::new(east * level, up, south * level)
            })
        })
        .collect()
}

/// The one below which this share of the light of a wall comes from.
fn elevation_at(share: f32) -> f32 {
    let (mut low, mut high) = (-FRAC_PI_2, FRAC_PI_2);
    for _ in 0..20 {
        let middle = (low + high) / 2.0;
        if 0.5 + (middle + middle.sin() * middle.cos()) / PI < share {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

/// Near the floor, then from the side.
fn smoothed(lit: &BTreeMap<usize, RoofCell>, cell: usize) -> (f32, f32) {
    let mut total = Vec3::ZERO;
    for (neighbour, steps) in neighbours(cell, 1) {
        if let Some(roof) = lit.get(&neighbour) {
            total += Vec3::new(roof.near_floor, roof.near_underside, 1.0) * (4 >> steps) as f32;
        }
    }
    (total.x / total.z, total.y / total.z)
}

/// Light of the floor around, as a ceiling above the cell receives it.
fn light_around(lit: &BTreeMap<usize, RoofCell>, cell: usize) -> f32 {
    let squared_height = USUAL_CEILING * USUAL_CEILING;
    let center = cell_center(cell);
    let mut light = 0.0;
    let mut total_weight = 0.0;
    for (neighbour, _) in neighbours(cell, BOUNCE_REACH) {
        if let Some(roof) = lit.get(&neighbour) {
            let squared_distance = cell_center(neighbour).distance_squared(center);
            let weight = (squared_height / (squared_height + squared_distance)).powi(2);
            let from_side = if roof.is_covered {
                roof.near_underside * FLOOR_SHARE_OF_SIDE
            } else {
                0.0
            };
            light += (roof.near_floor + from_side) * weight;
            total_weight += weight;
        }
    }
    light / total_weight
}
