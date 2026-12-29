use std::f64::consts::PI;

use glam::{DMat3, DQuat, DVec2, DVec3};

use crate::format::track::{CantPoint, Segment};

/// Between the centres of the two rail heads, for the 1.435 m gauge.
const RAIL_SPACING: f64 = 1.5;
/// The heading changes by at most this much, in radians, over one integration step.
const MAXIMUM_STEP_ANGLE: f64 = 0.5;
/// Gauss-Legendre, five points on [0, 1]: position and weight.
const QUADRATURE: [(f64, f64); 5] = [
    (0.046_910_077_030_668, 0.118_463_442_528_095),
    (0.230_765_344_947_158, 0.239_314_335_249_683),
    (0.5, 0.284_444_444_444_444),
    (0.769_234_655_052_842, 0.239_314_335_249_683),
    (0.953_089_922_969_332, 0.118_463_442_528_095),
];

/// World axes: X east, Y up, Z south.
#[derive(Clone, Copy, Debug)]
pub struct TrackPose {
    /// Middle of the track, at the top of the rails.
    pub position: DVec3,
    /// From track axes to world axes: X left, Y up, Z forward, like the vehicle models.
    pub orientation: DQuat,
}

impl TrackPose {
    /// The same place, for a train going the other way.
    pub fn reversed(self) -> Self {
        Self {
            position: self.position,
            orientation: self.orientation * DQuat::from_rotation_y(PI),
        }
    }

    pub fn forward(&self) -> DVec3 {
        self.orientation * DVec3::Z
    }
}

/// A value that changes at a constant rate along a piece of track: curvature or gradient.
#[derive(Clone, Copy, Debug)]
struct LinearRate {
    start_distance: f64,
    length: f64,
    start_rate: f64,
    end_rate: f64,
}

impl LinearRate {
    fn rate_at(&self, offset: f64) -> f64 {
        self.start_rate + (self.end_rate - self.start_rate) * offset / self.length
    }

    fn integral_to(&self, offset: f64) -> f64 {
        (self.start_rate + self.rate_at(offset)) * 0.5 * offset
    }
}

#[derive(Clone, Copy, Debug)]
struct LayoutPiece {
    curvature: LinearRate,
    /// East, north.
    start_position: DVec2,
    /// Radians, clockwise from north.
    start_heading: f64,
}

impl LayoutPiece {
    fn heading_at(&self, offset: f64) -> f64 {
        self.start_heading + self.curvature.integral_to(offset)
    }

    /// Integrated numerically: clothoids have no closed form, and straights and arcs come out
    /// exact to well under a micrometre.
    fn position_at(&self, offset: f64) -> DVec2 {
        let largest_curvature = self
            .curvature
            .start_rate
            .abs()
            .max(self.curvature.end_rate.abs());
        let step_count = (largest_curvature * offset / MAXIMUM_STEP_ANGLE)
            .ceil()
            .max(1.0);
        let step_length = offset / step_count;
        let mut position = self.start_position;
        for step in 0..step_count as usize {
            for (point, weight) in QUADRATURE {
                let heading = self.heading_at((step as f64 + point) * step_length);
                position += DVec2::new(heading.sin(), heading.cos()) * weight * step_length;
            }
        }
        position
    }
}

#[derive(Clone, Copy, Debug)]
struct ProfilePiece {
    /// Rise per metre.
    gradient: LinearRate,
    start_height: f64,
}

#[derive(Clone)]
pub struct SegmentGeometry {
    length: f64,
    layout: Vec<LayoutPiece>,
    profile: Vec<ProfilePiece>,
    cant: Vec<CantPoint>,
}

impl SegmentGeometry {
    pub(super) fn new(segment: &Segment) -> Self {
        let mut position = DVec2::new(segment.start.east, segment.start.north);
        let mut heading = segment.start.heading_degrees.to_radians();
        let mut start_distance = 0.0;
        let mut layout = Vec::new();
        for element in &segment.layout {
            let (start_rate, end_rate) = element.curvatures();
            let length = element.length();
            let piece = LayoutPiece {
                curvature: LinearRate {
                    start_distance,
                    length,
                    start_rate,
                    end_rate,
                },
                start_position: position,
                start_heading: heading,
            };
            position = piece.position_at(length);
            heading = piece.heading_at(length);
            start_distance += length;
            layout.push(piece);
        }
        let length = start_distance;

        let mut height = segment.start.height;
        let mut start_distance = 0.0;
        let mut profile = Vec::new();
        for element in &segment.profile {
            let (start_per_mille, end_per_mille) = element.gradients_per_mille();
            let gradient = LinearRate {
                start_distance,
                length: element.length(),
                start_rate: start_per_mille / 1000.0,
                end_rate: end_per_mille / 1000.0,
            };
            profile.push(ProfilePiece {
                gradient,
                start_height: height,
            });
            height += gradient.integral_to(gradient.length);
            start_distance += gradient.length;
        }

        Self {
            length,
            layout,
            profile,
            cant: segment.cant.clone(),
        }
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    /// In 1/m, positive to the right. The distance is clamped to the segment, as below.
    pub fn curvature_at(&self, distance: f64) -> f64 {
        let (piece, offset) = self.layout_piece_at(distance);
        piece.curvature.rate_at(offset)
    }

    /// Rise per metre, positive uphill from the start to the end.
    pub fn gradient_at(&self, distance: f64) -> f64 {
        let (piece, offset) = self.profile_piece_at(distance);
        piece.gradient.rate_at(offset)
    }

    /// Stretches of constant gradient, from the start to the end: start and end distances, then rise
    /// per metre. Each half of a rounding goes with the gradient it joins, which keeps the heights.
    pub(super) fn gradient_stretches(&self) -> impl Iterator<Item = (f64, f64, f64)> {
        self.profile.iter().flat_map(|piece| {
            let gradient = piece.gradient;
            let middle = gradient.start_distance + gradient.length / 2.0;
            let end = gradient.start_distance + gradient.length;
            [
                (gradient.start_distance, middle, gradient.start_rate),
                (middle, end, gradient.end_rate),
            ]
        })
    }

    /// In metres, positive when the left rail is higher.
    pub fn cant_at(&self, distance: f64) -> f64 {
        let next_index = self
            .cant
            .partition_point(|point| point.distance <= distance);
        let millimetres = match (
            next_index.checked_sub(1).map(|index| self.cant[index]),
            self.cant.get(next_index),
        ) {
            (Some(previous), Some(next)) => {
                let progress = (distance - previous.distance) / (next.distance - previous.distance);
                previous.millimetres + (next.millimetres - previous.millimetres) * progress
            }
            (Some(only), None) => only.millimetres,
            (None, Some(only)) => only.millimetres,
            (None, None) => 0.0,
        };
        millimetres / 1000.0
    }

    pub fn pose_at(&self, distance: f64) -> TrackPose {
        let (layout_piece, layout_offset) = self.layout_piece_at(distance);
        let horizontal_position = layout_piece.position_at(layout_offset);
        let heading = layout_piece.heading_at(layout_offset);
        let (profile_piece, profile_offset) = self.profile_piece_at(distance);
        let lower_rail_height =
            profile_piece.start_height + profile_piece.gradient.integral_to(profile_offset);
        let gradient = profile_piece.gradient.rate_at(profile_offset);

        let forward = DVec3::new(heading.sin(), gradient, -heading.cos()).normalize();
        let level_left = DVec3::new(-heading.cos(), 0.0, -heading.sin());
        let level_up = forward.cross(level_left);
        let cant = self.cant_at(distance);
        let roll = (cant / RAIL_SPACING).asin();
        let left = level_left * roll.cos() + level_up * roll.sin();
        let up = forward.cross(left);

        TrackPose {
            position: DVec3::new(
                horizontal_position.x,
                lower_rail_height + cant.abs() / 2.0,
                -horizontal_position.y,
            ),
            orientation: DQuat::from_mat3(&DMat3::from_cols(left, up, forward)),
        }
    }

    fn layout_piece_at(&self, distance: f64) -> (&LayoutPiece, f64) {
        let index = piece_index(&self.layout, |piece| piece.curvature, distance);
        let piece = &self.layout[index];
        (piece, piece_offset(piece.curvature, distance))
    }

    fn profile_piece_at(&self, distance: f64) -> (&ProfilePiece, f64) {
        let index = piece_index(&self.profile, |piece| piece.gradient, distance);
        let piece = &self.profile[index];
        (piece, piece_offset(piece.gradient, distance))
    }
}

fn piece_index<T>(pieces: &[T], rate: impl Fn(&T) -> LinearRate, distance: f64) -> usize {
    pieces
        .partition_point(|piece| rate(piece).start_distance <= distance)
        .saturating_sub(1)
}

fn piece_offset(rate: LinearRate, distance: f64) -> f64 {
    (distance - rate.start_distance).clamp(0.0, rate.length)
}
