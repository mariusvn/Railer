//! Runs the simulation of one vehicle through the contract, and checks everything it returns.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use anyhow::{Context, ensure};
use railer_train::names::pipes::BRAKE_PIPE;
use railer_train::names::{controls, values};
use railer_train::{
    CONTRACT_VERSION, ControlKind, CreatedVehicle, StepInput, StepOutput, TracksideMessage, Value,
    ValueKind, VehicleDeclaration, VehicleSimulation, WheelState,
};
use serde::{Deserialize, Serialize};

use super::moving_parts::PublishedParts;
use super::{Reverser, WiperSpeed};
use crate::world::STEP_SECONDS;

const GRAVITY: f64 = 9.81;
/// Metres per second squared. How the game slows down a vehicle whose simulation failed.
const FAILED_VEHICLE_DECELERATION: f64 = 1.0;
/// Share per second. How fast its brake pipe empties. Estimated.
const FAILED_VEHICLE_VENTING_RATE: f64 = 3.0;
const LARGEST_EFFORT_PER_WEIGHT: f64 = 10.0;
const HIGHEST_SOURCE_BAR: f64 = 20.0;
const HIGHEST_FLOW_RATE: f64 = 1000.0;
const HIGHEST_CURRENT_AMPERES: f64 = 100_000.0;
const MOST_EVENTS_PER_STEP: usize = 64;
const MOST_WAITING_EVENTS: usize = 256;

pub struct VehicleSystems {
    declaration: VehicleDeclaration,
    simulation: Box<dyn VehicleSimulation>,
    output: StepOutput,
    positions: Vec<f64>,
    /// Buttons pressed since the previous step, even if released since.
    presses: Vec<bool>,
    /// What the simulation reads: the positions, and the presses.
    inputs: Vec<f64>,
    wheels: Vec<WheelState>,
    events: Vec<usize>,
    refusal: Option<usize>,
    failure: Option<String>,
    indices: GameIndices,
    /// Spent in the simulation, over `step_count` steps.
    step_time: Duration,
    step_count: u64,
}

/// All that changes in the systems of a vehicle from step to step.
#[derive(Deserialize, Serialize)]
pub(super) struct SavedSystems {
    /// Of the declaration: the lists below are indexed by them.
    names: [Vec<String>; 6],
    /// Missing when the simulation does not know how to save itself, or has failed.
    simulation: Option<Vec<u8>>,
    output: StepOutput,
    positions: Vec<f64>,
    presses: Vec<bool>,
    inputs: Vec<f64>,
    wheels: Vec<WheelState>,
    events: Vec<usize>,
    refusal: Option<usize>,
    failure: Option<String>,
}

impl SavedSystems {
    pub(super) fn pipe_names(&self) -> &[String] {
        &self.names[2]
    }
}

/// What the game reads during a step, found once so that no step searches by name.
struct GameIndices {
    direction: Option<usize>,
    wipers: Option<usize>,
    left_doors: Option<usize>,
    right_doors: Option<usize>,
    pantograph_height: Option<usize>,
}

/// What changes at each step and does not belong to the runner.
pub struct StepConditions<'a> {
    /// Metres per second, positive in the direction of travel.
    pub speed: f64,
    /// Of the overhead line above the vehicle, 0 without one.
    pub line_voltage_volts: f64,
    pub is_leading: bool,
    /// Metres.
    pub train_length: f64,
    pub vehicle_mass_kilograms: f64,
    pub pipes_bar: &'a [f64],
    /// Published by the other vehicles at the previous step.
    pub train_lines: &'a [f64],
}

impl VehicleSystems {
    pub fn new(created: CreatedVehicle) -> anyhow::Result<Self> {
        let CreatedVehicle {
            declaration,
            simulation,
            values: start_values,
            train_lines: start_lines,
        } = created;
        validate(&declaration)?;
        check_values(&declaration, &start_values)?;
        ensure!(
            start_lines.len() == declaration.train_lines.len(),
            "train_lines has {} entries instead of {}",
            start_lines.len(),
            declaration.train_lines.len()
        );
        check_lines(&declaration, &start_lines)?;
        let positions: Vec<f64> = declaration
            .controls
            .iter()
            .map(|control| control.start_position)
            .collect();
        let mut output = StepOutput::new(&declaration);
        output.values = start_values;
        output.train_lines = start_lines;
        let control = |name: &str| {
            declaration
                .controls
                .iter()
                .position(|control| control.name == name)
        };
        let value = |name: &str| {
            declaration
                .values
                .iter()
                .position(|value| value.name == name)
        };
        let indices = GameIndices {
            direction: control(controls::DIRECTION),
            wipers: control(controls::WIPERS),
            left_doors: value(values::LEFT_DOORS),
            right_doors: value(values::RIGHT_DOORS),
            pantograph_height: value(values::PANTOGRAPH_HEIGHT),
        };
        Ok(Self {
            output,
            indices,
            presses: vec![false; positions.len()],
            inputs: positions.clone(),
            positions,
            wheels: vec![WheelState::default(); declaration.wheel_groups.len()],
            events: Vec::new(),
            refusal: None,
            failure: None,
            step_time: Duration::ZERO,
            step_count: 0,
            declaration,
            simulation,
        })
    }

    pub fn declaration(&self) -> &VehicleDeclaration {
        &self.declaration
    }

    pub(super) fn save(&self) -> SavedSystems {
        SavedSystems {
            names: names_of(&self.declaration),
            // A failed simulation is never called again.
            simulation: match self.failure {
                None => self.simulation.save(),
                Some(_) => None,
            },
            output: self.output.clone(),
            positions: self.positions.clone(),
            presses: self.presses.clone(),
            inputs: self.inputs.clone(),
            wheels: self.wheels.clone(),
            events: self.events.clone(),
            refusal: self.refusal,
            failure: self.failure.clone(),
        }
    }

    /// On systems just created as the saved ones were. After an error, they must be created anew.
    pub(super) fn restore(&mut self, saved: &SavedSystems) -> Result<(), String> {
        let declaration = &self.declaration;
        let output = &saved.output;
        let fits = saved.names == names_of(declaration)
            && self.are_valid_positions(&saved.positions)
            && self.are_valid_positions(&saved.inputs)
            && saved.presses.len() == self.presses.len()
            && saved.wheels.len() == self.wheels.len()
            && output.wheels.len() == self.wheels.len()
            && output.pipe_flows.len() == declaration.pipes.len()
            && output.blocked_by.len() == declaration.reasons.len()
            && check_values(declaration, &output.values).is_ok()
            && output.train_lines.len() == declaration.train_lines.len();
        if !fits {
            return Err("the vehicle has changed since the save".to_owned());
        }
        if saved.failure.is_none() {
            let state = saved
                .simulation
                .as_deref()
                .ok_or("its simulation was not saved")?;
            self.simulation.restore(state)?;
        }
        self.output = output.clone();
        self.positions.clone_from(&saved.positions);
        self.presses.clone_from(&saved.presses);
        self.inputs.clone_from(&saved.inputs);
        self.wheels.clone_from(&saved.wheels);
        self.events.clone_from(&saved.events);
        self.refusal = saved.refusal;
        self.failure.clone_from(&saved.failure);
        Ok(())
    }

    /// For a vehicle started again: the controls it still has go back where they were.
    pub(super) fn move_back(&mut self, saved: &SavedSystems) {
        for (name, &position) in saved.names[0].iter().zip(&saved.positions) {
            if let Some(control) = self.control(name)
                && is_valid_position(&self.declaration.controls[control].kind, position)
            {
                // Not `move_control`: a button that was held is not pressed again.
                self.positions[control] = position;
                self.inputs[control] = position;
            }
        }
    }

    fn are_valid_positions(&self, positions: &[f64]) -> bool {
        let controls = &self.declaration.controls;
        positions.len() == controls.len()
            && controls
                .iter()
                .zip(positions)
                .all(|(control, &position)| is_valid_position(&control.kind, position))
    }

    pub fn control(&self, name: &str) -> Option<usize> {
        self.declaration
            .controls
            .iter()
            .position(|control| control.name == name)
    }

    pub fn value(&self, name: &str) -> Option<usize> {
        self.declaration
            .values
            .iter()
            .position(|value| value.name == name)
    }

    pub fn position(&self, control: usize) -> f64 {
        self.positions[control]
    }

    pub fn move_control(&mut self, control: usize, position: f64) -> anyhow::Result<()> {
        let declared = self
            .declaration
            .controls
            .get(control)
            .with_context(|| format!("no control number {control}"))?;
        ensure!(
            is_valid_position(&declared.kind, position),
            "control {} has no position {position}",
            declared.name
        );
        if declared.kind == ControlKind::Button && position == 1.0 {
            self.presses[control] = true;
        }
        self.positions[control] = position;
        Ok(())
    }

    pub(crate) fn reverser(&self) -> Reverser {
        self.indices.direction.map_or(Reverser::Neutral, |control| {
            Reverser::from_position(self.positions[control])
        })
    }

    pub(crate) fn wiper_speed(&self) -> WiperSpeed {
        self.indices.wipers.map_or(WiperSpeed::Off, |control| {
            WiperSpeed::from_position(self.positions[control])
        })
    }

    pub(crate) fn published_parts(&self) -> PublishedParts {
        let number = |index: Option<usize>| -> Option<f64> {
            match self.output.values[index?] {
                Value::Number(number) => Some(number),
                _ => None,
            }
        };
        PublishedParts {
            left_doors: number(self.indices.left_doors),
            right_doors: number(self.indices.right_doors),
            pantograph: number(self.indices.pantograph_height),
        }
    }

    pub fn read(&self, value: usize) -> Value {
        self.output.values[value]
    }

    pub fn step(&mut self, conditions: &StepConditions) {
        let failed_braking = FAILED_VEHICLE_DECELERATION * conditions.vehicle_mass_kilograms;
        if self.failure.is_some() {
            self.output.track_brake_newtons = failed_braking;
            return;
        }

        self.inputs.copy_from_slice(&self.positions);
        for (input, is_pressed) in self.inputs.iter_mut().zip(&mut self.presses) {
            if std::mem::take(is_pressed) {
                *input = 1.0;
            }
        }

        self.output.clear_for_step();
        let input = StepInput {
            step_seconds: STEP_SECONDS,
            speed: conditions.speed,
            line_voltage_volts: conditions.line_voltage_volts,
            is_leading: conditions.is_leading,
            train_length: conditions.train_length,
            controls: &self.inputs,
            wheels: &self.wheels,
            pipes_bar: conditions.pipes_bar,
            train_lines: conditions.train_lines,
        };
        let started = Instant::now();
        self.simulation.step(&input, &mut self.output);
        self.step_time += started.elapsed();
        self.step_count += 1;

        let fault = self.output.failure.take().or_else(|| {
            let check = self.check_output(conditions.vehicle_mass_kilograms);
            check.err().map(|fault| fault.to_string())
        });
        if let Some(fault) = fault {
            self.failure = Some(fault);
            self.output = StepOutput::new(&self.declaration);
            self.output.track_brake_newtons = failed_braking;
            // The brake pipe opens, so that the rest of the train brakes too.
            for (flow, pipe) in self
                .output
                .pipe_flows
                .iter_mut()
                .zip(&self.declaration.pipes)
            {
                if pipe.name == BRAKE_PIPE {
                    flow.rate_per_second = FAILED_VEHICLE_VENTING_RATE;
                }
            }
            return;
        }

        for &(control, position) in &self.output.moved_controls {
            self.positions[control] = position;
        }
        let room = MOST_WAITING_EVENTS - self.events.len();
        self.events.extend(self.output.events.iter().take(room));
        self.refusal = self.output.refusal.or(self.refusal);
    }

    pub fn receive(&mut self, message: &TracksideMessage) {
        if self.failure.is_none() {
            self.simulation.receive(message);
        }
    }

    pub fn output(&self) -> &StepOutput {
        &self.output
    }

    /// The game fills it after the step.
    pub fn wheels_mut(&mut self) -> &mut [WheelState] {
        &mut self.wheels
    }

    /// Between the old and the new leading vehicle, so that the followers never read the empty
    /// orders of a cab that was not leading at the previous step.
    pub(super) fn swap_train_lines(&mut self, other: &mut Self) {
        if self.declaration.train_lines == other.declaration.train_lines {
            std::mem::swap(&mut self.output.train_lines, &mut other.output.train_lines);
        }
    }

    pub fn take_events(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.events)
    }

    pub fn take_refusal(&mut self) -> Option<usize> {
        self.refusal.take()
    }

    /// Why the simulation was stopped for good.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Average cost of a step of the simulation, 0 before the first one.
    pub fn step_microseconds(&self) -> f64 {
        self.step_time.as_secs_f64() * 1e6 / self.step_count.max(1) as f64
    }

    fn check_output(&self, vehicle_mass_kilograms: f64) -> anyhow::Result<()> {
        let declaration = &self.declaration;
        let output = &self.output;
        if let Some(failure) = &output.failure {
            anyhow::bail!("{failure}");
        }
        for (list, length, declared_length) in [
            (
                "wheels",
                output.wheels.len(),
                declaration.wheel_groups.len(),
            ),
            (
                "pipe_flows",
                output.pipe_flows.len(),
                declaration.pipes.len(),
            ),
            ("values", output.values.len(), declaration.values.len()),
            (
                "train_lines",
                output.train_lines.len(),
                declaration.train_lines.len(),
            ),
            (
                "blocked_by",
                output.blocked_by.len(),
                declaration.reasons.len(),
            ),
        ] {
            ensure!(
                length == declared_length,
                "{list} has {length} entries instead of {declared_length}"
            );
        }

        let largest_effort = LARGEST_EFFORT_PER_WEIGHT * GRAVITY * vehicle_mass_kilograms;
        for (group, effort) in output.wheels.iter().enumerate() {
            ensure!(
                (-largest_effort..=largest_effort).contains(&effort.driving_newtons),
                "driving effort of wheel group {group} is {} N",
                effort.driving_newtons
            );
            ensure!(
                (0.0..=largest_effort).contains(&effort.braking_newtons),
                "braking effort of wheel group {group} is {} N",
                effort.braking_newtons
            );
            ensure!(
                (0.0..=1.0).contains(&effort.sanded_share),
                "sanded share of wheel group {group} is {}",
                effort.sanded_share
            );
        }
        ensure!(
            (0.0..=largest_effort).contains(&output.track_brake_newtons),
            "track brake is {} N",
            output.track_brake_newtons
        );
        for (flow, pipe) in output.pipe_flows.iter().zip(&declaration.pipes) {
            ensure!(
                (0.0..=HIGHEST_SOURCE_BAR).contains(&flow.source_bar)
                    && (0.0..=HIGHEST_FLOW_RATE).contains(&flow.rate_per_second),
                "flow of pipe {} is {} bar at a rate of {}",
                pipe.name,
                flow.source_bar,
                flow.rate_per_second
            );
        }
        ensure!(
            (-HIGHEST_CURRENT_AMPERES..=HIGHEST_CURRENT_AMPERES)
                .contains(&output.line_current_amperes),
            "line current is {} A",
            output.line_current_amperes
        );

        check_values(declaration, &output.values)?;
        check_lines(declaration, &output.train_lines)?;
        if let Some(activity) = output.activity {
            ensure!(
                activity.reason < declaration.reasons.len(),
                "activity with reason number {}, which does not exist",
                activity.reason
            );
            ensure!(
                (1..=activity.step_count).contains(&activity.step),
                "activity at step {} of {}",
                activity.step,
                activity.step_count
            );
        }

        for &(control, position) in &output.moved_controls {
            let declared = declaration
                .controls
                .get(control)
                .with_context(|| format!("moved control number {control}, which does not exist"))?;
            ensure!(
                is_valid_position(&declared.kind, position),
                "moved control {} to {position}",
                declared.name
            );
        }
        if let Some(reason) = output.refusal {
            ensure!(
                reason < declaration.reasons.len(),
                "refusal with reason number {reason}, which does not exist"
            );
        }
        ensure!(
            output.events.len() <= MOST_EVENTS_PER_STEP,
            "{} events in one step",
            output.events.len()
        );
        for &event in &output.events {
            ensure!(
                event < declaration.events.len(),
                "event number {event} does not exist"
            );
        }
        Ok(())
    }
}

fn names_of(declaration: &VehicleDeclaration) -> [Vec<String>; 6] {
    let controls = declaration.controls.iter();
    let values = declaration.values.iter();
    let pipes = declaration.pipes.iter();
    [
        controls.map(|control| control.name.clone()).collect(),
        values.map(|value| value.name.clone()).collect(),
        pipes.map(|pipe| pipe.name.clone()).collect(),
        declaration.train_lines.clone(),
        declaration.events.clone(),
        declaration.reasons.clone(),
    ]
}

fn check_values(declaration: &VehicleDeclaration, values: &[Value]) -> anyhow::Result<()> {
    ensure!(
        values.len() == declaration.values.len(),
        "values has {} entries instead of {}",
        values.len(),
        declaration.values.len()
    );
    for (value, declared) in values.iter().zip(&declaration.values) {
        let is_valid = match (value, &declared.kind) {
            (Value::Missing, _) => true,
            (Value::Number(number), ValueKind::Number { .. }) => number.is_finite(),
            (Value::Flag(_), ValueKind::Flag)
            | (Value::Lamp(_), ValueKind::Lamp)
            | (Value::Text(_), ValueKind::Text) => true,
            _ => false,
        };
        ensure!(is_valid, "value {} is {value:?}", declared.name);
    }
    Ok(())
}

fn check_lines(declaration: &VehicleDeclaration, lines: &[f64]) -> anyhow::Result<()> {
    for (number, name) in lines.iter().zip(&declaration.train_lines) {
        ensure!(number.is_finite(), "train line {name} is {number}");
    }
    Ok(())
}

fn is_valid_position(kind: &ControlKind, position: f64) -> bool {
    match kind {
        ControlKind::Lever { lowest, highest } => (*lowest..=*highest).contains(&position),
        ControlKind::Switch { positions } => {
            position.fract() == 0.0 && position >= 0.0 && position < positions.len() as f64
        }
        ControlKind::Button => position == 0.0 || position == 1.0,
    }
}

fn validate(declaration: &VehicleDeclaration) -> anyhow::Result<()> {
    ensure!(
        declaration.contract_version == CONTRACT_VERSION,
        "contract version {} instead of {CONTRACT_VERSION}",
        declaration.contract_version
    );
    ensure_unique(
        "control",
        declaration.controls.iter().map(|control| &control.name),
    )?;
    ensure_unique("value", declaration.values.iter().map(|value| &value.name))?;
    ensure_unique("pipe", declaration.pipes.iter().map(|pipe| &pipe.name))?;
    ensure_unique("train line", &declaration.train_lines)?;
    ensure_unique("event", &declaration.events)?;
    ensure_unique("reason", &declaration.reasons)?;

    for control in &declaration.controls {
        match &control.kind {
            ControlKind::Lever { lowest, highest } => ensure!(
                lowest.is_finite() && highest.is_finite() && lowest <= highest,
                "lever {} goes from {lowest} to {highest}",
                control.name
            ),
            ControlKind::Switch { positions } => ensure!(
                !positions.is_empty(),
                "switch {} has no position",
                control.name
            ),
            ControlKind::Button => {}
        }
        ensure!(
            is_valid_position(&control.kind, control.start_position),
            "control {} cannot start at {}",
            control.name,
            control.start_position
        );
    }

    let mut total_mass_share = 0.0;
    for (group, wheel_group) in declaration.wheel_groups.iter().enumerate() {
        ensure!(
            (0.0..=1.0).contains(&wheel_group.mass_share),
            "wheel group {group} has a mass share of {}",
            wheel_group.mass_share
        );
        total_mass_share += wheel_group.mass_share;
    }
    ensure!(
        declaration.wheel_groups.is_empty() || (total_mass_share - 1.0_f64).abs() <= 1e-6,
        "mass shares of the wheel groups add up to {total_mass_share}"
    );

    let brake = declaration.service_brake;
    ensure!(
        [brake.force_newtons, brake.delay_seconds]
            .iter()
            .all(|number| number.is_finite() && *number >= 0.0),
        "service brake of {} N after {} s",
        brake.force_newtons,
        brake.delay_seconds
    );
    for pipe in &declaration.pipes {
        ensure!(
            pipe.volume_litres.is_finite() && pipe.volume_litres > 0.0,
            "pipe {} has a volume of {} litres",
            pipe.name,
            pipe.volume_litres
        );
    }
    Ok(())
}

fn ensure_unique<'a>(
    list: &str,
    names: impl IntoIterator<Item = &'a String>,
) -> anyhow::Result<()> {
    let mut seen = HashSet::new();
    for name in names {
        ensure!(seen.insert(name), "two {list}s are named {name}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use railer_train::names::{controls, values};
    use railer_train::{ControlDeclaration, ValueDeclaration, WheelGroup};

    use super::*;

    const POWER: usize = 0;
    const LINE_BREAKER: usize = 1;
    const HORN: usize = 2;

    /// Pulls and brakes with its lever, and opens its breaker when the line has no voltage.
    struct ExampleTrain;

    impl VehicleSimulation for ExampleTrain {
        fn step(&mut self, input: &StepInput, output: &mut StepOutput) {
            let is_closed = input.controls[LINE_BREAKER] == 1.0;
            if is_closed && input.line_voltage_volts == 0.0 {
                output.moved_controls.push((LINE_BREAKER, 0.0));
            } else if is_closed {
                output.wheels[0].driving_newtons = input.controls[POWER].max(0.0) * 1000.0;
            }
            output.wheels[0].braking_newtons = (-input.controls[POWER]).max(0.0) * 1000.0;
            output.values[0] = Value::Flag(input.controls[HORN] == 1.0);
        }
    }

    struct BrokenTrain {
        step_count: Arc<AtomicUsize>,
    }

    impl VehicleSimulation for BrokenTrain {
        fn step(&mut self, _input: &StepInput, output: &mut StepOutput) {
            self.step_count.fetch_add(1, Ordering::Relaxed);
            output.wheels[0].driving_newtons = f64::NAN;
            output.values[0] = Value::Flag(true);
        }
    }

    fn systems(simulation: impl VehicleSimulation + 'static) -> VehicleSystems {
        let control = |name: &str, kind| ControlDeclaration {
            name: name.to_owned(),
            title: name.to_owned(),
            group: String::new(),
            fed_by: String::new(),
            kind,
            start_position: 0.0,
            is_in_cab: true,
        };
        let declaration = VehicleDeclaration {
            contract_version: CONTRACT_VERSION,
            controls: vec![
                control(
                    controls::POWER,
                    ControlKind::Lever {
                        lowest: -1.0,
                        highest: 1.0,
                    },
                ),
                control(
                    controls::LINE_BREAKER,
                    ControlKind::Switch {
                        positions: vec!["open".to_owned(), "closed".to_owned()],
                    },
                ),
                control(controls::HORN, ControlKind::Button),
            ],
            values: vec![ValueDeclaration {
                name: values::COMPRESSOR_RUNNING.to_owned(),
                title: "Any flag".to_owned(),
                group: String::new(),
                fed_by: String::new(),
                kind: ValueKind::Flag,
            }],
            wheel_groups: vec![WheelGroup { mass_share: 1.0 }],
            ..VehicleDeclaration::default()
        };
        VehicleSystems::new(CreatedVehicle {
            declaration,
            simulation: Box::new(simulation),
            values: vec![Value::Missing],
            train_lines: Vec::new(),
        })
        .unwrap()
    }

    fn conditions(line_voltage_volts: f64) -> StepConditions<'static> {
        StepConditions {
            speed: 0.0,
            line_voltage_volts,
            is_leading: true,
            train_length: 20.0,
            vehicle_mass_kilograms: 50_000.0,
            pipes_bar: &[],
            train_lines: &[],
        }
    }

    #[test]
    fn example_train_pulls_brakes_and_trips_its_breaker() {
        let mut systems = systems(ExampleTrain);
        systems.move_control(LINE_BREAKER, 1.0).unwrap();
        systems.move_control(POWER, 0.5).unwrap();
        systems.step(&conditions(1500.0));
        assert_eq!(systems.output().wheels[0].driving_newtons, 500.0);

        systems.move_control(POWER, -1.0).unwrap();
        systems.step(&conditions(1500.0));
        assert_eq!(systems.output().wheels[0].braking_newtons, 1000.0);

        systems.step(&conditions(0.0));
        assert_eq!(systems.position(LINE_BREAKER), 0.0);
        assert!(systems.move_control(LINE_BREAKER, 0.5).is_err());
        assert_eq!(systems.failure(), None);
    }

    #[test]
    fn train_that_returns_nan_is_stopped_and_never_called_again() {
        let step_count = Arc::new(AtomicUsize::new(0));
        let mut systems = systems(BrokenTrain {
            step_count: step_count.clone(),
        });
        for _ in 0..2 {
            systems.step(&conditions(1500.0));
            assert!(systems.failure().is_some());
            assert_eq!(systems.output().wheels[0].driving_newtons, 0.0);
            assert_eq!(systems.output().track_brake_newtons, 50_000.0);
            assert_eq!(systems.read(0), Value::Missing);
        }
        assert_eq!(step_count.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn short_press_lasts_one_step() {
        let mut systems = systems(ExampleTrain);
        systems.move_control(HORN, 1.0).unwrap();
        systems.move_control(HORN, 0.0).unwrap();
        assert_eq!(systems.position(HORN), 0.0);
        systems.step(&conditions(1500.0));
        assert_eq!(systems.read(0), Value::Flag(true));
        systems.step(&conditions(1500.0));
        assert_eq!(systems.read(0), Value::Flag(false));
    }
}
