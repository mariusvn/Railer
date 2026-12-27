//! The driver's brake valve, the emergency valve of the safety systems, and the pressure wave they
//! send down the train.

use crate::equipment::air_brake::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use crate::equipment::approach;
use crate::train::BrakeHandle;
use crate::world::{STEP_SECONDS, World};

/// Calibrated on the full service stops of docs/vehicles/z27500.md.
const APPLICATION_BAR_PER_SECOND: f64 = 0.25;
/// Estimated, like the emergency rate.
const RELEASE_BAR_PER_SECOND: f64 = 0.5;
const EMERGENCY_BAR_PER_SECOND: f64 = 5.0;
/// Metres per second.
const PRESSURE_WAVE_SPEED: f64 = 250.0;

pub fn step(world: &mut World) {
    for train in world.trains.values_mut() {
        let reservoir_bar = train.equalising_reservoir_bar;
        let brake = if train.is_stopped_by_safety_systems() {
            BrakeHandle::Emergency
        } else {
            train.controls.brake
        };
        let (target_bar, bar_per_second) = match brake {
            BrakeHandle::Release => (RELEASED_PIPE_BAR, RELEASE_BAR_PER_SECOND),
            BrakeHandle::Hold => (reservoir_bar, 0.0),
            // After an emergency the pressure is already lower, and must not rise.
            BrakeHandle::Apply => (
                reservoir_bar.min(FULL_SERVICE_PIPE_BAR),
                APPLICATION_BAR_PER_SECOND,
            ),
            BrakeHandle::Emergency => (0.0, EMERGENCY_BAR_PER_SECOND),
        };
        train.equalising_reservoir_bar =
            approach(reservoir_bar, target_bar, bar_per_second * STEP_SECONDS);

        let mut pressure_ahead_bar = train.equalising_reservoir_bar;
        for vehicle in &mut train.vehicles {
            let delay_seconds = vehicle.shape.length / PRESSURE_WAVE_SPEED;
            let caught_up_share = -(-STEP_SECONDS / delay_seconds).exp_m1();
            vehicle.brake_pipe_bar +=
                (pressure_ahead_bar - vehicle.brake_pipe_bar) * caught_up_share;
            pressure_ahead_bar = vehicle.brake_pipe_bar;
        }
    }
}
