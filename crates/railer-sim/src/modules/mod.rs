//! One file or folder per topic. A module is a function that runs once per step.

mod ai_driving;
mod brake_pipe;
pub(crate) mod contact;
mod crossings;
mod dispatching;
mod doors;
mod hand_paths;
mod level_crossings;
mod motion;
mod on_board_signalling;
mod signals;
mod vehicle_forces;
mod wheels;

use crate::world::World;

/// Run in this order. To add a module, add its line here.
pub const MODULES: &[fn(&mut World)] = &[
    dispatching::step,
    ai_driving::step,
    brake_pipe::step,
    vehicle_forces::step,
    // Before the motion, so that the brakes act against its push.
    contact::step,
    motion::step,
    doors::step,
    crossings::step,
    level_crossings::step,
    signals::step,
    // After the signals, which may have moved a switch.
    hand_paths::step,
    on_board_signalling::step,
];

#[cfg(test)]
mod tests;
