//! Rails, sleepers, ballast and catenary, generated from the track. Shapes are drawn in track
//! axes: X left, Y up from the top of the rails, Z forward.

use std::f64::consts::TAU;

use glam::{DVec2, DVec3, Vec3};
use railer_sim::format::track::{NodeKind, SegmentEnd, SegmentId, TrackFile};
use railer_sim::track::{SegmentGeometry, Track, TrackPose};

use crate::renderer::{StaticMesh, StaticMeshPart, Vertex};

/// Each mesh covers this length of track, so that the renderer can skip those out of view.
const CHUNK_LENGTH: f64 = 100.0;
/// On a 500 m curve, a chord of this length stays within 2 mm of the rail.
const SWEEP_STEP: f64 = 2.5;
const ROD_SIDE_COUNT: usize = 6;

const RAIL_CENTRE_OFFSET: f64 = 0.7535;
const RAIL_HEAD_HALF_WIDTH: f64 = 0.036;
/// Half of the 60E1 rail, simplified, from the middle of its top down to its foot.
const HALF_RAIL_PROFILE: [(f64, f64); 7] = [
    (0.026, 0.0),
    (RAIL_HEAD_HALF_WIDTH, -0.014),
    (0.036, -0.038),
    (0.008, -0.051),
    (0.008, -0.140),
    (0.075, -0.160),
    (0.075, -0.172),
];
/// Directions the polished surface faces at the first two points of the profile. The top is slightly
/// rounded and its corner turns to vertical, which spreads the reflections.
const RAIL_CROWN_NORMAL: DVec2 = DVec2::new(0.087, 0.996);
const RAIL_CORNER_NORMAL: DVec2 = DVec2::new(0.94, 0.34);

const SLEEPER_SPACING: f64 = 0.6;
const SLEEPER_HALF_LENGTH: f64 = 1.3;
const SLEEPER_HALF_WIDTH: f64 = 0.145;
const SLEEPER_TOP: f64 = -0.18;
const SLEEPER_BOTTOM: f64 = -0.40;

/// Half of the ballast bed, from its top edge down to the ground.
const BALLAST_TOP: DVec2 = DVec2::new(1.75, -0.215);
pub const BALLAST_FOOT: DVec2 = DVec2::new(2.55, -0.75);

const CONTACT_WIRE_HEIGHT: f64 = 5.5;
const CONTACT_WIRE_RADIUS: f64 = 0.0062;
const CATENARY_WIRE_RADIUS: f64 = 0.007;
/// Between the two wires at a mast, and halfway to the next one.
const WIRE_SPACING_AT_MAST: f64 = 1.4;
const WIRE_SPACING_AT_MIDDLE: f64 = 0.35;
/// The contact wire zigzags to wear the pantograph evenly.
const WIRE_STAGGER: f64 = 0.2;
const LONGEST_SPAN: f64 = 54.0;
const WIRE_PIECES_PER_SPAN: usize = 12;
// shortcut: plain box masts, to be replaced by a text-to-cad model made from photos of the line.
const MAST_OFFSET: f64 = 3.1;
const MAST_HALF_WIDTH: f64 = 0.12;
const MAST_TOP: f64 = 7.4;
/// A mast needs this much room from the middle of any other track.
const MAST_CLEARANCE: f64 = 2.6;

pub struct Material {
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub casts_shadow: bool,
}

const POLISHED_STEEL: Material = Material {
    base_color: [0.56, 0.55, 0.54],
    metallic: 1.0,
    roughness: 0.25,
    casts_shadow: true,
};
const RUSTY_STEEL: Material = Material {
    base_color: [0.16, 0.085, 0.05],
    metallic: 0.0,
    roughness: 0.85,
    casts_shadow: true,
};
const CONCRETE: Material = Material {
    base_color: [0.42, 0.40, 0.37],
    metallic: 0.0,
    roughness: 0.9,
    casts_shadow: true,
};
const BALLAST: Material = Material {
    base_color: [0.25, 0.225, 0.20],
    metallic: 0.0,
    roughness: 0.95,
    casts_shadow: true,
};
const COPPER: Material = Material {
    base_color: [0.35, 0.20, 0.13],
    metallic: 0.6,
    roughness: 0.5,
    casts_shadow: false,
};
const GALVANISED_STEEL: Material = Material {
    base_color: [0.38, 0.39, 0.39],
    metallic: 0.3,
    roughness: 0.6,
    casts_shadow: true,
};

/// Two tracks that leave a switch side by side: their sleepers would overlap.
struct SwitchBranches {
    through: SegmentEnd,
    diverging: SegmentEnd,
}

pub fn build_track_meshes(file: &TrackFile, track: &Track) -> Vec<StaticMesh> {
    let switches: Vec<SwitchBranches> = file
        .nodes
        .iter()
        .filter_map(|node| match node.kind {
            NodeKind::Switch {
                through, diverging, ..
            } => Some(SwitchBranches { through, diverging }),
            _ => None,
        })
        .collect();
    let track_points: Vec<(SegmentId, DVec3)> = track
        .segments()
        .flat_map(|(id, segment)| {
            distances(0.0, segment.length(), 5.0)
                .map(move |distance| (id, segment.pose_at(distance).position))
        })
        .collect();

    let mut meshes = Vec::new();
    for (id, segment) in track.segments() {
        let chunk_count = (segment.length() / CHUNK_LENGTH).ceil().max(1.0);
        let chunk_length = segment.length() / chunk_count;
        for chunk in 0..chunk_count as usize {
            let start = chunk as f64 * chunk_length;
            let end = start + chunk_length;
            let mut builder = MeshBuilder::new(segment.pose_at(start).position);
            add_rails_and_ballast(&mut builder, segment, start, end);
            add_sleepers(&mut builder, track, &switches, id, segment, start, end);
            meshes.push(builder.finish());
        }
        meshes.extend(build_catenary(id, segment, &track_points));
    }
    meshes
}

/// Evenly spaced from `start` to `end` included, at most `largest_step` apart.
fn distances(start: f64, end: f64, largest_step: f64) -> impl Iterator<Item = f64> {
    let count = ((end - start) / largest_step).ceil().max(1.0) as usize;
    (0..=count).map(move |index| start + (end - start) * index as f64 / count as f64)
}

fn add_rails_and_ballast(
    builder: &mut MeshBuilder,
    segment: &SegmentGeometry,
    start: f64,
    end: f64,
) {
    let poses: Vec<TrackPose> = distances(start, end, SWEEP_STEP)
        .map(|distance| segment.pose_at(distance))
        .collect();
    for rail_offset in [-RAIL_CENTRE_OFFSET, RAIL_CENTRE_OFFSET] {
        let rail = ThinObject {
            axis_offset: rail_offset,
            half_width: RAIL_HEAD_HALF_WIDTH,
        };
        let place = |(x, y): (f64, f64)| DVec2::new(rail_offset + x, y);
        let mirror = |(x, y): (f64, f64)| place((-x, y));
        let mirror_normal = |normal: DVec2| DVec2::new(-normal.x, normal.y);
        // Counter-clockwise seen from ahead, so along +X first at the bottom, then up.
        for side in HALF_RAIL_PROFILE.windows(2) {
            let is_running_surface = side[0].1 == 0.0;
            let (material, right_normals, left_normals) = if is_running_surface {
                (
                    &POLISHED_STEEL,
                    Some([RAIL_CORNER_NORMAL, RAIL_CROWN_NORMAL]),
                    Some([RAIL_CROWN_NORMAL, RAIL_CORNER_NORMAL].map(mirror_normal)),
                )
            } else {
                (&RUSTY_STEEL, None, None)
            };
            builder.sweep(
                &ProfileEdge {
                    material,
                    points: [place(side[1]), place(side[0])],
                    normals: right_normals,
                    thin_object: Some(rail),
                },
                &poses,
            );
            builder.sweep(
                &ProfileEdge {
                    material,
                    points: [mirror(side[0]), mirror(side[1])],
                    normals: left_normals,
                    thin_object: Some(rail),
                },
                &poses,
            );
        }
        let top = HALF_RAIL_PROFILE[0];
        builder.sweep(
            &ProfileEdge {
                material: &POLISHED_STEEL,
                points: [place(top), mirror(top)],
                normals: Some([RAIL_CROWN_NORMAL, mirror_normal(RAIL_CROWN_NORMAL)]),
                thin_object: Some(rail),
            },
            &poses,
        );
    }

    let mirrored = |point: DVec2| DVec2::new(-point.x, point.y);
    // The ground is level but the ballast leans in curves: its high side must still reach it.
    let buried_foot = BALLAST_FOOT + (BALLAST_FOOT - BALLAST_TOP);
    for points in [
        [buried_foot, BALLAST_TOP],
        [BALLAST_TOP, mirrored(BALLAST_TOP)],
        [mirrored(BALLAST_TOP), mirrored(buried_foot)],
    ] {
        builder.sweep(
            &ProfileEdge {
                material: &BALLAST,
                points,
                normals: None,
                thin_object: None,
            },
            &poses,
        );
    }
}

fn add_sleepers(
    builder: &mut MeshBuilder,
    track: &Track,
    switches: &[SwitchBranches],
    id: SegmentId,
    segment: &SegmentGeometry,
    start: f64,
    end: f64,
) {
    // Counted from the start of the segment, so that the spacing is even across chunks.
    let first = (start / SLEEPER_SPACING - 0.5).ceil().max(0.0) as usize;
    for index in first.. {
        let distance = (index as f64 + 0.5) * SLEEPER_SPACING;
        if distance >= end {
            break;
        }
        let pose = segment.pose_at(distance);
        let mut left = SLEEPER_HALF_LENGTH;
        let mut right = -SLEEPER_HALF_LENGTH;
        let mut is_carried_by_other_branch = false;
        for switch in switches {
            for (own_end, other_end, is_diverging) in [
                (switch.through, switch.diverging, false),
                (switch.diverging, switch.through, true),
            ] {
                let Some(offset) =
                    offset_of_other_branch(track, id, segment, distance, own_end, other_end)
                else {
                    continue;
                };
                if offset.abs() < 2.0 * SLEEPER_HALF_LENGTH {
                    is_carried_by_other_branch |= is_diverging;
                    left = left.max(offset + SLEEPER_HALF_LENGTH);
                    right = right.min(offset - SLEEPER_HALF_LENGTH);
                }
            }
        }
        if !is_carried_by_other_branch {
            builder.add_box(
                &CONCRETE,
                &pose,
                DVec3::new(right, SLEEPER_BOTTOM, -SLEEPER_HALF_WIDTH),
                DVec3::new(left, SLEEPER_TOP, SLEEPER_HALF_WIDTH),
            );
        }
    }
}

/// How far to the left the other branch of a switch is, at the same distance from the switch.
fn offset_of_other_branch(
    track: &Track,
    id: SegmentId,
    segment: &SegmentGeometry,
    distance: f64,
    own_end: SegmentEnd,
    other_end: SegmentEnd,
) -> Option<f64> {
    let distance_from_switch = match own_end {
        SegmentEnd::Start(own) if own == id => distance,
        SegmentEnd::End(own) if own == id => segment.length() - distance,
        _ => return None,
    };
    let (SegmentEnd::Start(other_id) | SegmentEnd::End(other_id)) = other_end;
    let other = track.segment(other_id)?;
    let other_distance = match other_end {
        SegmentEnd::Start(_) => distance_from_switch,
        SegmentEnd::End(_) => other.length() - distance_from_switch,
    };
    let is_on_other = (0.0..=other.length()).contains(&other_distance);
    is_on_other.then(|| {
        let pose = segment.pose_at(distance);
        let to_other = other.pose_at(other_distance).position - pose.position;
        to_other.dot(pose.orientation * DVec3::X)
    })
}

fn build_catenary(
    id: SegmentId,
    segment: &SegmentGeometry,
    track_points: &[(SegmentId, DVec3)],
) -> Vec<StaticMesh> {
    let mast_distances: Vec<f64> = distances(0.0, segment.length(), LONGEST_SPAN).collect();
    let is_clear = |position: DVec3| {
        track_points.iter().all(|&(other_id, point)| {
            other_id == id || (point - position).with_y(0.0).length() >= MAST_CLEARANCE
        })
    };

    let mut meshes = Vec::new();
    for (span_index, span) in mast_distances.windows(2).enumerate() {
        let mast_pose = segment.pose_at(span[0]);
        let mut builder = MeshBuilder::new(mast_pose.position);

        // The next segment, or nobody, puts a mast at the end of this one.
        let mast_side = [1.0, -1.0].into_iter().find(|side| {
            is_clear(mast_pose.position + mast_pose.orientation * DVec3::X * side * MAST_OFFSET)
        });
        if let Some(side) = mast_side {
            add_mast(&mut builder, &mast_pose, side, stagger(span_index));
        }

        let wire_point = |piece: usize, is_contact_wire: bool| {
            let progress = piece as f64 / WIRE_PIECES_PER_SPAN as f64;
            let pose = segment.pose_at(span[0] + (span[1] - span[0]) * progress);
            let sideways = stagger(span_index) * (1.0 - 2.0 * progress);
            let sag = 4.0 * progress * (1.0 - progress);
            let spacing =
                WIRE_SPACING_AT_MAST + (WIRE_SPACING_AT_MIDDLE - WIRE_SPACING_AT_MAST) * sag;
            let height = CONTACT_WIRE_HEIGHT + if is_contact_wire { 0.0 } else { spacing };
            pose.position + pose.orientation * DVec3::new(sideways, height, 0.0)
        };
        for piece in 0..WIRE_PIECES_PER_SPAN {
            for (is_contact_wire, radius) in
                [(true, CONTACT_WIRE_RADIUS), (false, CATENARY_WIRE_RADIUS)]
            {
                builder.add_rod(
                    &COPPER,
                    wire_point(piece, is_contact_wire),
                    wire_point(piece + 1, is_contact_wire),
                    radius,
                );
            }
            if piece % 2 == 1 {
                builder.add_rod(
                    &COPPER,
                    wire_point(piece, true),
                    wire_point(piece, false),
                    0.0025,
                );
            }
        }
        meshes.push(builder.finish());
    }
    meshes
}

fn stagger(span_index: usize) -> f64 {
    if span_index.is_multiple_of(2) {
        WIRE_STAGGER
    } else {
        -WIRE_STAGGER
    }
}

fn add_mast(builder: &mut MeshBuilder, pose: &TrackPose, side: f64, stagger: f64) {
    let mast_x = side * MAST_OFFSET;
    builder.add_box(
        &GALVANISED_STEEL,
        pose,
        DVec3::new(mast_x - MAST_HALF_WIDTH, BALLAST_FOOT.y, -MAST_HALF_WIDTH),
        DVec3::new(mast_x + MAST_HALF_WIDTH, MAST_TOP, MAST_HALF_WIDTH),
    );
    let place = |x: f64, y: f64| pose.position + pose.orientation * DVec3::new(x, y, 0.0);
    let catenary_wire_height = CONTACT_WIRE_HEIGHT + WIRE_SPACING_AT_MAST;
    let arm_joint = place(side * 0.9, CONTACT_WIRE_HEIGHT + 0.35);
    for (from, to, radius) in [
        (
            place(mast_x, catenary_wire_height + 0.2),
            place(stagger, catenary_wire_height),
            0.025,
        ),
        (
            place(mast_x, CONTACT_WIRE_HEIGHT + 0.1),
            place(stagger, catenary_wire_height),
            0.03,
        ),
        (place(mast_x, CONTACT_WIRE_HEIGHT + 0.35), arm_joint, 0.022),
        (arm_joint, place(stagger, CONTACT_WIRE_HEIGHT), 0.015),
    ] {
        builder.add_rod(&GALVANISED_STEEL, from, to, radius);
    }
}

/// A rail, seen in the profile of the track. See `Vertex::axis_offset`.
#[derive(Clone, Copy)]
struct ThinObject {
    /// Of its middle, to the left of the track.
    axis_offset: f64,
    half_width: f64,
}

/// One side of a profile. It is visible from the right when going from the first point to the second,
/// looking at the profile from ahead of it.
struct ProfileEdge {
    material: &'static Material,
    points: [DVec2; 2],
    /// Perpendicular to the edge if missing.
    normals: Option<[DVec2; 2]>,
    thin_object: Option<ThinObject>,
}

const QUAD_INDICES: [u32; 6] = [0, 1, 2, 0, 2, 3];

pub fn vertex(position: DVec3, normal: DVec3, axis_offset: DVec3, half_width: f64) -> Vertex {
    Vertex {
        position: position.as_vec3().to_array(),
        normal: normal.as_vec3().normalize_or(Vec3::Y).to_array(),
        texture_coordinates: [0.0; 2],
        axis_offset: axis_offset.as_vec3().to_array(),
        half_width: half_width as f32,
    }
}

pub struct MeshBuilder {
    pub origin: DVec3,
    vertices: Vec<Vertex>,
    /// Triangles of each material, in the order in which materials were first used.
    parts: Vec<(&'static Material, Vec<u32>)>,
}

impl MeshBuilder {
    pub fn new(origin: DVec3) -> Self {
        Self {
            origin,
            vertices: Vec::new(),
            parts: Vec::new(),
        }
    }

    /// Counter-clockwise seen from the visible side.
    pub fn add_triangles(
        &mut self,
        material: &'static Material,
        vertices: impl IntoIterator<Item = Vertex>,
        indices: impl IntoIterator<Item = u32>,
    ) {
        let first = self.vertices.len() as u32;
        self.vertices.extend(vertices);
        let part = self
            .parts
            .iter()
            .position(|(known, _)| std::ptr::eq(*known, material))
            .unwrap_or_else(|| {
                self.parts.push((material, Vec::new()));
                self.parts.len() - 1
            });
        self.parts[part]
            .1
            .extend(indices.into_iter().map(|index| first + index));
    }

    /// Corners are in world space, counter-clockwise seen from the visible side.
    pub fn add_quad(&mut self, material: &'static Material, corners: [DVec3; 4]) {
        let normal = (corners[2] - corners[0])
            .cross(corners[3] - corners[1])
            .normalize_or(DVec3::Y);
        let origin = self.origin;
        self.add_triangles(
            material,
            corners.map(|corner| vertex(corner - origin, normal, DVec3::ZERO, 0.0)),
            QUAD_INDICES,
        );
    }

    /// Drags one edge of a profile along the track.
    fn sweep(&mut self, edge: &ProfileEdge, poses: &[TrackPose]) {
        let along = edge.points[1] - edge.points[0];
        let flat_normal = DVec2::new(along.y, -along.x).normalize_or(DVec2::Y);
        let normals = edge.normals.unwrap_or([flat_normal; 2]);
        let origin = self.origin;
        let place = |pose: &TrackPose, end: usize| {
            let point = edge.points[end];
            let (axis_offset, half_width) = edge.thin_object.map_or((0.0, 0.0), |object| {
                (point.x - object.axis_offset, object.half_width)
            });
            vertex(
                pose.position + pose.orientation * point.extend(0.0) - origin,
                pose.orientation * normals[end].extend(0.0),
                pose.orientation * DVec3::new(axis_offset, 0.0, 0.0),
                half_width,
            )
        };
        for pair in poses.windows(2) {
            self.add_triangles(
                edge.material,
                [
                    place(&pair[0], 0),
                    place(&pair[0], 1),
                    place(&pair[1], 1),
                    place(&pair[1], 0),
                ],
                QUAD_INDICES,
            );
        }
    }

    /// Without its underside, which is never seen.
    fn add_box(
        &mut self,
        material: &'static Material,
        pose: &TrackPose,
        minimum: DVec3,
        maximum: DVec3,
    ) {
        let corner = |x: bool, y: bool, z: bool| {
            let pick = |is_maximum: bool, axis: usize| {
                if is_maximum {
                    maximum[axis]
                } else {
                    minimum[axis]
                }
            };
            pose.position + pose.orientation * DVec3::new(pick(x, 0), pick(y, 1), pick(z, 2))
        };
        for face in [
            [
                (false, true, true),
                (true, true, true),
                (true, true, false),
                (false, true, false),
            ],
            [
                (false, false, true),
                (true, false, true),
                (true, true, true),
                (false, true, true),
            ],
            [
                (true, false, false),
                (false, false, false),
                (false, true, false),
                (true, true, false),
            ],
            [
                (true, false, true),
                (true, false, false),
                (true, true, false),
                (true, true, true),
            ],
            [
                (false, false, false),
                (false, false, true),
                (false, true, true),
                (false, true, false),
            ],
        ] {
            self.add_quad(material, face.map(|(x, y, z)| corner(x, y, z)));
        }
    }

    /// A thin round rod with open ends.
    fn add_rod(&mut self, material: &'static Material, from: DVec3, to: DVec3, radius: f64) {
        let along = (to - from).normalize_or(DVec3::Y);
        let side = along.any_orthonormal_vector();
        let other_side = along.cross(side);
        let origin = self.origin;
        let vertices = (0..ROD_SIDE_COUNT).flat_map(|index| {
            let (sine, cosine) = (TAU * index as f64 / ROD_SIDE_COUNT as f64).sin_cos();
            let normal = side * cosine + other_side * sine;
            [from, to].map(|end| {
                vertex(
                    end + normal * radius - origin,
                    normal,
                    normal * radius,
                    radius,
                )
            })
        });
        let indices = (0..ROD_SIDE_COUNT as u32).flat_map(|index| {
            let first = index * 2;
            let second = (index + 1) % ROD_SIDE_COUNT as u32 * 2;
            [first, second, second + 1, first, second + 1, first + 1]
        });
        self.add_triangles(material, vertices, indices);
    }

    pub fn finish(self) -> StaticMesh {
        let mut indices = Vec::new();
        let parts = self
            .parts
            .into_iter()
            .map(|(material, part_indices)| {
                let start = indices.len() as u32;
                indices.extend(part_indices);
                StaticMeshPart {
                    index_range: start..indices.len() as u32,
                    base_color: material.base_color,
                    metallic: material.metallic,
                    roughness: material.roughness,
                    casts_shadow: material.casts_shadow,
                }
            })
            .collect();
        StaticMesh {
            origin: self.origin,
            vertices: self.vertices,
            indices,
            parts,
        }
    }
}
