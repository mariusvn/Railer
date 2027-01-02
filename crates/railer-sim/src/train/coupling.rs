//! Trains joined and cut, and those left without a driver.

use anyhow::{Context, ensure};
use railer_train::names::pipes::BRAKE_PIPE;
use railer_train::names::{controls as control_names, values as value_names};

use super::{Handling, StepConditions, Train, TrainId, Vehicle, VehicleId, opposite_end};
use crate::format::vehicle::VehicleEnd;
use crate::track::{Path, Track};
use crate::world::{STANDSTILL_SPEED, STEP_SECONDS, World};

/// Metres per second, above which trains are not coupled.
const LARGEST_COUPLING_SPEED: f64 = 0.5;
/// Metres between the buffers, on top of the slack of the couplers.
const COUPLING_REACH: f64 = 0.5;
/// Longer than any brake cylinder takes to fill.
const BRAKE_SETTLING_SECONDS: f64 = 60.0;

/// Where two trains meet.
struct Junction {
    /// Of the first train, the one that the other is at.
    end: VehicleEnd,
    /// The other train looks the other way, and has to be turned first.
    is_turned: bool,
    /// Under both.
    path: Path,
    /// What to add to the distances of the train ahead, along the body of the first one.
    ahead_offset: f64,
}

impl World {
    /// A train that nobody drives, held by its brakes, without a trip. It sleeps when its path is out
    /// of the area.
    pub fn add_standing_train(&mut self, id: TrainId, mut train: Train) {
        train.leave_standing();
        self.trains.insert(id, train);
        self.name_vehicles(id);
        self.settle_train(id);
    }

    /// Numbers the vehicles of a train that have none yet.
    pub fn name_vehicles(&mut self, train: TrainId) {
        let Some(train) = self.trains.get_mut(&train) else {
            return;
        };
        for vehicle in train.vehicles.iter_mut().filter(|v| v.id.is_none()) {
            vehicle.id = Some(VehicleId(self.named_vehicle_count));
            self.named_vehicle_count += 1;
        }
    }

    /// Cuts between the vehicle `after_vehicle`, counted from the front of the body, and the next
    /// one. The part with the active cab keeps `id` and loses its trip, the other one has no driver.
    /// The error is for the player.
    pub fn uncouple(
        &mut self,
        id: TrainId,
        after_vehicle: usize,
        new_id: TrainId,
    ) -> anyhow::Result<()> {
        ensure!(
            self.train(new_id).is_none(),
            "there is a train {} already",
            new_id.0
        );
        let train = self.trains.get_mut(&id).context("there is no such train")?;
        ensure!(
            after_vehicle.saturating_add(1) < train.vehicles.len(),
            "there is nothing to cut there"
        );
        ensure!(
            train
                .vehicles
                .iter()
                .all(|vehicle| vehicle.speed.abs() < STANDSTILL_SPEED),
            "the train is moving"
        );
        let other = train.split_off(after_vehicle + 1);
        self.cancel_trip(id);
        self.add_standing_train(new_id, other);
        Ok(())
    }

    /// Joins the vehicles of `other`, which has no driver, into the train `id`, which loses its trip.
    /// No vehicle moves, and the driver stays in their cab. The error is for the player.
    pub fn couple(&mut self, id: TrainId, other: TrainId) -> anyhow::Result<()> {
        let junction = self.find_junction(id, other)?;
        let mut other_train = self
            .trains
            .remove(&other)
            .context("there is no such train")?;
        self.remove_train(other);
        if junction.is_turned {
            other_train.turn();
        }
        let train = self.trains.get_mut(&id).context("there is no such train")?;
        train.absorb(other_train, junction);
        self.cancel_trip(id);
        Ok(())
    }

    /// The train that `couple` would accept now.
    pub fn coupling_candidate(&self, id: TrainId) -> Option<TrainId> {
        self.trains
            .keys()
            .copied()
            .find(|&other| self.find_junction(id, other).is_ok())
    }

    fn find_junction(&self, id: TrainId, other: TrainId) -> anyhow::Result<Junction> {
        ensure!(id != other, "a train cannot be coupled to itself");
        let train = self.trains.get(&id).context("there is no such train")?;
        let other = self.trains.get(&other).context("there is no such train")?;
        ensure!(train.has_driver(), "this train has no driver");
        ensure!(!other.has_driver(), "the other train has a driver");
        ensure!(
            [train, other]
                .iter()
                .flat_map(|train| &train.vehicles)
                .all(|vehicle| vehicle.speed.abs() <= LARGEST_COUPLING_SPEED),
            "too fast to couple"
        );
        let meet_at_either_end = |is_turned| {
            [VehicleEnd::Front, VehicleEnd::Rear]
                .into_iter()
                .find_map(|end| meet(&self.track, train, end, other, is_turned))
        };
        let junction = match meet_at_either_end(false) {
            Some(junction) => junction,
            None => {
                let junction =
                    meet_at_either_end(true).context("there is no train close enough to couple")?;
                // Nobody could tell that such a vehicle was turned.
                ensure!(
                    other
                        .vehicles
                        .iter()
                        .all(|vehicle| vehicle.cabs.is_empty() && vehicle.shape.is_symmetric()),
                    "the two trains look opposite ways"
                );
                junction
            }
        };
        Ok(junction)
    }
}

/// Whether the buffers of `other` are at this end of `train`, looking the same way as it or not.
fn meet(
    track: &Track,
    train: &Train,
    end: VehicleEnd,
    other: &Train,
    is_turned: bool,
) -> Option<Junction> {
    let (path, rear, front) = train.body_ends();
    let (mut other_path, mut other_rear, mut other_front) = other.body_ends();
    if is_turned {
        (other_rear, other_front) = (
            other_path.length() - other_front,
            other_path.length() - other_rear,
        );
        other_path = other_path.reversed();
    }
    let other_facing_end = if is_turned { end } else { opposite_end(end) };
    let slack = train.vehicles[train.end_vehicle_index(end)]
        .coupler
        .slack_metres
        + other.vehicles[other.end_vehicle_index(other_facing_end)]
            .coupler
            .slack_metres;
    let (behind, ahead) = match end {
        VehicleEnd::Front => ((&path, front), (&other_path, other_rear)),
        VehicleEnd::Rear => ((&other_path, other_front), (&path, rear)),
    };
    let (_, between) = Path::way_between(
        track,
        behind.0.run_position(track, behind.1),
        ahead.0.run_position(track, ahead.1),
        COUPLING_REACH + slack,
    )?;
    let (path, ahead_offset) = Path::joined(track, behind, &between, ahead);
    Some(Junction {
        end,
        is_turned,
        path,
        ahead_offset,
    })
}

impl Train {
    /// Its body path, with the distances of its rear and front buffers along it.
    fn body_ends(&self) -> (Path, f64, f64) {
        let front = self.vehicles[0].front_distance;
        let last = &self.vehicles[self.vehicles.len() - 1];
        let rear = last.front_distance - last.shape.length;
        (self.body_path.clone(), rear, front)
    }

    /// Of a train without a driver nor cabs: its body looks the other way, and nothing moves.
    fn turn(&mut self) {
        let path_length = self.body_path.length();
        self.vehicles.reverse();
        for vehicle in &mut self.vehicles {
            let turned = |front_distance: f64| path_length - front_distance + vehicle.shape.length;
            vehicle.front_distance = turned(vehicle.front_distance);
            vehicle.previous_front_distance = turned(vehicle.previous_front_distance);
            vehicle.speed = 0.0 - vehicle.speed;
            vehicle.driving_force = 0.0 - vehicle.driving_force;
        }
        self.body_path = self.body_path.reversed();
        self.travel_path = self.body_path.clone();
        self.leading_end = VehicleEnd::Front;
        self.connect();
    }

    /// Every brake in the freight position behind or ahead of a freight wagon, else in the
    /// passenger one: nobody has to think of it.
    pub(super) fn choose_brake_position(&mut self) {
        // A wagon neither pulls nor has doors.
        let has_freight_wagon = self.vehicles.iter().any(|vehicle| {
            !vehicle.systems.declaration().is_powered
                && vehicle.number(value_names::LEFT_DOORS).is_none()
        });
        for vehicle in &mut self.vehicles {
            // Both positions exist wherever the control does: nothing to refuse.
            let _ =
                vehicle.set_if_present(control_names::BRAKE_POSITION, f64::from(has_freight_wagon));
        }
    }

    /// Keeps the part with the leading vehicle, returns the other one.
    fn split_off(&mut self, at: usize) -> Train {
        let is_driven_from_rear_part = self.driver_vehicle >= at;
        let mut other_vehicles = self.vehicles.split_off(at);
        if is_driven_from_rear_part {
            std::mem::swap(&mut self.vehicles, &mut other_vehicles);
            self.driver_vehicle -= at;
        }
        let mut other = Train {
            body_path: self.body_path.clone(),
            travel_path: self.travel_path.clone(),
            leading_end: self.leading_end,
            driver_vehicle: 0,
            has_driver: true,
            vehicles: other_vehicles,
            pipe_joints: Vec::new(),
            line_sources: Vec::new(),
            published_lines: Vec::new(),
        };
        self.connect();
        other.connect();
        other
    }

    fn absorb(&mut self, mut other: Train, junction: Junction) {
        let ahead = match junction.end {
            VehicleEnd::Front => &mut other.vehicles,
            VehicleEnd::Rear => &mut self.vehicles,
        };
        for vehicle in ahead {
            vehicle.front_distance += junction.ahead_offset;
        }
        match junction.end {
            VehicleEnd::Front => {
                self.driver_vehicle += other.vehicles.len();
                other.vehicles.append(&mut self.vehicles);
                self.vehicles = other.vehicles;
            }
            VehicleEnd::Rear => self.vehicles.append(&mut other.vehicles),
        }
        for vehicle in &mut self.vehicles {
            vehicle.previous_front_distance = vehicle.front_distance;
        }
        self.body_path = junction.path;
        self.connect();
        self.travel_path = match self.leading_end {
            VehicleEnd::Front => self.body_path.clone(),
            VehicleEnd::Rear => self.body_path.reversed(),
        };
    }

    /// The same vehicles elsewhere, at a stand. `front_distance` is that of the front of the body.
    pub(crate) fn move_to(&mut self, body_path: Path, front_distance: f64) {
        self.lay_from(front_distance);
        self.body_path = body_path;
        self.travel_path = match self.leading_end {
            VehicleEnd::Front => self.body_path.clone(),
            VehicleEnd::Rear => self.body_path.reversed(),
        };
    }

    /// Buffers touching, at a stand.
    fn lay_from(&mut self, front_distance: f64) {
        let mut vehicle_front = front_distance;
        for vehicle in &mut self.vehicles {
            vehicle.front_distance = vehicle_front;
            vehicle.previous_front_distance = vehicle_front;
            vehicle.speed = 0.0;
            vehicle.driving_force = 0.0;
            vehicle.braking_force = 0.0;
            vehicle.rear_coupler_force = 0.0;
            vehicle_front -= vehicle.shape.length;
        }
    }

    /// Takes these vehicles out, wherever they are, into a train of their own. The others close
    /// up, their leading end staying where it is. None when it would leave either train empty.
    /// The driver's vehicle must not be one of them.
    pub(crate) fn take_vehicles(&mut self, ids: &[VehicleId]) -> Option<Train> {
        let is_taken = |vehicle: &Vehicle| vehicle.id.is_some_and(|id| ids.contains(&id));
        let taken_count = self.vehicles.iter().filter(|v| is_taken(v)).count();
        if taken_count == 0 || taken_count == self.vehicles.len() {
            return None;
        }
        let first = &self.vehicles[0];
        let last = &self.vehicles[self.vehicles.len() - 1];
        let (front, rear) = (
            first.front_distance,
            last.front_distance - last.shape.length,
        );
        self.driver_vehicle = self.vehicles[..self.driver_vehicle]
            .iter()
            .filter(|v| !is_taken(v))
            .count();
        let (taken, kept) = std::mem::take(&mut self.vehicles)
            .into_iter()
            .partition(|vehicle| is_taken(vehicle));
        self.vehicles = kept;
        self.lay_from(match self.leading_end {
            VehicleEnd::Front => front,
            VehicleEnd::Rear => rear + self.length(),
        });
        self.connect();
        let mut other = Train {
            body_path: self.body_path.clone(),
            travel_path: self.travel_path.clone(),
            leading_end: self.leading_end,
            driver_vehicle: 0,
            has_driver: true,
            vehicles: taken,
            pipe_joints: Vec::new(),
            line_sources: Vec::new(),
            published_lines: Vec::new(),
        };
        other.connect();
        Some(other)
    }

    /// The reverse of `leave_standing`: in the cab of the first powered vehicle, brakes still
    /// applied. The error is for the player.
    pub(crate) fn take_seat(&mut self, handling: Handling) -> anyhow::Result<()> {
        let index = self
            .vehicles
            .iter()
            .position(|v| v.systems.declaration().is_powered && !v.cabs.is_empty())
            .context("this train has no cab to drive from")?;
        let cabs = &self.vehicles[index].cabs;
        let is_front =
            cabs.contains(&VehicleEnd::Front) && (index == 0 || !cabs.contains(&VehicleEnd::Rear));
        self.move_driver(index, handling)?;
        self.has_driver = true;
        self.leading_end = if is_front {
            VehicleEnd::Front
        } else {
            VehicleEnd::Rear
        };
        self.travel_path = match self.leading_end {
            VehicleEnd::Front => self.body_path.clone(),
            VehicleEnd::Rear => self.body_path.reversed(),
        };
        self.end_path_here();
        for control in [
            control_names::BATTERY,
            control_names::COMPRESSOR,
            control_names::FUEL_PUMP,
        ] {
            self.vehicles[index].set_if_present(control, 1.0)?;
        }
        let mut orders = self.controls();
        orders.pantograph_raised = true;
        orders.line_breaker_closed = true;
        self.set_controls(&orders)
    }

    /// Without a driver, the brake pipe empty and the brakes applied.
    pub(crate) fn leave_standing(&mut self) {
        self.remove_driver();
        let train_length = self.length();
        for vehicle in &mut self.vehicles {
            let pipes = &vehicle.systems.declaration().pipes;
            for (pressure_bar, pipe) in vehicle.pipes_bar.iter_mut().zip(pipes) {
                if pipe.name == BRAKE_PIPE {
                    *pressure_bar = 0.0;
                }
            }
            vehicle.train_lines.fill(0.0);
            for _ in 0..(BRAKE_SETTLING_SECONDS / STEP_SECONDS) as u32 {
                vehicle.systems.step(&StepConditions {
                    speed: 0.0,
                    line_voltage_volts: 0.0,
                    is_leading: false,
                    train_length,
                    vehicle_mass_kilograms: vehicle.mass_kilograms,
                    pipes_bar: &vehicle.pipes_bar,
                    train_lines: &vehicle.train_lines,
                });
            }
        }
    }
}
