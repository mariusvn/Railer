//! Meshes built by the game, such as the track, that never move once added.

use std::hash::{Hash, Hasher};
use std::ops::Range;

use glam::{DVec3, Mat3, Quat, Vec3, Vec4};
use railer_sim::format::track::{PlatformId, SegmentId};

use super::geometry_store::{GeometryStore, StoredGeometry};
use super::model::Vertex;
use super::model_surfaces::Surface;
use crate::terrain::TileCoordinates;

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

/// What is replaced at once in the track, with its blades and its ballast.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum TrackPart {
    /// About 1 km of a segment, numbered from its start, see `track_mesh::block_range`.
    Segment {
        segment: SegmentId,
        block: u32,
    },
    Platform(PlatformId),
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum BatchKey {
    Tile(MeshBatch),
    Track(TrackPart),
}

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
    /// Lit from inside at night: luminance of a white surface under the same light, in cd/m2.
    pub night_luminance: f32,
    /// False for wires: too thin for the shadow map, they would only make it flicker.
    pub casts_shadow: bool,
    /// Put at the place that the texture coordinates give.
    pub surface: Option<Surface>,
}

// To tell two versions of a mesh apart.
impl Hash for StaticMesh {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Self {
            origin,
            vertices,
            indices,
            parts,
        } = self;
        origin.to_array().map(f64::to_bits).hash(state);
        bytemuck::cast_slice::<Vertex, u8>(vertices).hash(state);
        indices.hash(state);
        parts.hash(state);
    }
}

impl Hash for StaticMeshPart {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Self {
            index_range,
            base_color: [red, green, blue],
            metallic,
            roughness,
            night_luminance,
            casts_shadow,
            surface,
        } = self;
        (index_range, casts_shadow).hash(state);
        [red, green, blue, metallic, roughness, night_luminance]
            .map(|value| value.to_bits())
            .hash(state);
        surface.map(|surface| surface.record(true)).hash(state);
    }
}

impl Hash for PreparedMesh {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.mesh.hash(state);
    }
}

/// A mesh and what the renderer has to know about it, which any thread can find.
pub struct PreparedMesh {
    mesh: StaticMesh,
    /// Relative to the origin.
    sphere_center: Vec3,
    sphere_radius: f32,
    /// One per part.
    are_parts_thin: Vec<bool>,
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

impl PreparedMesh {
    /// Returns nothing for a mesh without triangles.
    pub fn new(mesh: StaticMesh) -> Option<Self> {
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
        let are_parts_thin = mesh
            .parts
            .iter()
            .map(|part| {
                let range = &part.index_range;
                mesh.indices[range.start as usize..range.end as usize]
                    .iter()
                    .any(|&index| mesh.vertices[index as usize].half_width > 0.0)
            })
            .collect();
        Some(Self {
            mesh,
            sphere_center,
            sphere_radius,
            are_parts_thin,
        })
    }

    pub fn byte_count(&self) -> u64 {
        (size_of_val(self.mesh.vertices.as_slice()) + size_of_val(self.mesh.indices.as_slice()))
            as u64
    }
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
