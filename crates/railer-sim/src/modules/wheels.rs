//! Wheels asked for more than the rails can take: they slip when they pull and slide when they brake.
//! The protection that eases the effort belongs to the train.

use railer_train::WheelState;

use crate::train::VehicleSystems;
use crate::world::{STEP_SECONDS, adhesion_at};

/// Share of the grip left when the wheels slip fast, and how soon it drops there, in seconds per metre.
/// Measured with a locomotive on wet rails: O. Polach, Contact of wheel and rail in computer
/// simulation, Communications 1/2001, <https://doi.org/10.26552/com.C.2001.1.11-19>.
const FAST_SLIP_GRIP: f64 = 0.5;
const GRIP_DECAY: f64 = 0.16;
/// Metres per second squared, of wheels asked for twice what a grip of 0.1 can take: they rotate with
/// 6% of the mass that rests on them.
const SLIP_ACCELERATION: f64 = 0.1 * 9.81 / 0.06;
/// Friction of sanded rails at rest. Estimated.
const SANDED_RAIL_ADHESION: f64 = 0.25;

/// Passes what the vehicle asks of its wheels to the rails. Returns the driving force, positive
/// along the path, and the braking force, never negative. `brake_factor` is that of the vehicle.
pub fn transmit(
    systems: &mut VehicleSystems,
    weight_newtons: f64,
    adhesion: f64,
    speed: f64,
    brake_factor: f64,
) -> (f64, f64) {
    let mut driving = 0.0;
    let mut braking = systems.output().track_brake_newtons;
    if systems.failure().is_some() {
        systems.wheels_mut().fill(WheelState::default());
        return (driving, braking);
    }
    for group in 0..systems.declaration().wheel_groups.len() {
        let mut effort = systems.output().wheels[group];
        effort.braking_newtons *= brake_factor;
        // Sand only ever helps.
        let sand_gain = (adhesion_at(SANDED_RAIL_ADHESION, speed) - adhesion).max(0.0);
        let grip = weight_newtons
            * systems.declaration().wheel_groups[group].mass_share
            * (adhesion + effort.sanded_share * sand_gain);
        let state = &mut systems.wheels_mut()[group];

        let pulls_with_movement = speed == 0.0 || effort.driving_newtons * speed >= 0.0;
        let pulling = effort.driving_newtons.abs();
        let demand = if pulls_with_movement {
            (pulling - effort.braking_newtons).abs()
        } else {
            pulling + effort.braking_newtons
        };
        let mut passed_share = 1.0;
        if state.slip_speed != 0.0 || demand > grip {
            let grip_share =
                FAST_SLIP_GRIP + (1.0 - FAST_SLIP_GRIP) * (-GRIP_DECAY * state.slip_speed).exp();
            let held = grip * grip_share;
            let excess = (demand - held) / grip.max(1.0);
            // A brake can lock the wheels, but not turn them backwards.
            let largest_slip = if pulls_with_movement && pulling >= effort.braking_newtons {
                f64::INFINITY
            } else {
                speed.abs()
            };
            state.slip_speed = (state.slip_speed + excess * SLIP_ACCELERATION * STEP_SECONDS)
                .clamp(0.0, largest_slip);
            if demand > 0.0 {
                passed_share = (held / demand).min(1.0);
            }
        }
        state.driving_newtons = effort.driving_newtons * passed_share;
        state.braking_newtons = effort.braking_newtons * passed_share;
        driving += state.driving_newtons;
        braking += state.braking_newtons;
    }
    (driving, braking)
}
