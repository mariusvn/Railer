//! The forces on each vehicle, taken alone: equipment, running resistance, gradient and curves.

use crate::equipment::EquipmentInput;
use crate::train::{BrakeHandle, Doors, Train};
use crate::world::{World, adhesion_at};

const GRAVITY: f64 = 9.81;
/// Curve resistance divided by weight, times the radius in metres. Standard gauge.
const CURVE_RESISTANCE_METRES: f64 = 0.75;

pub fn step(world: &mut World) {
    let World {
        track,
        trains,
        rail_adhesion,
        ..
    } = world;
    for train in trains.values_mut() {
        let mut controls = train.controls;
        if train.is_stopped_by_safety_systems() {
            controls.brake = BrakeHandle::Emergency;
        }
        if !train.are_doors_closed() {
            controls.power = controls.power.min(0.0);
        }
        let train_length = train.length();
        let reads_signals = !train.are_safety_systems_isolated;
        let Train { path, vehicles, .. } = train;
        for (index, vehicle) in vehicles.iter_mut().enumerate() {
            let weight = vehicle.mass_kilograms * GRAVITY;
            let kilometres_per_hour = vehicle.speed.abs() * 3.6;
            let grip = weight * adhesion_at(*rail_adhesion, vehicle.speed);
            let input = EquipmentInput {
                controls,
                speed: vehicle.speed,
                brake_pipe_bar: vehicle.brake_pipe_bar,
                motor_axle_grip_newtons: grip * vehicle.motor_axle_mass_share,
                trailer_axle_grip_newtons: grip * (1.0 - vehicle.motor_axle_mass_share),
                moving_door_sides: vehicle.doors.as_ref().map_or(0, Doors::moving_sides),
                train_length,
                reads_signals: reads_signals && index == 0,
            };
            vehicle.status.wheel_slip = 0.0;
            let mut driving = 0.0;
            let mut braking = 0.0;
            for equipment in &mut vehicle.equipment {
                let effort = equipment.step(&input, &mut vehicle.status);
                driving += effort.driving;
                braking += effort.braking;
            }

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
