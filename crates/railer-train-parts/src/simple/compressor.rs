//! Fills the main reservoir, which supplies the brakes and the doors.

use anyhow::ensure;
use railer_train::StepOutput;
use serde::Deserialize;

use super::rules::Control;
use super::{Equipment, EquipmentInput, EquipmentState, VehicleStatus};
use crate::checks::{ensure_not_negative, ensure_positive};

/// Above the stop pressure, where the safety valve opens.
const SAFETY_VALVE_MARGIN_BAR: f64 = 0.5;

// shortcut: a reservoir that is too low does not weaken the brakes, until failures are simulated.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompressorSettings {
    /// It starts below the first pressure, and stops at the second one.
    pub start_bar: f64,
    pub stop_bar: f64,
    /// While it runs, when nothing uses air.
    pub filling_bar_per_second: f64,
    pub leak_bar_per_second: f64,
    /// What the reservoir loses for each bar sent to the brake cylinders, and to the brake pipe.
    pub cylinder_consumption: f64,
    pub brake_pipe_consumption: f64,
    /// While the doors of one side move.
    pub door_bar_per_second: f64,
}

struct Compressor {
    settings: CompressorSettings,
    reservoir_bar: f64,
    is_running: bool,
    previous_cylinder_bar: f64,
    previous_brake_pipe_bar: Option<f64>,
}

impl CompressorSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("start_bar", self.start_bar)?;
        ensure!(
            self.stop_bar.is_finite() && self.stop_bar > self.start_bar,
            "stop_bar: expected a number above start_bar, got {}",
            self.stop_bar
        );
        ensure_positive("filling_bar_per_second", self.filling_bar_per_second)?;
        ensure_not_negative("leak_bar_per_second", self.leak_bar_per_second)?;
        ensure_not_negative("cylinder_consumption", self.cylinder_consumption)?;
        ensure_not_negative("brake_pipe_consumption", self.brake_pipe_consumption)?;
        ensure_not_negative("door_bar_per_second", self.door_bar_per_second)
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(Compressor {
            settings: self.clone(),
            reservoir_bar: (self.start_bar + self.stop_bar) / 2.0,
            is_running: false,
            previous_cylinder_bar: 0.0,
            previous_brake_pipe_bar: None,
        })
    }
}

impl Equipment for Compressor {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        _output: &mut StepOutput,
    ) {
        let settings = &self.settings;
        let cylinder_bar = status.motor_cylinder_bar.max(status.trailer_cylinder_bar);
        let cylinder_filling = (cylinder_bar - self.previous_cylinder_bar).max(0.0);
        self.previous_cylinder_bar = cylinder_bar;
        let pipe_filling = self
            .previous_brake_pipe_bar
            .replace(input.brake_pipe_bar)
            .map_or(0.0, |previous| (input.brake_pipe_bar - previous).max(0.0));

        let is_supplied = status.engine.map_or(
            status.line_voltage_volts > 0.0 && input.controls.line_breaker_closed,
            |engine| engine.is_running,
        );
        let turning_point = if self.is_running {
            settings.stop_bar
        } else {
            settings.start_bar
        };
        // Off, automatic, direct. A vehicle without the switch is always on automatic.
        let mode = match status.battery {
            Some(_) => input.controls.positions[Control::Compressor] as u8,
            None => 1,
        };
        self.is_running =
            is_supplied && (mode == 2 || (mode == 1 && self.reservoir_bar < turning_point));

        let production = if self.is_running {
            settings.filling_bar_per_second
        } else {
            0.0
        };
        let steady_consumption = settings.leak_bar_per_second
            + settings.door_bar_per_second * f64::from(input.moving_door_sides);
        self.reservoir_bar = (self.reservoir_bar
            + (production - steady_consumption) * input.step_seconds
            - cylinder_filling * settings.cylinder_consumption
            - pipe_filling * settings.brake_pipe_consumption)
            .clamp(0.0, settings.stop_bar + SAFETY_VALVE_MARGIN_BAR);

        status.main_reservoir_bar = Some(self.reservoir_bar);
        status.is_compressor_running = self.is_running;
    }

    fn start(&mut self, _is_ready: bool, status: &mut VehicleStatus) {
        status.main_reservoir_bar = Some(self.reservoir_bar);
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::Compressor {
            reservoir_bar: self.reservoir_bar,
            is_running: self.is_running,
            previous_cylinder_bar: self.previous_cylinder_bar,
            previous_brake_pipe_bar: self.previous_brake_pipe_bar,
        }
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::Compressor {
            reservoir_bar,
            is_running,
            previous_cylinder_bar,
            previous_brake_pipe_bar,
        } = state
        {
            self.reservoir_bar = reservoir_bar;
            self.is_running = is_running;
            self.previous_cylinder_bar = previous_cylinder_bar;
            self.previous_brake_pipe_bar = previous_brake_pipe_bar;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use railer_train::{VehicleDeclaration, WheelState};

    use crate::simple::Controls;

    #[test]
    fn the_reservoir_cycles_between_its_two_pressures() {
        let settings = CompressorSettings {
            start_bar: 7.5,
            stop_bar: 9.0,
            filling_bar_per_second: 0.06,
            leak_bar_per_second: 0.01,
            cylinder_consumption: 0.1,
            brake_pipe_consumption: 0.1,
            door_bar_per_second: 0.05,
        };
        let mut compressor = settings.build();
        let wheels = [WheelState::default(); 2];
        let mut output = StepOutput::new(&VehicleDeclaration::default());
        let mut input = EquipmentInput {
            controls: Controls {
                line_breaker_closed: true,
                ..Default::default()
            },
            speed: 0.0,
            step_seconds: 0.01,
            line_voltage_volts: 1500.0,
            wheels: &wheels,
            brake_pipe_bar: 5.0,
            moving_door_sides: 0,
            train_length: 72.8,
            reads_signals: false,
        };
        let mut status = VehicleStatus {
            line_voltage_volts: 1500.0,
            ..Default::default()
        };

        let mut start_count = 0;
        let mut pressures = Vec::new();
        for _ in 0..60_000 {
            let was_running = status.is_compressor_running;
            compressor.step(&input, &mut status, &mut output);
            start_count += u32::from(status.is_compressor_running && !was_running);
            pressures.extend(status.main_reservoir_bar);
        }
        // Down in 150 s and up in 30 s.
        assert!((3..=4).contains(&start_count), "{start_count}");
        assert!(pressures.iter().all(|bar| (7.49..=9.01).contains(bar)));

        // Without power, brakes and doors empty the reservoir.
        input.controls.line_breaker_closed = false;
        input.moving_door_sides = 1;
        let before = status.main_reservoir_bar.unwrap();
        status.trailer_cylinder_bar = 3.8;
        for _ in 0..100 {
            compressor.step(&input, &mut status, &mut output);
        }
        assert!(!status.is_compressor_running);
        let drop = before - status.main_reservoir_bar.unwrap();
        assert!((drop - (0.38 + 0.05 + 0.01)).abs() < 1e-6, "{drop}");

        // In direct mode, only the safety valve stops it.
        input.controls.line_breaker_closed = true;
        input.moving_door_sides = 0;
        input.controls.positions.set(Control::Compressor, 2.0);
        status.battery = Some(Default::default());
        for _ in 0..10_000 {
            compressor.step(&input, &mut status, &mut output);
        }
        assert!(status.is_compressor_running);
        assert_eq!(status.main_reservoir_bar, Some(9.5));
    }
}
