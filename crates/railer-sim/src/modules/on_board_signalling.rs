//! Gives a train what it reads on the track, when it passes a signal or a sign and never before. The
//! equipment of the leading vehicle does the rest.

use crate::equipment::{NextSignalBalises, SignalBalises, SpeedZone, TracksideMessage};
use crate::format::signalling::Aspect;
use crate::format::track::SignKind;
use crate::signals::Signalling;
use crate::track::{Path, PathSection, Track};
use crate::train::Train;
use crate::world::{Event, World};

/// Metres between a sign and the change of limit it goes with, at most.
const SIGN_TOLERANCE: f64 = 100.0;
/// Metres before a place whose slope its balises give.
const SLOPE_LENGTH: f64 = 1500.0;
/// Kilometres per hour, up to a signal that may be closed. The lower one is for a signal with a
/// switch at less than `SHORT_OVERLAP` metres behind it.
const APPROACH_SPEED: f64 = 30.0;
const SHORT_OVERLAP_APPROACH_SPEED: f64 = 10.0;
const SHORT_OVERLAP: f64 = 100.0;

pub fn step(world: &mut World) {
    let World {
        track,
        trains,
        signalling,
        events,
        ..
    } = world;
    for event in events.iter() {
        match *event {
            Event::SignalPassed { train, aspect, .. } => {
                let Some(train) = trains.get_mut(&train) else {
                    continue;
                };
                let aspect = signalling.aspect_at(aspect);
                let balises = signal_balises(track, signalling, train, aspect);
                send(
                    train,
                    &TracksideMessage::Crocodile {
                        is_signal_closed: aspect.is_repeated,
                    },
                );
                send(train, &TracksideMessage::SignalBalises(balises));
            }
            Event::SignPassed { train, sign } => {
                let (Some(train), Some(sign)) = (
                    trains.get_mut(&train),
                    track.signs().iter().find(|known| known.id == sign),
                ) else {
                    continue;
                };
                if matches!(sign.kind, SignKind::SpeedAnnounced(_)) {
                    send(
                        train,
                        &TracksideMessage::Crocodile {
                            is_signal_closed: true,
                        },
                    );
                }
                if let Some(zone) = zone_of_sign(track, train, &sign.kind) {
                    send(train, &TracksideMessage::SpeedBalises(zone));
                }
            }
            _ => {}
        }
    }
}

fn send(train: &mut Train, message: &TracksideMessage) {
    for equipment in &mut train.vehicles[0].equipment {
        equipment.receive(message);
    }
}

fn signal_balises(
    track: &Track,
    signalling: &Signalling,
    train: &Train,
    aspect: &Aspect,
) -> SignalBalises {
    let (path, front) = (&train.path, train.front_distance());
    let next_distance = signalling
        .next_signal(path, front)
        .map(|(_, distance)| distance);
    let block_end = next_distance.map_or(path.length(), |distance| front + distance);
    SignalBalises {
        stop: aspect.stop,
        speed_zone: aspect.speed.map(|speed| {
            let kilometres_per_hour = f64::from(speed);
            SpeedZone {
                kilometres_per_hour,
                start_distance: 0.0,
                end_distance: end_of_slow_way(track, path, kilometres_per_hour, front, block_end)
                    - front,
                rise_per_metre: 0.0,
            }
        }),
        next: next_distance.map(|distance| NextSignalBalises {
            distance,
            rise_per_metre: rise_before(track, path, front, block_end),
            kilometres_per_hour: aspect.speed_at_next.map(f64::from),
            approach_kilometres_per_hour: aspect.next_may_be_closed.then(|| {
                let overlap_end = block_end + SHORT_OVERLAP;
                if switches_between(track, path, block_end, overlap_end)
                    .next()
                    .is_some()
                {
                    SHORT_OVERLAP_APPROACH_SPEED
                } else {
                    APPROACH_SPEED
                }
            }),
        }),
    }
}

/// The last switch of a block, or the last place where the line itself asks for this speed.
fn end_of_slow_way(
    track: &Track,
    path: &Path,
    kilometres_per_hour: f64,
    from_distance: f64,
    to_distance: f64,
) -> f64 {
    let slow_ends = path
        .speed_limits(track)
        .into_iter()
        .filter(|section| {
            section.start_distance < to_distance
                && section.end_distance > from_distance
                && is_at_most(section, kilometres_per_hour)
        })
        .map(|section| section.end_distance.min(to_distance));
    switches_between(track, path, from_distance, to_distance)
        .chain(slow_ends)
        .fold(from_distance, f64::max)
}

fn switches_between(
    track: &Track,
    path: &Path,
    from_distance: f64,
    to_distance: f64,
) -> impl Iterator<Item = f64> {
    path.segments_between(from_distance, to_distance)
        .map(|(_, entrance_distance)| entrance_distance)
        .filter(move |&entrance_distance| {
            entrance_distance > from_distance
                && path
                    .nodes_between(entrance_distance - 0.001, entrance_distance)
                    .any(|node| track.node(node).is_some_and(|place| place.is_switch))
        })
}

fn is_at_most(section: &PathSection<Option<f64>>, kilometres_per_hour: f64) -> bool {
    section
        .value
        .is_some_and(|limit| limit <= kilometres_per_hour)
}

/// Where a speed sign says that its speed holds. The place comes from the limits of the line, and so
/// does the speed of a sign that only marks a start or an end.
fn zone_of_sign(track: &Track, train: &Train, sign: &SignKind) -> Option<SpeedZone> {
    let front = train.front_distance();
    let sections = train.path.speed_limits(track);
    let nearby_limits = sections
        .iter()
        .filter(|section| {
            section.start_distance < front + SIGN_TOLERANCE
                && section.end_distance > front - SIGN_TOLERANCE
        })
        .filter_map(|section| section.value);
    let kilometres_per_hour = match sign {
        SignKind::SpeedAnnounced(speed) | SignKind::SpeedStarts(speed) => f64::from(*speed),
        SignKind::ZoneStarts => nearby_limits.min_by(f64::total_cmp)?,
        SignKind::ZoneEnds => nearby_limits.max_by(f64::total_cmp)?,
        SignKind::StopBoard | SignKind::Plate(_) => return None,
    };
    let mut slow_sections = sections
        .iter()
        .skip_while(|section| {
            section.end_distance <= front || !is_at_most(section, kilometres_per_hour)
        })
        .take_while(|section| is_at_most(section, kilometres_per_hour));
    let first = slow_sections.next()?;
    let last = slow_sections.last().unwrap_or(first);
    Some(SpeedZone {
        kilometres_per_hour,
        start_distance: first.start_distance - front,
        end_distance: last.end_distance - front,
        rise_per_metre: rise_before(track, &train.path, front, first.start_distance),
    })
}

/// Rise per metre, on average, before a place ahead.
fn rise_before(track: &Track, path: &Path, from_distance: f64, to_distance: f64) -> f64 {
    let start_distance = from_distance.max(to_distance - SLOPE_LENGTH);
    let length = to_distance - start_distance;
    if length < 1.0 {
        return 0.0;
    }
    let height = |distance| path.pose_at(track, distance).position.y;
    (height(to_distance) - height(start_distance)) / length
}
