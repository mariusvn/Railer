//! Electromagnets of the two motor bogies, lowered by air onto the rails in an emergency.

use railer_train::StepOutput;
use railer_train_parts::checks::approach;
use railer_train_parts::parts::AirTank;
use railer_train_parts::simple::track_brake::TrackBrakeSettings;

use crate::controls::{Control, Positions};
use crate::vehicle::Links;

// Kilometres per hour.
const LOWEST_LOWERING_SPEED: f64 = 18.0;
const LOWEST_HOLDING_SPEED: f64 = 15.0;
// Three lowerings from a full tank without the main pipe. Estimated.
const TANK_LITRES: f64 = 50.0;
const BAR_PER_LOWERING: f64 = 1.4;
const LOWEST_LOWERING_BAR: f64 = 5.0;
/// Litres per second and per bar, through the check valve.
const TANK_VALVE_FLOW: f64 = 2.0;

pub(crate) struct TrackBrakes {
    settings: Option<TrackBrakeSettings>,
    tank: AirTank,
    is_down: bool,
    force_newtons: f64,
}

impl TrackBrakes {
    pub fn new(settings: Option<&TrackBrakeSettings>, tank_bar: f64) -> Self {
        Self {
            settings: settings.cloned(),
            tank: AirTank {
                volume_litres: TANK_LITRES,
                bar: tank_bar,
            },
            is_down: false,
            force_newtons: 0.0,
        }
    }

    /// Tank bar, whether the magnets are down, and their force.
    pub fn memory(&self) -> (f64, bool, f64) {
        (self.tank.bar, self.is_down, self.force_newtons)
    }

    pub fn restore_memory(&mut self, (tank_bar, is_down, force_newtons): (f64, bool, f64)) {
        self.tank.bar = tank_bar;
        self.is_down = is_down;
        self.force_newtons = force_newtons;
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
        main_pipe.through_check_valve(&mut self.tank, TANK_VALVE_FLOW, step_seconds);
        links.track_brake_tank_bar = self.tank.bar;
        let Some(settings) = &self.settings else {
            return;
        };
        let lowest_speed = if self.is_down {
            LOWEST_HOLDING_SPEED
        } else {
            LOWEST_LOWERING_SPEED
        };
        let is_asked = links.is_emergency
            && links.is_prepared
            && positions.is_on(Control::BreakerTrackBrake)
            && speed.abs() * 3.6 > lowest_speed;
        if is_asked && !self.is_down && self.tank.bar >= LOWEST_LOWERING_BAR {
            self.is_down = true;
            self.tank.take(BAR_PER_LOWERING * TANK_LITRES);
        }
        self.is_down &= is_asked;
        let target_newtons = if self.is_down {
            settings.force_newtons
        } else {
            0.0
        };
        self.force_newtons = approach(
            self.force_newtons,
            target_newtons,
            settings.force_newtons / settings.application_seconds * step_seconds,
        );
        output.track_brake_newtons += self.force_newtons;
        links.is_track_brake_down = self.is_down;
        links.track_brake_tank_bar = self.tank.bar;
    }
}
