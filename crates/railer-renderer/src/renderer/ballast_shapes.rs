//! Shapes laid on the ballast bed: the stones, and the sleepers with their fastenings. Track axes: X
//! left, Y up from the top of the rails, Z forward from the middle of the sleeper.

use anyhow::{Context, ensure};
use bytemuck::{Pod, Zeroable};
use glam::{EulerRot, Quat, Vec3};
use serde::Deserialize;

use railer_scenery::track_mesh::{
    self, RAIL_CENTRE_OFFSET, SLEEPER_SPACING, SLEEPER_TOP, ballast_height,
};

const STONES_FILE: &str = "content-packs/materials/ballast_stones.ron";

const BLOCK_START: f32 = track_mesh::BLOCK_START as f32;
const BLOCK_END: f32 = track_mesh::BLOCK_END as f32;
const BLOCK_FOOT_HALF_WIDTH: f32 = 0.145;
const BLOCK_TOP_HALF_WIDTH: f32 = 0.12;
const BLOCK_FOOT: f32 = -0.30;
/// Both ends of a block slope down.
const BLOCK_PROFILE: [(f32, f32); 4] = [
    (BLOCK_START, -0.205),
    (0.50, SLEEPER_TOP as f32),
    (1.02, SLEEPER_TOP as f32),
    (BLOCK_END, -0.207),
];

/// Metres between two places for a stone.
const STONE_SPACING: f32 = 0.05;
/// Half of the size of the stones, from the smallest to the largest.
const STONE_RADII: (f32, f32) = (0.019, 0.032);
/// To the left and to the right. The foot of the bed is mixed with the ground.
const STONE_REACH: f32 = 2.5;
const RAIL_FOOT_HALF_WIDTH: f32 = track_mesh::RAIL_FOOT_HALF_WIDTH as f32;
/// In the slices, stones are placed in units of 4 m.
const CENTER_UNIT: f32 = 4.0;

/// Inside a ball of radius 1, facing outwards.
#[derive(Deserialize)]
pub struct StoneShape {
    points: Vec<[f32; 3]>,
    triangles: Vec<[u16; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PlacedStone {
    center: Vec3,
    radius: f32,
    orientation: Quat,
    shape: usize,
    /// Order in which the stones disappear, brightness and warmth.
    look: [u8; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct StoneVertex {
    position: [f32; 3],
    center: [i16; 2],
    look: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SleeperVertex {
    position: [f32; 3],
    normal: [f32; 3],
    surface: u32,
}

/// Must match shaders/ballast.wgsl.
#[derive(Clone, Copy)]
enum Surface {
    Concrete,
    Steel,
    Rubber,
}

pub struct SleeperShape {
    pub vertices: Vec<SleeperVertex>,
    pub indices: Vec<u16>,
    /// The indices of the concrete come first, then those of the fastenings.
    pub concrete_index_count: u32,
}

pub fn read_stone_shapes() -> anyhow::Result<Vec<StoneShape>> {
    let read = || {
        let text = std::fs::read_to_string(STONES_FILE)?;
        let shapes: Vec<StoneShape> = ron::from_str(&text)?;
        ensure!(!shapes.is_empty(), "expected at least one stone");
        for shape in &shapes {
            ensure!(
                shape
                    .triangles
                    .iter()
                    .flatten()
                    .all(|&point| usize::from(point) < shape.points.len()),
                "triangles: a point does not exist"
            );
        }
        anyhow::Ok(shapes)
    };
    read().with_context(|| format!("invalid file {STONES_FILE}"))
}

/// The stones of a slice of ballast one sleeper long. Each variant always gives the same ones.
fn place_stones(variant: u64, shape_count: usize) -> Vec<PlacedStone> {
    let mut random = Random(variant);
    let row_count = (SLEEPER_SPACING as f32 / STONE_SPACING).round() as u32;
    let column_count = (2.0 * STONE_REACH / STONE_SPACING).round() as u32;
    let mut stones = Vec::new();
    for row in 0..row_count {
        for column in 0..column_count {
            let mut place = |index: u32, count: u32| {
                let middle = 0.5 * count as f32;
                (index as f32 + random.between(0.1, 0.9) - middle) * STONE_SPACING
            };
            let (x, z) = (place(column, column_count), place(row, row_count));
            let radius = random.between(STONE_RADII.0, STONE_RADII.1);
            let stone = PlacedStone {
                // More or less buried.
                center: Vec3::new(
                    x,
                    ballast_height(f64::from(x)) as f32 + radius * random.between(-0.1, 0.35),
                    z,
                ),
                radius,
                orientation: Quat::from_euler(
                    EulerRot::YXZ,
                    random.between(0.0, std::f32::consts::TAU),
                    random.between(-0.5, 0.5),
                    random.between(-0.5, 0.5),
                ),
                shape: random.next_bits() as usize % shape_count,
                look: [0; 3].map(|_| (random.next_bits() >> 56) as u8),
            };
            if stone.is_clear() {
                stones.push(stone);
            }
        }
    }
    stones
}

impl PlacedStone {
    /// Of the blocks of the sleeper and of the rails.
    fn is_clear(&self) -> bool {
        let from_middle = self.center.x.abs();
        let is_on_block = self.center.z.abs() < BLOCK_FOOT_HALF_WIDTH + self.radius
            && (BLOCK_START - self.radius..BLOCK_END + self.radius).contains(&from_middle);
        let from_rail = (from_middle - RAIL_CENTRE_OFFSET as f32).abs();
        !is_on_block && from_rail > RAIL_FOOT_HALF_WIDTH + self.radius
    }
}

/// All the stones of a slice in one mesh.
pub fn build_stones(shapes: &[StoneShape], variant: u64) -> (Vec<StoneVertex>, Vec<u16>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for stone in place_stones(variant, shapes.len()) {
        let shape = &shapes[stone.shape];
        let first = vertices.len() as u16;
        let to_unit = |metres: f32| (metres / CENTER_UNIT * f32::from(i16::MAX)).round() as i16;
        let [rank, brightness, warmth] = stone.look;
        vertices.extend(shape.points.iter().map(|&point| StoneVertex {
            position:
                (stone.center + stone.orientation * Vec3::from(point) * stone.radius).to_array(),
            center: [to_unit(stone.center.x), to_unit(stone.center.z)],
            look: [rank, brightness, warmth, 0],
        }));
        indices.extend(shape.triangles.iter().flatten().map(|index| first + index));
    }
    (vertices, indices)
}

/// The two blocks, then a pad, two clips and their bolts under each rail.
pub fn build_sleeper() -> SleeperShape {
    let mut shape = SleeperShape {
        vertices: Vec::new(),
        indices: Vec::new(),
        concrete_index_count: 0,
    };
    for side in [-1.0, 1.0] {
        shape.add_block(side);
    }
    shape.concrete_index_count = shape.indices.len() as u32;
    let top = SLEEPER_TOP as f32;
    for side in [-1.0, 1.0] {
        let rail = side * RAIL_CENTRE_OFFSET as f32;
        shape.add_box(
            Surface::Rubber,
            Vec3::new(rail, top + 0.004, 0.0),
            Vec3::new(RAIL_FOOT_HALF_WIDTH, 0.004, 0.09),
        );
        for clip_side in [-1.0, 1.0] {
            shape.add_box(
                Surface::Steel,
                Vec3::new(rail + clip_side * 0.095, top + 0.017, 0.0),
                Vec3::new(0.037, 0.007, 0.05),
            );
            shape.add_box(
                Surface::Steel,
                Vec3::new(rail + clip_side * 0.108, top + 0.035, 0.0),
                Vec3::new(0.016, 0.014, 0.016),
            );
        }
    }
    shape
}

impl SleeperShape {
    fn add_block(&mut self, side: f32) {
        let section = |(x, top): (f32, f32)| {
            [
                (BLOCK_FOOT, -BLOCK_FOOT_HALF_WIDTH),
                (top, -BLOCK_TOP_HALF_WIDTH),
                (top, BLOCK_TOP_HALF_WIDTH),
                (BLOCK_FOOT, BLOCK_FOOT_HALF_WIDTH),
            ]
            .map(|(y, z)| Vec3::new(side * x, y, z))
        };
        let middle = Vec3::new(side * 0.5 * (BLOCK_START + BLOCK_END), BLOCK_FOOT, 0.0);
        for ends in BLOCK_PROFILE.windows(2) {
            let (start, end) = (section(ends[0]), section(ends[1]));
            for edge in 0..3 {
                let corners = [start[edge], start[edge + 1], end[edge + 1], end[edge]];
                self.add_side(Surface::Concrete, corners, middle);
            }
        }
        for end in [BLOCK_PROFILE[0], BLOCK_PROFILE[3]] {
            self.add_side(Surface::Concrete, section(end), middle);
        }
    }

    /// Without its underside.
    fn add_box(&mut self, surface: Surface, middle: Vec3, half_size: Vec3) {
        for normal in [Vec3::Y, Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let right = normal.any_orthonormal_vector();
            let up = normal.cross(right);
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, y)| middle + (normal + right * x + up * y) * half_size);
            self.add_side(surface, corners, middle);
        }
    }

    /// Visible from the side opposite to `inside`.
    fn add_side(&mut self, surface: Surface, corners: [Vec3; 4], inside: Vec3) {
        let normal = (corners[2] - corners[0]).cross(corners[3] - corners[1]);
        let is_outward = normal.dot(corners[0] - inside) > 0.0;
        let normal = if is_outward { normal } else { -normal }.normalize();
        let first = self.vertices.len() as u16;
        self.vertices.extend(corners.map(|corner| SleeperVertex {
            position: corner.to_array(),
            normal: normal.to_array(),
            surface: surface as u32,
        }));
        let order: [u16; 6] = if is_outward {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 2, 1, 0, 3, 2]
        };
        self.indices.extend(order.map(|corner| first + corner));
    }
}

/// SplitMix64.
struct Random(u64);

impl Random {
    fn next_bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        bits ^ (bits >> 31)
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * (self.next_bits() >> 40) as f32 / (1_u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stones_stay_clear_of_the_sleeper_and_the_rails() {
        let stones = place_stones(3, 6);
        assert_eq!(stones, place_stones(3, 6));
        assert_ne!(stones, place_stones(4, 6));
        assert!((600..1200).contains(&stones.len()), "{}", stones.len());
        for stone in &stones {
            let PlacedStone { center, radius, .. } = *stone;
            let from_middle = center.x.abs();
            let across = (BLOCK_START - from_middle).max(from_middle - BLOCK_END);
            let along = center.z.abs() - BLOCK_FOOT_HALF_WIDTH;
            assert!(across.max(along) >= radius - 1e-4, "{stone:?}");
            let from_rail = (from_middle - RAIL_CENTRE_OFFSET as f32).abs();
            assert!(from_rail >= RAIL_FOOT_HALF_WIDTH + radius, "{stone:?}");
            let height = center.y - ballast_height(f64::from(center.x)) as f32;
            assert!(height.abs() < radius, "{stone:?}");
        }
    }
}
