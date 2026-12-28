//! How much of the sky is seen from under what hides it: placed models with room below them, such as a
//! train shed or a bridge, tunnels, and trees. Everywhere else the sky is open, and the ambient
//! occlusion of the renderer is enough.
//!
//! Two grids per tile, for the roofs and for the trees. Each cell under or beside a roof holds the
//! visibility at two heights, near the floor and near the underside of what is above, and the light
//! that the ground around receives and sends back up. Must match shaders/sky_visibility.wgsl.
//!
//! Positions are relative to the corner of the tile, at its base height: x east, y up, z south.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};

use super::dark_places::{RoofSpace, light_dark_places};
use crate::terrain::TILE_SIZE;

pub const SKY_CELLS_PER_SIDE: usize = 400;
pub(super) const CELL_SIZE: f32 = (TILE_SIZE / SKY_CELLS_PER_SIDE as f64) as f32;
/// Of the heights in the cells.
const STEPS_PER_METRE: f32 = 100.0;
const OPEN_CELL: SkyCell = [u16::MAX, 0, 0, 255 << 8];
/// Of half of the height between the underside and the top.
const THICKNESS_STEPS_PER_METRE: f32 = 5.0;
/// In the last value of a cell: something is right above it, and stops the rain.
const COVERED: u16 = 128;

/// Metres above the ground. What is lower, such as a platform or a bench, has nothing below it.
const LEAST_CLEARANCE: f32 = 2.5;
/// Where the visibility is computed, from the floor and from the underside.
const HEIGHT_ABOVE_FLOOR: f32 = 1.5;
const DEPTH_BELOW_UNDERSIDE: f32 = 1.0;
/// Below this visibility, a cell is inside a closed building, which nobody sees and which must not darken
/// the walls seen from outside, or in a dark place around the tracks: see dark_places.rs.
const LEAST_VISIBILITY: f32 = 0.05;
/// Light on the ground of a dark place, then from which it is only a shaded one, like a train shed.
const DARK_GROUND_LIGHT: f32 = 0.05;
const SHADED_GROUND_LIGHT: f32 = 0.15;

/// Cells around the roofs, from which a part of the sky is hidden too.
const EDGE_REACH: usize = 2;
/// Metres between two neighbours that belong to the same roof.
const LARGEST_ROOF_STEP: f32 = 2.0;
/// In cells: a ceiling or a trunk receives the light of the ground from about as far as its height.
const BLUR_REACH: usize = 4;

/// How fast leaves hide the sky, per metre of crown. The crowns are taken as ellipsoids.
const LEAF_DENSITY: f32 = 0.3;
/// Of the thickness in the cells, which is an optical depth.
const THICKNESS_STEPS: f32 = 1000.0;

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
pub type SkyCell = [u16; 4];

/// Of one tile.
pub struct SkyGrid {
    /// World height from which those of the cells are counted.
    pub base: f64,
    /// Rows from north to south, or empty without any roof. First the visibility near the floor in the
    /// low byte, and near the underside in the high one. Then the heights of the floor and of the
    /// underside, in centimetres. Then half of the thickness of what is above in 7 bits, whether it
    /// covers the cell, and the light of the ground around in the high byte. The shares are stored as
    /// their square roots, for the darkest places.
    pub cells: Vec<SkyCell>,
    /// The same rows, or empty without any tree: thickness of the leaves, then the heights of their top
    /// and of their bottom, in centimetres.
    pub canopies: Vec<SkyCell>,
    /// Around its dark places, see dark_places.rs.
    pub dark_area: Option<DarkArea>,
}

/// From the corner of a tile, at its base height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DarkArea {
    pub low: Vec2,
    pub high: Vec2,
    /// Of its highest ceiling.
    pub top: f32,
}

/// The leaves of a tree. `place` is that of its foot, and the heights are above the base of the tile.
#[derive(Clone, Copy)]
pub struct Tree {
    pub place: Vec2,
    pub bottom: f32,
    pub top: f32,
    pub radius: f32,
}

/// A place along the middle of a tunnel, at the top of the rails.
#[derive(Clone, Copy)]
pub struct TunnelPoint {
    pub rail: Vec3,
    pub distance_to_portal: f32,
}

impl DarkArea {
    /// Of the cells that hardly see the sky.
    pub fn around(cells: &[SkyCell]) -> Option<Self> {
        cells
            .iter()
            .enumerate()
            .filter(|(_, [visibility, _, _, details])| {
                details & COVERED != 0 && stored_share(visibility & 255) < LEAST_VISIBILITY
            })
            .map(|(cell, [_, _, underside, _])| {
                let center = cell_center(cell);
                Self {
                    low: center - CELL_SIZE / 2.0,
                    high: center + CELL_SIZE / 2.0,
                    top: f32::from(*underside) / STEPS_PER_METRE,
                }
            })
            .reduce(|one, other| Self {
                low: one.low.min(other.low),
                high: one.high.max(other.high),
                top: one.top.max(other.top),
            })
    }
}

/// From the byte of a cell.
fn stored_share(byte: u16) -> f32 {
    (f32::from(byte) / 255.0).powi(2)
}

impl SkyGrid {
    /// Share of the sky seen near the floor. `place` is in the tile, and everything above is open for
    /// a `height` in the world above what hides the sky.
    pub fn openness(&self, place: Vec2, height: f64) -> f64 {
        let cell = place / CELL_SIZE;
        let index = cell.y as usize * SKY_CELLS_PER_SIDE + cell.x as usize;
        let Some([visibility, _, underside, details]) = self.cells.get(index) else {
            return 1.0;
        };
        if details & COVERED == 0
            || height - self.base > f64::from(*underside) / f64::from(STEPS_PER_METRE)
        {
            1.0
        } else {
            stored_share(visibility & 255).into()
        }
    }

    /// Of a place that the eyes do not take for the shade of a street: from 0 to 1, in the middle of a
    /// tunnel or of a station under a slab.
    pub fn darkness(&self, place: Vec2, height: f64) -> f64 {
        let Some([_, _, underside, details]) = cell_at(place).and_then(|cell| self.cells.get(cell))
        else {
            return 0.0;
        };
        if height - self.base > f64::from(*underside) / f64::from(STEPS_PER_METRE) {
            return 0.0;
        }
        // It changes more slowly from one place to the next than the visibility.
        let ground_light = stored_share(details >> 8);
        let progress =
            (ground_light - DARK_GROUND_LIGHT) / (SHADED_GROUND_LIGHT - DARK_GROUND_LIGHT);
        let progress = f64::from(progress.clamp(0.0, 1.0));
        1.0 - progress * progress * (3.0 - 2.0 * progress)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Cover {
    pub underside: f32,
    pub top: f32,
}

/// A place under a roof, or beside one.
#[derive(Clone, Copy)]
pub(super) struct RoofCell {
    pub near_floor: f32,
    pub near_underside: f32,
    pub floor: f32,
    pub cover: Cover,
    pub is_covered: bool,
}

/// The first `cover_count` triangles are those under which the sky is looked for. All of them hide it,
/// like the ground, whose height `ground` gives. `tracks` are places along them, less than a dark place
/// apart. Returns nothing when the sky is open everywhere.
pub fn compute_cells(
    triangles: Vec<Triangle>,
    cover_count: usize,
    tunnels: &[TunnelPoint],
    tracks: &[Vec2],
    ground: impl Fn(Vec2) -> f32,
) -> Option<Vec<SkyCell>> {
    let mut covers: BTreeMap<usize, Vec<f32>> = BTreeMap::new();
    for triangle in &triangles[..cover_count] {
        visit_cells_under(triangle, |cell, height| {
            if height > ground(cell_center(cell)) + LEAST_CLEARANCE {
                covers.entry(cell).or_default().push(height);
            }
        });
    }

    let tree = ObstacleTree::new(triangles);
    let rays = sky_rays();
    let look_from = |cell: usize, cover: Cover, is_covered: bool| {
        let center = cell_center(cell);
        let floor = ground(center);
        let visibility_at = |height: f32| {
            let origin = Vec3::new(center.x, height, center.y);
            let visible_count = rays
                .iter()
                .filter(|&&ray| {
                    !tree.is_hit(origin, ray, f32::INFINITY) && !hits_ground(origin, ray, &ground)
                })
                .count();
            visible_count as f32 / rays.len() as f32
        };
        let lowest = floor + HEIGHT_ABOVE_FLOOR;
        RoofCell {
            near_floor: visibility_at(lowest),
            near_underside: visibility_at((cover.underside - DEPTH_BELOW_UNDERSIDE).max(lowest)),
            floor,
            cover,
            is_covered,
        }
    };
    let mut roofs: BTreeMap<usize, RoofCell> = BTreeMap::new();
    let mut closed: BTreeMap<usize, RoofCell> = BTreeMap::new();
    for (&cell, heights) in &covers {
        let roof = look_from(cell, Cover::of(heights), true);
        if roof.is_dark() {
            closed.insert(cell, roof);
        } else {
            roofs.insert(cell, roof);
        }
    }
    // A place beside a roof, or under a gap of it, does not see the whole sky either.
    let mut edges: BTreeMap<usize, Cover> = BTreeMap::new();
    for (&cell, roof) in &roofs {
        for (neighbour, _) in neighbours(cell, EDGE_REACH) {
            if !covers.contains_key(&neighbour) {
                edges
                    .entry(neighbour)
                    .and_modify(|cover| *cover = cover.with(roof.cover))
                    .or_insert(roof.cover);
            }
        }
    }
    for (cell, cover) in edges {
        let roof = look_from(cell, cover, false);
        if roof.is_dark() {
            closed.insert(cell, roof);
        } else {
            roofs.insert(cell, roof);
        }
    }
    let dark_places = light_dark_places(
        &RoofSpace {
            tree: &tree,
            ground: &ground,
            covers: &covers,
            roofs: &roofs,
            closed: &closed,
        },
        tracks,
    );

    let mut cells = vec![OPEN_CELL; SKY_CELLS_PER_SIDE * SKY_CELLS_PER_SIDE];
    let mut is_open = roofs.is_empty() && dark_places.is_empty();
    if !roofs.is_empty() {
        // The light on the ground, then its weight.
        let mut floors = vec![Vec3::new(1.0, 1.0, 0.0); cells.len()];
        for (&cell, roof) in &roofs {
            floors[cell].x = roof.near_floor;
        }
        for &cell in closed.keys() {
            floors[cell] = Vec3::ZERO;
        }
        let floors = blur(floors);
        for &cell in roofs.keys().chain(closed.keys()) {
            if let Some(roof) = blend_neighbours(&roofs, cell) {
                let light = floors[cell];
                cells[cell] = roof.encode(light.x / light.y.max(0.001));
            }
        }
    }
    for (cell, (roof, ground_light)) in dark_places {
        cells[cell] = roof.encode(ground_light);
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
                    let roof = RoofCell {
                        near_floor: visibility,
                        near_underside: visibility,
                        floor: tunnel.rail.y + TUNNEL_FLOOR,
                        cover: Cover {
                            underside: ceiling,
                            top: ceiling,
                        },
                        is_covered: true,
                    };
                    cells[cell] = roof.encode(visibility);
                    is_open = false;
                }
            }
        }
    }
    (!is_open).then_some(cells)
}

/// How much the trees hide the sky, and between which heights: their leaves, spread around each tree.
/// Empty without trees.
// shortcut: the trees of the next tiles are left out, so the shade can change a little along the edge of
// a tile in the middle of a wood. Plant a margin around the tiles if it is ever seen.
pub fn compute_canopies(trees: &[Tree]) -> Vec<SkyCell> {
    if trees.is_empty() {
        return Vec::new();
    }
    // Thickness, then the same times the heights of the top and of the bottom.
    let mut leaves = vec![Vec3::ZERO; SKY_CELLS_PER_SIDE * SKY_CELLS_PER_SIDE];
    let last_cell = Vec2::splat((SKY_CELLS_PER_SIDE - 1) as f32);
    for tree in trees {
        let volume = TAU / 3.0 * tree.radius * tree.radius * (tree.top - tree.bottom);
        let thickness = LEAF_DENSITY * volume / (CELL_SIZE * CELL_SIZE);
        // Shared between the middles of four cells.
        let position = (tree.place / CELL_SIZE - 0.5).clamp(Vec2::ZERO, last_cell);
        let first = position.floor().min(last_cell - 1.0);
        let progress = position - first;
        let cell = first.y as usize * SKY_CELLS_PER_SIDE + first.x as usize;
        for (index, share) in [
            (cell, (1.0 - progress.x) * (1.0 - progress.y)),
            (cell + 1, progress.x * (1.0 - progress.y)),
            (cell + SKY_CELLS_PER_SIDE, (1.0 - progress.x) * progress.y),
            (cell + SKY_CELLS_PER_SIDE + 1, progress.x * progress.y),
        ] {
            leaves[index] += Vec3::new(1.0, tree.top, tree.bottom) * (thickness * share);
        }
    }
    blur(leaves)
        .into_iter()
        .map(|leaves| {
            let thickness = leaves.x;
            if thickness <= 0.0 {
                return [0; 4];
            }
            [
                (thickness * THICKNESS_STEPS) as u16,
                (leaves.y / thickness * STEPS_PER_METRE) as u16,
                (leaves.z / thickness * STEPS_PER_METRE) as u16,
                0,
            ]
        })
        .collect()
}

/// Average over about 10 m around each cell, more in its middle.
fn blur(mut values: Vec<Vec3>) -> Vec<Vec3> {
    // From west to east, then from north to south.
    for stride in [1, SKY_CELLS_PER_SIDE] {
        let source = values.clone();
        for (index, value) in values.iter_mut().enumerate() {
            let place = index / stride % SKY_CELLS_PER_SIDE;
            let line = index - place * stride;
            let mut sum = Vec3::ZERO;
            let mut total_weight = 0.0;
            for other in
                place.saturating_sub(BLUR_REACH)..(place + BLUR_REACH + 1).min(SKY_CELLS_PER_SIDE)
            {
                let weight = (BLUR_REACH + 1 - other.abs_diff(place)) as f32;
                sum += source[line + other * stride] * weight;
                total_weight += weight;
            }
            *value = sum / total_weight;
        }
    }
    values
}

/// The cells of a square around one, itself included, and how many steps away they are.
pub(super) fn neighbours(cell: usize, reach: usize) -> impl Iterator<Item = (usize, usize)> {
    let (row, column) = (cell / SKY_CELLS_PER_SIDE, cell % SKY_CELLS_PER_SIDE);
    let around = move |middle: usize| {
        middle.saturating_sub(reach)..(middle + reach + 1).min(SKY_CELLS_PER_SIDE)
    };
    around(row).flat_map(move |other_row| {
        around(column).map(move |other_column| {
            (
                other_row * SKY_CELLS_PER_SIDE + other_column,
                other_row.abs_diff(row) + other_column.abs_diff(column),
            )
        })
    })
}

/// The shader only draws straight lines between the cells, which would show. A closed cell takes the
/// values of those around it, so that no light comes through the wall. Nothing far from any roof.
fn blend_neighbours(roofs: &BTreeMap<usize, RoofCell>, cell: usize) -> Option<RoofCell> {
    let own = roofs.get(&cell);
    let mut total_weight = 0.0;
    let mut blended = RoofCell {
        near_floor: 0.0,
        near_underside: 0.0,
        floor: 0.0,
        cover: Cover {
            underside: 0.0,
            top: 0.0,
        },
        is_covered: true,
    };
    for (neighbour, steps) in neighbours(cell, 1) {
        let Some(roof) = roofs.get(&neighbour) else {
            continue;
        };
        if own.is_some_and(|own| {
            (own.cover.underside - roof.cover.underside).abs() > LARGEST_ROOF_STEP
        }) {
            continue;
        }
        let weight = (4 >> steps) as f32;
        total_weight += weight;
        blended.near_floor += roof.near_floor * weight;
        blended.near_underside += roof.near_underside * weight;
        blended.floor += roof.floor * weight;
        blended.cover.underside += roof.cover.underside * weight;
        blended.cover.top += roof.cover.top * weight;
    }
    if total_weight <= 0.0 {
        return None;
    }
    blended.near_floor /= total_weight;
    blended.near_underside /= total_weight;
    if let Some(own) = own {
        blended.floor = own.floor;
        blended.cover = own.cover;
        blended.is_covered = own.is_covered;
    } else {
        blended.floor /= total_weight;
        blended.cover.underside /= total_weight;
        blended.cover.top /= total_weight;
    }
    Some(blended)
}

impl Cover {
    fn of(heights: &[f32]) -> Self {
        Self {
            underside: heights.iter().copied().fold(f32::INFINITY, f32::min),
            top: heights.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        }
    }

    fn with(self, other: Self) -> Self {
        Self {
            underside: self.underside.min(other.underside),
            top: self.top.max(other.top),
        }
    }
}

impl RoofCell {
    /// It hardly sees the sky.
    fn is_dark(&self) -> bool {
        self.near_floor.max(self.near_underside) < LEAST_VISIBILITY
    }

    fn encode(&self, ground_light: f32) -> SkyCell {
        let [near_floor, near_underside, ground_light] =
            [self.near_floor, self.near_underside, ground_light]
                .map(|share| (share.clamp(0.0, 1.0).sqrt() * 255.0).round() as u16);
        let Cover { underside, top } = self.cover;
        let [floor, encoded_underside] =
            [self.floor, underside].map(|height| (height * STEPS_PER_METRE).round() as u16);
        let half_thickness =
            ((top - underside) * 0.5 * THICKNESS_STEPS_PER_METRE).min(127.0) as u16;
        let covered = if self.is_covered { COVERED } else { 0 };
        [
            near_floor | (near_underside << 8),
            floor,
            encoded_underside,
            half_thickness | covered | (ground_light << 8),
        ]
    }
}

/// Nothing out of the tile.
pub(super) fn cell_at(place: Vec2) -> Option<usize> {
    let cell = (place / CELL_SIZE).floor();
    let is_inside =
        cell.cmpge(Vec2::ZERO).all() && cell.cmplt(Vec2::splat(SKY_CELLS_PER_SIDE as f32)).all();
    is_inside.then(|| cell.y as usize * SKY_CELLS_PER_SIDE + cell.x as usize)
}

pub(super) fn cell_center(cell: usize) -> Vec2 {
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
pub(super) struct ObstacleTree {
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

    /// Before `farthest` times the ray.
    pub(super) fn is_hit(&self, origin: Vec3, ray: Vec3, farthest: f32) -> bool {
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
            let exit = to_low.max(to_high).min_element().min(farthest);
            if entrance > exit {
                continue;
            }
            if node.triangle_count == 0 {
                waiting[waiting_count] = node.first;
                waiting[waiting_count + 1] = index + 1;
                waiting_count += 2;
            } else if self.triangles[node.first..node.first + node.triangle_count]
                .iter()
                .any(|triangle| hits_triangle(origin, ray, farthest, triangle))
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
fn hits_triangle(origin: Vec3, ray: Vec3, farthest: f32, triangle: &Triangle) -> bool {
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
        && distance < farthest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles.
    fn plate(low: Vec3, along: Vec3, across: Vec3) -> [Triangle; 2] {
        let [second, third] = [low + along, low + along + across];
        [[low, second, third], [low, third, low + across]]
    }

    fn cell_at(cells: &[SkyCell], position: Vec2) -> SkyCell {
        let place = (position / CELL_SIZE).floor();
        cells[place.y as usize * SKY_CELLS_PER_SIDE + place.x as usize]
    }

    /// Near the floor, near the underside, and of the light of the ground.
    fn shares_at(cells: &[SkyCell], position: Vec2) -> [f32; 3] {
        let [visibility, _, _, details] = cell_at(cells, position);
        [visibility & 255, visibility >> 8, details >> 8].map(stored_share)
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
        let cells = compute_cells(triangles, cover_count, &[], &[], |_| 3.0).unwrap();

        let middle = Vec2::splat(111.0);
        let [near_floor, near_underside, ground_light] = shares_at(&cells, middle);
        // The plate fills 91 % of the light from above at 3.5 m below its middle.
        assert!((near_floor - 0.1).abs() < 0.06, "{near_floor}");
        assert!(near_underside < near_floor);
        assert!((near_floor..0.5).contains(&ground_light), "{ground_light}");
        let [_, floor, underside, details] = cell_at(&cells, middle);
        assert_eq!([floor, underside, details & 255], [300, 800, COVERED]);
        let near_edge = shares_at(&cells, Vec2::new(101.0, 111.0))[0];
        assert!((0.3..0.6).contains(&near_edge), "{near_edge}");
        // Beside the plate, a part of the sky is hidden, but the rain falls.
        let beside = Vec2::new(97.0, 111.0);
        assert!((0.6..0.95).contains(&shares_at(&cells, beside)[0]));
        assert_eq!(cell_at(&cells, beside)[3] & COVERED, 0);
        for open_place in [Vec2::new(90.0, 111.0), Vec2::splat(505.0)] {
            assert_eq!(cell_at(&cells, open_place), OPEN_CELL);
        }
    }

    #[test]
    fn a_slab_over_the_tracks_is_dark_far_from_its_edges() {
        let low = Vec3::new(100.0, 8.0, 100.0);
        let slab = plate(low, Vec3::X * 100.0, Vec3::Z * 60.0).to_vec();
        let cells_with = |tracks: &[Vec2]| {
            compute_cells(slab.clone(), slab.len(), &[], tracks, |_| 3.0).unwrap()
        };
        let (middle, near_end) = (Vec2::new(151.0, 131.0), Vec2::new(108.0, 131.0));
        // Without a track, it could be a closed building.
        assert_eq!(cell_at(&cells_with(&[]), middle), OPEN_CELL);

        let cells = cells_with(&[middle]);
        let [near_floor, from_side, ground_light] = shares_at(&cells, middle);
        assert!(near_floor < 0.01, "{near_floor}");
        assert!((0.02..0.2).contains(&from_side), "{from_side}");
        assert!((0.001..0.1).contains(&ground_light), "{ground_light}");
        let brighter = shares_at(&cells, near_end);
        assert!(brighter[1] > from_side && brighter[2] > ground_light);
        // The rain does not fall there.
        assert_eq!(cell_at(&cells, middle)[3] & COVERED, COVERED);
        let area = DarkArea::around(&cells).unwrap();
        assert!(
            area.low.cmpgt(Vec2::splat(95.0)).all() && area.high.x < 205.0,
            "{area:?}"
        );
        assert_eq!(area.top, 8.0);

        let grid = SkyGrid {
            base: 50.0,
            cells,
            canopies: Vec::new(),
            dark_area: None,
        };
        assert!(grid.darkness(middle, 55.0) > 0.9);
        assert_eq!(grid.darkness(middle, 59.0), 0.0);
        assert_eq!(grid.darkness(Vec2::splat(20.0), 55.0), 0.0);
    }

    #[test]
    fn a_wood_is_darker_than_a_lone_tree() {
        let plane = |east: f32, south: f32| Tree {
            place: Vec2::new(east, south),
            bottom: 26.0,
            top: 34.0,
            radius: 4.6,
        };
        let mut trees: Vec<Tree> = (0..100)
            .map(|index| {
                plane(
                    500.0 + (index % 10) as f32 * 7.0,
                    500.0 + (index / 10) as f32 * 7.0,
                )
            })
            .collect();
        trees.push(plane(801.25, 101.25));
        let cells = compute_canopies(&trees);
        let light_at = |place| (-f32::from(cell_at(&cells, place)[0]) / THICKNESS_STEPS).exp();
        let in_wood = light_at(Vec2::splat(531.0));
        assert!((0.05..0.25).contains(&in_wood), "{in_wood}");
        let [_, top, bottom, _] = cell_at(&cells, Vec2::splat(531.0));
        assert!(top.abs_diff(3400) <= 1 && bottom.abs_diff(2600) <= 1);
        let under_tree = light_at(Vec2::new(801.0, 101.0));
        assert!((0.4..0.6).contains(&under_tree), "{under_tree}");
        assert_eq!(cell_at(&cells, Vec2::splat(300.0)), [0; 4]);
    }
}
