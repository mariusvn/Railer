//! The contract between the game and the simulation of a train. Depends on neither of them.
//!
//! Only plain values cross it, so that a simulation can also be loaded as WASM.

mod controls;
mod messages;
pub mod names;
mod simulation;
mod values;

pub use controls::{ControlDeclaration, ControlKind};
pub use messages::{
    CabLamp, NextSignalBalises, SignalBalises, SpeedZone, StopRule, TracksideMessage,
};
pub use simulation::{
    Activity, CreatedVehicle, DrivenBy, Handling, PipeDeclaration, PipeFlow, SafetyStop,
    ServiceBrake, Start, StartState, StepInput, StepOutput, VehicleDeclaration, VehicleSimulation,
    WheelEffort, WheelGroup, WheelState,
};
pub use values::{ShortText, Value, ValueDeclaration, ValueKind};

/// Checked when a vehicle is created.
pub const CONTRACT_VERSION: u32 = 1;
