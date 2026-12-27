//! Shores without teeth.
//!
//! The water of the map is burned sample by sample, with the bank as high as the real one right beside
//! it: each sample would be a tooth of the shore, larger and larger with the distance. Here, the edge
//! of the water is smoothed, a beach goes down to it on both sides, and at the coarser levels of detail
//! the ground is flat around the water. The water line is then drawn on flat ground, by the texture
//! that holds the depth, and no longer by the triangles.
//!
//! Like everything along the edges of a tile, this only depends on the place in the world.

use super::building::level_index;
use super::files::HEIGHT_STEPS;
use super::natural::{NaturalTile, Water};
use super::{COARSEST_LEVEL, finest_level};

/// Samples on each side whose water counts, for the weights of `weighted_sums`.
const REACH: usize = 2;
/// Of all the samples around one, and itself.
const TOTAL_WEIGHT: f32 = 81.0;
/// Metres, `REACH` samples away from the shore: the beach has the same slope on both sides. Same as the
/// least depth of an imported bed.
pub const BEACH_RISE: f32 = 0.2;

// Levels of the points without a known water.
const DRY: f32 = f32::NEG_INFINITY;
/// Outside the map, or in a tile with other samples, which would not find the same shore. Around them,
/// nothing is changed.
const UNKNOWN: f32 = f32::INFINITY;

/// What is known of the water of a tile beside another one.
pub enum Neighbour {
    Dry,
    Wet(Water),
    Unknown,
}

/// The height of the water at each sample of a tile and around it, at one level of detail.
pub struct WaterAround {
    intervals: usize,
    /// Samples beyond each side of the tile.
    apron: usize,
    levels: Vec<f32>,
}

impl WaterAround {
    /// `read` gives the tile that is this far to the east and to the south, in tiles. Nothing when
    /// there is no water.
    pub fn new(
        natural: &NaturalTile,
        read: impl Fn(i32, i32) -> anyhow::Result<Neighbour>,
    ) -> anyhow::Result<Option<Self>> {
        let mut neighbours = Vec::with_capacity(9);
        for south in -1..=1 {
            for east in -1..=1 {
                neighbours.push(if (east, south) == (0, 0) {
                    Neighbour::Dry
                } else {
                    read(east, south)?
                });
            }
        }
        let is_wet = |neighbour: &Neighbour| matches!(neighbour, Neighbour::Wet(_));
        if natural.water.is_none() && !neighbours.iter().any(is_wet) {
            return Ok(None);
        }

        let intervals = natural.intervals;
        let halvings = COARSEST_LEVEL - finest_level(intervals);
        // What `at_next_level` needs down to the coarsest level, then `smooth_shores`.
        let apron = (1 << halvings) - 1 + REACH;
        let row_length = intervals + 1 + 2 * apron;
        // The row or the column of a tile, from 0 to 2, and the sample in it.
        let place = |sample: usize| {
            if sample < apron {
                (0, sample + intervals - apron)
            } else if sample > intervals + apron {
                (2, sample - intervals - apron)
            } else {
                (1, sample - apron)
            }
        };
        let mut levels = Vec::with_capacity(row_length * row_length);
        for row in 0..row_length {
            let (tile_row, row) = place(row);
            for column in 0..row_length {
                let (tile_column, column) = place(column);
                let water = match &neighbours[tile_row * 3 + tile_column] {
                    _ if (tile_row, tile_column) == (1, 1) => natural.water.as_ref(),
                    Neighbour::Wet(water) => Some(water),
                    Neighbour::Dry => None,
                    Neighbour::Unknown => {
                        levels.push(UNKNOWN);
                        continue;
                    }
                };
                let level = water.and_then(|water| water.level_at(row * (intervals + 1) + column));
                levels.push(level.unwrap_or(DRY));
            }
        }
        Ok(Some(Self {
            intervals,
            apron,
            levels,
        }))
    }

    /// Of the tile, at this level of detail.
    pub fn intervals(&self) -> usize {
        self.intervals
    }

    fn row_length(&self) -> usize {
        self.intervals + 1 + 2 * self.apron
    }

    /// Counted from the corner of the tile. Nothing on dry ground.
    pub fn level_at(&self, row: usize, column: usize) -> Option<f32> {
        let index = (row + self.apron) * self.row_length() + column + self.apron;
        Some(self.levels[index]).filter(|level| level.is_finite())
    }

    /// Every sample beside the water gets its height: the quads that the water line crosses are flat.
    pub fn at_next_level(&self) -> Self {
        let mut coarser = Self {
            intervals: self.intervals / 2,
            apron: self.apron.saturating_sub(1) / 2,
            levels: Vec::new(),
        };
        // At least one more sample on each side than twice the apron of the coarser level.
        let first = self.apron - 2 * coarser.apron;
        let row_length = self.row_length();
        for row in 0..coarser.row_length() {
            for column in 0..coarser.row_length() {
                let middle = (first + 2 * row) * row_length + first + 2 * column;
                let own = self.levels[middle];
                // The highest, for a dike between two waters. An unknown sample wins over all.
                coarser.levels.push(if own.is_finite() {
                    own
                } else {
                    [middle - row_length, middle, middle + row_length]
                        .into_iter()
                        .flat_map(|middle| &self.levels[middle - 1..=middle + 1])
                        .copied()
                        .fold(DRY, f32::max)
                });
            }
        }
        coarser
    }

    /// Moves the ground along the shores: a beach on both sides of a smooth water line, which crosses
    /// the level of the water. Farther than `REACH`, nothing changes. The samples of the beach are then
    /// beside the water for `at_next_level`.
    pub fn smooth_shores(self, natural: &mut NaturalTile) -> Self {
        let row_length = self.row_length();
        // 0 or 1, and what is unknown spreads as NaN.
        let wetness = |level: f32| {
            if level == UNKNOWN {
                f32::NAN
            } else {
                f32::from(u8::from(level != DRY))
            }
        };
        let wet: Vec<f32> = self.levels.iter().map(|level| wetness(*level)).collect();
        let heights_of_water: Vec<f32> = self
            .levels
            .iter()
            .map(|level| if *level == DRY { 0.0 } else { *level })
            .collect();
        let weights = weighted_sums(&wet, row_length);
        let level_sums = weighted_sums(&heights_of_water, row_length);

        let count = natural.heights.len();
        let mut water = natural.water.take().unwrap_or_else(|| Water {
            levels: Vec::new(),
            bodies: vec![0; count],
            shares: Vec::new(),
        });
        water.shares = vec![0.0; count];
        let mut smoothed = Self {
            intervals: self.intervals,
            apron: self.apron - REACH,
            levels: Vec::new(),
        };
        let tile = self.apron..=self.apron + self.intervals;
        for row in REACH..row_length - REACH {
            for column in REACH..row_length - REACH {
                let place = row * row_length + column;
                let own_level = Some(self.levels[place]).filter(|level| level.is_finite());
                let weight = weights[place];
                // False for an unknown weight.
                let is_shore = weight > 0.0 && weight < TOTAL_WEIGHT;
                let level = if is_shore && own_level.is_none() {
                    let steps = HEIGHT_STEPS as f32;
                    (level_sums[place] / weight * steps).round() / steps
                } else {
                    self.levels[place]
                };
                smoothed.levels.push(level);
                if !tile.contains(&row) || !tile.contains(&column) {
                    continue;
                }
                let index = (row - self.apron) * (self.intervals + 1) + column - self.apron;
                if !is_shore {
                    water.shares[index] = f32::from(u8::from(own_level.is_some()));
                    continue;
                }
                let share = weight / TOTAL_WEIGHT;
                water.shares[index] = share;
                // From 0 on the water line to 1 at `REACH`.
                let distance = (2.0 * share - 1.0).abs();
                let height = &mut natural.heights[index];
                *height = if share > 0.5 {
                    let depth = own_level.map_or(0.0, |level| level - *height);
                    level - depth.max(BEACH_RISE) * distance
                } else {
                    // The bed says nothing of the bank that takes its place.
                    let rise = own_level.map_or((*height - level).max(0.0), |_| BEACH_RISE);
                    level + BEACH_RISE * distance + (rise - BEACH_RISE) * distance * distance
                };
                if own_level.is_none() {
                    water.bodies[index] = level_index(&mut water.levels, level) + 1;
                }
            }
        }
        if !water.levels.is_empty() {
            natural.water = Some(water);
        }
        smoothed
    }
}

/// Of the values around each one, with the weights 1, 2, 3, 2 and 1 along both axes. Those less than
/// `REACH` from an edge of the grid mean nothing.
fn weighted_sums(values: &[f32], row_length: usize) -> Vec<f32> {
    let along = |values: &[f32], step: usize| {
        let mut sums = vec![f32::NAN; values.len()];
        for index in REACH * step..values.len() - REACH * step {
            sums[index] = values[index - 2 * step]
                + values[index + 2 * step]
                + 2.0 * (values[index - step] + values[index + step])
                + 3.0 * values[index];
        }
        sums
    };
    along(&along(values, 1), row_length)
}
