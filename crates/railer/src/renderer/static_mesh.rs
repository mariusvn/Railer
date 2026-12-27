//! Meshes built by the game, such as the track, that never move once added.

use std::ops::Range;

use glam::{DVec3, Quat, Vec3};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use super::model::Vertex;

/// Single-sided, triangles counter-clockwise seen from outside.
pub struct StaticMesh {
    /// World position of the point the vertices are relative to.
    pub origin: DVec3,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub parts: Vec<StaticMeshPart>,
}

pub struct StaticMeshPart {
    pub index_range: Range<u32>,
    /// Linear colour.
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
}

pub struct UploadedStaticMesh {
    pub origin: DVec3,
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub parts: Vec<StaticMeshPart>,
    /// Relative to the origin.
    sphere_center: Vec3,
    sphere_radius: f32,
}

impl UploadedStaticMesh {
    /// Returns nothing for a mesh without triangles.
    pub fn new(device: &wgpu::Device, mesh: StaticMesh) -> Option<Self> {
        if mesh.vertices.is_empty() || mesh.indices.is_empty() {
            return None;
        }
        let positions = || {
            mesh.vertices
                .iter()
                .map(|vertex| Vec3::from(vertex.position))
        };
        let minimum = positions().fold(Vec3::INFINITY, Vec3::min);
        let maximum = positions().fold(Vec3::NEG_INFINITY, Vec3::max);
        let sphere_center = (minimum + maximum) * 0.5;
        let sphere_radius = positions()
            .map(|position| position.distance(sphere_center))
            .fold(0.0, f32::max);
        Some(Self {
            origin: mesh.origin,
            vertex_buffer: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("static mesh"),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            index_buffer: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("static mesh"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            }),
            parts: mesh.parts,
            sphere_center,
            sphere_radius,
        })
    }

    /// `camera_relative_origin` is the origin of the mesh.
    pub fn is_visible(&self, frustum: &Frustum, camera_relative_origin: Vec3) -> bool {
        frustum.touches_sphere(
            camera_relative_origin + self.sphere_center,
            self.sphere_radius,
        )
    }
}

/// The part of the world in view, relative to the camera. It has no far limit.
pub struct Frustum {
    /// They all go through the camera and point inwards.
    plane_normals: [Vec3; 5],
}

impl Frustum {
    pub fn new(orientation: Quat, vertical_field_of_view: f32, aspect_ratio: f32) -> Self {
        let half_height = vertical_field_of_view * 0.5;
        let half_width = (half_height.tan() * aspect_ratio).atan();
        let (height_sine, height_cosine) = half_height.sin_cos();
        let (width_sine, width_cosine) = half_width.sin_cos();
        Self {
            plane_normals: [
                Vec3::NEG_Z,
                Vec3::new(width_cosine, 0.0, -width_sine),
                Vec3::new(-width_cosine, 0.0, -width_sine),
                Vec3::new(0.0, height_cosine, -height_sine),
                Vec3::new(0.0, -height_cosine, -height_sine),
            ]
            .map(|normal| orientation * normal),
        }
    }

    fn touches_sphere(&self, center: Vec3, radius: f32) -> bool {
        self.plane_normals
            .iter()
            .all(|normal| normal.dot(center) >= -radius)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn only_spheres_out_of_view_are_culled() {
        // Looks east, 45 degrees up and down, and about 63 degrees to each side.
        let frustum = Frustum::new(Quat::from_rotation_y(-FRAC_PI_2), FRAC_PI_2, 2.0);

        assert!(frustum.touches_sphere(Vec3::new(5000.0, 0.0, 0.0), 1.0));
        assert!(frustum.touches_sphere(Vec3::new(10.0, 9.0, 0.0), 0.1));
        assert!(frustum.touches_sphere(Vec3::new(10.0, 0.0, -19.0), 0.1));
        assert!(frustum.touches_sphere(Vec3::new(10.0, 12.0, 0.0), 2.0));
        assert!(frustum.touches_sphere(Vec3::new(-3.0, 0.0, 0.0), 5.0));

        assert!(!frustum.touches_sphere(Vec3::new(10.0, 12.0, 0.0), 0.1));
        assert!(!frustum.touches_sphere(Vec3::new(10.0, 0.0, 22.0), 0.1));
        assert!(!frustum.touches_sphere(Vec3::new(-3.0, 0.0, 0.0), 1.0));
    }
}
