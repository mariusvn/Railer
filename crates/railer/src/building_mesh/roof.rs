//! Slopes of a roof, above any footprint: the height of the lowest of a few inclined planes.

use glam::{DVec2, DVec3};

use super::footprint::{Footprint, clipped, extent, is_convex};

/// Wide buildings have a lower slope instead.
const HIGHEST_RIDGE: f64 = 2.6;

/// Heights are above the eaves, and negative under an overhang.
pub struct Roof {
    /// Direction going up, and position of the eaves along it. A flat roof has none.
    planes: Vec<(DVec2, f64)>,
    /// Rise per metre.
    pub steepness: f64,
}

impl Roof {
    pub fn flat() -> Self {
        Self {
            planes: Vec::new(),
            steepness: 0.0,
        }
    }

    /// Two slopes. The ridge follows the unit vector `ridge`, in the middle of the outline.
    pub fn gable(outline: &[DVec2], ridge: DVec2, steepness: f64) -> Self {
        let across = ridge.perp();
        let (right, left) = extent(outline, across);
        let half_width = (left - right) * 0.5;
        Self {
            planes: vec![(across, right), (-across, -left)],
            steepness: steepness.min(HIGHEST_RIDGE / half_width.max(0.1)),
        }
    }

    /// Adds a slope at the end of the outline from which `direction` starts.
    pub fn with_hip(mut self, outline: &[DVec2], direction: DVec2) -> Self {
        self.planes.push((direction, extent(outline, direction).0));
        self
    }

    pub fn is_flat(&self) -> bool {
        self.planes.is_empty()
    }

    pub fn height_at(&self, point: DVec2) -> f64 {
        self.planes
            .iter()
            .map(|(direction, eaves)| self.steepness * (direction.dot(point) - eaves))
            .min_by(f64::total_cmp)
            .unwrap_or(0.0)
    }

    /// Where a line goes from one slope to another, as shares of its length, sorted.
    pub fn breaks(&self, start: DVec2, end: DVec2) -> Vec<f64> {
        let mut breaks = Vec::new();
        for (index, first) in self.planes.iter().enumerate() {
            for second in &self.planes[index + 1..] {
                let direction = first.0 - second.0;
                let offset = first.1 - second.1;
                let start_gap = direction.dot(start) - offset;
                let end_gap = direction.dot(end) - offset;
                if (start_gap < 0.0) == (end_gap < 0.0) {
                    continue;
                }
                let share = start_gap / (start_gap - end_gap);
                let point = start.lerp(end, share);
                let height = self.steepness * (first.0.dot(point) - first.1);
                if (0.001..0.999).contains(&share) && height < self.height_at(point) + 1e-6 {
                    breaks.push(share);
                }
            }
        }
        breaks.sort_by(f64::total_cmp);
        breaks
    }

    /// Convex pieces of the roof above `outline`, counter-clockwise, each with its upward normal in
    /// world axes.
    pub fn faces(&self, outline: &[DVec2]) -> Vec<(Vec<DVec2>, DVec3)> {
        let pieces: Vec<Vec<DVec2>> = if is_convex(outline) {
            vec![outline.to_vec()]
        } else {
            let footprint = Footprint {
                outline: outline.to_vec(),
                holes: Vec::new(),
            };
            footprint
                .triangles()
                .iter()
                .map(|triangle| triangle.to_vec())
                .collect()
        };
        if self.is_flat() {
            return pieces.into_iter().map(|piece| (piece, DVec3::Y)).collect();
        }
        let mut faces = Vec::new();
        for (index, plane) in self.planes.iter().enumerate() {
            let slope = plane.0 * self.steepness;
            let normal = DVec3::new(-slope.x, 1.0, slope.y).normalize();
            for piece in &pieces {
                let mut face = piece.clone();
                for (other_index, other) in self.planes.iter().enumerate() {
                    if other_index != index {
                        face = clipped(&face, plane.0 - other.0, plane.1 - other.1);
                    }
                }
                if face.len() >= 3 {
                    faces.push((face, normal));
                }
            }
        }
        faces
    }
}
