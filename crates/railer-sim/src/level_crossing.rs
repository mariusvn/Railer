//! Automatic half barriers. A crossing closes for every train that could be there too soon, computed
//! from where the trains are and how fast they go, and opens behind the last axle.

use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

use crate::format::track::SegmentId;
use crate::track::{Direction, SegmentGeometry, Track};
use crate::train::{Reverser, Train};
use crate::world::STEP_SECONDS;

/// Lights and bell alone.
const WARNING_SECONDS: f64 = 7.0;
/// For the arms to go down, or up.
const ARM_SECONDS: f64 = 7.0;
/// Between the arms down and the first train, at least.
const CLOSED_SECONDS: f64 = 10.0;
/// Metres per second squared, more than any train of the line: a crossing must also be closed in time
/// for a train that speeds up.
const LARGEST_ACCELERATION: f64 = 1.0;
/// Metres per second: 160 km/h. A train that already runs faster is taken as keeping its speed.
const LINE_SPEED: f64 = 160.0 / 3.6;
/// Metres per second. Below, the reverser tells where the train will go.
const STANDSTILL_SPEED: f64 = 0.05;
/// Between the road and the rails: more, and one goes over the other.
const LARGEST_HEIGHT_GAP: f64 = 2.0;
/// Metres of track taken as straight.
const PIECE_LENGTH: f64 = 5.0;

#[derive(Clone, Debug)]
pub struct LevelCrossing {
    /// Of the object that shows it.
    pub id: u32,
    /// In the middle of the road, in the world.
    pub position: DVec3,
    /// Where the road meets each track: distances along the segments.
    places: Vec<(SegmentId, f64)>,
    /// Since the lights are on, up to `WARNING_SECONDS`. Zero when they are off.
    warning_seconds: f64,
    /// From 0, arms up, to 1. One step earlier, then now.
    lowered_shares: [f64; 2],
    is_closed_for_train: bool,
}

/// The lights and arms of a crossing. The rest comes from the track.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(crate) struct SavedCrossing {
    pub(crate) id: u32,
    warning_seconds: f64,
    lowered_shares: [f64; 2],
    is_closed_for_train: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LevelCrossingState {
    Open,
    /// From the first light to the arms down.
    Closing,
    Closed,
    Opening,
}

impl LevelCrossing {
    /// `road` goes from one side of the tracks to the other, in the world.
    pub fn new(id: u32, track: &Track, road: [DVec3; 2]) -> Self {
        Self {
            id,
            position: (road[0] + road[1]) / 2.0,
            places: track
                .segments()
                .flat_map(|(segment_id, segment)| {
                    places_on_road(segment, road)
                        .into_iter()
                        .map(move |distance| (segment_id, distance))
                })
                .collect(),
            warning_seconds: 0.0,
            lowered_shares: [0.0; 2],
            is_closed_for_train: false,
        }
    }

    pub(crate) fn save(&self) -> SavedCrossing {
        SavedCrossing {
            id: self.id,
            warning_seconds: self.warning_seconds,
            lowered_shares: self.lowered_shares,
            is_closed_for_train: self.is_closed_for_train,
        }
    }

    /// `saved` is that of the crossing with this `id`.
    pub(crate) fn restore(&mut self, saved: &SavedCrossing) {
        self.warning_seconds = saved.warning_seconds;
        self.lowered_shares = saved.lowered_shares;
        self.is_closed_for_train = saved.is_closed_for_train;
    }

    pub fn segments(&self) -> impl Iterator<Item = SegmentId> {
        self.places.iter().map(|(segment, _)| *segment)
    }

    pub fn state(&self) -> LevelCrossingState {
        let [_, lowered_share] = self.lowered_shares;
        if self.is_closed_for_train {
            if lowered_share >= 1.0 {
                LevelCrossingState::Closed
            } else {
                LevelCrossingState::Closing
            }
        } else if lowered_share > 0.0 {
            LevelCrossingState::Opening
        } else {
            LevelCrossingState::Open
        }
    }

    /// Until the arms are up again.
    pub fn are_lights_on(&self) -> bool {
        self.warning_seconds > 0.0
    }

    /// Until the arms are down.
    pub fn is_bell_ringing(&self) -> bool {
        self.state() == LevelCrossingState::Closing
    }

    /// Of the arms, from 0 when they are up to 1. `progress` goes from the last step but one, at 0, to
    /// the last one.
    pub fn lowered_share(&self, progress: f64) -> f64 {
        let [previous, now] = self.lowered_shares;
        previous + (now - previous) * progress
    }

    pub(crate) fn step<'a>(&mut self, track: &Track, trains: impl IntoIterator<Item = &'a Train>) {
        self.is_closed_for_train = trains
            .into_iter()
            .any(|train| self.has_to_close_for(track, train));
        let [_, lowered_share] = self.lowered_shares;
        let arm_step = STEP_SECONDS / ARM_SECONDS;
        let next_share = if !self.is_closed_for_train {
            (lowered_share - arm_step).max(0.0)
        } else if self.warning_seconds < WARNING_SECONDS {
            self.warning_seconds += STEP_SECONDS;
            lowered_share
        } else {
            (lowered_share + arm_step).min(1.0)
        };
        if !self.is_closed_for_train && next_share == 0.0 {
            self.warning_seconds = 0.0;
        }
        self.lowered_shares = [lowered_share, next_share];
    }

    fn has_to_close_for(&self, track: &Track, train: &Train) -> bool {
        let speed = train.speed();
        let is_moving = speed.abs() > STANDSTILL_SPEED;
        // Without a driver, only the track under the train counts.
        let reverser = train.leading_vehicle().systems.reverser();
        let goes_forward = train.has_driver()
            && if is_moving {
                speed > 0.0
            } else {
                reverser == Reverser::Forward
            };
        let goes_back = train.has_driver()
            && if is_moving {
                speed < 0.0
            } else {
                reverser == Reverser::Reverse
            };
        let reach = farthest_reach(
            speed.abs(),
            WARNING_SECONDS + ARM_SECONDS + CLOSED_SECONDS + STEP_SECONDS,
        );
        // Buffers in front, last axle behind.
        let [first_axle, last_axle] = train.axle_ends();
        let first_distance = if goes_back {
            train.rear_distance() - reach
        } else {
            last_axle
        };
        let last_distance = if goes_forward {
            train.front_distance() + reach
        } else {
            first_axle
        };
        train
            .travel_path()
            .segments_between(first_distance, last_distance)
            .any(|(step, start_distance)| {
                self.places
                    .iter()
                    .filter(|(segment, _)| *segment == step.segment)
                    .any(|(segment, distance)| {
                        let from_entrance = match step.direction {
                            Direction::Forward => *distance,
                            Direction::Backward => {
                                track.segment(*segment).map_or(0.0, SegmentGeometry::length)
                                    - distance
                            }
                        };
                        (first_distance..=last_distance).contains(&(start_distance + from_entrance))
                    })
            })
    }
}

/// Metres that a train can run in this time, at most.
fn farthest_reach(speed: f64, seconds: f64) -> f64 {
    let top_speed = speed.max(LINE_SPEED);
    let gaining_seconds = ((top_speed - speed) / LARGEST_ACCELERATION).min(seconds);
    let reached_speed = speed + LARGEST_ACCELERATION * gaining_seconds;
    (speed + reached_speed) / 2.0 * gaining_seconds + reached_speed * (seconds - gaining_seconds)
}

/// Distances along a segment.
fn places_on_road(segment: &SegmentGeometry, road: [DVec3; 2]) -> Vec<f64> {
    let from_above = |position: DVec3| DVec2::new(position.x, position.z);
    let [road_start, road_end] = road.map(from_above);
    let along_road = road_end - road_start;
    let road_middle = (road_start + road_end) / 2.0;
    let piece_count = (segment.length() / PIECE_LENGTH).ceil().max(1.0) as usize;
    let length = segment.length() / piece_count as f64;
    let mut places = Vec::new();
    let mut start = segment.pose_at(0.0).position;
    let mut piece = 0;
    while piece < piece_count {
        // The track cannot reach the road in less than the distance between them.
        let gap = from_above(start).distance(road_middle) - along_road.length() / 2.0;
        let skipped_count = (gap / length) as usize;
        if skipped_count > 1 {
            piece += skipped_count;
            start = segment.pose_at(piece as f64 * length).position;
            continue;
        }
        let end = segment.pose_at((piece + 1) as f64 * length).position;
        let along_track = from_above(end - start);
        let to_road = road_start - from_above(start);
        let turn = along_track.perp_dot(along_road);
        let on_track = to_road.perp_dot(along_road) / turn;
        let on_road = to_road.perp_dot(along_track) / turn;
        // Parallel lines give infinite shares, or none at all.
        if (0.0..1.0).contains(&on_track) && (0.0..=1.0).contains(&on_road) {
            let rail_height = start.lerp(end, on_track).y;
            let road_height = road[0].lerp(road[1], on_road).y;
            if (rail_height - road_height).abs() < LARGEST_HEIGHT_GAP {
                places.push((piece as f64 + on_track) * length);
            }
        }
        start = end;
        piece += 1;
    }
    places
}
