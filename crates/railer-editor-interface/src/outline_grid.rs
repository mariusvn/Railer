//! The outlines that are too many to be projected by the processor, ready for the graphics card.
//! They are put together by place and sorted by size, so that a few ranges hold all those that the
//! view shows.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use std::time::Instant;

use egui::Color32;
use glam::{DVec2, DVec3};

use railer_editor::overlay::{Outline, RegionKey};
use railer_editor::survey::world;
use railer_editor::view::{Bounds, ViewFrame};
use railer_renderer::{MapLineLayer, MapSegment};

/// Smaller outlines are left out, in points.
pub const LEAST_OUTLINE_SIZE: f64 = 4.0;
/// In metres.
const CELL_SIDE: f64 = 1000.0;

pub struct OutlineGrid {
    origin: DVec3,
    segments: Arc<Vec<MapSegment>>,
    cells: Vec<Cell>,
}

struct Cell {
    /// The largest outlines first.
    segments: Range<u32>,
    /// Around its outlines, which may be larger than the cell.
    bounds: Bounds,
    lowest: f64,
    highest: f64,
}

impl Cell {
    /// Metres for one point of the screen, at its nearest place.
    fn least_scale(&self, frame: &ViewFrame) -> f64 {
        let Bounds { minimum, maximum } = self.bounds;
        [
            minimum,
            maximum,
            DVec2::new(minimum.x, maximum.y),
            DVec2::new(maximum.x, minimum.y),
        ]
        .into_iter()
        .flat_map(|corner| [self.lowest, self.highest].map(|height| world(corner, height)))
        .map(|corner| frame.scale_at(corner))
        .fold(f64::INFINITY, f64::min)
    }
}

impl OutlineGrid {
    fn new<'a>(outlines: impl Iterator<Item = &'a Outline>) -> Self {
        let mut outlines: Vec<([i32; 2], f64, &Outline)> = outlines
            .filter(|outline| outline.places.len() > 1)
            .map(|outline| {
                let Bounds { minimum, maximum } = outline.bounds;
                let cell = (minimum.midpoint(maximum) / CELL_SIDE).floor().as_ivec2();
                let size = (maximum - minimum).max_element();
                (cell.to_array(), size, outline)
            })
            .collect();
        outlines.sort_unstable_by(|(cell, size, _), (other_cell, other_size, _)| {
            cell.cmp(other_cell).then(other_size.total_cmp(size))
        });
        // Near the middle, where positions are the most precise.
        let origin = outlines
            .get(outlines.len() / 2)
            .map_or(DVec3::ZERO, |(.., outline)| outline.places[0]);
        let count = outlines
            .iter()
            .map(|(.., outline)| outline.places.len() - 1)
            .sum();
        let mut segments = Vec::with_capacity(count);
        let mut cells = Vec::new();
        for cell in outlines.chunk_by(|(cell, ..), (other_cell, ..)| cell == other_cell) {
            let start = segments.len() as u32;
            let (mut lowest, mut highest) = (f64::INFINITY, f64::NEG_INFINITY);
            for &(_, size, outline) in cell {
                for place in &outline.places {
                    lowest = lowest.min(place.y);
                    highest = highest.max(place.y);
                }
                segments.extend(
                    outline.places.windows(2).map(|pair| {
                        MapSegment::new(origin, [pair[0], pair[1]], outline.height, size)
                    }),
                );
            }
            let corners = cell
                .iter()
                .flat_map(|(.., outline)| [outline.bounds.minimum, outline.bounds.maximum]);
            cells.push(Cell {
                segments: start..segments.len() as u32,
                bounds: Bounds::around(corners),
                lowest,
                highest,
            });
        }
        Self {
            origin,
            segments: Arc::new(segments),
            cells,
        }
    }

    pub fn layer(
        &self,
        frame: &ViewFrame,
        visible: &Bounds,
        width: f32,
        colour: Color32,
    ) -> MapLineLayer {
        let ranges = self
            .cells
            .iter()
            .filter(|cell| cell.bounds.touches(visible))
            .filter_map(|cell| {
                let least_size = (LEAST_OUTLINE_SIZE * cell.least_scale(frame)) as f32;
                let Range { start, end } = cell.segments;
                let count = self.segments[start as usize..end as usize]
                    .partition_point(|segment| segment.size > least_size);
                (count > 0).then(|| start..start + count as u32)
            })
            .collect();
        MapLineLayer {
            origin: self.origin,
            segments: Arc::clone(&self.segments),
            ranges,
            width,
            colour,
        }
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub enum OutlineGroup {
    /// By the number of their source.
    SourceBuildings(usize),
    Vegetation,
    Buildings,
    /// By the number of their source.
    Shores(usize),
}

/// One per group and region, built when it is first shown, and again when its outlines change.
/// Those of the sources are all in one region.
#[derive(Default)]
pub struct OutlineGrids(HashMap<(OutlineGroup, RegionKey), ((Instant, u64), OutlineGrid)>);

impl OutlineGrids {
    pub fn has(&self, group: OutlineGroup, region: RegionKey, version: (Instant, u64)) -> bool {
        let known = self.0.get(&(group, region));
        known.is_some_and(|(known, _)| *known == version)
    }

    /// `version` is that of the overlay when the outlines were measured.
    pub fn get<'a>(
        &mut self,
        group: OutlineGroup,
        region: RegionKey,
        version: (Instant, u64),
        outlines: impl Iterator<Item = &'a Outline>,
    ) -> &OutlineGrid {
        if !self.has(group, region, version) {
            // Those of another route are never shown again.
            self.0
                .retain(|_, ((opened_at, _), _)| *opened_at == version.0);
            let grid = OutlineGrid::new(outlines);
            self.0.insert((group, region), (version, grid));
        }
        &self.0[&(group, region)].1
    }
}
