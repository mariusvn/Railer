//! Buffers of two trains that meet. They only push: the trains are not coupled.

use glam::DVec3;
use serde::{Deserialize, Serialize};

use crate::format::track::SegmentEnd;
use crate::modules::motion::buffer_force;
use crate::track::{DirectedSegment, Path, Track};
use crate::train::{Train, TrainId, Vehicle};
use crate::world::{Event, STEP_SECONDS, World};

const STEPS_BETWEEN_SEARCHES: u64 = 10;
/// Metres between two ends in the world, below which their trains are followed at every step.
const SEARCH_REACH: f64 = 20.0;
/// Metres, beyond which two ends are not one inside the other but simply past each other.
const LARGEST_OVERLAP: f64 = 3.0;
/// Metres of compressed buffers, beyond which the trains are given one speed: the springs are too
/// soft to stop a fast train in steps of this length.
const LARGEST_COMPRESSION: f64 = 0.2;
/// Metres from the tip of a switch, within which trains on its two branches hit each other.
const FOULING_DISTANCE: f64 = 15.0;
/// Metres, after which the same two trains may meet again.
const RELEASE_GAP: f64 = 0.5;

/// The pairs of trains that may touch.
#[derive(Clone, Default, Deserialize, Serialize)]
pub(crate) struct Contacts {
    pairs: Vec<Pair>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Pair {
    trains: [TrainId; 2],
    is_touching: bool,
}

struct Meeting {
    /// Negative when the buffers are compressed.
    gap: f64,
    /// What turns the speed of a vehicle of each train into a speed towards the other one.
    signs: [f64; 2],
    /// Of the vehicle at the end of each train.
    vehicles: [usize; 2],
    /// From two branches of a switch: there are no buffers face to face to push.
    is_from_the_side: bool,
}

/// One end of a train, facing out of it.
struct End {
    run: DirectedSegment,
    travelled: f64,
    sign: f64,
    vehicle: usize,
}

pub fn step(world: &mut World) {
    if world.step_count().is_multiple_of(STEPS_BETWEEN_SEARCHES) {
        search(world);
    }
    let World {
        track,
        trains,
        contacts,
        events,
        ..
    } = world;
    for pair in &mut contacts.pairs {
        let [first_id, second_id] = pair.trains;
        let (Some(first), Some(second)) = (trains.get(&first_id), trains.get(&second_id)) else {
            continue;
        };
        let Some(meeting) = meeting(track, first, second) else {
            pair.is_touching = false;
            continue;
        };
        if meeting.gap >= 0.0 {
            pair.is_touching &= meeting.gap <= RELEASE_GAP;
            continue;
        }
        let ends = [
            &first.vehicles[meeting.vehicles[0]],
            &second.vehicles[meeting.vehicles[1]],
        ];
        let closing_speed = meeting.signs[0] * ends[0].speed + meeting.signs[1] * ends[1].speed;
        if !pair.is_touching {
            pair.is_touching = true;
            for (train, other) in [(first_id, second_id), (second_id, first_id)] {
                events.push(Event::BuffersMet {
                    train,
                    other,
                    speed: closing_speed.max(0.0),
                });
            }
        }

        let is_too_deep = meeting.is_from_the_side || meeting.gap < -LARGEST_COMPRESSION;
        if is_too_deep && closing_speed > 0.0 {
            // Both trains as wholes, so that their own couplers are not crushed either.
            let (mut momentum, mut mass) = (0.0, 0.0);
            // The second train faces the first one: its speeds count the other way.
            for (train, sign) in [(first, meeting.signs[0]), (second, -meeting.signs[1])] {
                for vehicle in &train.vehicles {
                    momentum += sign * vehicle.speed * vehicle.moving_mass();
                    mass += vehicle.moving_mass();
                }
            }
            let common_speed = momentum / mass;
            for (id, sign) in [(first_id, meeting.signs[0]), (second_id, -meeting.signs[1])] {
                for vehicle in trains
                    .get_mut(&id)
                    .into_iter()
                    .flat_map(|t| &mut t.vehicles)
                {
                    vehicle.speed = sign * common_speed;
                }
            }
        } else if !meeting.is_from_the_side {
            let force = buffer_force(ends[0], ends[1], meeting.gap, -closing_speed);
            for (side, id) in pair.trains.into_iter().enumerate() {
                if let Some(train) = trains.get_mut(&id) {
                    let vehicle: &mut Vehicle = &mut train.vehicles[meeting.vehicles[side]];
                    vehicle.speed +=
                        meeting.signs[side] * force / vehicle.moving_mass() * STEP_SECONDS;
                }
            }
        }
    }
}

/// Adds the pairs with two ends close in the world, drops the others.
fn search(world: &mut World) {
    let World {
        track,
        trains,
        contacts,
        ..
    } = world;
    let places = |train: &Train| -> [DVec3; 2] {
        let last = &train.vehicles[train.vehicles.len() - 1];
        [
            train.vehicles[0].front_distance,
            last.front_distance - last.shape.length,
        ]
        .map(|distance| train.body_path().pose_at(track, distance).position)
    };
    let are_near = |first: &[DVec3; 2], second: &[DVec3; 2]| {
        first.iter().any(|end| {
            second
                .iter()
                .any(|other| end.distance_squared(*other) <= SEARCH_REACH * SEARCH_REACH)
        })
    };
    // Kept on the stack: this runs often, mostly without any pair.
    let mut all_places = [(TrainId(0), [DVec3::ZERO; 2]); 128];
    // shortcut: trains past the 128th touch nothing, raise it if a world ever holds more.
    let count = trains.len().min(all_places.len());
    for (slot, (&id, train)) in all_places.iter_mut().zip(trains.iter()) {
        *slot = (id, places(train));
    }
    let all_places = &all_places[..count];
    let place_of = |id: TrainId| {
        let index = all_places.binary_search_by_key(&id, |place| place.0);
        index.ok().map(|index| &all_places[index].1)
    };
    contacts.pairs.retain(|pair| {
        let [first, second] = pair.trains.map(place_of);
        first.zip(second).is_some_and(|(a, b)| are_near(a, b))
    });
    for (index, (first, first_places)) in all_places.iter().enumerate() {
        for (second, second_places) in &all_places[index + 1..] {
            let trains = [*first, *second];
            if are_near(first_places, second_places)
                && !contacts.pairs.iter().any(|pair| pair.trains == trains)
            {
                contacts.pairs.push(Pair {
                    trains,
                    is_touching: false,
                });
            }
        }
    }
}

/// The closest two ends of these trains along the track.
fn meeting(track: &Track, first: &Train, second: &Train) -> Option<Meeting> {
    let second_ends = ends(track, second);
    let mut closest: Option<Meeting> = None;
    for a in ends(track, first) {
        for b in &second_ends {
            let found = face_to_face(track, &a, b)
                .map(|gap| (gap, [a.sign, b.sign], false))
                .or_else(|| side_by_side(track, &a, b).map(|(gap, signs)| (gap, signs, true)));
            if let Some((gap, signs, is_from_the_side)) = found
                && closest.as_ref().is_none_or(|meeting| gap < meeting.gap)
            {
                closest = Some(Meeting {
                    gap,
                    signs,
                    vehicles: [a.vehicle, b.vehicle],
                    is_from_the_side,
                });
            }
        }
    }
    closest
}

fn ends(track: &Track, train: &Train) -> [End; 2] {
    let path: &Path = train.body_path();
    let last_index = train.vehicles.len() - 1;
    let last = &train.vehicles[last_index];
    let (run, travelled) = path.run_position(track, train.vehicles[0].front_distance);
    let front = End {
        run,
        travelled,
        sign: 1.0,
        vehicle: 0,
    };
    let (run, travelled) = path.run_position(track, last.front_distance - last.shape.length);
    let (run, travelled) = turned(track, run, travelled);
    let rear = End {
        run,
        travelled,
        sign: -1.0,
        vehicle: last_index,
    };
    [front, rear]
}

/// The same point, facing the other way.
fn turned(track: &Track, run: DirectedSegment, travelled: f64) -> (DirectedSegment, f64) {
    let turned_run = DirectedSegment {
        segment: run.segment,
        direction: run.direction.opposite(),
    };
    (turned_run, segment_length(track, run) - travelled)
}

fn segment_length(track: &Track, run: DirectedSegment) -> f64 {
    track
        .segment(run.segment)
        .map_or(0.0, |segment| segment.length())
}

/// Metres between two ends that look at each other on the same way. Negative when they overlap.
fn face_to_face(track: &Track, a: &End, b: &End) -> Option<f64> {
    let gap_between = |from, to| Path::way_between(track, from, to, SEARCH_REACH).map(|way| way.0);
    let ahead = gap_between((a.run, a.travelled), turned(track, b.run, b.travelled));
    // An overlap across a joint is only seen from behind the first end.
    ahead
        .or_else(|| {
            gap_between(turned(track, a.run, a.travelled), (b.run, b.travelled)).map(|gap| -gap)
        })
        .filter(|&gap| gap >= -LARGEST_OVERLAP)
}

/// Two ends close to the tip of the same switch, each on its own branch. The gap is what the
/// farther one has left before it fouls the other.
fn side_by_side(track: &Track, a: &End, b: &End) -> Option<(f64, [f64; 2])> {
    let branches = |end: &End| {
        let facing = branch_ahead(track, end.run, end.travelled);
        let (run, travelled) = turned(track, end.run, end.travelled);
        let behind = branch_ahead(track, run, travelled);
        [(facing, end.sign), (behind, -end.sign)]
    };
    let b_branches = branches(b);
    branches(a).into_iter().find_map(|(first, first_sign)| {
        let (tip, branch, distance) = first?;
        b_branches.iter().find_map(|&(second, second_sign)| {
            let (other_tip, other_branch, other_distance) = second?;
            (tip == other_tip && branch != other_branch).then(|| {
                let gap = distance.max(other_distance) - FOULING_DISTANCE;
                (gap, [first_sign, second_sign])
            })
        })
    })
}

/// The tip of a switch met by one of its branches just ahead, that branch, and the metres to it.
fn branch_ahead(
    track: &Track,
    mut run: DirectedSegment,
    travelled: f64,
) -> Option<(SegmentEnd, SegmentEnd, f64)> {
    let mut distance = segment_length(track, run) - travelled;
    while distance <= FOULING_DISTANCE + RELEASE_GAP {
        let exit = run.exit();
        let &[next] = track.connected_ends(exit) else {
            return None;
        };
        if track.connected_ends(next).len() > 1 {
            return Some((next, exit, distance));
        }
        run = DirectedSegment::entering_by(next);
        distance += segment_length(track, run);
    }
    None
}
