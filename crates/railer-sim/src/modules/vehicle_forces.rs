//! The forces on each vehicle, taken alone: its systems and wheels, running resistance, gradient and
//! curves.

use super::wheels;
use crate::train::{StepConditions, Train};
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
        let Train { path, vehicles, .. } = train;
        for (index, vehicle) in vehicles.iter_mut().enumerate() {
            vehicle.systems.step(&StepConditions {
                speed: vehicle.speed,
                line_voltage_volts: *line_voltage_volts,
                is_leading: index == 0,
                train_length,
                vehicle_mass_kilograms: vehicle.mass_kilograms,
                pipes_bar: &vehicle.pipes_bar,
                train_lines: &vehicle.train_lines,
            });
            let weight = vehicle.mass_kilograms * GRAVITY;
            let kilometres_per_hour = vehicle.speed.abs() * 3.6;
            let (driving, braking) = wheels::transmit(
                &mut vehicle.systems,
                weight,
                adhesion_at(*rail_adhesion, vehicle.speed),
                vehicle.speed,
            );

            let mut gradient = 0.0;
            let mut curvature = 0.0;
            for bogie in &vehicle.shape.bogies {
                let distance = vehicle.front_distance - bogie.pivot_distance;
                gradient += path.gradient_at(track, distance);
                curvature += path.curvature_at(track, distance).abs();
            }
            let bogie_count = vehicle.shape.bogies.len() as f64;
            let resistance = &vehicle.running_resistance;
            let tonnes = vehicle.mass_kilograms / 1000.0;

            vehicle.driving_force = driving - weight * gradient / bogie_count;
            vehicle.braking_force = braking
                + tonnes
                    * (resistance.constant_per_tonne
                        + resistance.linear_per_tonne * kilometres_per_hour)
                + resistance.quadratic * kilometres_per_hour.powi(2)
                + weight * CURVE_RESISTANCE_METRES * curvature / bogie_count;
        }
    }
}
