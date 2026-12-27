//! Natural terrain: what was there before the railway. Never modified.

use std::borrow::Cow;

use glam::DVec2;

use super::{BLOCK_QUADS, TILE_SIZE, surface_height};

#[derive(Clone, Debug, PartialEq)]
pub struct NaturalTile {
    /// Between the samples of one side, a power of 2.
    pub intervals: usize,
    /// Metres, rows from north to south. The outer samples are on the edges, shared with the
    /// neighbours. Under water, this is the bed.
    pub heights: Vec<f32>,
    pub water: Option<Water>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    /// Height of the surface of each body of water.
    pub levels: Vec<f32>,
    /// For each sample, 0 when it is dry, or 1 more than an index in `levels`. On a smoothed shore, the
    /// samples just above the water have one too.
    pub bodies: Vec<u8>,
    /// Of the water around each sample: 0.5 on the water line. Not in the files, empty before
    /// `WaterAround::smooth_shores`.
    pub shares: Vec<f32>,
}

impl Water {
    pub fn level_at(&self, sample: usize) -> Option<f32> {
        let body = usize::from(self.bodies[sample]).checked_sub(1)?;
        self.levels.get(body).copied()
    }
}

impl NaturalTile {
    pub fn flat(height: f32) -> Self {
        Self {
            intervals: BLOCK_QUADS,
            heights: vec![height; (BLOCK_QUADS + 1).pow(2)],
            water: None,
        }
    }

    /// Of the ground or of the water above it. `position` is relative to the corner of the tile.
    pub fn surface_at(&self, position: DVec2) -> f64 {
        let samples = position * (self.intervals as f64 / TILE_SIZE);
        let ground = surface_height(&self.heights, self.intervals, samples.x, samples.y);
        let nearest = samples.round().as_usizevec2();
        let water_level = self
            .water
            .as_ref()
            .and_then(|water| water.level_at(nearest.y * (self.intervals + 1) + nearest.x));
        water_level.map_or(ground, |level| ground.max(level.into()))
    }
}

/// The ground before the track is applied, with more samples when `intervals` is larger than in the
/// tile. This is the step where layers of hand-made changes will be added.
pub fn natural_heights(tile: &NaturalTile, intervals: usize) -> Cow<'_, [f32]> {
    if intervals == tile.intervals {
        return Cow::Borrowed(&tile.heights);
    }
    // Interpolated in f64, where these positions and heights are exact: two neighbours find the same
    // heights along their common edge.
    let ratio = tile.intervals as f64 / intervals as f64;
    let place = |index: usize| {
        let position = index as f64 * ratio;
        let first = (position as usize).min(tile.intervals - 1);
        (first, position - first as f64)
    };
    let mut heights = Vec::with_capacity((intervals + 1).pow(2));
    for row in 0..=intervals {
        let (north, southwards) = place(row);
        let north_row = &tile.heights[north * (tile.intervals + 1)..][..tile.intervals + 1];
        let south_row = &tile.heights[(north + 1) * (tile.intervals + 1)..][..tile.intervals + 1];
        for column in 0..=intervals {
            let (west, eastwards) = place(column);
            let along_row = |row: &[f32]| {
                let (start, end) = (f64::from(row[west]), f64::from(row[west + 1]));
                start + (end - start) * eastwards
            };
            let (start, end) = (along_row(north_row), along_row(south_row));
            heights.push((start + (end - start) * southwards) as f32);
        }
    }
    Cow::Owned(heights)
}
