//! The track cut into detection sections: at each signal, and around each switch.

use std::collections::HashMap;

use super::SwitchPosition;
use crate::format::track::{NodeId, NodeKind, SegmentEnd, SegmentId};
use crate::track::{DirectedSegment, Direction, Path, Track};

/// Between the middles of two tracks: two loading gauges of 3.29 m side by side, with some room.
const CLEAR_SPACING: f64 = 3.5;
/// Occupation starts at the first axle, and the buffers go further.
const LONGEST_OVERHANG: f64 = 4.0;
/// A signal closer than this to the tip of a switch does not cut its section.
const SHORTEST_BRANCH: f64 = 1.0;

/// A way through a switch: its index in `Sections::switches`, and the position it needs.
pub type Branch = (usize, SwitchPosition);

pub struct Switch {
    pub node: NodeId,
    pub stem: SegmentEnd,
    pub through: SegmentEnd,
    pub diverging: SegmentEnd,
    /// Kilometres per hour. Missing without a limit on the diverging branch.
    pub diverging_speed: Option<f64>,
}

/// A stretch of a segment that belongs to one section.
struct Piece {
    start_distance: f64,
    end_distance: f64,
    section: usize,
    branch: Option<Branch>,
    /// The same for every piece of a section: away from the tip of its switch, or along the segment.
    forward: Direction,
}

/// A piece as a train meets it.
#[derive(Clone, Copy, Debug)]
pub struct MetSection {
    /// From the entrance of the segment, or along a path.
    pub start_distance: f64,
    pub end_distance: f64,
    pub section: usize,
    pub branch: Option<Branch>,
    pub is_forward: bool,
}

pub struct Sections {
    /// Sections have the index of their switch, then come those without any.
    pub count: usize,
    pub switches: Vec<Switch>,
    /// In order along each segment.
    pieces: HashMap<SegmentId, Vec<Piece>>,
    /// Where a train meets a switch, with its position when it comes by a branch.
    switch_ends: HashMap<SegmentEnd, (usize, Option<SwitchPosition>)>,
}

impl Sections {
    pub fn new(track: &Track) -> Self {
        let mut switches = Vec::new();
        let mut switch_ends = HashMap::new();
        let mut branch_lengths = HashMap::new();
        for node in track.switches() {
            let NodeKind::Switch {
                stem,
                through,
                diverging,
            } = node.kind
            else {
                continue;
            };
            let index = switches.len();
            let fouling_distance = fouling_distance(track, through, diverging);
            switch_ends.insert(stem, (index, None));
            for (end, position) in [
                (through, SwitchPosition::Through),
                (diverging, SwitchPosition::Diverging),
            ] {
                switch_ends.insert(end, (index, Some(position)));
                branch_lengths.insert(end, branch_length(track, end, fouling_distance));
            }
            switches.push(Switch {
                node: node.id,
                stem,
                through,
                diverging,
                diverging_speed: lowest_limit(track, diverging, branch_lengths[&diverging]),
            });
        }

        let mut count = switches.len();
        let mut pieces = HashMap::new();
        for (id, segment) in track.segments() {
            let length = segment.length();
            let length_of_branch =
                |end: SegmentEnd| branch_lengths.get(&end).copied().unwrap_or(0.0);
            let mut first_edge = length_of_branch(SegmentEnd::Start(id));
            let mut last_edge = length - length_of_branch(SegmentEnd::End(id));
            if first_edge > last_edge {
                // A short crossover: each switch keeps its half, so that a train can pass on each side.
                first_edge = (first_edge + last_edge) / 2.0;
                last_edge = first_edge;
            }
            let mut edges = vec![0.0, first_edge, last_edge, length];
            edges.extend(
                track
                    .signals()
                    .iter()
                    .filter(|signal| signal.segment == id)
                    .map(|signal| signal.distance.min(length)),
            );
            edges.sort_by(f64::total_cmp);
            edges.dedup();
            let segment_pieces = edges
                .windows(2)
                .map(|edges| {
                    let middle = edges[0].midpoint(edges[1]);
                    let (switch_end, forward) = if middle < first_edge {
                        (Some(SegmentEnd::Start(id)), Direction::Forward)
                    } else if middle > last_edge {
                        (Some(SegmentEnd::End(id)), Direction::Backward)
                    } else {
                        (None, Direction::Forward)
                    };
                    let branch = switch_end.and_then(|end| {
                        let (switch, position) = switch_ends[&end];
                        Some((switch, position?))
                    });
                    let section = branch.map_or(count, |(switch, _)| switch);
                    if branch.is_none() {
                        count += 1;
                    }
                    Piece {
                        start_distance: edges[0],
                        end_distance: edges[1],
                        section,
                        branch,
                        forward,
                    }
                })
                .collect();
            pieces.insert(id, segment_pieces);
        }
        Self {
            count,
            switches,
            pieces,
            switch_ends,
        }
    }

    /// Distances from the entrance of the segment, in the order they are met.
    pub fn along(&self, directed_segment: DirectedSegment) -> impl Iterator<Item = MetSection> {
        let DirectedSegment { segment, direction } = directed_segment;
        let pieces: &[Piece] = self.pieces.get(&segment).map_or(&[], Vec::as_slice);
        let length = pieces.last().map_or(0.0, |last| last.end_distance);
        (0..pieces.len()).map(move |index| {
            let (piece, start_distance, end_distance) = match direction {
                Direction::Forward => {
                    let piece = &pieces[index];
                    (piece, piece.start_distance, piece.end_distance)
                }
                Direction::Backward => {
                    let piece = &pieces[pieces.len() - 1 - index];
                    (
                        piece,
                        length - piece.end_distance,
                        length - piece.start_distance,
                    )
                }
            };
            MetSection {
                start_distance,
                end_distance,
                section: piece.section,
                branch: piece.branch,
                is_forward: direction == piece.forward,
            }
        })
    }

    pub fn along_path(&self, path: &Path) -> Vec<MetSection> {
        path.segments_between(0.0, path.length())
            .flat_map(|(directed_segment, start_distance)| {
                self.along(directed_segment).map(move |met| MetSection {
                    start_distance: start_distance + met.start_distance,
                    end_distance: start_distance + met.end_distance,
                    ..met
                })
            })
            .collect()
    }

    /// The same, a switch met from a branch being passed however it is set.
    pub fn next_segment_trailing(
        &self,
        track: &Track,
        exit: SegmentEnd,
        position_of: impl Fn(usize) -> SwitchPosition,
    ) -> Option<DirectedSegment> {
        self.next_segment(track, exit, |index| {
            let position = position_of(index);
            match self.switch_ends.get(&exit) {
                Some(&(_, Some(branch))) => branch,
                _ => position,
            }
        })
    }

    /// Where a train leaving a segment by this end enters the next one. Missing at the end of the
    /// track, and when a switch is set against the train.
    pub fn next_segment(
        &self,
        track: &Track,
        exit: SegmentEnd,
        position_of: impl Fn(usize) -> SwitchPosition,
    ) -> Option<DirectedSegment> {
        let entrance = match self.switch_ends.get(&exit) {
            None => *track.connected_ends(exit).first()?,
            Some(&(index, None)) => match position_of(index) {
                SwitchPosition::Through => self.switches[index].through,
                SwitchPosition::Diverging => self.switches[index].diverging,
            },
            Some(&(index, Some(position))) => {
                if position_of(index) != position {
                    return None;
                }
                self.switches[index].stem
            }
        };
        Some(DirectedSegment::entering_by(entrance))
    }
}

/// From the tip of a switch to where trains can stand on both of its branches.
///
/// shortcut: never past the end of the shorter branch, to follow into the next segments when a route
/// has a switch cut inside its own fouling zone.
fn fouling_distance(track: &Track, through: SegmentEnd, diverging: SegmentEnd) -> f64 {
    let place = |end: SegmentEnd, distance: f64| {
        let (SegmentEnd::Start(id) | SegmentEnd::End(id)) = end;
        let segment = track.segment(id)?;
        let from_start = match end {
            SegmentEnd::Start(_) => distance,
            SegmentEnd::End(_) => segment.length() - distance,
        };
        (distance <= segment.length()).then(|| segment.pose_at(from_start).position)
    };
    let mut distance = 0.0;
    while let Some((first, second)) = place(through, distance).zip(place(diverging, distance))
        && first.distance(second) < CLEAR_SPACING
    {
        distance += 1.0;
    }
    distance + LONGEST_OVERHANG
}

/// The part of the fouling distance on this branch: a signal on it ends the section of the switch.
fn branch_length(track: &Track, end: SegmentEnd, fouling_distance: f64) -> f64 {
    let (SegmentEnd::Start(id) | SegmentEnd::End(id)) = end;
    let length = track.segment(id).map_or(0.0, |segment| segment.length());
    track
        .signals()
        .iter()
        .filter(|signal| signal.segment == id)
        .map(|signal| match end {
            SegmentEnd::Start(_) => signal.distance,
            SegmentEnd::End(_) => length - signal.distance,
        })
        .filter(|&distance| distance >= SHORTEST_BRANCH)
        .fold(fouling_distance.min(length), f64::min)
}

/// Over the first metres after this end.
fn lowest_limit(track: &Track, end: SegmentEnd, metres: f64) -> Option<f64> {
    let (SegmentEnd::Start(id) | SegmentEnd::End(id)) = end;
    let length = track.segment(id)?.length();
    let (start, stop) = match end {
        SegmentEnd::Start(_) => (0.0, metres),
        SegmentEnd::End(_) => (length - metres, length),
    };
    track
        .speed_limits()
        .iter()
        .filter(|limit| {
            limit.segment == id && limit.start_distance < stop && limit.end_distance > start
        })
        .map(|limit| limit.kilometres_per_hour)
        .min_by(f64::total_cmp)
}
