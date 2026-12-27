//! One file or folder per topic. A module is a function that runs once per step.

mod crossings;
mod motion;

use crate::world::World;

/// Run in this order. To add a module, add its line here.
pub const MODULES: &[fn(&mut World)] = &[motion::step, crossings::step];

#[cfg(test)]
mod tests;
