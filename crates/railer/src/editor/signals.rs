//! What signals and signs protect and announce: the block of a signal, where trains go, and what is
//! missing around them.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use railer_sim::format::read_file;
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::track::{
    Node, NodeId, NodeKind, SegmentEnd, SegmentId, Sign, SignKind, Signal, SignalId, SignalKind,
    TrackFile, TravelDirection,
};
use railer_sim::signals::Signalling;
use railer_sim::track::Track;

use super::layers::Layers;
use super::survey::{Survey, plan};

/// A stop signal further than this from a switch is there for something else, in metres.
const FARTHEST_PROTECTION: f64 = 1200.0;
/// No train comes from the end of a track closer than this, such as a siding of which only the
/// start was laid. In metres.
const SHORTEST_APPROACH: f64 = 400.0;
/// Two signals closer than this are at the same place, in metres.
const SAME_PLACE: f64 = 1.0;
/// Around a place, to know which way kilometre points increase, in metres.
const DIRECTION_STEP: f64 = 5.0;

/// Of the country of the route.
// shortcut: every route is French, as in the simulation, until its file names its country.
pub fn signalling_rules() -> Option<SignallingFile> {
    read_file(Path::new("content/signalling/france.ron"))
        .inspect_err(|error| log::error!("no block can be shown: {error:#}"))
        .ok()
}

/// What a signal protects, by the through branch of each switch.
pub struct Block {
    pub signal: SignalId,
    /// Distances along each segment, from where trains enter to where they leave, in the order they
    /// meet them.
    pub stretches: Vec<(SegmentId, f64, f64)>,
    pub end: BlockEnd,
    pub length: f64,
    pub switches: Vec<NodeId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockEnd {
    Signal(SignalId),
    /// Trains come by its diverging branch.
    Switch(NodeId),
    TrackEnd,
}

impl Block {
    /// The simulation decides. Nothing when it cannot run on this track, because two connected
    /// segments do not meet.
    pub fn new(file: &TrackFile, id: SignalId, rules: SignallingFile) -> Option<Self> {
        let signal = file.signals.iter().find(|signal| signal.id == id)?;
        let track = Track::new(file).ok()?;
        let found = Signalling::new(&track, Some(rules)).block(&track, id)?;

        let network = Network::new(file);
        let mut direction = signal.direction;
        let mut exit = exit_of(signal.segment, direction);
        let mut stretches = Vec::with_capacity(found.stretches.len());
        for stretch in &found.stretches {
            if stretch.segment != leaving_by(exit).0 {
                let entrance = network
                    .beyond(exit)
                    .into_iter()
                    .find(|&entrance| leaving_by(entrance).0 == stretch.segment)?;
                exit = opposite(entrance);
                direction = leaving_by(exit).1;
            }
            let (start, end) = (stretch.start_distance, stretch.end_distance);
            stretches.push(match direction {
                TravelDirection::Forward => (stretch.segment, start, end),
                TravelDirection::Backward => (stretch.segment, end, start),
            });
        }
        let end = match (found.end_signal, network.nodes.get(&exit)) {
            (Some(signal), _) => BlockEnd::Signal(signal),
            (None, Some(node)) if matches!(node.kind, NodeKind::Switch { .. }) => {
                BlockEnd::Switch(node.id)
            }
            _ => BlockEnd::TrackEnd,
        };
        Some(Self {
            signal: id,
            length: stretches
                .iter()
                .map(|(_, from, to)| (to - from).abs())
                .sum(),
            stretches,
            end,
            switches: found.switches,
        })
    }

    /// Half way.
    pub fn middle(&self) -> Option<(SegmentId, f64)> {
        let mut left = self.length / 2.0;
        for &(segment, from, to) in &self.stretches {
            let length = (to - from).abs();
            if left <= length {
                return Some((segment, from + left.copysign(to - from)));
            }
            left -= length;
        }
        None
    }
}

/// Whether kilometre points increase for the trains that go this way. Nothing where no line is
/// known.
pub fn is_increasing(
    survey: &Survey,
    layers: &Layers,
    segment: SegmentId,
    distance: f64,
    direction: TravelDirection,
) -> Option<bool> {
    let length = survey.length(segment)?;
    let kilometre_point = |distance: f64| {
        let pose = survey.pose(segment, distance.clamp(0.0, length))?;
        let place = layers.kilometre_place(plan(pose.position))?;
        Some(place.kilometre_point)
    };
    let behind = kilometre_point(distance - DIRECTION_STEP)?;
    let ahead = kilometre_point(distance + DIRECTION_STEP)?;
    Some((ahead > behind) == (direction == TravelDirection::Forward))
}

/// To be put after "towards": the last station of the line that way, such as `Sète`.
pub fn destination_name(
    survey: &Survey,
    layers: &Layers,
    segment: SegmentId,
    distance: f64,
    direction: TravelDirection,
) -> String {
    let mut stations: Vec<(f64, &str)> = survey
        .file
        .platforms
        .iter()
        .filter_map(|platform| {
            let middle = f64::midpoint(platform.start_distance, platform.end_distance);
            let pose = survey.pose(platform.segment, middle)?;
            let place = layers.kilometre_place(plan(pose.position))?;
            Some((place.kilometre_point, platform.station.as_str()))
        })
        .collect();
    stations.sort_by(|first, second| first.0.total_cmp(&second.0));
    if let [(_, first), .., (_, last)] = stations[..]
        && first != last
        && let Some(is_increasing) = is_increasing(survey, layers, segment, distance, direction)
    {
        return if is_increasing { last } else { first }.to_owned();
    }
    match direction {
        TravelDirection::Forward => format!("the end of segment {}", segment.0),
        TravelDirection::Backward => format!("the start of segment {}", segment.0),
    }
}

/// The segment and the direction of the trains that leave it by this end.
pub fn leaving_by(end: SegmentEnd) -> (SegmentId, TravelDirection) {
    match end {
        SegmentEnd::Start(segment) => (segment, TravelDirection::Backward),
        SegmentEnd::End(segment) => (segment, TravelDirection::Forward),
    }
}

fn exit_of(segment: SegmentId, direction: TravelDirection) -> SegmentEnd {
    match direction {
        TravelDirection::Forward => SegmentEnd::End(segment),
        TravelDirection::Backward => SegmentEnd::Start(segment),
    }
}

fn opposite(end: SegmentEnd) -> SegmentEnd {
    match end {
        SegmentEnd::Start(segment) => SegmentEnd::End(segment),
        SegmentEnd::End(segment) => SegmentEnd::Start(segment),
    }
}

/// How segments are connected, even when they do not meet exactly.
pub struct Network<'a> {
    file: &'a TrackFile,
    lengths: HashMap<SegmentId, f64>,
    nodes: HashMap<SegmentEnd, &'a Node>,
}

impl<'a> Network<'a> {
    /// Expects a valid file.
    pub fn new(file: &'a TrackFile) -> Self {
        let segments = file.segments.iter();
        let nodes = file.nodes.iter();
        Self {
            file,
            lengths: segments
                .map(|segment| (segment.id, segment.length()))
                .collect(),
            nodes: nodes
                .flat_map(|node| {
                    let ends = node.kind.segment_ends().into_iter();
                    ends.map(move |end| (end, node))
                })
                .collect(),
        }
    }

    fn length(&self, segment: SegmentId) -> f64 {
        self.lengths.get(&segment).copied().unwrap_or(0.0)
    }

    /// The ends by which trains can enter the next segments.
    fn beyond(&self, end: SegmentEnd) -> Vec<SegmentEnd> {
        match self.nodes.get(&end).map(|node| node.kind) {
            Some(NodeKind::Joint(first, second)) => {
                vec![if first == end { second } else { first }]
            }
            Some(NodeKind::Switch {
                stem,
                through,
                diverging,
            }) => {
                if stem == end {
                    vec![through, diverging]
                } else {
                    vec![stem]
                }
            }
            Some(NodeKind::TrackEnd(_)) | None => Vec::new(),
        }
    }

    /// Switches that trains reach without a stop signal before them, with the end by which they
    /// come. Nothing on a route without any signal.
    pub fn unprotected_switches(&self) -> Vec<(NodeId, SegmentEnd)> {
        if self.file.signals.is_empty() {
            return Vec::new();
        }
        let nodes = self.file.nodes.iter();
        nodes
            .filter(|node| matches!(node.kind, NodeKind::Switch { .. }))
            .flat_map(|node| {
                let ends = node.kind.segment_ends().into_iter();
                ends.map(move |end| (node.id, end))
            })
            .filter(|&(_, end)| !self.is_protected(end))
            .collect()
    }

    /// Looks back from the end by which trains reach a switch.
    fn is_protected(&self, mut end: SegmentEnd) -> bool {
        let mut travelled = 0.0;
        loop {
            let (segment, direction) = leaving_by(end);
            let length = self.length(segment);
            let nearest = self
                .file
                .signals
                .iter()
                .filter(|signal| {
                    signal.kind != SignalKind::Block
                        && signal.segment == segment
                        && signal.direction == direction
                })
                .map(|signal| match direction {
                    TravelDirection::Forward => length - signal.distance,
                    TravelDirection::Backward => signal.distance,
                })
                .min_by(f64::total_cmp);
            if let Some(distance) = nearest {
                return travelled + distance <= FARTHEST_PROTECTION;
            }
            travelled += length;
            if travelled > FARTHEST_PROTECTION {
                return false;
            }
            let entrance = opposite(end);
            end = match self.nodes.get(&entrance).map(|node| node.kind) {
                Some(NodeKind::Joint(first, second)) => {
                    if first == entrance {
                        second
                    } else {
                        first
                    }
                }
                // What protects that one also protects this one.
                Some(NodeKind::Switch { .. }) => return true,
                Some(NodeKind::TrackEnd(_)) | None => return travelled < SHORTEST_APPROACH,
            };
        }
    }

    /// Speeds announced that no sign starts, wherever trains go next.
    pub fn useless_announcements(&self) -> Vec<(&'a Sign, u32)> {
        let signs = self.file.signs.iter();
        signs
            .filter_map(|sign| match sign.kind {
                SignKind::SpeedAnnounced(speed) if !self.does_speed_start_after(sign) => {
                    Some((sign, speed))
                }
                _ => None,
            })
            .collect()
    }

    fn does_speed_start_after(&self, announcement: &Sign) -> bool {
        let is_ahead = |sign: &Sign| match announcement.direction {
            TravelDirection::Forward => sign.distance > announcement.distance,
            TravelDirection::Backward => sign.distance < announcement.distance,
        };
        let mut exits = vec![(exit_of(announcement.segment, announcement.direction), true)];
        let mut seen = HashSet::new();
        while let Some((exit, is_first)) = exits.pop() {
            let is_started = self.file.signs.iter().any(|sign| {
                matches!(sign.kind, SignKind::ZoneStarts | SignKind::SpeedStarts(_))
                    && (sign.segment, sign.direction) == leaving_by(exit)
                    && (!is_first || is_ahead(sign))
            });
            if is_started {
                return true;
            }
            for entrance in self.beyond(exit) {
                let next_exit = opposite(entrance);
                if seen.insert(next_exit) {
                    exits.push((next_exit, false));
                }
            }
        }
        false
    }

    /// For the trains of the same direction.
    pub fn signals_at_same_place(&self) -> Vec<(&'a Signal, &'a Signal)> {
        let signals = &self.file.signals;
        let mut pairs = Vec::new();
        for (index, first) in signals.iter().enumerate() {
            let others = signals[index + 1..].iter().filter(|second| {
                second.segment == first.segment
                    && second.direction == first.direction
                    && (second.distance - first.distance).abs() < SAME_PLACE
            });
            pairs.extend(others.map(|second| (first, second)));
        }
        pairs
    }
}

/// As on its plate, or its number without one.
pub fn signal_name(signal: &Signal) -> String {
    if signal.name.is_empty() {
        format!("Signal {}", signal.id.0)
    } else {
        signal.name.clone()
    }
}
