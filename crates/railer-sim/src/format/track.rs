//! `track.ron`: layout, profile, cant, connections, speeds and platforms.
//!
//! Distances run along a segment from its start, in metres, measured on the horizontal plane.
//! Curves and cant share one sign: positive turns right (clockwise seen from above) and raises
//! the left rail.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::{ContentFile, ensure_finite, ensure_not_negative, ensure_positive, from_ron};

/// Largest difference accepted between the length of the layout and that of the profile.
const LENGTH_TOLERANCE: f64 = 0.001;
/// Two gradients closer than this meet without a visible break.
const GRADIENT_TOLERANCE_PER_MILLE: f64 = 0.001;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SegmentId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct NodeId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct PlatformId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SignalId(pub u32);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SignId(pub u32);

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrackFile {
    pub version: u32,
    pub segments: Vec<Segment>,
    /// Each end of each segment belongs to exactly one node.
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub speed_limits: Vec<SpeedLimit>,
    #[serde(default)]
    pub platforms: Vec<Platform>,
    /// Outside these sections, the track is on the ground.
    #[serde(default)]
    pub structures: Vec<StructureSection>,
    #[serde(default)]
    pub signals: Vec<Signal>,
    #[serde(default)]
    pub signs: Vec<Sign>,
    /// Where the track goes on in squares that were not read. In no node. Never written.
    #[serde(skip)]
    pub open_ends: Vec<SegmentEnd>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub id: SegmentId,
    pub start: StartPose,
    pub layout: Vec<LayoutElement>,
    pub profile: Vec<ProfileElement>,
    /// Interpolated between points, constant before the first and after the last. Empty is flat.
    #[serde(default)]
    pub cant: Vec<CantPoint>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StartPose {
    pub east: f64,
    pub north: f64,
    /// Top of the lower rail.
    pub height: f64,
    /// Clockwise from north.
    pub heading_degrees: f64,
}

/// Radii are in metres, never zero, positive to the right.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub enum LayoutElement {
    Straight {
        length: f64,
    },
    Arc {
        length: f64,
        radius: f64,
    },
    /// Curvature changes at a constant rate. An absent radius means straight.
    Clothoid {
        length: f64,
        #[serde(default)]
        start_radius: Option<f64>,
        #[serde(default)]
        end_radius: Option<f64>,
    },
}

/// Gradients are positive uphill, going from the start of the segment to its end.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub enum ProfileElement {
    Gradient {
        length: f64,
        per_mille: f64,
    },
    /// The gradient changes at a constant rate.
    Rounding {
        length: f64,
        start_per_mille: f64,
        end_per_mille: f64,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CantPoint {
    pub distance: f64,
    /// Height difference between the two rails.
    pub millimetres: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum SegmentEnd {
    Start(SegmentId),
    End(SegmentId),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub enum NodeKind {
    /// The track stops here.
    TrackEnd(SegmentEnd),
    Joint(SegmentEnd, SegmentEnd),
    /// A train goes from the stem to one branch or back, never from branch to branch.
    Switch {
        stem: SegmentEnd,
        through: SegmentEnd,
        diverging: SegmentEnd,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SpeedLimit {
    pub segment: SegmentId,
    pub start_distance: f64,
    pub end_distance: f64,
    pub kilometres_per_hour: f64,
}

/// Where trains stop along one track. Platforms of the same station share its name.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Platform {
    pub id: PlatformId,
    pub station: String,
    /// As written on the signs, such as "1" or "B".
    pub track: String,
    pub segment: SegmentId,
    pub start_distance: f64,
    pub end_distance: f64,
    pub side: Side,
    /// Above the top of the rails.
    pub height: f64,
    /// Lamp posts, benches, signs and the like are placed by rule. False leaves the platform bare.
    #[serde(default = "yes")]
    pub is_furnished: bool,
}

fn yes() -> bool {
    true
}

/// Seen going from the start of a segment to its end, or towards the front of a train.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Where the track is not simply on the ground, in the open.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StructureSection {
    pub segment: SegmentId,
    pub start_distance: f64,
    pub end_distance: f64,
    pub kind: StructureKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum StructureKind {
    Bridge,
    Tunnel,
    /// Under a slab, as in a covered station: the terrain follows the track, and the ceiling holds
    /// the wires.
    Covered,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    pub id: SignalId,
    /// As written on its plate, such as "C733". May be empty.
    pub name: String,
    pub kind: SignalKind,
    pub segment: SegmentId,
    pub distance: f64,
    pub direction: TravelDirection,
    pub mount: SignalMount,
    /// Kilometres per hour of the diverging routes it can announce and remind. Missing when it has
    /// no lamps for them.
    #[serde(default)]
    pub shows_reduced_speed: Option<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum SignalKind {
    /// Works alone, from the trains ahead.
    Block,
    /// Closed until a route is set from it.
    ProtectedStop,
    /// The same, on sidings.
    Shunting,
}

/// Of the trains that obey a signal, along its segment.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum TravelDirection {
    /// From the start of the segment to its end.
    Forward,
    Backward,
}

/// Seen by the driver who obeys the signal.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum SignalMount {
    Left,
    Right,
    /// On a gantry.
    Above,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sign {
    pub id: SignId,
    pub kind: SignKind,
    pub segment: SegmentId,
    pub distance: f64,
    pub direction: TravelDirection,
    pub mount: SignalMount,
}

/// Speeds are in kilometres per hour.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum SignKind {
    /// To reach at the next `ZoneStarts` or `SpeedStarts`.
    SpeedAnnounced(u32),
    SpeedStarts(u32),
    ZoneStarts,
    ZoneEnds,
    /// Stop here unless told otherwise, as before a movable bridge.
    StopBoard,
    /// Any other plate, with what is written on it. Only shown.
    Plate(String),
}

impl LayoutElement {
    pub fn length(&self) -> f64 {
        match *self {
            Self::Straight { length }
            | Self::Arc { length, .. }
            | Self::Clothoid { length, .. } => length,
        }
    }

    /// Curvatures at both ends, in 1/m, positive to the right.
    pub fn curvatures(&self) -> (f64, f64) {
        let curvature = |radius: Option<f64>| radius.map_or(0.0, f64::recip);
        match *self {
            Self::Straight { .. } => (0.0, 0.0),
            Self::Arc { radius, .. } => (radius.recip(), radius.recip()),
            Self::Clothoid {
                start_radius,
                end_radius,
                ..
            } => (curvature(start_radius), curvature(end_radius)),
        }
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("length", self.length())?;
        let (start_curvature, end_curvature) = self.curvatures();
        ensure!(
            start_curvature.is_finite() && end_curvature.is_finite(),
            "radius: expected a number other than 0"
        );
        Ok(())
    }
}

impl ProfileElement {
    pub fn length(&self) -> f64 {
        match *self {
            Self::Gradient { length, .. } | Self::Rounding { length, .. } => length,
        }
    }

    pub fn gradients_per_mille(&self) -> (f64, f64) {
        match *self {
            Self::Gradient { per_mille, .. } => (per_mille, per_mille),
            Self::Rounding {
                start_per_mille,
                end_per_mille,
                ..
            } => (start_per_mille, end_per_mille),
        }
    }
}

impl NodeKind {
    pub fn segment_ends(&self) -> Vec<SegmentEnd> {
        match *self {
            Self::TrackEnd(end) => vec![end],
            Self::Joint(first, second) => vec![first, second],
            Self::Switch {
                stem,
                through,
                diverging,
            } => vec![stem, through, diverging],
        }
    }
}

impl Segment {
    pub fn length(&self) -> f64 {
        self.layout.iter().map(LayoutElement::length).sum()
    }

    fn validate(&self) -> anyhow::Result<()> {
        ensure_finite("start.east", self.start.east)?;
        ensure_finite("start.north", self.start.north)?;
        ensure_finite("start.height", self.start.height)?;
        ensure_finite("start.heading_degrees", self.start.heading_degrees)?;

        ensure!(
            !self.layout.is_empty(),
            "layout: expected at least one element"
        );
        for (index, element) in self.layout.iter().enumerate() {
            element
                .validate()
                .with_context(|| format!("layout element {}", index + 1))?;
        }

        let mut previous_gradient = None;
        for (index, element) in self.profile.iter().enumerate() {
            let (start_gradient, end_gradient) = element.gradients_per_mille();
            ensure_positive("length", element.length())
                .and_then(|()| ensure_finite("per_mille", start_gradient))
                .and_then(|()| ensure_finite("per_mille", end_gradient))
                .with_context(|| format!("profile element {}", index + 1))?;
            if let Some(previous_gradient) = previous_gradient {
                let difference: f64 = start_gradient - previous_gradient;
                ensure!(
                    difference.abs() <= GRADIENT_TOLERANCE_PER_MILLE,
                    "profile element {}: starts at {start_gradient} per mille but the previous one ends at {previous_gradient}, add a Rounding between them",
                    index + 1
                );
            }
            previous_gradient = Some(end_gradient);
        }
        let layout_length = self.length();
        let profile_length: f64 = self.profile.iter().map(ProfileElement::length).sum();
        ensure!(
            (layout_length - profile_length).abs() <= LENGTH_TOLERANCE,
            "profile: is {profile_length} m long but the layout is {layout_length} m long"
        );

        let mut previous_distance = f64::NEG_INFINITY;
        for (index, point) in self.cant.iter().enumerate() {
            ensure_finite("millimetres", point.millimetres)
                .and_then(|()| ensure_distance("distance", point.distance, layout_length))
                .with_context(|| format!("cant point {}", index + 1))?;
            ensure!(
                point.distance > previous_distance,
                "cant point {}: expected a distance above the previous one",
                index + 1
            );
            previous_distance = point.distance;
        }
        Ok(())
    }
}

fn ensure_distance(name: &str, distance: f64, segment_length: f64) -> anyhow::Result<()> {
    ensure!(
        (0.0..=segment_length + LENGTH_TOLERANCE).contains(&distance),
        "{name}: expected a number from 0 to {segment_length}, the length of the segment, got {distance}"
    );
    Ok(())
}

fn ensure_section(
    segment_lengths: &HashMap<SegmentId, f64>,
    segment: SegmentId,
    start_distance: f64,
    end_distance: f64,
) -> anyhow::Result<()> {
    let segment_length = *segment_lengths
        .get(&segment)
        .with_context(|| format!("segment {} does not exist", segment.0))?;
    ensure_distance("start_distance", start_distance, segment_length)?;
    ensure_distance("end_distance", end_distance, segment_length)?;
    ensure!(
        start_distance < end_distance,
        "end_distance: expected a number above start_distance"
    );
    Ok(())
}

impl TrackFile {
    pub fn empty() -> Self {
        Self {
            version: Self::VERSION,
            segments: Vec::new(),
            nodes: Vec::new(),
            speed_limits: Vec::new(),
            platforms: Vec::new(),
            structures: Vec::new(),
            signals: Vec::new(),
            signs: Vec::new(),
            open_ends: Vec::new(),
        }
    }
}

impl ContentFile for TrackFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        let mut segment_lengths = HashMap::new();
        for segment in &self.segments {
            let SegmentId(id) = segment.id;
            segment
                .validate()
                .with_context(|| format!("segment {id}"))?;
            ensure!(
                segment_lengths
                    .insert(segment.id, segment.length())
                    .is_none(),
                "segment {id}: this id is used twice"
            );
        }

        let mut node_ids = HashSet::new();
        let mut connected_ends = HashSet::new();
        for node in &self.nodes {
            let NodeId(id) = node.id;
            ensure!(node_ids.insert(node.id), "node {id}: this id is used twice");
            for end in node.kind.segment_ends() {
                let (SegmentEnd::Start(segment) | SegmentEnd::End(segment)) = end;
                ensure!(
                    segment_lengths.contains_key(&segment),
                    "node {id}: segment {} does not exist",
                    segment.0
                );
                ensure!(
                    connected_ends.insert(end),
                    "node {id}: {end:?} is already connected"
                );
            }
        }
        connected_ends.extend(&self.open_ends);
        for segment in &self.segments {
            for end in [SegmentEnd::Start(segment.id), SegmentEnd::End(segment.id)] {
                ensure!(
                    connected_ends.contains(&end),
                    "segment {}: {end:?} belongs to no node, add a TrackEnd if the track stops there",
                    segment.id.0
                );
            }
        }

        for (index, limit) in self.speed_limits.iter().enumerate() {
            ensure_section(
                &segment_lengths,
                limit.segment,
                limit.start_distance,
                limit.end_distance,
            )
            .and_then(|()| ensure_positive("kilometres_per_hour", limit.kilometres_per_hour))
            .with_context(|| format!("speed limit {}", index + 1))?;
        }

        for (index, structure) in self.structures.iter().enumerate() {
            ensure_section(
                &segment_lengths,
                structure.segment,
                structure.start_distance,
                structure.end_distance,
            )
            .with_context(|| format!("structure {}", index + 1))?;
        }

        let mut platform_ids = HashSet::new();
        for platform in &self.platforms {
            let PlatformId(id) = platform.id;
            ensure!(
                platform_ids.insert(platform.id),
                "platform {id}: this id is used twice"
            );
            ensure_section(
                &segment_lengths,
                platform.segment,
                platform.start_distance,
                platform.end_distance,
            )
            .and_then(|()| ensure_not_negative("height", platform.height))
            .with_context(|| format!("platform {id}"))?;
            ensure!(
                !platform.station.trim().is_empty() && !platform.track.trim().is_empty(),
                "platform {id}: station and track: expected some text"
            );
        }

        let ensure_place = |segment: SegmentId, distance: f64| {
            let segment_length = *segment_lengths
                .get(&segment)
                .with_context(|| format!("segment {} does not exist", segment.0))?;
            ensure_distance("distance", distance, segment_length)
        };
        let mut signal_ids = HashSet::new();
        for signal in &self.signals {
            let SignalId(id) = signal.id;
            ensure!(
                signal_ids.insert(signal.id),
                "signal {id}: this id is used twice"
            );
            ensure_place(signal.segment, signal.distance)
                .with_context(|| format!("signal {id}"))?;
            ensure!(
                signal.shows_reduced_speed != Some(0),
                "signal {id}: shows_reduced_speed: expected a number above 0"
            );
        }
        let mut sign_ids = HashSet::new();
        for sign in &self.signs {
            let SignId(id) = sign.id;
            ensure!(sign_ids.insert(sign.id), "sign {id}: this id is used twice");
            ensure_place(sign.segment, sign.distance).with_context(|| format!("sign {id}"))?;
            ensure!(
                !matches!(
                    sign.kind,
                    SignKind::SpeedAnnounced(0) | SignKind::SpeedStarts(0)
                ),
                "sign {id}: kind: expected a speed above 0"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::parse;

    const VALID_TRACK: &str = r#"(
        version: 1,
        segments: [
            (
                id: 1,
                start: (east: 0, north: 0, height: 2.5, heading_degrees: 90),
                layout: [
                    Straight(length: 100),
                    Clothoid(length: 60, end_radius: -500),
                    Arc(length: 40, radius: -500),
                ],
                profile: [
                    Gradient(length: 120, per_mille: 0),
                    Rounding(length: 80, start_per_mille: 0, end_per_mille: 5),
                ],
                cant: [(distance: 100, millimetres: 0), (distance: 160, millimetres: -90)],
            ),
        ],
        nodes: [
            (id: 1, kind: TrackEnd(Start(1))),
            (id: 2, kind: TrackEnd(End(1))),
        ],
        speed_limits: [(segment: 1, start_distance: 0, end_distance: 200, kilometres_per_hour: 80)],
        platforms: [
            (
                id: 1,
                station: "Somewhere",
                track: "1",
                segment: 1,
                start_distance: 10,
                end_distance: 90,
                side: Left,
                height: 0.55,
            ),
        ],
        signals: [
            (
                id: 1,
                name: "C733",
                kind: ProtectedStop,
                segment: 1,
                distance: 95,
                direction: Forward,
                mount: Above,
            ),
        ],
        signs: [
            (id: 1, kind: SpeedAnnounced(90), segment: 1, distance: 20, direction: Backward, mount: Left),
        ],
    )"#;

    #[test]
    fn faulty_tracks_are_refused_with_the_faulty_field() {
        let track: TrackFile = parse(VALID_TRACK).unwrap();
        assert_eq!(track.segments[0].length(), 200.0);
        assert_eq!(track.segments[0].layout[1].curvatures(), (0.0, -0.002));
        // Files from before this field.
        assert!(track.platforms[0].is_furnished);

        for (valid_text, faulty_text, expected_message) in [
            ("version: 1", "version: 2", "version"),
            ("height: 2.5", "heigth: 2.5", "heigth"),
            ("height: 2.5", "height: NaN", "start.height"),
            ("radius: -500)", "radius: 0)", "layout element 2: radius"),
            ("length: 80", "length: 79", "profile"),
            ("per_mille: 0),", "per_mille: 9),", "Rounding"),
            ("distance: 160", "distance: 260", "cant point 2: distance"),
            ("TrackEnd(End(1))", "TrackEnd(Start(1))", "node 2"),
            ("TrackEnd(End(1))", "TrackEnd(End(7))", "segment 7"),
            ("(id: 2, kind: TrackEnd(End(1))),", "", "belongs to no node"),
            (
                "end_distance: 200",
                "end_distance: 300",
                "speed limit 1: end_distance",
            ),
            (
                "end_distance: 90",
                "end_distance: 9",
                "platform 1: end_distance",
            ),
            ("distance: 95", "distance: 950", "signal 1: distance"),
            ("SpeedAnnounced(90)", "SpeedAnnounced(0)", "sign 1: kind"),
        ] {
            assert!(VALID_TRACK.contains(valid_text), "{valid_text}");
            let error = parse::<TrackFile>(&VALID_TRACK.replacen(valid_text, faulty_text, 1))
                .expect_err(faulty_text);
            let message = format!("{error:#}");
            assert!(message.contains(expected_message), "{message}");
        }
    }
}
