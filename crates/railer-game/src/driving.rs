//! What the player does to the train, with a key, a button or the control API.

use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use railer_sim::format::track::Side;
use railer_sim::mission::{MissionId, MissionOffer};
use railer_sim::next_trip::PlannedTrip;
use railer_sim::train::{BrakeHandle, DoorState, HornTone, Reverser, Train, TrainId, WiperSpeed};
use railer_train::names::{controls as control_names, values as value_names};
use railer_train::{ControlKind, Handling};
use serde::Deserialize;

use crate::game::GameState;
use railer_play::actions::Action;
use railer_play::cameras::View;
use railer_renderer::Renderer;

/// Share of the travel of the power lever per second, on each side of zero.
const POWER_LEVER_SPEED: f64 = 0.4;
/// Seconds before a held key passes more notches than its first one.
const NOTCH_REPEAT_DELAY: f64 = 0.35;
/// The buttons of the desk that a key holds down.
const HELD_BUTTONS: [(Action, &str); 7] = [
    (Action::QuickFilling, control_names::QUICK_FILLING),
    (Action::Overcharge, control_names::OVERCHARGE),
    (Action::Vigilance, control_names::VIGILANCE),
    (Action::Sanding, control_names::SANDING),
    (Action::SandingCancel, control_names::SANDING_CANCEL),
    (Action::EngineStart, control_names::ENGINE_START),
    (Action::EngineStop, control_names::ENGINE_STOP),
];
/// A trigger or a stick moves the air brake handle or the horn from there.
const HELD_AMOUNT: f32 = 0.5;
/// Of the travel of the direct brake lever per second.
const DIRECT_BRAKE_LEVER_SPEED: f64 = 0.5;
/// Kilometres per hour, for one press of a key or one notch of the wheel.
pub(crate) const SET_SPEED_STEP: f64 = 5.0;
/// To black, and as long to come back.
pub(crate) const CAB_FADE_DURATION: Duration = Duration::from_millis(250);

pub(crate) struct CabFade {
    pub(crate) elapsed: Duration,
    /// Done once the screen is black.
    pub(crate) pending: Option<PendingCabChange>,
}

pub(crate) enum PendingCabChange {
    LeaveLentTrain,
    ChangeCab,
    NextTrip(Box<PlannedTrip>),
    /// From on foot.
    ClimbIn {
        train: TrainId,
        vehicle: usize,
    },
}

/// What the held controls did in the previous frame.
#[derive(Default)]
pub struct LeverMemory {
    /// The power lever stops at zero, and leaves it once its keys have been released.
    is_power_stopped_at_zero: bool,
    is_air_brake_held: bool,
    is_horn_held: bool,
    is_acknowledge_held: bool,
    is_pass_button_held: bool,
    is_close_button_held: bool,
    /// In the order of `HELD_BUTTONS`.
    are_buttons_held: [bool; HELD_BUTTONS.len()],
    /// On a train with notches, while a traction or electric brake key is held.
    seconds_to_next_notch: Option<f64>,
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
        // The train is held while its driver is away.
        if self.is_on_foot()
            && matches!(
                action,
                Action::EmergencyBrake
                    | Action::DirectionForward
                    | Action::DirectionReverse
                    | Action::ChangeCab
                    | Action::Couple
                    | Action::Pantograph
                    | Action::LineBreaker
                    | Action::LeftDoors
                    | Action::RightDoors
                    | Action::Headlights
                    | Action::Wipers
                    | Action::SetSpeedUp
                    | Action::SetSpeedDown
                    | Action::BrakePosition
                    | Action::ElectropneumaticBrake
                    | Action::BrakeValveNeutral
                    | Action::FieldWeakeningUp
                    | Action::FieldWeakeningDown
                    | Action::SeriesStart
                    | Action::Gear
                    | Action::Battery
                    | Action::Compressor
                    | Action::FuelPump
                    | Action::CabLight
            )
        {
            return Ok(());
        }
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
            Action::ChangeCab => return self.fade_to_other_cab(),
            Action::SetSpeedUp => return self.step_set_speed(1.0),
            Action::SetSpeedDown => return self.step_set_speed(-1.0),
            Action::LineBreaker => return self.press_line_breaker(),
            Action::BrakePosition => return self.turn_switch(control_names::BRAKE_POSITION),
            Action::ElectropneumaticBrake => {
                return self.turn_switch(control_names::ELECTROPNEUMATIC_BRAKE);
            }
            Action::BrakeValveNeutral => {
                return self.turn_switch(control_names::BRAKE_VALVE_NEUTRAL);
            }
            Action::SeriesStart => return self.turn_switch(control_names::SERIES_START),
            Action::Gear => return self.turn_switch(control_names::GEAR),
            Action::Battery => return self.turn_switch(control_names::BATTERY),
            Action::Compressor => return self.turn_switch(control_names::COMPRESSOR),
            Action::FuelPump => return self.turn_switch(control_names::FUEL_PUMP),
            Action::FieldWeakeningUp => return self.step_field_weakening(1.0),
            Action::FieldWeakeningDown => return self.step_field_weakening(-1.0),
            Action::CabLight => ControlChange {
                cab_light_on: Some(!controls.cab_light_on),
                ..Default::default()
            },
            Action::Shunting => {
                ensure!(self.current_trip.is_some(), "no trip on a route is running");
                self.panels.shunting = !self.panels.shunting;
                self.panels.traffic_map = false;
                return Ok(());
            }
            Action::Couple => return self.couple(),
            Action::Interact => return self.interact(),
            Action::NextTrip | Action::TrafficMap => {
                let has_train = self.simulation.player_train().is_some();
                ensure!(
                    has_train || self.company.is_some(),
                    "there is no train on the line"
                );
                // Without a train, there is nothing else to show.
                self.panels.traffic_map = !self.panels.traffic_map || !has_train;
                self.panels.shunting = false;
                return Ok(());
            }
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
            Action::FastForward if self.simulation.is_fast_forwarding() => {
                self.simulation.stop_fast_forward();
                return Ok(());
            }
            Action::FastForward => {
                return self
                    .simulation
                    .start_fast_forward()
                    .inspect_err(|error| self.show_refusal(error));
            }
            Action::IncreaseTraction
            | Action::IncreaseElectricBrake
            | Action::ApplyAirBrake
            | Action::ReleaseAirBrake
            | Action::HighHorn
            | Action::LowHorn
            | Action::Acknowledge
            | Action::PassClosedSignal
            | Action::Vigilance
            | Action::Sanding
            | Action::DirectBrakeApply
            | Action::DirectBrakeRelease
            | Action::QuickFilling
            | Action::Overcharge
            | Action::SandingCancel
            | Action::EngineStart
            | Action::EngineStop => {
                anyhow::bail!("this control has to be held")
            }
        };
        self.change_controls(change)
    }

    /// How black the screen is, from 0 to 1.
    pub fn fade(&self) -> f32 {
        let Some(fade) = &self.cab_fade else {
            return 0.0;
        };
        let share = fade.elapsed.as_secs_f32() / CAB_FADE_DURATION.as_secs_f32();
        if fade.pending.is_some() {
            share.min(1.0)
        } else {
            (2.0 - share).clamp(0.0, 1.0)
        }
    }

    fn fade_to_other_cab(&mut self) -> anyhow::Result<()> {
        if self.cab_fade.is_none() {
            self.simulation
                .check_cab_change()
                .inspect_err(|error| self.show_refusal(error))?;
            self.cab_fade = Some(CabFade {
                elapsed: Duration::ZERO,
                pending: Some(PendingCabChange::ChangeCab),
            });
        }
        Ok(())
    }

    /// The train stays where it is, without anything to follow.
    pub fn cancel_trip(&mut self) {
        self.simulation.cancel_trip();
    }

    pub fn take_mission(&mut self, offer: &MissionOffer) -> anyhow::Result<()> {
        ensure!(self.current_trip.is_some(), "no trip on a route is running");
        ensure!(
            self.cab_fade.is_none() && self.jump.is_none(),
            "a cab change is under way"
        );
        self.simulation
            .take_mission(offer)
            .inspect_err(|error| self.show_refusal(error))?;
        self.fast_run = None;
        Ok(())
    }

    pub fn give_up_mission(&mut self, id: MissionId) {
        self.simulation.give_up_mission(id);
        self.fast_run = None;
    }

    /// The simulation has already moved the driver: the screen starts black, and comes back.
    pub(crate) fn follow_mission_cab_change(&mut self, renderer: &mut Renderer) {
        self.let_go_of_controls();
        self.fast_run = None;
        self.sit_in_new_cab(renderer);
        self.cab_fade = Some(CabFade {
            elapsed: CAB_FADE_DURATION,
            pending: None,
        });
    }

    /// With the fade of a cab change when the plan needs one.
    pub fn start_next_trip(&mut self, plan: PlannedTrip) -> anyhow::Result<()> {
        ensure!(self.cab_fade.is_none(), "a cab change is under way");
        // Before any fade.
        if self.company.is_some() {
            let error = anyhow::anyhow!("Not in a company");
            self.show_refusal(&error);
            return Err(error);
        }
        if !plan.needs_cab_change {
            self.simulation
                .start_next_trip(plan)
                .inspect_err(|error| self.show_refusal(error))?;
            self.fast_run = None;
            return Ok(());
        }
        self.simulation
            .check_cab_change()
            .inspect_err(|error| self.show_refusal(error))?;
        self.cab_fade = Some(CabFade {
            elapsed: Duration::ZERO,
            pending: Some(PendingCabChange::NextTrip(Box::new(plan))),
        });
        Ok(())
    }

    /// At once, for the control API.
    pub fn start_next_trip_without_fade(
        &mut self,
        plan: PlannedTrip,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        self.cab_fade = None;
        let needs_cab_change = plan.needs_cab_change;
        if needs_cab_change {
            self.move_held_controls(Duration::ZERO, true);
        }
        self.simulation.start_next_trip(plan)?;
        self.fast_run = None;
        if needs_cab_change {
            self.sit_in_new_cab(renderer);
        }
        Ok(())
    }

    /// At once, for the control API and at the black of the fade.
    pub fn change_cab(&mut self, renderer: &mut Renderer) -> anyhow::Result<()> {
        self.cab_fade = None;
        self.move_held_controls(Duration::ZERO, true);
        self.simulation.change_cab()?;
        self.sit_in_new_cab(renderer);
        Ok(())
    }

    /// At once: the driver does not move.
    pub fn couple(&mut self) -> anyhow::Result<()> {
        ensure!(self.cab_fade.is_none(), "a cab change is under way");
        self.let_go_of_controls();
        self.simulation
            .couple()
            .inspect_err(|error| self.show_refusal(error))?;
        self.follow_consist_change();
        Ok(())
    }

    /// Cuts after this vehicle, counted from the front. The driver does not move.
    pub fn uncouple(&mut self, after_vehicle: usize) -> anyhow::Result<()> {
        ensure!(self.cab_fade.is_none(), "a cab change is under way");
        self.let_go_of_controls();
        self.simulation
            .uncouple(after_vehicle)
            .inspect_err(|error| self.show_refusal(error))?;
        self.follow_consist_change();
        Ok(())
    }

    pub(crate) fn let_go_of_controls(&mut self) {
        self.move_held_controls(Duration::ZERO, true);
        self.release_cab_part();
    }

    pub(crate) fn follow_consist_change(&mut self) {
        self.fast_run = None;
        // Known by vehicle number: nothing in the new order has just changed.
        self.sound.vehicles.clear();
        self.cameras.cut();
    }

    pub(crate) fn sit_in_new_cab(&mut self, renderer: &mut Renderer) {
        self.load_cab(renderer);
        self.levers = LeverMemory::default();
        // Only fails for angles out of reach.
        self.cameras.turn_head(Some(0.0), Some(0.0)).ok();
        self.cameras.zoom_cab(1.0).ok();
        self.cameras.cut();
    }

    pub(crate) fn advance_cab_fade(&mut self, elapsed: Duration, renderer: &mut Renderer) {
        let Some(mut fade) = self.cab_fade.take() else {
            return;
        };
        fade.elapsed += elapsed;
        if fade.elapsed >= CAB_FADE_DURATION
            && let Some(pending) = fade.pending.take()
        {
            let result = match pending {
                PendingCabChange::LeaveLentTrain => {
                    self.leave_lent_train();
                    Ok(())
                }
                PendingCabChange::ChangeCab => self.change_cab(renderer),
                PendingCabChange::ClimbIn { train, vehicle } => {
                    self.climb_in(train, vehicle, renderer)
                }
                PendingCabChange::NextTrip(plan) => {
                    self.start_next_trip_without_fade(*plan, renderer)
                }
            };
            if let Err(error) = result {
                log::info!("{error:#}");
                self.show_refusal(&error);
            }
            // The way back starts from black, however long the frame was.
            fade.elapsed = CAB_FADE_DURATION;
        }
        if fade.elapsed < 2 * CAB_FADE_DURATION {
            self.cab_fade = Some(fade);
        }
    }

    pub(crate) fn show_refusal(&mut self, error: &anyhow::Error) {
        self.simulation.last_refusal = Some(error.to_string());
        self.simulation.refused_at = Some(Instant::now());
    }

    /// On a train with a close button, a press sets the order on and pushes that button until the
    /// breaker is closed: only then does a press set the order off.
    fn press_line_breaker(&mut self) -> anyhow::Result<()> {
        let train = self.simulation.player_train();
        let has_close_button =
            train.is_some_and(|train| train.position(control_names::LINE_BREAKER_CLOSE).is_some());
        let is_closed = train.is_some_and(|train| {
            if has_close_button {
                train
                    .leading_vehicle()
                    .flag(value_names::LINE_BREAKER_CLOSED)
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
            train.move_control(control_names::LINE_BREAKER_CLOSE, 1.0)?;
            self.levers.is_close_button_held = true;
        }
        Ok(())
    }

    /// One step up or down. Nothing on a train without a set speed.
    fn step_set_speed(&mut self, steps: f64) -> anyhow::Result<()> {
        let Some(train) = self.simulation.player_train_mut() else {
            return Ok(());
        };
        let Some(position) = train.position(control_names::SET_SPEED) else {
            return Ok(());
        };
        let Some(ControlKind::Lever { lowest, highest }) =
            control_kind(train, control_names::SET_SPEED)
        else {
            return Ok(());
        };
        let target = ((position / SET_SPEED_STEP).round() + steps) * SET_SPEED_STEP;
        let target = target.clamp(*lowest, *highest);
        train.move_control(control_names::SET_SPEED, target)
    }

    /// To its next place, and from the last one to the first.
    fn turn_switch(&mut self, name: &str) -> anyhow::Result<()> {
        self.move_switch(name, |place, count| (place + 1.0) % count)
    }

    fn step_field_weakening(&mut self, step: f64) -> anyhow::Result<()> {
        let name = control_names::FIELD_WEAKENING;
        let has_it = |train: &Train| train.position(name).is_some();
        if self.simulation.handling == Handling::Easy
            && self.simulation.player_train().is_some_and(has_it)
        {
            let error = anyhow::anyhow!("Field weakening is automatic in easy handling");
            self.show_refusal(&error);
            return Err(error);
        }
        self.move_switch(name, |place, count| (place + step).clamp(0.0, count - 1.0))
    }

    /// `next_place` takes the present place and how many there are.
    fn move_switch(
        &mut self,
        name: &str,
        next_place: impl Fn(f64, f64) -> f64,
    ) -> anyhow::Result<()> {
        let Some(train) = self.simulation.player_train_mut() else {
            return Ok(());
        };
        let place = train.position(name);
        if let (Some(place), Some(ControlKind::Switch { positions })) =
            (place, control_kind(train, name))
        {
            let place = next_place(place, positions.len() as f64);
            return train.move_control(name, place);
        }
        let error = anyhow::anyhow!("Not on this train");
        self.show_refusal(&error);
        Err(error)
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
    /// `is_let_go` releases them all, whatever the keys say.
    pub fn move_held_controls(&mut self, elapsed: Duration, is_let_go: bool) {
        let amount = |action| {
            if is_let_go {
                0.0
            } else {
                self.input.held_amount(action, &self.settings)
            }
        };
        let mut power_direction =
            amount(Action::IncreaseTraction) - amount(Action::IncreaseElectricBrake);
        let is_applying = amount(Action::ApplyAirBrake) >= HELD_AMOUNT;
        let is_releasing = amount(Action::ReleaseAirBrake) >= HELD_AMOUNT;
        let is_high_horn_held = amount(Action::HighHorn) >= HELD_AMOUNT;
        let is_low_horn_held = amount(Action::LowHorn) >= HELD_AMOUNT;

        let is_acknowledge_held = amount(Action::Acknowledge) >= HELD_AMOUNT;
        let is_pass_button_held = amount(Action::PassClosedSignal) >= HELD_AMOUNT;
        let is_line_breaker_held = amount(Action::LineBreaker) >= HELD_AMOUNT;
        let are_buttons_held = HELD_BUTTONS.map(|(action, _)| amount(action) >= HELD_AMOUNT);
        let direct_brake_direction =
            amount(Action::DirectBrakeApply) - amount(Action::DirectBrakeRelease);

        let levers = &mut self.levers;
        let Some(train) = self.simulation.player_train_mut() else {
            return;
        };
        let mut controls = train.controls();

        let has_shared_lever = has_direct_brake_on_power_lever(train);
        if has_shared_lever && direct_brake_direction > 0.0 {
            controls.power = controls.power.min(0.0);
            power_direction = -direct_brake_direction;
            levers.is_power_stopped_at_zero = false;
        } else if has_shared_lever && direct_brake_direction < 0.0 {
            // Never into the traction.
            power_direction = if controls.power < 0.0 {
                -direct_brake_direction
            } else {
                0.0
            };
        }
        let notch_count = |name| train.leading_vehicle().number(name).unwrap_or(0.0);
        let notch_counts = (
            notch_count(value_names::TRACTION_NOTCH_COUNT),
            notch_count(value_names::BRAKE_NOTCH_COUNT),
        );
        if power_direction == 0.0 {
            levers.is_power_stopped_at_zero = false;
            levers.seconds_to_next_notch = None;
        } else if levers.is_power_stopped_at_zero {
        } else if notch_counts.0 > 0.0 {
            let direction = f64::from(power_direction.signum());
            let mut seconds = levers
                .seconds_to_next_notch
                .map_or(0.0, |seconds| seconds - elapsed.as_secs_f64());
            while seconds <= 0.0 && !levers.is_power_stopped_at_zero {
                let power = next_power_notch(controls.power, direction, notch_counts);
                levers.is_power_stopped_at_zero = controls.power != 0.0 && power == 0.0;
                controls.power = power;
                seconds += if levers.seconds_to_next_notch.is_none() {
                    NOTCH_REPEAT_DELAY
                } else {
                    1.0 / (POWER_LEVER_SPEED * notch_counts.0.max(notch_counts.1))
                };
                levers.seconds_to_next_notch = Some(seconds);
            }
            levers.seconds_to_next_notch = Some(seconds);
        } else {
            let change = f64::from(power_direction) * POWER_LEVER_SPEED * elapsed.as_secs_f64();
            let power = controls.power + change;
            if controls.power != 0.0 && controls.power * power <= 0.0 {
                controls.power = 0.0;
                levers.is_power_stopped_at_zero = true;
            } else {
                controls.power = power.clamp(-1.0, 1.0);
            }
        }

        if has_staying_handle(train) {
            // One place for each press, and it stays there.
            if (is_applying || is_releasing) && !levers.is_air_brake_held {
                controls.brake = next_brake_handle(controls.brake, is_applying);
            }
        } else if is_applying {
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
        if direct_brake_direction != 0.0
            && !has_shared_lever
            && let Some(position) = train.position(control_names::DIRECT_BRAKE)
        {
            let change = f64::from(direct_brake_direction)
                * DIRECT_BRAKE_LEVER_SPEED
                * elapsed.as_secs_f64();
            let position = (position + change).clamp(0.0, 1.0);
            if let Err(error) = train.move_control(control_names::DIRECT_BRAKE, position) {
                log::info!("{error:#}");
            }
        }
        let buttons = HELD_BUTTONS
            .iter()
            .zip(&mut levers.are_buttons_held)
            .zip(are_buttons_held)
            .map(|((&(_, name), was_held), is_held)| (name, was_held, is_held));
        let close_button = (
            control_names::LINE_BREAKER_CLOSE,
            &mut levers.is_close_button_held,
            is_close_button_held,
        );
        for (name, was_held, is_held) in buttons.chain([close_button]) {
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

fn control_kind<'a>(train: &'a Train, name: &str) -> Option<&'a ControlKind> {
    let declaration = train.leading_vehicle().systems.declaration();
    declaration
        .controls
        .iter()
        .find(|control| control.name == name)
        .map(|control| &control.kind)
}

/// The H7A valve: its handle starts at running and does not spring back.
pub(crate) fn has_staying_handle(train: &Train) -> bool {
    matches!(
        control_kind(train, control_names::AIR_BRAKE),
        Some(ControlKind::Switch { positions }) if positions.first().is_some_and(|name| name == "running")
    )
}

/// One place from a handle that stays. Applying never goes into emergency.
fn next_brake_handle(handle: BrakeHandle, is_applying: bool) -> BrakeHandle {
    match (handle, is_applying) {
        (BrakeHandle::Release, true) => BrakeHandle::Hold,
        (BrakeHandle::Hold, true) => BrakeHandle::Apply,
        (BrakeHandle::Emergency, true) => BrakeHandle::Emergency,
        (BrakeHandle::Emergency, false) => BrakeHandle::Apply,
        (BrakeHandle::Apply, true) => BrakeHandle::Apply,
        (BrakeHandle::Apply, false) => BrakeHandle::Hold,
        (BrakeHandle::Hold | BrakeHandle::Release, false) => BrakeHandle::Release,
    }
}

/// The BB 63500: the braking side of its power lever works the direct brake.
pub(crate) fn has_direct_brake_on_power_lever(train: &Train) -> bool {
    let electric_brake = value_names::ELECTRIC_BRAKE_EFFORT_NEWTONS;
    train.position(control_names::DIRECT_BRAKE).is_some()
        && train.leading_vehicle().number(electric_brake).is_none()
}

/// The power lever one notch further, `direction` being 1 towards traction and -1 towards the electric
/// brake. Only the lever counts: the camshaft follows it later, and also works for the air brake.
fn next_power_notch(power: f64, direction: f64, (traction, brake): (f64, f64)) -> f64 {
    let side = if power == 0.0 {
        direction
    } else {
        power.signum()
    };
    let count = if side > 0.0 { traction } else { brake };
    let notch = (power.abs() * count).round() + direction * side;
    if count <= 0.0 || notch <= 0.0 {
        0.0
    } else {
        side * notch.min(count) / count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_moves_the_lever_by_one_notch() {
        let next = |power, direction| next_power_notch(power, direction, (10.0, 5.0));
        assert_eq!(next(0.0, 1.0), 0.1);
        assert_eq!(next(0.4, 1.0), 0.5);
        assert_eq!(next(1.0, 1.0), 1.0);
        // Down through zero, then into the notches of the brake.
        assert_eq!(next(0.1, -1.0), 0.0);
        assert_eq!(next(0.0, -1.0), -0.2);
        assert_eq!(next(-0.4, -1.0), -0.6);
        assert_eq!(next(-0.4, 1.0), -0.2);
        assert_eq!(next_power_notch(0.0, -1.0, (10.0, 0.0)), 0.0);
    }
}
