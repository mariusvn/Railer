//! Sand under the first axle of the first motor bogie in the direction of travel. One box at each
//! end.

use railer_train::StepOutput;
use railer_train_parts::parts::AirTank;
use serde::{Deserialize, Serialize};

use crate::brake_panel::MOTOR_BOGIES;
use crate::controls::{Control, Positions};
use crate::vehicle::Links;

pub(crate) const BOX_LITRES: f64 = 60.0;
/// A box lasts about 140 minutes.
const LITRES_PER_SECOND: f64 = BOX_LITRES / (140.0 * 60.0);
/// The first axle carries half of its bogie.
const SANDED_SHARE: f64 = 0.5;
// Estimated, down to the end. Kilometres per hour: no automatic sanding at low speed.
const FAST_ABOVE: f64 = 30.0;
const SLOW_BELOW: f64 = 28.0;
/// Metres per second.
const SLIP_SPEED: f64 = 0.3;
const SECONDS_AFTER_SLIP: f64 = 3.0;
const LOWEST_STARTING_BAR: f64 = 4.0;
const LOWEST_HOLDING_BAR: f64 = 3.5;
const AIR_BAR_LITRES_PER_SECOND: f64 = 1.0;

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) struct Sanding {
    /// At the front end, then at the rear one.
    boxes_litres: [f64; 2],
    is_fast: bool,
    has_air: bool,
    seconds_after_slip: f64,
}

impl Sanding {
    pub fn new() -> Self {
        Self {
            boxes_litres: [BOX_LITRES; 2],
            is_fast: false,
            has_air: false,
            seconds_after_slip: 0.0,
        }
    }

    pub fn step(
        &mut self,
        positions: &Positions,
        speed: f64,
        step_seconds: f64,
        main_pipe: &mut AirTank,
        links: &mut Links,
        output: &mut StepOutput,
    ) {
        if positions.is_on(Control::FaultSandEmpty) {
            self.boxes_litres = [0.0; 2];
        }
        let kilometres_per_hour = speed.abs() * 3.6;
        let turning_speed = if self.is_fast { SLOW_BELOW } else { FAST_ABOVE };
        self.is_fast = kilometres_per_hour > turning_speed;
        let turning_bar = if self.has_air {
            LOWEST_HOLDING_BAR
        } else {
            LOWEST_STARTING_BAR
        };
        self.has_air = main_pipe.bar > turning_bar;
        self.seconds_after_slip = if links.wheel_slip > SLIP_SPEED {
            SECONDS_AFTER_SLIP
        } else {
            (self.seconds_after_slip - step_seconds).max(0.0)
        };

        let is_automatic = positions.is_on(Control::SandingAutomatic)
            && self.is_fast
            && (self.seconds_after_slip > 0.0 || links.is_emergency);
        let travel = if speed == 0.0 {
            positions.direction()
        } else {
            speed
        };
        let end = usize::from(travel < 0.0);
        links.is_sanding = (is_automatic || positions.is_on(Control::Sanding))
            && links.is_prepared
            && positions.is_on(Control::BreakerSanding)
            && self.has_air
            && self.boxes_litres[end] > 0.0;
        if links.is_sanding {
            self.boxes_litres[end] =
                (self.boxes_litres[end] - LITRES_PER_SECOND * step_seconds).max(0.0);
            main_pipe.take(AIR_BAR_LITRES_PER_SECOND * step_seconds);
            if let Some(effort) = output.wheels.get_mut(MOTOR_BOGIES[end]) {
                effort.sanded_share = SANDED_SHARE;
            }
        }
        links.sand_litres = self.boxes_litres[end];
    }
}
