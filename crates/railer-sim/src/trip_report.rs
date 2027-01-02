//! What happened during a trip, measured while it goes on, and its mark.

use std::cmp::Reverse;

use railer_train::names::pipes::RELEASED_PIPE_BAR;
use railer_train::names::values;
use serde::{Deserialize, Serialize};

use crate::format::signalling::StopRule;
use crate::format::track::Side;
use crate::timetable::{RunningSettings, plan};
use crate::track::Track;
use crate::traffic::StopTime;
use crate::train::moving_parts::{read_places, write_places};
use crate::train::{DoorState, SafetyStop, Train, TrainId};
use crate::trip::Trip;
use crate::world::{Event, STANDSTILL_SPEED, STEP_SECONDS, World};

/// Metres per second, above which meeting the buffers of another train is a shock.
const SHOCK_SPEED: f64 = 1.5;
/// Above the limit of the line, in km/h.
const SPEED_TOLERANCE: f64 = 3.0;
/// Seconds after a stand during which a signal that asks to stop, then go on sight, may be passed.
const ON_SIGHT_SECONDS: f64 = 60.0;
/// In m/s², averaged over a second.
const HARD_DECELERATION: f64 = 1.1;
/// In m/s³.
const JOLT_JERK: f64 = 1.5;
const SECONDS_BETWEEN_JOLTS: f64 = 5.0;
/// Seconds after a stand without any jolt counted.
const JOLT_QUIET_SECONDS: f64 = 1.0;
const STEPS_PER_HALF_SECOND: usize = 50;
const SPEED_HISTORY: usize = 2 * STEPS_PER_HALF_SECOND + 1;
/// km/h: switches this slow or slower forbid the electric brake alone (RC A-B 2d n°1).
const SLOW_SWITCH_LIMIT: f64 = 30.0;
/// Newtons.
const LARGEST_ELECTRIC_BRAKE_ON_SWITCHES: f64 = 20_000.0;
/// Below the released pressure by more than this, the air brake is applied.
const AIR_BRAKE_APPLIED_DROP_BAR: f64 = 0.1;
/// Metres on each side of the point of a switch that it covers. Estimated.
const SWITCH_REACH: f64 = 30.0;
/// Metres to run before switches count as another place. Estimated.
const SAME_PLACE_METRES: f64 = 300.0;

/// What takes points away from the 100 of a trip.
mod weights {
    /// Points per whole minute, early or late.
    pub const PER_MINUTE_OFF_TIME: u32 = 2;
    /// Metres from the stop board that cost nothing.
    pub const FREE_STOP_METRES: f64 = 5.0;
    /// Points per whole metre further.
    pub const PER_STOP_METRE: u32 = 1;
    /// Points per stop never reached, or whose doors never opened.
    pub const MISSED_STOP: u32 = 20;
    /// Points per stop where the doors of the wrong side opened.
    pub const WRONG_DOORS: u32 = 15;
    /// Points per whole ten seconds above the limit.
    pub const PER_TEN_SECONDS_ABOVE_LIMIT: u32 = 2;
    /// Points per closed signal passed.
    pub const CLOSED_SIGNAL: u32 = 30;
    /// Points per emergency braking.
    pub const EMERGENCY_BRAKING: u32 = 10;
    /// Points per hard braking.
    pub const HARD_BRAKING: u32 = 3;
    /// Points per jolt.
    pub const JOLT: u32 = 1;
    /// Points per shock against another train.
    pub const SHOCK: u32 = 5;
    /// Points per place where the electric brake alone was used on slow switches.
    pub const ELECTRIC_BRAKE_ON_SWITCHES: u32 = 5;
}

/// What happened during one trip, kept once it is over.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TripReport {
    /// Empty when the train did not start at a platform.
    pub origin: String,
    pub destination: String,
    /// Seconds of the clock, when the train first moved.
    pub departure_seconds: f64,
    pub end_seconds: f64,
    pub metres_run: f64,
    pub stops: Vec<StopReport>,
    pub seconds_above_limit: f64,
    pub largest_excess_kilometres_per_hour: f64,
    pub emergency_brakings: Vec<EmergencyBraking>,
    pub closed_signals_passed: u32,
    pub hard_brakings: u32,
    pub jolts: u32,
    pub shocks: u32,
    pub electric_brakings_on_switches: u32,
    pub energy_used_kilowatt_hours: f64,
    pub energy_returned_kilowatt_hours: f64,
    pub is_given_up: bool,
}

impl TripReport {
    /// Of a trip on which nothing happened.
    pub(crate) fn empty(clock_seconds: f64) -> Self {
        Self {
            origin: String::new(),
            destination: String::new(),
            departure_seconds: clock_seconds,
            end_seconds: clock_seconds,
            metres_run: 0.0,
            stops: Vec::new(),
            seconds_above_limit: 0.0,
            largest_excess_kilometres_per_hour: 0.0,
            emergency_brakings: Vec::new(),
            closed_signals_passed: 0,
            hard_brakings: 0,
            jolts: 0,
            shocks: 0,
            electric_brakings_on_switches: 0,
            energy_used_kilowatt_hours: 0.0,
            energy_returned_kilowatt_hours: 0.0,
            is_given_up: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StopReport {
    pub station: String,
    pub track: String,
    /// Seconds of the clock, like the other times. Missing when none was planned.
    pub planned_arrival_seconds: Option<f64>,
    /// Missing when the stop was never reached.
    pub arrival_seconds: Option<f64>,
    pub planned_departure_seconds: Option<f64>,
    pub departure_seconds: Option<f64>,
    /// Metres left to the stop board when the doors opened. Negative past it.
    pub distance_to_end: f64,
    pub is_whole_train_at_platform: bool,
    pub doors: DoorsReport,
}

/// Neither when the doors never opened.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct DoorsReport {
    pub is_right_side_opened: bool,
    pub is_wrong_side_opened: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct EmergencyBraking {
    pub cause: EmergencyCause,
    pub kilometres_per_hour: f64,
}

/// `SafetyStop`, in a form that can be saved.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum EmergencyCause {
    NotAcknowledged,
    ClosedSignalPassed,
    TooFast,
    BrakingTooWeak,
    Vigilance,
    PowerLost,
    EmergencyButton,
}

impl From<SafetyStop> for EmergencyCause {
    fn from(cause: SafetyStop) -> Self {
        match cause {
            SafetyStop::NotAcknowledged => Self::NotAcknowledged,
            SafetyStop::ClosedSignalPassed => Self::ClosedSignalPassed,
            SafetyStop::TooFast => Self::TooFast,
            SafetyStop::BrakingTooWeak => Self::BrakingTooWeak,
            SafetyStop::Vigilance => Self::Vigilance,
            SafetyStop::PowerLost => Self::PowerLost,
            SafetyStop::EmergencyButton => Self::EmergencyButton,
        }
    }
}

/// Follows a train while its trip goes on.
#[derive(Deserialize, Serialize)]
pub struct TripWatch {
    id: TrainId,
    report: TripReport,
    /// In `Trip::stops`: that of the first of the report.
    first_stop_index: usize,
    /// Of the report, those served before the trip that is watched.
    stops_before: usize,
    /// In the report: the stop the train stands at.
    standing_at: Option<usize>,
    has_moved: bool,
    last_stand_seconds: f64,
    is_stopped_by_safety_systems: bool,
    smoothness: Smoothness,
    /// `metres_run` when the electric brake was last used on slow switches.
    last_switch_braking_metres: Option<f64>,
}

/// Hard brakings and jolts, as those on board feel them.
#[derive(Deserialize, Serialize)]
pub(crate) struct Smoothness {
    /// Speeds of the last second, without their sign, in a circle.
    #[serde(serialize_with = "write_places", deserialize_with = "read_places")]
    speeds: [f64; SPEED_HISTORY],
    step_count: usize,
    last_jolt_seconds: f64,
    is_braking_hard: bool,
}

impl Default for Smoothness {
    fn default() -> Self {
        Self {
            speeds: [0.0; SPEED_HISTORY],
            step_count: 0,
            last_jolt_seconds: f64::NEG_INFINITY,
            is_braking_hard: false,
        }
    }
}

impl Smoothness {
    /// Once a step. Whether a hard braking starts, and whether there is a jolt.
    pub(crate) fn follow(
        &mut self,
        speed: f64,
        clock_seconds: f64,
        last_stand_seconds: f64,
    ) -> (bool, bool) {
        self.speeds[self.step_count % SPEED_HISTORY] = speed;
        self.step_count += 1;
        if self.step_count < SPEED_HISTORY {
            return (false, false);
        }
        let ago = |steps: usize| self.speeds[(self.step_count - 1 - steps) % SPEED_HISTORY];
        let (before, halfway) = (ago(2 * STEPS_PER_HALF_SECOND), ago(STEPS_PER_HALF_SECOND));
        let half_second = STEPS_PER_HALF_SECOND as f64 * STEP_SECONDS;

        let is_braking_hard = (before - speed) / (2.0 * half_second) > HARD_DECELERATION;
        let is_hard_braking_starting = is_braking_hard && !self.is_braking_hard;
        self.is_braking_hard = is_braking_hard;

        // Between the mean accelerations of the two halves of the last second.
        let jerk = (speed - 2.0 * halfway + before) / (half_second * half_second);
        let is_jolt = jerk.abs() > JOLT_JERK
            && clock_seconds - last_stand_seconds > JOLT_QUIET_SECONDS
            && clock_seconds - self.last_jolt_seconds >= SECONDS_BETWEEN_JOLTS;
        if is_jolt {
            self.last_jolt_seconds = clock_seconds;
        }
        (is_hard_braking_starting, is_jolt)
    }
}

impl TripWatch {
    /// `times` are those of the dispatcher when there are some, or of `timetable.rs` otherwise, in
    /// seconds of the clock.
    pub fn new(world: &World, id: TrainId, times: Vec<StopTime>) -> Option<Self> {
        let train = world.trains.get(&id)?;
        let trip = world.trips.get(&id)?;
        let ahead = trip.stops_ahead(train.front_distance());
        let first_stop_index = trip.stops.len() - ahead.len();
        let station_and_track = |platform| {
            let platform = world.track.platform(platform)?;
            Some((platform.station.clone(), platform.track.clone()))
        };
        let stops: Vec<StopReport> = ahead
            .iter()
            .map(|stop| {
                let (station, track) = station_and_track(stop.platform).unwrap_or_default();
                let time = times.iter().find(|time| time.platform == stop.platform);
                StopReport {
                    station,
                    track,
                    planned_arrival_seconds: time
                        .map(|time| time.arrival_seconds)
                        .filter(|seconds| seconds.is_finite()),
                    arrival_seconds: None,
                    planned_departure_seconds: time.and_then(|time| time.departure_seconds),
                    departure_seconds: None,
                    distance_to_end: 0.0,
                    is_whole_train_at_platform: false,
                    doors: DoorsReport::default(),
                }
            })
            .collect();
        let origin = first_stop_index
            .checked_sub(1)
            .and_then(|index| station_and_track(trip.stops[index].platform))
            .map(|(station, _)| station)
            .unwrap_or_default();
        // A shunting trip has no stops.
        if stops.is_empty() && trip.shunting.is_none() {
            return None;
        }
        let report = TripReport {
            origin,
            destination: stops
                .last()
                .map(|stop| stop.station.clone())
                .unwrap_or_default(),
            stops,
            ..TripReport::empty(world.clock_seconds())
        };
        Some(Self {
            id,
            report,
            first_stop_index,
            stops_before: 0,
            standing_at: None,
            has_moved: false,
            last_stand_seconds: f64::NEG_INFINITY,
            is_stopped_by_safety_systems: train.safety_stop().is_some(),
            smoothness: Smoothness::default(),
            last_switch_braking_metres: None,
        })
    }

    /// Keeps the same report on a new trip, which goes to the stops after the last one served.
    pub(crate) fn resume(&mut self, world: &World) {
        let Some(trip) = world.trips.get(&self.id) else {
            return;
        };
        let served = self
            .report
            .stops
            .iter()
            .rposition(|stop| stop.arrival_seconds.is_some());
        self.stops_before = served.map_or(0, |index| index + 1);
        let next = self.report.stops.get(self.stops_before);
        let first = trip.stops.iter().position(|stop| {
            let platform = world.track.platform(stop.platform);
            platform
                .zip(next)
                .is_some_and(|(platform, next)| platform.station == next.station)
        });
        self.first_stop_index = first.unwrap_or(trip.stops.len());
        self.standing_at = None;
    }

    /// The planned times of the trip a train has now: `Traffic::timetables` when the line has a
    /// dispatcher, else worked out from `timetable::plan`.
    pub fn times_of(
        world: &World,
        id: TrainId,
        maximum_speed_kilometres_per_hour: f64,
    ) -> Vec<StopTime> {
        if let Some(times) = world.traffic.timetables.get(&id) {
            return times.clone();
        }
        let (Some(train), Some(trip)) = (world.trains.get(&id), world.trips.get(&id)) else {
            return Vec::new();
        };
        let settings = RunningSettings {
            maximum_speed_kilometres_per_hour,
            train_length: train.length(),
        };
        let clock_seconds = world.clock_seconds();
        let stops: Vec<_> = plan(trip, train.front_distance(), &settings)
            .into_iter()
            .filter(|time| time.is_stop)
            .collect();
        let count = stops.len();
        stops
            .into_iter()
            .enumerate()
            .map(|(index, time)| StopTime {
                platform: time.platform,
                arrival_seconds: clock_seconds + time.arrival_seconds,
                departure_seconds: (index + 1 < count)
                    .then_some(clock_seconds + time.departure_seconds),
            })
            .collect()
    }

    /// After each step of the world. Returns the report once the train stands at its last platform
    /// with its doors open.
    pub fn follow(&mut self, world: &World) -> Option<TripReport> {
        let train = world.trains.get(&self.id)?;
        let trip = world.trips.get(&self.id)?;
        let clock_seconds = world.clock_seconds();
        let speed = train.speed().abs();
        let is_standing = speed < STANDSTILL_SPEED;
        self.report.metres_run += speed * STEP_SECONDS;
        if is_standing {
            self.last_stand_seconds = clock_seconds;
        } else if !self.has_moved {
            self.has_moved = true;
            self.report.departure_seconds = clock_seconds;
        }

        if let Some(limit) = trip.speed_limit(train.rear_distance(), train.front_distance()) {
            let excess = speed * 3.6 - limit;
            if excess > SPEED_TOLERANCE {
                self.report.seconds_above_limit += STEP_SECONDS;
                let largest = &mut self.report.largest_excess_kilometres_per_hour;
                *largest = largest.max(excess);
            }
        }

        let cause = train.safety_stop();
        if let Some(cause) = cause
            && !self.is_stopped_by_safety_systems
        {
            self.report.emergency_brakings.push(EmergencyBraking {
                cause: cause.into(),
                kilometres_per_hour: speed * 3.6,
            });
        }
        self.is_stopped_by_safety_systems = cause.is_some();

        for event in &world.events {
            if let Event::BuffersMet { train, speed, .. } = *event
                && train == self.id
                && speed > SHOCK_SPEED
            {
                self.report.shocks += 1;
            }
            if let Event::SignalPassed { train, aspect, .. } = *event
                && train == self.id
            {
                let is_forbidden = match world.signalling.aspect_at(aspect).stop {
                    None => false,
                    Some(StopRule::ThenOnSight) => {
                        clock_seconds - self.last_stand_seconds > ON_SIGHT_SECONDS
                    }
                    Some(_) => true,
                };
                self.report.closed_signals_passed += u32::from(is_forbidden);
            }
        }

        let (is_hard_braking, is_jolt) =
            self.smoothness
                .follow(speed, clock_seconds, self.last_stand_seconds);
        self.report.hard_brakings += u32::from(is_hard_braking);
        self.report.jolts += u32::from(is_jolt);
        self.follow_energy(train, world.line_voltage_volts);
        if !is_standing && is_braking_electrically_on_slow_switches(train, trip, &world.track) {
            let metres_run = self.report.metres_run;
            if self
                .last_switch_braking_metres
                .is_none_or(|last| metres_run - last > SAME_PLACE_METRES)
            {
                self.report.electric_brakings_on_switches += 1;
            }
            self.last_switch_braking_metres = Some(metres_run);
        }

        if !is_standing {
            if let Some(index) = self.standing_at.take() {
                self.report.stops[index].departure_seconds = Some(clock_seconds);
            }
        } else if let Some(assessment) =
            trip.assess_stop(train.rear_distance(), train.front_distance())
            && let Some(index) = assessment
                .stop_index
                .checked_sub(self.first_stop_index)
                .map(|ahead| ahead + self.stops_before)
            && let Some(stop) = self.report.stops.get_mut(index)
        {
            self.standing_at = Some(index);
            stop.arrival_seconds.get_or_insert(clock_seconds);
            // Once the doors have opened, moving along the platform no longer counts.
            if !stop.doors.is_right_side_opened {
                stop.distance_to_end = assessment.distance_to_end;
                stop.is_whole_train_at_platform = assessment.is_whole_train_at_platform;
            }
            let side = trip.stops[assessment.stop_index].side;
            let other_side = match side {
                Side::Left => Side::Right,
                Side::Right => Side::Left,
            };
            let is_open = |side| {
                train
                    .door_state(side)
                    .is_some_and(|state| state != DoorState::Closed)
            };
            // A train without doors has nothing to open.
            let doors = train.door_state(side);
            stop.doors.is_right_side_opened |= doors.is_none() || is_open(side);
            stop.doors.is_wrong_side_opened |= is_open(other_side);
            let is_last = index + 1 == self.report.stops.len();
            if is_last && matches!(doors, None | Some(DoorState::Open)) {
                self.report.end_seconds = clock_seconds;
                return Some(self.report.clone());
            }
        }
        None
    }

    pub(crate) fn report(&self) -> &TripReport {
        &self.report
    }

    pub(crate) fn has_moved(&self) -> bool {
        self.has_moved
    }

    /// The player left it: what was measured until now.
    pub fn give_up(mut self, world: &World) -> TripReport {
        self.report.end_seconds = world.clock_seconds();
        self.report.is_given_up = true;
        self.report
    }

    fn follow_energy(&mut self, train: &Train, line_voltage_volts: f64) {
        let amperes: f64 = train
            .vehicles
            .iter()
            .map(|vehicle| vehicle.systems.output().line_current_amperes)
            .sum();
        let kilowatt_hours = amperes * line_voltage_volts * STEP_SECONDS / 3.6e6;
        if kilowatt_hours >= 0.0 {
            self.report.energy_used_kilowatt_hours += kilowatt_hours;
        } else {
            self.report.energy_returned_kilowatt_hours -= kilowatt_hours;
        }
    }
}

/// Of a locomotive-hauled train whose front is on switches, with the air brake released.
// shortcut: the track gives no speed to a switch, so the limit of the line at the front stands for
// it, and nothing is counted where it has none. To improve once switches have their own speed.
fn is_braking_electrically_on_slow_switches(train: &Train, trip: &Trip, track: &Track) -> bool {
    let electric_brake_newtons: f64 = train
        .vehicles
        .iter()
        .filter_map(|vehicle| vehicle.number(values::ELECTRIC_BRAKE_EFFORT_NEWTONS))
        .sum();
    let front = train.front_distance();
    electric_brake_newtons > LARGEST_ELECTRIC_BRAKE_ON_SWITCHES
        && train.leading_vehicle().brake_pipe_bar()
            >= RELEASED_PIPE_BAR - AIR_BRAKE_APPLIED_DROP_BAR
        && train
            .vehicles
            .iter()
            .any(|vehicle| !vehicle.systems.declaration().is_powered)
        && trip
            .speed_limit(front, front)
            .is_some_and(|limit| limit <= SLOW_SWITCH_LIMIT)
        && train
            .travel_path()
            .nodes_between(front - SWITCH_REACH, front + SWITCH_REACH)
            .any(|node| track.node(node).is_some_and(|place| place.is_switch))
}

/// Out of 100, with what took points away, the most first.
#[derive(Clone, Debug)]
pub struct Mark {
    pub points: u32,
    pub losses: Vec<Loss>,
}

#[derive(Clone, Debug)]
pub struct Loss {
    pub reason: String,
    pub points: u32,
}

pub fn mark(report: &TripReport) -> Mark {
    let mut losses = Vec::new();
    let mut lose = |points: u32, reason: String| {
        if points > 0 {
            losses.push(Loss { reason, points });
        }
    };
    let plural = |count: u32, noun: &str| {
        let ending = if count == 1 { "" } else { "s" };
        format!("{count} {noun}{ending}")
    };
    for stop in &report.stops {
        let station = &stop.station;
        let Some(arrival) = stop.arrival_seconds else {
            lose(weights::MISSED_STOP, format!("Stop missed at {station}"));
            continue;
        };
        if let Some(planned) = stop.planned_arrival_seconds {
            let minutes = ((arrival - planned).abs() / 60.0) as u32;
            let direction = if arrival > planned { "late" } else { "early" };
            lose(
                minutes * weights::PER_MINUTE_OFF_TIME,
                format!("{} {direction} at {station}", plural(minutes, "minute")),
            );
        }
        let metres = stop.distance_to_end.abs();
        lose(
            (metres - weights::FREE_STOP_METRES).max(0.0) as u32 * weights::PER_STOP_METRE,
            format!("{metres:.0} m from the stop board at {station}"),
        );
        if stop.doors.is_wrong_side_opened {
            lose(
                weights::WRONG_DOORS,
                format!("Wrong doors opened at {station}"),
            );
        } else if !stop.doors.is_right_side_opened {
            lose(
                weights::MISSED_STOP,
                format!("Doors never opened at {station}"),
            );
        }
    }
    let seconds = report.seconds_above_limit;
    lose(
        (seconds / 10.0) as u32 * weights::PER_TEN_SECONDS_ABOVE_LIMIT,
        format!("{seconds:.0} seconds above the speed limit"),
    );
    let signals = report.closed_signals_passed;
    lose(
        signals * weights::CLOSED_SIGNAL,
        format!("{} passed", plural(signals, "closed signal")),
    );
    for (count, weight, noun) in [
        (
            report.emergency_brakings.len() as u32,
            weights::EMERGENCY_BRAKING,
            "emergency braking",
        ),
        (report.hard_brakings, weights::HARD_BRAKING, "hard braking"),
        (report.jolts, weights::JOLT, "jolt"),
        (report.shocks, weights::SHOCK, "shock"),
    ] {
        lose(count * weight, plural(count, noun));
    }
    let brakings = report.electric_brakings_on_switches;
    lose(
        brakings * weights::ELECTRIC_BRAKE_ON_SWITCHES,
        format!(
            "{} alone on slow switches",
            plural(brakings, "electric braking")
        ),
    );
    losses.sort_by_key(|loss| Reverse(loss.points));
    let lost: u32 = losses.iter().map(|loss| loss.points).sum();
    Mark {
        points: 100u32.saturating_sub(lost),
        losses,
    }
}
