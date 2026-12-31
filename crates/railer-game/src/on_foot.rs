//! Getting down from the cab and up again, and coupling by hand.

use std::time::Duration;

use anyhow::{Context, bail, ensure};
use glam::DVec3;
use railer_renderer::Renderer;
use railer_sim::format::vehicle::VehicleEnd;
use railer_sim::train::{BrakeHandle, Train, TrainId};
use railer_train::names::controls as control_names;

use crate::driving::{CabFade, ControlChange, PendingCabChange};
use crate::game::GameState;
use railer_play::cameras::View;
use railer_play::walking::Walker;

const STANDING_SPEED: f64 = 0.05;
/// Metres along the vehicle, from its end to the door of its cab.
const DOOR_BEHIND_END: f64 = 2.0;
/// Metres from a cab door, and from the place between two buffers.
const CAB_REACH: f64 = 3.0;
const COUPLING_REACH: f64 = 2.5;
/// Metres between the buffers of two trains that touch.
const TOUCHING_GAP: f64 = 1.5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FootAction {
    EnterCab {
        train: TrainId,
        vehicle: usize,
    },
    Couple {
        trains: [TrainId; 2],
    },
    Uncouple {
        train: TrainId,
        after_vehicle: usize,
    },
}

pub struct FootHint {
    pub action: FootAction,
    /// Such as "Climb into BB 26000".
    pub text: String,
}

impl GameState {
    pub fn is_on_foot(&self) -> bool {
        self.cameras.view() == View::OnFoot
    }

    /// The train stays the player's, held by its brakes.
    pub fn leave_cab(&mut self) -> anyhow::Result<()> {
        let result = self.get_down();
        if let Err(error) = &result {
            self.show_refusal(error);
        }
        result
    }

    fn get_down(&mut self) -> anyhow::Result<()> {
        ensure!(!self.is_on_foot(), "you are on foot already");
        ensure!(
            self.cab_fade.is_none() && self.jump.is_none(),
            "a cab change is under way"
        );
        let route = self.loaded_route.as_ref().context("no route is loaded")?;
        let train = self
            .simulation
            .player_train()
            .context("there is no train to leave")?;
        ensure!(train.speed().abs() < STANDING_SPEED, "Stop the train first");
        let end = train.leading_end();
        let distance = door_distance(train, train.leading_vehicle_index(), end);
        let track = &self.simulation.world.track;
        let pose = train.body_path().pose_at(track, distance);
        // Of the driver, who looks out of the leading end.
        let forward_sign = if end == VehicleEnd::Front { 1.0 } else { -1.0 };
        let walker = Walker::beside(
            track,
            pose.position,
            pose.orientation * DVec3::X * forward_sign,
            Some(&route.terrain),
        );
        let has_power = train.position(control_names::POWER).is_some();
        let has_brake = train.position(control_names::AIR_BRAKE).is_some();
        self.let_go_of_controls();
        // All the rest stays as the driver left it.
        let needs_brake = has_brake && !self.simulation.is_held_by_brakes();
        self.change_controls(ControlChange {
            power: has_power.then_some(0.0),
            air_brake: needs_brake.then_some(BrakeHandle::Apply),
            ..Default::default()
        })?;
        self.cameras.walk(walker);
        Ok(())
    }

    /// For the control API. Clockwise from north.
    pub fn walk_by_script(
        &mut self,
        heading_degrees: f32,
        duration: Duration,
        is_running: bool,
    ) -> anyhow::Result<()> {
        ensure!(self.is_on_foot(), "leave the cab first");
        self.cameras
            .walker_mut()
            .walk_by_script(heading_degrees, duration, is_running);
        Ok(())
    }

    /// The nearest thing that can be done from where the player stands.
    pub fn foot_hint(&self) -> Option<FootHint> {
        if !self.is_on_foot() {
            return None;
        }
        let place = self.cameras.walker().position;
        let distance_to = |point: DVec3| (point.x - place.x).hypot(point.z - place.z);
        let simulation = &self.simulation;
        let track = &simulation.world.track;
        let player = simulation.player_train_id();
        let owned = simulation.owned_trains();
        let mut choices: Vec<(f64, FootAction)> = Vec::new();
        let mut buffers: Vec<(TrainId, DVec3)> = Vec::new();
        for (&id, train) in &simulation.world.trains {
            if simulation.distance_to_train(train, place) > train.length() + CAB_REACH {
                continue;
            }
            let point = |distance| train.body_path().pose_at(track, distance).position;
            let can_be_driven = player == Some(id) || owned.contains(&id);
            for (index, vehicle) in train.vehicles.iter().enumerate() {
                let rear = vehicle.front_distance - vehicle.shape.length;
                if can_be_driven {
                    for &end in &vehicle.cabs {
                        let distance = distance_to(point(door_distance(train, index, end)));
                        if distance <= CAB_REACH {
                            let action = FootAction::EnterCab {
                                train: id,
                                vehicle: index,
                            };
                            choices.push((distance, action));
                        }
                    }
                }
                if player == Some(id) && index + 1 < train.vehicles.len() {
                    let distance = distance_to(point(rear));
                    if distance <= COUPLING_REACH {
                        let action = FootAction::Uncouple {
                            train: id,
                            after_vehicle: index,
                        };
                        choices.push((distance, action));
                    }
                }
            }
            if let (Some(first), Some(last)) = (train.vehicles.first(), train.vehicles.last()) {
                let rear = last.front_distance - last.shape.length;
                buffers.extend([first.front_distance, rear].map(|end| (id, point(end))));
            }
        }
        for (index, &(train, buffer)) in buffers.iter().enumerate() {
            for &(other, other_buffer) in &buffers[index + 1..] {
                let distance = distance_to(buffer.midpoint(other_buffer));
                if train != other
                    && buffer.distance(other_buffer) <= TOUCHING_GAP
                    && distance <= COUPLING_REACH
                {
                    let action = FootAction::Couple {
                        trains: [train, other],
                    };
                    choices.push((distance, action));
                }
            }
        }
        let (_, action) = choices
            .into_iter()
            .min_by(|first, second| first.0.total_cmp(&second.0))?;
        let text = match action {
            FootAction::EnterCab { train, .. } => {
                format!("Climb into {}", simulation.describe_train(train))
            }
            FootAction::Couple { .. } => "Couple".to_owned(),
            FootAction::Uncouple { .. } => "Uncouple".to_owned(),
        };
        Some(FootHint { action, text })
    }

    /// What the key does: what the hint says on foot, else it leaves the cab.
    pub(crate) fn interact(&mut self) -> anyhow::Result<()> {
        if !self.is_on_foot() {
            return self.leave_cab();
        }
        let Some(hint) = self.foot_hint() else {
            return Ok(());
        };
        match hint.action {
            FootAction::EnterCab { train, vehicle } => {
                if self.cab_fade.is_none() {
                    self.cab_fade = Some(CabFade {
                        elapsed: Duration::ZERO,
                        pending: Some(PendingCabChange::ClimbIn { train, vehicle }),
                    });
                }
                Ok(())
            }
            FootAction::Couple { trains } => self.couple_by_hand(trains),
            FootAction::Uncouple { after_vehicle, .. } => self.uncouple(after_vehicle),
        }
    }

    /// For the commands: only when the hint says so.
    pub(crate) fn act_on_foot(&mut self, is_asked: fn(FootAction) -> bool) -> anyhow::Result<()> {
        match self.foot_hint() {
            Some(hint) if is_asked(hint.action) => self.interact(),
            _ => Ok(()),
        }
    }

    fn couple_by_hand(&mut self, trains: [TrainId; 2]) -> anyhow::Result<()> {
        let player = self.simulation.player_train_id();
        if !trains.iter().any(|&train| player == Some(train)) {
            let error = anyhow::anyhow!("Bring your locomotive against them");
            self.show_refusal(&error);
            return Err(error);
        }
        self.couple()
    }

    /// At the black of the fade.
    pub(crate) fn climb_in(
        &mut self,
        id: TrainId,
        vehicle: usize,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        if self.simulation.player_train_id() != Some(id) {
            return self.board_train(id, renderer);
        }
        let Some(train) = self.simulation.player_train() else {
            bail!("there is no train to drive");
        };
        let place = self.cameras.walker().position;
        let track = &self.simulation.world.track;
        let distance_to_door = |end| {
            let distance = door_distance(train, vehicle, end);
            train
                .body_path()
                .pose_at(track, distance)
                .position
                .distance(place)
        };
        let end = train
            .vehicles
            .get(vehicle)
            .context("there is no such vehicle")?
            .cabs
            .iter()
            .copied()
            .min_by(|&first, &second| distance_to_door(first).total_cmp(&distance_to_door(second)))
            .context("this vehicle has no cab")?;
        if end != train.leading_end() {
            self.change_cab(renderer)?;
        }
        self.cameras.select(View::Cab);
        Ok(())
    }
}

/// Along the body path.
fn door_distance(train: &Train, vehicle: usize, end: VehicleEnd) -> f64 {
    let vehicle = &train.vehicles[vehicle];
    match end {
        VehicleEnd::Front => vehicle.front_distance - DOOR_BEHIND_END,
        VehicleEnd::Rear => vehicle.front_distance - vehicle.shape.length + DOOR_BEHIND_END,
    }
}
