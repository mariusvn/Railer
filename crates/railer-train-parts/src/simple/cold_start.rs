//! What a cold locomotive needs: the battery, air to raise the pantograph, a line breaker that
//! takes time to close, and the oil pumps of the transformer.

use anyhow::ensure;
use railer_train::StepOutput;
use serde::{Deserialize, Serialize};

use super::rules::Control;
use super::{Equipment, EquipmentInput, EquipmentState, VehicleStatus};
use crate::checks::ensure_positive;

/// Of the nominal voltage, while nothing charges the battery. Estimated.
const UNCHARGED_VOLTAGE_SHARE: f64 = 0.94;
/// Of the reservoir of the pantograph, in bar.
const FULL_BAR: f64 = 6.0;
const RAISING_BAR: f64 = 5.0;
const HOLDING_BAR: f64 = 4.0;
/// Left overnight. Estimated.
const COLD_BAR: f64 = 3.0;
const AUXILIARY_COMPRESSOR_BAR_PER_SECOND: f64 = 0.2;
/// One lamp for each in the cab.
const MOST_OIL_PUMPS: u32 = 6;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColdStartSettings {
    pub battery_volts: f64,
    /// How long the closing button is held.
    pub breaker_close_seconds: f64,
    #[serde(default)]
    pub oil_pumps: u32,
    /// From one pump to the next.
    #[serde(default = "default_oil_pump_seconds")]
    pub oil_pump_seconds: f64,
}

fn default_oil_pump_seconds() -> f64 {
    1.5
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct BatteryState {
    /// 0 with the battery switched off.
    pub volts: f64,
    /// As the breaker really is.
    pub is_breaker_closed: bool,
    /// Enough air for it.
    pub can_raise_pantograph: bool,
    /// 0 without lamps for them.
    pub oil_pump_count: u32,
    pub running_oil_pumps: u32,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ColdStartMemory {
    is_breaker_closed: bool,
    close_button_seconds: f64,
    /// Of the pantograph.
    reservoir_bar: f64,
    can_raise_pantograph: bool,
    /// Since the first oil pump was asked for.
    oil_pumping_seconds: f64,
}

struct ColdStart {
    settings: ColdStartSettings,
    memory: ColdStartMemory,
}

impl ColdStartSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("battery_volts", self.battery_volts)?;
        ensure_positive("breaker_close_seconds", self.breaker_close_seconds)?;
        ensure_positive("oil_pump_seconds", self.oil_pump_seconds)?;
        ensure!(
            self.oil_pumps <= MOST_OIL_PUMPS,
            "oil_pumps: expected up to {MOST_OIL_PUMPS}, got {}",
            self.oil_pumps
        );
        Ok(())
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(ColdStart {
            settings: self.clone(),
            memory: ColdStartMemory::default(),
        })
    }
}

impl Equipment for ColdStart {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        _output: &mut StepOutput,
    ) {
        let settings = &self.settings;
        let memory = &mut self.memory;
        let controls = input.controls;
        let positions = controls.positions;
        let all_pumps_seconds = f64::from(settings.oil_pumps) * settings.oil_pump_seconds;
        let is_battery_on = positions.is_on(Control::Battery);

        let can_close = is_battery_on
            && positions.is_on(Control::LineBreaker)
            && status.line_voltage_volts > 0.0;
        let is_closing =
            controls.is_easy || !controls.is_leading || positions.is_on(Control::LineBreakerClose);
        memory.close_button_seconds = if can_close && is_closing {
            memory.close_button_seconds + input.step_seconds
        } else {
            0.0
        };
        memory.is_breaker_closed = can_close
            && (memory.is_breaker_closed
                || memory.close_button_seconds >= settings.breaker_close_seconds);

        // shortcut: nothing uses the air of this reservoir, until raising the pantograph does.
        if let Some(main_bar) = status.main_reservoir_bar {
            memory.reservoir_bar = memory.reservoir_bar.max(main_bar.min(FULL_BAR));
        }
        if is_battery_on && positions.is_on(Control::Pantograph) {
            memory.reservoir_bar = (memory.reservoir_bar
                + AUXILIARY_COMPRESSOR_BAR_PER_SECOND * input.step_seconds)
                .min(FULL_BAR);
        }
        memory.can_raise_pantograph = memory.reservoir_bar >= RAISING_BAR
            || (memory.can_raise_pantograph && memory.reservoir_bar >= HOLDING_BAR);

        memory.oil_pumping_seconds = if memory.is_breaker_closed {
            (memory.oil_pumping_seconds + input.step_seconds).min(all_pumps_seconds)
        } else {
            0.0
        };

        let is_charged =
            memory.is_breaker_closed || status.engine.is_some_and(|engine| engine.is_running);
        let volts = match (is_battery_on, is_charged) {
            (false, _) => 0.0,
            (true, true) => settings.battery_volts,
            (true, false) => settings.battery_volts * UNCHARGED_VOLTAGE_SHARE,
        };
        status.battery = Some(BatteryState {
            volts,
            is_breaker_closed: memory.is_breaker_closed,
            can_raise_pantograph: memory.can_raise_pantograph,
            oil_pump_count: settings.oil_pumps,
            running_oil_pumps: (memory.oil_pumping_seconds / settings.oil_pump_seconds) as u32,
        });
    }

    fn start(&mut self, is_ready: bool, status: &mut VehicleStatus) {
        let settings = &self.settings;
        self.memory = if is_ready {
            ColdStartMemory {
                is_breaker_closed: true,
                can_raise_pantograph: true,
                reservoir_bar: FULL_BAR,
                oil_pumping_seconds: f64::from(settings.oil_pumps) * settings.oil_pump_seconds,
                ..ColdStartMemory::default()
            }
        } else {
            ColdStartMemory {
                reservoir_bar: COLD_BAR,
                ..ColdStartMemory::default()
            }
        };
        status.battery = Some(BatteryState {
            volts: if is_ready {
                settings.battery_volts
            } else {
                0.0
            },
            is_breaker_closed: is_ready,
            can_raise_pantograph: is_ready,
            oil_pump_count: settings.oil_pumps,
            running_oil_pumps: if is_ready { settings.oil_pumps } else { 0 },
        });
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::ColdStart(self.memory)
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::ColdStart(memory) = state {
            self.memory = memory;
        }
    }
}

#[cfg(test)]
mod tests {
    use railer_train::{VehicleDeclaration, WheelState};

    use super::*;
    use crate::simple::Controls;

    #[test]
    fn a_cold_train_needs_air_then_the_button_held() {
        let mut equipment = ColdStartSettings {
            battery_volts: 72.0,
            breaker_close_seconds: 2.0,
            oil_pumps: 6,
            oil_pump_seconds: 1.5,
        }
        .build();
        let wheels = [WheelState::default(); 2];
        let mut output = StepOutput::new(&VehicleDeclaration::default());
        let mut controls = Controls {
            is_leading: true,
            ..Default::default()
        };
        let mut status = VehicleStatus {
            line_voltage_volts: 1500.0,
            ..Default::default()
        };
        equipment.start(false, &mut status);
        let mut run = |controls: Controls, seconds: f64| {
            let input = EquipmentInput {
                controls,
                speed: 0.0,
                step_seconds: 0.01,
                line_voltage_volts: 1500.0,
                wheels: &wheels,
                brake_pipe_bar: 5.0,
                moving_door_sides: 0,
                train_length: 20.0,
                reads_signals: false,
            };
            for _ in 0..(seconds * 100.0) as u32 {
                equipment.step(&input, &mut status, &mut output);
            }
            status.battery.unwrap()
        };
        assert_eq!(run(controls, 1.0).volts, 0.0);
        for control in [Control::Battery, Control::Pantograph, Control::LineBreaker] {
            controls.positions.set(control, 1.0);
        }
        assert!(!run(controls, 9.0).can_raise_pantograph);
        let battery = run(controls, 2.0);
        assert!(battery.can_raise_pantograph && !battery.is_breaker_closed);
        controls.positions.set(Control::LineBreakerClose, 1.0);
        assert!(!run(controls, 1.9).is_breaker_closed);
        assert!(run(controls, 0.2).is_breaker_closed);
        controls.positions.set(Control::LineBreakerClose, 0.0);
        assert_eq!(run(controls, 10.0).running_oil_pumps, 6);
    }
}
