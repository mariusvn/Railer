//! What the passengers carry: a rucksack on the back, or a suitcase with wheels, which stands beside
//! them and rolls behind them. Both are made of a few soft boxes.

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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Luggage {
    #[default]
    None,
    Rucksack,
    Suitcase,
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
                let (across, along) = (outwards.yzx(), outwards.zxy());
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
                .extend([0, 1, 3, 0, 3, 2].map(|offset| corner + offset));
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
