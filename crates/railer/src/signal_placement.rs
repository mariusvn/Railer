//! Where the signals and the signs of a route stand: masts beside the tracks, gantries above them, and
//! the models that make them. Only from the track, so that the editor and the game show the same.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::sync::LazyLock;

use glam::{DQuat, DVec2, DVec3, Vec3};
use railer_sim::format::track::{
    SegmentId, Side, SignKind, Signal, SignalId, SignalKind, SignalMount, TravelDirection,
};
use railer_sim::track::{SegmentGeometry, Track, TrackPose};
use serde::Deserialize;

use crate::track_mesh::BALLAST_FOOT;
use crate::vegetation::distance_to_line;

/// A chord of this length stays within 2 cm of a curve of 150 m.
const PIECE_LENGTH: f64 = 5.0;
/// Metres around a signal where tracks and platforms can be in its way.
const SURROUNDINGS: f64 = 60.0;
/// From the axis of a track, free for the trains.
const TRAIN_CLEARANCE: f64 = 2.0;
/// From the axis of its track to the middle of a mast.
const NEAREST_MAST: f64 = 2.6;
const FARTHEST_MAST: f64 = 8.0;
const MAST_STEP: f64 = 0.2;
/// Beyond, a small signal on the ground is better seen.
const FARTHEST_SHUNTING_MAST: f64 = 3.6;
/// From the axis of its track to a signal or a sign on the ground, between two tracks.
const GROUND_OFFSET: f64 = 1.85;
/// What a post loses when it only shows its sign, near the ground.
const LOW_SIGN_DROP: f64 = 2.1;

/// From the axis of a track: the part of a platform where passengers walk, and its back.
const PLATFORM_EDGE: f64 = 1.4;
const PLATFORM_WALK: f64 = 3.2;
const PLATFORM_BACK: f64 = 5.6;

/// From the axis of its track to a signal above it, on the left of its driver: between two tracks, and
/// away from the wires.
const HANGER_OFFSET: f64 = 1.7;
/// Signals closer than this along the track share their gantry, up to this distance across.
const GANTRY_REACH: f64 = 6.0;
const GANTRY_HALF_WIDTH: f64 = 25.0;
/// From the axis of any track to the post of a gantry.
const POST_CLEARANCE: f64 = 2.6;
const POST_STEP: f64 = 0.25;
const FARTHEST_POST: f64 = 40.0;
/// Of the first sign on a gantry: to the right of its track, above the bottom of the beam, and in front
/// of its middle. The next ones go to the right, then above.
const FIRST_BEAM_SIGN: DVec3 = DVec3::new(-0.5, 0.35, 0.65);
const BEAM_SIGN_SPACING: f64 = 0.9;
const BEAM_SIGNS_PER_ROW: usize = 3;

/// Of the eyes of a driver, to the left of the track and above it.
const EYE_PLACE: DVec2 = DVec2::new(0.5, 2.7);
/// Metres before a signal where the driver should see it best.
const AIM_DISTANCE: f64 = 200.0;
/// The same for one on the ground.
const GROUND_AIM_DISTANCE: f64 = 60.0;
/// Between a sign and the support of a signal that can carry it.
const SHARED_SUPPORT_REACH: f64 = 4.0;
/// `sign_1` and `sign_2`.
const SIGNS_PER_SUPPORT: usize = 2;

/// Metres before a signal, to the middles of the crocodile and of the balises.
const CROCODILE_DISTANCE: f64 = 2.0;
const BALISES_DISTANCE: f64 = 5.5;

/// `models.json`: see its `conventions`.
#[derive(Deserialize)]
struct Manifest {
    models: BTreeMap<String, SignalModel>,
}

#[derive(Deserialize)]
pub struct SignalModel {
    /// In the content packs.
    pub file: String,
    #[serde(default)]
    attachments: BTreeMap<String, DVec3>,
    bounding_box: BoundingBox,
    /// Of the pieces that repeat along X.
    #[serde(default)]
    length: Option<f64>,
    #[serde(default)]
    lamps: BTreeMap<String, LampPlace>,
    /// The signals that a head is for.
    #[serde(default)]
    signals: Vec<HeadUse>,
    /// The kinds of signs that it is for, and the text of the only plate that it stands for.
    #[serde(default)]
    signs: Vec<String>,
    #[serde(default)]
    writes: Option<String>,
    /// Where to write.
    #[serde(default)]
    pub text: Option<TextPlace>,
}

#[derive(Deserialize)]
struct BoundingBox {
    minimum: DVec3,
    maximum: DVec3,
}

#[derive(Deserialize)]
struct LampPlace {
    center: DVec3,
    radius: f32,
}

#[derive(Deserialize)]
struct HeadUse {
    kind: SignalKind,
    shows_reduced_speed: Option<u32>,
}

#[derive(Deserialize)]
pub struct TextPlace {
    /// Its material gives the colour around the text.
    pub node: String,
    pub minimum: Vec3,
    pub maximum: Vec3,
}

static MANIFEST: LazyLock<Manifest> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assets/cad/signals/models.json"))
        .expect("the manifest of the signals is valid")
});

/// Nothing for a name that is not in the manifest: its part stays invisible.
pub fn signal_model(name: &str) -> Option<&'static SignalModel> {
    MANIFEST.models.get(name)
}

/// Models look along +Z, towards the driver, and +X goes to the right of the driver.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub position: DVec3,
    pub orientation: DQuat,
}

pub struct Part {
    /// In the manifest.
    pub model: &'static str,
    pub place: Place,
    pub scale: Vec3,
    pub text: Option<String>,
}

/// The lens of a signal.
pub struct PlacedLamp {
    pub signal: SignalId,
    pub name: &'static str,
    pub place: Place,
    pub radius: f32,
}

#[derive(Default)]
pub struct Placement {
    pub parts: Vec<Part>,
    pub lamps: Vec<PlacedLamp>,
    /// Of what stands on the ground or on a platform.
    pub feet: Vec<DVec3>,
}

impl Place {
    /// Level, looking in this direction seen from above.
    fn facing(position: DVec3, direction: DVec3) -> Self {
        Self {
            position,
            orientation: DQuat::from_rotation_y(direction.x.atan2(direction.z)),
        }
    }

    fn attached(self, offset: DVec3) -> Self {
        Self {
            position: self.position + self.orientation * offset,
            ..self
        }
    }
}

/// A signal or a sign, on its track.
#[derive(Clone, Copy)]
struct Trackside<'a> {
    segment_id: SegmentId,
    segment: &'a SegmentGeometry,
    distance: f64,
    direction: TravelDirection,
    mount: SignalMount,
}

impl<'a> Trackside<'a> {
    fn new(
        track: &'a Track,
        segment_id: SegmentId,
        distance: f64,
        direction: TravelDirection,
        mount: SignalMount,
    ) -> Option<Self> {
        Some(Self {
            segment_id,
            segment: track.segment(segment_id)?,
            distance,
            direction,
            mount,
        })
    }

    /// On the track, looking where the trains go, this many metres before the signal.
    fn train_pose(&self, metres_before: f64) -> TrackPose {
        let distance = match self.direction {
            TravelDirection::Forward => self.distance - metres_before,
            TravelDirection::Backward => self.distance + metres_before,
        };
        let inside = distance.clamp(0.0, self.segment.length());
        let pose = self.segment.pose_at(inside);
        // What comes before the segment is not known here: it is taken as straight.
        let pose = TrackPose {
            position: pose.position + pose.forward() * (distance - inside),
            ..pose
        };
        match self.direction {
            TravelDirection::Forward => pose,
            TravelDirection::Backward => pose.reversed(),
        }
    }

    /// Level unit vector to the left of the driver.
    fn left(&self) -> DVec3 {
        let pose = self.train_pose(0.0);
        (pose.orientation * DVec3::X).with_y(0.0).normalize()
    }

    /// From there to the driver who has to see it best.
    fn aim(&self, position: DVec3, metres_before: f64) -> DVec3 {
        self.train_pose(metres_before).position - position
    }

    /// Between two tracks too close for a mast.
    fn ground_foot(&self, drop: f64) -> DVec3 {
        let side = match self.mount {
            SignalMount::Left | SignalMount::Above => 1.0,
            SignalMount::Right => -1.0,
        };
        self.train_pose(0.0).position
            + self.left() * side * GROUND_OFFSET
            + DVec3::Y * (BALLAST_FOOT.y - drop)
    }
}

/// The tracks and the platforms around a place. As x and z in the world.
struct Surroundings {
    tracks: Vec<[DVec2; 2]>,
    platforms: Vec<PlatformPiece>,
}

#[derive(Clone, Copy)]
struct PlatformPiece {
    /// On the axis of its track.
    ends: [DVec2; 2],
    /// Level unit vector, from the track to the platform.
    outward: DVec2,
    /// In the world, of its surface.
    height: f64,
}

fn seen_from_above(position: DVec3) -> DVec2 {
    DVec2::new(position.x, position.z)
}

/// Close enough to replace the curve by straight pieces.
fn list_poses(segment: &SegmentGeometry, start: f64, end: f64) -> Vec<TrackPose> {
    let count = ((end - start) / PIECE_LENGTH).ceil().max(1.0) as usize;
    (0..=count)
        .map(|index| segment.pose_at(start + (end - start) * index as f64 / count as f64))
        .collect()
}

fn ends_of(pair: &[TrackPose]) -> [DVec2; 2] {
    [pair[0], pair[1]].map(|pose| seen_from_above(pose.position))
}

impl Surroundings {
    fn new(track: &Track) -> Self {
        let mut tracks = Vec::new();
        for (_, segment) in track.segments() {
            let poses = list_poses(segment, 0.0, segment.length());
            tracks.extend(poses.windows(2).map(ends_of));
        }
        let mut platforms = Vec::new();
        for platform in track.platforms() {
            let Some(segment) = track.segment(platform.segment) else {
                continue;
            };
            let side = match platform.side {
                Side::Left => 1.0,
                Side::Right => -1.0,
            };
            let poses = list_poses(segment, platform.start_distance, platform.end_distance);
            platforms.extend(poses.windows(2).map(|pair| PlatformPiece {
                ends: ends_of(pair),
                outward: seen_from_above(pair[0].orientation * DVec3::X * side).normalize(),
                height: pair[0].position.y + platform.height,
            }));
        }
        Self { tracks, platforms }
    }

    fn near(&self, position: DVec3) -> Self {
        let place = seen_from_above(position);
        let is_near = |ends: &[DVec2; 2]| ends[0].distance(place) < SURROUNDINGS;
        let tracks = self.tracks.iter();
        let platforms = self.platforms.iter();
        Self {
            tracks: tracks.filter(|ends| is_near(ends)).copied().collect(),
            platforms: platforms
                .filter(|platform| is_near(&platform.ends))
                .copied()
                .collect(),
        }
    }

    fn track_distance(&self, place: DVec2) -> f64 {
        self.tracks
            .iter()
            .map(|[start, end]| distance_to_line(place, *start, *end))
            .fold(f64::INFINITY, f64::min)
    }

    /// Of the platform that covers a place: metres from the axis of its track, and height.
    fn platform_at(&self, place: DVec2) -> Option<(f64, f64)> {
        self.platforms.iter().find_map(|platform| {
            let [start, end] = platform.ends;
            let distance = distance_to_line(place, start, end);
            let outwards = (place - start).dot(platform.outward);
            // Beyond its ends, the nearest point is no longer straight across.
            let is_across = distance - outwards.abs() < 0.05;
            (outwards > 0.0 && is_across && (PLATFORM_EDGE..PLATFORM_BACK).contains(&distance))
                .then_some((distance, platform.height))
        })
    }

    /// Where a mast stands at this place, given on the plane of the rails. Nothing without room for it
    /// and what it carries.
    fn foot_height(&self, place: DVec3, half_width: f64) -> Option<f64> {
        let from_above = seen_from_above(place);
        if self.track_distance(from_above) < TRAIN_CLEARANCE + half_width {
            return None;
        }
        match self.platform_at(from_above) {
            Some((distance, _)) if distance < PLATFORM_WALK => None,
            Some((_, height)) => Some(height),
            None => Some(place.y + BALLAST_FOOT.y),
        }
    }
}

/// Something that carries a signal or signs beside a track.
struct Support {
    segment: SegmentId,
    distance: f64,
    direction: TravelDirection,
    model: &'static str,
    place: Place,
    sign_count: usize,
}

struct Gantry {
    /// On the track of its first signal, at the top of the rails.
    position: DVec3,
    /// Level unit vectors: where it looks, and the right of the drivers it looks at.
    front: DVec3,
    right: DVec3,
    /// Metres to the right of `position`, of what hangs from it and of the tracks below.
    offsets: Vec<f64>,
    /// Straight above `position`, at the bottom of the beam. Missing without room for the posts.
    beam: Option<Place>,
    /// How many signs it shows to the trains of a segment that go in a direction.
    sign_counts: Vec<(SegmentId, TravelDirection, usize)>,
}

impl Gantry {
    fn is_above(&self, trackside: &Trackside) -> bool {
        let pose = trackside.train_pose(0.0);
        let offset = pose.position - self.position;
        offset.dot(self.front).abs() < GANTRY_REACH
            && offset.dot(self.right).abs() < GANTRY_HALF_WIDTH
            && offset.y.abs() < 2.0
            && pose.forward().dot(self.front).abs() > 0.95
    }

    /// Of something on the beam at this place, looking at the driver.
    fn beam_place(&self, trackside: &Trackside, position: DVec3) -> Option<Place> {
        let beam = self.beam?;
        let offset = (position - self.position).dot(self.right);
        let is_on_front = trackside.train_pose(0.0).forward().dot(self.front) < 0.0;
        let look = if is_on_front { self.front } else { -self.front };
        Some(Place::facing(
            beam.attached(DVec3::X * offset).position,
            look,
        ))
    }
}

/// Below a signal: whether a driver can pass it when it is closed.
fn identification_plate(kind: SignalKind) -> &'static str {
    match kind {
        SignalKind::Block => "plate_f",
        SignalKind::ProtectedStop | SignalKind::Shunting => "plate_nf",
    }
}

fn sign_model(kind: &SignKind) -> (&'static str, Option<String>) {
    match kind {
        SignKind::SpeedAnnounced(speed) => ("sign_announcement", Some(speed.to_string())),
        SignKind::SpeedStarts(speed) => ("sign_start", Some(speed.to_string())),
        SignKind::ZoneStarts => ("sign_zone_start", None),
        SignKind::ZoneEnds => ("sign_zone_end", None),
        SignKind::StopBoard => ("sign_stop_board", Some("STOP".to_owned())),
        SignKind::Plate(text) => {
            let drawn = MANIFEST.models.iter().find(|(_, model)| {
                model.signs.iter().any(|sign| sign == "Plate")
                    && model.writes.as_ref() == Some(text)
            });
            match drawn {
                Some((name, _)) => (name.as_str(), None),
                None => ("sign_plate", Some(text.clone())),
            }
        }
    }
}

const GROUND_HEAD: &str = "head_dwarf";

/// The one with the lamps of the signal.
fn head_model(signal: &Signal) -> &'static str {
    let is_for_signal = |head: &HeadUse| {
        head.kind == signal.kind && head.shows_reduced_speed == signal.shows_reduced_speed
    };
    MANIFEST
        .models
        .iter()
        .filter(|(name, _)| name.as_str() != GROUND_HEAD)
        .find(|(_, model)| model.signals.iter().any(is_for_signal))
        .map_or("head_c", |(name, _)| name.as_str())
}

/// The eyes of a driver who has this many metres left before a signal.
pub fn driver_eye(track: &Track, signal: &Signal, metres_before: f64) -> Option<DVec3> {
    let Signal {
        segment,
        distance,
        direction,
        mount,
        ..
    } = *signal;
    let trackside = Trackside::new(track, segment, distance, direction, mount)?;
    let pose = trackside.train_pose(metres_before);
    Some(pose.position + trackside.left() * EYE_PLACE.x + DVec3::Y * EYE_PLACE.y)
}

pub fn place_signals(track: &Track) -> Placement {
    let mut layout = Layout {
        surroundings: Surroundings::new(track),
        placement: Placement::default(),
        supports: Vec::new(),
        gantries: Vec::new(),
    };
    let mut hung = Vec::new();
    for signal in track.signals() {
        let Some(trackside) = Trackside::new(
            track,
            signal.segment,
            signal.distance,
            signal.direction,
            signal.mount,
        ) else {
            continue;
        };
        layout.add_track_equipment(&trackside, signal.kind);
        if signal.mount == SignalMount::Above {
            let gantry = layout.join_gantry(&trackside);
            hung.push((signal, trackside, gantry));
        } else {
            layout.add_signal_beside(&trackside, signal);
        }
    }
    for gantry in 0..layout.gantries.len() {
        layout.build_gantry(gantry);
    }
    for (signal, trackside, gantry) in hung {
        layout.add_hung_signal(&trackside, signal, gantry);
    }
    for sign in track.signs() {
        let trackside = Trackside::new(
            track,
            sign.segment,
            sign.distance,
            sign.direction,
            sign.mount,
        );
        if let Some(trackside) = trackside {
            layout.add_sign(&trackside, &sign.kind);
        }
    }
    layout.placement
}

struct Layout {
    surroundings: Surroundings,
    placement: Placement,
    supports: Vec<Support>,
    gantries: Vec<Gantry>,
}

impl Layout {
    fn add_part(&mut self, model: &'static str, place: Place, text: Option<String>) {
        self.placement.parts.push(Part {
            model,
            place,
            scale: Vec3::ONE,
            text,
        });
    }

    /// Returns its number.
    fn add_support(
        &mut self,
        trackside: &Trackside,
        model: &'static str,
        foot: DVec3,
        aim_distance: f64,
    ) -> usize {
        let place = Place::facing(foot, trackside.aim(foot, aim_distance));
        self.add_part(model, place, None);
        self.placement.feet.push(foot);
        self.supports.push(Support {
            segment: trackside.segment_id,
            distance: trackside.distance,
            direction: trackside.direction,
            model,
            place,
            sign_count: 0,
        });
        self.supports.len() - 1
    }

    /// For something this wide on both sides of its mast, seen by the driver. Nothing without room.
    fn find_foot(
        &self,
        trackside: &Trackside,
        [left_width, right_width]: [f64; 2],
        farthest: f64,
    ) -> Option<DVec3> {
        let rails = trackside.train_pose(0.0).position;
        let left = trackside.left();
        let surroundings = self.surroundings.near(rails);
        // Above the tracks without a gantry: on the usual side.
        let (side, track_width) = match trackside.mount {
            SignalMount::Left | SignalMount::Above => (1.0, right_width),
            SignalMount::Right => (-1.0, left_width),
        };
        let nearest = NEAREST_MAST.max(TRAIN_CLEARANCE + track_width);
        // A little less, for the rounding of the curves.
        let half_width = left_width.min(right_width) - 0.05;
        let step_count = ((farthest - nearest) / MAST_STEP).max(0.0) as usize;
        (0..=step_count).find_map(|step| {
            let offset = nearest + step as f64 * MAST_STEP;
            let place = rails + left * side * offset;
            Some(place.with_y(surroundings.foot_height(place, half_width)?))
        })
    }

    fn add_signal_beside(&mut self, trackside: &Trackside, signal: &Signal) {
        let head = head_model(signal);
        let farthest = if signal.kind == SignalKind::Shunting {
            FARTHEST_SHUNTING_MAST
        } else {
            FARTHEST_MAST
        };
        let widths = signal_model(head).map_or([0.3; 2], |model| {
            [-model.bounding_box.minimum.x, model.bounding_box.maximum.x]
        });
        let (support, head, aim_distance) = match self.find_foot(trackside, widths, farthest) {
            Some(foot) => (
                self.add_support(trackside, "mast", foot, AIM_DISTANCE),
                head,
                AIM_DISTANCE,
            ),
            None => {
                let foot = trackside.ground_foot(0.0);
                let support = self.add_support(trackside, "dwarf_base", foot, GROUND_AIM_DISTANCE);
                let head = if signal.kind == SignalKind::Shunting {
                    GROUND_HEAD
                } else {
                    head
                };
                (support, head, GROUND_AIM_DISTANCE)
            }
        };
        let Support { model, place, .. } = self.supports[support];
        self.add_head(trackside, signal, [model, head], place, aim_distance);
    }

    /// The one above the neighbouring tracks, or a new one. Returns its number.
    fn join_gantry(&mut self, trackside: &Trackside) -> usize {
        let position = trackside.train_pose(0.0).position;
        let known = self
            .gantries
            .iter()
            .position(|gantry| gantry.is_above(trackside));
        let index = known.unwrap_or_else(|| {
            let right = -trackside.left();
            self.gantries.push(Gantry {
                position,
                front: right.cross(DVec3::Y),
                right,
                offsets: Vec::new(),
                beam: None,
                sign_counts: Vec::new(),
            });
            self.gantries.len() - 1
        });
        let gantry = &mut self.gantries[index];
        for place in [position, position + trackside.left() * HANGER_OFFSET] {
            let offset = (place - gantry.position).dot(gantry.right);
            gantry.offsets.push(offset);
        }
        index
    }

    fn build_gantry(&mut self, index: usize) {
        let gantry = &self.gantries[index];
        let [post, beam] = ["gantry_post", "gantry_beam"].map(signal_model);
        let (Some(beam_offset), Some(piece_length)) = (
            post.and_then(|post| post.attachments.get("beam")),
            beam.and_then(|beam| beam.length),
        ) else {
            return;
        };
        let surroundings = self.surroundings.near(gantry.position);
        let place_at = |offset: f64| gantry.position + gantry.right * offset;
        let find_post = |start: f64, side: f64| {
            (0..(FARTHEST_POST / POST_STEP) as usize)
                .map(|step| start + side * step as f64 * POST_STEP)
                .find(|&offset| {
                    let place = seen_from_above(place_at(offset));
                    surroundings.track_distance(place) >= POST_CLEARANCE
                        && surroundings.platform_at(place).is_none()
                })
        };
        let offsets = || gantry.offsets.iter().copied();
        let (Some(left), Some(right)) = (
            find_post(offsets().fold(f64::INFINITY, f64::min), -1.0),
            find_post(offsets().fold(f64::NEG_INFINITY, f64::max), 1.0),
        ) else {
            return;
        };

        let ground = DVec3::Y * BALLAST_FOOT.y;
        let front = gantry.front;
        let feet = [left, right].map(|offset| place_at(offset) + ground);
        let start = Place::facing(feet[0] + DVec3::Y * beam_offset.y, front);
        // The bracket and the ladder of a post are on the side of the tracks.
        for (foot, post_front) in feet.into_iter().zip([front, -front]) {
            self.add_part("gantry_post", Place::facing(foot, post_front), None);
            self.placement.feet.push(foot);
        }
        // The pieces are shortened a little to fill the whole width.
        let piece_count = ((right - left) / piece_length).ceil().max(1.0);
        let step = (right - left) / piece_count;
        let walkway = beam.and_then(|beam| beam.attachments.get("walkway"));
        for piece in 0..piece_count as usize {
            let place = start.attached(DVec3::X * step * piece as f64);
            let walkway = walkway.map(|offset| ("gantry_walkway", place.attached(*offset)));
            for (model, place) in [("gantry_beam", place)].into_iter().chain(walkway) {
                self.placement.parts.push(Part {
                    model,
                    place,
                    scale: Vec3::new((step / piece_length) as f32, 1.0, 1.0),
                    text: None,
                });
            }
        }
        self.gantries[index].beam = Some(start.attached(DVec3::X * -left));
    }

    fn add_hung_signal(&mut self, trackside: &Trackside, signal: &Signal, gantry: usize) {
        let position = trackside.train_pose(0.0).position + trackside.left() * HANGER_OFFSET;
        let Some(beam) = self.gantries[gantry].beam_place(trackside, position) else {
            self.add_signal_beside(trackside, signal);
            return;
        };
        let fixing = signal_model("gantry_beam")
            .and_then(|model| model.attachments.get("hanger"))
            .map_or(DVec3::ZERO, |offset| offset.with_x(0.0));
        let hanger = beam.attached(fixing);
        self.add_part("gantry_hanger", hanger, None);
        let models = ["gantry_hanger", head_model(signal)];
        self.add_head(trackside, signal, models, hanger, AIM_DISTANCE);
    }

    /// With its lamps and its plates. `carrier` is the model of the support at `support`.
    fn add_head(
        &mut self,
        trackside: &Trackside,
        signal: &Signal,
        [carrier, head]: [&'static str; 2],
        support: Place,
        aim_distance: f64,
    ) {
        let (Some(carrier), Some(model)) = (signal_model(carrier), signal_model(head)) else {
            return;
        };
        let attachment = |name: &str| {
            let offset = carrier.attachments.get(name)?;
            Some(support.attached(*offset))
        };
        if let Some(Place { position, .. }) = attachment("head") {
            let place = Place::facing(position, trackside.aim(position, aim_distance));
            self.add_part(head, place, None);
            let lamps = model.lamps.iter().map(|(name, lamp)| PlacedLamp {
                signal: signal.id,
                name: name.as_str(),
                place: place.attached(lamp.center),
                radius: lamp.radius,
            });
            self.placement.lamps.extend(lamps);
        }
        if let Some(place) = attachment("identification") {
            self.add_part(identification_plate(signal.kind), place, None);
        }
        if let Some(place) = attachment("name")
            && !signal.name.is_empty()
        {
            self.add_part("plate_name", place, Some(signal.name.clone()));
        }
    }

    fn add_sign(&mut self, trackside: &Trackside, kind: &SignKind) {
        let (model, text) = sign_model(kind);
        let place = self
            .find_beam_sign(trackside)
            .or_else(|| self.find_post_sign(trackside, model));
        if let Some(place) = place {
            self.add_part(model, place, text);
        }
    }

    /// The next free place on the gantry above the track, if any.
    fn find_beam_sign(&mut self, trackside: &Trackside) -> Option<Place> {
        if trackside.mount != SignalMount::Above {
            return None;
        }
        let gantry = self
            .gantries
            .iter_mut()
            .find(|gantry| gantry.is_above(trackside))?;
        let place = gantry.beam_place(trackside, trackside.train_pose(0.0).position)?;
        let known = gantry
            .sign_counts
            .iter()
            .position(|(segment, direction, _)| {
                (*segment, *direction) == (trackside.segment_id, trackside.direction)
            });
        let known = known.unwrap_or_else(|| {
            let new = (trackside.segment_id, trackside.direction, 0);
            gantry.sign_counts.push(new);
            gantry.sign_counts.len() - 1
        });
        let count = &mut gantry.sign_counts[known].2;
        let [column, row] = [*count % BEAM_SIGNS_PER_ROW, *count / BEAM_SIGNS_PER_ROW];
        *count += 1;
        let shift = DVec3::new(column as f64, row as f64, 0.0) * BEAM_SIGN_SPACING;
        Some(place.attached(FIRST_BEAM_SIGN + shift))
    }

    /// On the support of a signal or of another sign at the same place, or else on its own post.
    fn find_post_sign(&mut self, trackside: &Trackside, model: &str) -> Option<Place> {
        let known = self.supports.iter().position(|support| {
            support.segment == trackside.segment_id
                && support.direction == trackside.direction
                && (support.distance - trackside.distance).abs() < SHARED_SUPPORT_REACH
                && support.sign_count < SIGNS_PER_SUPPORT
                && support.model != "dwarf_base"
        });
        let index = known.unwrap_or_else(|| {
            let half_width = signal_model(model).map_or(0.3, |model| model.bounding_box.maximum.x);
            let foot = self
                .find_foot(trackside, [half_width; 2], FARTHEST_MAST)
                .unwrap_or_else(|| trackside.ground_foot(LOW_SIGN_DROP));
            self.add_support(trackside, "sign_post", foot, AIM_DISTANCE)
        });
        let support = &mut self.supports[index];
        support.sign_count += 1;
        let name = format!("sign_{}", support.sign_count);
        let offset = signal_model(support.model)?.attachments.get(&name)?;
        Some(support.place.attached(*offset))
    }

    /// What the train reads in the track, before the signal.
    fn add_track_equipment(&mut self, trackside: &Trackside, kind: SignalKind) {
        if kind == SignalKind::Shunting {
            return;
        }
        for (model, metres_before) in [
            ("crocodile", CROCODILE_DISTANCE),
            ("balises", BALISES_DISTANCE),
        ] {
            let pose = trackside.train_pose(metres_before);
            let place = Place {
                position: pose.position,
                orientation: pose.orientation * DQuat::from_rotation_y(PI),
            };
            self.add_part(model, place, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::tests::test_route;

    #[test]
    fn signals_stand_clear_of_the_tracks_and_look_at_their_drivers() {
        let (mut file, _, _) = test_route();
        for segment in &file.segments {
            for direction in [TravelDirection::Forward, TravelDirection::Backward] {
                for mount in [SignalMount::Left, SignalMount::Right, SignalMount::Above] {
                    let id = file.signals.len() as u32 + 1;
                    file.signals.push(Signal {
                        id: SignalId(id),
                        name: format!("C{id}"),
                        kind: SignalKind::ProtectedStop,
                        segment: segment.id,
                        distance: 60.0,
                        direction,
                        mount,
                        shows_reduced_speed: None,
                    });
                }
            }
        }
        let track = Track::new(&file).unwrap();
        let surroundings = Surroundings::new(&track);
        let placement = place_signals(&track);
        for part in &placement.parts {
            if ["mast", "gantry_post"].contains(&part.model) {
                let distance = surroundings.track_distance(seen_from_above(part.place.position));
                assert!(distance > 2.2, "{} at {distance} m", part.model);
            }
        }
        assert_eq!(placement.lamps.len(), file.signals.len() * 6);
        for lamp in &placement.lamps {
            let signal = &file.signals[lamp.signal.0 as usize - 1];
            let segment = track.segment(signal.segment).unwrap();
            let pose = segment.pose_at(signal.distance.min(segment.length()));
            let forward = match signal.direction {
                TravelDirection::Forward => pose.forward(),
                TravelDirection::Backward => -pose.forward(),
            };
            let look = lamp.place.orientation * DVec3::Z;
            assert!(look.dot(forward) < -0.9, "{signal:?}");
            let height = lamp.place.position.y - pose.position.y;
            assert!((-1.0..9.0).contains(&height), "{signal:?} at {height} m");
        }
    }
}
