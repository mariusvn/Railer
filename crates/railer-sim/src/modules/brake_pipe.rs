//! What opens each section of the pipes, and how the air goes from vehicle to vehicle: a pressure
//! wave in the brake pipe, a balance in the others.

use crate::train::{PipeJoint, Train, Vehicle};
use crate::world::{STEP_SECONDS, World};

/// Metres per second.
const PRESSURE_WAVE_SPEED: f64 = 250.0;

pub fn step(world: &mut World) {
    for train in world.trains.values_mut() {
        // The one that feeds the brake pipe: its pressure goes away from it, both ways.
        let driver_vehicle = train.leading_vehicle_index();
        let Train {
            vehicles,
            pipe_joints,
            ..
        } = train;
        for vehicle in vehicles.iter_mut() {
            // What the vehicle asked at the previous step.
            let flows = &vehicle.systems.output().pipe_flows;
            for (pressure_bar, flow) in vehicle.pipes_bar.iter_mut().zip(flows) {
                let opened_share = -(-STEP_SECONDS * flow.rate_per_second).exp_m1();
                *pressure_bar += (flow.source_bar - *pressure_bar) * opened_share;
            }
        }

        let first_behind =
            pipe_joints.partition_point(|joint| joint.front_vehicle < driver_vehicle);
        let (joints_ahead, joints_behind) = pipe_joints.split_at(first_behind);
        let away_from_driver = joints_behind.iter().chain(joints_ahead.iter().rev());
        for joint in away_from_driver.clone() {
            let joined = JoinedSections::of(vehicles, joint, driver_vehicle);
            let caught_up_share = wave_share(joined.far_length);
            if joint.is_brake_pipe {
                *joined.far_bar += (*joined.near_bar - *joined.far_bar) * caught_up_share;
            } else {
                let balance_bar = (*joined.near_bar * joined.near_volume_litres
                    + *joined.far_bar * joined.far_volume_litres)
                    / (joined.near_volume_litres + joined.far_volume_litres);
                *joined.near_bar += (balance_bar - *joined.near_bar) * caught_up_share;
                *joined.far_bar += (balance_bar - *joined.far_bar) * caught_up_share;
            }
        }

        // A drop of the brake pipe also goes towards the driver.
        for joint in away_from_driver.rev().filter(|joint| joint.is_brake_pipe) {
            let joined = JoinedSections::of(vehicles, joint, driver_vehicle);
            if *joined.far_bar < *joined.near_bar {
                *joined.near_bar +=
                    (*joined.far_bar - *joined.near_bar) * wave_share(joined.near_length);
            }
        }
    }
}

/// Both sides of a joint: the near one is that of the driver.
struct JoinedSections<'a> {
    near_bar: &'a mut f64,
    far_bar: &'a mut f64,
    near_volume_litres: f64,
    far_volume_litres: f64,
    near_length: f64,
    far_length: f64,
}

impl<'a> JoinedSections<'a> {
    fn of(vehicles: &'a mut [Vehicle], joint: &PipeJoint, driver_vehicle: usize) -> Self {
        let (ahead, behind) = vehicles.split_at_mut(joint.front_vehicle + 1);
        let front = &mut ahead[joint.front_vehicle];
        let rear = &mut behind[0];
        let front = (
            front.shape.length,
            joint.front_volume_litres,
            &mut front.pipes_bar[joint.front_pipe],
        );
        let rear = (
            rear.shape.length,
            joint.rear_volume_litres,
            &mut rear.pipes_bar[joint.rear_pipe],
        );
        let (near, far) = if joint.front_vehicle >= driver_vehicle {
            (front, rear)
        } else {
            (rear, front)
        };
        Self {
            near_length: near.0,
            far_length: far.0,
            near_volume_litres: near.1,
            far_volume_litres: far.1,
            near_bar: near.2,
            far_bar: far.2,
        }
    }
}

/// What a section catches up in one step.
fn wave_share(length: f64) -> f64 {
    let delay_seconds = length / PRESSURE_WAVE_SPEED;
    -(-STEP_SECONDS / delay_seconds).exp_m1()
}
