//! Pictures of a structure without the game nor a graphics card: flat colours, the sun and its shadow.
//! To judge a shape, not the materials.

use std::collections::HashMap;

use glam::dcamera::rh::proj::directx::{orthographic, perspective};
use glam::dcamera::rh::view::look_at_mat4;
use glam::{DVec2, DVec3, DVec4, Vec3};
use railer_sim::format::structure::{Carried, Structure};

use super::{StructureNode, shape::StructureMaterial};

/// What faces the wrong way shows in this colour: there is a hole in front of it.
const WRONG_SIDE: [f32; 3] = [1.0, 0.0, 1.0];
const SKY: [f32; 3] = [0.55, 0.68, 0.82];
const SHADOW_SIZE: usize = 1000;

pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// sRGB, row by row from the top.
    pub pixels: Vec<[u8; 3]>,
    /// How many show the back of a face.
    pub wrong_side_count: usize,
}

pub struct View {
    pub eye: DVec3,
    pub target: DVec3,
    /// Vertical, in degrees.
    pub field_of_view: f64,
}

pub struct Triangle {
    corners: [DVec3; 3],
    normals: [DVec3; 3],
    /// Linear.
    color: [f32; 3],
    /// Name of its material, then the places of its corners on the sheet of that material.
    sheet: Option<(&'static str, [DVec2; 3])>,
    /// Such as the ground, which has no inside.
    has_two_sides: bool,
}

/// Those of one level of detail.
pub fn triangles_of(nodes: &[StructureNode], level: usize) -> Vec<Triangle> {
    let mut triangles = Vec::new();
    for node in nodes {
        let transform = node.transform.as_dmat4();
        for (material, corners) in node.levels[level].triangles() {
            triangles.push(Triangle {
                corners: corners.map(|vertex| {
                    transform.transform_point3(Vec3::from(vertex.position).as_dvec3())
                }),
                normals: corners.map(|vertex| {
                    transform.transform_vector3(Vec3::from(vertex.normal).as_dvec3())
                }),
                color: linear_color(material),
                sheet: Some((
                    material.name,
                    corners.map(|vertex| glam::Vec2::from(vertex.texture_coordinates).as_dvec2()),
                )),
                has_two_sides: false,
            });
        }
    }
    triangles
}

/// A flat quadrilateral of the surroundings, seen from both sides.
fn plane(corners: [DVec3; 4], color: [f32; 3]) -> [Triangle; 2] {
    let normal = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .normalize();
    let normal = if normal.y < 0.0 { -normal } else { normal };
    [[0, 1, 2], [0, 2, 3]].map(|triangle| Triangle {
        corners: triangle.map(|index| corners[index]),
        normals: [normal; 3],
        color,
        sheet: None,
        has_two_sides: true,
    })
}

const GRASS: [f32; 3] = [0.16, 0.19, 0.08];
const BALLAST: [f32; 3] = [0.20, 0.18, 0.16];
const RAIL: [f32; 3] = [0.10, 0.05, 0.03];
const ASPHALT: [f32; 3] = [0.09, 0.09, 0.085];

/// A level band along a direction. `width` is across it.
fn band(
    center: DVec3,
    direction: DVec3,
    [length, width]: [f64; 2],
    color: [f32; 3],
) -> [Triangle; 2] {
    let along = direction.normalize() * length / 2.0;
    let across = DVec3::Y.cross(direction.normalize()) * width / 2.0;
    plane(
        [
            center - along - across,
            center + along - across,
            center + along + across,
            center - along + across,
        ],
        color,
    )
}

fn track(center: DVec3, direction: DVec3) -> Vec<Triangle> {
    let across = DVec3::Y.cross(direction.normalize());
    let mut triangles: Vec<Triangle> =
        band(center - DVec3::Y * 0.2, direction, [90.0, 3.4], BALLAST).into();
    for side in [-0.75, 0.75] {
        triangles.extend(band(center + across * side, direction, [90.0, 0.08], RAIL));
    }
    triangles
}

/// The ground, the road and the tracks that the structure is made for.
pub fn surroundings(structure: &Structure) -> Vec<Triangle> {
    let line = |skew: f64| DVec3::new(1.0, 0.0, skew.to_radians().tan());
    let ground = |height: f64| band(DVec3::Y * height, DVec3::Z, [160.0, 160.0], GRASS);
    let mut triangles = Vec::new();
    match structure {
        Structure::Bridge(bridge) => {
            let below = bridge.foot + 1.0;
            triangles.extend(ground(below));
            let direction = line(bridge.skew_degrees[0]);
            if matches!(bridge.carries, Carried::Track) {
                let road = DVec3::Y * (below + 0.03);
                triangles.extend(band(road, direction, [120.0, 4.0], ASPHALT));
                triangles.extend(track(DVec3::ZERO, DVec3::Z));
            } else {
                for side in [-2.0, 2.0] {
                    triangles.extend(track(DVec3::new(0.0, 0.3, side), direction));
                }
            }
        }
        Structure::LevelCrossing(crossing) => {
            triangles.extend(ground(-0.6));
            for crossed in &crossing.tracks {
                let center = DVec3::new(0.0, crossed.height, crossed.forward);
                triangles.extend(track(center, line(crossed.skew_degrees)));
            }
        }
        Structure::RetainingWall(wall) => triangles.extend(ground(wall.foot + 1.0)),
        Structure::TunnelPortal(portal) => {
            triangles.extend(ground(portal.foot + 0.9));
            triangles.extend(track(DVec3::ZERO, DVec3::Z));
        }
        Structure::Tunnel(_) => triangles.extend(track(DVec3::ZERO, DVec3::Z)),
    }
    triangles
}

pub fn linear_color(material: &StructureMaterial) -> [f32; 3] {
    to_linear(material.color)
}

fn to_linear(color: [u8; 3]) -> [f32; 3] {
    color.map(|channel| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    })
}

/// Depths seen by an eye, for the picture and for the shadow of the sun.
struct DepthImage {
    width: usize,
    height: usize,
    depths: Vec<f64>,
}

impl DepthImage {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            depths: vec![f64::INFINITY; width * height],
        }
    }

    /// Calls `paint` with the place of each pixel where the triangle is in front, and the shares of its
    /// corners.
    fn draw(&mut self, corners: [DVec4; 3], mut paint: impl FnMut(usize, [f64; 3])) {
        const NEAREST: f64 = 0.05;
        if corners.iter().all(|corner| corner.w >= NEAREST) {
            return self.draw_in_front(corners, paint);
        }
        // What is left in front of the eye, with its shares of the corners.
        let whole = [DVec3::X, DVec3::Y, DVec3::Z];
        let mut left: Vec<(DVec4, DVec3)> = Vec::new();
        for index in 0..3 {
            let next = (index + 1) % 3;
            let (here, there) = (corners[index], corners[next]);
            if here.w >= NEAREST {
                left.push((here, whole[index]));
            }
            if (here.w >= NEAREST) != (there.w >= NEAREST) {
                let share = (NEAREST - here.w) / (there.w - here.w);
                left.push((
                    here.lerp(there, share),
                    whole[index].lerp(whole[next], share),
                ));
            }
        }
        for index in 1..left.len().saturating_sub(1) {
            let piece = [left[0], left[index], left[index + 1]];
            self.draw_in_front(piece.map(|(corner, _)| corner), |place, shares| {
                let whole: DVec3 = piece
                    .iter()
                    .zip(shares)
                    .map(|((_, corner), share)| *corner * share)
                    .sum();
                paint(place, whole.to_array());
            });
        }
    }

    fn draw_in_front(&mut self, corners: [DVec4; 3], mut paint: impl FnMut(usize, [f64; 3])) {
        let points = corners.map(|corner| {
            DVec3::new(
                (corner.x / corner.w * 0.5 + 0.5) * self.width as f64,
                (0.5 - corner.y / corner.w * 0.5) * self.height as f64,
                corner.z / corner.w,
            )
        });
        let edge = |from: DVec3, to: DVec3, x: f64, y: f64| {
            (to.x - from.x) * (y - from.y) - (to.y - from.y) * (x - from.x)
        };
        let area = edge(points[0], points[1], points[2].x, points[2].y);
        if area.abs() < 1e-9 {
            return;
        }
        let range = |axis: usize, size: usize| {
            let values = points.map(|point| point[axis]);
            let low = values.into_iter().fold(f64::MAX, f64::min).max(0.0) as usize;
            let high = values.into_iter().fold(f64::MIN, f64::max).max(0.0) as usize;
            low..(high + 1).min(size)
        };
        for row in range(1, self.height) {
            for column in range(0, self.width) {
                let (x, y) = (column as f64 + 0.5, row as f64 + 0.5);
                let shares = [(1, 2), (2, 0), (0, 1)]
                    .map(|(from, to)| edge(points[from], points[to], x, y) / area);
                if shares.iter().any(|share| *share < 0.0) {
                    continue;
                }
                let depth: f64 = (0..3).map(|index| shares[index] * points[index].z).sum();
                let place = row * self.width + column;
                if depth < self.depths[place] {
                    self.depths[place] = depth;
                    // Shares on the triangle, not on the picture.
                    let weights = [0, 1, 2].map(|index| shares[index] / corners[index].w);
                    let sum: f64 = weights.iter().sum();
                    paint(place, weights.map(|weight| weight / sum));
                }
            }
        }
    }
}

/// Pictures of the painted sheets, by the name of their material.
pub type Sheets = HashMap<String, image::RgbImage>;

fn sheet_color(sheet: &image::RgbImage, place: DVec2) -> [f32; 3] {
    let size = DVec2::new(f64::from(sheet.width()), f64::from(sheet.height()));
    let pixel = (place.rem_euclid(DVec2::ONE) * size).min(size - 1.0);
    to_linear(sheet.get_pixel(pixel.x as u32, pixel.y as u32).0)
}

pub fn draw(
    triangles: &[Triangle],
    sheets: &Sheets,
    view: &View,
    [width, height]: [usize; 2],
) -> Picture {
    let sun = DVec3::new(0.55, 0.75, -0.4).normalize();
    let (low, high) = triangles.iter().flat_map(|triangle| triangle.corners).fold(
        (DVec3::INFINITY, DVec3::NEG_INFINITY),
        |(low, high), corner| (low.min(corner), high.max(corner)),
    );
    let center = low.midpoint(high);
    let radius = low.distance(high) / 2.0;
    let from_sun = orthographic(-radius, radius, -radius, radius, 0.0, 2.0 * radius)
        * look_at_mat4(center + sun * radius, center, DVec3::Y);
    let mut shadow = DepthImage::new(SHADOW_SIZE, SHADOW_SIZE);
    for triangle in triangles {
        let corners = triangle.corners.map(|corner| from_sun * corner.extend(1.0));
        shadow.draw(corners, |_, _| {});
    }

    let aspect_ratio = width as f64 / height as f64;
    let camera = perspective(view.field_of_view.to_radians(), aspect_ratio, 0.1, 2000.0)
        * look_at_mat4(view.eye, view.target, DVec3::Y);
    let mut image = DepthImage::new(width, height);
    let mut colors = vec![SKY; width * height];
    let mut is_wrong_side = vec![false; width * height];
    for triangle in triangles {
        let [first, second, third] = triangle.corners;
        let towards_eye = (second - first).cross(third - first).dot(view.eye - first) > 0.0;
        let is_wrong = !towards_eye && !triangle.has_two_sides;
        // Behind the face of another part that touches it.
        let away = if is_wrong {
            (triangle.corners[0] - view.eye).normalize() * 0.02
        } else {
            DVec3::ZERO
        };
        let corners = triangle
            .corners
            .map(|corner| camera * (corner + away).extend(1.0));
        image.draw(corners, |place, shares| {
            is_wrong_side[place] = is_wrong;
            if is_wrong {
                colors[place] = WRONG_SIDE;
                return;
            }
            let mix = |values: [DVec3; 3]| -> DVec3 {
                values
                    .into_iter()
                    .zip(shares)
                    .map(|(value, share)| value * share)
                    .sum()
            };
            let (position, normal) = (mix(triangle.corners), mix(triangle.normals).normalize());
            let towards_sun = normal.dot(sun).max(0.0);
            let seen = from_sun * (position + normal * 0.03).extend(1.0);
            let shadow_place = [(seen.x * 0.5 + 0.5), (0.5 - seen.y * 0.5)]
                .map(|share| ((share * SHADOW_SIZE as f64) as usize).min(SHADOW_SIZE - 1));
            let nearest = shadow.depths[shadow_place[1] * SHADOW_SIZE + shadow_place[0]];
            let is_lit = seen.z < nearest + 0.002;
            let sky = 0.32 + 0.16 * normal.y;
            let light = sky + if is_lit { 0.95 * towards_sun } else { 0.0 };
            let painted = triangle.sheet.and_then(|(name, places)| {
                let place = places.into_iter().zip(shares);
                let place = place.map(|(place, share)| place * share).sum();
                Some(sheet_color(sheets.get(name)?, place))
            });
            colors[place] = painted
                .unwrap_or(triangle.color)
                .map(|channel| channel * light as f32);
        });
    }
    let pixels = colors
        .iter()
        .map(|color| {
            color.map(|channel| (channel.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8)
        })
        .collect();
    Picture {
        width,
        height,
        pixels,
        wrong_side_count: is_wrong_side.iter().filter(|is_wrong| **is_wrong).count(),
    }
}
