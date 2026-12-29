//! Lamps of the scene: headlights and street lamps. The nearest ones that can light something seen
//! are listed for each tile of the image, so that a pixel only computes those near it.
//!
//! Shader modules: lamps.wgsl for the shaders that call `light_from_lamps`, and lamp_lighting.wgsl
//! for the pass that lights the opaque surfaces.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use crate::scene::{Camera, Lamp, Scene};

// These must match shaders/lamps.wgsl.
/// Lit at the same time. Farther ones still shine, but light nothing.
const LARGEST_LAMP_COUNT: usize = 64;
const TILE_COLUMNS: usize = 32;
const TILE_ROWS: usize = 16;
/// Two tiles in each element.
const TILE_LIST_LENGTH: usize = TILE_COLUMNS * TILE_ROWS / 2;

/// Metres. Nearer to the plane of the camera, a lamp can light the whole image.
const NEAREST_DEPTH: f32 = 0.05;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LampUniforms {
    /// Relative to the camera.
    position: Vec3,
    range: f32,
    direction: Vec3,
    outer_cosine: f32,
    intensity: Vec3,
    focus: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LampListUniforms {
    lamps: [LampUniforms; LARGEST_LAMP_COUNT],
    /// One bit per lamp: 64 bits for a tile, then 64 for the next one.
    tile_lamps: [[u32; 4]; TILE_LIST_LENGTH],
    count: u32,
    padding: [u32; 3],
}

/// Columns then rows, both ends included.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TileRectangle {
    first: [usize; 2],
    last: [usize; 2],
}

pub struct Lamps {
    pub uniform_buffer: wgpu::Buffer,
    /// Zero at first, like the buffer.
    uploaded_count: usize,
}

impl Lamps {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            uniform_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lamps"),
                size: size_of::<LampListUniforms>() as wgpu::BufferAddress,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            uploaded_count: 0,
        }
    }

    /// Before each image. Returns whether a lamp lights something in it.
    pub fn prepare_frame(
        &mut self,
        queue: &wgpu::Queue,
        scene: &Scene,
        resolution: Vec2,
        is_enabled: bool,
    ) -> bool {
        let lamps: &[Lamp] = if is_enabled { &scene.lamps } else { &[] };
        let camera = &scene.camera;
        let mut seen_lamps: Vec<(f32, &Lamp, TileRectangle)> = lamps
            .iter()
            .filter_map(|lamp| {
                let position = (lamp.position - camera.position).as_vec3();
                let tiles = lit_tiles(camera, resolution, position, lamp.range)?;
                Some((position.length(), lamp, tiles))
            })
            .collect();
        seen_lamps.sort_by(|first, second| first.0.total_cmp(&second.0));
        seen_lamps.truncate(LARGEST_LAMP_COUNT);
        let count = seen_lamps.len();
        if count == 0 && self.uploaded_count == 0 {
            return false;
        }

        let mut uniforms = LampListUniforms::zeroed();
        uniforms.count = count as u32;
        for (index, (_, lamp, tiles)) in seen_lamps.into_iter().enumerate() {
            uniforms.lamps[index] = LampUniforms {
                position: (lamp.position - camera.position).as_vec3(),
                range: lamp.range,
                direction: lamp.direction,
                outer_cosine: lamp.outer_cosine,
                intensity: lamp.intensity,
                focus: lamp.focus,
            };
            for row in tiles.first[1]..=tiles.last[1] {
                for column in tiles.first[0]..=tiles.last[0] {
                    let tile = row * TILE_COLUMNS + column;
                    let word = (tile % 2) * 2 + index / 32;
                    uniforms.tile_lamps[tile / 2][word] |= 1 << (index % 32);
                }
            }
        }
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        self.uploaded_count = count;
        count > 0
    }
}

/// Those where something within `range` of a point can be seen. `position` is relative to the camera.
fn lit_tiles(
    camera: &Camera,
    resolution: Vec2,
    position: Vec3,
    range: f32,
) -> Option<TileRectangle> {
    let seen_position = camera.orientation().conjugate() * position;
    let depth = -seen_position.z;
    if depth + range <= NEAREST_DEPTH {
        return None;
    }
    let tile_counts = [TILE_COLUMNS, TILE_ROWS];
    let mut tiles = TileRectangle {
        first: [0, 0],
        last: tile_counts.map(|count| count - 1),
    };
    let nearest = depth - range;
    if nearest <= NEAREST_DEPTH {
        return Some(tiles);
    }
    let half_height = (camera.vertical_field_of_view * 0.5).tan();
    let half_sizes = [half_height * resolution.x / resolution.y, half_height];
    // Rows go down.
    let places = [seen_position.x, -seen_position.y];
    for axis in 0..2 {
        // The corners of the box around the sphere, from -1 to 1 in the image.
        let project = |side: f32, at: f32| (places[axis] + side * range) / (at * half_sizes[axis]);
        let farthest = depth + range;
        let start = project(-1.0, nearest).min(project(-1.0, farthest));
        let end = project(1.0, nearest).max(project(1.0, farthest));
        if start > 1.0 || end < -1.0 {
            return None;
        }
        let count = tile_counts[axis] as f32;
        let tile_at = |place: f32| ((place * 0.5 + 0.5) * count).clamp(0.0, count - 1.0) as usize;
        tiles.first[axis] = tile_at(start);
        tiles.last[axis] = tile_at(end);
    }
    Some(tiles)
}

#[cfg(test)]
mod tests {
    use glam::DVec3;

    use super::*;

    #[test]
    fn everything_a_lamp_reaches_is_in_its_tiles() {
        let camera = Camera {
            position: DVec3::ZERO,
            yaw: 0.4,
            pitch: -0.1,
            vertical_field_of_view: 1.0,
        };
        let resolution = Vec2::new(1920.0, 1080.0);
        let aspect_ratio = resolution.x / resolution.y;
        let range = 5.0;
        for lamp in [
            Vec3::new(2.0, 1.0, -30.0),
            Vec3::new(-14.0, 4.0, -20.0),
            Vec3::new(9.0, -3.0, -9.0),
        ] {
            let position = camera.orientation() * lamp;
            let tiles = lit_tiles(&camera, resolution, position, range).unwrap();
            for step in 0..200 {
                let angle = step as f32 * 2.4;
                let height = step as f32 / 100.0 - 0.995;
                let side = (1.0 - height * height).sqrt();
                let edge = Vec3::new(side * angle.cos(), height, side * angle.sin());
                let Some(place) = camera.project(position + edge * range, aspect_ratio) else {
                    continue;
                };
                if place.min_element() < 0.0 || place.max_element() >= 1.0 {
                    continue;
                }
                let column = (place.x * TILE_COLUMNS as f32) as usize;
                let row = (place.y * TILE_ROWS as f32) as usize;
                assert!((tiles.first[0]..=tiles.last[0]).contains(&column));
                assert!((tiles.first[1]..=tiles.last[1]).contains(&row));
            }
        }
        let behind = camera.orientation() * Vec3::new(0.0, 0.0, 30.0);
        assert_eq!(lit_tiles(&camera, resolution, behind, range), None);
    }
}
