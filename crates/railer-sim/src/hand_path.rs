//! The paths of the trains when the player sets the switches: by the switches as they stand, the
//! segments under the train kept.

use std::collections::HashSet;

use crate::format::track::SegmentId;
use crate::signals::{Signalling, SwitchPosition};
use crate::track::{DirectedSegment, Direction, Path, Track, TrackPosition};
use crate::train::{Train, TrainId};
use crate::world::World;

/// Metres of path that a train with a driver keeps at each end, and one without.
/// The driving display shows up to 10 km.
pub(crate) const DRIVEN_REACH: f64 = 10_000.0;
pub(crate) const STANDING_REACH: f64 = 1000.0;

/// The way by the switches as they stand, from `position` in `direction`, at least `metres` long
/// unless the track ends. A switch met from a branch is always passed.
pub fn way_by_switches(
    track: &Track,
    signalling: &Signalling,
    position: TrackPosition,
    direction: Direction,
    metres: f64,
) -> Path {
    let first = DirectedSegment {
        segment: position.segment,
        direction,
    };
    let length = segment_length(track, first);
    let remaining = match direction {
        Direction::Forward => length - position.distance,
        Direction::Backward => position.distance,
    };
    let mut taken = HashSet::from([first.segment]);
    let ahead = follow_switches(track, signalling, first, metres - remaining, &mut taken);
    Path::along(track, [first].into_iter().chain(ahead))
}

/// The new path of a train and its front along it, when the present one no longer does: too short,
/// or not by the switches.
pub(crate) fn renewed_path(
    track: &Track,
    signalling: &Signalling,
    train: &Train,
    reach: f64,
    have_switches_moved: bool,
) -> Option<(Path, f64)> {
    let path = train.travel_path();
    let (front_distance, rear_distance) = (train.front_distance(), train.rear_distance());
    let segments: Vec<DirectedSegment> = path.segments().collect();
    let first_under = path.segments_between(0.0, rear_distance).count() - 1;
    let (_, under_start) = path
        .segments_between(rear_distance, front_distance)
        .next()?;
    let under_count = path.segments_between(rear_distance, front_distance).count();
    let last_under = first_under + under_count - 1;
    let under = &segments[first_under..=last_under];
    let (first, last) = (*segments.first()?, *segments.last()?);

    let is_track_end = |run: DirectedSegment| next_by_switches(track, signalling, run).is_none();
    let is_short = (path.length() - front_distance < reach && !is_track_end(last))
        || (rear_distance < reach && !is_track_end(turned(first)));
    let is_wrong = have_switches_moved
        && !(segments[last_under..]
            .windows(2)
            .all(|pair| next_by_switches(track, signalling, pair[0]) == Some(pair[1]))
            && segments[..=first_under].windows(2).all(|pair| {
                next_by_switches(track, signalling, turned(pair[1])) == Some(turned(pair[0]))
            }));
    // A destination is left by a change of cab or a trip given up.
    if !is_short && !is_wrong && path.destination.is_none() {
        return None;
    }

    // With some margin, not to do this again at once.
    let wanted = reach * 1.25;
    let under_end = under_start
        + under
            .iter()
            .map(|&run| segment_length(track, run))
            .sum::<f64>();
    let mut taken: HashSet<SegmentId> = under.iter().map(|run| run.segment).collect();
    let ahead = follow_switches(
        track,
        signalling,
        under[under.len() - 1],
        wanted - (under_end - front_distance),
        &mut taken,
    );
    let behind = follow_switches(
        track,
        signalling,
        turned(under[0]),
        wanted - (rear_distance - under_start),
        &mut taken,
    );
    let added_behind: f64 = behind.iter().map(|&run| segment_length(track, run)).sum();
    let new_path = Path::along(
        track,
        behind
            .iter()
            .rev()
            .map(|&run| turned(run))
            .chain(under.iter().copied())
            .chain(ahead),
    );
    (new_path != *path).then_some((new_path, front_distance - under_start + added_behind))
}

/// The segments after `from`, until they are `metres` long.
fn follow_switches(
    track: &Track,
    signalling: &Signalling,
    mut from: DirectedSegment,
    mut metres: f64,
    taken: &mut HashSet<SegmentId>,
) -> Vec<DirectedSegment> {
    let mut way = Vec::new();
    // Round a loop, it stops before a segment comes back.
    while metres > 0.0
        && let Some(next) = next_by_switches(track, signalling, from)
        && taken.insert(next.segment)
    {
        metres -= segment_length(track, next);
        way.push(next);
        from = next;
    }
    way
}

fn next_by_switches(
    track: &Track,
    signalling: &Signalling,
    from: DirectedSegment,
) -> Option<DirectedSegment> {
    Path::next_by_switches(track, from.exit(), |node| {
        signalling
            .switch_position(node)
            .is_some_and(|switch| switch.position == SwitchPosition::Diverging)
    })
}

fn turned(run: DirectedSegment) -> DirectedSegment {
    DirectedSegment {
        segment: run.segment,
        direction: run.direction.opposite(),
    }
}

fn segment_length(track: &Track, run: DirectedSegment) -> f64 {
    track
        .segment(run.segment)
        .map_or(0.0, |segment| segment.length())
}

impl World {
    /// Ahead of the leading end, then behind the other one, by the present switches. For the map.
    pub fn present_ways(&self, id: TrainId) -> Option<[Path; 2]> {
        let train = self.trains.get(&id)?;
        let path = train.travel_path();
        let way = |distance: f64, is_behind: bool| {
            let (position, direction) = path.locate(&self.track, distance);
            let direction = if is_behind {
                direction.opposite()
            } else {
                direction
            };
            way_by_switches(
                &self.track,
                &self.signalling,
                position,
                direction,
                DRIVEN_REACH,
            )
        };
        Some([
            way(train.front_distance(), false),
            way(train.rear_distance(), true),
        ])
    }
}
