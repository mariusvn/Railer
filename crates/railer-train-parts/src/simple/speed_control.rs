//! KVB: watches the speed with what the balises of the track said, and stops a train that runs too
//! fast or passes a closed signal. Section 10 of docs/vehicles/z27500.md.

use railer_train::{
    CabLamp, SafetyStop, SignalBalises, SpeedZone, StepOutput, StopRule, TracksideMessage,
};
use serde::{Deserialize, Serialize};

use super::rules::Control;
use super::train_data::TrainData;
use super::{Equipment, EquipmentInput, EquipmentState, VehicleStatus};
use crate::checks::{ensure_not_negative, ensure_positive};

/// Kilometres per hour, after a closed signal that may be passed.
pub const ON_SIGHT_SPEED: f64 = 30.0;
/// Metres left to pass a closed signal, once the driver has pressed the button.
const PASS_ALLOWANCE_LENGTH: f64 = 100.0;
/// Metres per second.
const STANDSTILL_SPEED: f64 = 0.05;
const GRAVITY: f64 = 9.81;
/// Metres per second squared. Keeps a braking curve on any slope.
const LOWEST_DECELERATION: f64 = 0.1;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeedControlSettings {
    pub maximum_speed_kilometres_per_hour: f64,
    /// Expected of the driver on level track, in metres per second squared.
    pub deceleration: f64,
    /// Before the brakes act.
    pub reaction_seconds: f64,
    /// Above the permitted speed.
    pub alarm_margin_kilometres_per_hour: f64,
    pub emergency_margin_kilometres_per_hour: f64,
    /// The driver gives the data of the train, on wheels.
    #[serde(default)]
    pub has_data_panel: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct SpeedControlState {
    /// Now, to respect all that the balises have announced. Missing until the first ones.
    pub permitted_kilometres_per_hour: Option<f64>,
    /// The limit that holds here, whatever comes next.
    pub limit_kilometres_per_hour: Option<f64>,
    /// The next lower speed, or closed signal, that the balises have announced.
    pub target: Option<SpeedTarget>,
    /// Up to three characters, yellow, on the left. The displays are not saved: every step that
    /// reads this state writes them again first.
    #[serde(skip)]
    pub auxiliary_display: &'static str,
    /// Up to three characters, green, on the right.
    #[serde(skip)]
    pub main_display: &'static str,
    /// Lamp V and its sound.
    pub is_alarm_on: bool,
    pub emergency_cause: Option<SafetyStop>,
    /// Of the button that lets a train pass a closed signal.
    pub pass_button_lamp: CabLamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct SpeedTarget {
    /// 0 for a signal that may be closed.
    pub kilometres_per_hour: f64,
    pub distance: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
enum LimitKind {
    SpeedZone,
    /// Speed to have at the next signal.
    NextSignal,
    /// The next signal may be closed. Its speed is the one kept on the last metres.
    ClosedSignal,
    OnSight,
}

/// Places are in metres on the odometer of the equipment.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
struct Limit {
    kind: LimitKind,
    kilometres_per_hour: f64,
    start: f64,
    /// For the front of the train.
    end: f64,
    rise_per_metre: f64,
}

/// What changes, for a saved game.
#[derive(Deserialize, Serialize)]
pub struct SpeedControlMemory {
    odometer: f64,
    train_length: f64,
    has_read_balises: bool,
    limits: Vec<Limit>,
    pass_allowance_end: Option<f64>,
    is_emergency_shown: bool,
    state: SpeedControlState,
    validated_data: Option<TrainData>,
}

/// What the speed control reads at each step.
pub struct SpeedControlInput {
    /// Metres per second, positive along the path.
    pub speed: f64,
    pub step_seconds: f64,
    /// Metres.
    pub train_length: f64,
    pub reads_signals: bool,
    /// Position of the power lever.
    pub power: f64,
    pub pass_closed_signal: bool,
    /// Given by the driver, in place of the length of the train and of the settings.
    pub train_data: Option<TrainData>,
}

pub struct SpeedControl {
    settings: SpeedControlSettings,
    odometer: f64,
    train_length: f64,
    has_read_balises: bool,
    limits: Vec<Limit>,
    /// Where the permission to pass a closed signal ends.
    pass_allowance_end: Option<f64>,
    is_emergency_shown: bool,
    state: SpeedControlState,
    /// Of the input of the current update.
    train_data: Option<TrainData>,
    /// Last validated on the panel of a simple vehicle.
    validated_data: Option<TrainData>,
}

impl SpeedControlSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        for (name, value) in [
            (
                "maximum_speed_kilometres_per_hour",
                self.maximum_speed_kilometres_per_hour,
            ),
            ("deceleration", self.deceleration),
            (
                "alarm_margin_kilometres_per_hour",
                self.alarm_margin_kilometres_per_hour,
            ),
            (
                "emergency_margin_kilometres_per_hour",
                self.emergency_margin_kilometres_per_hour,
            ),
        ] {
            ensure_positive(name, value)?;
        }
        ensure_not_negative("reaction_seconds", self.reaction_seconds)
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(SpeedControl::new(self.clone()))
    }
}

impl SpeedControl {
    pub fn new(settings: SpeedControlSettings) -> Self {
        Self {
            settings,
            odometer: 0.0,
            train_length: 0.0,
            has_read_balises: false,
            limits: Vec::new(),
            pass_allowance_end: None,
            is_emergency_shown: false,
            state: SpeedControlState::default(),
            train_data: None,
            validated_data: None,
        }
    }

    fn maximum_speed(&self) -> f64 {
        self.train_data
            .map_or(self.settings.maximum_speed_kilometres_per_hour, |data| {
                data.maximum_speed_kilometres_per_hour
            })
    }

    /// The highest speed from which the train still respects the limit, in kilometres per hour.
    fn permitted_speed(&self, limit: &Limit) -> f64 {
        let distance = limit.start - self.odometer;
        if distance <= 0.0 {
            return limit.kilometres_per_hour;
        }
        let (target_speed, lowest_speed) = match limit.kind {
            LimitKind::ClosedSignal => (0.0, limit.kilometres_per_hour),
            _ => (limit.kilometres_per_hour / 3.6, 0.0),
        };
        let expected_deceleration = self
            .train_data
            .map_or(self.settings.deceleration, |data| data.deceleration);
        let deceleration =
            (expected_deceleration + GRAVITY * limit.rise_per_metre).max(LOWEST_DECELERATION);
        // Solves distance = v * reaction + (v² - target²) / (2 * deceleration).
        let reaction_loss = deceleration * self.settings.reaction_seconds;
        let speed = (reaction_loss.powi(2) + target_speed.powi(2) + 2.0 * deceleration * distance)
            .sqrt()
            - reaction_loss;
        // The reaction time would otherwise ask for less than the target on the last metres.
        (speed.max(target_speed) * 3.6).max(lowest_speed)
    }

    pub fn memory(&self) -> SpeedControlMemory {
        SpeedControlMemory {
            odometer: self.odometer,
            train_length: self.train_length,
            has_read_balises: self.has_read_balises,
            limits: self.limits.clone(),
            pass_allowance_end: self.pass_allowance_end,
            is_emergency_shown: self.is_emergency_shown,
            state: self.state,
            validated_data: self.validated_data,
        }
    }

    pub fn restore_memory(&mut self, memory: SpeedControlMemory) {
        self.odometer = memory.odometer;
        self.train_length = memory.train_length;
        self.has_read_balises = memory.has_read_balises;
        self.limits = memory.limits;
        self.pass_allowance_end = memory.pass_allowance_end;
        self.is_emergency_shown = memory.is_emergency_shown;
        self.state = memory.state;
        self.validated_data = memory.validated_data;
    }

    fn read_zone(&mut self, zone: &SpeedZone) {
        self.limits.push(Limit {
            kind: LimitKind::SpeedZone,
            kilometres_per_hour: zone.kilometres_per_hour,
            start: self.odometer + zone.start_distance,
            end: self.odometer + zone.end_distance + self.train_length,
            rise_per_metre: zone.rise_per_metre,
        });
    }

    fn read_signal(&mut self, balises: &SignalBalises) {
        self.limits
            .retain(|limit| limit.kind == LimitKind::SpeedZone);
        let odometer = self.odometer;
        let until_next_signal = |kind, kilometres_per_hour, distance: f64, rise_per_metre| Limit {
            kind,
            kilometres_per_hour,
            start: odometer + distance,
            end: f64::INFINITY,
            rise_per_metre,
        };
        if balises.stop == Some(StopRule::Absolute) && self.pass_allowance_end.is_none() {
            self.brake(SafetyStop::ClosedSignalPassed);
            self.state.pass_button_lamp = CabLamp::Flashing;
        }
        if balises.stop.is_some() {
            self.limits.push(until_next_signal(
                LimitKind::OnSight,
                ON_SIGHT_SPEED,
                0.0,
                0.0,
            ));
        }
        if let Some(zone) = &balises.speed_zone {
            self.read_zone(zone);
        }
        if let Some(next) = &balises.next {
            let announced = [
                (LimitKind::NextSignal, next.kilometres_per_hour),
                (LimitKind::ClosedSignal, next.approach_kilometres_per_hour),
            ];
            for (kind, speed) in announced {
                self.limits.extend(speed.map(|kilometres_per_hour| {
                    until_next_signal(
                        kind,
                        kilometres_per_hour,
                        next.distance,
                        next.rise_per_metre,
                    )
                }));
            }
        }
    }

    fn brake(&mut self, cause: SafetyStop) {
        self.state.emergency_cause = Some(cause);
        self.is_emergency_shown = true;
    }

    /// The limit that asks for the lowest speed now, and this speed.
    fn strictest_limit(&self) -> Option<(&Limit, f64)> {
        self.limits
            .iter()
            .map(|limit| (limit, self.permitted_speed(limit)))
            .min_by(|(_, first), (_, second)| first.total_cmp(second))
    }

    fn watch_speed(&mut self, kilometres_per_hour: f64) {
        let maximum_speed = self.maximum_speed();
        let (permitted, is_ahead) = match self.strictest_limit() {
            Some((limit, speed)) if speed < maximum_speed => (speed, limit.start > self.odometer),
            _ => (maximum_speed, false),
        };
        let excess = kilometres_per_hour - permitted;
        self.state.permitted_kilometres_per_hour = Some(permitted);
        let limits_here = self
            .limits
            .iter()
            .filter(|limit| limit.start <= self.odometer);
        let limit_here = limits_here
            .map(|limit| limit.kilometres_per_hour)
            .fold(maximum_speed, f64::min);
        self.state.limit_kilometres_per_hour = Some(limit_here);
        self.state.is_alarm_on = excess > self.settings.alarm_margin_kilometres_per_hour;
        if self.state.emergency_cause.is_none()
            && excess > self.settings.emergency_margin_kilometres_per_hour
        {
            self.brake(if is_ahead {
                SafetyStop::BrakingTooWeak
            } else {
                SafetyStop::TooFast
            });
        }
    }

    /// The emergency braking lasts until the train stands still. After a closed signal, the driver
    /// also has to press the button, which gives a few metres to pass one.
    fn use_pass_button(&mut self, input: &SpeedControlInput, is_stopped: bool) {
        let is_pressed = is_stopped && input.pass_closed_signal;
        if is_pressed {
            self.pass_allowance_end = Some(self.odometer + PASS_ALLOWANCE_LENGTH);
            self.state.pass_button_lamp = CabLamp::Steady;
        }
        let needs_button = self.state.emergency_cause == Some(SafetyStop::ClosedSignalPassed);
        if is_stopped && input.power <= 0.0 && (is_pressed || !needs_button) {
            self.state.emergency_cause = None;
        }
        if self
            .pass_allowance_end
            .is_some_and(|end| self.odometer > end)
        {
            self.pass_allowance_end = None;
            self.state.pass_button_lamp = CabLamp::Off;
        }
    }

    fn show(&mut self, is_stopped: bool) {
        if self.state.emergency_cause.is_none() && !is_stopped {
            self.is_emergency_shown = false;
        }
        let approach_speed = self
            .limits
            .iter()
            .find(|limit| limit.kind == LimitKind::ClosedSignal)
            .map(|limit| limit.kilometres_per_hour);
        let is_on_sight = self
            .limits
            .iter()
            .any(|limit| limit.kind == LimitKind::OnSight);
        (self.state.auxiliary_display, self.state.main_display) = if self.is_emergency_shown {
            ("", "FU")
        } else {
            match (approach_speed, is_on_sight) {
                (None, false) => ("---", "---"),
                (None, true) => ("", "00"),
                (Some(speed), _) => (
                    if speed < ON_SIGHT_SPEED { "000" } else { "00" },
                    if is_on_sight { "00" } else { "" },
                ),
            }
        };
        self.state.target = self
            .limits
            .iter()
            .filter(|limit| limit.start > self.odometer)
            .min_by(|first, second| {
                self.permitted_speed(first)
                    .total_cmp(&self.permitted_speed(second))
            })
            .map(|limit| SpeedTarget {
                kilometres_per_hour: if limit.kind == LimitKind::ClosedSignal {
                    0.0
                } else {
                    limit.kilometres_per_hour
                },
                distance: limit.start - self.odometer,
            });
    }
}

impl SpeedControl {
    /// Missing, and forgotten, while it does not read the signals.
    pub fn update(&mut self, input: &SpeedControlInput) -> Option<SpeedControlState> {
        if !input.reads_signals {
            let validated_data = self.validated_data;
            *self = Self::new(self.settings.clone());
            self.validated_data = validated_data;
            return None;
        }
        self.train_data = input.train_data;
        self.train_length = input
            .train_data
            .map_or(input.train_length, |data| data.train_length);
        self.odometer += input.speed * input.step_seconds;
        let is_stopped = input.speed.abs() < STANDSTILL_SPEED;
        self.use_pass_button(input, is_stopped);
        if self.has_read_balises {
            let odometer = self.odometer;
            self.limits.retain(|limit| limit.end >= odometer);
            self.watch_speed(input.speed.abs() * 3.6);
            self.show(is_stopped);
        }
        Some(self.state)
    }

    pub fn receive(&mut self, message: &TracksideMessage) {
        match message {
            TracksideMessage::Crocodile { .. } => return,
            TracksideMessage::SignalBalises(balises) => self.read_signal(balises),
            TracksideMessage::SpeedBalises(zone) => self.read_zone(zone),
        }
        self.has_read_balises = true;
    }
}

impl Equipment for SpeedControl {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        _output: &mut StepOutput,
    ) {
        let controls = input.controls;
        // A vehicle that does not lead has blank wheels.
        if self.settings.has_data_panel
            && controls.is_leading
            && (controls.is_easy
                || self.validated_data.is_none()
                || controls.positions.is_on(Control::TrainDataValidate))
        {
            self.validated_data = Some(TrainData::read(&controls.positions));
        }
        status.speed_control = self.update(&SpeedControlInput {
            speed: input.speed,
            step_seconds: input.step_seconds,
            train_length: input.train_length,
            reads_signals: input.reads_signals,
            power: input.controls.power,
            pass_closed_signal: input.controls.pass_closed_signal,
            train_data: self.validated_data,
        });
    }

    fn receive(&mut self, message: &TracksideMessage) {
        SpeedControl::receive(self, message);
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::SpeedControl(self.memory())
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::SpeedControl(memory) = state {
            self.restore_memory(memory);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_of_the_driver_replaces_the_settings() {
        let mut speed_control = SpeedControl::new(SpeedControlSettings {
            maximum_speed_kilometres_per_hour: 160.0,
            deceleration: 0.8,
            reaction_seconds: 3.0,
            alarm_margin_kilometres_per_hour: 5.0,
            emergency_margin_kilometres_per_hour: 10.0,
            has_data_panel: true,
        });
        speed_control.receive(&TracksideMessage::SpeedBalises(SpeedZone {
            kilometres_per_hour: 200.0,
            start_distance: 0.0,
            end_distance: 1000.0,
            rise_per_metre: 0.0,
        }));
        let state = speed_control.update(&SpeedControlInput {
            speed: 10.0,
            step_seconds: 0.01,
            train_length: 100.0,
            reads_signals: true,
            power: 0.0,
            pass_closed_signal: false,
            train_data: Some(TrainData {
                maximum_speed_kilometres_per_hour: 100.0,
                train_length: 400.0,
                deceleration: 0.5,
            }),
        });
        let permitted = state.and_then(|state| state.permitted_kilometres_per_hour);
        assert_eq!(permitted, Some(100.0));
    }
}
