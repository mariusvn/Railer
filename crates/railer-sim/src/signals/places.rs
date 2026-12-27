//! What stands beside the track for the trains of one direction.

use std::collections::HashMap;

use crate::format::track::{SegmentId, TravelDirection};
use crate::track::{DirectedSegment, Direction, Path, Track};

/// Signals or signs, along each segment in each direction of travel.
pub struct TracksidePlaces<T> {
    /// Distances from where the train enters the segment, in order.
    by_segment: HashMap<DirectedSegment, Vec<(f64, T)>>,
}

impl<T: Copy> TracksidePlaces<T> {
    pub fn new(
        track: &Track,
        places: impl IntoIterator<Item = (T, SegmentId, f64, TravelDirection)>,
    ) -> Self {
        let mut by_segment: HashMap<DirectedSegment, Vec<(f64, T)>> = HashMap::new();
        for (place, segment, distance, direction) in places {
            let Some(length) = track.segment(segment).map(|segment| segment.length()) else {
                continue;
            };
            let (direction, travelled) = match direction {
                TravelDirection::Forward => (Direction::Forward, distance.min(length)),
                TravelDirection::Backward => (Direction::Backward, length - distance.min(length)),
            };
            by_segment
                .entry(DirectedSegment { segment, direction })
                .or_default()
                .push((travelled, place));
        }
        for places in by_segment.values_mut() {
            places.sort_by(|first, second| first.0.total_cmp(&second.0));
        }
        Self { by_segment }
    }

    pub fn is_empty(&self) -> bool {
        self.by_segment.is_empty()
    }

    pub fn along(&self, directed_segment: DirectedSegment) -> &[(f64, T)] {
        self.by_segment
            .get(&directed_segment)
            .map_or(&[], Vec::as_slice)
    }

    /// Those that face a train going from the first distance along its path, excluded, to the second
    /// one, in the order they are met.
    pub fn between(
        &self,
        path: &Path,
        from_distance: f64,
        to_distance: f64,
    ) -> impl Iterator<Item = (T, f64)> {
        path.segments_between(from_distance, to_distance)
            .flat_map(move |(directed_segment, start_distance)| {
                self.along(directed_segment)
                    .iter()
                    .map(move |&(travelled, place)| (place, start_distance + travelled))
            })
            .filter(move |&(_, distance)| from_distance < distance && distance <= to_distance)
    }
}
