//! The forces on each vehicle, taken alone: its systems and wheels, running resistance, gradient and
//! curves.

use super::wheels;
use crate::format::vehicle::VehicleEnd;
use crate::train::StepConditions;
use crate::world::{World, adhesion_at};

const GRAVITY: f64 = 9.81;
/// Curve resistance divided by weight, times the radius in metres. Standard gauge.
const CURVE_RESISTANCE_METRES: f64 = 0.75;

pub fn step(world: &mut World) {
    let World {
        track,
        trains,
        rail_adhesion,
        line_voltage_volts,
        ..
    } = world;
    for train in trains.values_mut() {
        train.pass_train_lines();
        let train_length = train.length();
        let leading_index = train.leading_vehicle_index();
        let has_driver = train.has_driver();
        // Systems and wheels work in the direction of travel, the rest along the body.
        let travel_sign = match train.leading_end() {
            VehicleEnd::Front => 1.0,
            VehicleEnd::Rear => -1.0,
        };
        let (body_path, vehicles) = train.body_path_and_vehicles_mut();
        for (index, vehicle) in vehicles.iter_mut().enumerate() {
            let travel_speed = travel_sign * vehicle.speed;
            vehicle.systems.step(&StepConditions {
                speed: travel_speed,
                line_voltage_volts: *line_voltage_volts,
                is_leading: has_driver && index == leading_index,
                train_length,
                vehicle_mass_kilograms: vehicle.mass_kilograms,
                pipes_bar: &vehicle.pipes_bar,
                train_lines: &vehicle.train_lines,
            });
            vehicle.end_isolation_pulse();
            let weight = vehicle.mass_kilograms * GRAVITY;
            let kilometres_per_hour = vehicle.speed.abs() * 3.6;
            let brake_factor = vehicle.brake_factor();
            let (driving, braking) = wheels::transmit(
                &mut vehicle.systems,
                weight,
                adhesion_at(*rail_adhesion, travel_speed),
                travel_speed,
                brake_factor,
            );

            let mut gradient = 0.0;
            let mut curvature = 0.0;
            for bogie in &vehicle.shape.bogies {
                let distance = vehicle.front_distance - bogie.pivot_distance;
                gradient += body_path.gradient_at(track, distance);
                curvature += body_path.curvature_at(track, distance).abs();
            }
            let bogie_count = vehicle.shape.bogies.len() as f64;
            let resistance = &vehicle.running_resistance;
            let tonnes = vehicle.mass_kilograms / 1000.0;

            vehicle.driving_force = travel_sign * driving - weight * gradient / bogie_count;
            vehicle.braking_force = braking
                + tonnes
                    * (resistance.constant_per_tonne
                        + resistance.linear_per_tonne * kilometres_per_hour)
                + resistance.quadratic * kilometres_per_hour.powi(2)
                + weight * CURVE_RESISTANCE_METRES * curvature / bogie_count;
        }
    }
}
