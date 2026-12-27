//! How much of the sky is seen from under what hides it: placed models with room below them, such as a
//! train shed or a bridge, and tunnels. Everywhere else the sky is open, and the ambient occlusion of
//! the renderer is enough.
//!
//! One grid per tile. Each cell holds the visibility at two heights, near the floor and near the
//! underside of what is above. Must match shaders/sky_visibility.wgsl.
//!
//! Positions are relative to the corner of the tile, at its base height: x east, y up, z south.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};

use crate::terrain::TILE_SIZE;

pub const SKY_CELLS_PER_SIDE: usize = 400;
const CELL_SIZE: f32 = (TILE_SIZE / SKY_CELLS_PER_SIDE as f64) as f32;
/// Of the heights in the cells.
const STEPS_PER_METRE: f32 = 100.0;
const OPEN_CELL: [u16; 4] = [u16::MAX, 0, 0, 0];

/// Metres above the ground. What is lower, such as a platform or a bench, has nothing below it.
const LEAST_CLEARANCE: f32 = 2.5;
/// Where the visibility is computed, from the floor and from the underside.
const HEIGHT_ABOVE_FLOOR: f32 = 1.5;
const DEPTH_BELOW_UNDERSIDE: f32 = 1.0;
/// Below this visibility, a cell is inside a closed building. Nobody sees it, and it must not darken
/// the walls seen from outside.
const CLOSED_VISIBILITY: f32 = 0.05;

/// Rays spread so that each one brings as much light to a level surface.
const RING_COUNT: usize = 8;
const RAYS_PER_RING: usize = 16;
/// Metres along a ray at which it is compared with the ground. Those that climb faster than this
/// miss it.
const GROUND_STEPS: [f32; 7] = [4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0];
const STEEPEST_GROUND_RAY: f32 = 0.7;
const TRIANGLES_PER_LEAF: usize = 4;

const TUNNEL_HALF_WIDTH: f32 = 5.0;
/// From the top of the rails.
const TUNNEL_HEIGHT: f32 = 6.5;
const TUNNEL_FLOOR: f32 = -0.6;
/// Of a round portal as large as the usual ones.
const PORTAL_RADIUS: f32 = 4.0;

pub type Triangle = [Vec3; 3];

/// Of one tile.
pub struct SkyGrid {
    /// World height from which those of the cells are counted.
    pub base: f64,
    /// Rows from north to south. First the visibility near the floor in the low byte, and near the
    /// underside in the high one. Then the heights of the floor, of the underside and of the top, in
    /// centimetres.
    pub cells: Vec<[u16; 4]>,
}

/// A place along the middle of a tunnel, at the top of the rails.
#[derive(Clone, Copy)]
pub struct TunnelPoint {
    pub rail: Vec3,
    pub distance_to_portal: f32,
}

impl SkyGrid {
    /// Share of the sky seen near the floor. `place` is in the tile, and everything above is open for
    /// a `height` in the world above what hides the sky.
    pub fn openness(&self, place: Vec2, height: f64) -> f64 {
        let cell = place / CELL_SIZE;
        let index = cell.y as usize * SKY_CELLS_PER_SIDE + cell.x as usize;
        let Some([visibility, _, underside, _]) = self.cells.get(index) else {
            return 1.0;
        };
        if height - self.base > f64::from(*underside) / f64::from(STEPS_PER_METRE) {
            1.0
        } else {
            f64::from(visibility & 255) / 255.0
        }
    }
}

#[derive(Clone, Copy)]
struct Cover {
    underside: f32,
    top: f32,
}

/// The first `cover_count` triangles are those under which the sky is looked for. All of them hide it,
/// like the ground, whose height `ground` gives. Returns nothing when the sky is open everywhere.
pub fn compute_cells(
    triangles: Vec<Triangle>,
    cover_count: usize,
    tunnels: &[TunnelPoint],
    ground: impl Fn(Vec2) -> f32,
) -> Option<Vec<[u16; 4]>> {
    let mut covers: BTreeMap<usize, Cover> = BTreeMap::new();
    for triangle in &triangles[..cover_count] {
        visit_cells_under(triangle, |cell, height| {
            if height > ground(cell_center(cell)) + LEAST_CLEARANCE {
                covers
                    .entry(cell)
                    .and_modify(|cover| {
                        cover.underside = cover.underside.min(height);
                        cover.top = cover.top.max(height);
                    })
                    .or_insert(Cover {
                        underside: height,
                        top: height,
                    });
            }
        });
    }

    let mut cells = vec![OPEN_CELL; SKY_CELLS_PER_SIDE * SKY_CELLS_PER_SIDE];
    let mut is_open = true;
    let tree = ObstacleTree::new(triangles);
    let rays = sky_rays();
    for (cell, cover) in covers {
        let center = cell_center(cell);
        let floor = ground(center);
        let visibility_at = |height: f32| {
            let origin = Vec3::new(center.x, height, center.y);
            let visible_count = rays
                .iter()
                .filter(|&&ray| !tree.is_hit(origin, ray) && !hits_ground(origin, ray, &ground))
                .count();
            visible_count as f32 / rays.len() as f32
        };
        let lowest = floor + HEIGHT_ABOVE_FLOOR;
        let near_floor = visibility_at(lowest);
        let near_underside = visibility_at((cover.underside - DEPTH_BELOW_UNDERSIDE).max(lowest));
        if near_floor.max(near_underside) >= CLOSED_VISIBILITY {
            cells[cell] = encode_cell(
                [near_floor, near_underside],
                [floor, cover.underside, cover.top],
            );
            is_open = false;
        }
    }

    for tunnel in tunnels {
        // Of a round opening seen along its axis, by a surface that faces it halfway.
        let squared_radius = PORTAL_RADIUS * PORTAL_RADIUS;
        let visibility =
            0.5 * squared_radius / (squared_radius + tunnel.distance_to_portal.powi(2));
        let middle = tunnel.rail.xz();
        let ceiling = tunnel.rail.y + TUNNEL_HEIGHT;
        let first = ((middle - TUNNEL_HALF_WIDTH) / CELL_SIZE).max(Vec2::ZERO);
        let end =
            ((middle + TUNNEL_HALF_WIDTH) / CELL_SIZE).min(Vec2::splat(SKY_CELLS_PER_SIDE as f32));
        for row in first.y as usize..end.y.max(0.0) as usize {
            for column in first.x as usize..end.x.max(0.0) as usize {
                let cell = row * SKY_CELLS_PER_SIDE + column;
                if ground(cell_center(cell)) > ceiling {
                    cells[cell] = encode_cell(
                        [visibility; 2],
                        [tunnel.rail.y + TUNNEL_FLOOR, ceiling, ceiling],
                    );
                    is_open = false;
                }
            }
        }
    }
    (!is_open).then_some(cells)
}

fn encode_cell(visibility: [f32; 2], heights: [f32; 3]) -> [u16; 4] {
    let [near_floor, near_underside] =
        visibility.map(|share| (share.clamp(0.0, 1.0) * 255.0).round() as u16);
    let [floor, underside, top] = heights.map(|height| (height * STEPS_PER_METRE).round() as u16);
    [near_floor | (near_underside << 8), floor, underside, top]
}

fn cell_center(cell: usize) -> Vec2 {
    let (row, column) = (cell / SKY_CELLS_PER_SIDE, cell % SKY_CELLS_PER_SIDE);
    (Vec2::new(column as f32, row as f32) + 0.5) * CELL_SIZE
}

/// Calls `visit` with each cell whose center is below or above the triangle, and the height of the
/// triangle there.
fn visit_cells_under(triangle: &Triangle, mut visit: impl FnMut(usize, f32)) {
    // Counted in cells, from the center of the first one.
    let corners = triangle.map(|corner| corner.xz() / CELL_SIZE - 0.5);
    let [first, second, third] = corners;
    let double_area = (second - first).perp_dot(third - first);
    let low = first.min(second).min(third).ceil().max(Vec2::ZERO);
    let high = first
        .max(second)
        .max(third)
        .floor()
        .min(Vec2::splat((SKY_CELLS_PER_SIDE - 1) as f32));
    if double_area.abs() < 1e-6 || low.cmpgt(high).any() {
        return;
    }
    for row in low.y as usize..=high.y as usize {
        for column in low.x as usize..=high.x as usize {
            let center = Vec2::new(column as f32, row as f32);
            let first_share = (second - center).perp_dot(third - center) / double_area;
            let second_share = (third - center).perp_dot(first - center) / double_area;
            let third_share = 1.0 - first_share - second_share;
            if first_share.min(second_share).min(third_share) >= 0.0 {
                let height = first_share * triangle[0].y
                    + second_share * triangle[1].y
                    + third_share * triangle[2].y;
                visit(row * SKY_CELLS_PER_SIDE + column, height);
            }
        }
    }
}

fn sky_rays() -> Vec<Vec3> {
    (0..RING_COUNT)
        .flat_map(|ring| {
            let squared_sine = (ring as f32 + 0.5) / RING_COUNT as f32;
            (0..RAYS_PER_RING).map(move |index| {
                // Turned from one ring to the next, and never along an axis.
                let turn = index as f32 + 0.25 + 0.5 * (ring % 2) as f32;
                let (south, east) = (turn / RAYS_PER_RING as f32 * TAU).sin_cos();
                let horizontal = Vec2::new(east, south) * squared_sine.sqrt();
                Vec3::new(horizontal.x, (1.0 - squared_sine).sqrt(), horizontal.y)
            })
        })
        .collect()
}

fn hits_ground(origin: Vec3, ray: Vec3, ground: &impl Fn(Vec2) -> f32) -> bool {
    ray.y < STEEPEST_GROUND_RAY
        && GROUND_STEPS.iter().any(|&distance| {
            let point = origin + ray * distance;
            point.y < ground(point.xz())
        })
}

/// Boxes inside boxes around the triangles, to find quickly those that a ray can meet.
struct ObstacleTree {
    nodes: Vec<ObstacleNode>,
    triangles: Vec<Triangle>,
}

struct ObstacleNode {
    low: Vec3,
    high: Vec3,
    /// The first triangle, or the second child. The first child is the next node.
    first: usize,
    /// Zero for a node that has children.
    triangle_count: usize,
}

impl ObstacleTree {
    fn new(mut triangles: Vec<Triangle>) -> Self {
        let mut nodes = Vec::new();
        add_nodes(&mut nodes, &mut triangles, 0);
        Self { nodes, triangles }
    }

    fn is_hit(&self, origin: Vec3, ray: Vec3) -> bool {
        let inverse_ray = ray.recip();
        // As deep as the tree at most: each half has at most half of the triangles.
        let mut waiting = [0; 64];
        let mut waiting_count = 1;
        while waiting_count > 0 {
            waiting_count -= 1;
            let index = waiting[waiting_count];
            let node = &self.nodes[index];
            let to_low = (node.low - origin) * inverse_ray;
            let to_high = (node.high - origin) * inverse_ray;
            let entrance = to_low.min(to_high).max_element().max(0.0);
            let exit = to_low.max(to_high).min_element();
            if entrance > exit {
                continue;
            }
            if node.triangle_count == 0 {
                waiting[waiting_count] = node.first;
                waiting[waiting_count + 1] = index + 1;
                waiting_count += 2;
            } else if self.triangles[node.first..node.first + node.triangle_count]
                .iter()
                .any(|triangle| hits_triangle(origin, ray, triangle))
            {
                return true;
            }
        }
        false
    }
}

fn add_nodes(nodes: &mut Vec<ObstacleNode>, triangles: &mut [Triangle], first: usize) {
    let corners = || triangles.iter().flatten().copied();
    let low = corners().fold(Vec3::INFINITY, Vec3::min);
    let high = corners().fold(Vec3::NEG_INFINITY, Vec3::max);
    let index = nodes.len();
    nodes.push(ObstacleNode {
        low,
        high,
        first,
        triangle_count: triangles.len(),
    });
    if triangles.len() <= TRIANGLES_PER_LEAF {
        return;
    }
    let axis = (high - low).max_position();
    let place = |triangle: &Triangle| triangle.iter().map(|corner| corner[axis]).sum::<f32>();
    let middle = triangles.len() / 2;
    triangles.select_nth_unstable_by(middle, |one, other| place(one).total_cmp(&place(other)));
    let (before, after) = triangles.split_at_mut(middle);
    add_nodes(nodes, before, first);
    nodes[index].first = nodes.len();
    nodes[index].triangle_count = 0;
    add_nodes(nodes, after, first + middle);
}

/// From both sides: Möller and Trumbore, 1997.
fn hits_triangle(origin: Vec3, ray: Vec3, triangle: &Triangle) -> bool {
    let [corner, second, third] = *triangle;
    let (along_second, along_third) = (second - corner, third - corner);
    let across = ray.cross(along_third);
    let determinant = along_second.dot(across);
    if determinant.abs() < 1e-9 {
        return false;
    }
    let from_corner = origin - corner;
    let second_share = from_corner.dot(across) / determinant;
    let turned = from_corner.cross(along_second);
    let third_share = ray.dot(turned) / determinant;
    let distance = along_third.dot(turned) / determinant;
    second_share >= 0.0
        && third_share >= 0.0
        && second_share + third_share <= 1.0
        && distance > 0.001
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles.
    fn plate(low: Vec3, along: Vec3, across: Vec3) -> [Triangle; 2] {
        let [second, third] = [low + along, low + along + across];
        [[low, second, third], [low, third, low + across]]
    }

    fn cell_at(cells: &[[u16; 4]], position: Vec2) -> [f32; 5] {
        let place = (position / CELL_SIZE).floor();
        let [visibility, floor, underside, top] =
            cells[place.y as usize * SKY_CELLS_PER_SIDE + place.x as usize];
        [
            f32::from(visibility & 255) / 255.0,
            f32::from(visibility >> 8) / 255.0,
            f32::from(floor) / STEPS_PER_METRE,
            f32::from(underside) / STEPS_PER_METRE,
            f32::from(top) / STEPS_PER_METRE,
        ]
    }

    #[test]
    fn a_plate_hides_the_sky_below_it_and_a_closed_box_changes_nothing() {
        let mut triangles =
            plate(Vec3::new(100.0, 8.0, 100.0), Vec3::X * 20.0, Vec3::Z * 20.0).to_vec();
        // A box of 10 m on each side.
        let corner = Vec3::new(500.0, 3.0, 500.0);
        let [east, up, south] = [Vec3::X * 10.0, Vec3::Y * 10.0, Vec3::Z * 10.0];
        triangles.extend(plate(corner + up, east, south));
        for (start, along) in [
            (corner, east),
            (corner, south),
            (corner + south, east),
            (corner + east, south),
        ] {
            triangles.extend(plate(start, along, up));
        }
        let cover_count = triangles.len();
        let cells = compute_cells(triangles, cover_count, &[], |_| 3.0).unwrap();

        let [near_floor, near_underside, floor, underside, top] =
            cell_at(&cells, Vec2::splat(111.0));
        // The plate fills 91 % of the light from above at 3.5 m below its middle.
        assert!((near_floor - 0.09).abs() < 0.06, "{near_floor}");
        assert!(near_underside < near_floor);
        assert_eq!([floor, underside, top], [3.0, 8.0, 8.0]);
        let near_edge = cell_at(&cells, Vec2::new(101.0, 111.0))[0];
        assert!((0.3..0.6).contains(&near_edge), "{near_edge}");
        for open_place in [Vec2::new(97.0, 111.0), Vec2::splat(505.0)] {
            assert_eq!(cell_at(&cells, open_place)[..2], [1.0, 1.0]);
        }
    }
}
