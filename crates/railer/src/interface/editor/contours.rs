//! The contour lines of the bare ground, measured on a grid that is a little larger than the view, so
//! that they are kept while it moves.

use std::sync::Arc;
use std::time::Instant;

use egui::vec2;
use glam::{DVec2, DVec3};

use crate::editor::layers::Layers;
use crate::editor::survey::{plan, world};
use crate::editor::view::{Bounds, ViewFrame};
use crate::renderer::MapSegment;

/// Side of the cells of the grid, in points.
const CELL: f32 = 14.0;
const STEPS: [f64; 6] = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0];
const MOST_LEVELS: f64 = 15.0;
/// Around the view, as a share of its largest side.
const MARGIN: f64 = 0.25;
/// Zooming further than this, in or out, needs another grid.
const LARGEST_ZOOM: f64 = 1.25;
const EVERYWHERE: Bounds = Bounds {
    minimum: DVec2::NEG_INFINITY,
    maximum: DVec2::INFINITY,
};

pub struct Contours {
    /// Of the sources in the overlay.
    version: (Instant, u64),
    /// Side of the cells, in metres. The 3D view has none: its grid is that of the screen.
    cell: Option<f64>,
    area: Bounds,
    pub origin: DVec3,
    pub segments: Arc<Vec<MapSegment>>,
}

impl Contours {
    pub fn measure(
        layers: &Layers,
        version: (Instant, u64),
        frame: &ViewFrame,
        visible: &Bounds,
    ) -> Self {
        let cell = cell_of(frame);
        let (places, columns, area) = match cell {
            Some(cell) => ground_grid(visible, cell),
            None => screen_grid(frame),
        };
        let heights: Vec<Option<DVec3>> = places
            .into_iter()
            .map(|place| {
                let place = place?;
                Some(world(place, layers.ground_height(place)?))
            })
            .collect();
        let origin = frame.viewpoint.centre;
        let segments = contour_lines(&heights, columns, height_step(&heights, visible, &area))
            .into_iter()
            // However short, they are never left out.
            .map(|ends| MapSegment::new(origin, ends, 0.0, f32::MAX.into()))
            .collect();
        Self {
            version,
            cell,
            area,
            origin,
            segments: Arc::new(segments),
        }
    }

    /// Whether they are still right for this view.
    pub fn covers(&self, version: (Instant, u64), frame: &ViewFrame, visible: &Bounds) -> bool {
        let Some((known, wanted)) = self.cell.zip(cell_of(frame)) else {
            return false;
        };
        self.version == version
            && (LARGEST_ZOOM.recip()..=LARGEST_ZOOM).contains(&(known / wanted))
            && self.area.contains(visible.minimum)
            && self.area.contains(visible.maximum)
    }
}

fn cell_of(frame: &ViewFrame) -> Option<f64> {
    let viewpoint = frame.viewpoint;
    (!viewpoint.is_tilted).then(|| f64::from(CELL) * viewpoint.metres_per_point)
}

/// Places row after row, their number in a row, and the area they cover. The same places come back at
/// the same scale, so that contours do not tremble when the view moves.
fn ground_grid(visible: &Bounds, cell: f64) -> (Vec<Option<DVec2>>, usize, Bounds) {
    let margin = MARGIN * (visible.maximum - visible.minimum).max_element();
    let wanted = visible.expanded(margin);
    let minimum = (wanted.minimum / cell).floor() * cell;
    let counts = ((wanted.maximum - minimum) / cell).ceil();
    let (columns, rows) = (counts.x as usize + 1, counts.y as usize + 1);
    let places = (0..columns * rows)
        .map(|index| {
            let offset = DVec2::new((index % columns) as f64, (index / columns) as f64);
            Some(minimum + offset * cell)
        })
        .collect();
    let area = Bounds {
        minimum,
        maximum: minimum + counts * cell,
    };
    (places, columns, area)
}

fn screen_grid(frame: &ViewFrame) -> (Vec<Option<DVec2>>, usize, Bounds) {
    let view = frame.view;
    let columns = (view.width() / CELL).ceil() as usize + 1;
    let rows = (view.height() / CELL).ceil() as usize + 1;
    let places = (0..columns * rows)
        .map(|index| {
            let offset = vec2((index % columns) as f32, (index / columns) as f32);
            frame.ground(view.min + offset * CELL)
        })
        .collect();
    (places, columns, EVERYWHERE)
}

/// Between two contours. Nothing on a flat ground.
fn height_step(heights: &[Option<DVec3>], visible: &Bounds, area: &Bounds) -> Option<f64> {
    let range_in = |bounds: &Bounds| {
        let inside = heights.iter().flatten();
        let (low, high) = inside
            .filter(|place| bounds.contains(plan(**place)))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), place| {
                (low.min(place.y), high.max(place.y))
            });
        (low < high).then_some(high - low)
    };
    let range = range_in(visible).or_else(|| range_in(area))?;
    let step = STEPS.into_iter().find(|step| range / step < MOST_LEVELS);
    Some(step.unwrap_or(100.0))
}

fn contour_lines(heights: &[Option<DVec3>], columns: usize, step: Option<f64>) -> Vec<[DVec3; 2]> {
    let mut lines = Vec::new();
    let Some(step) = step else {
        return lines;
    };
    for index in 0..heights.len() - columns {
        if (index + 1).is_multiple_of(columns) {
            continue;
        }
        // Two triangles: each one is crossed by a straight line at most.
        for corners in [
            [index, index + 1, index + columns],
            [index + 1, index + columns + 1, index + columns],
        ] {
            if let [Some(first), Some(second), Some(third)] = corners.map(|corner| heights[corner])
            {
                add_triangle([first, second, third], step, &mut lines);
            }
        }
    }
    lines
}

fn add_triangle(corners: [DVec3; 3], step: f64, lines: &mut Vec<[DVec3; 2]>) {
    let [first, second, third] = corners.map(|corner| corner.y);
    let low = first.min(second).min(third);
    let high = first.max(second).max(third);
    let (first, last) = ((low / step).ceil() as i64, (high / step).floor() as i64);
    for level in first..=last {
        let level = level as f64 * step;
        let mut crossings = [(0, 1), (1, 2), (2, 0)]
            .into_iter()
            .filter_map(|(from, to)| {
                let (start, end) = (corners[from], corners[to]);
                ((start.y < level) != (end.y < level))
                    .then(|| start.lerp(end, (level - start.y) / (end.y - start.y)))
            });
        if let (Some(start), Some(end)) = (crossings.next(), crossings.next()) {
            lines.push([start, end]);
        }
    }
}
