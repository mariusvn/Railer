//! What the player does to the train, with a key, a button or the control API.

use std::time::Duration;

use anyhow::{Context, ensure};
use railer_sim::format::track::Side;
use railer_sim::train::{BrakeHandle, DoorState, HornTone, Reverser, WiperSpeed};
use railer_train::names::{controls as control_names, values as value_names};
use serde::Deserialize;

use crate::game::GameState;
use railer_play::actions::Action;
use railer_play::cameras::View;

/// Share of the travel of the power lever per second, on each side of zero.
const POWER_LEVER_SPEED: f64 = 0.4;
/// A trigger or a stick moves the air brake handle or the horn from there.
const HELD_AMOUNT: f32 = 0.5;
/// Held with the key of the line breaker, on the trains that have it.
const LINE_BREAKER_CLOSE: &str = "line_breaker_close";

/// What the held controls did in the previous frame.
#[derive(Default)]
pub struct LeverMemory {
    /// The power lever stops at zero, and leaves it once its keys have been released.
    is_power_stopped_at_zero: bool,
    is_air_brake_held: bool,
    is_horn_held: bool,
    is_acknowledge_held: bool,
    is_pass_button_held: bool,
    is_vigilance_held: bool,
    is_sanding_held: bool,
    is_close_button_held: bool,
}

/// New positions for some of the controls. Those left out do not move.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlChange {
    /// From -1, full electric brake, to 1, full traction.
    pub power: Option<f64>,
    pub air_brake: Option<BrakeHandle>,
    pub direction: Option<Reverser>,
    pub pantograph_raised: Option<bool>,
    /// Follows the pantograph when it is left out.
    pub line_breaker_closed: Option<bool>,
    pub horn: Option<HornChange>,
    pub headlights_on: Option<bool>,
    pub wipers: Option<WiperSpeed>,
    pub cab_light_on: Option<bool>,
    /// The button is held until it is changed again, like the next one.
    pub acknowledge: Option<bool>,
    pub pass_closed_signal: Option<bool>,
    /// Not a control of the cab: the signal repetition and the speed control leave the train alone.
    pub safety_systems_isolated: Option<bool>,
    pub left_doors_open: Option<bool>,
    pub right_doors_open: Option<bool>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HornChange {
    Off,
    Low,
    High,
}

impl GameState {
    /// An action that works once per press. Those that are held go through `move_held_controls`.
    pub fn press(&mut self, action: Action) -> anyhow::Result<()> {
        let controls = self
            .simulation
            .player_train()
            .map(|train| train.controls())
            .unwrap_or_default();
        let change = match action {
            Action::EmergencyBrake => ControlChange {
                air_brake: Some(BrakeHandle::Emergency),
                ..Default::default()
            },
            Action::DirectionForward => ControlChange {
                direction: Some(match controls.reverser {
                    Reverser::Reverse => Reverser::Neutral,
                    Reverser::Neutral | Reverser::Forward => Reverser::Forward,
                }),
                ..Default::default()
            },
            Action::DirectionReverse => ControlChange {
                direction: Some(match controls.reverser {
                    Reverser::Forward => Reverser::Neutral,
                    Reverser::Neutral | Reverser::Reverse => Reverser::Reverse,
                }),
                ..Default::default()
            },
            Action::Pantograph => ControlChange {
                pantograph_raised: Some(!controls.pantograph_raised),
                ..Default::default()
            },
            Action::LineBreaker => return self.press_line_breaker(),
            Action::LeftDoors => ControlChange {
                left_doors_open: Some(self.are_doors_shut(Side::Left)),
                ..Default::default()
            },
            Action::RightDoors => ControlChange {
                right_doors_open: Some(self.are_doors_shut(Side::Right)),
                ..Default::default()
            },
            Action::Headlights => ControlChange {
                headlights_on: Some(!controls.headlights_on),
                ..Default::default()
            },
            Action::Wipers => ControlChange {
                wipers: Some(match controls.wipers {
                    WiperSpeed::Off => WiperSpeed::Slow,
                    WiperSpeed::Slow => WiperSpeed::Fast,
                    WiperSpeed::Fast => WiperSpeed::Off,
                }),
                ..Default::default()
            },
            Action::CabView | Action::ExternalView | Action::TracksideView => {
                self.cameras.select(match action {
                    Action::CabView => View::Cab,
                    Action::ExternalView => View::External,
                    _ => View::Trackside,
                });
                return Ok(());
            }
            Action::DrivingDisplay => {
                self.toggle_driving_display();
                return Ok(());
            }
            Action::TrainForces => {
                self.panels.train_forces = !self.panels.train_forces;
                return Ok(());
            }
            Action::RenderingTime => {
                self.panels.rendering_time = !self.panels.rendering_time;
                return Ok(());
            }
            Action::TrainSystems => {
                self.panels.train_systems = !self.panels.train_systems;
                return Ok(());
            }
            Action::PauseMenu => return self.toggle_pause_menu(),
            Action::IncreaseTraction
            | Action::IncreaseElectricBrake
            | Action::ApplyAirBrake
            | Action::ReleaseAirBrake
            | Action::HighHorn
            | Action::LowHorn
            | Action::Acknowledge
            | Action::PassClosedSignal
            | Action::Vigilance
            | Action::Sanding => {
                anyhow::bail!("this control has to be held")
            }
        };
        self.change_controls(change)
    }

    /// On a train with a close button, a press sets the order on and pushes that button until the
    /// breaker is closed: only then does a press set the order off.
    fn press_line_breaker(&mut self) -> anyhow::Result<()> {
        let train = self.simulation.player_train();
        let has_close_button =
            train.is_some_and(|train| train.position(LINE_BREAKER_CLOSE).is_some());
        let is_closed = train.is_some_and(|train| {
            if has_close_button {
                train.vehicles[0].flag(value_names::LINE_BREAKER_CLOSED)
            } else {
                train.controls().line_breaker_closed
            }
        });
        self.change_controls(ControlChange {
            line_breaker_closed: Some(!is_closed),
            ..Default::default()
        })?;
        if has_close_button
            && !is_closed
            && let Some(train) = self.simulation.player_train_mut()
        {
            train.move_control(LINE_BREAKER_CLOSE, 1.0)?;
            self.levers.is_close_button_held = true;
        }
        Ok(())
    }

    /// Closed, or closing: a press opens them.
    fn are_doors_shut(&self, side: Side) -> bool {
        let state = self
            .simulation
            .player_train()
            .and_then(|train| train.door_state(side));
        matches!(state, None | Some(DoorState::Closed | DoorState::Closing))
    }

    /// A refused change leaves the levers where they are.
    pub fn change_controls(&mut self, change: ControlChange) -> anyhow::Result<()> {
        let train = self
            .simulation
            .player_train_mut()
            .context("there is no train to drive: start a trip first")?;
        if let Some(power) = change.power {
            ensure!(
                (-1.0..=1.0).contains(&power),
                "power: expected a number from -1 to 1, got {power}"
            );
        }
        for (side, is_open) in [
            (Side::Left, change.left_doors_open),
            (Side::Right, change.right_doors_open),
        ] {
            ensure!(
                is_open.is_none() || train.door_state(side).is_some(),
                "this train has no passenger doors"
            );
        }
        // Nothing moves when one of the controls is missing.
        for (is_asked, name) in [
            (change.power.is_some(), control_names::POWER),
            (change.air_brake.is_some(), control_names::AIR_BRAKE),
            (change.direction.is_some(), control_names::DIRECTION),
            (
                change.pantograph_raised.is_some(),
                control_names::PANTOGRAPH,
            ),
            (
                change.line_breaker_closed.is_some(),
                control_names::LINE_BREAKER,
            ),
            (change.horn.is_some(), control_names::HORN),
            (change.headlights_on.is_some(), control_names::HEADLIGHTS),
            (change.wipers.is_some(), control_names::WIPERS),
            (change.cab_light_on.is_some(), control_names::CAB_LIGHT),
            (change.acknowledge.is_some(), control_names::ACKNOWLEDGE),
            (
                change.pass_closed_signal.is_some(),
                control_names::PASS_CLOSED_SIGNAL,
            ),
            (
                change.safety_systems_isolated.is_some(),
                control_names::SAFETY_ISOLATION,
            ),
        ] {
            ensure!(
                !is_asked || train.position(name).is_some(),
                "this train has no control {name}"
            );
        }

        let mut controls = train.controls();
        if let Some(brake) = change.air_brake {
            controls.brake = brake;
        }
        if let Some(power) = change.power {
            controls.power = power;
        }
        if let Some(direction) = change.direction {
            controls.reverser = direction;
        }
        if let Some(is_raised) = change.pantograph_raised {
            controls.pantograph_raised = is_raised;
        }
        if let Some(is_closed) = change.line_breaker_closed {
            controls.line_breaker_closed = is_closed;
        }
        if let Some(horn) = change.horn {
            controls.horn = match horn {
                HornChange::Off => None,
                HornChange::Low => Some(HornTone::Low),
                HornChange::High => Some(HornTone::High),
            };
        }
        if let Some(is_on) = change.headlights_on {
            controls.headlights_on = is_on;
        }
        if let Some(speed) = change.wipers {
            controls.wipers = speed;
        }
        if let Some(is_on) = change.cab_light_on {
            controls.cab_light_on = is_on;
        }
        if let Some(is_held) = change.acknowledge {
            controls.acknowledge = is_held;
        }
        if let Some(is_held) = change.pass_closed_signal {
            controls.pass_closed_signal = is_held;
        }
        train.set_controls(&controls)?;

        if let Some(are_isolated) = change.safety_systems_isolated {
            train.move_control(control_names::SAFETY_ISOLATION, f64::from(are_isolated))?;
        }
        for (name, is_open) in [
            (control_names::DOORS_LEFT, change.left_doors_open),
            (control_names::DOORS_RIGHT, change.right_doors_open),
        ] {
            if let Some(is_open) = is_open {
                train.move_control(name, f64::from(is_open))?;
            }
        }
        Ok(())
    }

    /// Runs once per frame. A control that nobody holds keeps the position it was given.
    pub fn move_held_controls(&mut self, elapsed: Duration) {
        let amount = |action| self.input.held_amount(action, &self.settings);
        let power_direction =
            amount(Action::IncreaseTraction) - amount(Action::IncreaseElectricBrake);
        let is_applying = amount(Action::ApplyAirBrake) >= HELD_AMOUNT;
        let is_releasing = amount(Action::ReleaseAirBrake) >= HELD_AMOUNT;
        let is_high_horn_held = amount(Action::HighHorn) >= HELD_AMOUNT;
        let is_low_horn_held = amount(Action::LowHorn) >= HELD_AMOUNT;

        let is_acknowledge_held = amount(Action::Acknowledge) >= HELD_AMOUNT;
        let is_pass_button_held = amount(Action::PassClosedSignal) >= HELD_AMOUNT;
        let is_vigilance_held = amount(Action::Vigilance) >= HELD_AMOUNT;
        let is_sanding_held = amount(Action::Sanding) >= HELD_AMOUNT;
        let is_line_breaker_held = amount(Action::LineBreaker) >= HELD_AMOUNT;

        let levers = &mut self.levers;
        let Some(train) = self.simulation.player_train_mut() else {
            return;
        };
        let mut controls = train.controls();

        if power_direction == 0.0 {
            levers.is_power_stopped_at_zero = false;
        } else if !levers.is_power_stopped_at_zero {
            let change = f64::from(power_direction) * POWER_LEVER_SPEED * elapsed.as_secs_f64();
            let power = controls.power + change;
            if controls.power != 0.0 && controls.power * power <= 0.0 {
                controls.power = 0.0;
                levers.is_power_stopped_at_zero = true;
            } else {
                controls.power = power.clamp(-1.0, 1.0);
            }
        }

        if is_applying {
            controls.brake = BrakeHandle::Apply;
        } else if is_releasing {
            controls.brake = BrakeHandle::Release;
        } else if levers.is_air_brake_held {
            controls.brake = BrakeHandle::Hold;
        }
        levers.is_air_brake_held = is_applying || is_releasing;

        if is_high_horn_held {
            controls.horn = Some(HornTone::High);
        } else if is_low_horn_held {
            controls.horn = Some(HornTone::Low);
        } else if levers.is_horn_held {
            controls.horn = None;
        }
        levers.is_horn_held = is_high_horn_held || is_low_horn_held;

        for (button, was_held, is_held) in [
            (
                &mut controls.acknowledge,
                &mut levers.is_acknowledge_held,
                is_acknowledge_held,
            ),
            (
                &mut controls.pass_closed_signal,
                &mut levers.is_pass_button_held,
                is_pass_button_held,
            ),
        ] {
            if is_held || *was_held {
                *button = is_held;
            }
            *was_held = is_held;
        }
        if let Err(error) = train.set_controls(&controls) {
            log::info!("{error:#}");
        }

        let is_close_button_held = is_line_breaker_held && controls.line_breaker_closed;
        for (name, was_held, is_held) in [
            (
                control_names::VIGILANCE,
                &mut levers.is_vigilance_held,
                is_vigilance_held,
            ),
            (
                control_names::SANDING,
                &mut levers.is_sanding_held,
                is_sanding_held,
            ),
            (
                LINE_BREAKER_CLOSE,
                &mut levers.is_close_button_held,
                is_close_button_held,
            ),
        ] {
            if (is_held || *was_held)
                && train.position(name).is_some()
                && let Err(error) = train.move_control(name, f64::from(is_held))
            {
                log::info!("{error:#}");
            }
            *was_held = is_held;
        }
    }
}
