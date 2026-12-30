//! The battery, its contactors and the preparation line: the permanent and prepared 72 V.

use railer_train::StepOutput;
use serde::{Deserialize, Serialize};

use crate::controls::{Control, Positions, Reason};
use crate::vehicle::Links;

// Estimated: a prepared train that nothing charges lasts about an hour and a half.
const CAPACITY_AMPERE_HOURS: f64 = 133.0;
const PERMANENT_AMPERES: f64 = 1.0;
const PREPARED_AMPERES: f64 = 39.0;
const AUXILIARY_COMPRESSOR_AMPERES: f64 = 20.0;
const CHARGING_AMPERES: f64 = 30.0;

const CHARGING_VOLTS: f64 = 78.0;
const EMPTY_VOLTS: f64 = 60.0;
const FULL_VOLTS: f64 = 72.0;
/// Estimated. A flat battery recovers once unloaded, enough to prepare the train again.
const VOLTS_LOST_PER_AMPERE: f64 = 0.09;
const LOWEST_CLOSING_VOLTS: f64 = 66.0;
const LOWEST_HOLDING_VOLTS: f64 = 63.0;
/// Estimated. Leaves the time to close the line breaker on a flat battery.
const UNDER_VOLTAGE_SECONDS: f64 = 60.0;

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) struct Battery {
    /// From 0, empty, to 1.
    charge: f64,
    under_voltage_seconds: f64,
    was_pressed: bool,
}

impl Battery {
    pub fn new(is_prepared: bool, links: &mut Links) -> Self {
        links.battery_volts = if is_prepared {
            CHARGING_VOLTS
        } else {
            FULL_VOLTS - PERMANENT_AMPERES * VOLTS_LOST_PER_AMPERE
        };
        Self {
            charge: 1.0,
            under_voltage_seconds: 0.0,
            was_pressed: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        positions: &Positions,
        is_pressed_by_train: bool,
        is_leading: bool,
        is_line_fed: bool,
        step_seconds: f64,
        links: &mut Links,
        output: &mut StepOutput,
    ) {
        if positions.is_on(Control::DepotHelp) {
            self.charge = 1.0;
        }
        let load_amperes = PERMANENT_AMPERES
            + if links.is_prepared {
                PREPARED_AMPERES
            } else {
                0.0
            }
            + if links.is_auxiliary_compressor_running {
                AUXILIARY_COMPRESSOR_AMPERES
            } else {
                0.0
            };
        // The converter charges the battery.
        let is_charging = links.is_converter_running;
        let volts = if is_charging {
            CHARGING_VOLTS
        } else {
            EMPTY_VOLTS + (FULL_VOLTS - EMPTY_VOLTS) * self.charge
                - load_amperes * VOLTS_LOST_PER_AMPERE
        };
        let gained_amperes = if is_charging {
            CHARGING_AMPERES
        } else {
            -load_amperes
        };
        self.charge = (self.charge
            + gained_amperes * step_seconds / 3600.0 / CAPACITY_AMPERE_HOURS)
            .clamp(0.0, 1.0);

        let is_under_voltage = links.is_prepared && volts < LOWEST_HOLDING_VOLTS;
        self.under_voltage_seconds = if is_under_voltage {
            self.under_voltage_seconds + step_seconds
        } else {
            0.0
        };

        let is_breaker_closed = positions.is_on(Control::BreakerPrepare);
        let can_close = volts > LOWEST_CLOSING_VOLTS;
        let is_pressed = positions.is_on(Control::Prepare) || is_pressed_by_train;
        // The leading vehicle feeds the preparation line, which then holds itself. The others
        // close while it is fed.
        let is_asked = if is_leading {
            links.is_prepared || (is_pressed && can_close)
        } else {
            is_line_fed && (links.is_prepared || can_close)
        };
        links.is_prepared =
            is_breaker_closed && is_asked && self.under_voltage_seconds <= UNDER_VOLTAGE_SECONDS;

        if is_pressed && !self.was_pressed && !links.is_prepared {
            if !is_breaker_closed {
                output.refusal = Some(Reason::BreakerOpen as usize);
            } else if !can_close {
                output.refusal = Some(Reason::BatteryTooLow as usize);
            }
        }
        self.was_pressed = is_pressed;
        links.battery_volts = volts;
    }
}
