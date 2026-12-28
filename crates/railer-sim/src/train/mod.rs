//! Trains: vehicles in a row, all following the same path.

mod controls;
mod moving_parts;
mod safety_readings;
mod shape;
mod vehicle_systems;

pub use controls::{BrakeHandle, DriverControls, HornTone, Reverser, WiperSpeed};
pub use moving_parts::{MovingParts, PartPositions, WIPER_PLACE_COUNT};
pub use railer_train::{
    Activity, CabLamp, DrivenBy, Handling, SafetyStop, ShortText, Start, StartState,
};
pub use railer_train_parts::simple::speed_control::ON_SIGHT_SPEED;
pub use safety_readings::{SignalRepetitionState, SpeedControlState, SpeedTarget};
pub use shape::{BodyShape, BogieShape, VehiclePlacement, VehicleShape};
pub use vehicle_systems::{StepConditions, VehicleSystems};

use anyhow::{Context, ensure};
use railer_train::names::pipes::{BRAKE_PIPE, FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use railer_train::names::{controls as control_names, values as value_names};
use railer_train::{CreatedVehicle, Value};
use railer_train_parts::simple;
use serde::Serialize;

use crate::format::track::Side;
use crate::format::vehicle::{CouplerSettings, RunningResistance, VehicleFile};
use crate::track::Path;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct TrainId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum DoorState {
    /// And locked.
    Closed,
    Opening,
    Open,
    Closing,
}

pub struct Train {
    pub path: Path,
    /// From the front of the train to its rear.
    pub vehicles: Vec<Vehicle>,
    /// Front to rear.
    pub(crate) pipe_joints: Vec<PipeJoint>,
    /// Per vehicle and line, the others on the same wire, as vehicle and line.
    line_sources: Vec<Vec<Vec<(usize, usize)>>>,
    /// What each vehicle published at the previous step.
    published_lines: Vec<Vec<f64>>,
}

/// A pipe of one name, between a vehicle and the one behind it.
pub(crate) struct PipeJoint {
    pub front_vehicle: usize,
    pub front_pipe: usize,
    pub rear_pipe: usize,
    pub front_volume_litres: f64,
    pub rear_volume_litres: f64,
    pub is_brake_pipe: bool,
}

/// What the game asks for when it creates a train.
#[derive(Clone, Copy, Debug)]
pub struct TrainStart {
    pub driven_by: DrivenBy,
    pub state: StartState,
    pub handling: Handling,
    /// Metres per second, positive along the path.
    pub speed: f64,
    pub is_service_brake_applied: bool,
}

/// What moves as one block along the track: a wagon, or a whole articulated trainset.
pub struct Vehicle {
    pub shape: VehicleShape,
    /// Where its front stands along the path of the train, in metres.
    pub front_distance: f64,
    /// `front_distance` one step earlier: trackside events and smooth display need both.
    pub previous_front_distance: f64,
    /// Metres per second, positive along the path.
    pub speed: f64,
    /// Payload included.
    pub mass_kilograms: f64,
    pub rotating_mass_factor: f64,
    pub motor_axle_mass_share: f64,
    pub running_resistance: RunningResistance,
    pub coupler: CouplerSettings,
    pub systems: VehicleSystems,
    pub moving_parts: MovingParts,
    /// One per declared pipe.
    pub pipes_bar: Vec<f64>,
    /// What it receives from the other vehicles, one per declared line.
    pub(crate) train_lines: Vec<f64>,
    /// Newtons, positive along the path: traction and gradient.
    pub driving_force: f64,
    /// Newtons, against the movement: brakes and resistances. Never negative.
    pub braking_force: f64,
    /// Newtons, with the vehicle behind. Positive when it pulls, negative when the buffers push.
    pub rear_coupler_force: f64,
}

impl Train {
    /// Buffers touching.
    pub fn new(
        path: Path,
        front_distance: f64,
        vehicle_files: &[&VehicleFile],
        start: &TrainStart,
    ) -> anyhow::Result<Self> {
        Self::with_simulations(
            path,
            front_distance,
            vehicle_files,
            start,
            &|index, start: &Start| {
                Ok(simple::create(
                    &vehicle_files[index].simple_settings(),
                    start,
                ))
            },
        )
    }

    /// `create` gives the simulation of the vehicle at this place in `vehicle_files`.
    pub fn with_simulations(
        path: Path,
        front_distance: f64,
        vehicle_files: &[&VehicleFile],
        start: &TrainStart,
        create: &dyn Fn(usize, &Start) -> anyhow::Result<CreatedVehicle>,
    ) -> anyhow::Result<Self> {
        let length: f64 = vehicle_files.iter().map(|file| file.shape.length).sum();
        ensure!(
            front_distance <= path.length() && front_distance >= length,
            "a train of {length} m with its front at {front_distance} m does not fit on a path of {} m",
            path.length()
        );
        let mut vehicle_front = front_distance;
        let vehicles = vehicle_files
            .iter()
            .enumerate()
            .map(|(index, file)| {
                let vehicle_start = Start {
                    driven_by: start.driven_by,
                    state: start.state,
                    speed: start.speed,
                    is_service_brake_applied: start.is_service_brake_applied,
                    is_leading: index == 0,
                    handling: start.handling,
                };
                let vehicle = create(index, &vehicle_start)
                    .and_then(|created| Vehicle::new(file, vehicle_front, &vehicle_start, created));
                vehicle_front -= file.shape.length;
                vehicle.with_context(|| format!("vehicle {}", file.name))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;

        let mut pipe_joints = Vec::new();
        for (front_vehicle, pair) in vehicles.windows(2).enumerate() {
            let rear_pipes = &pair[1].systems.declaration().pipes;
            for (front_pipe, front) in pair[0].systems.declaration().pipes.iter().enumerate() {
                let rear = rear_pipes.iter().position(|pipe| pipe.name == front.name);
                if let Some(rear_pipe) = rear {
                    pipe_joints.push(PipeJoint {
                        front_vehicle,
                        front_pipe,
                        rear_pipe,
                        front_volume_litres: front.volume_litres,
                        rear_volume_litres: rear_pipes[rear_pipe].volume_litres,
                        is_brake_pipe: front.name == BRAKE_PIPE,
                    });
                }
            }
        }

        let line_sources = vehicles
            .iter()
            .enumerate()
            .map(|(index, vehicle)| {
                let names = &vehicle.systems.declaration().train_lines;
                names
                    .iter()
                    .map(|name| {
                        let source = |other: usize| {
                            let lines = &vehicles[other].systems.declaration().train_lines;
                            let line = lines.iter().position(|line| line == name)?;
                            Some((other, line))
                        };
                        // Up to the first vehicle without the line, on each side.
                        let ahead = (0..index).rev().map_while(source);
                        let behind = (index + 1..vehicles.len()).map_while(source);
                        ahead.chain(behind).collect()
                    })
                    .collect()
            })
            .collect();
        let published_lines = vehicles
            .iter()
            .map(|vehicle| vehicle.systems.output().train_lines.clone())
            .collect();
        Ok(Self {
            path,
            vehicles,
            pipe_joints,
            line_sources,
            published_lines,
        })
    }

    pub fn length(&self) -> f64 {
        self.vehicles
            .iter()
            .map(|vehicle| vehicle.shape.length)
            .sum()
    }

    /// Along the path.
    pub fn front_distance(&self) -> f64 {
        self.vehicles[0].front_distance
    }

    pub fn rear_distance(&self) -> f64 {
        let last_vehicle = &self.vehicles[self.vehicles.len() - 1];
        last_vehicle.front_distance - last_vehicle.shape.length
    }

    /// Metres per second, positive along the path.
    pub fn speed(&self) -> f64 {
        self.vehicles[0].speed
    }

    /// Of the leading vehicle, with the default for what it lacks.
    pub fn controls(&self) -> DriverControls {
        DriverControls::from_positions(|name| self.position(name))
    }

    /// Moves those that differ. Those that the leading vehicle lacks are left out.
    pub fn set_controls(&mut self, controls: &DriverControls) -> anyhow::Result<()> {
        for (name, position) in controls.positions() {
            if self
                .position(name)
                .is_some_and(|present| present != position)
            {
                self.move_control(name, position)?;
            }
        }
        Ok(())
    }

    /// Of a control of the leading vehicle.
    pub fn position(&self, control: &str) -> Option<f64> {
        let systems = &self.vehicles[0].systems;
        systems
            .control(control)
            .map(|index| systems.position(index))
    }

    /// Of a control of the leading vehicle.
    pub fn move_control(&mut self, control: &str, position: f64) -> anyhow::Result<()> {
        let systems = &mut self.vehicles[0].systems;
        let index = systems
            .control(control)
            .with_context(|| format!("this train has no control {control}"))?;
        systems.move_control(index, position)
    }

    /// Of the whole train: its doors move together. Missing when it has none.
    pub fn door_state(&self, side: Side) -> Option<DoorState> {
        self.vehicles
            .iter()
            .find_map(|vehicle| vehicle.door_state(side))
    }

    pub fn are_doors_closed(&self) -> bool {
        self.vehicles.iter().all(|vehicle| {
            [Side::Left, Side::Right].into_iter().all(|side| {
                vehicle
                    .door_state(side)
                    .is_none_or(|state| state == DoorState::Closed)
            })
        })
    }

    /// Why the leading vehicle brakes by itself.
    pub fn safety_stop(&self) -> Option<SafetyStop> {
        self.vehicles[0].systems.output().safety_stop
    }

    /// They then brake as in an emergency and cut the traction, whatever the driver does.
    pub fn is_stopped_by_safety_systems(&self) -> bool {
        self.safety_stop().is_some()
    }

    /// Why the leading vehicle just refused a control.
    pub fn take_refusal(&mut self) -> Option<String> {
        let systems = &mut self.vehicles[0].systems;
        let reason = systems.take_refusal()?;
        systems.declaration().reasons.get(reason).cloned()
    }

    /// What the leading vehicle is doing by itself, with the text of its reason.
    pub fn activity(&self) -> Option<(&str, Activity)> {
        let systems = &self.vehicles[0].systems;
        let activity = systems.output().activity?;
        let reason = systems.declaration().reasons.get(activity.reason)?;
        Some((reason.as_str(), activity))
    }

    /// Why the leading vehicle does not pull now.
    pub fn blocked_by(&self) -> impl Iterator<Item = &str> {
        let systems = &self.vehicles[0].systems;
        let reasons = systems.declaration().reasons.iter();
        reasons
            .zip(&systems.output().blocked_by)
            .filter(|&(_, &is_blocked)| is_blocked)
            .map(|(reason, _)| reason.as_str())
    }

    /// Before the vehicles step, so that their order does not matter.
    pub(crate) fn pass_train_lines(&mut self) {
        for (published, vehicle) in self.published_lines.iter_mut().zip(&self.vehicles) {
            published.clear();
            published.extend_from_slice(&vehicle.systems.output().train_lines);
        }
        for (vehicle, line_sources) in self.vehicles.iter_mut().zip(&self.line_sources) {
            for (received, sources) in vehicle.train_lines.iter_mut().zip(line_sources) {
                *received = sources
                    .iter()
                    .filter_map(|&(other, line)| self.published_lines[other].get(line))
                    .fold(0.0_f64, |largest, &value| {
                        if value.abs() > largest.abs() {
                            value
                        } else {
                            largest
                        }
                    });
            }
        }
    }
}

impl Vehicle {
    fn new(
        file: &VehicleFile,
        front_distance: f64,
        start: &Start,
        created: CreatedVehicle,
    ) -> anyhow::Result<Self> {
        let systems = VehicleSystems::new(created)?;
        file.check_animation_values(systems.declaration())?;
        let brake_pipe_bar = if start.is_service_brake_applied {
            FULL_SERVICE_PIPE_BAR
        } else {
            RELEASED_PIPE_BAR
        };
        let pipes_bar = systems
            .declaration()
            .pipes
            .iter()
            .map(|pipe| {
                if pipe.name == BRAKE_PIPE {
                    return brake_pipe_bar;
                }
                let value = systems.value(&format!("{}_bar", pipe.name));
                match value.map(|index| systems.read(index)) {
                    Some(Value::Number(bar)) => bar,
                    _ => 0.0,
                }
            })
            .collect();
        let train_lines = vec![0.0; systems.declaration().train_lines.len()];
        let mut moving_parts = MovingParts::default();
        moving_parts.settle(systems.published_parts());
        Ok(Self {
            shape: file.shape.clone(),
            front_distance,
            previous_front_distance: front_distance,
            speed: start.speed,
            mass_kilograms: file.empty_mass_kilograms + file.payload_kilograms,
            rotating_mass_factor: file.rotating_mass_factor,
            motor_axle_mass_share: file.motor_axle_mass_share,
            running_resistance: file.running_resistance.clone(),
            coupler: file.coupler.clone(),
            systems,
            moving_parts,
            pipes_bar,
            train_lines,
            driving_force: 0.0,
            braking_force: 0.0,
            rear_coupler_force: 0.0,
        })
    }

    pub fn pipe_bar(&self, name: &str) -> Option<f64> {
        let pipes = &self.systems.declaration().pipes;
        let index = pipes.iter().position(|pipe| pipe.name == name)?;
        self.pipes_bar.get(index).copied()
    }

    /// 0 without a brake pipe.
    pub fn brake_pipe_bar(&self) -> f64 {
        self.pipe_bar(BRAKE_PIPE).unwrap_or(0.0)
    }

    /// Kilograms to accelerate, rotating parts included.
    pub fn moving_mass(&self) -> f64 {
        self.mass_kilograms * self.rotating_mass_factor
    }

    /// `progress` goes from 0, the previous step, to 1, the current one.
    pub fn interpolated_front_distance(&self, progress: f64) -> f64 {
        self.previous_front_distance
            + (self.front_distance - self.previous_front_distance) * progress
    }

    pub fn number(&self, value: &str) -> Option<f64> {
        match self.read(value) {
            Value::Number(number) => Some(number),
            _ => None,
        }
    }

    /// False when missing.
    pub fn flag(&self, value: &str) -> bool {
        self.read(value) == Value::Flag(true)
    }

    /// Off when missing.
    pub fn lamp(&self, value: &str) -> CabLamp {
        match self.read(value) {
            Value::Lamp(lamp) => lamp,
            _ => CabLamp::Off,
        }
    }

    pub fn text(&self, value: &str) -> Option<ShortText> {
        match self.read(value) {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    fn read(&self, value: &str) -> Value {
        self.systems
            .value(value)
            .map_or(Value::Missing, |index| self.systems.read(index))
    }

    fn door_state(&self, side: Side) -> Option<DoorState> {
        let (control, openness) = match side {
            Side::Left => (control_names::DOORS_LEFT, value_names::LEFT_DOORS),
            Side::Right => (control_names::DOORS_RIGHT, value_names::RIGHT_DOORS),
        };
        let is_asked_open = self.systems.position(self.systems.control(control)?) == 1.0;
        let openness = self.number(openness).unwrap_or_default();
        Some(match is_asked_open {
            true if openness >= 1.0 => DoorState::Open,
            true => DoorState::Opening,
            false if openness <= 0.0 => DoorState::Closed,
            false => DoorState::Closing,
        })
    }
}
