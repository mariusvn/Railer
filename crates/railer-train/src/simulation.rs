use crate::{ControlDeclaration, TracksideMessage, Value, ValueDeclaration};
use serde::{Deserialize, Serialize};

/// The simulation of one vehicle.
pub trait VehicleSimulation: Send {
    /// Runs once per simulation step.
    fn step(&mut self, input: &StepInput, output: &mut StepOutput);

    /// Only on the leading vehicle, between two steps.
    fn receive(&mut self, _message: &TracksideMessage) {}

    /// All that changes from step to step, for a saved game. Nothing when the train does not know
    /// how: it is then started again.
    fn save(&self) -> Option<Vec<u8>> {
        None
    }

    /// What `save` gave, on a simulation created with the same `Start`. On an error, nothing has
    /// changed.
    fn restore(&mut self, _state: &[u8]) -> Result<(), String> {
        Err("this train cannot be restored".to_owned())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum DrivenBy {
    Player,
    Ai,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum StartState {
    Ready,
    Cold,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum Handling {
    /// The train does the usual sequences by itself.
    Easy,
    Manual,
}

/// A sequence the train is doing by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct Activity {
    /// In `reasons`.
    pub reason: usize,
    /// Counted from 1.
    pub step: u32,
    pub step_count: u32,
}

/// What the game asks for when it creates a simulation.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Start {
    pub driven_by: DrivenBy,
    pub state: StartState,
    /// Metres per second, positive along the path.
    pub speed: f64,
    pub is_service_brake_applied: bool,
    /// The vehicle is at the front of the train.
    pub is_leading: bool,
    pub handling: Handling,
}

pub struct CreatedVehicle {
    pub declaration: VehicleDeclaration,
    pub simulation: Box<dyn VehicleSimulation>,
    /// Before the first step, one per declared value.
    pub values: Vec<Value>,
    /// Before the first step, one per declared line.
    pub train_lines: Vec<f64>,
}

/// Indices in these lists are those of `StepInput` and `StepOutput`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct VehicleDeclaration {
    pub contract_version: u32,
    pub controls: Vec<ControlDeclaration>,
    pub values: Vec<ValueDeclaration>,
    pub wheel_groups: Vec<WheelGroup>,
    pub pipes: Vec<PipeDeclaration>,
    pub train_lines: Vec<String>,
    pub events: Vec<String>,
    /// Plain words: why the train does not pull, or refuses a control.
    pub reasons: Vec<String>,
    /// It can pull a train by itself.
    pub is_powered: bool,
    /// Of a full service braking, for the stopping distance.
    pub service_brake: ServiceBrake,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ServiceBrake {
    pub force_newtons: f64,
    pub delay_seconds: f64,
}

/// Why the train brakes by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum SafetyStop {
    NotAcknowledged,
    ClosedSignalPassed,
    TooFast,
    BrakingTooWeak,
    /// The driver did not show they were awake.
    Vigilance,
    /// The 72 V is lost, or a safety system has no supply.
    PowerLost,
    EmergencyButton,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct WheelGroup {
    /// Of the mass of the vehicle. The shares of all groups add up to 1.
    pub mass_share: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PipeDeclaration {
    pub name: String,
    pub volume_litres: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct StepInput<'a> {
    pub step_seconds: f64,
    /// Metres per second, positive along the path.
    pub speed: f64,
    /// Of the overhead line above the vehicle, 0 without one.
    pub line_voltage_volts: f64,
    pub is_leading: bool,
    /// Metres.
    pub train_length: f64,
    pub controls: &'a [f64],
    /// Per group, what happened during the previous step.
    pub wheels: &'a [WheelState],
    pub pipes_bar: &'a [f64],
    /// Published by the other vehicles at the previous step.
    pub train_lines: &'a [f64],
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct WheelState {
    /// Between the wheels and the rails, in metres per second, never negative.
    pub slip_speed: f64,
    pub driving_newtons: f64,
    pub braking_newtons: f64,
}

/// What the train asks of a group of wheels.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct WheelEffort {
    /// Positive along the path.
    pub driving_newtons: f64,
    /// Never negative: it opposes the movement, whatever its direction.
    pub braking_newtons: f64,
    /// The share of the mass of the group that rolls on sand, from 0 to 1.
    pub sanded_share: f64,
}

/// Opens a section of pipe on a source: its pressure tends to `source_bar`, and covers a share
/// `rate_per_second` of the difference per second. A rate of 0 is a closed pipe; the open air is a
/// source at 0.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct PipeFlow {
    pub source_bar: f64,
    pub rate_per_second: f64,
}

impl PipeFlow {
    /// Joins two openings: rates add up, the source is their average weighted by the rates.
    pub fn add(&mut self, source_bar: f64, rate_per_second: f64) {
        let total_rate = self.rate_per_second + rate_per_second;
        if total_rate > 0.0 {
            self.source_bar = (self.source_bar * self.rate_per_second
                + source_bar * rate_per_second)
                / total_rate;
        }
        self.rate_per_second = total_rate;
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct StepOutput {
    // Cleared before each step, so that a train that says nothing does nothing.
    pub wheels: Vec<WheelEffort>,
    pub track_brake_newtons: f64,
    pub pipe_flows: Vec<PipeFlow>,
    pub line_current_amperes: f64,
    /// Controls the train moved by itself, with their new position.
    pub moved_controls: Vec<(usize, f64)>,
    /// In `reasons`, for a control that was just refused.
    pub refusal: Option<usize>,
    pub events: Vec<usize>,
    // Kept from one step to the next.
    pub values: Vec<Value>,
    pub train_lines: Vec<f64>,
    /// One per entry of `reasons`: why the train does not pull now.
    pub blocked_by: Vec<bool>,
    pub safety_stop: Option<SafetyStop>,
    /// What the train is doing by itself.
    pub activity: Option<Activity>,
    /// Why the simulation cannot go on. The game stops the vehicle.
    pub failure: Option<String>,
}

impl StepOutput {
    pub fn new(declaration: &VehicleDeclaration) -> Self {
        Self {
            wheels: vec![WheelEffort::default(); declaration.wheel_groups.len()],
            track_brake_newtons: 0.0,
            pipe_flows: vec![PipeFlow::default(); declaration.pipes.len()],
            line_current_amperes: 0.0,
            moved_controls: Vec::new(),
            refusal: None,
            events: Vec::new(),
            values: vec![Value::Missing; declaration.values.len()],
            train_lines: vec![0.0; declaration.train_lines.len()],
            blocked_by: vec![false; declaration.reasons.len()],
            safety_stop: None,
            activity: None,
            failure: None,
        }
    }

    pub fn clear_for_step(&mut self) {
        self.wheels.fill(WheelEffort::default());
        self.track_brake_newtons = 0.0;
        self.pipe_flows.fill(PipeFlow::default());
        self.line_current_amperes = 0.0;
        self.moved_controls.clear();
        self.refusal = None;
        self.events.clear();
        self.failure = None;
    }
}
