//! The track in memory: segment geometry, connections and paths.

mod geometry;
mod path;

use std::collections::{BTreeMap, HashMap};

use anyhow::{Context, ensure};

use crate::format::track::{NodeId, NodeKind, SegmentEnd, SegmentId, SpeedLimit, TrackFile};
pub use geometry::{SegmentGeometry, TrackPose};
pub use path::{DirectedSegment, Direction, Path, TrackPosition};

/// Largest gap accepted between two connected segments, in metres.
const JOINT_POSITION_TOLERANCE: f64 = 0.001;
/// Largest angle accepted between two connected segments, in radians. Includes gradient and cant.
const JOINT_ANGLE_TOLERANCE: f64 = 0.0001;

pub struct Track {
    segments: BTreeMap<SegmentId, SegmentGeometry>,
    /// Where a train leaving by one end can enter. A switch stem leads to two ends.
    connections: HashMap<SegmentEnd, Vec<SegmentEnd>>,
    nodes: HashMap<SegmentEnd, NodeId>,
    speed_limits: Vec<SpeedLimit>,
}

impl Track {
    /// Expects a validated file, as returned by `format::read_file`. Refuses segments that do not
    /// meet where the nodes connect them.
    pub fn new(file: &TrackFile) -> anyhow::Result<Self> {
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
            speed_limits: file.speed_limits.clone(),
        };
        for node in &file.nodes {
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
                track
                    .check_ends_meet(first, second)
                    .with_context(|| format!("node {}: {first:?} and {second:?}", node.id.0))?;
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

    pub fn speed_limits(&self) -> &[SpeedLimit] {
        &self.speed_limits
    }

    fn connected_ends(&self, end: SegmentEnd) -> &[SegmentEnd] {
        self.connections.get(&end).map_or(&[], Vec::as_slice)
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

#[cfg(test)]
mod tests;
