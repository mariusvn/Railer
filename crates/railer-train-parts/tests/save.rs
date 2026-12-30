//! A saved vehicle goes on exactly as the one it was saved from.

use railer_train::names::{controls, pipes::RELEASED_PIPE_BAR};
use railer_train::{
    CreatedVehicle, DrivenBy, Handling, SignalBalises, Start, StartState, StepInput, StepOutput,
    StopRule, TracksideMessage, WheelState,
};
use railer_train_parts::simple::{self, DoorSettings, EquipmentSettings, SimpleVehicleSettings};
use serde::Deserialize;

#[derive(Deserialize)]
struct VehicleEquipment {
    motor_axle_mass_share: f64,
    doors: Option<DoorSettings>,
    equipment: Vec<EquipmentSettings>,
}

const SAVE_STEP: u32 = 2_000;
const END_STEP: u32 = 8_000;

fn drive(vehicle: &mut CreatedVehicle, positions: &mut [f64], output: &mut StepOutput, step: u32) {
    for (name, at_step, position) in [
        (controls::POWER, 1_500, 0.8),
        (controls::POWER, 4_000, 0.0),
        (controls::AIR_BRAKE, 4_000, 2.0),
        (controls::AIR_BRAKE, 6_000, 0.0),
        (controls::POWER, 7_000, 0.5),
    ] {
        if step == at_step {
            let declared = &vehicle.declaration.controls;
            let index = declared.iter().position(|control| control.name == name);
            positions[index.unwrap()] = position;
        }
    }
    if step == 1_000 {
        let message = TracksideMessage::SignalBalises(SignalBalises {
            stop: Some(StopRule::ThenOnSight),
            ..Default::default()
        });
        vehicle.simulation.receive(&message);
    }
    if step == 5_000 {
        let message = TracksideMessage::Crocodile {
            is_signal_closed: true,
        };
        vehicle.simulation.receive(&message);
    }
    let pipes_bar: Vec<f64> = output
        .pipe_flows
        .iter()
        .map(|flow| {
            if flow.rate_per_second > 0.0 {
                flow.source_bar
            } else {
                RELEASED_PIPE_BAR
            }
        })
        .collect();
    let train_lines = vec![0.0; output.train_lines.len()];
    output.clear_for_step();
    let input = StepInput {
        step_seconds: 0.01,
        speed: 10.0,
        line_voltage_volts: 1500.0,
        is_leading: true,
        train_length: 72.8,
        controls: positions,
        wheels: &[WheelState::default(); 2],
        pipes_bar: &pipes_bar,
        train_lines: &train_lines,
    };
    vehicle.simulation.step(&input, output);
    for &(control, position) in &output.moved_controls {
        positions[control] = position;
    }
}

#[test]
fn a_restored_vehicle_goes_on_as_the_saved_one() {
    let file: VehicleEquipment = ron::Options::default()
        .with_default_extension(
            ron::extensions::Extensions::IMPLICIT_SOME
                | ron::extensions::Extensions::UNWRAP_VARIANT_NEWTYPES,
        )
        .from_str(include_str!("../../../content/vehicles/z27500/vehicle.ron"))
        .unwrap();
    let settings = SimpleVehicleSettings {
        length: 72.8,
        motor_axle_mass_share: file.motor_axle_mass_share,
        doors: file.doors,
        equipment: &file.equipment,
    };
    let start = Start {
        driven_by: DrivenBy::Player,
        state: StartState::Cold,
        speed: 0.0,
        is_service_brake_applied: false,
        is_leading: true,
        handling: Handling::Easy,
    };

    let mut original = simple::create(&settings, &start);
    let mut positions: Vec<f64> = original
        .declaration
        .controls
        .iter()
        .map(|control| control.start_position)
        .collect();
    let mut output = StepOutput::new(&original.declaration);
    for step in 0..SAVE_STEP {
        drive(&mut original, &mut positions, &mut output, step);
    }

    let mut restored = simple::create(&settings, &start);
    let saved = original.simulation.save().unwrap();
    restored.simulation.restore(&saved).unwrap();
    let mut restored_positions = positions.clone();
    let mut restored_output = output.clone();
    for step in SAVE_STEP..END_STEP {
        drive(&mut original, &mut positions, &mut output, step);
        drive(
            &mut restored,
            &mut restored_positions,
            &mut restored_output,
            step,
        );
        // `Debug` writes every number in full.
        assert_eq!(
            format!("{restored_output:?}"),
            format!("{output:?}"),
            "step {step}"
        );
    }
}
