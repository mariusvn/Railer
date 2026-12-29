//! Meshes built by the game, such as the track, that never move once added.

use glam::{DVec3, Mat3, Quat, Vec3, Vec4};

use super::geometry_store::{GeometryStore, StoredGeometry};
use railer_scenery::mesh::{PreparedMesh, StaticMeshPart, TrackPart};
use railer_scenery::terrain::TileCoordinates;

/// Meshes that are replaced together.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StaticMeshGroup {
    /// With its platforms and its catenary.
    Track,
    Buildings,
}

pub const STATIC_MESH_GROUP_COUNT: usize = 2;

/// Meshes of a group that are shown, hidden and removed together.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct MeshBatch {
    pub tile: TileCoordinates,
    pub is_detailed: bool,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum BatchKey {
    Tile(MeshBatch),
    Track(TrackPart),
}

pub struct UploadedStaticMesh {
    pub batch: Option<BatchKey>,
    pub origin: DVec3,
    pub geometry: StoredGeometry,
    /// Among the material textures.
    pub texture: u32,
    pub parts: Vec<UploadedPart>,
    /// Sphere around the vertices, relative to the origin.
    pub sphere_center: Vec3,
    pub sphere_radius: f32,
}

pub struct UploadedPart {
    pub description: StaticMeshPart,
    /// Contains wires or rails, widened when they are less than one pixel wide.
    pub is_thin: bool,
}

impl UploadedStaticMesh {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        geometry_store: &mut GeometryStore,
        prepared: PreparedMesh,
        texture: u32,
        batch: Option<BatchKey>,
    ) -> Self {
        let PreparedMesh {
            mesh,
            sphere_center,
            sphere_radius,
            are_parts_thin,
        } = prepared;
        Self {
            batch,
            origin: mesh.origin,
            geometry: geometry_store.add(device, queue, &mesh.vertices, &mesh.indices),
            texture,
            parts: mesh
                .parts
                .into_iter()
                .zip(are_parts_thin)
                .map(|(description, is_thin)| UploadedPart {
                    description,
                    is_thin,
                })
                .collect(),
            sphere_center,
            sphere_radius,
        }
    }
}

/// A part of the world, relative to the camera.
pub struct Frustum {
    /// Unit normals pointing inwards, and the distance from the camera to each plane, positive when
    /// the camera is inside.
    planes: [(Vec3, f32); 5],
}

impl Frustum {
    /// What a camera sees, without a far limit.
    pub fn new(orientation: Quat, vertical_field_of_view: f32, aspect_ratio: f32) -> Self {
        let half_height = vertical_field_of_view * 0.5;
        let half_width = (half_height.tan() * aspect_ratio).atan();
        let (height_sine, height_cosine) = half_height.sin_cos();
        let (width_sine, width_cosine) = half_width.sin_cos();
        Self {
            planes: [
                Vec3::NEG_Z,
                Vec3::new(width_cosine, 0.0, -width_sine),
                Vec3::new(-width_cosine, 0.0, -width_sine),
                Vec3::new(0.0, height_cosine, -height_sine),
                Vec3::new(0.0, -height_cosine, -height_sine),
            ]
            .map(|normal| (orientation * normal, 0.0)),
        }
    }

    /// A box around `center`. `axes` holds its right, its up and the direction to the sun, as unit
    /// columns. It has no limit towards the sun, so that nothing casting a shadow is missed.
    pub fn orthographic(axes: Mat3, center: Vec3, half_extents: Vec3) -> Self {
        Self {
            planes: [
                (axes.x_axis, half_extents.x),
                (-axes.x_axis, half_extents.x),
                (axes.y_axis, half_extents.y),
                (-axes.y_axis, half_extents.y),
                (axes.z_axis, half_extents.z),
            ]
            .map(|(normal, half_extent)| (normal, half_extent - normal.dot(center))),
        }
    }

    /// For a shader: the normals, and the distances in the fourth components.
    pub fn planes(&self) -> [Vec4; 5] {
        self.planes
            .map(|(normal, distance)| normal.extend(distance))
    }

    pub fn touches_sphere(&self, center: Vec3, radius: f32) -> bool {
        self.planes
            .iter()
            .all(|(normal, distance)| normal.dot(center) + distance >= -radius)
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
