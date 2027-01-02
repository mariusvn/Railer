//! Station platforms, generated along the track. Their surface stays level across, even where the
//! track is canted.

use std::collections::HashMap;

use glam::{DVec2, DVec3};
use railer_sim::format::track::{Platform, SegmentId, Side};
use railer_sim::track::{SegmentGeometry, Track, TrackPose};

use crate::mesh::{StaticMesh, Surface};
use crate::processor_cores::map_in_parallel;
use crate::track_mesh::{Material, MeshBuilder};

/// Metres of platform in one mesh.
const CHUNK_LENGTH: f64 = 100.0;
const SWEEP_STEP: f64 = 2.5;

/// From the middle of a straight track, measured in the plane of the rails.
// Estimated: 1.65 m is the usual European limit for platforms 0.55 m high, plus 5 cm for laying them.
const EDGE_OFFSET: f64 = 1.70;
/// Square metres: divided by the radius, widens the gap in curves, where the ends and the middle of
/// cars overhang.
// Estimated: the usual European value, not checked in EN 15273-3.
const CURVE_WIDENING: f64 = 3.75;

// Estimated: 2.5 to 4 m measured between Vic-Mireval and Frontignan (docs/survey).
const USUAL_WIDTH: f64 = 3.5;
const NARROWEST_WIDTH: f64 = 0.8;
/// Two platforms back to back, with at most this much between their edges, are one island.
const WIDEST_ISLAND: f64 = 14.0;
/// From the back of a platform to the middle of another track, which has no platform there.
const BACK_CLEARANCE: f64 = 2.3;

/// Rise per metre of the ramps, which start at both ends of the platform.
// Estimated.
const RAMP_STEEPNESS: f64 = 0.12;
/// Of the lower end of the ramps, from the top of the rails.
const RAMP_FOOT: f64 = -0.25;
/// Bottom of the walls from the top of the rails, inside the ground.
const WALL_FOOT: f64 = -2.0;

const COPING_THICKNESS: f64 = 0.14;
/// Of the wall behind the front of the coping.
const COPING_OVERHANG: f64 = 0.08;
// The tactile strip starts 0.50 m from the edge and is 0.40 m wide: NF P 98-351, reduced width. The
// place of the white line is estimated.
const COPING_END: f64 = 0.50;
const TACTILE_STRIP_END: f64 = 0.90;
const LINE_START: f64 = 1.00;
/// Metres from the edge that stay free.
pub const LINE_END: f64 = 1.12;
pub const KERB_WIDTH: f64 = 0.12;

/// Metres along the platform: a whole number of times the size of each texture below, which starts
/// again without a seam.
const SURFACE_PERIOD: f64 = 10.0;
const CONCRETE: Surface = Surface::new("concrete_wall", 2.5, 1.0, 0.8);
const SMOOTH_CONCRETE: Surface = Surface::new("concrete_wall", 2.5, 0.6, 0.6);
/// Its fine grain is that of worn asphalt.
const ASPHALT_GRAIN: Surface = Surface::new("cast_metal", 0.5, 1.0, 0.6);

const fn matte(surface: Surface, red: f32, green: f32, blue: f32) -> Material {
    Material {
        base_color: [red, green, blue],
        metallic: 0.0,
        roughness: 0.9,
        night_luminance: 0.0,
        casts_shadow: true,
        surface: Some(surface),
    }
}

static WALL: Material = matte(CONCRETE, 0.33, 0.31, 0.28);
static COPING: Material = matte(CONCRETE, 0.50, 0.48, 0.44);
static TACTILE_STRIP: Material = matte(SMOOTH_CONCRETE, 0.60, 0.59, 0.55);
static WHITE_LINE: Material = matte(ASPHALT_GRAIN, 0.75, 0.75, 0.73);
static ASPHALT: Material = matte(ASPHALT_GRAIN, 0.075, 0.075, 0.078);

/// Metres from the edge of a platform. A track further away changes nothing: the platform has its usual
/// width, and is not an island.
const FACING_RANGE: f64 = 40.0;
const _: () = assert!(FACING_RANGE > WIDEST_ISLAND + 2.0 * EDGE_OFFSET);
const _: () = assert!(FACING_RANGE > USUAL_WIDTH + BACK_CLEARANCE);
/// Side of the squares that sort the tracks, in metres.
const SQUARE_SIZE: f64 = 50.0;

/// A cross-section of a platform.
pub struct Section {
    /// Top of the edge, on the side of the track.
    pub edge: DVec3,
    /// Level unit vector, from the track to the platform.
    pub outward: DVec3,
    pub width: f64,
    /// Bottom of the walls, below the edge.
    foot: f64,
    /// Metres along the segment.
    distance: f64,
}

/// Another track beside the platform, where the cross-section meets it.
struct FacingTrack {
    segment: SegmentId,
    distance: f64,
    /// Metres from the edge of the platform.
    gap: f64,
}

struct TrackChord {
    segment: SegmentId,
    start_distance: f64,
    end_distance: f64,
    start: DVec3,
    end: DVec3,
}

/// `chords` are those of this track.
pub fn build_platform_meshes(track: &Track, chords: &TrackChords) -> Vec<StaticMesh> {
    map_in_parallel(track.platforms(), |platform| {
        build_platform(track, chords, platform)
    })
    .into_iter()
    .flatten()
    .collect()
}

/// From the middle of the track to the edge of a platform. `curvature` is in 1/m.
fn edge_offset(curvature: f64) -> f64 {
    EDGE_OFFSET + CURVE_WIDENING * curvature.abs()
}

/// Straight pieces of all tracks, to find the ones beside a platform.
pub struct TrackChords {
    all: Vec<TrackChord>,
    /// The places in `all` of those that touch each square of the ground.
    squares: HashMap<[i32; 2], Vec<u32>>,
}

impl TrackChords {
    pub fn new(track: &Track) -> Self {
        let all = list_chords(track);
        let mut squares: HashMap<[i32; 2], Vec<u32>> = HashMap::new();
        for (index, chord) in (0..).zip(&all) {
            for square in squares_between(plan(chord.start), plan(chord.end)) {
                squares.entry(square).or_default().push(index);
            }
        }
        Self { all, squares }
    }

    /// Those that can cross the line between two places, and others, in the order of the tracks.
    fn near(&self, first: DVec2, last: DVec2) -> impl Iterator<Item = &TrackChord> {
        let mut indices: Vec<u32> = squares_between(first, last)
            .filter_map(|square| self.squares.get(&square))
            .flatten()
            .copied()
            .collect();
        indices.sort_unstable();
        indices.dedup();
        indices.into_iter().map(|index| &self.all[index as usize])
    }
}

/// A place seen from the nearest point of a track.
pub struct BesideTrack {
    pub segment: SegmentId,
    /// Metres along the segment.
    pub distance: f64,
    pub pose: TrackPose,
    /// Metres to the left, across the track.
    pub offset: f64,
}

/// Metres past the end of a segment that still count as beside it, where two of them meet.
const JOINT_REACH: f64 = 0.5;

impl TrackChords {
    /// One for each segment within `reach` metres, seen from above.
    pub fn tracks_beside(&self, track: &Track, place: DVec3, reach: f64) -> Vec<BesideTrack> {
        let point = plan(place);
        let mut nearest: HashMap<SegmentId, (f64, f64)> = HashMap::new();
        for chord in self.near(point - reach, point + reach) {
            let along = plan(chord.end - chord.start);
            let share = (point - plan(chord.start)).dot(along) / along.length_squared();
            let share = share.clamp(0.0, 1.0);
            let gap = point.distance(plan(chord.start) + along * share);
            let known = nearest.get(&chord.segment);
            if gap <= reach && known.is_none_or(|&(known_gap, _)| gap < known_gap) {
                let length = chord.end_distance - chord.start_distance;
                nearest.insert(chord.segment, (gap, chord.start_distance + length * share));
            }
        }
        nearest
            .into_iter()
            .filter_map(|(segment, (_, distance))| {
                let pose = track.segment(segment)?.pose_at(distance);
                let left = plan(pose.orientation * DVec3::X).normalize_or(DVec2::X);
                let from_track = point - plan(pose.position);
                let is_beside = left.perp_dot(from_track).abs() <= JOINT_REACH;
                is_beside.then(|| BesideTrack {
                    segment,
                    distance,
                    pose,
                    offset: from_track.dot(left),
                })
            })
            .collect()
    }
}

/// Those that touch the rectangle around two places.
fn squares_between(first: DVec2, last: DVec2) -> impl Iterator<Item = [i32; 2]> {
    let square = |place: DVec2| (place / SQUARE_SIZE).floor().as_ivec2();
    let (low, high) = (square(first.min(last)), square(first.max(last)));
    (low.x..=high.x).flat_map(move |x| (low.y..=high.y).map(move |y| [x, y]))
}

fn plan(position: DVec3) -> DVec2 {
    DVec2::new(position.x, position.z)
}

fn list_chords(track: &Track) -> Vec<TrackChord> {
    const LENGTH: f64 = 5.0;
    let mut chords = Vec::new();
    for (id, segment) in track.segments() {
        let count = (segment.length() / LENGTH).ceil().max(1.0) as usize;
        let length = segment.length() / count as f64;
        for index in 0..count {
            let start_distance = index as f64 * length;
            let end_distance = start_distance + length;
            chords.push(TrackChord {
                segment: id,
                start_distance,
                end_distance,
                start: segment.pose_at(start_distance).position,
                end: segment.pose_at(end_distance).position,
            });
        }
    }
    chords
}

/// `chords` are those of the whole track.
/// Along the segment, in metres.
pub fn extent_with_ramps(platform: &Platform, segment: &SegmentGeometry) -> [f64; 2] {
    let ramp_length = (platform.height - RAMP_FOOT) / RAMP_STEEPNESS;
    [
        (platform.start_distance - ramp_length).max(0.0),
        (platform.end_distance + ramp_length).min(segment.length()),
    ]
}

pub fn build_platform(track: &Track, chords: &TrackChords, platform: &Platform) -> Vec<StaticMesh> {
    let Some(segment) = track.segment(platform.segment) else {
        return Vec::new();
    };
    let [start, end] = extent_with_ramps(platform, segment);
    let mut distances = vec![start];
    for (from, to) in [
        (start, platform.start_distance),
        (platform.start_distance, platform.end_distance),
        (platform.end_distance, end),
    ] {
        let step_count = ((to - from) / SWEEP_STEP).ceil().max(0.0) as usize;
        distances.extend(
            (1..=step_count).map(|step| from + (to - from) * step as f64 / step_count as f64),
        );
    }
    let sections: Vec<Section> = distances
        .iter()
        .map(|&distance| section_at(track, chords, platform, segment, distance))
        .collect();

    let sections_per_chunk = (CHUNK_LENGTH / SWEEP_STEP) as usize;
    let last = sections.len() - 1;
    (0..last)
        .step_by(sections_per_chunk)
        .map(|first| {
            let chunk = &sections[first..=(first + sections_per_chunk).min(last)];
            let mut builder = MeshBuilder::new(chunk[0].edge);
            for pair in chunk.windows(2) {
                add_piece(&mut builder, platform.side, &pair[0], &pair[1]);
            }
            if first == 0 {
                add_end(&mut builder, platform.side, &sections[0], false);
            }
            if first + sections_per_chunk >= last {
                add_end(&mut builder, platform.side, &sections[last], true);
            }
            builder.finish()
        })
        .collect()
}

/// Unit vector towards the platform, in the plane of the rails.
fn towards_platform(pose: &TrackPose, side: Side) -> DVec3 {
    match side {
        Side::Left => pose.orientation * DVec3::X,
        Side::Right => pose.orientation * DVec3::NEG_X,
    }
}

pub fn section_at(
    track: &Track,
    chords: &TrackChords,
    platform: &Platform,
    segment: &SegmentGeometry,
    distance: f64,
) -> Section {
    let distance_from_end = (platform.start_distance - distance)
        .max(distance - platform.end_distance)
        .max(0.0);
    let height = platform.height - RAMP_STEEPNESS * distance_from_end;
    let pose = segment.pose_at(distance);
    let sideways = towards_platform(&pose, platform.side);
    let edge = pose.position
        + sideways * edge_offset(segment.curvature_at(distance))
        + pose.orientation * DVec3::Y * height;
    let outward = sideways.with_y(0.0).normalize_or(DVec3::X);
    Section {
        edge,
        outward,
        width: width_at(track, chords, platform, edge, outward),
        foot: height - WALL_FOOT,
        distance,
    }
}

/// The usual width when there is room for it, half of an island when another platform is behind.
fn width_at(
    track: &Track,
    chords: &TrackChords,
    platform: &Platform,
    edge: DVec3,
    outward: DVec3,
) -> f64 {
    let Some(facing) = nearest_facing_track(chords, platform.segment, edge, outward) else {
        return USUAL_WIDTH;
    };
    let other_edge_gap = track.segment(facing.segment).and_then(|other| {
        let pose = other.pose_at(facing.distance);
        let is_back_to_back = track.platforms().iter().any(|candidate| {
            candidate.segment == facing.segment
                && (candidate.start_distance..=candidate.end_distance).contains(&facing.distance)
                && towards_platform(&pose, candidate.side).dot(outward) < 0.0
        });
        is_back_to_back.then(|| facing.gap - edge_offset(other.curvature_at(facing.distance)))
    });
    let width = match other_edge_gap {
        Some(gap) if gap <= WIDEST_ISLAND => gap * 0.5,
        _ => (facing.gap - BACK_CLEARANCE).min(USUAL_WIDTH),
    };
    width.max(NARROWEST_WIDTH)
}

/// Where the middle of another platform faces this one, when they are the two sides of an island.
pub fn island_middle(
    track: &Track,
    chords: &TrackChords,
    other: &Platform,
    platform: &Platform,
) -> Option<f64> {
    let middle = f64::midpoint(other.start_distance, other.end_distance);
    let section = section_at(track, chords, other, track.segment(other.segment)?, middle);
    let facing = nearest_facing_track(chords, other.segment, section.edge, section.outward)?;
    let pose = track.segment(platform.segment)?.pose_at(facing.distance);
    let is_behind = facing.segment == platform.segment
        && facing.gap <= WIDEST_ISLAND + EDGE_OFFSET
        && (platform.start_distance..=platform.end_distance).contains(&facing.distance)
        && towards_platform(&pose, platform.side).dot(section.outward) < 0.0;
    is_behind.then_some(facing.distance)
}

/// Closer than `FACING_RANGE`, or a little further.
fn nearest_facing_track(
    chords: &TrackChords,
    own_segment: SegmentId,
    edge: DVec3,
    outward: DVec3,
) -> Option<FacingTrack> {
    let direction = plan(outward);
    let start = plan(edge);
    chords
        .near(start, start + direction * FACING_RANGE)
        .filter(|chord| chord.segment != own_segment)
        .filter_map(|chord| {
            let along = plan(chord.end - chord.start);
            let to_start = plan(chord.start - edge);
            let sine = direction.perp_dot(along);
            if sine.abs() < 1e-6 {
                return None;
            }
            let gap = to_start.perp_dot(along) / sine;
            let share = to_start.perp_dot(direction) / sine;
            (gap > 0.0 && (0.0..=1.0).contains(&share)).then_some(FacingTrack {
                segment: chord.segment,
                distance: chord.start_distance
                    + (chord.end_distance - chord.start_distance) * share,
                gap,
            })
        })
        .min_by(|first, second| first.gap.total_cmp(&second.gap))
}

/// Distance from the edge and height above it, from the foot of the front wall to that of the back
/// one, each with the material of the surface up to the next point.
fn profile(section: &Section) -> [(DVec2, &'static Material); 10] {
    let top = |distance: f64| DVec2::new(distance.min(section.width - KERB_WIDTH), 0.0);
    [
        (DVec2::new(COPING_OVERHANG, -section.foot), &WALL),
        (DVec2::new(COPING_OVERHANG, -COPING_THICKNESS), &COPING),
        (DVec2::new(0.0, -COPING_THICKNESS), &COPING),
        (DVec2::ZERO, &COPING),
        (top(COPING_END), &TACTILE_STRIP),
        (top(TACTILE_STRIP_END), &ASPHALT),
        (top(LINE_START), &WHITE_LINE),
        (top(LINE_END), &ASPHALT),
        (top(section.width), &COPING),
        (DVec2::new(section.width, 0.0), &WALL),
    ]
}

impl Section {
    fn place(&self, point: DVec2) -> DVec3 {
        self.edge + self.outward * point.x + DVec3::Y * point.y
    }

    fn back_foot(&self) -> DVec2 {
        DVec2::new(self.width, -self.foot)
    }

    /// Metres from the edge to a point of the profile, along it: negative down the front wall.
    fn distance_around(&self, point: DVec2) -> f64 {
        if point.x < self.width {
            point.x + point.y
        } else {
            point.x - point.y
        }
    }
}

fn add_piece(builder: &mut MeshBuilder, side: Side, start: &Section, end: &Section) {
    let start_profile = profile(start);
    let end_profile = profile(end);
    let texture_start = (start.distance / SURFACE_PERIOD).floor() * SURFACE_PERIOD;
    let corner = |section: &Section, point: DVec2| {
        let along = section.distance - texture_start;
        let place = DVec2::new(along, section.distance_around(point));
        (section.place(point), place)
    };
    for (index, (point, material)) in start_profile.into_iter().enumerate() {
        let next = start_profile
            .get(index + 1)
            .map_or(start.back_foot(), |(next, _)| *next);
        let end_next = end_profile
            .get(index + 1)
            .map_or(end.back_foot(), |(next, _)| *next);
        let is_empty =
            point.distance(next) < 0.001 && end_profile[index].0.distance(end_next) < 0.001;
        if !is_empty {
            add_quad_on_side(
                builder,
                material,
                side,
                [
                    corner(start, point),
                    corner(end, end_profile[index].0),
                    corner(end, end_next),
                    corner(start, next),
                ],
            );
        }
    }
}

/// The vertical face where a ramp stops.
fn add_end(builder: &mut MeshBuilder, side: Side, section: &Section, is_last: bool) {
    for (material, left, right, bottom, top) in [
        (&COPING, 0.0, COPING_OVERHANG, -COPING_THICKNESS, 0.0),
        (&WALL, COPING_OVERHANG, section.width, -section.foot, 0.0),
    ] {
        let mut corners = [(right, bottom), (left, bottom), (left, top), (right, top)]
            .map(|(distance, height)| DVec2::new(distance, height))
            .map(|place| (section.place(place), place));
        if is_last {
            corners.reverse();
        }
        add_quad_on_side(builder, material, side, corners);
    }
}

/// Corners are counter-clockwise for a platform on the left of its track.
fn add_quad_on_side(
    builder: &mut MeshBuilder,
    material: &'static Material,
    side: Side,
    mut corners: [(DVec3, DVec2); 4],
) {
    if side == Side::Right {
        corners.reverse();
    }
    builder.add_mapped_quad(material, corners);
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use railer_sim::format::read_file;
    use railer_sim::format::track::{PlatformId, TrackFile};

    use super::*;

    #[test]
    fn the_edge_keeps_its_distance_from_the_rails_in_a_canted_curve() {
        const CURVE: SegmentId = SegmentId(4);
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/routes/test_route/track.ron");
        for side in [Side::Left, Side::Right] {
            let mut file: TrackFile = read_file(&path).unwrap();
            // Within the arc of 600 m, ramps included, with a constant cant of 100 mm.
            file.platforms = vec![Platform {
                id: PlatformId(1),
                station: "Curve".to_owned(),
                track: "1".to_owned(),
                segment: CURVE,
                start_distance: 100.0,
                end_distance: 350.0,
                side,
                height: 0.55,
                is_furnished: true,
            }];
            let track = Track::new(&file).unwrap();
            let segment = track.segment(CURVE).unwrap();
            let poses: Vec<TrackPose> = (0..=3000)
                .map(|step| segment.pose_at(80.0 + 0.1 * f64::from(step)))
                .collect();

            let mut nearest = f64::INFINITY;
            for mesh in build_platform_meshes(&track, &TrackChords::new(&track)) {
                for vertex in &mesh.vertices {
                    let point = DVec3::from_array(vertex.position.map(f64::from)) + mesh.origin;
                    let pose = poses
                        .iter()
                        .min_by(|first, second| {
                            let distance = |pose: &TrackPose| pose.position.distance(point);
                            distance(first).total_cmp(&distance(second))
                        })
                        .unwrap();
                    let in_track = pose.orientation.conjugate() * (point - pose.position);
                    let sideways = match side {
                        Side::Left => in_track.x,
                        Side::Right => -in_track.x,
                    };
                    if in_track.y > 0.0 {
                        nearest = nearest.min(sideways);
                    }
                }
            }
            let expected = EDGE_OFFSET + CURVE_WIDENING / 600.0;
            assert!((nearest - expected).abs() < 0.02, "{side:?}: {nearest}");
        }
    }
}
