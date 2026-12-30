//! What the generators draw with: faces of named materials, merged into one mesh.

use std::sync::Arc;

use glam::{DVec2, DVec3, Vec3};

use crate::mesh::Vertex;

/// The same names and colours as in the models: `content/surfaces.ron` gives the relief of each name.
#[derive(Debug, PartialEq)]
pub struct StructureMaterial {
    pub name: &'static str,
    /// sRGB.
    pub color: [u8; 3],
    pub metallic: f32,
    pub roughness: f32,
    /// What upright faces are made of, where the shape knows how the rain runs on them.
    pub weathered: Option<&'static StructureMaterial>,
    /// The same for upper faces: a road, whose middle is the middle of the sheet.
    pub driven: Option<&'static StructureMaterial>,
    /// Metres along and down that one repetition of its sheet covers, for a scan. Without them, the sheet
    /// goes from the top of a wall to its foot.
    pub tile: Option<[f64; 2]>,
}

/// Metres of wall that a painted sheet covers, along it and at least down from its top.
const SHEET_SIZE: f64 = 8.0;

/// Where a point of a wall is on the sheets.
#[derive(Clone, Copy)]
pub struct WallPlace {
    /// Along the structure, and across it.
    pub along: [f64; 2],
    /// Level, along the structure.
    pub forward: DVec3,
}

type Locate = Arc<dyn Fn(DVec3) -> WallPlace + Send + Sync>;
type Top = Arc<dyn Fn(DVec3) -> f64 + Send + Sync>;

/// Triangles are counter-clockwise seen from outside.
#[derive(Default)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    /// One per material.
    pub parts: Vec<(&'static StructureMaterial, Vec<u32>)>,
    locate: Option<Locate>,
    /// Metres down that a sheet covers: the dirt of the top must not come back lower.
    sheet_height: f64,
    top: Option<Top>,
}

impl Shape {
    pub fn triangle_count(&self) -> usize {
        self.parts
            .iter()
            .map(|(_, indices)| indices.len() / 3)
            .sum()
    }

    /// For the walls that follow, until the next call: `locate` gives places along the structure, and
    /// `top` the height from which the rain runs down, over `wall_height` at most.
    pub fn weather(
        &mut self,
        locate: impl Fn(DVec3) -> WallPlace + Send + Sync + 'static,
        top: impl Fn(DVec3) -> f64 + Send + Sync + 'static,
        wall_height: f64,
    ) {
        self.sheet_height = wall_height.max(SHEET_SIZE);
        self.locate = Some(Arc::new(locate));
        self.top = Some(Arc::new(top));
    }

    /// The same walls, with another top.
    pub fn weather_from(&mut self, top: impl Fn(DVec3) -> f64 + Send + Sync + 'static) {
        self.top = Some(Arc::new(top));
    }

    /// The material of a face and the place of its corners on the sheet: to the right, then down.
    fn weathered(
        &self,
        material: &'static StructureMaterial,
        outline: &[DVec3],
        normal: DVec3,
    ) -> (&'static StructureMaterial, Vec<DVec2>) {
        const STEEPEST_SLOPE: f64 = 0.5;
        let plain = || (material, vec![DVec2::ZERO; outline.len()]);
        if let (Some(sheet), Some(locate), true) =
            (material.driven, &self.locate, normal.y > STEEPEST_SLOPE)
        {
            let places = outline.iter().map(|corner| {
                let [along, across] = locate(*corner).along;
                DVec2::new(across / SHEET_SIZE + 0.5, along / SHEET_SIZE)
            });
            return (sheet, places.collect());
        }
        let (Some(sheet), Some(locate), Some(top)) = (material.weathered, &self.locate, &self.top)
        else {
            return plain();
        };
        if normal.y.abs() > STEEPEST_SLOPE {
            return plain();
        }
        let places = outline.iter().map(|corner| {
            let place = locate(*corner);
            // A wall across the structure goes with the other coordinate.
            let is_across = normal.dot(place.forward).abs() > std::f64::consts::FRAC_1_SQRT_2;
            let along = place.along[usize::from(is_across)];
            let [length, height] = sheet.tile.unwrap_or([SHEET_SIZE, self.sheet_height]);
            DVec2::new(along / length, (top(*corner) - corner.y) / height)
        });
        (sheet, places.collect())
    }

    fn indices_of(&mut self, material: &'static StructureMaterial) -> &mut Vec<u32> {
        let known = self.parts.iter().position(|(known, _)| *known == material);
        let part = known.unwrap_or_else(|| {
            self.parts.push((material, Vec::new()));
            self.parts.len() - 1
        });
        &mut self.parts[part].1
    }

    /// An upper face whose corners have their own places on the sheet of its material.
    pub fn mapped_face(
        &mut self,
        material: &'static StructureMaterial,
        corners: [(DVec3, DVec2); 4],
    ) {
        for triangle in [[0, 1, 2], [0, 2, 3]] {
            let mut picked = triangle.map(|index: usize| corners[index]);
            let normal = |picked: &[(DVec3, DVec2); 3]| {
                (picked[1].0 - picked[0].0).cross(picked[2].0 - picked[0].0)
            };
            if normal(&picked).y < 0.0 {
                picked.swap(1, 2);
            }
            let up = normal(&picked);
            if up.length() > 1e-9 {
                let places = picked.map(|(_, place)| place);
                let corners = picked.map(|(corner, _)| corner);
                self.triangle(material, corners, [up.normalize(); 3], places);
            }
        }
    }

    /// A piece of a curved wall, whose corners go around it and have their own places on the sheet and
    /// their own normals.
    pub fn curved_face(
        &mut self,
        material: &'static StructureMaterial,
        corners: [DVec3; 4],
        places: [DVec2; 4],
        normals: [DVec3; 4],
    ) {
        for triangle in [[0, 1, 2], [0, 2, 3]] {
            let mut picked: [usize; 3] = triangle;
            let flat = |picked: [usize; 3]| area_vector(&picked.map(|index| corners[index]));
            if flat(picked).dot(normals[picked[0]]) < 0.0 {
                picked.swap(1, 2);
            }
            if flat(picked).length() > 1e-6 {
                self.triangle(
                    material,
                    picked.map(|index| corners[index]),
                    picked.map(|index| normals[index]),
                    picked.map(|index| places[index]),
                );
            }
        }
    }

    /// A flat convex face, seen from the side that `outward` points to. Corners that touch are merged,
    /// and nothing is left of a face without area.
    pub fn face(
        &mut self,
        material: &'static StructureMaterial,
        corners: &[DVec3],
        outward: DVec3,
    ) {
        const SMALLEST_SIDE: f64 = 0.0005;
        let mut outline: Vec<DVec3> = Vec::with_capacity(corners.len());
        for corner in corners {
            if outline
                .last()
                .is_none_or(|last| last.distance(*corner) > SMALLEST_SIDE)
            {
                outline.push(*corner);
            }
        }
        while outline.len() > 1 && outline[0].distance(outline[outline.len() - 1]) <= SMALLEST_SIDE
        {
            outline.pop();
        }
        if outline.len() < 3 {
            return;
        }
        if area_vector(&outline).dot(outward) < 0.0 {
            outline.reverse();
        }
        let whole_normal = area_vector(&outline).normalize_or_zero();
        let (material, places) = self.weathered(material, &outline, whole_normal);
        // A twisted face has one normal per triangle, or its light would not follow its shape.
        for index in 1..outline.len() - 1 {
            let corners = [0, index, index + 1];
            let triangle = corners.map(|corner| outline[corner]);
            let normal = area_vector(&triangle);
            if normal.length() < SMALLEST_SIDE * SMALLEST_SIDE {
                continue;
            }
            let normal = normal.normalize();
            self.triangle(
                material,
                triangle,
                [normal; 3],
                corners.map(|corner| places[corner]),
            );
        }
    }

    fn triangle(
        &mut self,
        material: &'static StructureMaterial,
        corners: [DVec3; 3],
        normals: [DVec3; 3],
        places: [DVec2; 3],
    ) {
        let first = self.vertices.len() as u32;
        for ((corner, normal), place) in corners.into_iter().zip(normals).zip(places) {
            self.vertices.push(Vertex {
                position: corner.as_vec3().to_array(),
                normal: normal.as_vec3().to_array(),
                texture_coordinates: place.as_vec2().to_array(),
                axis_offset: [0.0; 3],
                half_width: 0.0,
            });
        }
        self.indices_of(material)
            .extend([first, first + 1, first + 2]);
    }

    /// Between a convex outline and the same one farther. `ends` tells which of the two are visible.
    pub fn prism(
        &mut self,
        material: &'static StructureMaterial,
        outline: &[DVec3],
        direction: DVec3,
        ends: [bool; 2],
    ) {
        let far: Vec<DVec3> = outline.iter().map(|corner| *corner + direction).collect();
        self.solid(material, outline, &far, ends);
    }

    /// Between two convex outlines with as many corners.
    pub fn solid(
        &mut self,
        material: &'static StructureMaterial,
        near: &[DVec3],
        far: &[DVec3],
        ends: [bool; 2],
    ) {
        let center = middle(near).midpoint(middle(far));
        for index in 0..near.len() {
            let next = (index + 1) % near.len();
            let side = [near[index], near[next], far[next], far[index]];
            self.face(material, &side, middle(&side) - center);
        }
        for (outline, is_visible) in [near, far].into_iter().zip(ends) {
            if is_visible {
                self.face(material, outline, middle(outline) - center);
            }
        }
    }

    /// Along the axes, without the faces that point to the directions in `hidden`.
    pub fn block(
        &mut self,
        material: &'static StructureMaterial,
        low: DVec3,
        high: DVec3,
        hidden: &[DVec3],
    ) {
        for (axis, across, along) in [
            (DVec3::X, DVec3::Y, DVec3::Z),
            (DVec3::Y, DVec3::Z, DVec3::X),
            (DVec3::Z, DVec3::X, DVec3::Y),
        ] {
            for (outward, level) in [(-axis, low), (axis, high)] {
                if hidden.contains(&outward) {
                    continue;
                }
                let corner = |right: DVec3, up: DVec3| level * axis + right * across + up * along;
                let corners = [(low, low), (high, low), (high, high), (low, high)];
                self.face(
                    material,
                    &corners.map(|(right, up)| corner(right, up)),
                    outward,
                );
            }
        }
    }

    /// A round bar with smooth sides.
    pub fn cylinder(
        &mut self,
        material: &'static StructureMaterial,
        [from, to]: [DVec3; 2],
        radius: f64,
        side_count: usize,
        ends: [bool; 2],
    ) {
        let along = (to - from).normalize_or(DVec3::Y);
        let side = along.any_orthonormal_vector();
        let other_side = along.cross(side);
        let normals: Vec<DVec3> = (0..side_count)
            .map(|index| {
                let (sine, cosine) =
                    (std::f64::consts::TAU * index as f64 / side_count as f64).sin_cos();
                side * cosine + other_side * sine
            })
            .collect();
        for index in 0..side_count {
            let [first, second] = [normals[index], normals[(index + 1) % side_count]];
            let [low, next_low] = [first, second].map(|normal| from + normal * radius);
            let [high, next_high] = [first, second].map(|normal| to + normal * radius);
            let quad = [low, next_low, next_high, high];
            let (sheet, places) = self.weathered(material, &quad, first);
            for (corners, normals) in [
                ([0, 1, 2], [first, second, second]),
                ([0, 2, 3], [first, second, first]),
            ] {
                let places = corners.map(|corner: usize| places[corner]);
                self.triangle(sheet, corners.map(|corner| quad[corner]), normals, places);
            }
        }
        for (place, outward, is_visible) in [(from, -along, ends[0]), (to, along, ends[1])] {
            if is_visible {
                let ring: Vec<DVec3> = normals
                    .iter()
                    .map(|normal| place + *normal * radius)
                    .collect();
                self.face(material, &ring, outward);
            }
        }
    }

    pub fn bounds(&self) -> [Vec3; 2] {
        self.vertices.iter().fold(
            [Vec3::INFINITY, Vec3::NEG_INFINITY],
            |[low, high], vertex| {
                let position = Vec3::from(vertex.position);
                [low.min(position), high.max(position)]
            },
        )
    }

    pub fn triangles(&self) -> impl Iterator<Item = (&'static StructureMaterial, [Vertex; 3])> {
        self.parts.iter().flat_map(|(material, indices)| {
            indices.as_chunks::<3>().0.iter().map(|corners| {
                (
                    *material,
                    corners.map(|index| self.vertices[index as usize]),
                )
            })
        })
    }
}

pub fn middle(corners: &[DVec3]) -> DVec3 {
    corners.iter().sum::<DVec3>() / corners.len() as f64
}

/// Twice the area, towards the side from which the outline is counter-clockwise.
fn area_vector(outline: &[DVec3]) -> DVec3 {
    let first = outline[0];
    outline[1..]
        .windows(2)
        .map(|pair| (pair[0] - first).cross(pair[1] - first))
        .sum()
}
