//! What shakes the load damages it: see "Condition of the load" in docs/PLAN.md.

use serde::{Deserialize, Serialize};

use railer_train::names::pipes::{BRAKE_PIPE, FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};

use crate::train::Train;
use crate::trip_report::Smoothness;
use crate::world::{STANDSTILL_SPEED, STEP_SECONDS};

/// All first guesses, to be set by driving.
mod thresholds {
    /// Share of the full service braking.
    pub const HARD_BRAKING_SHARE: f64 = 0.75;
    pub const HARD_BRAKING_SECONDS: f64 = 2.0;
    pub const EMERGENCY_BRAKING_SHARE: f64 = 1.2;
    /// Below it, braking costs nothing. In m/s.
    pub const BRAKING_SPEED: f64 = 10.0 / 3.6;
    pub const HARD_BRAKING_LOSS: f64 = 0.05;
    pub const EMERGENCY_BRAKING_LOSS: f64 = 0.15;
    pub const JOLT_LOSS: f64 = 0.01;
    /// A shock costs nothing up to the first, everything from the second. In m/s.
    pub const FREE_SHOCK_SPEED: f64 = 5.0 / 3.6;
    pub const RUINING_SHOCK_SPEED: f64 = 15.0 / 3.6;
    /// The same for the force to the side, in m/s².
    pub const FREE_SIDE_FORCE: f64 = 2.0;
    pub const RUINING_SIDE_FORCE: f64 = 4.0;
    /// Under the free force this long, a curve is over.
    pub const CURVE_OVER_SECONDS: f64 = 3.0;
    /// Goods that spoil lose this much each time they spent this long on the way.
    pub const SPOILING_LOSS: f64 = 0.01;
    pub const SPOILING_SECONDS: f64 = 180.0;
}

const GRAVITY: f64 = 9.81;
const RAIL_SPACING: f64 = 1.5;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum LossCause {
    HardBraking,
    EmergencyBraking,
    Shock,
    SideForce,
    Jolt,
    /// Only of goods that spoil.
    Time,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ConditionLoss {
    pub cause: LossCause,
    /// Of the whole, from 0 to 1.
    pub share: f64,
    pub clock_seconds: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Condition {
    /// From 1 down to 0.
    pub share: f64,
    pub losses: Vec<ConditionLoss>,
}

impl Default for Condition {
    fn default() -> Self {
        Self {
            share: 1.0,
            losses: Vec::new(),
        }
    }
}

impl Condition {
    /// Adds to the loss at `event` when there is one, else makes a new one. Returns its place.
    pub(crate) fn lose(
        &mut self,
        cause: LossCause,
        share: f64,
        clock_seconds: f64,
        event: Option<usize>,
    ) -> Option<usize> {
        let share = share.min(self.share);
        if share <= 0.0 {
            return event;
        }
        self.share -= share;
        if let Some(index) = event
            && let Some(loss) = self.losses.get_mut(index)
        {
            loss.share += share;
            loss.clock_seconds = clock_seconds;
            return event;
        }
        self.losses.push(ConditionLoss {
            cause,
            share,
            clock_seconds,
        });
        Some(self.losses.len() - 1)
    }
}

/// Unbalanced acceleration to the side, in m/s², of what goes at `speed` m/s on this curvature (1/m)
/// and cant (m), both positive to the right.
pub fn side_force(speed: f64, curvature: f64, cant: f64) -> f64 {
    (speed * speed * curvature - GRAVITY * cant / RAIL_SPACING).abs()
}

/// What a shock at this speed, in m/s, takes away.
pub(crate) fn shock_loss(speed: f64) -> f64 {
    let range = thresholds::RUINING_SHOCK_SPEED - thresholds::FREE_SHOCK_SPEED;
    ((speed - thresholds::FREE_SHOCK_SPEED) / range).clamp(0.0, 1.0)
}

/// One curve after the other: only what a curve adds to its worst force is charged.
#[derive(Clone, Debug, Default)]
pub(crate) struct CurveWatch {
    charged: f64,
    calm_seconds: f64,
    loss: Option<usize>,
}

impl CurveWatch {
    /// Once a step, with the largest side force on the load. `sensitivity` is that of its goods.
    pub(crate) fn follow(
        &mut self,
        force: f64,
        sensitivity: f64,
        condition: &mut Condition,
        clock_seconds: f64,
    ) {
        if force <= thresholds::FREE_SIDE_FORCE {
            self.calm_seconds += STEP_SECONDS;
            if self.calm_seconds >= thresholds::CURVE_OVER_SECONDS {
                *self = Self::default();
            }
            return;
        }
        self.calm_seconds = 0.0;
        let range = thresholds::RUINING_SIDE_FORCE - thresholds::FREE_SIDE_FORCE;
        let share = ((force - thresholds::FREE_SIDE_FORCE) / range).min(1.0);
        if share > self.charged {
            let added = (share - self.charged) * sensitivity;
            self.charged = share;
            self.loss = condition.lose(LossCause::SideForce, added, clock_seconds, self.loss);
        }
    }
}

/// How long goods that spoil have been out of the yards since their last loss.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct SpoilingWatch {
    seconds: f64,
}

impl SpoilingWatch {
    /// Once a step on the way.
    pub(crate) fn follow(&mut self, condition: &mut Condition, clock_seconds: f64) {
        self.seconds += STEP_SECONDS;
        if self.seconds >= thresholds::SPOILING_SECONDS {
            self.seconds = 0.0;
            condition.lose(
                LossCause::Time,
                thresholds::SPOILING_LOSS,
                clock_seconds,
                None,
            );
        }
    }
}

/// What one step of braking costs, for the wagons of a train and for its passengers.
#[derive(Default)]
pub(crate) struct Shaken {
    pub freight: Vec<(LossCause, f64)>,
    pub passengers: Vec<(LossCause, f64)>,
}

/// The braking of one train.
#[derive(Default)]
pub(crate) struct TrainWatch {
    hard_seconds: f64,
    is_hard_charged: bool,
    is_emergency: bool,
    is_stopped_by_safety_systems: bool,
    last_stand_seconds: f64,
    smoothness: Smoothness,
}

impl TrainWatch {
    pub(crate) fn follow(&mut self, train: &Train, clock_seconds: f64) -> Shaken {
        let mut shaken = Shaken::default();
        let speed = train.speed().abs();
        let is_fast = speed > thresholds::BRAKING_SPEED;
        if speed < STANDSTILL_SPEED {
            self.last_stand_seconds = clock_seconds;
        }
        let is_stopped = train.safety_stop().is_some();
        let share = train
            .leading_vehicle()
            .pipe_bar(BRAKE_PIPE)
            .map_or(0.0, |bar| {
                (RELEASED_PIPE_BAR - bar) / (RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR)
            });
        let emergency = (
            LossCause::EmergencyBraking,
            thresholds::EMERGENCY_BRAKING_LOSS,
        );
        let hard = (LossCause::HardBraking, thresholds::HARD_BRAKING_LOSS);

        let is_emergency = is_stopped || share > thresholds::EMERGENCY_BRAKING_SHARE;
        if is_emergency && !self.is_emergency {
            if is_fast {
                shaken.freight.push(emergency);
                self.is_hard_charged = true;
            }
            self.is_emergency = true;
        }
        if share <= thresholds::HARD_BRAKING_SHARE {
            self.is_hard_charged &= is_stopped;
            self.is_emergency = is_stopped;
            self.hard_seconds = 0.0;
        } else if is_fast && !self.is_hard_charged {
            self.hard_seconds += STEP_SECONDS;
            if self.hard_seconds >= thresholds::HARD_BRAKING_SECONDS {
                shaken.freight.push(hard);
                self.is_hard_charged = true;
            }
        } else {
            self.hard_seconds = 0.0;
        }

        let (is_hard_braking, is_jolt) =
            self.smoothness
                .follow(speed, clock_seconds, self.last_stand_seconds);
        if is_stopped && !self.is_stopped_by_safety_systems && is_fast {
            shaken.passengers.push(emergency);
        }
        self.is_stopped_by_safety_systems = is_stopped;
        if is_hard_braking && !is_stopped {
            shaken.passengers.push(hard);
        }
        if is_jolt {
            shaken
                .passengers
                .push((LossCause::Jolt, thresholds::JOLT_LOSS));
        }
        shaken
    }
}
