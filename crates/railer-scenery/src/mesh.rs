//! Meshes built by the game, such as the track, and what they are made of. The renderer only uploads them:
//! any thread can build them, without a graphics card.

mod surface;

use std::hash::{Hash, Hasher};
use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec3};
use railer_sim::format::track::{PlatformId, SegmentId};

pub use surface::{LARGEST_RELIEF, SURFACE_NAMES, Surface, surface_index};

/// Metres of rail that its texture covers.
pub const RAIL_PERIOD: f64 = 5.0;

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

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Of the base colour texture. In static meshes, metres on the surface, see `Surface::record`.
    pub texture_coordinates: [f32; 2],
    /// From the axis of a thin object, such as a wire or a rail, to this vertex. The object is
    /// widened around its axis when it would be less than one pixel wide.
    pub axis_offset: [f32; 3],
    /// Metres, half the width of the thin object. Zero for anything else.
    pub half_width: f32,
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
    pub mesh: StaticMesh,
    /// Relative to the origin.
    pub sphere_center: Vec3,
    pub sphere_radius: f32,
    /// One per part.
    pub are_parts_thin: Vec<bool>,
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

/// A stretch of track. Positions are relative to its origin.
pub struct BedChunk {
    pub origin: DVec3,
    pub vertices: Vec<BedVertex>,
    /// Counter-clockwise seen from above.
    pub indices: Vec<u32>,
    pub sleepers: Vec<Sleeper>,
    /// Slices of ballast around the rails of a track that lies on the sleepers of another one, in a
    /// switch.
    pub shared_slices: Vec<Sleeper>,
}

impl Hash for BedChunk {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Self {
            origin,
            vertices,
            indices,
            sleepers,
            shared_slices,
        } = self;
        origin.to_array().map(f64::to_bits).hash(state);
        bytemuck::cast_slice::<BedVertex, u8>(vertices).hash(state);
        indices.hash(state);
        bytemuck::cast_slice::<Sleeper, u8>(sleepers).hash(state);
        bytemuck::cast_slice::<Sleeper, u8>(shared_slices).hash(state);
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct BedVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Metres to the left of the middle of the track, and along it.
    pub track_position: [f32; 2],
    /// Right and left ends of the sleepers around, and half of the gap between their two blocks.
    pub sleeper: [f32; 3],
}

/// A sleeper, and the slice of ballast around it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Sleeper {
    pub position: [f32; 3],
    /// Place of the origin of its chunk, set by the drawer.
    pub chunk: u32,
    /// Quaternion, from track axes to the world.
    pub orientation: [f32; 4],
    /// To the left of the middle of the track, like the next two.
    pub right_end: f32,
    pub left_end: f32,
    /// Middle of the other track of a switch, or `NO_NEIGHBOUR`.
    pub neighbour_offset: f32,
    /// Along the track, like `BedVertex::track_position`.
    pub distance: f32,
}

impl Sleeper {
    /// Metres. Too far for the stones to care.
    pub const NO_NEIGHBOUR: f32 = 1000.0;
}
