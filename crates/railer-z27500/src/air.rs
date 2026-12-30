//! Compressors, main reservoir, brake valve, emergency valves and parking brake.

use railer_train::StepOutput;
use railer_train_parts::parts::AirTank;
use railer_train_parts::simple::Brake;
use railer_train_parts::simple::brake_valve::{PRESSURE_WAVE_SPEED, next_reservoir_bar};
use railer_train_parts::simple::compressor::CompressorSettings;
use serde::{Deserialize, Serialize};

use crate::controls::{Control, Positions};
use crate::vehicle::Links;

const MAIN_RESERVOIR_LITRES: f64 = 400.0;
// Estimated, down to the end of the flows.
const PANTOGRAPH_TANK_LITRES: f64 = 15.0;
/// Litres per second and per bar of difference.
const FREE_FLOW: f64 = 100.0;
const PANTOGRAPH_VALVE_FLOW: f64 = 1.0;
const BROKEN_MAIN_PIPE_FLOW: f64 = 20.0;
const BROKEN_BRAKE_PIPE_FLOW: f64 = 100.0;
const AUXILIARY_BAR_LITRES_PER_SECOND: f64 = 2.0;
const AUXILIARY_START_BAR: f64 = 4.5;
const AUXILIARY_STOP_BAR: f64 = 6.0;
const PARKING_RELEASE_BAR: f64 = 4.2;
const PARKING_APPLY_BAR: f64 = 3.8;
const SHORT_CIRCUIT_TRIP_SECONDS: f64 = 0.5;
/// Metres per second.
const PARKING_APPLY_SPEED: f64 = 1.0;

/// What changes, for a saved game.
#[derive(Deserialize, Serialize)]
pub(crate) struct AirMemory {
    reservoir_bar: f64,
    pantograph_tank_bar: f64,
    equalising_reservoir_bar: f64,
    is_holding_parking_brake_off: bool,
    short_circuit_seconds: f64,
}

pub(crate) struct Air {
    reservoir: AirTank,
    pantograph_tank: AirTank,
    equalising_reservoir_bar: f64,
    start_bar: f64,
    stop_bar: f64,
    /// Bar times litres per second.
    filling: f64,
    leak: f64,
    door_consumption: f64,
    length: f64,
    is_holding_parking_brake_off: bool,
    short_circuit_seconds: f64,
}

impl Air {
    pub fn new(
        compressor: &CompressorSettings,
        length: f64,
        main_pipe_volume_litres: f64,
        air_bar: f64,
        brake_pipe_bar: f64,
        links: &mut Links,
    ) -> Self {
        // The settings are in bar of the whole main system.
        let volume_litres = MAIN_RESERVOIR_LITRES + main_pipe_volume_litres;
        let is_holding_parking_brake_off = air_bar > PARKING_RELEASE_BAR;
        links.is_parking_brake_applied = !is_holding_parking_brake_off;
        Self {
            reservoir: AirTank {
                volume_litres: MAIN_RESERVOIR_LITRES,
                bar: air_bar,
            },
            pantograph_tank: AirTank {
                volume_litres: PANTOGRAPH_TANK_LITRES,
                bar: air_bar,
            },
            equalising_reservoir_bar: brake_pipe_bar,
            start_bar: compressor.start_bar,
            stop_bar: compressor.stop_bar,
            filling: compressor.filling_bar_per_second * volume_litres,
            leak: compressor.leak_bar_per_second * volume_litres,
            door_consumption: compressor.door_bar_per_second * volume_litres,
            length,
            is_holding_parking_brake_off,
            short_circuit_seconds: 0.0,
        }
    }

    pub fn memory(&self) -> AirMemory {
        AirMemory {
            reservoir_bar: self.reservoir.bar,
            pantograph_tank_bar: self.pantograph_tank.bar,
            equalising_reservoir_bar: self.equalising_reservoir_bar,
            is_holding_parking_brake_off: self.is_holding_parking_brake_off,
            short_circuit_seconds: self.short_circuit_seconds,
        }
    }

    pub fn restore_memory(&mut self, memory: AirMemory) {
        self.reservoir.bar = memory.reservoir_bar;
        self.pantograph_tank.bar = memory.pantograph_tank_bar;
        self.equalising_reservoir_bar = memory.equalising_reservoir_bar;
        self.is_holding_parking_brake_off = memory.is_holding_parking_brake_off;
        self.short_circuit_seconds = memory.short_circuit_seconds;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        positions: &mut Positions,
        is_leading: bool,
        speed: f64,
        step_seconds: f64,
        brake_pipe: &mut AirTank,
        main_pipe: &mut AirTank,
        links: &mut Links,
        output: &mut StepOutput,
    ) {
        if positions.is_on(Control::FaultMainPipe) {
            main_pipe.take(BROKEN_MAIN_PIPE_FLOW * main_pipe.bar * step_seconds);
        }
        if positions.is_on(Control::FaultBrakePipe) {
            brake_pipe.take(BROKEN_BRAKE_PIPE_FLOW * brake_pipe.bar * step_seconds);
        }

        let turning_bar = if links.is_compressor_running {
            self.stop_bar
        } else {
            self.start_bar
        };
        let is_asked = links.is_converter_running
            && positions.is_on(Control::BreakerCompressor)
            && self.reservoir.bar < turning_bar;
        // A short circuit draws for a moment before its breaker trips.
        let is_shorted = is_asked && positions.is_on(Control::FaultCompressor);
        self.short_circuit_seconds = if is_shorted {
            self.short_circuit_seconds + step_seconds
        } else {
            0.0
        };
        if self.short_circuit_seconds >= SHORT_CIRCUIT_TRIP_SECONDS {
            positions.move_to(Control::BreakerCompressor, 0.0, output);
        }
        links.is_compressor_running = is_asked && !is_shorted;
        if links.is_compressor_running {
            self.reservoir.bar += self.filling * step_seconds / self.reservoir.volume_litres;
        }
        let door_consumption = self.door_consumption * f64::from(links.moving_door_sides);
        self.reservoir
            .take((self.leak + door_consumption) * step_seconds);
        self.reservoir.exchange(main_pipe, FREE_FLOW, step_seconds);

        main_pipe.through_check_valve(
            &mut self.pantograph_tank,
            PANTOGRAPH_VALVE_FLOW,
            step_seconds,
        );
        let turning_bar = if links.is_auxiliary_compressor_running {
            AUXILIARY_STOP_BAR
        } else {
            AUXILIARY_START_BAR
        };
        links.is_auxiliary_compressor_running = positions.is_on(Control::Pantograph)
            && positions.is_on(Control::BreakerAuxiliaryCompressor)
            && links.battery_volts > 0.0
            && self.pantograph_tank.bar < turning_bar;
        if links.is_auxiliary_compressor_running {
            self.pantograph_tank.bar +=
                AUXILIARY_BAR_LITRES_PER_SECOND * step_seconds / self.pantograph_tank.volume_litres;
        }

        // The emergency valve of the loop, and the push button, work without the brake handle.
        let is_emergency =
            !links.is_emergency_loop_closed || positions.is_on(Control::EmergencyButton);
        if is_leading {
            let handle = match positions.get(Control::AirBrake) as u8 {
                _ if is_emergency => Brake::Emergency,
                0 => Brake::Release,
                1 => Brake::Hold,
                2 => Brake::Apply,
                _ => Brake::Emergency,
            };
            self.equalising_reservoir_bar =
                next_reservoir_bar(self.equalising_reservoir_bar, handle, step_seconds);
            // The valve feeds the pipe from the main pipe only, never above its pressure. A main
            // pipe that is lower does not empty it.
            let highest_bar = main_pipe.bar.max(brake_pipe.bar);
            let target_bar = self.equalising_reservoir_bar.min(highest_bar);
            let reached_share = -(-step_seconds * PRESSURE_WAVE_SPEED / self.length).exp_m1();
            let rise_bar = (target_bar - brake_pipe.bar) * reached_share;
            if rise_bar > 0.0 {
                main_pipe.feed(brake_pipe, rise_bar);
            } else {
                brake_pipe.bar += rise_bar;
            }
        } else if is_emergency {
            brake_pipe.bar = next_reservoir_bar(brake_pipe.bar, Brake::Emergency, step_seconds);
        }

        let turning_bar = if self.is_holding_parking_brake_off {
            PARKING_APPLY_BAR
        } else {
            PARKING_RELEASE_BAR
        };
        self.is_holding_parking_brake_off = main_pipe.bar > turning_bar;
        // Estimated: the spring only sets at a stand, then stays until air or hand release it.
        links.is_parking_brake_applied = !self.is_holding_parking_brake_off
            && !positions.is_on(Control::ParkingBrake)
            && (links.is_parking_brake_applied || speed.abs() < PARKING_APPLY_SPEED);

        links.main_reservoir_bar = self.reservoir.bar;
        links.pantograph_tank_bar = self.pantograph_tank.bar;
        links.equalising_reservoir_bar = is_leading.then_some(self.equalising_reservoir_bar);
    }
}
