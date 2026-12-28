//! What opens each section of the pipes, and how the air goes from vehicle to vehicle: a pressure
//! wave in the brake pipe, a balance in the others.

use crate::train::Train;
use crate::world::{STEP_SECONDS, World};

/// Metres per second.
const PRESSURE_WAVE_SPEED: f64 = 250.0;

pub fn step(world: &mut World) {
    for Train {
        vehicles,
        pipe_joints,
        ..
    } in world.trains.values_mut()
    {
        for vehicle in vehicles.iter_mut() {
            // What the vehicle asked at the previous step.
            let flows = &vehicle.systems.output().pipe_flows;
            for (pressure_bar, flow) in vehicle.pipes_bar.iter_mut().zip(flows) {
                let opened_share = -(-STEP_SECONDS * flow.rate_per_second).exp_m1();
                *pressure_bar += (flow.source_bar - *pressure_bar) * opened_share;
            }
        }

        // From front to rear.
        for joint in pipe_joints.iter() {
            let (ahead, behind) = vehicles.split_at_mut(joint.front_vehicle + 1);
            let caught_up_share = wave_share(behind[0].shape.length);
            let front_bar = &mut ahead[joint.front_vehicle].pipes_bar[joint.front_pipe];
            let rear_bar = &mut behind[0].pipes_bar[joint.rear_pipe];
            if joint.is_brake_pipe {
                *rear_bar += (*front_bar - *rear_bar) * caught_up_share;
            } else {
                let balance_bar = (*front_bar * joint.front_volume_litres
                    + *rear_bar * joint.rear_volume_litres)
                    / (joint.front_volume_litres + joint.rear_volume_litres);
                *front_bar += (balance_bar - *front_bar) * caught_up_share;
                *rear_bar += (balance_bar - *rear_bar) * caught_up_share;
            }
        }

        // A drop of the brake pipe also goes towards the front.
        for joint in pipe_joints.iter().rev().filter(|joint| joint.is_brake_pipe) {
            let (ahead, behind) = vehicles.split_at_mut(joint.front_vehicle + 1);
            let rear_bar = behind[0].pipes_bar[joint.rear_pipe];
            let front = &mut ahead[joint.front_vehicle];
            let caught_up_share = wave_share(front.shape.length);
            let front_bar = &mut front.pipes_bar[joint.front_pipe];
            if rear_bar < *front_bar {
                *front_bar += (rear_bar - *front_bar) * caught_up_share;
            }
        }
    }
}

/// What a section catches up in one step.
fn wave_share(length: f64) -> f64 {
    let delay_seconds = length / PRESSURE_WAVE_SPEED;
    -(-STEP_SECONDS / delay_seconds).exp_m1()
}
