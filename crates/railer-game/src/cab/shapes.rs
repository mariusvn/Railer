//! The geometry of the cab kept for the pointer, and the placing of images on its screens.

use std::ops::Range;

use glam::{Vec3, vec3};

use railer_renderer::ModelData;

/// Pixels across the largest side of a screen image.
const SCREEN_IMAGE_SIZE: f32 = 768.0;
const SMALLEST_IMAGE_SIDE: f32 = 64.0;
/// Of the grid that gathers the triangles of a shape, along its largest side.
const GRID_CELL_COUNT: f32 = 24.0;

/// In the axes of a node. Its points are `origin + direction * reach`.
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

/// What a node draws, without its glass: the materials that blend.
// shortcut: clear covers stay shut and the hand goes through them, until they can be opened.
pub struct NodeShape {
    minimum: Vec3,
    maximum: Vec3,
    /// Those of a cell of the grid follow each other.
    triangles: Vec<[Vec3; 3]>,
    chunks: Vec<Chunk>,
}

/// The triangles of a cell. A ray that misses their box misses all of them.
struct Chunk {
    minimum: Vec3,
    maximum: Vec3,
    triangles: Range<usize>,
}

impl NodeShape {
    pub fn new(model: &ModelData, drawn_node: usize) -> Self {
        let triangles = model.drawn_nodes[drawn_node].detail_levels[0]
            .primitives
            .iter()
            .filter(|primitive| !model.materials[primitive.material].material.is_glass)
            .flat_map(|primitive| {
                let range = &primitive.index_range;
                let indices = &model.indices[range.start as usize..range.end as usize];
                let base_vertex = primitive.base_vertex as usize;
                indices.as_chunks::<3>().0.iter().map(move |triangle| {
                    triangle.map(|index| {
                        Vec3::from(model.vertices[base_vertex + index as usize].position)
                    })
                })
            })
            .collect();
        Self::of_triangles(triangles)
    }

    fn of_triangles(mut triangles: Vec<[Vec3; 3]>) -> Self {
        let (minimum, maximum) = bounds(&triangles);
        let cell_size = ((maximum - minimum).max_element() / GRID_CELL_COUNT).max(1e-3);
        let cell_of = |triangle: &[Vec3; 3]| {
            let middle = (triangle[0] + triangle[1] + triangle[2]) / 3.0;
            ((middle - minimum) / cell_size).as_ivec3().to_array()
        };
        triangles.sort_by_cached_key(cell_of);
        let mut end = 0;
        let chunks = triangles
            .chunk_by(|first, second| cell_of(first) == cell_of(second))
            .map(|chunk| {
                let start = end;
                end += chunk.len();
                let (minimum, maximum) = bounds(chunk);
                Chunk {
                    minimum,
                    maximum,
                    triangles: start..end,
                }
            })
            .collect();
        Self {
            minimum,
            maximum,
            triangles,
            chunks,
        }
    }

    /// Of its box.
    pub fn corners(&self) -> [Vec3; 8] {
        std::array::from_fn(|corner| {
            let side = |axis: usize| {
                let end = if (corner >> axis) & 1 == 0 {
                    self.minimum
                } else {
                    self.maximum
                };
                end[axis]
            };
            vec3(side(0), side(1), side(2))
        })
    }

    /// How far along the ray the nearest triangle is.
    pub fn reach(&self, ray: &Ray) -> Option<f32> {
        if !is_box_touched(ray, self.minimum, self.maximum) {
            return None;
        }
        self.chunks
            .iter()
            .filter(|chunk| is_box_touched(ray, chunk.minimum, chunk.maximum))
            .flat_map(|chunk| &self.triangles[chunk.triangles.clone()])
            .filter_map(|triangle| triangle_reach(ray, triangle))
            .min_by(f32::total_cmp)
    }

    /// For a needle, too thin to point at: the ball that it sweeps around its axis.
    pub fn swept_ball_reach(&self, ray: &Ray) -> Option<f32> {
        if self.triangles.is_empty() {
            return None;
        }
        let farthest_corner = self.minimum.abs().max(self.maximum.abs());
        let radius = farthest_corner.max_element();
        let squared_length = ray.direction.length_squared();
        let nearest_reach = -ray.origin.dot(ray.direction) / squared_length;
        let nearest_point = ray.origin + ray.direction * nearest_reach;
        let is_touched = nearest_reach > 0.0 && nearest_point.length_squared() < radius * radius;
        is_touched.then(|| (nearest_reach - radius / squared_length.sqrt()).max(0.0))
    }
}

/// The box around them. Upside down when there is none.
fn bounds(triangles: &[[Vec3; 3]]) -> (Vec3, Vec3) {
    let corners = || triangles.iter().flatten().copied();
    (
        corners().fold(Vec3::INFINITY, Vec3::min),
        corners().fold(Vec3::NEG_INFINITY, Vec3::max),
    )
}

fn is_box_touched(ray: &Ray, minimum: Vec3, maximum: Vec3) -> bool {
    let to_minimum = (minimum - ray.origin) / ray.direction;
    let to_maximum = (maximum - ray.origin) / ray.direction;
    let entry = to_minimum.min(to_maximum).max_element();
    let exit = to_minimum.max(to_maximum).min_element();
    exit >= entry.max(0.0)
}

/// Both sides count. Method: Möller and Trumbore, 1997.
fn triangle_reach(ray: &Ray, [corner, second, third]: &[Vec3; 3]) -> Option<f32> {
    let (first_edge, second_edge) = (second - corner, third - corner);
    let across = ray.direction.cross(second_edge);
    let determinant = first_edge.dot(across);
    if determinant == 0.0 {
        return None;
    }
    let from_corner = ray.origin - corner;
    let first_share = from_corner.dot(across) / determinant;
    let around = from_corner.cross(first_edge);
    let second_share = ray.direction.dot(around) / determinant;
    let reach = second_edge.dot(around) / determinant;
    let is_inside = first_share >= 0.0 && second_share >= 0.0 && first_share + second_share <= 1.0;
    (is_inside && reach > 0.0).then_some(reach)
}

/// Spreads an image over a screen, upright for the driver, whatever the texture coordinates of the
/// file. Returns the size of the image in pixels, with the proportions of the screen.
pub fn spread_image(model: &mut ModelData, drawn_node: usize, eye_point: Vec3) -> [u32; 2] {
    let shape = NodeShape::new(model, drawn_node);
    let node = &model.drawn_nodes[drawn_node];
    let to_node = node.transform.inverse();
    let eye = to_node.transform_point3(eye_point);
    let upwards = to_node.transform_vector3(Vec3::Y);

    // The largest triangle that faces the driver gives the direction of the screen.
    let normal = shape
        .triangles
        .iter()
        .map(|[first, second, third]| (*first, (second - first).cross(third - first)))
        .filter(|(corner, normal)| normal.dot(eye - corner) > 0.0)
        .map(|(_, normal)| normal)
        .max_by(|first, second| first.length_squared().total_cmp(&second.length_squared()))
        .unwrap_or(Vec3::NEG_Z);
    // The driver faces +Z, with +X on the left.
    let right = upwards.cross(normal).normalize_or(Vec3::NEG_X);
    let up = normal.cross(right).normalize_or(Vec3::Y);
    let on_screen = |point: Vec3| vec3(point.dot(right), -point.dot(up), 0.0);
    let corners = || shape.triangles.iter().flatten().copied().map(on_screen);
    let minimum = corners().fold(Vec3::INFINITY, Vec3::min);
    let maximum = corners().fold(Vec3::NEG_INFINITY, Vec3::max);
    let size = (maximum - minimum).max(Vec3::splat(1e-4));

    for primitive in &node.detail_levels[0].primitives {
        let range = &primitive.index_range;
        for index in &model.indices[range.start as usize..range.end as usize] {
            let vertex = &mut model.vertices[primitive.base_vertex as usize + *index as usize];
            let place = (on_screen(Vec3::from(vertex.position)) - minimum) / size;
            vertex.texture_coordinates = [place.x, place.y];
        }
    }
    let pixels = size * SCREEN_IMAGE_SIZE / size.x.max(size.y);
    [pixels.x, pixels.y].map(|side| side.round().max(SMALLEST_IMAGE_SIDE) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_only_meets_what_is_in_front_of_it() {
        let corners = [
            vec3(0.0, 0.0, 2.0),
            vec3(1.0, 0.0, 2.0),
            vec3(0.0, 1.0, 2.0),
        ];
        // Hides nothing: it is in another cell of the grid.
        let farther = corners.map(|corner| corner + Vec3::Z);
        let shape = NodeShape::of_triangles(vec![farther, corners]);
        assert_eq!(shape.chunks.len(), 2);
        let reach = |x: f32, y: f32, direction_z: f32| {
            shape.reach(&Ray {
                origin: vec3(x, y, 0.0),
                direction: vec3(0.001, 0.001, direction_z),
            })
        };
        assert!((reach(0.2, 0.2, 1.0).unwrap() - 2.0).abs() < 1e-3);
        assert!((reach(0.2, 0.2, 0.5).unwrap() - 4.0).abs() < 1e-3);
        // In the box but beside the triangle, then behind.
        assert_eq!(reach(0.8, 0.8, 1.0), None);
        assert_eq!(reach(0.2, 0.2, -1.0), None);
    }
}
