//! Where details matter most: ahead of the train, along its track. Every level of detail is chosen from
//! the distance given here instead of the real one.
//!
//! For something `along` metres ahead of the train, following the bend of the track, and `aside` metres
//! away from it, the distance is the length of (`ahead(along)`, `side(aside)`), both increasing. While
//! the train comes closer, `aside` stays the same and `along` gets smaller: the distance can only get
//! smaller, so details only appear, until the train has passed. That is why the sides are paid for with
//! `aside` alone, and not with an angle.

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec2, Vec3};

use crate::scene::DetailFocus;

/// Metres ahead to which the bend of the track is followed. It then goes on straight.
const LONGEST_BEND: f32 = 400.0;
/// Between the axis and the end of the bend. Beyond, a distance could grow while coming closer.
const LARGEST_TURN: f32 = 0.5;

/// Belongs to a quality level.
#[derive(Clone, Copy, Debug)]
pub struct FocusShape {
    /// How many times nearer things look ahead of the train.
    pub ahead: f32,
    /// Metres ahead at which half of that is left.
    pub ahead_reach: f32,
    /// How many times farther things look, far to the sides, then far behind.
    pub sides: f32,
    pub rear: f32,
    /// Metres to the side or behind at which half of that applies.
    pub spread: f32,
}

/// Gives the distance to use around a camera. Must match shaders/detail_focus.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct DetailMetric {
    /// Relative to the camera.
    origin: Vec3,
    /// Metres for each metre ahead, and how much more for each further metre.
    ahead: f32,
    /// As x and z in the world.
    axis: Vec2,
    ahead_growth: f32,
    /// Curvature of the track towards the right of the axis.
    bend: f32,
    bend_reach: f32,
    sides: f32,
    rear: f32,
    spread: f32,
}

impl DetailMetric {
    /// Without strength, the distances are the real ones.
    pub fn new(focus: &DetailFocus, shape: &FocusShape, camera: DVec3) -> Self {
        let strength = focus.strength;
        let bend = focus.bend * strength;
        Self {
            origin: (focus.origin - camera).as_vec3() * strength,
            ahead: 1.0 + (1.0 / shape.ahead - 1.0) * strength,
            axis: focus.axis,
            ahead_growth: strength / (shape.ahead * shape.ahead_reach),
            bend,
            bend_reach: (LARGEST_TURN / bend.abs().max(1e-6)).min(LONGEST_BEND),
            sides: (shape.sides - 1.0) * strength,
            rear: (shape.rear - 1.0) * strength,
            spread: shape.spread,
        }
    }

    /// `position` is relative to the camera.
    pub fn distance(&self, position: Vec3) -> f32 {
        self.least_distance(position, Vec3::ZERO)
    }

    /// Of any place in a box, or a little less.
    pub fn least_distance(&self, middle: Vec3, half_extents: Vec3) -> f32 {
        let from_origin = middle - self.origin;
        let place = Vec2::new(from_origin.x, from_origin.z);
        let half_size = Vec2::new(half_extents.x, half_extents.z);
        let axis = self.axis;
        let along = place.dot(axis);
        let half_along = half_size.dot(axis.abs());
        let (first, last) = (along - half_along, along + half_along);
        let nearest_along = 0.0_f32.clamp(first, last);

        let shifts = [first, last].map(|along| self.bend_shift(along.max(0.0)));
        let across = axis.perp().dot(place);
        let half_across = half_size.dot(axis.perp().abs());
        let nearest_across = 0.0_f32.clamp(
            across - half_across - shifts[0].max(shifts[1]),
            across + half_across - shifts[0].min(shifts[1]),
        );
        let nearest_height = 0.0_f32.clamp(
            from_origin.y - half_extents.y,
            from_origin.y + half_extents.y,
        );
        let aside = nearest_across.hypot(nearest_height);

        let (ahead, behind) = (nearest_along.max(0.0), (-nearest_along).max(0.0));
        let along_part = ahead * (self.ahead + self.ahead_growth * ahead)
            + behind * (1.0 + self.rear * behind / (behind + self.spread));
        let side_part = aside * (1.0 + self.sides * aside / (aside + self.spread));
        along_part.hypot(side_part)
    }

    /// Metres to the right of the axis that the track reaches at a distance ahead.
    fn bend_shift(&self, ahead: f32) -> f32 {
        let bent = ahead.min(self.bend_reach);
        self.bend * bent * (ahead - 0.5 * bent)
    }

    /// Real metres from the camera beyond which every distance is larger than this one.
    pub fn farthest_reach(&self, distance: f32) -> f32 {
        // The root of ahead * a + ahead_growth * a² = distance, written so that a zero growth is fine.
        let root = (self.ahead * self.ahead + 4.0 * self.ahead_growth * distance).sqrt();
        let ahead = 2.0 * distance / (self.ahead + root);
        // With a share s of the distance spent ahead, a place is at most √s of the way there, and
        // √(1 - s²) of the way aside: s + 1 - s² is never above 1.25. The bend moves it further.
        self.origin.length() + ahead.max(distance) * 1.25_f32.sqrt() + self.bend_shift(ahead).abs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::QUALITY_LEVELS;

    fn focus(bend: f32, strength: f32) -> DetailFocus {
        DetailFocus {
            origin: DVec3::ZERO,
            axis: Vec2::NEG_Y,
            bend,
            strength,
        }
    }

    /// Places as x and z, on a track that goes north from the origin and turns right.
    fn track_place(bend: f32, along: f32, aside: f32) -> (Vec2, Vec2) {
        let angle = along * bend;
        let forward = Vec2::new(angle.sin(), -angle.cos());
        let middle = if bend == 0.0 {
            Vec2::NEG_Y * along
        } else {
            Vec2::new(1.0 - angle.cos(), -angle.sin()) / bend
        };
        (middle + forward.perp() * aside, forward)
    }

    #[test]
    fn details_only_appear_while_the_train_comes_closer() {
        for level in &QUALITY_LEVELS {
            for radius in [f32::INFINITY, 4000.0, 1000.0, -600.0] {
                let bend = 1.0 / radius;
                for aside in [
                    -250.0, -80.0, -30.0, -6.0, 0.0, 6.0, 15.0, 50.0, 120.0, 250.0,
                ] {
                    const START: f32 = 900.0;
                    let (place, _) = track_place(bend, START, aside);
                    let mut previous = f32::INFINITY;
                    for step in 0..=(START / 2.0) as u32 {
                        let (train, forward) = track_place(bend, step as f32 * 2.0, 0.0);
                        let here = DetailFocus {
                            axis: forward,
                            ..focus(bend, 1.0)
                        };
                        let metric = DetailMetric::new(&here, &level.focus, DVec3::ZERO);
                        let to_place = place - train;
                        let distance = metric.distance(Vec3::new(to_place.x, 0.0, to_place.y));
                        // Beyond any level of detail, the shape of a long curve does not matter.
                        if distance < 400.0 {
                            assert!(
                                distance <= previous + 0.01,
                                "radius {radius}, {aside} m aside, step {step}: {previous} {distance}"
                            );
                            previous = distance;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_focus_is_long_ahead_and_absent_without_strength() {
        for level in &QUALITY_LEVELS {
            let metric = DetailMetric::new(&focus(0.0, 1.0), &level.focus, DVec3::ZERO);
            // What goes by in 8 seconds at 160 km/h still has light models of trees.
            assert!(metric.distance(Vec3::NEG_Z * 355.0) < 260.0);
            assert!(metric.distance(Vec3::NEG_Z * 130.0) < 70.0);
            // Behind and aside, less, but never poor from close by.
            for place in [Vec3::Z, Vec3::X, Vec3::NEG_X] {
                assert!(metric.distance(place * 20.0) < 50.0);
                assert!(metric.distance(place * 200.0) > 400.0);
            }

            let camera = DVec3::new(30.0, 2.0, 70.0);
            let absent = DetailMetric::new(&focus(0.001, 0.0), &level.focus, camera);
            for place in [
                Vec3::new(3.0, 1.0, -400.0),
                Vec3::new(-250.0, 5.0, 90.0),
                Vec3::ZERO,
            ] {
                assert!((absent.distance(place) - place.length()).abs() < 0.001);
            }
        }
    }

    #[test]
    fn nothing_in_a_box_is_nearer_than_its_least_distance() {
        let shape = &QUALITY_LEVELS[0].focus;
        for bend in [0.0, 0.002, -0.0007] {
            let turned = DetailFocus {
                axis: Vec2::new(0.6, -0.8),
                ..focus(bend, 1.0)
            };
            let metric = DetailMetric::new(&turned, shape, DVec3::new(1.0, 2.0, -2.0));
            let half_extents = Vec3::new(31.0, 6.0, 31.0);
            for index in 0..400 {
                let index = index as f32;
                let middle = Vec3::new(
                    (index * 0.7).sin() * index * 1.4,
                    (index * 1.3).sin() * 9.0,
                    (index * 0.7).cos() * index * 1.4,
                );
                let least = metric.least_distance(middle, half_extents);
                for corner in 0..27 {
                    let step = |divisor: i32| (corner / divisor % 3 - 1) as f32;
                    let place = middle + half_extents * Vec3::new(step(1), step(3), step(9));
                    let distance = metric.distance(place);
                    assert!(least <= distance + 0.01);
                    assert!(place.length() <= metric.farthest_reach(distance) + 0.01);
                }
            }
        }
    }
}
