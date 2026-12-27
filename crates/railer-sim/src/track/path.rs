use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use anyhow::{Context, ensure};

use super::{SegmentGeometry, Track, TrackPose};
use crate::format::track::{NodeId, NodeKind, SegmentEnd, SegmentId, TravelDirection};

/// Added to a way for each diverging branch, so that no train changes track to save a few metres.
const DIVERGING_COST_MILLIMETRES: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Direction {
    /// From the start of the segment to its end.
    Forward,
    Backward,
}

impl Direction {
    pub fn opposite(self) -> Self {
        match self {
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }
}

impl From<TravelDirection> for Direction {
    fn from(direction: TravelDirection) -> Self {
        match direction {
            TravelDirection::Forward => Self::Forward,
            TravelDirection::Backward => Self::Backward,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct DirectedSegment {
    pub segment: SegmentId,
    pub direction: Direction,
}

#[derive(Clone, Copy, Debug)]
pub struct TrackPosition {
    pub segment: SegmentId,
    /// From the start of the segment, whatever the direction of travel.
    pub distance: f64,
}

/// The last platform of a trip, for a train that stops there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Destination {
    /// Along the path: from here on, the whole train stands along the platform.
    pub start_distance: f64,
    pub end_distance: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PathStep {
    directed_segment: DirectedSegment,
    /// Along the path.
    start_distance: f64,
}

/// The segments a train takes, in order. Every axle follows the same list, so a switch cannot
/// split a train. Distances along the path start at the entrance of its first segment.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    steps: Vec<PathStep>,
    /// Between two consecutive steps, so one fewer than the steps.
    nodes: Vec<NodeId>,
    length: f64,
    /// The stop signal at the end of it stays closed. Missing when the train only follows the path.
    pub(crate) destination: Option<Destination>,
}

impl Destination {
    pub fn contains(&self, distance: f64) -> bool {
        (self.start_distance..=self.end_distance).contains(&distance)
    }
}

impl DirectedSegment {
    pub(crate) fn exit(self) -> SegmentEnd {
        match self.direction {
            Direction::Forward => SegmentEnd::End(self.segment),
            Direction::Backward => SegmentEnd::Start(self.segment),
        }
    }

    fn entrance(self) -> SegmentEnd {
        match self.direction {
            Direction::Forward => SegmentEnd::Start(self.segment),
            Direction::Backward => SegmentEnd::End(self.segment),
        }
    }

    fn leaving_by(end: SegmentEnd) -> Self {
        match end {
            SegmentEnd::Start(segment) => Self {
                segment,
                direction: Direction::Backward,
            },
            SegmentEnd::End(segment) => Self {
                segment,
                direction: Direction::Forward,
            },
        }
    }

    pub(crate) fn entering_by(end: SegmentEnd) -> Self {
        match end {
            SegmentEnd::Start(segment) => Self {
                segment,
                direction: Direction::Forward,
            },
            SegmentEnd::End(segment) => Self {
                segment,
                direction: Direction::Backward,
            },
        }
    }
}

impl Path {
    /// Shortest way through the destinations, in order, without ever reversing, that only changes track
    /// when it has to or saves much by it. The whole train
    /// must fit on the path, so the origin is where its rear stands.
    pub fn find(
        track: &Track,
        origin: TrackPosition,
        direction: Direction,
        destinations: &[TrackPosition],
    ) -> anyhow::Result<Self> {
        for position in destinations.iter().chain([&origin]) {
            let length = segment_length(track, position.segment)?;
            ensure!(
                (0.0..=length).contains(&position.distance),
                "segment {}: distance {} is outside 0 to {length}",
                position.segment.0,
                position.distance
            );
        }

        let mut current = DirectedSegment {
            segment: origin.segment,
            direction,
        };
        let mut current_distance = origin.distance;
        let mut directed_segments = vec![current];
        for destination in destinations {
            let is_ahead = destination.segment == current.segment
                && match current.direction {
                    Direction::Forward => destination.distance >= current_distance,
                    Direction::Backward => destination.distance <= current_distance,
                };
            if !is_ahead {
                directed_segments.extend(shortest_way(track, current, destination.segment)?);
                current = directed_segments[directed_segments.len() - 1];
            }
            current_distance = destination.distance;
        }

        let mut length = 0.0;
        let mut steps = Vec::with_capacity(directed_segments.len());
        for directed_segment in directed_segments {
            steps.push(PathStep {
                directed_segment,
                start_distance: length,
            });
            length += segment_length(track, directed_segment.segment)?;
        }
        let nodes = steps
            .windows(2)
            .map(|steps| track.nodes[&steps[0].directed_segment.exit()])
            .collect();
        Ok(Self {
            steps,
            nodes,
            length,
            destination: None,
        })
    }

    /// Goes on past the end by the through branch of each switch, for at least this many metres
    /// unless the track stops before.
    pub fn extend_ahead(&mut self, track: &Track, metres: f64) {
        let wanted_length = self.length + metres;
        while self.length < wanted_length {
            let exit = self.steps[self.steps.len() - 1].directed_segment.exit();
            let Some(&end) = track.connected_ends(exit).first() else {
                break;
            };
            let next = DirectedSegment::entering_by(end);
            self.nodes.push(track.nodes[&exit]);
            self.steps.push(PathStep {
                directed_segment: next,
                start_distance: self.length,
            });
            self.length += track.segments[&next.segment].length();
        }
    }

    /// The same behind the start. Returns the length added there, which shifts every distance along
    /// the path.
    pub fn extend_behind(&mut self, track: &Track, metres: f64) -> f64 {
        let mut added_length = 0.0;
        while added_length < metres {
            let entrance = self.steps[0].directed_segment.entrance();
            let Some(&end) = track.connected_ends(entrance).first() else {
                break;
            };
            let previous = DirectedSegment::leaving_by(end);
            let segment_length = track.segments[&previous.segment].length();
            for step in &mut self.steps {
                step.start_distance += segment_length;
            }
            self.nodes.insert(0, track.nodes[&entrance]);
            self.steps.insert(
                0,
                PathStep {
                    directed_segment: previous,
                    start_distance: 0.0,
                },
            );
            self.length += segment_length;
            added_length += segment_length;
        }
        added_length
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    pub fn segments(&self) -> impl Iterator<Item = DirectedSegment> {
        self.steps.iter().map(|step| step.directed_segment)
    }

    /// Segments met from one distance to a later one, each with the distance of its entrance.
    pub(crate) fn segments_between(
        &self,
        from_distance: f64,
        to_distance: f64,
    ) -> impl Iterator<Item = (DirectedSegment, f64)> {
        let first_index = self
            .steps
            .partition_point(|step| step.start_distance <= from_distance)
            .saturating_sub(1);
        self.steps[first_index..]
            .iter()
            .take_while(move |step| step.start_distance <= to_distance)
            .map(|step| (step.directed_segment, step.start_distance))
    }

    /// Nodes met when moving from one distance to another, in order, in either direction. A point
    /// belongs to the move that reaches it, never to the one that leaves it.
    pub fn nodes_between(
        &self,
        from_distance: f64,
        to_distance: f64,
    ) -> impl Iterator<Item = NodeId> {
        let is_forward = to_distance >= from_distance;
        let index_after = |distance: f64| {
            self.steps[1..].partition_point(|step| {
                if is_forward {
                    step.start_distance <= distance
                } else {
                    step.start_distance < distance
                }
            })
        };
        let (from_index, to_index) = (index_after(from_distance), index_after(to_distance));
        let crossed = &self.nodes[from_index.min(to_index)..from_index.max(to_index)];
        (0..crossed.len()).map(move |index| {
            if is_forward {
                crossed[index]
            } else {
                crossed[crossed.len() - 1 - index]
            }
        })
    }

    /// Clamped to the path.
    pub fn locate(&self, track: &Track, path_distance: f64) -> (TrackPosition, Direction) {
        let index = self
            .steps
            .partition_point(|step| step.start_distance <= path_distance)
            .saturating_sub(1);
        let PathStep {
            directed_segment: DirectedSegment { segment, direction },
            start_distance,
        } = self.steps[index];
        let length = track.segments[&segment].length();
        let travelled = (path_distance - start_distance).clamp(0.0, length);
        let distance = match direction {
            Direction::Forward => travelled,
            Direction::Backward => length - travelled,
        };
        (TrackPosition { segment, distance }, direction)
    }

    /// Facing the direction of travel.
    pub fn pose_at(&self, track: &Track, path_distance: f64) -> TrackPose {
        let (position, direction) = self.locate(track, path_distance);
        let pose = track.segments[&position.segment].pose_at(position.distance);
        match direction {
            Direction::Forward => pose,
            Direction::Backward => pose.reversed(),
        }
    }

    /// Rise per metre, positive uphill along the path.
    pub fn gradient_at(&self, track: &Track, path_distance: f64) -> f64 {
        self.rate_at(track, path_distance, SegmentGeometry::gradient_at)
    }

    /// In 1/m, positive to the right along the path.
    pub fn curvature_at(&self, track: &Track, path_distance: f64) -> f64 {
        self.rate_at(track, path_distance, SegmentGeometry::curvature_at)
    }

    /// Gradients and curvatures change sign when a segment is run backwards.
    fn rate_at(
        &self,
        track: &Track,
        path_distance: f64,
        segment_rate: fn(&SegmentGeometry, f64) -> f64,
    ) -> f64 {
        let (position, direction) = self.locate(track, path_distance);
        let rate = segment_rate(&track.segments[&position.segment], position.distance);
        match direction {
            Direction::Forward => rate,
            Direction::Backward => -rate,
        }
    }
}

fn segment_length(track: &Track, id: SegmentId) -> anyhow::Result<f64> {
    Ok(track
        .segment(id)
        .with_context(|| format!("segment {} does not exist", id.0))?
        .length())
}

/// The segments after `origin`, up to and including the destination. Dijkstra's algorithm.
fn shortest_way(
    track: &Track,
    origin: DirectedSegment,
    destination: SegmentId,
) -> anyhow::Result<Vec<DirectedSegment>> {
    let is_diverging = |end: SegmentEnd| {
        track
            .switches()
            .iter()
            .any(|node| matches!(node.kind, NodeKind::Switch { diverging, .. } if diverging == end))
    };
    // Whole millimetres, because the heap needs a total order.
    let mut queue = BinaryHeap::from([Reverse((0_u64, origin))]);
    let mut previous_segments = HashMap::new();
    let mut shortest_lengths = HashMap::from([(origin, 0_u64)]);
    // Up to an edge of the destination, with the segment entered there and the one before.
    let mut arrival: Option<(u64, DirectedSegment, DirectedSegment)> = None;
    while let Some(Reverse((length, current))) = queue.pop() {
        if arrival.is_some_and(|(arrival_length, ..)| length >= arrival_length) {
            break;
        }
        if length > shortest_lengths[&current] {
            continue;
        }
        let exit = current.exit();
        for &end in track.connected_ends(exit) {
            let next = DirectedSegment::entering_by(end);
            let entry_length = if is_diverging(exit) || is_diverging(end) {
                length + DIVERGING_COST_MILLIMETRES
            } else {
                length
            };
            if next.segment == destination {
                if arrival.is_none_or(|(arrival_length, ..)| entry_length < arrival_length) {
                    arrival = Some((entry_length, next, current));
                }
                continue;
            }
            let next_length =
                entry_length + (segment_length(track, next.segment)? * 1000.0).round() as u64;
            if shortest_lengths
                .get(&next)
                .is_none_or(|&known_length| next_length < known_length)
            {
                shortest_lengths.insert(next, next_length);
                previous_segments.insert(next, current);
                queue.push(Reverse((next_length, next)));
            }
        }
    }
    let Some((_, last, before_last)) = arrival else {
        anyhow::bail!(
            "no way from segment {} ({:?}) to segment {} without reversing",
            origin.segment.0,
            origin.direction,
            destination.0
        );
    };
    let mut way = vec![last, before_last];
    while way[way.len() - 1] != origin {
        way.push(previous_segments[&way[way.len() - 1]]);
    }
    way.pop();
    way.reverse();
    Ok(way)
}
