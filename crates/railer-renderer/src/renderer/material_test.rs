//! White spheres under a uniform light, which must disappear into the background: otherwise the
//! lighting creates or loses energy. From matt to polished, plastic below and metal above.

use std::f32::consts::{PI, TAU};

use glam::{DVec3, Mat4, Vec3};

use super::model::Material;
use crate::scene::Camera;
use railer_scenery::mesh::{StaticMesh, StaticMeshPart, Vertex};

const ROW_COUNT: u32 = 24;
const COLUMN_COUNT: u32 = 48;
const SPHERES_PER_ROW: u32 = 6;
const DISTANCE_TO_CAMERA: f32 = 6.0;
const RADIUS: f32 = 0.45;

pub fn build_sphere() -> StaticMesh {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for row in 0..=ROW_COUNT {
        let (sine, cosine) = (PI * row as f32 / ROW_COUNT as f32).sin_cos();
        for column in 0..=COLUMN_COUNT {
            let azimuth = TAU * column as f32 / COLUMN_COUNT as f32;
            let normal = Vec3::new(sine * azimuth.cos(), cosine, -sine * azimuth.sin());
            vertices.push(Vertex {
                position: (normal * RADIUS).to_array(),
                normal: normal.to_array(),
                texture_coordinates: [0.0; 2],
                axis_offset: [0.0; 3],
                half_width: 0.0,
            });
            if row < ROW_COUNT && column < COLUMN_COUNT {
                let corner = row * (COLUMN_COUNT + 1) + column;
                let below = corner + COLUMN_COUNT + 1;
                indices.extend([corner, below, below + 1, corner, below + 1, corner + 1]);
            }
        }
    }
    let index_range = 0..indices.len() as u32;
    StaticMesh {
        origin: DVec3::ZERO,
        vertices,
        indices,
        parts: vec![StaticMeshPart {
            index_range,
            base_color: [1.0; 3],
            metallic: 0.0,
            roughness: 1.0,
            night_luminance: 0.0,
            casts_shadow: false,
            surface: None,
        }],
    }
}

/// In front of the camera, relative to it.
pub fn place_spheres(camera: &Camera) -> impl Iterator<Item = (Mat4, Material)> {
    let orientation = camera.orientation();
    (0..SPHERES_PER_ROW * 2).map(move |index| {
        let column = (index % SPHERES_PER_ROW) as f32;
        let row = (index / SPHERES_PER_ROW) as f32;
        let last_column = (SPHERES_PER_ROW - 1) as f32;
        let center = Vec3::new(column - last_column * 0.5, row - 0.5, -DISTANCE_TO_CAMERA);
        let material = Material {
            base_color: [1.0; 4],
            metallic: row,
            roughness: column / last_column,
            emitted_luminance: 0.0,
            double_sided: false,
            is_glass: false,
            surface: None,
        };
        (Mat4::from_translation(orientation * center), material)
    })
}
