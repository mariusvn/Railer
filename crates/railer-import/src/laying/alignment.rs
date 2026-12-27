//! The layout of a track seen from above, as bends: stretches of constant curvature joined by
//! clothoids.

use std::f64::consts::{PI, TAU};

use glam::DVec2;
use railer_sim::format::track::{LayoutElement, Segment};

/// Same integration as the simulation, so that both agree on where a track ends.
const MAXIMUM_STEP_ANGLE: f64 = 0.5;
const QUADRATURE: [(f64, f64); 5] = [
    (0.046_910_077_030_668, 0.118_463_442_528_095),
    (0.230_765_344_947_158, 0.239_314_335_249_683),
    (0.5, 0.284_444_444_444_444),
    (0.769_234_655_052_842, 0.239_314_335_249_683),
    (0.953_089_922_969_332, 0.118_463_442_528_095),
];
/// Shorter pieces are left out: they come from rounding errors.
const SHORTEST_PIECE: f64 = 1e-6;
const LARGEST_PROJECTION_STEP: f64 = 200.0;
/// Projections go a little beyond the ends, on a straight line.
const PROJECTION_MARGIN: f64 = 50.0;
const SEARCH_STEP: f64 = 20.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Pose {
    /// East, north.
    pub position: DVec2,
    /// Radians, clockwise from north.
    pub heading: f64,
}

impl Pose {
    pub fn forward(self) -> DVec2 {
        DVec2::new(self.heading.sin(), self.heading.cos())
    }

    pub fn right(self) -> DVec2 {
        DVec2::new(self.heading.cos(), -self.heading.sin())
    }

    pub fn reversed(self) -> Self {
        Self {
            heading: self.heading + PI,
            ..self
        }
    }

    /// Distance of a point to the right of the track.
    pub fn offset_of(self, point: DVec2) -> f64 {
        (point - self.position).dot(self.right())
    }
}

/// From -π to π.
pub(super) fn wrap_angle(angle: f64) -> f64 {
    (angle + PI).rem_euclid(TAU) - PI
}

pub(super) fn heading_of(direction: DVec2) -> f64 {
    direction.x.atan2(direction.y)
}

/// Curvature changes at a constant rate along a piece.
#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    pub start_distance: f64,
    pub start: Pose,
    pub length: f64,
    pub start_curvature: f64,
    pub end_curvature: f64,
}

impl Piece {
    pub fn curvature_at(&self, offset: f64) -> f64 {
        if self.start_curvature == self.end_curvature {
            return self.start_curvature;
        }
        self.start_curvature + (self.end_curvature - self.start_curvature) * offset / self.length
    }

    pub fn pose_at(&self, offset: f64) -> Pose {
        let heading_at = |distance: f64| {
            self.start.heading
                + (self.start_curvature + self.curvature_at(distance)) * 0.5 * distance
        };
        let heading = heading_at(offset);
        if self.start_curvature == self.end_curvature {
            let half_angle = self.start_curvature * offset / 2.0;
            let chord = if half_angle.abs() < 1e-8 {
                offset
            } else {
                offset * half_angle.sin() / half_angle
            };
            let middle = self.start.heading + half_angle;
            return Pose {
                position: self.start.position + chord * DVec2::new(middle.sin(), middle.cos()),
                heading,
            };
        }
        let largest_curvature = self.start_curvature.abs().max(self.end_curvature.abs());
        let step_count = (largest_curvature * offset.abs() / MAXIMUM_STEP_ANGLE)
            .ceil()
            .max(1.0);
        let step_length = offset / step_count;
        let mut position = self.start.position;
        for step in 0..step_count as usize {
            for (point, weight) in QUADRATURE {
                let heading = heading_at((step as f64 + point) * step_length);
                position += DVec2::new(heading.sin(), heading.cos()) * weight * step_length;
            }
        }
        Pose { position, heading }
    }

    pub fn end(&self) -> Pose {
        self.pose_at(self.length)
    }

    fn element(&self, from: f64, to: f64) -> LayoutElement {
        let length = to - from;
        let radius = |curvature: f64| (curvature.abs() > 1e-9).then(|| curvature.recip());
        let (start_radius, end_radius) = (
            radius(self.curvature_at(from)),
            radius(self.curvature_at(to)),
        );
        match start_radius {
            _ if self.start_curvature != self.end_curvature => LayoutElement::Clothoid {
                length,
                start_radius,
                end_radius,
            },
            Some(radius) => LayoutElement::Arc { length, radius },
            None => LayoutElement::Straight { length },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Bend {
    /// Between the middles of the clothoids around it.
    pub length: f64,
    /// In 1/m, positive to the right.
    pub curvature: f64,
    /// Length of the clothoid towards the next bend, half of it in each. 0 for the last bend.
    pub transition: f64,
}

#[derive(Clone, Debug)]
pub(super) struct Alignment {
    pub start: Pose,
    pub bends: Vec<Bend>,
}

impl Alignment {
    pub fn from_segment(segment: &Segment) -> Self {
        let mut bends: Vec<Bend> = Vec::new();
        for element in &segment.layout {
            let (start_curvature, end_curvature) = element.curvatures();
            let length = element.length();
            let is_continuous = bends.last().is_some_and(|bend| {
                (bend.curvature - start_curvature).abs() <= 1e-6 * start_curvature.abs()
            });
            if !is_continuous {
                bends.push(Bend {
                    length: 0.0,
                    curvature: start_curvature,
                    transition: 0.0,
                });
            }
            let last = bends.len() - 1;
            if start_curvature == end_curvature {
                bends[last].length += length;
            } else {
                bends[last].length += length / 2.0;
                bends[last].transition = length;
                bends.push(Bend {
                    length: length / 2.0,
                    curvature: end_curvature,
                    transition: 0.0,
                });
            }
        }
        Self {
            start: Pose {
                position: DVec2::new(segment.start.east, segment.start.north),
                heading: segment.start.heading_degrees.to_radians(),
            },
            bends,
        }
    }

    /// Length of the clothoid before a bend.
    pub fn transition_before(&self, bend: usize) -> f64 {
        bend.checked_sub(1)
            .map_or(0.0, |previous| self.bends[previous].transition)
    }

    /// Length with a constant curvature.
    pub fn plain_length(&self, bend: usize) -> f64 {
        let Bend {
            length, transition, ..
        } = self.bends[bend];
        length - (self.transition_before(bend) + transition) / 2.0
    }

    pub fn curve(&self) -> Curve {
        let mut pieces = Vec::with_capacity(2 * self.bends.len());
        let mut end = self.start;
        let mut distance = 0.0;
        let mut add = |length: f64, start_curvature: f64, end_curvature: f64| {
            // Negative lengths only appear while fitting, and are then refused.
            if length.abs() > SHORTEST_PIECE {
                let piece = Piece {
                    start_distance: distance,
                    start: end,
                    length,
                    start_curvature,
                    end_curvature,
                };
                end = piece.end();
                distance += length;
                pieces.push(piece);
            }
        };
        for (index, bend) in self.bends.iter().enumerate() {
            add(self.plain_length(index), bend.curvature, bend.curvature);
            if let Some(next) = self.bends.get(index + 1) {
                add(bend.transition, bend.curvature, next.curvature);
            }
        }
        Curve {
            pieces,
            end,
            length: distance,
        }
    }
}

/// An alignment ready to be measured. Beyond its end, it goes straight on.
#[derive(Clone, Debug)]
pub(super) struct Curve {
    pub pieces: Vec<Piece>,
    pub end: Pose,
    pub length: f64,
}

impl Curve {
    fn piece_at(&self, distance: f64) -> &Piece {
        let index = self
            .pieces
            .partition_point(|piece| piece.start_distance <= distance)
            .saturating_sub(1);
        &self.pieces[index]
    }

    pub fn pose_at(&self, distance: f64) -> Pose {
        if distance > self.length {
            return Pose {
                position: self.end.position + self.end.forward() * (distance - self.length),
                heading: self.end.heading,
            };
        }
        let piece = self.piece_at(distance);
        piece.pose_at(distance - piece.start_distance)
    }

    pub fn curvature_at(&self, distance: f64) -> f64 {
        let piece = self.piece_at(distance);
        piece.curvature_at((distance - piece.start_distance).clamp(0.0, piece.length))
    }

    /// Distance of the place nearest to a point, searched around `guess`.
    pub fn project(&self, point: DVec2, guess: f64, iterations: usize) -> f64 {
        let mut distance = guess;
        for _ in 0..iterations {
            let pose = self.pose_at(distance);
            let step = (point - pose.position).dot(pose.forward());
            distance = (distance + step.clamp(-LARGEST_PROJECTION_STEP, LARGEST_PROJECTION_STEP))
                .clamp(-PROJECTION_MARGIN, self.length + PROJECTION_MARGIN);
            if step.abs() < 1e-9 {
                break;
            }
        }
        distance
    }

    /// Like `project`, searched everywhere.
    pub fn nearest(&self, point: DVec2) -> f64 {
        let count = (self.length / SEARCH_STEP).ceil().max(1.0);
        let guess = (0..=count as usize)
            .map(|index| index as f64 / count * self.length)
            .map(|distance| {
                let position = self.pose_at(distance).position;
                (position.distance_squared(point), distance)
            })
            .min_by(|first, second| first.0.total_cmp(&second.0))
            .map_or(0.0, |(_, distance)| distance);
        self.project(point, guess, 12)
    }

    /// The elements between two distances.
    pub fn elements(&self, from: f64, to: f64) -> Vec<LayoutElement> {
        self.pieces
            .iter()
            .filter_map(|piece| {
                let start = (from - piece.start_distance).max(0.0);
                let end = (to - piece.start_distance).min(piece.length);
                (end - start > SHORTEST_PIECE).then(|| piece.element(start, end))
            })
            .collect()
    }
}
