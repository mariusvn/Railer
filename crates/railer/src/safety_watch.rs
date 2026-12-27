//! Remembers what the safety systems of the player's train react to, to tell the driver why they brake.

use railer_sim::equipment::speed_control::EmergencyCause;
use railer_sim::format::signalling::Aspect;
use railer_sim::format::track::{SignKind, SignalId};
use railer_sim::train::{Train, TrainId};
use railer_sim::world::{Event, World};

/// Metres per second.
const STANDSTILL_SPEED: f64 = 0.05;

#[derive(Clone, Debug)]
pub struct SeenSignal {
    pub signal: SignalId,
    /// As the driver saw it: it may have changed since.
    pub aspect: Aspect,
    /// Along the path, in metres, like the other places of this file.
    pub distance: f64,
}

/// What sounded in the cab, for the driver to acknowledge.
#[derive(Clone, Debug)]
pub enum RepeatedPlace {
    Signal(SeenSignal),
    SpeedAnnounced {
        kilometres_per_hour: u32,
        distance: f64,
    },
}

#[derive(Clone, Debug)]
pub enum StopReason {
    ClosedSignalPassed(SeenSignal),
    /// The signal ahead was announced closed.
    TooFastBeforeSignal(SeenSignal),
    TooFastBeforeLimit {
        kilometres_per_hour: f64,
        distance: f64,
    },
    AboveLimit,
    NotAcknowledged(RepeatedPlace),
}

/// An emergency braking of the safety systems, from its start.
#[derive(Clone, Debug)]
pub struct SafetyStop {
    pub reason: StopReason,
    /// When the braking began.
    pub kilometres_per_hour: f64,
    pub permitted_kilometres_per_hour: f64,
    pub start_distance: f64,
    /// Missing until the train stands still.
    pub stopped_distance: Option<f64>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum BrakingCause {
    NotAcknowledged,
    SpeedControl(EmergencyCause),
}

#[derive(Default)]
pub struct SafetyWatch {
    last_signal: Option<SeenSignal>,
    last_repeated: Option<RepeatedPlace>,
    cause: Option<BrakingCause>,
    last_stop: Option<SafetyStop>,
    is_last_stop_told: bool,
}

impl SafetyWatch {
    /// The last emergency braking, over or not.
    pub fn last_stop(&self) -> Option<&SafetyStop> {
        self.last_stop.as_ref()
    }

    pub fn last_repeated(&self) -> Option<&RepeatedPlace> {
        self.last_repeated.as_ref()
    }

    /// True once per emergency braking, when the train stands still.
    pub fn take_finished_stop(&mut self) -> bool {
        let is_finished = self
            .last_stop
            .as_ref()
            .is_some_and(|stop| stop.stopped_distance.is_some());
        is_finished && !std::mem::replace(&mut self.is_last_stop_told, true)
    }

    /// After each step of the simulation.
    pub fn follow(&mut self, world: &World, id: TrainId) {
        let Some(train) = world.trains.get(&id) else {
            return;
        };
        for event in &world.events {
            self.remember_place(world, id, train.front_distance(), event);
        }
        let cause = braking_cause(train);
        if cause != self.cause {
            // Passing a closed signal matters more than what made the train brake before it.
            let closed_signal_passed = Some(BrakingCause::SpeedControl(
                EmergencyCause::ClosedSignalPassed,
            ));
            let is_new_stop = self.cause.is_none() || cause == closed_signal_passed;
            self.cause = cause;
            if let Some(cause) = cause
                && is_new_stop
                && let Some(reason) = self.reason(cause, world, train)
            {
                self.is_last_stop_told = false;
                self.last_stop = Some(SafetyStop {
                    reason,
                    kilometres_per_hour: train.speed().abs() * 3.6,
                    permitted_kilometres_per_hour: train
                        .speed_control()
                        .and_then(|state| state.permitted_kilometres_per_hour)
                        .unwrap_or(0.0),
                    start_distance: train.front_distance(),
                    stopped_distance: None,
                });
            }
        }
        if let Some(stop) = &mut self.last_stop
            && stop.stopped_distance.is_none()
            && train.speed().abs() < STANDSTILL_SPEED
        {
            stop.stopped_distance = Some(train.front_distance());
        }
    }

    fn remember_place(&mut self, world: &World, id: TrainId, distance: f64, event: &Event) {
        match *event {
            Event::SignalPassed {
                train,
                signal,
                aspect,
            } if train == id => {
                let seen = SeenSignal {
                    signal,
                    aspect: world.signalling.aspect_at(aspect).clone(),
                    distance,
                };
                if seen.aspect.is_repeated {
                    self.last_repeated = Some(RepeatedPlace::Signal(seen.clone()));
                }
                self.last_signal = Some(seen);
            }
            Event::SignPassed { train, sign } if train == id => {
                let mut signs = world.track.signs().iter();
                if let Some(SignKind::SpeedAnnounced(kilometres_per_hour)) = signs
                    .find(|known| known.id == sign)
                    .map(|known| known.kind.clone())
                {
                    self.last_repeated = Some(RepeatedPlace::SpeedAnnounced {
                        kilometres_per_hour,
                        distance,
                    });
                }
            }
            _ => {}
        }
    }

    fn reason(&self, cause: BrakingCause, world: &World, train: &Train) -> Option<StopReason> {
        let emergency_cause = match cause {
            BrakingCause::NotAcknowledged => {
                return self.last_repeated.clone().map(StopReason::NotAcknowledged);
            }
            BrakingCause::SpeedControl(emergency_cause) => emergency_cause,
        };
        match emergency_cause {
            EmergencyCause::ClosedSignalPassed => {
                self.last_signal.clone().map(StopReason::ClosedSignalPassed)
            }
            EmergencyCause::TooFast => Some(StopReason::AboveLimit),
            EmergencyCause::BrakingTooWeak => {
                let front_distance = train.front_distance();
                let target = train.speed_control()?.target?;
                if target.kilometres_per_hour > 0.0 {
                    return Some(StopReason::TooFastBeforeLimit {
                        kilometres_per_hour: target.kilometres_per_hour,
                        distance: front_distance + target.distance,
                    });
                }
                let (signal, distance) =
                    world.signalling.next_signal(&train.path, front_distance)?;
                Some(StopReason::TooFastBeforeSignal(SeenSignal {
                    signal,
                    aspect: world.signalling.aspect(signal).clone(),
                    distance: front_distance + distance,
                }))
            }
        }
    }
}

fn braking_cause(train: &Train) -> Option<BrakingCause> {
    let emergency_cause = train
        .speed_control()
        .and_then(|state| state.emergency_cause);
    let is_unanswered = train
        .signal_repetition()
        .is_some_and(|state| state.is_emergency_braking);
    if is_unanswered && emergency_cause != Some(EmergencyCause::ClosedSignalPassed) {
        Some(BrakingCause::NotAcknowledged)
    } else {
        emergency_cause.map(BrakingCause::SpeedControl)
    }
}
