//! Pantograph, line breaker and auxiliary converter.

use railer_train::StepOutput;
use railer_train_parts::checks::approach;
use serde::{Deserialize, Serialize};

use crate::controls::{Control, Positions, Reason};
use crate::vehicle::Links;

// Estimated.
const PANTOGRAPH_RISE_SECONDS: f64 = 6.0;
const PANTOGRAPH_LOWERING_SECONDS: f64 = 4.0;
const LOWEST_RISING_BAR: f64 = 4.0;
const LOWEST_HOLDING_BAR: f64 = 3.5;
const CLOSING_HOLD_SECONDS: f64 = 1.0;
const LOWEST_CLOSING_VOLTS: f64 = 1000.0;
const LOWEST_HOLDING_VOLTS: f64 = 900.0;
/// Estimated.
const OVERLOAD_AMPERES: f64 = 2500.0;
const CONVERTER_START_SECONDS: f64 = 2.0;

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) struct HighVoltage {
    is_pantograph_asked_up: bool,
    closing_seconds: f64,
    bus_fed_seconds: f64,
    was_close_pressed: bool,
}

impl HighVoltage {
    pub fn new(is_ready: bool) -> Self {
        Self {
            is_pantograph_asked_up: is_ready,
            closing_seconds: 0.0,
            bus_fed_seconds: if is_ready {
                CONVERTER_START_SECONDS
            } else {
                0.0
            },
            was_close_pressed: false,
        }
    }

    pub fn step(
        &mut self,
        positions: &Positions,
        is_held_by_train: bool,
        wire_volts: f64,
        step_seconds: f64,
        links: &mut Links,
        output: &mut StepOutput,
    ) {
        let is_pantograph_ordered = positions.is_on(Control::Pantograph) && links.is_prepared;
        let lowest_bar = if self.is_pantograph_asked_up {
            LOWEST_HOLDING_BAR
        } else {
            LOWEST_RISING_BAR
        };
        self.is_pantograph_asked_up = is_pantograph_ordered
            && if self.is_pantograph_asked_up {
                links.pantograph_tank_bar >= lowest_bar
            } else {
                links.pantograph_tank_bar > lowest_bar
            };
        let (target_height, travel_seconds) = if self.is_pantograph_asked_up {
            (1.0, PANTOGRAPH_RISE_SECONDS)
        } else {
            (0.0, PANTOGRAPH_LOWERING_SECONDS)
        };

        // The breaker opens first, then the pantograph leaves the wire.
        links.line_voltage_volts = if links.pantograph_height >= 1.0 && self.is_pantograph_asked_up
        {
            wire_volts
        } else {
            0.0
        };
        links.pantograph_height = approach(
            links.pantograph_height,
            target_height,
            step_seconds / travel_seconds,
        );

        let volts = links.line_voltage_volts;
        let is_ordered = positions.is_on(Control::LineBreaker);
        let is_pressed = positions.is_on(Control::LineBreakerClose);
        let can_close = is_ordered
            && links.is_prepared
            && !links.is_vigilance_stop
            && volts > LOWEST_CLOSING_VOLTS;
        self.closing_seconds = if (is_pressed || is_held_by_train) && can_close {
            self.closing_seconds + step_seconds
        } else {
            0.0
        };
        if is_pressed && !self.was_close_pressed && !links.is_line_breaker_closed {
            if !is_ordered {
                output.refusal = Some(Reason::BreakerSwitchOff as usize);
            } else if !links.is_prepared {
                output.refusal = Some(Reason::NotPrepared as usize);
            } else if volts <= LOWEST_CLOSING_VOLTS {
                output.refusal = Some(Reason::NoLineVoltage as usize);
            }
        }
        self.was_close_pressed = is_pressed;
        if self.closing_seconds >= CLOSING_HOLD_SECONDS {
            links.is_line_breaker_closed = true;
        }
        if !is_ordered
            || !links.is_prepared
            || links.is_vigilance_stop
            || volts < LOWEST_HOLDING_VOLTS
            || links.line_current_amperes > OVERLOAD_AMPERES
        {
            links.is_line_breaker_closed = false;
        }

        links.bus_voltage_volts = if links.is_line_breaker_closed {
            volts
        } else {
            0.0
        };
        self.bus_fed_seconds =
            if links.bus_voltage_volts > 0.0 && positions.is_on(Control::BreakerConverter) {
                (self.bus_fed_seconds + step_seconds).min(CONVERTER_START_SECONDS)
            } else {
                0.0
            };
        links.is_converter_running = self.bus_fed_seconds >= CONVERTER_START_SECONDS;
    }
}
