//! What the passengers carry: a rucksack on the back, or a suitcase with wheels, which stands beside
//! them and rolls behind them, and an umbrella when it rains. All are made of a few simple shapes.

use std::ops::Range;

use glam::{Mat4, Quat, Vec3, Vec3Swizzles, vec3};

use super::people::SkinnedVertex;

/// Sides of each face of a soft box.
const FACE_STEPS: usize = 4;
/// Metres, for an adult: across, up, and away from the back.
const RUCKSACK: Vec3 = Vec3::new(0.3, 0.45, 0.17);
const POCKET: Vec3 = Vec3::new(0.23, 0.2, 0.07);
/// Metres from the middle of the back to the straps, and their width.
const STRAP_PLACE: f32 = 0.085;
const STRAP_WIDTH: f32 = 0.045;
/// Metres: the shell of a suitcase, from the ground to its bottom, and to its handle.
const SUITCASE: Vec3 = Vec3::new(0.37, 0.53, 0.23);
const WHEEL_HEIGHT: f32 = 0.05;
const HANDLE_HEIGHT: f32 = 0.98;
/// Metres from a person to the suitcase that stands on their right.
const STANDING_PLACE: Vec3 = Vec3::new(-0.42, 0.0, 0.06);
/// Metres, from the hand that holds the umbrella.
const CANOPY_RADIUS: f32 = 0.5;
const CANOPY_HEIGHT: f32 = 0.19;
const SHAFT: [f32; 2] = [-0.1, 0.62];
const RIBS: usize = 8;
const CANOPY_RINGS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Luggage {
    #[default]
    None,
    Rucksack,
    Suitcase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Carried {
    pub luggage: Luggage,
    /// How open the umbrella is, from 0 to 1.
    pub umbrella: f32,
}

/// Adds triangles that follow one bone. Places are in the axes of the file of the person.
pub(super) struct LuggageBuilder<'a> {
    pub vertices: &'a mut Vec<SkinnedVertex>,
    pub indices: &'a mut Vec<u32>,
    pub bone: usize,
}

impl LuggageBuilder<'_> {
    fn vertex(&mut self, position: Vec3, normal: Vec3) -> u32 {
        self.vertices.push(SkinnedVertex {
            position: position.to_array(),
            normal: normal.normalize_or(Vec3::Y).to_array(),
            texture_coordinates: [0.0; 2],
            bones: [self.bone as u8; 4],
            weights: [255, 0, 0, 0],
        });
        self.vertices.len() as u32 - 1
    }

    /// A box whose edges are round over `radius`.
    fn soft_box(&mut self, middle: Vec3, size: Vec3, radius: f32) {
        let half = size / 2.0;
        let inner = half - Vec3::splat(radius);
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                let mut outwards = Vec3::ZERO;
                outwards[axis] = side;
                // In this order, a face is seen from outside on both sides of the box.
                let (across, along) = (outwards.zxy() * side, outwards.yzx());
                let first = self.vertices.len() as u32;
                for row in 0..=FACE_STEPS {
                    for column in 0..=FACE_STEPS {
                        let share = |step: usize| step as f32 / FACE_STEPS as f32 * 2.0 - 1.0;
                        let on_cube = outwards + across * share(column) + along * share(row);
                        let flat = on_cube * half;
                        let core = flat.clamp(-inner, inner);
                        let normal = (flat - core).normalize_or(outwards);
                        self.vertex(middle + core + normal * radius, normal);
                    }
                }
                let width = FACE_STEPS as u32 + 1;
                for row in 0..FACE_STEPS as u32 {
                    for column in 0..FACE_STEPS as u32 {
                        let corner = first + row * width + column;
                        self.indices.extend([
                            corner,
                            corner + 1,
                            corner + width + 1,
                            corner,
                            corner + width + 1,
                            corner + width,
                        ]);
                    }
                }
            }
        }
    }

    /// A flat band through places, with the way out of the body at each one.
    fn band(&mut self, places: &[(Vec3, Vec3)], width: f32) {
        let first = self.vertices.len() as u32;
        for (place, outwards) in places {
            for side in [-0.5, 0.5] {
                self.vertex(*place + Vec3::X * side * width, *outwards);
            }
        }
        for step in 0..places.len() as u32 - 1 {
            let corner = first + step * 2;
            self.indices
                .extend([0, 3, 1, 0, 2, 3].map(|offset| corner + offset));
        }
    }

    /// On the back of a body given by its vertices. `chest` is the height of the bone it hangs on.
    pub fn rucksack(&mut self, body: &[SkinnedVertex], chest: f32, height: f32) {
        let scale = (height / 1.75).clamp(0.6, 1.05);
        let size = RUCKSACK * scale;
        let middle_height = chest - 0.06 * scale;
        // The farthest places of the body, in a slice of the trunk.
        let slice = |across: f32, up: f32, direction: f32| {
            body.iter()
                .map(|vertex| Vec3::from(vertex.position))
                .filter(|place| {
                    (place.x - across).abs() < 0.05 && (place.y - up).abs() < 0.06 * scale
                })
                .map(|place| place.z * direction)
                .reduce(f32::max)
                .map_or(0.1 * direction, |reach| reach * direction)
        };
        let back = [-0.12, 0.0, 0.12]
            .map(|up| slice(0.0, middle_height + up * scale, -1.0))
            .into_iter()
            .fold(0.0, f32::min);
        let middle = vec3(0.0, middle_height, back - size.z / 2.0 + 0.01);
        self.soft_box(middle, size, 0.055 * scale);
        let pocket = POCKET * scale;
        let pocket_middle = middle + vec3(0.0, -0.09 * scale, -size.z / 2.0 - pocket.z * 0.2);
        self.soft_box(pocket_middle, pocket, 0.03 * scale);

        for side in [-1.0, 1.0] {
            let across = side * STRAP_PLACE * scale;
            let top = body
                .iter()
                .map(|vertex| Vec3::from(vertex.position))
                .filter(|place| (place.x - across).abs() < 0.02 && place.y < chest + 0.3 * scale)
                .map(|place| place.y)
                .fold(chest, f32::max);
            let out = 0.012;
            let front = |up: f32| {
                let reach = slice(across, up, 1.0) + out;
                (vec3(across, up, reach), vec3(0.0, 0.25, 1.0))
            };
            let places = [
                (
                    vec3(across, top - 0.08 * scale, back + 0.01),
                    vec3(0.0, 0.5, -1.0),
                ),
                (
                    vec3(across, top + out * 0.6, back * 0.45),
                    vec3(0.0, 1.0, -0.5),
                ),
                (vec3(across, top + out, 0.0), Vec3::Y),
                front(top - 0.07 * scale),
                front(top - 0.16 * scale),
                front(top - 0.27 * scale),
            ];
            self.band(&places, STRAP_WIDTH * scale);
        }
    }

    /// Open, around the hand that holds it.
    pub fn umbrella(&mut self) {
        let shaft = vec3(0.012, SHAFT[1] - SHAFT[0], 0.012);
        self.soft_box(Vec3::Y * f32::midpoint(SHAFT[0], SHAFT[1]), shaft, 0.004);
        self.soft_box(Vec3::Y * (SHAFT[0] + 0.04), vec3(0.028, 0.1, 0.028), 0.01);
        let top = self.vertex(Vec3::Y * SHAFT[1], Vec3::Y);
        // Two sides for each rib, where the cloth folds, and the cloth is tight between them.
        let corner_count = 2 * RIBS as u32;
        for ring in 1..=CANOPY_RINGS {
            let reach = ring as f32 / CANOPY_RINGS as f32;
            for corner in 0..corner_count {
                let angle = corner as f32 / corner_count as f32 * std::f32::consts::TAU;
                let is_between = corner % 2 == 1;
                let radius = CANOPY_RADIUS * reach * if is_between { 0.9 } else { 1.0 };
                let drop = CANOPY_HEIGHT * reach.powf(1.8) * if is_between { 0.86 } else { 1.0 };
                let outwards = vec3(angle.cos(), 0.0, angle.sin());
                let place = outwards * radius + Vec3::Y * (SHAFT[1] - drop);
                let slope = 1.8 * CANOPY_HEIGHT / CANOPY_RADIUS * reach.powf(0.8);
                self.vertex(place, outwards * slope + Vec3::Y);
            }
        }
        for corner in 0..corner_count {
            let next = (corner + 1) % corner_count;
            self.indices.extend([top, top + 1 + next, top + 1 + corner]);
            for ring in 0..CANOPY_RINGS as u32 - 1 {
                let (inner, outer) = (
                    top + 1 + ring * corner_count,
                    top + 1 + (ring + 1) * corner_count,
                );
                self.indices
                    .extend([inner + corner, inner + next, outer + next]);
                self.indices
                    .extend([inner + corner, outer + next, outer + corner]);
            }
        }
    }

    /// Upright, from the ground between its wheels. Its handle is out.
    pub fn suitcase(&mut self) {
        let middle = vec3(0.0, WHEEL_HEIGHT + SUITCASE.y / 2.0, 0.0);
        self.soft_box(middle, SUITCASE, 0.035);
        // Ribs of the shell.
        for across in [-0.11, 0.0, 0.11] {
            let rib = vec3(0.035, SUITCASE.y * 0.84, SUITCASE.z + 0.012);
            self.soft_box(middle + vec3(across, 0.0, 0.0), rib, 0.005);
        }
        for (across, along) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let place = vec3(across * 0.14, WHEEL_HEIGHT / 2.0, along * 0.08);
            self.soft_box(place, vec3(0.022, WHEEL_HEIGHT, WHEEL_HEIGHT), 0.01);
        }
        let top = WHEEL_HEIGHT + SUITCASE.y;
        for across in [-0.07, 0.07] {
            let rod = vec3(0.012, HANDLE_HEIGHT - top, 0.012);
            let place = vec3(across, (HANDLE_HEIGHT + top) / 2.0, -0.07);
            self.soft_box(place, rod, 0.004);
        }
        let grip = vec3(0.0, HANDLE_HEIGHT, -0.07);
        self.soft_box(grip, vec3(0.17, 0.025, 0.03), 0.01);
    }
}

/// Ranges of the indices of each object.
#[derive(Clone, Debug)]
pub struct LuggageMeshes {
    pub rucksack: Range<u32>,
    pub suitcase: Range<u32>,
    pub umbrella: Range<u32>,
}

/// Where the umbrella is, in the axes of the person: upright, a little forward and towards the head.
pub(super) fn umbrella_place(hand: Vec3, open: f32) -> Mat4 {
    let width = 0.12 + 0.88 * open;
    let lean = Quat::from_rotation_x(0.12) * Quat::from_rotation_z(-0.16);
    Mat4::from_scale_rotation_translation(vec3(width, 1.0, width), lean, hand)
}

/// Where the suitcase is, in the axes of the person. `pulled` goes from 0 when it stands to 1 when it
/// rolls, its handle in the hand.
pub(super) fn suitcase_place(hand: Vec3, pulled: f32) -> Mat4 {
    // The grip is in the palm, below the wrist.
    let grip = hand - Vec3::Y * 0.07;
    let length = Vec3::new(0.0, HANDLE_HEIGHT, -0.07).length();
    let behind = (length * length - grip.y * grip.y).max(0.0).sqrt();
    let wheels = vec3(grip.x, 0.0, grip.z - behind);
    let tilt = (behind / grip.y.max(0.2)).atan() + 0.07_f32.atan2(HANDLE_HEIGHT);
    let pulled = pulled * pulled * (3.0 - 2.0 * pulled);
    Mat4::from_rotation_translation(
        Quat::from_rotation_x(tilt * pulled),
        STANDING_PLACE.lerp(wheels, pulled),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The renderer turns the normals of the faces that are seen from behind.
    #[test]
    fn every_face_is_turned_outwards() {
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        let mut builder = LuggageBuilder {
            vertices: &mut vertices,
            indices: &mut indices,
            bone: 0,
        };
        builder.suitcase();
        builder.umbrella();
        builder.band(&[(Vec3::ZERO, Vec3::NEG_Z), (Vec3::Y, Vec3::NEG_Z)], 0.1);
        for triangle in indices.as_chunks::<3>().0 {
            let corners = [0, 1, 2].map(|corner| vertices[triangle[corner] as usize]);
            let [a, b, c] = corners.map(|corner| Vec3::from(corner.position));
            let normal: Vec3 = corners.iter().map(|corner| Vec3::from(corner.normal)).sum();
            assert!((b - a).cross(c - a).dot(normal) >= -1e-9, "{a} {b} {c}");
        }
    }

    #[test]
    fn a_pulled_suitcase_has_its_wheels_on_the_ground_and_its_handle_in_the_hand() {
        let hand = vec3(-0.25, 0.82, -0.05);
        let place = suitcase_place(hand, 1.0);
        let handle = place.transform_point3(vec3(0.0, HANDLE_HEIGHT, -0.07));
        assert!(handle.distance(hand - Vec3::Y * 0.07) < 0.03, "{handle}");
        assert!(place.transform_point3(Vec3::ZERO).y.abs() < 1e-5);
        assert!(place.transform_point3(Vec3::ZERO).z < hand.z - 0.3);
        // It stands upright beside someone who waits.
        let standing = suitcase_place(hand, 0.0);
        assert!(standing.transform_vector3(Vec3::Y).y > 0.999);
    }
}
