//! What stands along a path: speed limits, gradients and platforms, at distances along the path.

use super::{DirectedSegment, Direction, Path, Track};
use crate::format::track::{PlatformId, Side, SignalKind};
use serde::{Deserialize, Serialize};

/// A stretch of a path where a value stays the same.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct PathSection<T> {
    pub start_distance: f64,
    pub end_distance: f64,
    pub value: T,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct PathPlatform {
    pub platform: PlatformId,
    pub start_distance: f64,
    /// Where the front of a train stops at the latest.
    pub end_distance: f64,
    /// Towards the front of the train.
    pub side: Side,
}

/// A segment as it lies along a path.
struct PlacedSegment {
    directed_segment: DirectedSegment,
    start_distance: f64,
    length: f64,
}

impl PlacedSegment {
    /// From distances along the segment to distances along the path, in the order they are met.
    fn along_path(&self, start_distance: f64, end_distance: f64) -> (f64, f64) {
        let (first, last) = match self.directed_segment.direction {
            Direction::Forward => (start_distance, end_distance),
            Direction::Backward => (self.length - end_distance, self.length - start_distance),
        };
        (self.start_distance + first, self.start_distance + last)
    }
}

impl Path {
    /// The whole path, cut where the limit changes. Without a value, no limit is given there.
    /// Where several limits overlap, the lowest one counts.
    pub fn speed_limits(&self, track: &Track) -> Vec<PathSection<Option<f64>>> {
        let mut limits = Vec::new();
        for placed in self.placed_segments(track) {
            for limit in track.speed_limits() {
                if limit.segment == placed.directed_segment.segment {
                    let (start, end) = placed.along_path(limit.start_distance, limit.end_distance);
                    limits.push((start, end, limit.kilometres_per_hour));
                }
            }
        }
        let mut edges: Vec<f64> = limits
            .iter()
            .flat_map(|&(start, end, _)| [start, end])
            .chain([0.0, self.length()])
            .collect();
        edges.sort_by(f64::total_cmp);
        edges.dedup();
        merge_equal_neighbours(edges.windows(2).map(|edges| {
            let middle = (edges[0] + edges[1]) / 2.0;
            PathSection {
                start_distance: edges[0],
                end_distance: edges[1],
                value: limits
                    .iter()
                    .filter(|&&(start, end, _)| start <= middle && middle <= end)
                    .map(|&(_, _, kilometres_per_hour)| kilometres_per_hour)
                    .min_by(f64::total_cmp),
            }
        }))
    }

    /// The whole path, in per mille, positive uphill.
    pub fn gradients(&self, track: &Track) -> Vec<PathSection<f64>> {
        let mut gradients = Vec::new();
        for placed in self.placed_segments(track) {
            let segment = &track.segments[&placed.directed_segment.segment];
            for (start, end, rate) in segment.gradient_stretches() {
                let (start_distance, end_distance) = placed.along_path(start, end);
                gradients.push(PathSection {
                    start_distance,
                    end_distance,
                    value: match placed.directed_segment.direction {
                        Direction::Forward => rate * 1000.0,
                        // Not a negation, which would give a negative zero.
                        Direction::Backward => 0.0 - rate * 1000.0,
                    },
                });
            }
        }
        gradients.sort_by(|first, second| first.start_distance.total_cmp(&second.start_distance));
        merge_equal_neighbours(gradients)
    }

    /// In the order they are met.
    pub fn platforms(&self, track: &Track) -> Vec<PathPlatform> {
        let mut platforms = Vec::new();
        for placed in self.placed_segments(track) {
            for platform in track.platforms() {
                if platform.segment == placed.directed_segment.segment {
                    let (start_distance, end_distance) =
                        placed.along_path(platform.start_distance, platform.end_distance);
                    platforms.push(PathPlatform {
                        platform: platform.id,
                        start_distance,
                        end_distance,
                        side: match placed.directed_segment.direction {
                            Direction::Forward => platform.side,
                            Direction::Backward => platform.side.opposite(),
                        },
                    });
                }
            }
        }
        platforms.sort_by(|first, second| first.start_distance.total_cmp(&second.start_distance));
        platforms
    }

    /// Distances of the protected stop signals that face the train, segment by segment.
    pub(crate) fn protected_stops(&self, track: &Track) -> Vec<f64> {
        let mut distances = Vec::new();
        for placed in self.placed_segments(track) {
            let DirectedSegment { segment, direction } = placed.directed_segment;
            for signal in track.signals() {
                if signal.kind == SignalKind::ProtectedStop
                    && signal.segment == segment
                    && Direction::from(signal.direction) == direction
                {
                    distances.push(placed.along_path(signal.distance, signal.distance).0);
                }
            }
        }
        distances
    }

    fn placed_segments(&self, track: &Track) -> Vec<PlacedSegment> {
        let mut start_distance = 0.0;
        self.segments()
            .map(|directed_segment| {
                let length = track.segments[&directed_segment.segment].length();
                let placed = PlacedSegment {
                    directed_segment,
                    start_distance,
                    length,
                };
                start_distance += length;
                placed
            })
            .collect()
    }
}

fn merge_equal_neighbours<T: PartialEq>(
    sections: impl IntoIterator<Item = PathSection<T>>,
) -> Vec<PathSection<T>> {
    let mut merged: Vec<PathSection<T>> = Vec::new();
    for section in sections {
        match merged.last_mut() {
            Some(previous) if previous.value == section.value => {
                previous.end_distance = section.end_distance;
            }
            _ => merged.push(section),
        }
    }
    merged
}
