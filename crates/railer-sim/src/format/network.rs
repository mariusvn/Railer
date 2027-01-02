//! `network.ron`: the atlas of a route that is cut into squares, always read whole. It has the exact
//! layout of every segment, the nodes and the platforms, but no signal, limit, cant nor gradient: enough
//! to place what is far from the player, to find a way and to draw the map.
//!
//! Written by the editor from the track, never by hand, and much shorter.

use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};

use super::track::{
    LayoutElement, Node, NodeId, NodeKind, Platform, ProfileElement, Segment, SegmentEnd,
    SegmentId, StartPose, TrackFile,
};
use super::{ContentFile, from_ron};
use crate::track::{Direction, SegmentGeometry, Track, usual_directions};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkFile {
    pub version: u32,
    pub segments: Vec<NetworkSegment>,
    pub nodes: Vec<NetworkNode>,
    pub platforms: Vec<Platform>,
}

/// Id, start, height of the end, layout, and the way most trains run: 1 towards its end, -1 towards its
/// start, 0 when its signals do not tell.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NetworkSegment(SegmentId, StartPose, f64, Vec<NetworkElement>, i8);

/// Length, then the radius at each end, 0 when it is straight.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct NetworkElement(f64, f64, f64);

/// Id, then its segments: one where the track stops, two at a joint, and the stem, the through branch
/// and the diverging one of a switch. Positive when it is their end, negative when it is their start.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NetworkNode(NodeId, Vec<i64>);

impl NetworkFile {
    /// Of a whole and valid track.
    pub fn from_track(file: &TrackFile) -> Self {
        let directions = usual_directions(&file.signals);
        let segments = file.segments.iter().map(|segment| {
            let geometry = SegmentGeometry::new(segment);
            NetworkSegment(
                segment.id,
                segment.start,
                geometry.pose_at(geometry.length()).position.y,
                segment.layout.iter().map(NetworkElement::new).collect(),
                match directions.get(&segment.id) {
                    Some(Direction::Forward) => 1,
                    Some(Direction::Backward) => -1,
                    None => 0,
                },
            )
        });
        let nodes = file.nodes.iter().map(|node| {
            let ends = node.kind.segment_ends().into_iter().map(|end| match end {
                SegmentEnd::Start(segment) => -i64::from(segment.0),
                SegmentEnd::End(segment) => i64::from(segment.0),
            });
            NetworkNode(node.id, ends.collect())
        });
        Self {
            version: Self::VERSION,
            segments: segments.collect(),
            nodes: nodes.collect(),
            platforms: file.platforms.clone(),
        }
    }

    /// A track where nothing runs: heights are only right at the ends of the segments.
    pub fn track(&self) -> anyhow::Result<Track> {
        let file = TrackFile {
            segments: self.segments.iter().map(NetworkSegment::segment).collect(),
            nodes: self
                .nodes
                .iter()
                .map(NetworkNode::node)
                .collect::<anyhow::Result<_>>()?,
            platforms: self.platforms.clone(),
            ..TrackFile::empty()
        };
        file.validate()?;
        let directions = self.segments.iter().filter_map(|segment| {
            let direction = match segment.4 {
                0 => return None,
                lead if lead > 0 => Direction::Forward,
                _ => Direction::Backward,
            };
            Some((segment.0, direction))
        });
        Track::simplified(&file, directions.collect())
    }
}

impl NetworkElement {
    fn new(element: &LayoutElement) -> Self {
        match *element {
            LayoutElement::Straight { length } => Self(length, 0.0, 0.0),
            LayoutElement::Arc { length, radius } => Self(length, radius, radius),
            LayoutElement::Clothoid {
                length,
                start_radius,
                end_radius,
            } => Self(
                length,
                start_radius.unwrap_or(0.0),
                end_radius.unwrap_or(0.0),
            ),
        }
    }

    fn element(self) -> LayoutElement {
        let Self(length, start, end) = self;
        let radius = |radius: f64| (radius != 0.0).then_some(radius);
        match (radius(start), radius(end)) {
            (None, None) => LayoutElement::Straight { length },
            (Some(radius), Some(other)) if radius == other => LayoutElement::Arc { length, radius },
            (start_radius, end_radius) => LayoutElement::Clothoid {
                length,
                start_radius,
                end_radius,
            },
        }
    }
}

impl NetworkSegment {
    fn segment(&self) -> Segment {
        let Self(id, start, end_height, layout, _) = self;
        let layout: Vec<LayoutElement> = layout.iter().map(|element| element.element()).collect();
        // Added as `Segment::length` does, for the same result.
        let length: f64 = layout.iter().map(LayoutElement::length).sum();
        Segment {
            id: *id,
            start: *start,
            layout,
            profile: vec![ProfileElement::Gradient {
                length,
                per_mille: (end_height - start.height) / length * 1000.0,
            }],
            cant: Vec::new(),
        }
    }
}

impl NetworkNode {
    fn node(&self) -> anyhow::Result<Node> {
        let Self(id, ends) = self;
        let end = |number: i64| {
            let segment = u32::try_from(number.unsigned_abs()).context("expected a segment")?;
            ensure!(number != 0, "expected a segment other than 0");
            anyhow::Ok(if number > 0 {
                SegmentEnd::End(SegmentId(segment))
            } else {
                SegmentEnd::Start(SegmentId(segment))
            })
        };
        let kind = match ends[..] {
            [only] => NodeKind::TrackEnd(end(only)?),
            [first, second] => NodeKind::Joint(end(first)?, end(second)?),
            [stem, through, diverging] => NodeKind::Switch {
                stem: end(stem)?,
                through: end(through)?,
                diverging: end(diverging)?,
            },
            _ => anyhow::bail!("node {}: expected 1 to 3 segments", id.0),
        };
        Ok(Node { id: *id, kind })
    }
}

impl ContentFile for NetworkFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        from_ron(text)
    }

    fn validate(&self) -> anyhow::Result<()> {
        Ok(())
    }
}
