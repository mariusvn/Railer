//! Rails, ballast, sleepers, switches and catenary, generated from the track. Shapes are drawn in track
//! axes: X left, Y up from the top of the rails, Z forward.

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::TAU;
use std::fmt::Debug;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

use glam::{DVec2, DVec3, Vec3};
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::{
    NodeId, NodeKind, SegmentEnd, SegmentId, Side, StructureKind, StructureSection, TrackFile,
};
use railer_sim::track::{SegmentGeometry, Track, TrackPose};

use crate::mesh::{
    BedChunk, BedVertex, PreparedMesh, RAIL_PERIOD, Sleeper, StaticMesh, StaticMeshPart, Surface,
    TrackPart, Vertex,
};
use crate::processor_cores::map_in_parallel;
use crate::signal_placement::SightLine;

/// Each mesh covers this length of track, so that the renderer can skip those out of view.
const CHUNK_LENGTH: f64 = 100.0;
/// A block of chunks is what the editor builds and loads at once.
const CHUNKS_PER_BLOCK: usize = 10;
/// Lengths of the straight pieces that make a track. Each chunk takes the longest ones that stay close
/// enough to it. The last ones stay within 2 mm of a curve of 500 m.
const SWEEP_STEPS: [f64; 3] = [10.0, 5.0, 2.5];
const LARGEST_SWEEP_ERROR: f64 = 0.002;
const ROD_SIDE_COUNT: usize = 6;

pub const RAIL_CENTRE_OFFSET: f64 = 0.7535;
const RAIL_HEAD_HALF_WIDTH: f64 = 0.036;
pub const RAIL_FOOT_HALF_WIDTH: f64 = 0.075;
/// Half of the 60E1 rail, simplified, from the middle of its top down to its foot.
const HALF_RAIL_PROFILE: [(f64, f64); 7] = [
    (0.026, 0.0),
    (RAIL_HEAD_HALF_WIDTH, -0.014),
    (0.036, -0.038),
    (0.008, -0.051),
    (0.008, -0.140),
    (RAIL_FOOT_HALF_WIDTH, -0.160),
    (RAIL_FOOT_HALF_WIDTH, -0.172),
];
/// Directions the polished surface faces at the first two points of the profile. The top is slightly
/// rounded and its corner turns to vertical, which spreads the reflections.
const RAIL_CROWN_NORMAL: DVec2 = DVec2::new(0.087, 0.996);
const RAIL_CORNER_NORMAL: DVec2 = DVec2::new(0.94, 0.34);

pub const SLEEPER_SPACING: f64 = 0.6;
pub const SLEEPER_TOP: f64 = -0.18;
/// Sleepers of this line are made of two concrete blocks, one under each rail.
pub const BLOCK_START: f64 = 0.36;
pub const BLOCK_END: f64 = 1.2;

/// Half of the ballast bed, from the edge of its level top down to the ground, and the directions it
/// faces there. Stones that rolled down make its edge round.
const BED_PROFILE: [(DVec2, DVec2); 3] = [
    (DVec2::new(1.60, BED_TOP), DVec2::new(0.12, 0.993)),
    (DVec2::new(1.90, -0.285), DVec2::new(0.42, 0.907)),
    (BALLAST_FOOT, DVec2::new(0.58, 0.815)),
];
const BED_TOP: f64 = -0.215;
pub const BALLAST_FOOT: DVec2 = DVec2::new(2.55, -0.75);
const BED_SECTION_LENGTH: usize = 2 * (BED_PROFILE.len() + 1);
/// Metres along the track after which the patterns of the ballast and of the sleepers start again.
/// Must match shaders/ballast.wgsl.
const PATTERN_PERIOD: f64 = 60.0;

/// Between the two branches of a switch, in metres from one track to the other. Up to the first one,
/// both lie on the same sleepers. Up to the second one, each has its half of the ballast. Up to the
/// third one, their stones must avoid each other.
const SHARED_SLEEPERS_OFFSET: f64 = 2.6;
const SHARED_BED_OFFSET: f64 = 3.5;
const NEIGHBOUR_OFFSET: f64 = 4.0;
/// Metres by which each half goes past the line between them, so that no gap opens in the curves.
const SHARED_BED_OVERLAP: f64 = 0.03;
/// Metres from a switch within which its branches are looked at.
const SWITCH_REACH: f64 = 120.0;
const SWITCH_STEP: f64 = 1.0;
const DISTANCE_ROUNDING: f64 = 1e-6;
/// Where the inner rails of the two branches cross: the frog.
const CROSSING_OFFSET: f64 = 2.0 * RAIL_CENTRE_OFFSET;
/// Between the middles of a rail and of another one that lets the flange of a wheel go through.
const FLANGEWAY_SPACING: f64 = 0.117;
/// Distance between the branches where a blade is thick enough to start.
const BLADE_START_OFFSET: f64 = 0.004;
/// Distance between the branches where the blades no longer move, and how far the open one is at its tip.
const BLADE_HEEL_OFFSET: f64 = 0.16;
const BLADE_OPENING: f64 = 0.12;
/// Metres from the switch to its point machine, and from the middle of the track to its box.
const MACHINE_DISTANCE: f64 = 1.0;
const MACHINE_NEAR_SIDE: f64 = 1.35;
/// From the crossing, in metres between the two rails.
const NOSE_START: f64 = -0.06;
const WING_END: f64 = 0.25;
const PLAIN_TRACK_START: f64 = 0.30;
/// Metres on each side of the crossing, and how much of it turns away from the rail.
const CHECK_RAIL_HALF_LENGTH: f64 = 2.2;
const CHECK_RAIL_FLARE: f64 = 0.5;
const CHECK_RAIL_FLARE_WIDTH: f64 = 0.05;

const CONTACT_WIRE_HEIGHT: f64 = 5.5;
const CONTACT_WIRE_RADIUS: f64 = 0.0062;
const CATENARY_WIRE_RADIUS: f64 = 0.007;
/// Between the two wires at a mast, and halfway to the next one.
const WIRE_SPACING_AT_MAST: f64 = 1.4;
const WIRE_SPACING_AT_MIDDLE: f64 = 0.35;
/// Decks are 0.2 m or more above the contact wire.
const WIRE_SPACING_UNDER_BRIDGE: f64 = 0.12;
/// Metres from the middle of a road bridge to its farthest edge above a track, then those over which
/// the wires go back to their usual spacing.
const ROAD_BRIDGE_REACH: f64 = 23.0;
const LOW_WIRE_RAMP: f64 = 20.0;
/// The contact wire zigzags to wear the pantograph evenly.
const WIRE_STAGGER: f64 = 0.2;
const LONGEST_SPAN: f64 = 54.0;
const WIRE_PIECES_PER_SPAN: usize = 12;
// shortcut: plain box masts, to be replaced by a text-to-cad model made from photos of the line.
/// Beside the track, or else behind its platform.
const MAST_OFFSETS: [f64; 4] = [3.1, -3.1, 5.9, -5.9];
const MAST_HALF_WIDTH: f64 = 0.12;
const MAST_TOP: f64 = 7.4;
const MAST_TOP_OVER_WIRES: f64 = 0.5;
/// A mast needs this much room from the middle of any other track.
const MAST_CLEARANCE: f64 = 2.6;
/// Metres from the middle of its track that a platform covers. Must hold the widest usual one, see
/// platform_mesh.rs.
const PLATFORM_REACH: Range<f64> = 1.4..5.6;
/// Metres of ramp at both ends of a platform.
const PLATFORM_RAMP: f64 = 7.0;
/// Metres on each side of the track within which the posts of a portal are looked for.
const WIDEST_PORTAL: f64 = 30.0;
const PORTAL_BEAM_HEIGHT: f64 = 7.2;
/// Metres along the track that a support can move to hang from the portal of another track.
const LONGEST_SUPPORT_MOVE: f64 = 12.0;
/// Along the track, between a support and a signal or a sign.
const SIGNAL_CLEARANCE: f64 = 3.5;
/// The same from the middle of a level crossing, beyond its barriers and its hut.
const LEVEL_CROSSING_CLEARANCE: f64 = 11.5;
/// Between the middle of a post and the line from a driver to a lamp.
const SIGHT_CLEARANCE: f64 = 0.25;
/// Metres between the points used to find what stands near a mast.
const OBSTACLE_SPACING: f64 = 5.0;

/// Linear colour. Meshes of buildings and platforms use the same description.
pub struct Material {
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    /// Of a window lit from inside at night, see `StaticMeshPart`. Zero for anything else.
    pub night_luminance: f32,
    pub casts_shadow: bool,
    pub surface: Option<Surface>,
}

// The texture of the rails is 0.6 on average, for both.
static RAIL_HEAD: Material = Material {
    base_color: [0.933, 0.917, 0.90],
    metallic: 1.0,
    roughness: 0.25,
    night_luminance: 0.0,
    casts_shadow: true,
    surface: None,
};
static RAIL_SIDE: Material = Material {
    base_color: [0.317, 0.167, 0.092],
    metallic: 0.0,
    roughness: 0.85,
    night_luminance: 0.0,
    casts_shadow: true,
    surface: None,
};
static COPPER: Material = Material {
    base_color: [0.35, 0.20, 0.13],
    metallic: 0.6,
    roughness: 0.5,
    night_luminance: 0.0,
    casts_shadow: false,
    surface: None,
};
static GALVANISED_STEEL: Material = Material {
    base_color: [0.38, 0.39, 0.39],
    metallic: 0.3,
    roughness: 0.6,
    night_luminance: 0.0,
    casts_shadow: true,
    surface: Some(Surface::new("galvanised_steel", 0.5, 1.0, 1.0)),
};

/// Everything the renderer draws for one part of the track.
#[derive(Default, Hash)]
pub struct TrackMeshes {
    /// Their texture goes around them.
    pub rails: Vec<PreparedMesh>,
    /// Catenary and point machines, or a platform.
    pub equipment: Vec<PreparedMesh>,
    pub ballast: Vec<BedChunk>,
    pub blades: Vec<SwitchBlade>,
}

/// The rail of a switch that moves. It turns as a whole around its heel, the origin of its mesh, which
/// is built where it leans against the other rail.
pub struct SwitchBlade {
    pub mesh: StaticMesh,
    pub node: NodeId,
    /// Leans against the other rail when the switch is set for the diverging track, not for the main one.
    pub is_diverging: bool,
    /// A unit vector, up from the rails.
    pub axis: Vec3,
    /// Radians around the axis, when it is open.
    pub largest_turn: f32,
}

impl Hash for SwitchBlade {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Self {
            mesh,
            node,
            is_diverging,
            axis,
            largest_turn,
        } = self;
        (mesh, node, is_diverging).hash(state);
        axis.to_array().map(f32::to_bits).hash(state);
        largest_turn.to_bits().hash(state);
    }
}

/// Every block of a route, on several threads. The editor only builds those near the camera, see
/// railer-editor/src/drawing.rs.
pub struct TrackBlocks<'a> {
    builder: TrackBuilder<'a>,
    supports: Vec<SupportedSegment>,
    /// The nearest ones first: place in `supports`, number and distance.
    blocks: Vec<(usize, u32, f64)>,
}

impl<'a> TrackBlocks<'a> {
    /// `place` is where they are needed first.
    pub fn new(
        file: &'a TrackFile,
        track: &'a Track,
        scenery: &SceneryFile,
        sight_lines: Vec<SightLine>,
        place: DVec3,
    ) -> Self {
        let builder = TrackBuilder::new(file, track, scenery);
        let supports = builder.place_supports(sight_lines);
        let mut blocks = Vec::new();
        for (index, supported) in supports.iter().enumerate() {
            let Some(segment) = track.segment(supported.id) else {
                continue;
            };
            let length = segment.length();
            blocks.extend((0..block_count(length)).map(|block| {
                let range = block_range(length, block);
                let distance = [range.start, range.end]
                    .map(|along| segment.pose_at(along).position.distance(place))
                    .into_iter()
                    .fold(f64::INFINITY, f64::min);
                (index, block, distance)
            }));
        }
        blocks.sort_by(|(_, _, first), (_, _, second)| first.total_cmp(second));
        Self {
            builder,
            supports,
            blocks,
        }
    }

    pub fn count(&self) -> usize {
        self.blocks.len()
    }

    /// How many are closer than this to the place, in metres.
    pub fn count_within(&self, range: f64) -> usize {
        self.blocks
            .partition_point(|(_, _, distance)| *distance < range)
    }

    /// Waits for the end. `receive` also gets the distance to the place. It runs on any thread, and stops the work when it returns false.
    pub fn build(&self, receive: impl Fn(TrackPart, f64, TrackMeshes) -> bool + Sync) {
        let is_stopped = AtomicBool::new(false);
        map_in_parallel(&self.blocks, |&(index, block, distance)| {
            if is_stopped.load(Ordering::Relaxed) {
                return;
            }
            let supported = &self.supports[index];
            let segment = supported.id;
            let meshes = self.builder.build_block(supported, block);
            if !receive(TrackPart::Segment { segment, block }, distance, meshes) {
                is_stopped.store(true, Ordering::Relaxed);
            }
        });
    }
}

/// How many chunks a segment has, and their length.
fn chunks_of(length: f64) -> (usize, f64) {
    let count = (length / CHUNK_LENGTH).ceil().max(1.0);
    (count as usize, length / count)
}

pub fn block_count(length: f64) -> u32 {
    chunks_of(length).0.div_ceil(CHUNKS_PER_BLOCK) as u32
}

fn block_chunks(length: f64, block: u32) -> Range<usize> {
    let start = block as usize * CHUNKS_PER_BLOCK;
    start..(start + CHUNKS_PER_BLOCK).min(chunks_of(length).0)
}

/// Of a block, along its segment.
pub fn block_range(length: f64, block: u32) -> Range<f64> {
    let chunk_length = chunks_of(length).1;
    let chunks = block_chunks(length, block);
    chunks.start as f64 * chunk_length..chunks.end as f64 * chunk_length
}

/// To notice changes of what has no `Hash` of its own.
pub fn hash_of(value: &impl Debug) -> u64 {
    let mut hasher = DefaultHasher::new();
    format!("{value:?}").hash(&mut hasher);
    hasher.finish()
}

/// What the meshes of every segment depend on.
pub struct TrackBuilder<'a> {
    file: &'a TrackFile,
    track: &'a Track,
    /// On one of the tracks. Their height is not known.
    level_crossings: Vec<DVec3>,
    ceilings: LowCeilings,
}

/// A segment and what holds its wires.
pub struct SupportedSegment {
    pub id: SegmentId,
    /// With the distance of each one along the segment, up to its end.
    supports: Vec<(f64, Option<Support>)>,
}

impl<'a> TrackBuilder<'a> {
    pub fn new(file: &'a TrackFile, track: &'a Track, scenery: &SceneryFile) -> Self {
        let level_crossings = scenery
            .objects
            .iter()
            .filter(|object| object.model.ends_with("level_crossing"))
            .map(|object| DVec3::new(object.position[0], 0.0, -object.position[1]))
            .collect();
        let ceilings = LowCeilings {
            road_bridges: scenery
                .objects
                .iter()
                .filter(|object| object.model.ends_with("_road_bridge"))
                .map(|object| DVec2::new(object.position[0], -object.position[1]))
                .collect(),
            covered: file
                .structures
                .iter()
                .filter(|structure| structure.kind != StructureKind::Bridge)
                .copied()
                .collect(),
        };
        Self {
            file,
            track,
            level_crossings,
            ceilings,
        }
    }

    /// In the order of the segments: the wires of each one can hang from the portals of those before
    /// it.
    pub fn place_supports(&self, sight_lines: Vec<SightLine>) -> Vec<SupportedSegment> {
        let mut obstacles = Obstacles::new(self.track, sight_lines);
        obstacles.level_crossings.clone_from(&self.level_crossings);
        let mut portals: Vec<[DVec3; 2]> = Vec::new();
        let mut segments = Vec::new();
        for (id, geometry) in self.track.segments() {
            let distances = support_distances(geometry, &obstacles, &portals);
            let last = distances.len() - 1;
            let mut supports = Vec::with_capacity(distances.len());
            for &distance in &distances[..last] {
                let support = self.choose_support(&obstacles, id, geometry, distance, &mut portals);
                supports.push((distance, support));
            }
            // The next segment, or nobody, holds the wires at the end of this one.
            supports.push((distances[last], None));
            segments.push(SupportedSegment { id, supports });
        }
        segments
    }

    fn choose_support(
        &self,
        obstacles: &Obstacles,
        id: SegmentId,
        segment: &SegmentGeometry,
        distance: f64,
        portals: &mut Vec<[DVec3; 2]>,
    ) -> Option<Support> {
        if self.ceilings.distance_to_cover(id, distance) <= 0.0 {
            return Some(Support::Ceiling);
        }
        let pose = segment.pose_at(distance);
        let support = obstacles.choose_support(id, &pose, portals);
        if let Some(Support::Portal { right, left }) = support {
            portals.push(
                [right, left].map(|offset| pose.position + pose.orientation * DVec3::X * offset),
            );
        }
        support
    }

    /// Any thread can do it, in any order.
    pub fn build_block(&self, supported: &SupportedSegment, block: u32) -> TrackMeshes {
        let Some(segment) = self.track.segment(supported.id) else {
            return TrackMeshes::default();
        };
        self.build_chunks(supported, segment, block_chunks(segment.length(), block))
    }

    /// Switches go with the chunk that holds them, and a span of wire with that of its first support.
    fn build_chunks(
        &self,
        supported: &SupportedSegment,
        segment: &SegmentGeometry,
        chunks: Range<usize>,
    ) -> TrackMeshes {
        let mut meshes = TrackMeshes::default();
        let (chunk_count, chunk_length) = chunks_of(segment.length());
        let branches = switch_branches(self.file, self.track, supported.id, segment);
        let mut plain_rails = 0.0..segment.length();
        for branch in &branches {
            let switch_chunk = if branch.starts_segment {
                0
            } else {
                chunk_count - 1
            };
            if chunks.contains(&switch_chunk) {
                meshes.rails.extend(PreparedMesh::new(branch.build_rails()));
                meshes.blades.extend(branch.build_blade());
                if !branch.is_diverging {
                    let machine = branch.build_point_machine();
                    meshes.equipment.extend(PreparedMesh::new(machine));
                }
            }
            if branch.starts_segment {
                plain_rails.start = branch.reach;
            } else {
                plain_rails.end = segment.length() - branch.reach;
            }
        }

        for chunk in chunks.clone() {
            let start = chunk as f64 * chunk_length;
            let end = start + chunk_length;
            meshes
                .ballast
                .push(build_ballast(segment, &branches, start, end));
            let rails = start.max(plain_rails.start)..end.min(plain_rails.end);
            if rails.start < rails.end {
                let rails = build_plain_rails(segment, rails);
                meshes.rails.extend(PreparedMesh::new(rails));
            }
        }
        let catenary = build_catenary(supported, segment, &self.ceilings, &chunks);
        meshes
            .equipment
            .extend(catenary.into_iter().filter_map(PreparedMesh::new));
        meshes
    }

    /// Changes whenever the meshes of the block can change. `segment_hashes` has those of the file.
    pub fn block_key(
        &self,
        supported: &SupportedSegment,
        block: u32,
        segment_hashes: &BTreeMap<SegmentId, u64>,
    ) -> u64 {
        let id = supported.id;
        let mut hasher = DefaultHasher::new();
        let Some(segment) = self.track.segment(id) else {
            return hasher.finish();
        };
        segment_hashes.get(&id).hash(&mut hasher);
        let length = segment.length();
        let range = block_range(length, block);
        for node in &self.file.nodes {
            let NodeKind::Switch {
                through, diverging, ..
            } = node.kind
            else {
                continue;
            };
            for (own_end, other_end) in [(through, diverging), (diverging, through)] {
                let (SegmentEnd::Start(own_id) | SegmentEnd::End(own_id)) = own_end;
                let (SegmentEnd::Start(other_id) | SegmentEnd::End(other_id)) = other_end;
                let is_near = match own_end {
                    SegmentEnd::Start(_) => range.start < SWITCH_REACH,
                    SegmentEnd::End(_) => range.end > length - SWITCH_REACH,
                };
                if own_id == id && is_near {
                    hash_of(node).hash(&mut hasher);
                    segment_hashes.get(&other_id).hash(&mut hasher);
                }
            }
        }
        for section in &self.ceilings.covered {
            if section.segment == id {
                hash_of(section).hash(&mut hasher);
            }
        }
        // Its last spans go past its end.
        let reach = ROAD_BRIDGE_REACH + LOW_WIRE_RAMP + 2.0 * LONGEST_SPAN;
        let places: Vec<DVec3> = distances(range.start, range.end, LONGEST_SPAN)
            .map(|distance| segment.pose_at(distance).position)
            .collect();
        for bridge in &self.ceilings.road_bridges {
            let is_near = |place: &DVec3| bridge.distance(DVec2::new(place.x, place.z)) < reach;
            if places.iter().any(is_near) {
                hash_of(bridge).hash(&mut hasher);
            }
        }
        let chunks = block_chunks(length, block);
        for (span_index, span) in supported.supports.windows(2).enumerate() {
            if chunks.contains(&chunk_of(length, span[0].0)) {
                hash_of(&(span_index, span)).hash(&mut hasher);
            }
        }
        hasher.finish()
    }
}

fn chunk_of(length: f64, distance: f64) -> usize {
    let (count, chunk_length) = chunks_of(length);
    ((distance / chunk_length) as usize).min(count - 1)
}

/// Evenly spaced from `start` to `end` included, at most `largest_step` apart.
fn distances(start: f64, end: f64, largest_step: f64) -> impl Iterator<Item = f64> {
    let count = ((end - start) / largest_step).ceil().max(1.0) as usize;
    (0..=count).map(move |index| start + (end - start) * index as f64 / count as f64)
}

/// As far apart as the curves allow.
fn sweep_distances(segment: &SegmentGeometry, start: f64, end: f64) -> Vec<f64> {
    let place = |distance| segment.pose_at(distance).position;
    let is_close = |places: &Vec<f64>| {
        places.windows(2).all(|pair| {
            let chord_middle = (place(pair[0]) + place(pair[1])) * 0.5;
            chord_middle.distance(place((pair[0] + pair[1]) * 0.5)) <= LARGEST_SWEEP_ERROR
        })
    };
    let [longest, medium, shortest] =
        SWEEP_STEPS.map(|step| distances(start, end, step).collect::<Vec<f64>>());
    [longest, medium]
        .into_iter()
        .find(is_close)
        .unwrap_or(shortest)
}

/// Of the surface of the bed, from the top of the rails.
pub fn ballast_height(offset: f64) -> f64 {
    let offset = offset.abs();
    let points = BED_PROFILE.map(|(point, _)| point);
    points
        .windows(2)
        .find(|pair| offset <= pair[1].x)
        .map_or(BALLAST_FOOT.y, |pair| {
            let progress = ((offset - pair[0].x) / (pair[1].x - pair[0].x)).max(0.0);
            pair[0].y + (pair[1].y - pair[0].y) * progress
        })
}

/// Of what a foot stands on beside or between the rails, or on one of them, from the top of the rails.
pub fn walked_height(offset: f64, foot_half_width: f64) -> f64 {
    let offset = offset.abs();
    if (offset - RAIL_CENTRE_OFFSET).abs() <= RAIL_HEAD_HALF_WIDTH + foot_half_width {
        0.0
    } else if offset <= BLOCK_END {
        SLEEPER_TOP
    } else {
        ballast_height(offset)
    }
}

/// A track that leaves a switch, beside another one.
struct SwitchBranch<'a> {
    node: NodeId,
    segment: &'a SegmentGeometry,
    other: &'a SegmentGeometry,
    /// Whether the switch is at the start of the segment, and of the other one.
    starts_segment: bool,
    starts_other: bool,
    is_diverging: bool,
    /// Of the other branch: 1 to the left, -1 to the right.
    side: f64,
    /// Metres from the switch to which its rails are special.
    reach: f64,
}

/// The other branch, seen from a point of this one.
#[derive(Clone, Copy)]
struct OtherBranch {
    /// Metres to the left.
    offset: f64,
    /// 1 when it goes to the left, -1 to the right. Known even where the offset is still zero.
    side: f64,
    /// Along its own segment.
    distance: f64,
    /// 1 when both segments go the same way, otherwise -1.
    direction: f64,
    /// Both lie on the sleepers of the main track, which are those of the other branch.
    owns_sleepers: bool,
}

/// Those of the switches at both ends of the segment, if any.
fn switch_branches<'a>(
    file: &TrackFile,
    track: &'a Track,
    id: SegmentId,
    segment: &'a SegmentGeometry,
) -> Vec<SwitchBranch<'a>> {
    let mut branches = Vec::new();
    for node in &file.nodes {
        let NodeKind::Switch {
            through, diverging, ..
        } = node.kind
        else {
            continue;
        };
        for (own_end, other_end, is_diverging) in
            [(through, diverging, false), (diverging, through, true)]
        {
            let (SegmentEnd::Start(own_id) | SegmentEnd::End(own_id)) = own_end;
            let (SegmentEnd::Start(other_id) | SegmentEnd::End(other_id)) = other_end;
            if own_id != id {
                continue;
            }
            let Some(other) = track.segment(other_id) else {
                continue;
            };
            branches.push(SwitchBranch {
                node: node.id,
                segment,
                other,
                starts_segment: matches!(own_end, SegmentEnd::Start(_)),
                starts_other: matches!(other_end, SegmentEnd::Start(_)),
                is_diverging,
                side: 1.0,
                reach: 0.0,
            });
        }
    }
    let share = 1.0 / branches.len().max(1) as f64;
    for branch in &mut branches {
        let longest_reach = (segment.length() * share)
            .min(branch.other.length())
            .min(SWITCH_REACH);
        branch.reach = longest_reach;
        if let Some(reach) = branch.find_offset(CROSSING_OFFSET + PLAIN_TRACK_START) {
            branch.reach = reach;
        }
        branch.side = branch.offset_at(branch.reach).signum();
    }
    branches
}

impl SwitchBranch<'_> {
    fn segment_distance(&self, from_switch: f64) -> f64 {
        if self.starts_segment {
            from_switch
        } else {
            self.segment.length() - from_switch
        }
    }

    /// Nothing too far from the switch.
    fn other_at(&self, segment_distance: f64) -> Option<OtherBranch> {
        let from_switch = if self.starts_segment {
            segment_distance
        } else {
            self.segment.length() - segment_distance
        };
        let limit = SWITCH_REACH.min(self.other.length());
        if from_switch < -DISTANCE_ROUNDING || from_switch > limit + DISTANCE_ROUNDING {
            return None;
        }
        let distance = if self.starts_other {
            from_switch
        } else {
            self.other.length() - from_switch
        };
        let pose = self.segment.pose_at(segment_distance);
        let to_other = self.other.pose_at(distance).position - pose.position;
        Some(OtherBranch {
            offset: to_other.dot(pose.orientation * DVec3::X),
            side: self.side,
            distance,
            direction: if self.starts_segment == self.starts_other {
                1.0
            } else {
                -1.0
            },
            owns_sleepers: self.is_diverging,
        })
    }

    /// Of the other branch to the left, in metres.
    fn offset_at(&self, from_switch: f64) -> f64 {
        self.other_at(self.segment_distance(from_switch))
            .map_or(0.0, |other| other.offset)
    }

    /// Metres from the switch at which the branches are this far apart. Nothing when they are not
    /// within reach.
    fn find_offset(&self, offset: f64) -> Option<f64> {
        let is_beyond = |from_switch: f64| self.offset_at(from_switch).abs() >= offset;
        let mut beyond = distances(0.0, self.reach, SWITCH_STEP).find(|&place| is_beyond(place))?;
        let mut before = (beyond - SWITCH_STEP).max(0.0);
        for _ in 0..16 {
            let middle = (before + beyond) * 0.5;
            if is_beyond(middle) {
                beyond = middle;
            } else {
                before = middle;
            }
        }
        Some(beyond)
    }

    /// The two rails of the branch, from the switch to the plain track, without its blade: the outer
    /// one is whole, and the inner one starts at the heel of the blade and is cut by the frog.
    fn build_rails(&self) -> StaticMesh {
        let mut builder =
            MeshBuilder::new(self.segment.pose_at(self.segment_distance(0.0)).position);
        let place = |offset: f64| self.find_offset(offset);
        let end = self.reach;
        let outer = -self.side * RAIL_CENTRE_OFFSET;
        let inner = self.side * RAIL_CENTRE_OFFSET;
        self.add_rail(&mut builder, 0.0..end, true, |_, _| {
            (outer, RAIL_FOOT_HALF_WIDTH)
        });

        let heel = place(BLADE_HEEL_OFFSET).unwrap_or(end);
        let wing_end = place(CROSSING_OFFSET + WING_END).unwrap_or(end);
        self.add_rail(&mut builder, heel..wing_end, true, |_, gap| {
            // Before the frog, it turns away to let the wheels of the other branch cross.
            let wing = (gap - CROSSING_OFFSET + FLANGEWAY_SPACING).max(0.0);
            (inner + self.side * wing, blade_width(gap))
        });
        if let Some(nose) = place(CROSSING_OFFSET + NOSE_START) {
            self.add_rail(&mut builder, nose..end, true, |_, gap| {
                (
                    inner,
                    ((gap - CROSSING_OFFSET) * 0.5).min(RAIL_FOOT_HALF_WIDTH),
                )
            });
        }
        if let Some(crossing) = place(CROSSING_OFFSET) {
            let check_rail = (crossing - CHECK_RAIL_HALF_LENGTH).max(0.0)
                ..(crossing + CHECK_RAIL_HALF_LENGTH).min(self.segment.length());
            self.add_rail(&mut builder, check_rail, false, |from_switch, _| {
                let from_end = CHECK_RAIL_HALF_LENGTH - (from_switch - crossing).abs();
                let flare = (1.0 - from_end / CHECK_RAIL_FLARE).max(0.0);
                let gap = FLANGEWAY_SPACING + CHECK_RAIL_FLARE_WIDTH * flare * flare;
                (outer + self.side * gap, RAIL_FOOT_HALF_WIDTH)
            });
        }
        builder.finish()
    }

    /// The start of the inner rail, which moves. That of the main track carries the rods. Nothing when
    /// the branches do not leave each other.
    fn build_blade(&self) -> Option<SwitchBlade> {
        let start = self.find_offset(BLADE_START_OFFSET)?;
        let heel = self.find_offset(BLADE_HEEL_OFFSET)?;
        let inner = self.side * RAIL_CENTRE_OFFSET;
        let heel_pose = self.segment.pose_at(self.segment_distance(heel));
        let mut builder =
            MeshBuilder::new(heel_pose.position + heel_pose.orientation * DVec3::X * inner);
        self.add_rail(&mut builder, start..heel, true, |_, gap| {
            (inner, blade_width(gap))
        });
        if !self.is_diverging {
            self.add_rods(&mut builder);
        }
        // It opens away from the other branch, and its tip is behind the heel along this one.
        let to_tip = if self.starts_segment { -1.0 } else { 1.0 };
        let opening = -self.side * BLADE_OPENING;
        Some(SwitchBlade {
            mesh: builder.finish(),
            node: self.node,
            is_diverging: self.is_diverging,
            axis: (heel_pose.orientation * DVec3::Y).as_vec3(),
            largest_turn: (to_tip * opening / (heel - start).max(1.0)) as f32,
        })
    }

    /// Between the point machine and the tip of the farthest blade.
    fn add_rods(&self, builder: &mut MeshBuilder) {
        let pose = self
            .segment
            .pose_at(self.segment_distance(MACHINE_DISTANCE));
        for along in [-0.08, 0.08] {
            let place = |x: f64| pose.position + pose.orientation * DVec3::new(x, -0.12, along);
            let first = place(-self.side * MACHINE_NEAR_SIDE);
            let second = place(self.side * RAIL_CENTRE_OFFSET);
            builder.add_rod(&GALVANISED_STEEL, first, second, 0.018);
        }
    }

    /// `shape` receives the distance from the switch and the gap between the branches. It returns the
    /// offset of the rail and its half width towards the other branch.
    fn add_rail(
        &self,
        builder: &mut MeshBuilder,
        range: Range<f64>,
        is_running: bool,
        shape: impl Fn(f64, f64) -> (f64, f64),
    ) {
        if range.end - range.start < 0.1 {
            return;
        }
        let mut points: Vec<RailPoint> = distances(range.start, range.end, SWITCH_STEP * 0.5)
            .map(|from_switch| {
                let distance = self.segment_distance(from_switch);
                let (offset, width) = shape(from_switch, self.offset_at(from_switch).abs());
                RailPoint {
                    pose: self.segment.pose_at(distance),
                    distance,
                    offset,
                    left_width: if self.side > 0.0 {
                        width
                    } else {
                        RAIL_FOOT_HALF_WIDTH
                    },
                    right_width: if self.side > 0.0 {
                        RAIL_FOOT_HALF_WIDTH
                    } else {
                        width
                    },
                }
            })
            .collect();
        if !self.starts_segment {
            points.reverse();
        }
        builder.add_rail(&points, is_running);
        builder.add_rail_end(&points[0], false);
        builder.add_rail_end(&points[points.len() - 1], true);
    }

    /// A box beside the blades. They carry the rods that come out of it.
    // Dimensions are estimated.
    fn build_point_machine(&self) -> StaticMesh {
        let pose = self
            .segment
            .pose_at(self.segment_distance(MACHINE_DISTANCE));
        let mut builder = MeshBuilder::new(pose.position);
        let outward = -self.side;
        let (near, far) = (outward * MACHINE_NEAR_SIDE, outward * 2.05);
        builder.add_box(
            &GALVANISED_STEEL,
            &pose,
            DVec3::new(near.min(far), -0.32, -0.25),
            DVec3::new(near.max(far), -0.05, 0.25),
        );
        builder.finish()
    }
}

/// Of the inner rail, towards the outer rail of the other branch: it is cut where it leans against it.
fn blade_width(gap: f64) -> f64 {
    (gap - RAIL_HEAD_HALF_WIDTH).min(RAIL_FOOT_HALF_WIDTH)
}

/// A cross-section of a rail.
struct RailPoint {
    pose: TrackPose,
    /// Along the segment.
    distance: f64,
    /// Of its middle, to the left of the track.
    offset: f64,
    /// What is farther from its middle is cut off.
    left_width: f64,
    right_width: f64,
}

impl RailPoint {
    /// Brings a point of the profile back to what is left of the rail.
    fn cut(&self, offset: f64) -> f64 {
        offset.clamp(-self.right_width, self.left_width)
    }
}

/// One side of the profile of a rail. It is visible from the right when going from the first point to
/// the second, looking at the profile from ahead of it.
struct RailEdge {
    material: &'static Material,
    points: [DVec2; 2],
    normals: [DVec2; 2],
    /// Texture coordinates of the points, from one foot to the other through the top.
    around: [f64; 2],
}

fn rail_edges() -> Vec<RailEdge> {
    let mirrored = |point: DVec2| DVec2::new(-point.x, point.y);
    let points = HALF_RAIL_PROFILE.map(|(x, y)| DVec2::new(x, y));
    let half_girth = points[0].x
        + points
            .windows(2)
            .map(|side| side[0].distance(side[1]))
            .sum::<f64>();
    let top = 0.5 * points[0].x / half_girth;
    let mut edges = vec![RailEdge {
        material: &RAIL_HEAD,
        points: [points[0], mirrored(points[0])],
        normals: [RAIL_CROWN_NORMAL, mirrored(RAIL_CROWN_NORMAL)],
        around: [0.5 + top, 0.5 - top],
    }];
    let mut from_top = top;
    for side in points.windows(2) {
        let start = from_top;
        from_top += 0.5 * side[0].distance(side[1]) / half_girth;
        let is_running_surface = side[0].y == 0.0;
        let (material, normals) = if is_running_surface {
            (&RAIL_HEAD, [RAIL_CORNER_NORMAL, RAIL_CROWN_NORMAL])
        } else {
            let upwards = side[0] - side[1];
            let normal = DVec2::new(upwards.y, -upwards.x).normalize();
            (&RAIL_SIDE, [normal; 2])
        };
        edges.push(RailEdge {
            material,
            points: [side[1], side[0]],
            normals,
            around: [0.5 + from_top, 0.5 + start],
        });
        edges.push(RailEdge {
            material,
            points: [side[0], side[1]].map(mirrored),
            normals: [normals[1], normals[0]].map(mirrored),
            around: [0.5 - start, 0.5 - from_top],
        });
    }
    edges
}

fn build_plain_rails(segment: &SegmentGeometry, range: Range<f64>) -> StaticMesh {
    let places = sweep_distances(segment, range.start, range.end);
    let mut builder = MeshBuilder::new(segment.pose_at(range.start).position);
    for offset in [-RAIL_CENTRE_OFFSET, RAIL_CENTRE_OFFSET] {
        let points: Vec<RailPoint> = places
            .iter()
            .map(|&distance| RailPoint {
                pose: segment.pose_at(distance),
                distance,
                offset,
                left_width: RAIL_FOOT_HALF_WIDTH,
                right_width: RAIL_FOOT_HALF_WIDTH,
            })
            .collect();
        builder.add_rail(&points, true);
    }
    builder.finish()
}

/// Right and left ends of the sleepers there, and half of the gap between their two blocks. `other`
/// is to the left of the track that owns the sleepers.
fn sleeper_ends(other_offset: Option<f64>) -> [f64; 3] {
    match other_offset {
        Some(offset) if offset.abs() < SHARED_SLEEPERS_OFFSET => [
            (offset - BLOCK_END).min(-BLOCK_END),
            (offset + BLOCK_END).max(BLOCK_END),
            0.0,
        ],
        _ => [-BLOCK_END, BLOCK_END, BLOCK_START],
    }
}

/// The bed and its sleepers.
fn build_ballast(
    segment: &SegmentGeometry,
    branches: &[SwitchBranch<'_>],
    start: f64,
    end: f64,
) -> BedChunk {
    let origin = segment.pose_at(start).position;
    let mut chunk = BedChunk {
        origin,
        vertices: Vec::new(),
        indices: Vec::new(),
        sleepers: Vec::new(),
        shared_slices: Vec::new(),
    };
    let other_at = |distance: f64| {
        branches
            .iter()
            .filter_map(|branch| branch.other_at(distance))
            .find(|other| other.offset.abs() < NEIGHBOUR_OFFSET)
    };
    // The sleepers of the other branch, when this one lies on them.
    let sleeper_owner = |distance: f64| {
        other_at(distance)
            .filter(|other| other.owns_sleepers && other.offset.abs() < SHARED_SLEEPERS_OFFSET)
    };

    let has_neighbour =
        distances(start, end, OBSTACLE_SPACING).any(|place| other_at(place).is_some());
    let places = if has_neighbour {
        distances(start, end, SWEEP_STEPS[2]).collect()
    } else {
        sweep_distances(segment, start, end)
    };
    // Whether the last strip follows the patterns of the owner of the sleepers, and where these start.
    let mut strip: Option<(bool, f64)> = None;
    for pair in places.windows(2) {
        let is_shared = pair
            .iter()
            .all(|&distance| sleeper_owner(distance).is_some());
        let owner_at = |distance: f64| sleeper_owner(distance).filter(|_| is_shared);
        let (pattern_start, new_places) = match strip {
            Some((was_shared, pattern_start)) if was_shared == is_shared => {
                (pattern_start, &pair[1..])
            }
            _ => {
                let first = owner_at(pair[0]).map_or(pair[0], |owner| owner.distance);
                // Two periods before, because the other branch can go the other way.
                (
                    ((first / PATTERN_PERIOD).floor() - 2.0) * PATTERN_PERIOD,
                    pair,
                )
            }
        };
        strip = Some((is_shared, pattern_start));
        for &distance in new_places {
            chunk.vertices.extend(bed_section(
                &segment.pose_at(distance),
                origin,
                distance - pattern_start,
                other_at(distance),
                owner_at(distance).map(|owner| OtherBranch {
                    distance: owner.distance - pattern_start,
                    ..owner
                }),
            ));
        }
        let length = BED_SECTION_LENGTH as u32;
        let next = chunk.vertices.len() as u32 - length;
        for left in next - length..next - 1 {
            chunk
                .indices
                .extend([0, 1, length + 1, 0, length + 1, length].map(|corner| left + corner));
        }
    }

    // Counted from the start of the segment, so that the spacing is even across chunks.
    let first = (start / SLEEPER_SPACING - 0.5).ceil().max(0.0) as usize;
    for index in first.. {
        let distance = (index as f64 + 0.5) * SLEEPER_SPACING;
        if distance >= end {
            break;
        }
        if sleeper_owner(distance).is_some() {
            continue;
        }
        let pose = segment.pose_at(distance);
        let other_offset = other_at(distance).map(|other| other.offset);
        let [right_end, left_end, gap] = sleeper_ends(other_offset);
        let place = |offset: f64, neighbour_offset: Option<f64>| Sleeper {
            position: (pose.position + pose.orientation * DVec3::new(offset, 0.0, 0.0) - origin)
                .as_vec3()
                .to_array(),
            chunk: 0,
            orientation: pose.orientation.as_quat().to_array(),
            right_end: (right_end - offset) as f32,
            left_end: (left_end - offset) as f32,
            neighbour_offset: neighbour_offset
                .map_or(Sleeper::NO_NEIGHBOUR, |neighbour| neighbour as f32),
            distance: (distance % PATTERN_PERIOD) as f32,
        };
        chunk.sleepers.push(place(0.0, other_offset));
        let is_shared = gap == 0.0;
        if let Some(offset) = other_offset
            && is_shared
        {
            chunk.shared_slices.push(place(offset, Some(-offset)));
        }
    }
    chunk
}

/// From left to right. The patterns are those of the `owner` of the sleepers, or else of the track.
fn bed_section(
    pose: &TrackPose,
    origin: DVec3,
    distance: f64,
    other: Option<OtherBranch>,
    owner: Option<OtherBranch>,
) -> [BedVertex; BED_SECTION_LENGTH] {
    // The ground is level but the ballast leans in curves: its high side must still reach it.
    let (foot, foot_normal) = BED_PROFILE[2];
    let buried_foot = (foot + (foot - BED_PROFILE[1].0), foot_normal);
    let half = [buried_foot, BED_PROFILE[2], BED_PROFILE[1], BED_PROFILE[0]];
    // Each branch of a switch covers its side of the line halfway between both.
    let shared_edge = other
        .filter(|other| other.offset.abs() < SHARED_BED_OFFSET)
        .map(|other| {
            (
                other.offset * 0.5 + SHARED_BED_OVERLAP * other.side,
                other.side,
            )
        });
    let ends = match owner {
        Some(owner) => sleeper_ends(Some(-owner.offset * owner.direction)),
        None => sleeper_ends(other.map(|other| other.offset)),
    };
    std::array::from_fn(|index| {
        let is_left = index < half.len();
        let (point, normal) = half[if is_left {
            index
        } else {
            BED_SECTION_LENGTH - 1 - index
        }];
        let side = if is_left { 1.0 } else { -1.0 };
        let mut offset = side * point.x;
        let mut height = point.y;
        let mut normal = DVec3::new(side * normal.x, normal.y, 0.0);
        if let Some((edge, other_side)) = shared_edge
            && (offset - edge) * other_side > 0.0
        {
            offset = edge;
            height = ballast_height(edge);
            normal = DVec3::Y;
        }
        let place = pose.position + pose.orientation * DVec3::new(offset, height, 0.0) - origin;
        let track_position = match owner {
            Some(owner) => [(offset - owner.offset) * owner.direction, owner.distance],
            None => [offset, distance],
        };
        BedVertex {
            position: place.as_vec3().to_array(),
            normal: (pose.orientation * normal).as_vec3().to_array(),
            track_position: track_position.map(|value| value as f32),
            sleeper: ends.map(|end| end as f32),
        }
    })
}

/// What a mast must not stand in.
struct Obstacles {
    sight_lines: Vec<SightLine>,
    /// On the tracks, beside or below each signal and sign.
    signals: Vec<DVec3>,
    /// On one of the tracks. Their height is not known.
    level_crossings: Vec<DVec3>,
    /// Points of all tracks.
    tracks: PointGrid<(SegmentId, DVec3)>,
    platforms: PointGrid<PlatformPoint>,
}

/// Metres. What stands around a support is closer than this.
const OBSTACLE_REACH: f64 = WIDEST_PORTAL + 10.0;

/// By square cells, to find what is near a place without going through everything.
struct PointGrid<Item>(HashMap<(i64, i64), Vec<Item>>);

impl<Item> PointGrid<Item> {
    fn cell(position: DVec3) -> (i64, i64) {
        let index = |value: f64| (value / OBSTACLE_REACH).floor() as i64;
        (index(position.x), index(position.z))
    }

    fn insert(&mut self, position: DVec3, item: Item) {
        self.0.entry(Self::cell(position)).or_default().push(item);
    }

    /// All those within reach, and some farther ones.
    fn around(&self, position: DVec3) -> impl Iterator<Item = &Item> {
        let (east, south) = Self::cell(position);
        (-1..=1)
            .flat_map(move |x| (-1..=1).map(move |z| (east + x, south + z)))
            .filter_map(|cell| self.0.get(&cell))
            .flatten()
    }
}

struct PlatformPoint {
    /// In the middle of its track.
    position: DVec3,
    /// Level unit vectors, to the platform and along it.
    outward: DVec3,
    forward: DVec3,
}

/// What holds the wires at one place.
#[derive(Clone, Copy, Debug)]
enum Support {
    /// Metres from its track to the left.
    Mast { offset: f64 },
    /// Right and left posts, and what is between them.
    Portal { right: f64, left: f64 },
    /// The portal already built for another track.
    SharedPortal,
    /// Of a tunnel or of a covered section.
    Ceiling,
}

impl Obstacles {
    fn new(track: &Track, sight_lines: Vec<SightLine>) -> Self {
        let mut tracks = PointGrid(HashMap::new());
        for (id, segment) in track.segments() {
            for distance in distances(0.0, segment.length(), OBSTACLE_SPACING) {
                let position = segment.pose_at(distance).position;
                tracks.insert(position, (id, position));
            }
        }
        let mut platforms = PointGrid(HashMap::new());
        for platform in track.platforms() {
            let Some(segment) = track.segment(platform.segment) else {
                continue;
            };
            let side = match platform.side {
                Side::Left => 1.0,
                Side::Right => -1.0,
            };
            let start = (platform.start_distance - PLATFORM_RAMP).max(0.0);
            let end = (platform.end_distance + PLATFORM_RAMP).min(segment.length());
            for distance in distances(start, end, OBSTACLE_SPACING) {
                let pose = segment.pose_at(distance);
                let level = |axis: DVec3| (pose.orientation * axis).with_y(0.0).normalize();
                let point = PlatformPoint {
                    position: pose.position,
                    outward: level(DVec3::X * side),
                    forward: level(DVec3::Z),
                };
                platforms.insert(pose.position, point);
            }
        }
        let signals = track
            .signals()
            .iter()
            .map(|signal| (signal.segment, signal.distance))
            .chain(
                track
                    .signs()
                    .iter()
                    .map(|sign| (sign.segment, sign.distance)),
            )
            .filter_map(|(id, distance)| Some(track.segment(id)?.pose_at(distance).position))
            .collect();
        Self {
            sight_lines,
            signals,
            level_crossings: Vec::new(),
            tracks,
            platforms,
        }
    }

    /// Metres along the track that bring a support there clear of the signals and level crossings.
    fn move_from_obstacles(&self, pose: &TrackPose) -> f64 {
        let signals = self.signals.iter().map(|place| (place, SIGNAL_CLEARANCE));
        let crossings = self
            .level_crossings
            .iter()
            .map(|place| (place, LEVEL_CROSSING_CLEARANCE));
        signals
            .chain(crossings)
            .map(|(place, clearance)| ((*place - pose.position).with_y(0.0), clearance))
            .filter(|(to_place, _)| to_place.length() < WIDEST_PORTAL)
            .map(|(to_place, clearance)| (to_place.dot(pose.forward()), clearance))
            .filter(|(ahead, clearance)| ahead.abs() < *clearance)
            .min_by(|(first, _), (second, _)| first.abs().total_cmp(&second.abs()))
            .map_or(0.0, |(ahead, clearance)| ahead - clearance.copysign(ahead))
    }

    /// How the wires of this segment are held there. `portals` holds the feet of those built so far.
    fn choose_support(
        &self,
        id: SegmentId,
        pose: &TrackPose,
        portals: &[[DVec3; 2]],
    ) -> Option<Support> {
        let near = |position: DVec3| position.distance(pose.position) < OBSTACLE_REACH;
        let tracks: Vec<DVec3> = self
            .tracks
            .around(pose.position)
            .filter(|&&(other_id, position)| other_id != id && near(position))
            .map(|&(_, position)| position)
            .collect();
        let platforms: Vec<&PlatformPoint> = self
            .platforms
            .around(pose.position)
            .filter(|point| near(point.position))
            .collect();
        let sight_lines: Vec<&SightLine> = self
            .sight_lines
            .iter()
            .filter(|sight| sight.is_cut_by(pose.position, WIDEST_PORTAL))
            .collect();
        let is_clear = |offset: f64, keeps_sight: bool| {
            let place = pose.position + pose.orientation * DVec3::X * offset;
            let hides_signal = || {
                sight_lines
                    .iter()
                    .any(|sight| sight.is_cut_by(place, SIGHT_CLEARANCE))
            };
            !(keeps_sight && hides_signal())
                && tracks
                    .iter()
                    .all(|&track| (track - place).with_y(0.0).length() >= MAST_CLEARANCE)
                && platforms.iter().all(|point| !point.covers(place))
        };
        if portals
            .iter()
            .any(|posts| distance_to_beam(pose.position, posts) < 0.3)
        {
            return Some(Support::SharedPortal);
        }
        // Better in front of a signal than no support at all.
        [true, false].into_iter().find_map(|keeps_sight| {
            let is_clear = |&offset: &f64| is_clear(offset, keeps_sight);
            if let Some(offset) = MAST_OFFSETS.into_iter().find(is_clear) {
                return Some(Support::Mast { offset });
            }
            let find_post = |side: f64| {
                distances(MAST_OFFSETS[0], WIDEST_PORTAL, 0.5)
                    .map(|offset| offset * side)
                    .find(is_clear)
            };
            Some(Support::Portal {
                right: find_post(-1.0)?,
                left: find_post(1.0)?,
            })
        })
    }
}

impl PlatformPoint {
    fn covers(&self, place: DVec3) -> bool {
        let to_place = place - self.position;
        to_place.dot(self.forward).abs() <= OBSTACLE_SPACING * 0.5 + MAST_HALF_WIDTH
            && PLATFORM_REACH.contains(&to_place.dot(self.outward))
    }
}

/// Seen from above, in metres.
fn distance_to_beam(position: DVec3, posts: &[DVec3; 2]) -> f64 {
    let along = (posts[1] - posts[0]).with_y(0.0);
    let from_post = (position - posts[0]).with_y(0.0);
    let progress = (from_post.dot(along) / along.length_squared()).clamp(0.0, 1.0);
    (from_post - along * progress).length()
}

/// Where the wires of a segment are held. The ends stay in place, because the wires go on in the next
/// segment. The others can move a little to hang from a portal that is already there, or to leave room
/// for a signal.
fn support_distances(
    segment: &SegmentGeometry,
    obstacles: &Obstacles,
    portals: &[[DVec3; 2]],
) -> Vec<f64> {
    let mut places: Vec<f64> = distances(0.0, segment.length(), LONGEST_SPAN).collect();
    let last = places.len() - 1;
    for place in &mut places[1..last] {
        let pose = segment.pose_at(*place);
        let position = pose.position;
        let is_near =
            |posts: &&[DVec3; 2]| distance_to_beam(position, posts) < LONGEST_SUPPORT_MOVE;
        let Some(posts) = portals.iter().find(is_near) else {
            *place += obstacles.move_from_obstacles(&pose);
            continue;
        };
        let moved = distances(
            *place - LONGEST_SUPPORT_MOVE,
            *place + LONGEST_SUPPORT_MOVE,
            0.25,
        )
        .map(|distance| {
            let position = segment.pose_at(distance).position;
            (distance, distance_to_beam(position, posts))
        })
        .min_by(|(_, first), (_, second)| first.total_cmp(second));
        if let Some((distance, from_beam)) = moved
            && from_beam < 0.3
        {
            *place = distance;
        }
    }
    places
}

/// What brings the two wires closer together.
struct LowCeilings {
    /// As x and z in the world.
    road_bridges: Vec<DVec2>,
    /// Tunnels and covered sections.
    covered: Vec<StructureSection>,
}

impl LowCeilings {
    /// Metres along the track to the nearest covered section. Zero inside.
    fn distance_to_cover(&self, segment: SegmentId, distance: f64) -> f64 {
        self.covered
            .iter()
            .filter(|section| section.segment == segment)
            .map(|section| {
                (section.start_distance - distance)
                    .max(distance - section.end_distance)
                    .max(0.0)
            })
            .fold(f64::INFINITY, f64::min)
    }

    fn wire_spacing(&self, usual: f64, segment: SegmentId, distance: f64, position: DVec3) -> f64 {
        let to_bridge = self
            .road_bridges
            .iter()
            .map(|bridge| bridge.distance(DVec2::new(position.x, position.z)) - ROAD_BRIDGE_REACH)
            .fold(f64::INFINITY, f64::min);
        let nearest = to_bridge.min(self.distance_to_cover(segment, distance));
        let away = (nearest / LOW_WIRE_RAMP).clamp(0.0, 1.0);
        let share = away * away * (3.0 - 2.0 * away);
        WIRE_SPACING_UNDER_BRIDGE + (usual - WIRE_SPACING_UNDER_BRIDGE) * share
    }
}

/// The spans whose first support is on these chunks.
fn build_catenary(
    supported: &SupportedSegment,
    segment: &SegmentGeometry,
    ceilings: &LowCeilings,
    chunks: &Range<usize>,
) -> Vec<StaticMesh> {
    let id = supported.id;
    let mut meshes = Vec::new();
    for (span_index, span) in supported.supports.windows(2).enumerate() {
        let (start, support) = span[0];
        let (end, _) = span[1];
        if !chunks.contains(&chunk_of(segment.length(), start)) {
            continue;
        }
        let pose = segment.pose_at(start);
        let mut builder = MeshBuilder::new(pose.position);

        let stagger_here = stagger(span_index);
        let spacing_here = ceilings.wire_spacing(WIRE_SPACING_AT_MAST, id, start, pose.position);
        match support {
            Some(Support::Mast { offset }) => {
                let top = CONTACT_WIRE_HEIGHT + spacing_here + MAST_TOP_OVER_WIRES;
                add_post(&mut builder, &pose, offset, top);
                add_mast_arms(&mut builder, &pose, offset, stagger_here, spacing_here);
            }
            Some(Support::Portal { right, left }) => {
                for offset in [right, left] {
                    add_post(&mut builder, &pose, offset, MAST_TOP);
                }
                builder.add_box(
                    &GALVANISED_STEEL,
                    &pose,
                    DVec3::new(right, PORTAL_BEAM_HEIGHT - 0.15, -0.1),
                    DVec3::new(left, PORTAL_BEAM_HEIGHT + 0.15, 0.1),
                );
                add_portal_arms(&mut builder, &pose, stagger_here, spacing_here);
            }
            Some(Support::SharedPortal) => {
                add_portal_arms(&mut builder, &pose, stagger_here, spacing_here);
            }
            Some(Support::Ceiling) => add_ceiling_support(&mut builder, &pose, stagger_here),
            None => {}
        }

        let wire_point = |piece: usize, is_contact_wire: bool| {
            let progress = piece as f64 / WIRE_PIECES_PER_SPAN as f64;
            let distance = start + (end - start) * progress;
            let pose = segment.pose_at(distance);
            let sideways = stagger_here * (1.0 - 2.0 * progress);
            let sag = 4.0 * progress * (1.0 - progress);
            let spacing =
                WIRE_SPACING_AT_MAST + (WIRE_SPACING_AT_MIDDLE - WIRE_SPACING_AT_MAST) * sag;
            let spacing = ceilings.wire_spacing(spacing, id, distance, pose.position);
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

/// The feet of the masts and of the portals.
#[cfg(test)]
pub fn catenary_posts(track: &Track) -> Vec<DVec3> {
    let obstacles = Obstacles::new(
        track,
        crate::signal_placement::place_signals(track).sight_lines,
    );
    let mut portals = Vec::new();
    let mut posts = Vec::new();
    for (id, segment) in track.segments() {
        let places = support_distances(segment, &obstacles, &portals);
        for &distance in &places[..places.len() - 1] {
            let pose = segment.pose_at(distance);
            let post = |offset: f64| pose.position + pose.orientation * DVec3::X * offset;
            match obstacles.choose_support(id, &pose, &portals) {
                Some(Support::Mast { offset }) => posts.push(post(offset)),
                Some(Support::Portal { right, left }) => {
                    let feet = [right, left].map(post);
                    posts.extend(feet);
                    portals.push(feet);
                }
                Some(Support::SharedPortal | Support::Ceiling) | None => {}
            }
        }
    }
    posts
}

fn stagger(span_index: usize) -> f64 {
    if span_index.is_multiple_of(2) {
        WIRE_STAGGER
    } else {
        -WIRE_STAGGER
    }
}

fn add_post(builder: &mut MeshBuilder, pose: &TrackPose, offset: f64, top: f64) {
    builder.add_box(
        &GALVANISED_STEEL,
        pose,
        DVec3::new(offset - MAST_HALF_WIDTH, BALLAST_FOOT.y, -MAST_HALF_WIDTH),
        DVec3::new(offset + MAST_HALF_WIDTH, top, MAST_HALF_WIDTH),
    );
}

fn add_mast_arms(
    builder: &mut MeshBuilder,
    pose: &TrackPose,
    offset: f64,
    stagger: f64,
    wire_spacing: f64,
) {
    let place = |x: f64, y: f64| pose.position + pose.orientation * DVec3::new(x, y, 0.0);
    let catenary_wire_height = CONTACT_WIRE_HEIGHT + wire_spacing;
    let arm_joint = place(offset.signum() * 0.9, CONTACT_WIRE_HEIGHT + 0.35);
    for (from, to, radius) in [
        (
            place(offset, catenary_wire_height + 0.2),
            place(stagger, catenary_wire_height),
            0.025,
        ),
        (
            place(offset, CONTACT_WIRE_HEIGHT + 0.1),
            place(stagger, catenary_wire_height),
            0.03,
        ),
        (place(offset, CONTACT_WIRE_HEIGHT + 0.35), arm_joint, 0.022),
        (arm_joint, place(stagger, CONTACT_WIRE_HEIGHT), 0.015),
    ] {
        builder.add_rod(&GALVANISED_STEEL, from, to, radius);
    }
}

/// A bar under a ceiling, with an insulator on each side of the wires.
fn add_ceiling_support(builder: &mut MeshBuilder, pose: &TrackPose, stagger: f64) {
    let wire_top = CONTACT_WIRE_HEIGHT + WIRE_SPACING_UNDER_BRIDGE;
    let mut add_box = |left: f64, right: f64, bottom: f64, top: f64| {
        builder.add_box(
            &GALVANISED_STEEL,
            pose,
            DVec3::new(stagger + left, bottom, -0.03),
            DVec3::new(stagger + right, top, 0.03),
        );
    };
    add_box(-0.35, 0.35, wire_top, wire_top + 0.03);
    add_box(-0.3, -0.22, wire_top + 0.03, wire_top + 0.13);
    add_box(0.22, 0.3, wire_top + 0.03, wire_top + 0.13);
}

/// Between the beam above the tracks and the wires of one of them.
fn add_portal_arms(builder: &mut MeshBuilder, pose: &TrackPose, stagger: f64, wire_spacing: f64) {
    let place = |x: f64, y: f64| pose.position + pose.orientation * DVec3::new(x, y, 0.0);
    let catenary_wire_height = CONTACT_WIRE_HEIGHT + wire_spacing;
    let arm_joint = place(1.0, CONTACT_WIRE_HEIGHT + 0.35);
    for (from, to, radius) in [
        (
            place(stagger, PORTAL_BEAM_HEIGHT),
            place(stagger, catenary_wire_height),
            0.03,
        ),
        (place(1.0, PORTAL_BEAM_HEIGHT), arm_joint, 0.035),
        (arm_joint, place(stagger, CONTACT_WIRE_HEIGHT), 0.015),
    ] {
        builder.add_rod(&GALVANISED_STEEL, from, to, radius);
    }
}

const QUAD_INDICES: [u32; 6] = [0, 1, 2, 0, 2, 3];

/// Metres to the right and upwards on a flat surface, seen from outside: where its texture goes. The
/// same for all the faces of a mesh that are in the same direction, so that the texture goes on from
/// one to the next.
fn surface_coordinates(position: DVec3, normal: DVec3) -> DVec2 {
    /// Of a level surface, whose texture follows the east.
    const LOWEST_SLOPE: f64 = 0.02;
    let normal = normal.normalize_or(DVec3::Y);
    let level = DVec3::Y.cross(normal);
    let right = if level.length() < LOWEST_SLOPE {
        DVec3::X
    } else {
        level.normalize()
    };
    DVec2::new(position.dot(right), position.dot(normal.cross(right)))
}

/// `axis_offset` and `half_width` are those of a thin object, see `Vertex`. Zero for anything else.
pub fn vertex(position: DVec3, normal: DVec3, axis_offset: DVec3, half_width: f64) -> Vertex {
    Vertex {
        position: position.as_vec3().to_array(),
        normal: normal.as_vec3().normalize_or(Vec3::Y).to_array(),
        texture_coordinates: surface_coordinates(position, normal).as_vec2().to_array(),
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

    /// The same, with the place of each corner on the texture: metres to the right and upwards.
    pub fn add_mapped_quad(&mut self, material: &'static Material, corners: [(DVec3, DVec2); 4]) {
        let first = self.vertices.len();
        self.add_quad(material, corners.map(|(corner, _)| corner));
        for (vertex, (_, place)) in self.vertices[first..].iter_mut().zip(corners) {
            vertex.texture_coordinates = place.as_vec2().to_array();
        }
    }

    /// The points go forward. A rail that carries no wheel has a rusty top.
    fn add_rail(&mut self, points: &[RailPoint], is_running: bool) {
        let origin = self.origin;
        // Whole periods of the texture before the rail, for precision.
        let texture_start = (points[0].distance / RAIL_PERIOD).floor() * RAIL_PERIOD;
        for edge in rail_edges() {
            let vertices = points.iter().flat_map(|point| {
                [0, 1].map(|end| {
                    let offset = point.cut(edge.points[end].x);
                    let place = DVec3::new(point.offset + offset, edge.points[end].y, 0.0);
                    let from_top = edge.around[end] - 0.5;
                    let around = if is_running {
                        edge.around[end]
                    } else {
                        0.5 + from_top.signum() * from_top.abs().max(0.25)
                    };
                    let along = (point.distance - texture_start) / RAIL_PERIOD;
                    let orientation = point.pose.orientation;
                    Vertex {
                        texture_coordinates: [around as f32, along as f32],
                        ..vertex(
                            point.pose.position + orientation * place - origin,
                            orientation * edge.normals[end].extend(0.0),
                            orientation * DVec3::X * offset,
                            RAIL_HEAD_HALF_WIDTH,
                        )
                    }
                })
            });
            let indices = (0..points.len() as u32 - 1)
                .flat_map(|index| [0, 1, 3, 0, 3, 2].map(|corner| 2 * index + corner));
            let material = if is_running {
                edge.material
            } else {
                &RAIL_SIDE
            };
            self.add_triangles(material, vertices, indices);
        }
    }

    /// Closes a rail. Its front is what is seen from ahead.
    fn add_rail_end(&mut self, point: &RailPoint, is_front: bool) {
        for side in HALF_RAIL_PROFILE.windows(2) {
            let place = |sign: f64, (x, y): (f64, f64)| {
                let across = point.offset + point.cut(sign * x);
                point.pose.position + point.pose.orientation * DVec3::new(across, y, 0.0)
            };
            // Counter-clockwise seen from behind, then from ahead.
            let mut corners = [
                place(1.0, side[0]),
                place(1.0, side[1]),
                place(-1.0, side[1]),
                place(-1.0, side[0]),
            ];
            if is_front {
                corners.reverse();
            }
            // A single place of the texture of the rails.
            self.add_mapped_quad(&RAIL_SIDE, corners.map(|corner| (corner, DVec2::ZERO)));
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
                    night_luminance: material.night_luminance,
                    casts_shadow: material.casts_shadow,
                    surface: material.surface,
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

#[cfg(test)]
mod tests {
    use glam::Quat;
    use railer_sim::format::track::{LayoutElement, Node, ProfileElement};

    use super::*;
    use crate::signal_placement::place_signals;
    use crate::terrain::test_support::test_route;

    #[test]
    fn the_blocks_of_a_segment_make_it_whole() {
        let (mut file, ..) = test_route();
        let long = &mut file.segments[0];
        long.layout = vec![LayoutElement::Straight { length: 2540.0 }];
        long.profile = vec![ProfileElement::Gradient {
            length: 2540.0,
            per_mille: 0.0,
        }];
        long.cant = Vec::new();
        let id = long.id;
        // Its ends no longer meet the others.
        let ends = file
            .segments
            .iter()
            .flat_map(|segment| [SegmentEnd::Start(segment.id), SegmentEnd::End(segment.id)]);
        file.nodes = (1..)
            .zip(ends)
            .map(|(id, end)| Node {
                id: NodeId(id),
                kind: NodeKind::TrackEnd(end),
            })
            .collect();
        let track = Track::new(&file).unwrap();
        let builder = TrackBuilder::new(&file, &track, &SceneryFile::empty());
        let supports = builder.place_supports(place_signals(&track).sight_lines);
        let supported = supports.iter().find(|supported| supported.id == id);
        let supported = supported.unwrap();
        let segment = track.segment(id).unwrap();
        assert_eq!(block_count(segment.length()), 3);
        let size = |meshes: &TrackMeshes| {
            let bytes = meshes.rails.iter().chain(&meshes.equipment);
            (
                bytes.map(PreparedMesh::byte_count).sum::<u64>(),
                meshes
                    .ballast
                    .iter()
                    .map(|chunk| (chunk.indices.len(), chunk.sleepers.len()))
                    .fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1)),
                meshes.blades.len(),
            )
        };
        let chunk_count = chunks_of(segment.length()).0;
        let whole = size(&builder.build_chunks(supported, segment, 0..chunk_count));
        let mut blocks = TrackMeshes::default();
        for block in 0..3 {
            let meshes = builder.build_block(supported, block);
            blocks.rails.extend(meshes.rails);
            blocks.equipment.extend(meshes.equipment);
            blocks.ballast.extend(meshes.ballast);
            blocks.blades.extend(meshes.blades);
        }
        assert_eq!(size(&blocks), whole);
    }

    #[test]
    fn branches_of_a_switch_share_their_sleepers_and_have_a_frog() {
        let (file, track, _) = test_route();
        let ids = [SegmentId(2), SegmentId(3)];
        let [through, diverging] = ids.map(|id| {
            let segment = track.segment(id).unwrap();
            let branches = switch_branches(&file, &track, id, segment);
            assert_eq!(branches.len(), 2, "one switch at each end");
            let crossing = branches[0].find_offset(CROSSING_OFFSET).unwrap();
            // A curve of 500 m leaves the straight track by 1.5 m after 39 m.
            assert!((crossing - 38.8).abs() < 0.5, "{crossing}");
            build_ballast(segment, &branches, 0.0, 100.0)
        });
        assert!(through.sleepers.len() > 160);
        let shared_count = through.shared_slices.len();
        assert!(shared_count > 50, "{shared_count}");
        // The other branch has its own sleepers only where they are no longer shared. The limit can
        // fall on either side of one of them.
        let count = diverging.sleepers.len() + shared_count;
        assert!(count.abs_diff(through.sleepers.len()) <= 1, "{count}");
        assert!(diverging.shared_slices.is_empty());

        // The tip of an open blade is away from the rail that it leans against when it is closed.
        let segment = track.segment(SegmentId(2)).unwrap();
        for branch in switch_branches(&file, &track, SegmentId(2), segment) {
            let blade = branch.build_blade().unwrap();
            let start = branch.find_offset(BLADE_START_OFFSET).unwrap();
            let pose = segment.pose_at(branch.segment_distance(start));
            let left = pose.orientation * DVec3::X;
            let tip = pose.position + left * branch.side * RAIL_CENTRE_OFFSET - blade.mesh.origin;
            let turn = Quat::from_axis_angle(blade.axis, blade.largest_turn);
            let opening = (turn * tip.as_vec3()).as_dvec3() - tip;
            assert!((opening.dot(left) * branch.side + BLADE_OPENING).abs() < 0.001);
        }
        for sleeper in &through.sleepers[..shared_count] {
            assert!(sleeper.left_end - sleeper.right_end >= 2.4);
        }
    }
}
