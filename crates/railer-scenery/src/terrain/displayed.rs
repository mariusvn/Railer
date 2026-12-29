//! The displayed terrain, computed from the natural terrain and the track, which has the last word,
//! except where a terrain layer goes over it.
//!
//! Under each track on the ground, a level platform follows the rails. Slopes join it to the natural
//! ground. Between two neighbouring tracks, the ground goes smoothly from one platform to the other.
//!
//! Every value along the edges of a tile only depends on its place in the world, so that two
//! neighbours find exactly the same ones.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use glam::DVec2;

use super::ground_track::{Contact, EarthworkSlopes, GroundTrack, INFLUENCE, Piece, TunnelOpening};
use super::land::TileLand;
use super::layers::TerrainLayers;
use super::natural::{NaturalTile, natural_heights};
use super::paving::TilePaving;
use super::shore::{BEACH_RISE, WaterAround};
use super::{
    BLOCK_QUADS, COARSEST_LEVEL, FINEST_INTERVALS, SAMPLE_SPACING, TileCoordinates, for_each_row,
    surface_height,
};
use crate::track_mesh::BALLAST_FOOT;

/// Metres from the middle of the track within which a sample must be below the ballast: a triangle
/// that touches the ballast has its corners at most one diagonal away from it. With cant, the foot
/// moves outwards by a few centimetres.
const SUPPORT_HALF_WIDTH: f64 = BALLAST_FOOT.x + 0.1 + std::f64::consts::SQRT_2 * SAMPLE_SPACING;
/// Half of the level ground under one track, with room for a path on each side.
const PLATFORM_HALF_WIDTH: f64 = 4.1;
/// Rise per metre from a low track to a higher one beside it, when there is no room for a slope.
const RETAINED_SLOPE: f64 = 3.0;
/// Metres over which the edges of the earthworks are rounded. Samples 1 m apart cannot follow a sharp
/// edge that crosses them at an angle: it would look like a saw.
const EDGE_ROUNDING: f64 = 3.0;
/// Metres between two tracks, up to which the ground between them is levelled, and beyond which
/// it stays natural.
const LEVELLED_GAPS: Range<f64> = 12.0..20.0;
/// Metres added to the gap between two tracks when they are not on opposite sides.
const SAME_SIDE_PENALTY: f64 = 20.0;
/// Share of the influence of a track after which the slopes fade into the natural ground, where
/// they did not reach it.
const FADE_START: f64 = 0.8;
/// Metres above the water up to which a bank is flattened at the coarser levels of detail. Higher, it
/// is a quay or an embankment, which would be missed.
const LARGEST_FLATTENED_BANK: f32 = 2.5;
/// Tracks taken into account to find those on each side of a point.
const NEAREST_COUNT: usize = 4;

/// Heights are rounded to 1/1024 m, which `f32` holds exactly whatever the base of the tile.
const HEIGHT_STEPS: f64 = 1024.0;

/// Samples needed around the tile, at the finest level, to find what the coarser ones must avoid.
const APRON: usize = (1 << COARSEST_LEVEL) - 1;

#[derive(Clone)]
pub struct DisplayedTile {
    pub coordinates: TileCoordinates,
    /// At the finest level of this tile.
    pub intervals: usize,
    /// A whole number of metres.
    pub base: f64,
    /// Above the base. All the levels one after the other, from the finest to the coarsest, laid out
    /// as `levels` says. Rows go from north to south.
    pub heights: Vec<f32>,
    /// Lowest and highest point of each block, above the base, in the same order.
    pub block_extents: Vec<[f32; 2]>,
    /// Of the water above each sample of the finest level. Negative on dry ground: the metres down to
    /// the water beside a shore, and infinite elsewhere. Empty without water.
    pub water_depths: Vec<f32>,
    pub openings: Vec<TunnelOpening>,
    /// Only for the most detailed tiles.
    pub paving: Option<Arc<TilePaving>>,
    /// Nothing where no map was imported.
    pub land: Option<Arc<TileLand>>,
}

/// Where the samples and the blocks of one level of detail are.
#[derive(Clone, Copy, Debug)]
pub struct LevelLayout {
    pub level: usize,
    pub intervals: usize,
    pub first_sample: usize,
    pub first_block: usize,
}

/// Of a tile with this many intervals.
pub fn finest_level(intervals: usize) -> usize {
    (FINEST_INTERVALS / intervals).ilog2() as usize
}

/// From the finest to the coarsest.
pub fn levels(finest_intervals: usize) -> impl Iterator<Item = LevelLayout> {
    let mut first_sample = 0;
    let mut first_block = 0;
    let finest = finest_level(finest_intervals);
    (finest..=COARSEST_LEVEL).map(move |level| {
        let layout = LevelLayout {
            level,
            intervals: FINEST_INTERVALS >> level,
            first_sample,
            first_block,
        };
        first_sample += (layout.intervals + 1).pow(2);
        first_block += (layout.intervals / BLOCK_QUADS).pow(2);
        layout
    })
}

impl DisplayedTile {
    /// `water` has already smoothed the shores of `natural`: it is missing far from any water.
    /// `near_runs` comes from `GroundTrack::runs_near`. `neighbour_intervals` is the detail of the
    /// displayed tiles to the north, south, west and east, where there are some.
    pub fn new(
        coordinates: TileCoordinates,
        natural: &NaturalTile,
        water_around: Option<WaterAround>,
        near_runs: &[Vec<Piece>],
        slopes: EarthworkSlopes,
        layers: &TerrainLayers,
        neighbour_intervals: [Option<usize>; 4],
    ) -> Self {
        let intervals = if near_runs.is_empty() {
            natural.intervals
        } else {
            FINEST_INTERVALS
        };
        let row_length = intervals + 1;
        let ground = natural_heights(natural, intervals);
        let base = f64::from(ground.iter().copied().fold(f32::INFINITY, f32::min)).floor();
        let corner = coordinates.corner();
        let spacing = SAMPLE_SPACING * (FINEST_INTERVALS / intervals) as f64;

        let mut heights = vec![0.0_f32; row_length * row_length];
        for_each_row(&mut heights, row_length, |rows| {
            let mut shaper = RowShaper::new(row_length, slopes);
            for (row, heights) in rows {
                let row_start = corner + DVec2::new(0.0, row as f64 * spacing);
                let ground = &ground[row * row_length..][..row_length];
                for (height, ground) in heights.iter_mut().zip(ground) {
                    *height = above_base(f64::from(*ground), base);
                }
                shaper.shape(row_start, near_runs, ground, base, heights);
            }
        });

        let ceilings = (!near_runs.is_empty()).then(|| Ceilings::under(near_runs, corner, base));
        if layers.is_over_track(coordinates) {
            let mut shaped: Vec<f32> = heights.iter().map(|height| height + base as f32).collect();
            layers.shape_grid(coordinates, intervals, &mut shaped, true);
            for (index, height) in heights.iter_mut().enumerate() {
                let (row, column) = (index / row_length, index % row_length);
                let is_under_track = ceilings
                    .as_ref()
                    .is_some_and(|ceilings| ceilings.at(row, column).is_finite());
                if !is_under_track {
                    *height = above_base(f64::from(shaped[index]), base);
                }
            }
        }
        let mut water_depths = Vec::new();
        if let Some(water) = &natural.water {
            water_depths = vec![f32::NEG_INFINITY; heights.len()];
            let ratio = intervals / natural.intervals;
            let nearest = |index: usize| (index + ratio / 2) / ratio;
            for (index, height) in heights.iter_mut().enumerate() {
                let (row, column) = (index / row_length, index % row_length);
                let sample = nearest(row) * (natural.intervals + 1) + nearest(column);
                let is_under_track = ceilings
                    .as_ref()
                    .is_some_and(|ceilings| ceilings.at(row, column).is_finite());
                if let Some(level) = water.level_at(sample)
                    && !is_under_track
                {
                    let level = above_base(f64::from(level), base);
                    let depth = level - *height;
                    water_depths[index] = if depth > 0.0 {
                        *height = level;
                        depth
                    } else {
                        // A low marsh dries slowly too: the last sample of a shore must look dry.
                        let share = water.shares.get(sample).copied().unwrap_or(0.5);
                        depth.min((2.0 * share - 1.0) * BEACH_RISE)
                    };
                }
            }
        }

        join_edges(&mut heights, intervals, neighbour_intervals);
        add_coarser_levels(&mut heights, intervals, base, ceilings, water_around);
        Self {
            coordinates,
            intervals,
            base,
            block_extents: block_extents(&heights, intervals),
            heights,
            water_depths,
            openings: Vec::new(),
            paving: None,
            land: None,
        }
    }

    /// `position` is x and z in the world. Nothing when this tile has no such level.
    pub fn height_at(&self, level: usize, position: DVec2) -> Option<f64> {
        let layout = levels(self.intervals).find(|layout| layout.level == level)?;
        let samples =
            (position - self.coordinates.corner()) / (SAMPLE_SPACING * (1_usize << level) as f64);
        let heights = &self.heights[layout.first_sample..];
        Some(self.base + surface_height(heights, layout.intervals, samples.x, samples.y))
    }
}

/// The displayed ground at any place, without its tile.
pub struct TrackGround {
    pub track: Arc<GroundTrack>,
    /// `GroundTrack::runs_near`, for the tiles already asked for.
    near_runs: Mutex<HashMap<TileCoordinates, Arc<Vec<Vec<Piece>>>>>,
}

impl TrackGround {
    pub fn new(track: Arc<GroundTrack>) -> Self {
        Self {
            track,
            near_runs: Mutex::default(),
        }
    }

    /// `position` is x and z in the world. `natural` is the imported height there.
    pub fn height_at(&self, layers: &TerrainLayers, position: DVec2, natural: f64) -> f64 {
        let near_runs = {
            let tile = TileCoordinates::containing(position);
            let mut known = self
                .near_runs
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let runs = known
                .entry(tile)
                .or_insert_with(|| Arc::new(self.track.runs_near(tile)));
            Arc::clone(runs)
        };
        let mut ground = layers.shaped_height(position, natural, false);
        let mut demands = Demands::NONE;
        let mut is_under_track = false;
        for run in near_runs.iter() {
            let contacts = run
                .iter()
                .filter(|piece| piece.is_near_row(position.y))
                .filter_map(|piece| piece.contact(position))
                .filter(|contact| contact.distance < INFLUENCE);
            let nearest =
                contacts.min_by(|first, second| first.distance.total_cmp(&second.distance));
            if let Some(contact) = nearest {
                is_under_track |= contact.distance <= SUPPORT_HALF_WIDTH;
                demands.add(contact);
            }
        }
        ground = demands.shape(ground, self.track.slopes).unwrap_or(ground);
        if is_under_track {
            ground
        } else {
            layers.shaped_height(position, ground, true)
        }
    }
}

/// Rounded down, to stay below the ballast.
fn above_base(height: f64, base: f64) -> f32 {
    ((height * HEIGHT_STEPS).floor() / HEIGHT_STEPS - base) as f32
}

fn smooth_step(start: f64, end: f64, value: f64) -> f64 {
    let progress = ((value - start) / (end - start)).clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

/// Same as `max`, but goes from one value to the other over `width`.
fn smooth_max(first: f64, second: f64, width: f64) -> f64 {
    let overlap = (width - (first - second).abs()).max(0.0);
    first.max(second) + overlap * overlap / (4.0 * width.max(1e-9))
}

/// What the tracks ask from one point of the ground.
#[derive(Clone, Copy)]
struct Demands {
    /// Average of the platforms, much heavier for the nearest one.
    total_weight: f64,
    weighted_height: f64,
    highest: f64,
    /// One per run, sorted.
    nearest: [Option<Contact>; NEAREST_COUNT],
}

impl Demands {
    const NONE: Self = Self {
        total_weight: 0.0,
        weighted_height: 0.0,
        highest: f64::INFINITY,
        nearest: [None; NEAREST_COUNT],
    };

    fn add(&mut self, contact: Contact) {
        let Contact {
            distance,
            platform_height,
            ..
        } = contact;
        let gap = (distance - BALLAST_FOOT.x).max(0.0);
        let fade = 1.0 - (distance / INFLUENCE).powi(2);
        let weight = fade / (gap * gap + 0.01).powi(2);
        self.total_weight += weight;
        self.weighted_height += weight * platform_height;
        let retained_rise = RETAINED_SLOPE * (distance - PLATFORM_HALF_WIDTH).max(0.0);
        self.highest = self.highest.min(platform_height + retained_rise);

        let mut moved = Some(contact);
        for place in &mut self.nearest {
            let is_nearer = match (&moved, &*place) {
                (Some(new), Some(known)) => new.distance < known.distance,
                (new, _) => new.is_some(),
            };
            if is_nearer {
                std::mem::swap(place, &mut moved);
            }
        }
    }

    /// Nothing when no track is near.
    fn shape(&self, ground: f64, slopes: EarthworkSlopes) -> Option<f64> {
        let nearest = self.nearest[0]?;
        if self.total_weight <= 0.0 {
            return None;
        }
        let platform_height = self.weighted_height / self.total_weight;
        // To the track on the other side, going through this point.
        let gap = self.nearest[1..]
            .iter()
            .flatten()
            .map(|other| {
                let side_similarity = 1.0 + nearest.direction.dot(other.direction);
                nearest.distance + other.distance + SAME_SIDE_PENALTY * side_similarity
            })
            .fold(f64::INFINITY, f64::min);
        // The slope starts slowly, outside the platform, which stays level.
        let beyond_platform = (nearest.distance - PLATFORM_HALF_WIDTH).max(0.0);
        let rounded_distance = if beyond_platform < EDGE_ROUNDING {
            beyond_platform * beyond_platform / (2.0 * EDGE_ROUNDING)
        } else {
            beyond_platform - EDGE_ROUNDING * 0.5
        };
        let distance_from_platform =
            rounded_distance * smooth_step(LEVELLED_GAPS.start, LEVELLED_GAPS.end, gap);
        // At most what separates both slopes, so that they never disturb each other.
        let width = distance_from_platform.min(EDGE_ROUNDING * 0.5);
        let lowest = platform_height - slopes.embankment * distance_from_platform;
        let highest = platform_height + slopes.cutting * distance_from_platform;
        let filled = smooth_max(ground, lowest, slopes.embankment * width);
        let shaped = -smooth_max(-filled, -highest, slopes.cutting * width);
        let fade = smooth_step(FADE_START * INFLUENCE, INFLUENCE, nearest.distance);
        Some((shaped + (ground - shaped) * fade).min(self.highest))
    }
}

/// Applies the track to one row of samples after the other. Keeps its memory from row to row.
struct RowShaper {
    /// The nearest contact of the run being read.
    contacts: Vec<Option<Contact>>,
    demands: Vec<Demands>,
    slopes: EarthworkSlopes,
}

impl RowShaper {
    fn new(row_length: usize, slopes: EarthworkSlopes) -> Self {
        Self {
            contacts: vec![None; row_length],
            demands: vec![Demands::NONE; row_length],
            slopes,
        }
    }

    /// Only changes the `heights` that a track reaches.
    fn shape(
        &mut self,
        row_start: DVec2,
        near_runs: &[Vec<Piece>],
        ground: &[f32],
        base: f64,
        heights: &mut [f32],
    ) {
        let mut row_reach: Option<Range<usize>> = None;
        for run in near_runs {
            let mut run_reach: Option<Range<usize>> = None;
            for piece in run.iter().filter(|piece| piece.is_near_row(row_start.y)) {
                let samples = piece.samples_in_row(row_start, heights.len());
                if samples.is_empty() {
                    continue;
                }
                for column in samples.clone() {
                    let position = row_start + DVec2::new(column as f64 * SAMPLE_SPACING, 0.0);
                    let known = &mut self.contacts[column];
                    if let Some(contact) = piece.contact(position)
                        && contact.distance < INFLUENCE
                        && known.is_none_or(|known| contact.distance < known.distance)
                    {
                        *known = Some(contact);
                    }
                }
                run_reach = Some(union(run_reach, samples));
            }
            let Some(run_reach) = run_reach else { continue };
            for column in run_reach.clone() {
                if let Some(contact) = self.contacts[column].take() {
                    self.demands[column].add(contact);
                }
            }
            row_reach = Some(union(row_reach, run_reach));
        }
        for column in row_reach.unwrap_or(0..0) {
            let demands = std::mem::replace(&mut self.demands[column], Demands::NONE);
            if let Some(height) = demands.shape(f64::from(ground[column]), self.slopes) {
                heights[column] = above_base(height, base);
            }
        }
    }
}

fn union(known: Option<Range<usize>>, other: Range<usize>) -> Range<usize> {
    known.map_or(other.clone(), |known| {
        known.start.min(other.start)..known.end.max(other.end)
    })
}

/// The height imposed on the samples close to a track, infinite elsewhere. A grid at one level of
/// detail, which goes `apron` samples beyond each side of the tile.
struct Ceilings {
    apron: usize,
    row_length: usize,
    heights: Vec<f32>,
}

impl Ceilings {
    fn new(apron: usize, intervals: usize) -> Self {
        let row_length = intervals + 1 + 2 * apron;
        Self {
            apron,
            row_length,
            heights: vec![f32::INFINITY; row_length * row_length],
        }
    }

    /// At the finest level.
    fn under(near_runs: &[Vec<Piece>], corner: DVec2, base: f64) -> Self {
        let mut ceilings = Self::new(APRON, FINEST_INTERVALS);
        let first_sample = corner - APRON as f64 * SAMPLE_SPACING;
        let index = |samples: f64| (samples.max(0.0) as usize).min(ceilings.row_length);
        for piece in near_runs.iter().flatten() {
            let (low, high) = piece.bounds(SUPPORT_HALF_WIDTH);
            let low = (low - first_sample) / SAMPLE_SPACING;
            let high = (high - first_sample) / SAMPLE_SPACING;
            for row in index(low.y)..index(high.y + 1.0) {
                for column in index(low.x)..index(high.x + 1.0) {
                    let position =
                        first_sample + DVec2::new(column as f64, row as f64) * SAMPLE_SPACING;
                    if let Some(contact) = piece.contact(position)
                        && contact.distance <= SUPPORT_HALF_WIDTH
                    {
                        let height = &mut ceilings.heights[row * ceilings.row_length + column];
                        *height = height.min(above_base(contact.platform_height, base));
                    }
                }
            }
        }
        ceilings
    }

    /// Counted from the corner of the tile.
    fn at(&self, row: usize, column: usize) -> f32 {
        self.heights[(row + self.apron) * self.row_length + column + self.apron]
    }

    /// Lets a coarser sample pass below everything that the triangles around it cover.
    fn at_next_level(&self) -> Self {
        let intervals = self.row_length - 1 - 2 * self.apron;
        let mut coarser = Self::new(self.apron / 2, intervals / 2);
        // One more sample on each side than twice the apron of the coarser level.
        let first = self.apron - 2 * coarser.apron;
        for row in 0..coarser.row_length {
            for column in 0..coarser.row_length {
                let middle = (first + 2 * row) * self.row_length + first + 2 * column;
                // Quads are cut from north-west to south-east: the two other corners are not reached.
                let mut height = self.heights[middle];
                for offset in [1, self.row_length, self.row_length + 1] {
                    height = height
                        .min(self.heights[middle - offset])
                        .min(self.heights[middle + offset]);
                }
                coarser.heights[row * coarser.row_length + column] = height;
            }
        }
        coarser
    }
}

/// Where a neighbour has fewer samples, its edge is straight between them: ours must be too.
fn join_edges(heights: &mut [f32], intervals: usize, neighbour_intervals: [Option<usize>; 4]) {
    let last = intervals * (intervals + 1);
    // First sample and step of the north, south, west and east edges.
    let edges = [
        (0, 1),
        (last, 1),
        (0, intervals + 1),
        (intervals, intervals + 1),
    ];
    for ((first, step), neighbour) in edges.into_iter().zip(neighbour_intervals) {
        let ratio = neighbour.map_or(1, |neighbour| intervals / neighbour.min(intervals));
        for index in (0..=intervals).filter(|index| index % ratio != 0) {
            let start = index - index % ratio;
            let sample = |index: usize| f64::from(heights[first + index * step]);
            let progress = (index - start) as f64 / ratio as f64;
            let height = sample(start) + (sample(start + ratio) - sample(start)) * progress;
            heights[first + index * step] = above_base(height, 0.0);
        }
    }
}

/// Each level keeps one sample out of two, except near a track, where it follows the platform: the
/// ground must neither rise above the rails nor leave them in the air, and beside the water, where it
/// is flat.
fn add_coarser_levels(
    heights: &mut Vec<f32>,
    intervals: usize,
    base: f64,
    mut ceilings: Option<Ceilings>,
    mut water: Option<WaterAround>,
) {
    for finer in levels(intervals).take_while(|layout| layout.level < COARSEST_LEVEL) {
        ceilings = ceilings.map(|ceilings| ceilings.at_next_level());
        // The natural ground can have fewer samples than the displayed one.
        let water = water
            .as_mut()
            .filter(|water| water.intervals() == finer.intervals)
            .map(|water| {
                *water = water.at_next_level();
                &*water
            });
        for row in 0..=finer.intervals / 2 {
            for column in 0..=finer.intervals / 2 {
                let kept =
                    heights[finer.first_sample + 2 * row * (finer.intervals + 1) + 2 * column];
                let ceiling = ceilings
                    .as_ref()
                    .map(|ceilings| ceilings.at(row, column))
                    .filter(|ceiling| ceiling.is_finite());
                heights.push(ceiling.unwrap_or_else(|| {
                    water
                        .and_then(|water| water.level_at(row, column))
                        .map(|level| above_base(f64::from(level), base))
                        .filter(|level| kept - level < LARGEST_FLATTENED_BANK)
                        .map_or(kept, |level| kept.min(level))
                }));
            }
        }
    }
}

/// A block turns into the next level before it is replaced, so it covers the heights of both.
fn block_extents(heights: &[f32], intervals: usize) -> Vec<[f32; 2]> {
    let layouts: Vec<LevelLayout> = levels(intervals).collect();
    let mut extents = Vec::new();
    for (index, layout) in layouts.iter().enumerate() {
        let block_count = layout.intervals / BLOCK_QUADS;
        for block_row in 0..block_count {
            for block_column in 0..block_count {
                let mut extent = [f32::INFINITY, f32::NEG_INFINITY];
                let mut include = |layout: &LevelLayout, quads: usize| {
                    for row in block_row * quads..=(block_row + 1) * quads {
                        let first = layout.first_sample
                            + row * (layout.intervals + 1)
                            + block_column * quads;
                        for &height in &heights[first..=first + quads] {
                            extent = [extent[0].min(height), extent[1].max(height)];
                        }
                    }
                };
                include(layout, BLOCK_QUADS);
                if let Some(coarser) = layouts.get(index + 1) {
                    include(coarser, BLOCK_QUADS / 2);
                }
                extents.push(extent);
            }
        }
    }
    extents
}
