use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use anyhow::{Context, ensure};

use super::{SegmentGeometry, Track, TrackPose};
use crate::format::track::{NodeId, SegmentEnd, SegmentId, TravelDirection};
use crate::train::TrainId;

/// Added to a way for each diverging branch, so that no train changes track to save a few metres.
const DIVERGING_COST_MILLIMETRES: u64 = 1_000_000;
/// A metre run against the usual direction of its track counts for this many.
const AGAINST_TRAFFIC_FACTOR: u64 = 10;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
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

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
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

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
struct PathStep {
    directed_segment: DirectedSegment,
    /// Along the path.
    start_distance: f64,
}

/// The segments a train takes, in order. Every axle follows the same list, so a switch cannot
/// split a train. Distances along the path start at the entrance of its first segment.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Path {
    steps: Vec<PathStep>,
    /// Between two consecutive steps, so one fewer than the steps.
    nodes: Vec<NodeId>,
    length: f64,
    /// Where the trip ends: the first stop signal after it stays closed. Missing when the train only
    /// follows the path.
    pub(crate) destination: Option<f64>,
    /// The train without a driver that this one goes to couple: the only one it may share its way
    /// with.
    pub(crate) joins: Option<TrainId>,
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
    /// or runs against the usual direction when it has to or saves much by it. The whole train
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

        Ok(Self::along(track, directed_segments))
    }

    /// Where a train leaving by this end enters next: after the stem of a switch, the branch it is
    /// set for, and after a branch, the stem.
    pub(crate) fn next_by_switches(
        track: &Track,
        exit: SegmentEnd,
        is_diverging: impl FnOnce(NodeId) -> bool,
    ) -> Option<DirectedSegment> {
        let end = match track.connected_ends(exit) {
            [end] => end,
            [] => return None,
            ends => {
                let is_diverging = is_diverging(*track.nodes.get(&exit)?);
                ends.iter()
                    .find(|end| track.diverging_ends.contains(end) == is_diverging)?
            }
        };
        Some(DirectedSegment::entering_by(*end))
    }

    /// The segments must exist and follow one another.
    pub(crate) fn along(
        track: &Track,
        directed_segments: impl IntoIterator<Item = DirectedSegment>,
    ) -> Self {
        let mut length = 0.0;
        let steps: Vec<PathStep> = directed_segments
            .into_iter()
            .map(|directed_segment| {
                let start_distance = length;
                length += track.segments[&directed_segment.segment].length();
                PathStep {
                    directed_segment,
                    start_distance,
                }
            })
            .collect();
        let nodes = steps
            .windows(2)
            .map(|steps| track.nodes[&steps[0].directed_segment.exit()])
            .collect();
        Self {
            steps,
            nodes,
            length,
            destination: None,
            joins: None,
        }
    }

    fn index_at(&self, path_distance: f64) -> usize {
        self.steps
            .partition_point(|step| step.start_distance <= path_distance)
            .saturating_sub(1)
    }

    /// The segment at a distance, and how far into it in the direction of the path.
    pub(crate) fn run_position(&self, track: &Track, path_distance: f64) -> (DirectedSegment, f64) {
        let (position, direction) = self.locate(track, path_distance);
        let travelled = match direction {
            Direction::Forward => position.distance,
            Direction::Backward => track.segments[&position.segment].length() - position.distance,
        };
        let directed_segment = DirectedSegment {
            segment: position.segment,
            direction,
        };
        (directed_segment, travelled)
    }

    /// Metres from one run position to another one ahead of it, whatever the switches, with the
    /// segments strictly between theirs. Missing when more than `reach` apart. Both may overlap by
    /// `reach` within one segment.
    // shortcut: an overlap across a joint is not seen, which contact between trains will prevent.
    pub(crate) fn way_between(
        track: &Track,
        (from, from_travelled): (DirectedSegment, f64),
        (to, to_travelled): (DirectedSegment, f64),
        reach: f64,
    ) -> Option<(f64, Vec<DirectedSegment>)> {
        if from == to {
            let gap = to_travelled - from_travelled;
            return (gap.abs() <= reach).then(|| (gap, Vec::new()));
        }
        let remaining = track.segments[&from.segment].length() - from_travelled;
        if remaining > reach {
            return None;
        }
        track.connected_ends(from.exit()).iter().find_map(|&end| {
            let next = DirectedSegment::entering_by(end);
            let (gap, mut between) =
                Self::way_between(track, (next, -remaining), (to, to_travelled), reach)?;
            if next != to {
                between.insert(0, next);
            }
            Some((gap, between))
        })
    }

    /// `rear` up to `rear_distance`, then `between`, then `front` from `front_distance` on: see
    /// `way_between`. Distances of `rear` stay the same. Also returns what to add to those of
    /// `front`.
    pub(crate) fn joined(
        track: &Track,
        (rear, rear_distance): (&Path, f64),
        between: &[DirectedSegment],
        (front, front_distance): (&Path, f64),
    ) -> (Path, f64) {
        let rear_index = rear.index_at(rear_distance);
        let front_index = front.index_at(front_distance);
        let front_step = front.steps[front_index];
        let is_same_segment =
            rear.steps[rear_index].directed_segment == front_step.directed_segment;
        let front_rest = &front.steps[front_index + usize::from(is_same_segment)..];
        let segments = rear.steps[..=rear_index]
            .iter()
            .map(|step| step.directed_segment)
            .chain(between.iter().copied())
            .chain(front_rest.iter().map(|step| step.directed_segment));
        let path = Self::along(track, segments);
        let joined_index = if is_same_segment {
            rear_index
        } else {
            rear_index + 1 + between.len()
        };
        let offset = path.steps[joined_index].start_distance - front_step.start_distance;
        (path, offset)
    }

    /// What the search minimises, over the whole segments of the path.
    pub(crate) fn cost(&self, track: &Track) -> u64 {
        let joints = self.steps.windows(2).map(|steps| {
            step_cost(
                track,
                steps[0].directed_segment.exit(),
                steps[1].directed_segment,
            )
        });
        running_cost(track, self.steps[0].directed_segment) + joints.sum::<u64>()
    }

    /// Puts before the start the segments `other` runs between two distances, the last of which must
    /// be the first one of this path. Returns the distance, along this path, of the entrance of that
    /// last one.
    pub(crate) fn join_behind(
        &mut self,
        other: &Path,
        from_distance: f64,
        to_distance: f64,
    ) -> f64 {
        let index_at = |distance: f64| {
            other.steps[1..].partition_point(|step| step.start_distance <= distance)
        };
        let (first, last) = (index_at(from_distance), index_at(to_distance));
        debug_assert_eq!(
            other.steps[last].directed_segment,
            self.steps[0].directed_segment
        );
        let first_distance = other.steps[first].start_distance;
        let added_length = other.steps[last].start_distance - first_distance;
        for step in &mut self.steps {
            step.start_distance += added_length;
        }
        let behind = other.steps[first..last].iter().map(|step| PathStep {
            start_distance: step.start_distance - first_distance,
            ..*step
        });
        self.steps.splice(0..0, behind);
        self.nodes
            .splice(0..0, other.nodes[first..last].iter().copied());
        self.length += added_length;
        added_length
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

    /// The same segments the other way, without destination: a distance `d` becomes
    /// `length() - d`.
    pub fn reversed(&self) -> Path {
        let mut end_distance = self.length;
        let steps = self
            .steps
            .iter()
            .rev()
            .map(|step| {
                let start_distance = self.length - end_distance;
                end_distance = step.start_distance;
                PathStep {
                    directed_segment: DirectedSegment {
                        segment: step.directed_segment.segment,
                        direction: step.directed_segment.direction.opposite(),
                    },
                    start_distance,
                }
            })
            .collect();
        Self {
            steps,
            nodes: self.nodes.iter().rev().copied().collect(),
            length: self.length,
            destination: None,
            joins: None,
        }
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

    /// In metres, positive when the left rail is higher, looking along the path.
    pub fn cant_at(&self, track: &Track, path_distance: f64) -> f64 {
        self.rate_at(track, path_distance, SegmentGeometry::cant_at)
    }

    /// Cant, gradients and curvatures change sign when a segment is run backwards.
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

fn millimetres(track: &Track, id: SegmentId) -> u64 {
    (track.segments[&id].length() * 1000.0).round() as u64
}

fn running_cost(track: &Track, run: DirectedSegment) -> u64 {
    let is_against_traffic = track
        .usual_directions
        .get(&run.segment)
        .is_some_and(|&usual| usual != run.direction);
    let factor = if is_against_traffic {
        AGAINST_TRAFFIC_FACTOR
    } else {
        1
    };
    millimetres(track, run.segment) * factor
}

/// To leave by `exit` and run `next`.
fn step_cost(track: &Track, exit: SegmentEnd, next: DirectedSegment) -> u64 {
    let is_diverging =
        track.diverging_ends.contains(&exit) || track.diverging_ends.contains(&next.entrance());
    let diverging_cost = if is_diverging {
        DIVERGING_COST_MILLIMETRES
    } else {
        0
    };
    diverging_cost + running_cost(track, next)
}

/// The segments after `origin`, up to and including the destination. Dijkstra's algorithm.
fn shortest_way(
    track: &Track,
    origin: DirectedSegment,
    destination: SegmentId,
) -> anyhow::Result<Vec<DirectedSegment>> {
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
            let next_length = length + step_cost(track, exit, next);
            if next.segment == destination {
                // The destination adds no length, only what running it the wrong way costs more.
                let entry_length = next_length - millimetres(track, destination);
                if arrival.is_none_or(|(arrival_length, ..)| entry_length < arrival_length) {
                    arrival = Some((entry_length, next, current));
                }
                continue;
            }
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
