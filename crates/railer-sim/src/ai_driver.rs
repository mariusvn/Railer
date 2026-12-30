//! The driver of an AI train: it moves the controls of a player, to follow the limits, the signals
//! and the stops of its trip.

use railer_train::names::controls;
use railer_train::names::pipes::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use serde::{Deserialize, Serialize};

use crate::format::track::{Side, SignalId};
use crate::signals::Signalling;
use crate::timetable::{BRAKING, DWELL_SECONDS};
use crate::track::Path;
use crate::train::{BrakeHandle, Reverser, Train, TrainId};
use crate::trip::Trip;
use crate::world::STANDSTILL_SPEED;

const DECISION_STEPS: u32 = 10;
/// Kilometres per hour kept under each limit.
const SPEED_MARGIN: f64 = 1.5;
/// Metres before the end of a stop where the front aims.
const STOP_AIM: f64 = 3.0;
/// Metres before the end of a stop within which a train at a stand has arrived.
const STOP_REACH: f64 = 5.0;
/// Metres per second, from which a train at its stop just brakes, rather than creep to the end.
const FINAL_SPEED: f64 = 0.8;
/// Metres before a closed signal where the front aims.
const SIGNAL_AIM: f64 = 4.0;
/// Metres past the braking distance within which signals are read.
const SIGNAL_SIGHT: f64 = 500.0;
/// Metres within which a closed signal keeps a train at its platform.
const DEPARTURE_SIGHT: f64 = 300.0;
/// Seconds by which braking curves are read early, as the brakes are slow to answer.
const BRAKE_LEAD_SECONDS: f64 = 3.0;
/// Metres per second.
const WALKING_SPEED: f64 = 1.5;
/// In m/s². Needing more to stop before a closed signal, it closed too late for the service brake.
const EMERGENCY_DECELERATION: f64 = 1.0;
/// Brake pipe pressure held at a stand: enough on any line, and quicker to release than full.
const HOLDING_PIPE_BAR: f64 = 4.0;
const PIPE_DEAD_BAND: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum DriverState {
    Running,
    WaitingForSignal,
    AtStop,
    WaitingToDepart,
    Finished,
    #[default]
    WithoutTrip,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
enum Phase {
    #[default]
    WaitingToDepart,
    Running,
    AtStop {
        earliest_closing_seconds: f64,
    },
    ClosingDoors,
    Finished,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct AiDriver {
    pub maximum_speed_kilometres_per_hour: f64,
    /// Earliest departure from each of `Trip::stops`, in `World::clock_seconds`.
    pub departure_times: Vec<Option<f64>>,
    /// Of the trip being driven: another one means a new trip.
    trip_path: Option<Path>,
    /// In `Trip::stops`: the one it runs to, or stands at.
    stop_index: usize,
    phase: Phase,
    state: DriverState,
    steps_since_decision: u32,
    is_braking_in_emergency: bool,
}

impl Default for AiDriver {
    fn default() -> Self {
        Self::new(f64::INFINITY)
    }
}

impl AiDriver {
    pub fn new(maximum_speed_kilometres_per_hour: f64) -> Self {
        Self {
            maximum_speed_kilometres_per_hour,
            departure_times: Vec::new(),
            trip_path: None,
            stop_index: 0,
            phase: Phase::default(),
            state: DriverState::default(),
            steps_since_decision: 0,
            is_braking_in_emergency: false,
        }
    }

    pub fn state(&self) -> DriverState {
        self.state
    }

    /// As of its last decision.
    pub fn has_finished(&self) -> bool {
        self.state == DriverState::Finished
    }

    /// Once per step of the world.
    pub(crate) fn step(
        &mut self,
        id: TrainId,
        train: &mut Train,
        trip: Option<&Trip>,
        signalling: &Signalling,
        clock_seconds: f64,
    ) {
        self.steps_since_decision += 1;
        if self.steps_since_decision < DECISION_STEPS {
            return;
        }
        self.steps_since_decision = 0;
        if train.safety_stop().is_some() && train.position(controls::SAFETY_ISOLATION) == Some(0.0)
        {
            // A refusal changes nothing, and the next decision asks again.
            let _ = train.move_control(controls::SAFETY_ISOLATION, 1.0);
        }
        let Some(trip) = trip.filter(|trip| !trip.stops.is_empty()) else {
            self.trip_path = None;
            self.state = DriverState::WithoutTrip;
            hold(train);
            return;
        };
        if self.trip_path.as_ref() != Some(&trip.path) {
            self.start_trip(train, trip);
        }
        match self.phase {
            Phase::WaitingToDepart => {
                hold(train);
                let is_time = self
                    .stop_index
                    .checked_sub(1)
                    .and_then(|origin| self.departure_time(origin))
                    .is_none_or(|time| clock_seconds >= time);
                let is_signal_open = signalling
                    .next_signal(train.travel_path(), train.front_distance())
                    .is_none_or(|(signal, distance)| {
                        // Further on, it waits there: its platform may be needed.
                        distance > DEPARTURE_SIGHT || signalling.aspect(signal).stop.is_none()
                    });
                self.state = if !is_time {
                    DriverState::WaitingToDepart
                } else if signalling.may_depart(id) && is_signal_open {
                    self.phase = Phase::Running;
                    DriverState::Running
                } else {
                    DriverState::WaitingForSignal
                };
            }
            Phase::Running => self.drive(train, trip, signalling, clock_seconds),
            Phase::AtStop {
                earliest_closing_seconds,
            } => {
                hold(train);
                self.state = DriverState::AtStop;
                let is_time = clock_seconds >= earliest_closing_seconds
                    && self
                        .departure_time(self.stop_index)
                        .is_none_or(|time| clock_seconds >= time);
                if is_time {
                    for control in [controls::DOORS_LEFT, controls::DOORS_RIGHT] {
                        // A train without doors has no such control.
                        let _ = train.move_control(control, 0.0);
                    }
                    self.phase = Phase::ClosingDoors;
                }
            }
            Phase::ClosingDoors => {
                hold(train);
                self.state = DriverState::AtStop;
                if train.are_doors_closed() {
                    if self.stop_index + 1 < trip.stops.len() {
                        self.stop_index += 1;
                        self.phase = Phase::WaitingToDepart;
                        self.state = DriverState::WaitingToDepart;
                    } else {
                        self.phase = Phase::Finished;
                        self.state = DriverState::Finished;
                    }
                }
            }
            Phase::Finished => {
                hold(train);
                self.state = DriverState::Finished;
            }
        }
    }

    fn departure_time(&self, stop_index: usize) -> Option<f64> {
        self.departure_times.get(stop_index).copied().flatten()
    }

    fn start_trip(&mut self, train: &mut Train, trip: &Trip) {
        self.trip_path = Some(trip.path.clone());
        self.is_braking_in_emergency = false;
        let next_stop = trip.next_stop(train.front_distance()).and_then(|next| {
            trip.stops
                .iter()
                .position(|stop| stop.end_distance == next.end_distance)
        });
        let is_standing = train.speed().abs() < STANDSTILL_SPEED;
        self.phase = match next_stop {
            None => Phase::Finished,
            Some(_) if is_standing => Phase::WaitingToDepart,
            Some(_) => Phase::Running,
        };
        self.stop_index = next_stop.unwrap_or(0);
        self.state = DriverState::Running;
        let mut orders = train.controls();
        orders.power = 0.0;
        orders.reverser = Reverser::Forward;
        orders.pantograph_raised = true;
        orders.line_breaker_closed = true;
        orders.headlights_on = true;
        // A refusal leaves the control where it is.
        let _ = train.set_controls(&orders);
    }

    fn drive(
        &mut self,
        train: &mut Train,
        trip: &Trip,
        signalling: &Signalling,
        clock_seconds: f64,
    ) {
        let speed = train.speed();
        let front = train.front_distance();
        let Some(stop) = trip.stops.get(self.stop_index) else {
            self.phase = Phase::Finished;
            return;
        };
        if speed.abs() < STANDSTILL_SPEED && stop.end_distance - front <= STOP_REACH {
            let doors = match stop.side {
                Side::Left => controls::DOORS_LEFT,
                Side::Right => controls::DOORS_RIGHT,
            };
            hold(train);
            // A train without doors has no such control.
            let _ = train.move_control(doors, 1.0);
            self.phase = Phase::AtStop {
                earliest_closing_seconds: clock_seconds + DWELL_SECONDS,
            };
            self.state = DriverState::AtStop;
            return;
        }

        let is_stop_reached = stop.end_distance - front <= STOP_REACH - 0.5;
        if is_stop_reached && speed < FINAL_SPEED {
            hold(train);
            self.state = DriverState::Running;
            return;
        }

        let under_train = trip
            .speed_limit(train.rear_distance(), front)
            .unwrap_or(f64::INFINITY)
            .min(self.maximum_speed_kilometres_per_hour);
        let mut allowed = Allowed {
            speed,
            target: (under_train - SPEED_MARGIN) / 3.6,
            is_on_curve: false,
        };
        for section in &trip.speed_limits {
            if let Some(limit) = section.value
                && section.start_distance > front
            {
                allowed.approach((limit - SPEED_MARGIN) / 3.6, section.start_distance - front);
            }
        }
        allowed.approach(0.0, stop.end_distance - STOP_AIM - front);

        let mut is_held_by_signal = false;
        if let Some((_, distance)) =
            closed_signal_ahead(signalling, train.travel_path(), front, speed)
        {
            is_held_by_signal = allowed.approach(0.0, distance - SIGNAL_AIM);
            if speed > WALKING_SPEED
                && speed * speed / (2.0 * distance.max(1.0)) > EMERGENCY_DECELERATION
            {
                self.is_braking_in_emergency = true;
            }
        }
        self.state = if is_held_by_signal && speed < 0.5 {
            DriverState::WaitingForSignal
        } else {
            DriverState::Running
        };

        self.is_braking_in_emergency &= speed.abs() >= STANDSTILL_SPEED;
        if self.is_braking_in_emergency {
            let mut orders = train.controls();
            orders.power = 0.0;
            orders.brake = BrakeHandle::Emergency;
            let _ = train.set_controls(&orders);
            return;
        }

        let excess = speed - allowed.target;
        let curve_deceleration = if allowed.is_on_curve {
            BRAKING * (1.0 + excess).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let wanted_deceleration = curve_deceleration + 0.6 * excess;
        if wanted_deceleration > 0.2 {
            let full_reduction = RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR;
            // A full service brake gives about 1 m/s².
            let reduction = full_reduction * wanted_deceleration.min(1.0);
            command(train, 0.0, RELEASED_PIPE_BAR - reduction);
        } else {
            let coasting_margin = if allowed.is_on_curve { 0.5 } else { 0.0 };
            // Gently when the target is close.
            let largest_power = if allowed.target < 5.0 { 0.4 } else { 1.0 };
            let power = (-excess - coasting_margin).clamp(0.0, largest_power);
            command(train, power, RELEASED_PIPE_BAR);
        }
    }
}

/// The highest speed allowed now, in metres per second.
struct Allowed {
    speed: f64,
    target: f64,
    /// The target falls as the train goes on, to a lower limit or to a stand.
    is_on_curve: bool,
}

impl Allowed {
    /// A place further on to reach at `final_speed`. Whether it is now what limits the speed.
    fn approach(&mut self, final_speed: f64, distance: f64) -> bool {
        let distance = (distance - self.speed * BRAKE_LEAD_SECONDS).max(0.0);
        let curve = (final_speed * final_speed + 2.0 * BRAKING * distance).sqrt();
        let is_lowest = curve < self.target;
        if is_lowest {
            self.target = curve;
            self.is_on_curve = true;
        }
        is_lowest
    }
}

/// The first signal showing a stop within reach, and the metres to it.
fn closed_signal_ahead(
    signalling: &Signalling,
    path: &Path,
    front_distance: f64,
    speed: f64,
) -> Option<(SignalId, f64)> {
    let reach = speed * speed / (2.0 * BRAKING) + SIGNAL_SIGHT;
    let mut from_distance = front_distance;
    loop {
        let (signal, distance) = signalling.next_signal(path, from_distance)?;
        let signal_distance = from_distance + distance;
        if signal_distance - front_distance > reach {
            return None;
        }
        if signalling.aspect(signal).stop.is_some() {
            return Some((signal, signal_distance - front_distance));
        }
        // Past it, whatever the rounding.
        from_distance = signal_distance + 0.01;
    }
}

fn hold(train: &mut Train) {
    command(train, 0.0, HOLDING_PIPE_BAR);
}

/// Moves the brake handle so that the brake pipe goes to `pipe_bar`.
fn command(train: &mut Train, power: f64, pipe_bar: f64) {
    let present_bar = train.leading_vehicle().brake_pipe_bar();
    let mut orders = train.controls();
    orders.power = power;
    orders.brake = if pipe_bar >= RELEASED_PIPE_BAR || present_bar < pipe_bar - PIPE_DEAD_BAND {
        BrakeHandle::Release
    } else if present_bar > pipe_bar + PIPE_DEAD_BAND {
        BrakeHandle::Apply
    } else {
        BrakeHandle::Hold
    };
    // A refusal leaves the control where it is, and the next decision asks again.
    let _ = train.set_controls(&orders);
}
