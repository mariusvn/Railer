//! Trains: vehicles in a row, all following the same path.
//!
//! The body of a train (order, positions, speeds and forces of its vehicles) has its own axis,
//! from its rear to its front. The travel is what lies ahead of the driver: the same way, or the
//! other one when the cab at the rear end leads.

mod controls;
mod coupling;
pub(crate) mod moving_parts;
mod safety_readings;
mod saved;
mod shape;
mod vehicle_systems;

pub use controls::{BrakeHandle, DriverControls, HornTone, Reverser, WiperSpeed};
pub use moving_parts::{MovingParts, PartPositions, WIPER_PLACE_COUNT};
pub use railer_train::{
    Activity, CabLamp, DrivenBy, Handling, SafetyStop, ShortText, Start, StartState,
};
pub use railer_train_parts::simple::speed_control::ON_SIGHT_SPEED;
pub use safety_readings::{SignalRepetitionState, SpeedControlState, SpeedTarget};
pub use saved::SavedTrain;
pub use shape::{BodyShape, BogieShape, VehiclePlacement, VehicleShape};
pub use vehicle_systems::{StepConditions, VehicleSystems};

use std::sync::Arc;

use anyhow::{Context, ensure};
use railer_train::names::pipes::{BRAKE_PIPE, FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use railer_train::names::{controls as control_names, values as value_names};
use railer_train::{CreatedVehicle, Value};
use railer_train_parts::simple;
use serde::{Deserialize, Serialize};

use crate::format::track::Side;
use crate::format::vehicle::{
    CouplerSettings, NumberPlace, RunningResistance, Saloon, VehicleEnd, VehicleFile, WagonLoad,
};
use crate::goods::Goods;
use crate::track::{Path, Track};
use crate::world::STANDSTILL_SPEED;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct TrainId(pub u32);

/// Of one vehicle, for as long as the world lasts. Kept through coupling and saves.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct VehicleId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum DoorState {
    /// And locked.
    Closed,
    Opening,
    Open,
    Closing,
}

pub struct Train {
    body_path: Path,
    /// `body_path`, or its reverse when the rear end leads.
    travel_path: Path,
    /// Ahead in the direction of travel.
    leading_end: VehicleEnd,
    /// Whose cab is active. Not the one at the leading end when the driver pushes.
    driver_vehicle: usize,
    has_driver: bool,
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

/// Whether two distances along two paths are the same point of the track, run the same way.
pub(crate) fn is_same_place(
    track: &Track,
    (first_path, first_distance): (&Path, f64),
    (second_path, second_distance): (&Path, f64),
) -> bool {
    let (first, first_direction) = first_path.locate(track, first_distance);
    let (second, second_direction) = second_path.locate(track, second_distance);
    first.segment == second.segment
        && first_direction == second_direction
        && (first.distance - second.distance).abs() <= 0.01
}

/// What moves as one block along the track: a wagon, or a whole articulated trainset.
pub struct Vehicle {
    /// Missing for a vehicle of the traffic: nobody asks.
    pub id: Option<VehicleId>,
    /// `VehicleFile::code`.
    pub code: Option<String>,
    pub number_place: Option<NumberPlace>,
    /// What it can carry.
    loads: Vec<WagonLoad>,
    loaded_brake_factor: f64,
    goods: Option<Goods>,
    /// As it was created, to create it the same way from a save.
    start: Start,
    pub shape: VehicleShape,
    /// Where its front stands along the body path of the train, in metres.
    pub front_distance: f64,
    /// `front_distance` one step earlier: trackside events and smooth display need both.
    pub previous_front_distance: f64,
    /// Metres per second, positive along the body path.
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
    /// Newtons, positive along the body path: traction and gradient.
    pub driving_force: f64,
    /// Newtons, against the movement: brakes and resistances. Never negative.
    pub braking_force: f64,
    /// Newtons, with the vehicle behind. Positive when it pulls, negative when the buffers push.
    pub rear_coupler_force: f64,
    /// The ends that have a driver's cab.
    pub cabs: Vec<VehicleEnd>,
    /// Where passengers go. The simulation does nothing with them.
    pub saloons: Arc<[Saloon]>,
    /// The choice of the player, while the safety systems are isolated for one step.
    isolation_to_restore: Option<f64>,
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

        let mut train = Self {
            travel_path: path.clone(),
            body_path: path,
            leading_end: VehicleEnd::Front,
            driver_vehicle: 0,
            has_driver: true,
            vehicles,
            pipe_joints: Vec::new(),
            line_sources: Vec::new(),
            published_lines: Vec::new(),
        };
        train.connect();
        Ok(train)
    }

    /// Joins the pipes and the lines of the vehicles as they are now in the list.
    fn connect(&mut self) {
        let vehicles = &self.vehicles;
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
        self.pipe_joints = pipe_joints;
        self.line_sources = line_sources;
        self.published_lines = published_lines;
        // Nothing computes it for the last one, which may have had a vehicle behind it.
        if let Some(last) = self.vehicles.last_mut() {
            last.rear_coupler_force = 0.0;
        }
        self.choose_brake_position();
    }

    pub fn length(&self) -> f64 {
        self.vehicles
            .iter()
            .map(|vehicle| vehicle.shape.length)
            .sum()
    }

    /// Along which the distances of the vehicles are measured.
    pub fn body_path(&self) -> &Path {
        &self.body_path
    }

    /// Ahead of the driver.
    pub fn travel_path(&self) -> &Path {
        &self.travel_path
    }

    pub(crate) fn body_path_and_vehicles_mut(&mut self) -> (&Path, &mut [Vehicle]) {
        (&self.body_path, &mut self.vehicles)
    }

    pub fn has_driver(&self) -> bool {
        self.has_driver
    }

    /// No cab is active any more, and the travel path ends where the train stands.
    pub fn remove_driver(&mut self) {
        self.has_driver = false;
        self.end_path_here();
    }

    pub fn leading_end(&self) -> VehicleEnd {
        self.leading_end
    }

    pub fn leading_vehicle_index(&self) -> usize {
        self.driver_vehicle
    }

    /// The vehicle at the leading end is not the driver's.
    pub fn is_pushing(&self) -> bool {
        self.end_vehicle_index(self.leading_end) != self.driver_vehicle
    }

    /// The vehicle the driver goes to, or stays in, to drive towards the other end.
    pub(crate) fn cab_change_vehicle(&self) -> Option<usize> {
        let new_end = opposite_end(self.leading_end);
        [self.end_vehicle_index(new_end), self.driver_vehicle]
            .into_iter()
            .find(|&index| self.vehicles[index].cabs.contains(&new_end))
    }

    /// The one with the active cab.
    pub fn leading_vehicle(&self) -> &Vehicle {
        &self.vehicles[self.leading_vehicle_index()]
    }

    pub fn leading_vehicle_mut(&mut self) -> &mut Vehicle {
        let index = self.leading_vehicle_index();
        &mut self.vehicles[index]
    }

    fn end_vehicle_index(&self, end: VehicleEnd) -> usize {
        match end {
            VehicleEnd::Front => 0,
            VehicleEnd::Rear => self.vehicles.len() - 1,
        }
    }

    /// The train stays where it is: only the distances along the paths change. `front_distance`
    /// is along `travel_path`.
    pub(crate) fn replace_path(&mut self, travel_path: Path, front_distance: f64) {
        let offset = front_distance - self.front_distance();
        let (body_path, body_offset) = match self.leading_end {
            VehicleEnd::Front => (travel_path.clone(), offset),
            VehicleEnd::Rear => (
                travel_path.reversed(),
                travel_path.length() - self.travel_path.length() - offset,
            ),
        };
        for vehicle in &mut self.vehicles {
            vehicle.front_distance += body_offset;
            vehicle.previous_front_distance += body_offset;
        }
        self.body_path = body_path;
        self.travel_path = travel_path;
    }

    /// Of the leading end, along the travel path.
    pub fn front_distance(&self) -> f64 {
        self.end_distance(self.leading_end, |vehicle| vehicle.front_distance)
    }

    /// `front_distance` one step earlier.
    pub fn previous_front_distance(&self) -> f64 {
        self.end_distance(self.leading_end, |vehicle| vehicle.previous_front_distance)
    }

    /// Along the travel path.
    pub fn rear_distance(&self) -> f64 {
        let rear_end = opposite_end(self.leading_end);
        self.end_distance(rear_end, |vehicle| vehicle.front_distance)
    }

    /// Of one end of the body, along the travel path.
    fn end_distance(&self, end: VehicleEnd, vehicle_front: fn(&Vehicle) -> f64) -> f64 {
        let vehicle = &self.vehicles[self.end_vehicle_index(end)];
        let body_distance = match end {
            VehicleEnd::Front => vehicle_front(vehicle),
            VehicleEnd::Rear => vehicle_front(vehicle) - vehicle.shape.length,
        };
        match self.leading_end {
            VehicleEnd::Front => body_distance,
            VehicleEnd::Rear => self.body_path.length() - body_distance,
        }
    }

    /// From the leading buffers to the first axle met there.
    pub fn front_overhang(&self) -> f64 {
        self.overhang(self.leading_end)
    }

    /// Travel distances of the first and of the last axle.
    pub fn axle_ends(&self) -> [f64; 2] {
        [
            self.front_distance() - self.front_overhang(),
            self.rear_distance() + self.overhang(opposite_end(self.leading_end)),
        ]
    }

    fn overhang(&self, end: VehicleEnd) -> f64 {
        let shape = &self.vehicles[self.end_vehicle_index(end)].shape;
        match end {
            VehicleEnd::Front => shape.axle_distances().fold(shape.length, f64::min),
            VehicleEnd::Rear => shape.length - shape.axle_distances().fold(0.0, f64::max),
        }
    }

    /// Metres per second, positive in the direction of travel.
    pub fn speed(&self) -> f64 {
        match self.leading_end {
            VehicleEnd::Front => self.leading_vehicle().speed,
            // Not a plain minus sign: a train that stands would show -0.
            VehicleEnd::Rear => 0.0 - self.leading_vehicle().speed,
        }
    }

    /// Asks the interlocking for nothing further on.
    pub(crate) fn end_path_here(&mut self) {
        self.travel_path.destination = Some(self.front_distance());
        self.travel_path.joins = None;
    }

    /// Why `change_cab` would refuse, for the player.
    pub fn check_cab_change(&self, handling: Handling) -> anyhow::Result<()> {
        ensure!(self.has_driver, "this train has no driver");
        ensure!(
            self.vehicles
                .iter()
                .all(|vehicle| vehicle.speed.abs() < STANDSTILL_SPEED),
            "the train is moving"
        );
        ensure!(
            self.cab_change_vehicle().is_some(),
            "there is no cab at the other end"
        );
        if handling == Handling::Manual {
            ensure!(
                self.position(control_names::POWER)
                    .is_none_or(|position| position == 0.0),
                "set the power to zero first"
            );
            ensure!(
                self.position(control_names::DIRECTION)
                    .is_none_or(|position| position == 1.0),
                "put the reverser in neutral first"
            );
            ensure!(
                self.position(control_names::AIR_BRAKE)
                    .is_none_or(|position| position >= 2.0),
                "apply the brake first"
            );
        }
        Ok(())
    }

    /// The driver goes to the cab at the other end, or else to the one of their vehicle that looks
    /// that way, and pushes. No vehicle moves: the travel path turns round,
    /// and asks the interlocking for nothing until a new trip. In easy handling, the train first
    /// sets its power, reverser and brake by itself. The error is for the player.
    pub fn change_cab(&mut self, handling: Handling) -> anyhow::Result<()> {
        self.check_cab_change(handling)?;
        let new_end = opposite_end(self.leading_end);
        let new_index = self
            .cab_change_vehicle()
            .context("there is no cab at the other end")?;
        self.move_driver(new_index, handling)?;
        self.leading_end = new_end;
        self.travel_path = match new_end {
            VehicleEnd::Front => self.body_path.clone(),
            VehicleEnd::Rear => self.body_path.reversed(),
        };
        self.end_path_here();
        Ok(())
    }

    /// To another cab, of the same vehicle or not. The leading end and the travel path are left to
    /// the caller.
    fn move_driver(&mut self, new_index: usize, handling: Handling) -> anyhow::Result<()> {
        let old_index = self.driver_vehicle;
        let old_vehicle = &self.vehicles[old_index];
        let position = |name: &str| {
            let systems = &old_vehicle.systems;
            systems
                .control(name)
                .map(|control| systems.position(control))
        };
        // Service, or emergency when it already was.
        let brake_position =
            position(control_names::AIR_BRAKE).map_or(2.0, |position| position.max(2.0));
        let isolation = old_vehicle
            .isolation_to_restore
            .or_else(|| position(control_names::SAFETY_ISOLATION));

        let old_vehicle = &mut self.vehicles[old_index];
        old_vehicle.end_isolation_pulse();
        old_vehicle.set_if_present(control_names::POWER, 0.0)?;
        old_vehicle.set_if_present(control_names::DIRECTION, 1.0)?;
        old_vehicle.set_if_present(control_names::AIR_BRAKE, brake_position)?;

        self.driver_vehicle = new_index;
        if old_index != new_index {
            let (ahead, behind) = self.vehicles.split_at_mut(old_index.max(new_index));
            ahead[old_index.min(new_index)]
                .systems
                .swap_train_lines(&mut behind[0].systems);
        }

        let direction = match handling {
            Handling::Easy => 2.0,
            Handling::Manual => 1.0,
        };
        let new_vehicle = &mut self.vehicles[new_index];
        new_vehicle.set_if_present(control_names::POWER, 0.0)?;
        new_vehicle.set_if_present(control_names::DIRECTION, direction)?;
        new_vehicle.set_if_present(control_names::AIR_BRAKE, brake_position)?;
        // Isolated for one step, so that the safety systems forget the previous journey.
        if let Some(control) = new_vehicle.systems.control(control_names::SAFETY_ISOLATION) {
            let present = new_vehicle.systems.position(control);
            new_vehicle.isolation_to_restore = Some(isolation.unwrap_or(present));
            new_vehicle.systems.move_control(control, 1.0)?;
        }
        Ok(())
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
        let leading = self.leading_vehicle();
        if control == control_names::SAFETY_ISOLATION && leading.isolation_to_restore.is_some() {
            return leading.isolation_to_restore;
        }
        let systems = &leading.systems;
        systems
            .control(control)
            .map(|index| systems.position(index))
    }

    /// Of a control of the leading vehicle.
    pub fn move_control(&mut self, control: &str, position: f64) -> anyhow::Result<()> {
        let leading = self.leading_vehicle_mut();
        let index = leading
            .systems
            .control(control)
            .with_context(|| format!("this train has no control {control}"))?;
        leading.systems.move_control(index, position)?;
        if control == control_names::SAFETY_ISOLATION && leading.isolation_to_restore.is_some() {
            leading.isolation_to_restore = Some(position);
            leading.systems.move_control(index, 1.0)?;
        }
        Ok(())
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
        self.leading_vehicle().systems.output().safety_stop
    }

    /// They then brake as in an emergency and cut the traction, whatever the driver does.
    pub fn is_stopped_by_safety_systems(&self) -> bool {
        self.safety_stop().is_some()
    }

    /// Why the leading vehicle just refused a control.
    pub fn take_refusal(&mut self) -> Option<String> {
        let systems = &mut self.leading_vehicle_mut().systems;
        let reason = systems.take_refusal()?;
        systems.declaration().reasons.get(reason).cloned()
    }

    /// What the leading vehicle is doing by itself, with the text of its reason.
    pub fn activity(&self) -> Option<(&str, Activity)> {
        let systems = &self.leading_vehicle().systems;
        let activity = systems.output().activity?;
        let reason = systems.declaration().reasons.get(activity.reason)?;
        Some((reason.as_str(), activity))
    }

    /// Why the leading vehicle does not pull now.
    pub fn blocked_by(&self) -> impl Iterator<Item = &str> {
        let systems = &self.leading_vehicle().systems;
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

fn opposite_end(end: VehicleEnd) -> VehicleEnd {
    match end {
        VehicleEnd::Front => VehicleEnd::Rear,
        VehicleEnd::Rear => VehicleEnd::Front,
    }
}

impl Vehicle {
    /// Such as `EAOS 142`, for life. Missing for a type without a code.
    pub fn label(&self) -> Option<String> {
        Some(format!("{} {}", self.code.as_ref()?, self.id?.0 + 100))
    }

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
        let mut vehicle = Self {
            id: None,
            code: file.code.clone(),
            number_place: file.number_place,
            loads: file.loads.clone(),
            loaded_brake_factor: file.loaded_brake_factor,
            goods: None,
            start: *start,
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
            cabs: file.cabs.clone(),
            saloons: file.saloons.as_slice().into(),
            isolation_to_restore: None,
        };
        vehicle.set_goods(file.goods)?;
        Ok(vehicle)
    }

    /// Nothing for an empty wagon, nor for what never carries any.
    pub fn goods(&self) -> Option<Goods> {
        self.goods
    }

    pub fn loads(&self) -> &[WagonLoad] {
        &self.loads
    }

    /// Takes the place of what it carried. Its mass and its brakes follow.
    pub fn set_goods(&mut self, goods: Option<Goods>) -> anyhow::Result<()> {
        let kilograms = |goods: Option<Goods>| {
            goods.map_or(Some(0.0), |goods| {
                let load = self.loads.iter().find(|load| load.goods == goods)?;
                Some(load.kilograms)
            })
        };
        let added = kilograms(goods).with_context(|| format!("it cannot carry {goods:?}"))?;
        let removed = kilograms(self.goods).unwrap_or(0.0);
        self.mass_kilograms += added - removed;
        self.goods = goods;
        Ok(())
    }

    /// Multiplies the braking force that its systems ask for.
    pub fn brake_factor(&self) -> f64 {
        self.goods.map_or(1.0, |_| self.loaded_brake_factor)
    }

    fn set_if_present(&mut self, control: &str, position: f64) -> anyhow::Result<()> {
        match self.systems.control(control) {
            Some(index) => self.systems.move_control(index, position),
            None => Ok(()),
        }
    }

    /// Once its systems have stepped.
    pub(crate) fn end_isolation_pulse(&mut self) {
        if let Some(position) = self.isolation_to_restore.take() {
            // A position that this control already had cannot be refused.
            let _ = self.set_if_present(control_names::SAFETY_ISOLATION, position);
        }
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
        // A locomotive has the control for the coaches behind it, and no doors.
        let openness = self.number(openness)?;
        Some(match is_asked_open {
            true if openness >= 1.0 => DoorState::Open,
            true => DoorState::Opening,
            false if openness <= 0.0 => DoorState::Closed,
            false => DoorState::Closing,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path as FilePath;

    use super::*;
    use crate::format::read_file;
    use crate::format::track::SegmentId;
    use crate::track::{Direction, TrackPosition};

    #[test]
    fn a_new_path_does_not_move_a_train_whose_rear_end_leads() {
        let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let track_file = content.join("routes/test_route/track.ron");
        let track = Track::new(&read_file(&track_file).unwrap()).unwrap();
        let vehicle_file: VehicleFile =
            read_file(&content.join("vehicles/articulated_test/vehicle.ron")).unwrap();
        let position = |distance| TrackPosition {
            segment: SegmentId(1),
            distance,
        };
        let path = Path::find(
            &track,
            position(0.0),
            Direction::Forward,
            &[position(100.0)],
        )
        .unwrap();
        let start = TrainStart {
            driven_by: DrivenBy::Player,
            state: StartState::Cold,
            handling: Handling::Manual,
            speed: 0.0,
            is_service_brake_applied: true,
        };
        let mut train = Train::new(path, 60.0, &[&vehicle_file], &start).unwrap();
        train.leading_end = VehicleEnd::Rear;
        train.travel_path = train.body_path.reversed();
        let place = |train: &Train| {
            let distance = train.vehicles[0].front_distance;
            train.body_path.pose_at(&track, distance).position
        };
        let place_before = place(&train);

        let mut longer_path = train.travel_path.clone();
        longer_path.extend_ahead(&track, 500.0);
        let added_behind = longer_path.extend_behind(&track, 500.0);
        let front_distance = train.front_distance() + added_behind;
        train.replace_path(longer_path, front_distance);

        assert!(place(&train).distance(place_before) < 1e-6);
        assert!((train.front_distance() - front_distance).abs() < 1e-6);
        assert_eq!(train.body_path, train.travel_path.reversed());
    }
}
