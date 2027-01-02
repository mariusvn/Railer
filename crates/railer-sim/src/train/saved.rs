//! A train as a saved game holds it: what changes from step to step. The rest comes again from the
//! files of its vehicles.

use anyhow::{Context, ensure};
use railer_train::names::controls;
use railer_train::names::pipes::{BRAKE_PIPE, RELEASED_PIPE_BAR};
use railer_train::{CreatedVehicle, Start, StartState};
use serde::{Deserialize, Serialize};

use super::vehicle_systems::SavedSystems;
use super::{MovingParts, Train, Vehicle, VehicleId};
use crate::format::vehicle::{VehicleEnd, VehicleFile};
use crate::goods::Goods;
use crate::track::Path;

/// Below the released pressure by more than this, a vehicle is started again with its brakes on.
const BRAKE_APPLIED_DROP_BAR: f64 = 0.1;

#[derive(Deserialize, Serialize)]
pub struct SavedTrain {
    body_path: Path,
    travel_path: Path,
    leading_end: VehicleEnd,
    driver_vehicle: usize,
    has_driver: bool,
    vehicles: Vec<SavedVehicle>,
}

#[derive(Deserialize, Serialize)]
struct SavedVehicle {
    id: Option<VehicleId>,
    goods: Option<Goods>,
    start: Start,
    front_distance: f64,
    previous_front_distance: f64,
    speed: f64,
    pipes_bar: Vec<f64>,
    train_lines: Vec<f64>,
    driving_force: f64,
    braking_force: f64,
    rear_coupler_force: f64,
    isolation_to_restore: Option<f64>,
    moving_parts: MovingParts,
    systems: SavedSystems,
}

impl Train {
    pub(crate) fn save(&self) -> SavedTrain {
        SavedTrain {
            body_path: self.body_path.clone(),
            travel_path: self.travel_path.clone(),
            leading_end: self.leading_end,
            driver_vehicle: self.driver_vehicle,
            has_driver: self.has_driver,
            vehicles: self
                .vehicles
                .iter()
                .map(|vehicle| SavedVehicle {
                    id: vehicle.id,
                    goods: vehicle.goods(),
                    start: vehicle.start,
                    front_distance: vehicle.front_distance,
                    previous_front_distance: vehicle.previous_front_distance,
                    speed: vehicle.speed,
                    pipes_bar: vehicle.pipes_bar.clone(),
                    train_lines: vehicle.train_lines.clone(),
                    driving_force: vehicle.driving_force,
                    braking_force: vehicle.braking_force,
                    rear_coupler_force: vehicle.rear_coupler_force,
                    isolation_to_restore: vehicle.isolation_to_restore,
                    moving_parts: vehicle.moving_parts.clone(),
                    systems: vehicle.systems.save(),
                })
                .collect(),
        }
    }

    /// `create` gives the simulation of the vehicle at this place in `vehicle_files`, as for a new
    /// train. Problems that did not prevent it, such as a vehicle started again, go to `warnings`.
    pub fn from_saved(
        saved: SavedTrain,
        vehicle_files: &[&VehicleFile],
        create: &dyn Fn(usize, &Start) -> anyhow::Result<CreatedVehicle>,
        warnings: &mut Vec<String>,
    ) -> anyhow::Result<Train> {
        ensure!(
            saved.vehicles.len() == vehicle_files.len()
                && saved.driver_vehicle < vehicle_files.len(),
            "a saved train of {} vehicles with {} vehicle files",
            saved.vehicles.len(),
            vehicle_files.len()
        );
        let travel_sign = match saved.leading_end {
            VehicleEnd::Front => 1.0,
            VehicleEnd::Rear => -1.0,
        };
        let mut vehicles = Vec::with_capacity(vehicle_files.len());
        for (index, (saved_vehicle, file)) in
            saved.vehicles.into_iter().zip(vehicle_files).enumerate()
        {
            let build = |start: &Start| {
                create(index, start)
                    .and_then(|created| {
                        Vehicle::new(file, saved_vehicle.front_distance, start, created)
                    })
                    .with_context(|| format!("vehicle {}", file.name))
            };
            let mut vehicle = build(&saved_vehicle.start)?;
            let pipe_names = saved_vehicle.systems.pipe_names();
            match vehicle.systems.restore(&saved_vehicle.systems) {
                Ok(()) => {
                    vehicle.train_lines.clone_from(&saved_vehicle.train_lines);
                    vehicle.isolation_to_restore = saved_vehicle.isolation_to_restore;
                }
                Err(reason) => {
                    warnings.push(format!(
                        "vehicle {} ({}) was started again: {reason}",
                        index + 1,
                        file.name
                    ));
                    let is_service_brake_applied = pipe_names
                        .iter()
                        .zip(&saved_vehicle.pipes_bar)
                        .any(|(name, &bar)| {
                            name == BRAKE_PIPE && bar < RELEASED_PIPE_BAR - BRAKE_APPLIED_DROP_BAR
                        });
                    vehicle = build(&Start {
                        state: StartState::Ready,
                        speed: travel_sign * saved_vehicle.speed,
                        is_service_brake_applied,
                        is_leading: saved.has_driver && index == saved.driver_vehicle,
                        ..saved_vehicle.start
                    })?;
                    vehicle.systems.move_back(&saved_vehicle.systems);
                    if let Some(position) = saved_vehicle.isolation_to_restore {
                        vehicle.set_if_present(controls::SAFETY_ISOLATION, position)?;
                    }
                }
            }
            // By name: a vehicle started again may declare other pipes.
            let pipes = &vehicle.systems.declaration().pipes;
            for (name, &bar) in pipe_names.iter().zip(&saved_vehicle.pipes_bar) {
                let pipe = pipes.iter().position(|pipe| &pipe.name == name);
                if let Some(pressure_bar) = pipe.and_then(|pipe| vehicle.pipes_bar.get_mut(pipe)) {
                    *pressure_bar = bar;
                }
            }
            vehicle.id = saved_vehicle.id;
            vehicle.set_goods(saved_vehicle.goods)?;
            vehicle.previous_front_distance = saved_vehicle.previous_front_distance;
            vehicle.speed = saved_vehicle.speed;
            vehicle.driving_force = saved_vehicle.driving_force;
            vehicle.braking_force = saved_vehicle.braking_force;
            vehicle.rear_coupler_force = saved_vehicle.rear_coupler_force;
            vehicle.moving_parts = saved_vehicle.moving_parts;
            vehicles.push(vehicle);
        }
        let mut train = Train {
            body_path: saved.body_path,
            travel_path: saved.travel_path,
            leading_end: saved.leading_end,
            driver_vehicle: saved.driver_vehicle,
            has_driver: saved.has_driver,
            vehicles,
            pipe_joints: Vec::new(),
            line_sources: Vec::new(),
            published_lines: Vec::new(),
        };
        train.connect();
        Ok(train)
    }
}
