//! One file or folder per topic. A module is a function that runs once per step.

mod brake_pipe;
mod crossings;
mod doors;
mod level_crossings;
mod motion;
mod on_board_signalling;
mod signals;
mod vehicle_forces;

use crate::world::World;

/// Run in this order. To add a module, add its line here.
pub const MODULES: &[fn(&mut World)] = &[
    doors::step,
    brake_pipe::step,
    vehicle_forces::step,
    motion::step,
    crossings::step,
    level_crossings::step,
    signals::step,
    on_board_signalling::step,
];

#[cfg(test)]
mod tests;
