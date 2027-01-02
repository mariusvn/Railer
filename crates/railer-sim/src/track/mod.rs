//! The track in memory: segment geometry, connections and paths.

mod geometry;
mod line;
mod path;

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, ensure};
use glam::DVec3;

use crate::format::track::{
    Node, NodeId, NodeKind, Platform, PlatformId, SegmentEnd, SegmentId, Sign, Signal, SignalKind,
    SignalMount, SpeedLimit, TrackFile,
};
pub use geometry::{SegmentGeometry, TrackPose};
pub use line::{PathPlatform, PathSection};
pub use path::{DirectedSegment, Direction, Path, TrackPosition};

/// Largest gap accepted between two connected segments, in metres.
const JOINT_POSITION_TOLERANCE: f64 = 0.001;
/// Largest angle accepted between two connected segments, in radians. Includes gradient and cant.
const JOINT_ANGLE_TOLERANCE: f64 = 0.0001;

/// Where segments meet, or where the track stops.
#[derive(Clone, Copy, Debug)]
pub struct NodePlace {
    /// Middle of the track, at the top of the rails.
    pub position: DVec3,
    pub is_switch: bool,
}

#[derive(Clone)]
pub struct Track {
    segments: BTreeMap<SegmentId, SegmentGeometry>,
    /// Where a train leaving by one end can enter. A switch stem leads to two ends.
    connections: HashMap<SegmentEnd, Vec<SegmentEnd>>,
    nodes: HashMap<SegmentEnd, NodeId>,
    node_places: HashMap<NodeId, NodePlace>,
    speed_limits: Vec<SpeedLimit>,
    platforms: Vec<Platform>,
    signals: Vec<Signal>,
    signs: Vec<Sign>,
    switches: Vec<Node>,
    diverging_ends: HashSet<SegmentEnd>,
    /// Where the track goes on, out of what was loaded.
    open_ends: HashSet<SegmentEnd>,
    /// Only the segments whose signals tell it.
    usual_directions: HashMap<SegmentId, Direction>,
}

impl Track {
    /// Expects a validated file, as returned by `format::read_file`. Refuses segments that do not
    /// meet where the nodes connect them.
    pub fn new(file: &TrackFile) -> anyhow::Result<Self> {
        Self::build(file, usual_directions(&file.signals), true)
    }

    /// Without its signals, which give the usual directions, nor its gradients: the segments are not
    /// checked to meet in height.
    pub(crate) fn simplified(
        file: &TrackFile,
        usual_directions: HashMap<SegmentId, Direction>,
    ) -> anyhow::Result<Self> {
        Self::build(file, usual_directions, false)
    }

    fn build(
        file: &TrackFile,
        usual_directions: HashMap<SegmentId, Direction>,
        are_joints_checked: bool,
    ) -> anyhow::Result<Self> {
        let mut track = Self {
            segments: file
                .segments
                .iter()
                .map(|segment| (segment.id, SegmentGeometry::new(segment)))
                .collect(),
            connections: HashMap::new(),
            nodes: file
                .nodes
                .iter()
                .flat_map(|node| {
                    node.kind
                        .segment_ends()
                        .into_iter()
                        .map(|end| (end, node.id))
                })
                .collect(),
            node_places: HashMap::new(),
            speed_limits: file.speed_limits.clone(),
            platforms: file.platforms.clone(),
            signals: file.signals.clone(),
            signs: file.signs.clone(),
            switches: file
                .nodes
                .iter()
                .filter(|node| matches!(node.kind, NodeKind::Switch { .. }))
                .copied()
                .collect(),
            diverging_ends: file
                .nodes
                .iter()
                .filter_map(|node| match node.kind {
                    NodeKind::Switch { diverging, .. } => Some(diverging),
                    _ => None,
                })
                .collect(),
            open_ends: file.open_ends.iter().copied().collect(),
            usual_directions,
        };
        for node in &file.nodes {
            for end in node.kind.segment_ends() {
                let place = NodePlace {
                    position: track.pose_leaving_by(end)?.position,
                    is_switch: matches!(node.kind, NodeKind::Switch { .. }),
                };
                track.node_places.insert(node.id, place);
            }
            let pairs = match node.kind {
                NodeKind::TrackEnd(_) => vec![],
                NodeKind::Joint(first, second) => vec![(first, second)],
                NodeKind::Switch {
                    stem,
                    through,
                    diverging,
                } => vec![(stem, through), (stem, diverging)],
            };
            for (first, second) in pairs {
                if are_joints_checked {
                    track
                        .check_ends_meet(first, second)
                        .with_context(|| format!("node {}: {first:?} and {second:?}", node.id.0))?;
                }
                track.connections.entry(first).or_default().push(second);
                track.connections.entry(second).or_default().push(first);
            }
        }
        Ok(track)
    }

    pub fn segment(&self, id: SegmentId) -> Option<&SegmentGeometry> {
        self.segments.get(&id)
    }

    pub fn segments(&self) -> impl Iterator<Item = (SegmentId, &SegmentGeometry)> {
        self.segments.iter().map(|(&id, segment)| (id, segment))
    }

    pub fn node(&self, id: NodeId) -> Option<&NodePlace> {
        self.node_places.get(&id)
    }

    pub fn speed_limits(&self) -> &[SpeedLimit] {
        &self.speed_limits
    }

    /// In the order of the file.
    pub fn platforms(&self) -> &[Platform] {
        &self.platforms
    }

    pub fn platform(&self, id: PlatformId) -> Option<&Platform> {
        self.platforms.iter().find(|platform| platform.id == id)
    }

    /// In the order of the file.
    pub fn signals(&self) -> &[Signal] {
        &self.signals
    }

    /// In the order of the file.
    pub fn signs(&self) -> &[Sign] {
        &self.signs
    }

    /// The nodes that are switches, in the order of the file.
    pub fn switches(&self) -> &[Node] {
        &self.switches
    }

    pub(crate) fn connected_ends(&self, end: SegmentEnd) -> &[SegmentEnd] {
        self.connections.get(&end).map_or(&[], Vec::as_slice)
    }

    /// Whether the track goes on from there, out of what was loaded.
    pub(crate) fn is_open(&self, end: SegmentEnd) -> bool {
        self.open_ends.contains(&end)
    }

    fn check_ends_meet(&self, first: SegmentEnd, second: SegmentEnd) -> anyhow::Result<()> {
        let leaving = self.pose_leaving_by(first)?;
        let entering = self.pose_leaving_by(second)?.reversed();
        let gap = leaving.position.distance(entering.position);
        ensure!(
            gap <= JOINT_POSITION_TOLERANCE,
            "the rails are {gap:.4} m apart"
        );
        let angle = leaving.orientation.angle_between(entering.orientation);
        ensure!(
            angle <= JOINT_ANGLE_TOLERANCE,
            "the rails meet at an angle of {:.4} degrees (heading, gradient or cant)",
            angle.to_degrees()
        );
        Ok(())
    }

    fn pose_leaving_by(&self, end: SegmentEnd) -> anyhow::Result<TrackPose> {
        let (SegmentEnd::Start(id) | SegmentEnd::End(id)) = end;
        let segment = self
            .segment(id)
            .with_context(|| format!("segment {} does not exist", id.0))?;
        Ok(match end {
            SegmentEnd::Start(_) => segment.pose_at(0.0).reversed(),
            SegmentEnd::End(_) => segment.pose_at(segment.length()),
        })
    }
}

/// The direction most signals of a segment are meant for.
// shortcut: every route is French, until the file of a route names its country.
pub(crate) fn usual_directions(signals: &[Signal]) -> HashMap<SegmentId, Direction> {
    let mut leads: HashMap<SegmentId, i32> = HashMap::new();
    // French trains run on the left, so a signal on the right is for the other direction.
    for signal in signals {
        if signal.kind != SignalKind::Shunting && signal.mount != SignalMount::Right {
            *leads.entry(signal.segment).or_default() += match Direction::from(signal.direction) {
                Direction::Forward => 1,
                Direction::Backward => -1,
            };
        }
    }
    leads
        .into_iter()
        .filter(|&(_, lead)| lead != 0)
        .map(|(segment, lead)| {
            let direction = if lead > 0 {
                Direction::Forward
            } else {
                Direction::Backward
            };
            (segment, direction)
        })
        .collect()
}

#[cfg(test)]
mod tests;
