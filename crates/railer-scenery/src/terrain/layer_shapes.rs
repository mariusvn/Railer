//! Shapes of the terrain layers: their curves, their outlines, and how far a place is from them. All
//! positions here are x and z in the world.

use std::f64::consts::TAU;
use std::ops::Range;

use glam::DVec2;
use railer_sim::format::terrain_layers::{PathPoint, TerrainBox, TerrainShape};

use super::{TILE_SIZE, TileCoordinates};
use crate::vegetation::{bounds, distance_to_line, edges, to_world};

/// Metres between two places of a curve.
const CURVE_SPACING: f64 = 2.0;
/// Between two points of a curve. The most is far beyond any real use.
const SPAN_STEPS: (usize, usize) = (8, 10_000);
const ELLIPSE_PARTS: u32 = 72;

/// A place of the curve of a path. `position` is x and z in the world.
#[derive(Clone, Copy, Debug)]
pub struct CurvePlace {
    pub position: DVec2,
    pub height: f64,
    pub width_share: f64,
    /// Metres along the curve from its start.
    pub distance: f64,
}

/// Smooth curve through the points, seen from above and in height, every ~2 m (at least 8 places per
/// span). Point `i` is always one of the places: its index is in the second value.
pub fn path_curve(points: &[PathPoint]) -> (Vec<CurvePlace>, Vec<usize>) {
    let positions: Vec<DVec2> = points
        .iter()
        .map(|point| to_world(point.position))
        .collect();
    let heights: Vec<f64> = points
        .iter()
        .map(|point| point.height.unwrap_or(0.0))
        .collect();
    let lengths: Vec<f64> = positions
        .windows(2)
        .map(|pair| Some(pair[0].distance(pair[1])).filter(|length| *length > 1e-6))
        .map(|length| length.unwrap_or(1.0))
        .collect();
    let rises: Vec<f64> = lengths
        .iter()
        .enumerate()
        .map(|(span, length)| (heights[span + 1] - heights[span]) / length)
        .collect();
    // The harmonic mean keeps each span between the heights of its two points.
    let slope = |index: usize| {
        let before = rises[index.saturating_sub(1)];
        let after = rises[index.min(rises.len() - 1)];
        if before * after > 0.0 {
            2.0 * before * after / (before + after)
        } else {
            0.0
        }
    };

    let mut places: Vec<CurvePlace> = Vec::new();
    let mut point_places = Vec::with_capacity(points.len());
    let push = |places: &mut Vec<CurvePlace>, position: DVec2, height, width_share| {
        let distance = places
            .last()
            .map_or(0.0, |last| last.distance + last.position.distance(position));
        places.push(CurvePlace {
            position,
            height,
            width_share,
            distance,
        });
    };
    for (span, &length) in lengths.iter().enumerate() {
        let around = [
            positions[span.saturating_sub(1)],
            positions[span],
            positions[span + 1],
            positions[(span + 2).min(positions.len() - 1)],
        ];
        let (start_slope, end_slope) = (slope(span) * length, slope(span + 1) * length);
        let steps = span_steps(around[1], around[2]);
        point_places.push(places.len());
        for step in 0..steps {
            let t = step as f64 / steps as f64;
            let (square, cube) = (t * t, t * t * t);
            let height = (2.0 * cube - 3.0 * square + 1.0) * heights[span]
                + (cube - 2.0 * square + t) * start_slope
                + (3.0 * square - 2.0 * cube) * heights[span + 1]
                + (cube - square) * end_slope;
            let (first, last) = (points[span].width_share, points[span + 1].width_share);
            let width_share = first + (last - first) * t;
            push(&mut places, catmull_rom(around, t), height, width_share);
        }
    }
    if let Some(last) = points.last() {
        point_places.push(places.len());
        let position = to_world(last.position);
        push(
            &mut places,
            position,
            last.height.unwrap_or(0.0),
            last.width_share,
        );
    }
    (places, point_places)
}

fn span_steps(start: DVec2, end: DVec2) -> usize {
    let steps = (start.distance(end) / CURVE_SPACING).ceil() as usize;
    steps.clamp(SPAN_STEPS.0, SPAN_STEPS.1)
}

/// Between the second and the third of the points.
fn catmull_rom([before, start, end, after]: [DVec2; 4], t: f64) -> DVec2 {
    0.5 * (2.0 * start
        + (end - before) * t
        + (2.0 * before - 5.0 * start + 4.0 * end - after) * (t * t)
        + (3.0 * start - before - 3.0 * end + after) * (t * t * t))
}

/// A rectangle or an ellipse, turned.
#[derive(Clone, Copy)]
struct Frame {
    centre: DVec2,
    /// Along its width.
    right: DVec2,
    /// Along its length.
    forward: DVec2,
    half: DVec2,
}

impl Frame {
    fn new(area: &TerrainBox) -> Self {
        let (sine, cosine) = area.heading_degrees.to_radians().sin_cos();
        Self {
            centre: to_world(area.centre),
            right: DVec2::new(cosine, sine),
            forward: DVec2::new(sine, -cosine),
            half: DVec2::new(area.width, area.length) * 0.5,
        }
    }

    fn place(&self, across: f64, along: f64) -> DVec2 {
        self.centre + self.right * across + self.forward * along
    }

    fn corners(&self, half: DVec2) -> Vec<DVec2> {
        [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
            .map(|(across, along)| self.place(across * half.x, along * half.y))
            .to_vec()
    }

    fn ellipse(&self, half: DVec2) -> Vec<DVec2> {
        (0..ELLIPSE_PARTS)
            .map(|part| {
                let turn = DVec2::from_angle(f64::from(part) * TAU / f64::from(ELLIPSE_PARTS));
                self.place(turn.x * half.x, turn.y * half.y)
            })
            .collect()
    }

    /// Metres to the outline, negative inside.
    fn distance(&self, position: DVec2, is_ellipse: bool) -> f64 {
        let offset = position - self.centre;
        let local = DVec2::new(offset.dot(self.right), offset.dot(self.forward)).abs();
        let beyond = local - self.half;
        let to_rectangle = beyond.max(DVec2::ZERO).length() + beyond.max_element().min(0.0);
        if !is_ellipse {
            return to_rectangle;
        }
        let smallest = self.half.min_element();
        let far = (local / self.half).length();
        if far < 1e-6 {
            return -smallest;
        }
        let radius = far / (local / (self.half * self.half)).length();
        if far < 1.0 {
            // Goes to one single value at the centre.
            (far - 1.0) * (smallest + (radius - smallest) * far)
        } else {
            // The approximation alone can be much too small far from a thin ellipse.
            ((far - 1.0) * radius).max(to_rectangle)
        }
    }
}

/// Corners of a shape that is not a path, x and z in the world: ellipse in 72 parts, curved polygon
/// smoothed. A path gives the places of its axis.
pub fn outline(shape: &TerrainShape) -> Vec<DVec2> {
    match shape {
        TerrainShape::Rectangle(area) => {
            let frame = Frame::new(area);
            frame.corners(frame.half)
        }
        TerrainShape::Ellipse(area) => {
            let frame = Frame::new(area);
            frame.ellipse(frame.half)
        }
        TerrainShape::Polygon { points, is_curved } => {
            let corners: Vec<DVec2> = points.iter().copied().map(to_world).collect();
            if !*is_curved {
                return corners;
            }
            let count = corners.len();
            (0..count)
                .flat_map(|index| {
                    let around = [count - 1, 0, 1, 2].map(|step| corners[(index + step) % count]);
                    let steps = span_steps(around[1], around[2]);
                    (0..steps).map(move |step| catmull_rom(around, step as f64 / steps as f64))
                })
                .collect()
        }
        TerrainShape::Path { points } => path_curve(points)
            .0
            .into_iter()
            .map(|place| place.position)
            .collect(),
    }
}

/// Outline of an effect for the interface, `size` as in `TerrainEffect`, plus `extra` metres on each
/// side. For a path, both sides of the ribbon, closed.
pub fn effect_outline(shape: &TerrainShape, size: f64, extra: f64) -> Vec<DVec2> {
    let grow = size + extra;
    match shape {
        TerrainShape::Rectangle(area) => {
            let frame = Frame::new(area);
            if grow <= 0.0 {
                return frame.corners((frame.half + grow).max(DVec2::ZERO));
            }
            // Rounded corners.
            [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                .into_iter()
                .zip(0_u32..)
                .flat_map(|((across, along), quarter)| {
                    (0..=6).map(move |step| {
                        let degrees = f64::from(quarter * 90 + step * 15);
                        let turn = DVec2::from_angle(degrees.to_radians()) * grow;
                        frame.place(
                            across * frame.half.x + turn.x,
                            along * frame.half.y + turn.y,
                        )
                    })
                })
                .collect()
        }
        TerrainShape::Ellipse(area) => {
            let frame = Frame::new(area);
            frame.ellipse((frame.half + grow).max(DVec2::ZERO))
        }
        TerrainShape::Polygon { .. } => {
            let corners = outline(shape);
            if grow == 0.0 {
                return corners;
            }
            let area: f64 = edges(&corners)
                .map(|(start, end)| start.perp_dot(end))
                .sum();
            let side = if area < 0.0 { -grow } else { grow };
            let count = corners.len();
            let normal = |start: DVec2, end: DVec2| -(end - start).perp().normalize_or_zero();
            (0..count)
                .flat_map(|index| {
                    let corner = corners[index];
                    let first = normal(corners[(index + count - 1) % count], corner);
                    let second = normal(corner, corners[(index + 1) % count]);
                    (0..=4).map(move |step| {
                        let between = first.lerp(second, f64::from(step) * 0.25);
                        corner + between.normalize_or_zero() * side
                    })
                })
                .collect()
        }
        TerrainShape::Path { points } => {
            let (places, _) = path_curve(points);
            let last = places.len().saturating_sub(1);
            let places = &places;
            let side = move |sign: f64| {
                places.iter().enumerate().map(move |(index, place)| {
                    let along = places[(index + 1).min(last)].position
                        - places[index.saturating_sub(1)].position;
                    let far = size * 0.5 * place.width_share + extra;
                    place.position - along.perp().normalize_or_zero() * (sign * far)
                })
            };
            side(1.0).chain(side(-1.0).rev()).collect()
        }
    }
}

/// A side of a polygon, or a part of the axis of a path.
#[derive(Clone, Copy)]
pub(super) struct Segment {
    start: DVec2,
    end: DVec2,
    heights: [f64; 2],
    /// What the size of an effect is multiplied by at each end.
    factors: [f64; 2],
}

/// Where one sample is, seen from a shape.
#[derive(Clone, Copy)]
pub(super) struct Place {
    /// Metres to the outline, negative inside. For a path, to its axis.
    distance: f64,
    factor: f64,
    /// Of a path.
    pub height: f64,
}

impl Place {
    pub const FAR: Self = Self {
        distance: f64::INFINITY,
        factor: 1.0,
        height: 0.0,
    };

    /// Metres beyond the edge of an effect of this size.
    pub fn beyond_edge(self, size: f64) -> f64 {
        self.distance - size * self.factor
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Rectangle(Frame),
    Ellipse(Frame),
    Polygon,
    Path,
}

/// A shape, ready to be measured. `margin` is everywhere the metres beyond the shape that matter:
/// nothing changes farther, so that leaving out what is farther never changes a value.
pub(super) struct Footprint {
    kind: Kind,
    pub segments: Vec<Segment>,
    low: DVec2,
    high: DVec2,
    /// Of the factors of the size.
    pub smallest_factor: f64,
    pub largest_factor: f64,
}

impl Footprint {
    pub fn new(shape: &TerrainShape) -> Self {
        let mut segments = Vec::new();
        let (kind, corners) = match shape {
            TerrainShape::Rectangle(area) => (Kind::Rectangle(Frame::new(area)), outline(shape)),
            // The corners of the frame, which hold the whole ellipse.
            TerrainShape::Ellipse(area) => {
                let frame = Frame::new(area);
                (Kind::Ellipse(frame), frame.corners(frame.half))
            }
            TerrainShape::Polygon { .. } => {
                let corners = outline(shape);
                segments = edges(&corners)
                    .map(|(start, end)| Segment {
                        start,
                        end,
                        heights: [0.0; 2],
                        factors: [1.0; 2],
                    })
                    .collect();
                (Kind::Polygon, corners)
            }
            TerrainShape::Path { points } => {
                let (places, _) = path_curve(points);
                segments = places
                    .windows(2)
                    .map(|pair| Segment {
                        start: pair[0].position,
                        end: pair[1].position,
                        heights: [pair[0].height, pair[1].height],
                        factors: [pair[0].width_share * 0.5, pair[1].width_share * 0.5],
                    })
                    .collect();
                let axis = places.into_iter().map(|place| place.position).collect();
                (Kind::Path, axis)
            }
        };
        let (mut smallest_factor, mut largest_factor) = (1.0, 1.0);
        if matches!(kind, Kind::Path) {
            let factors = || segments.iter().flat_map(|segment| segment.factors);
            smallest_factor = factors().fold(f64::INFINITY, f64::min);
            largest_factor = factors().fold(0.0, f64::max);
        }
        let (low, high) = bounds(&corners);
        Self {
            kind,
            segments,
            low,
            high,
            smallest_factor,
            largest_factor,
        }
    }

    pub fn is_path(&self) -> bool {
        matches!(self.kind, Kind::Path)
    }

    /// The boxes that hold everything within `margin` of the shape.
    fn boxes(&self, margin: f64) -> impl Iterator<Item = (DVec2, DVec2)> {
        let parts = if self.is_path() {
            &self.segments[..]
        } else {
            &[]
        };
        let whole = (!self.is_path()).then_some((self.low, self.high));
        parts
            .iter()
            .map(|segment| {
                (
                    segment.start.min(segment.end),
                    segment.start.max(segment.end),
                )
            })
            .chain(whole)
            .map(move |(low, high)| (low - margin, high + margin))
    }

    pub fn touches(&self, tile: TileCoordinates, margin: f64) -> bool {
        let corner = tile.corner();
        self.boxes(margin)
            .any(|(low, high)| low.cmple(corner + TILE_SIZE).all() && high.cmpge(corner).all())
    }

    /// Adds the tiles within `margin` of the shape, those that only share an edge included.
    pub fn add_tiles(&self, margin: f64, tiles: &mut std::collections::BTreeSet<TileCoordinates>) {
        for (low, high) in self.boxes(margin) {
            let first = (low / TILE_SIZE).ceil() - 1.0;
            let last = (high / TILE_SIZE).floor();
            for south in first.y as i32..=last.y as i32 {
                for east in first.x as i32..=last.x as i32 {
                    tiles.insert(TileCoordinates { east, south });
                }
            }
        }
    }

    /// What `measure_row` needs for this tile. A polygon needs all its sides to know its inside.
    pub fn segments_near(&self, tile: TileCoordinates, margin: f64) -> Vec<Segment> {
        let corner = tile.corner();
        self.segments
            .iter()
            .filter(|segment| {
                !self.is_path()
                    || (segment.start.min(segment.end) - margin)
                        .cmple(corner + TILE_SIZE)
                        .all()
                        && (segment.start.max(segment.end) + margin)
                            .cmpge(corner)
                            .all()
            })
            .copied()
            .collect()
    }

    /// Measures the samples of a row, `spacing` apart from `start` towards the east, one for each
    /// of `places`. Only those of the returned range are written: the others are out of reach.
    pub fn measure_row(
        &self,
        segments: &[Segment],
        start: DVec2,
        spacing: f64,
        margin: f64,
        places: &mut [Place],
        crossings: &mut Vec<f64>,
    ) -> Range<usize> {
        let count = places.len();
        let columns = |low: f64, high: f64| {
            let first = ((low - start.x) / spacing).floor().max(0.0) as usize;
            let end = (((high - start.x) / spacing).ceil() + 1.0).max(0.0) as usize;
            first.min(end).min(count)..end.min(count)
        };
        if start.y < self.low.y - margin || start.y > self.high.y + margin {
            return 0..0;
        }
        let range = columns(self.low.x - margin, self.high.x + margin);
        let position = |column: usize| start + DVec2::new(column as f64 * spacing, 0.0);
        match self.kind {
            Kind::Rectangle(frame) | Kind::Ellipse(frame) => {
                let is_ellipse = matches!(self.kind, Kind::Ellipse(_));
                for column in range.clone() {
                    places[column] = Place {
                        distance: frame.distance(position(column), is_ellipse),
                        ..Place::FAR
                    };
                }
            }
            Kind::Polygon | Kind::Path => {
                places[range.clone()].fill(Place::FAR);
                for segment in segments {
                    let low = segment.start.min(segment.end) - margin;
                    let high = segment.start.max(segment.end) + margin;
                    if start.y < low.y || start.y > high.y {
                        continue;
                    }
                    let along = segment.end - segment.start;
                    let length_squared = along.length_squared().max(1e-12);
                    for column in columns(low.x, high.x) {
                        let position = position(column);
                        let distance = distance_to_line(position, segment.start, segment.end);
                        if distance < places[column].distance {
                            let progress = ((position - segment.start).dot(along) / length_squared)
                                .clamp(0.0, 1.0);
                            let between =
                                |[first, last]: [f64; 2]| first + (last - first) * progress;
                            places[column] = Place {
                                distance,
                                factor: between(segment.factors),
                                height: between(segment.heights),
                            };
                        }
                    }
                }
            }
        }
        if matches!(self.kind, Kind::Polygon) {
            // Even-odd rule.
            crossings.clear();
            crossings.extend(
                segments
                    .iter()
                    .filter(|side| (side.start.y > start.y) != (side.end.y > start.y))
                    .map(|side| {
                        let along = side.end - side.start;
                        side.start.x + along.x * (start.y - side.start.y) / along.y
                    }),
            );
            crossings.sort_by(f64::total_cmp);
            for column in range.clone() {
                let x = position(column).x;
                let east_of_it = crossings.len() - crossings.partition_point(|&at| at <= x);
                if east_of_it % 2 == 1 {
                    places[column].distance = -places[column].distance;
                }
            }
        }
        range
    }
}
