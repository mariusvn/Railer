//! VACMA: the driver holds a pedal, and lets it go now and then, or the train brakes.

use railer_train::{CabLamp, StepOutput};
use serde::{Deserialize, Serialize};

use super::rules::Control;
use super::{Equipment, EquipmentInput, EquipmentState, VehicleStatus};

// Seconds: the tone, then the emergency braking.
const HELD_TONE_SECONDS: f64 = 55.0;
const HELD_STOP_SECONDS: f64 = 60.0;
const RELEASED_TONE_SECONDS: f64 = 2.5;
const RELEASED_STOP_SECONDS: f64 = 5.0;
// Kilometres per hour. The lower one is estimated.
const ARMED_ABOVE: f64 = 3.0;
const DISARMED_BELOW: f64 = 2.0;
/// Metres per second.
const STANDSTILL_SPEED: f64 = 0.05;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct Vacma {
    is_armed: bool,
    held_seconds: f64,
    released_seconds: f64,
    was_held: bool,
    pub is_braking: bool,
}

impl Vacma {
    /// Returns the lamp of the tone.
    pub fn update(&mut self, is_held: bool, speed: f64, step_seconds: f64) -> CabLamp {
        let is_pressed_again = is_held && !self.was_held;
        self.was_held = is_held;
        if self.is_braking && speed.abs() < STANDSTILL_SPEED && is_pressed_again {
            self.is_braking = false;
        }
        let turning_speed = if self.is_armed {
            DISARMED_BELOW
        } else {
            ARMED_ABOVE
        };
        self.is_armed = speed.abs() * 3.6 > turning_speed;
        self.held_seconds = if self.is_armed && is_held {
            self.held_seconds + step_seconds
        } else {
            0.0
        };
        self.released_seconds = if self.is_armed && !is_held {
            self.released_seconds + step_seconds
        } else {
            0.0
        };
        self.is_braking |= self.held_seconds >= HELD_STOP_SECONDS
            || self.released_seconds >= RELEASED_STOP_SECONDS;
        let is_tone_on = self.held_seconds >= HELD_TONE_SECONDS
            || self.released_seconds >= RELEASED_TONE_SECONDS;
        if is_tone_on && !self.is_braking {
            CabLamp::Flashing
        } else {
            CabLamp::Off
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct VigilanceState {
    pub lamp: CabLamp,
    pub is_braking: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VigilanceSettings {}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct VigilanceMemory {
    vacma: Vacma,
}

impl VigilanceSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        Ok(())
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(VigilanceMemory::default())
    }
}

// All that the equipment holds is what a save keeps.
impl Equipment for VigilanceMemory {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        _output: &mut StepOutput,
    ) {
        let controls = input.controls;
        let is_active = controls.is_leading
            && !controls.positions.is_on(Control::IsolateVigilance)
            && !controls.is_safety_isolated;
        let mut lamp = if is_active {
            self.vacma.update(
                controls.positions.is_on(Control::Vigilance),
                input.speed,
                input.step_seconds,
            )
        } else {
            self.vacma = Vacma::default();
            CabLamp::Off
        };
        if controls.positions.is_on(Control::VigilanceTest) {
            lamp = CabLamp::Flashing;
        }
        status.vigilance = Some(VigilanceState {
            lamp,
            is_braking: self.vacma.is_braking,
        });
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::Vigilance(*self)
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::Vigilance(memory) = state {
            *self = memory;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_released_pedal_brakes_until_it_is_pressed_at_a_standstill() {
        let mut vacma = Vacma::default();
        for _ in 0..600 {
            vacma.update(false, 10.0, 0.01);
        }
        assert!(vacma.is_braking);
        vacma.update(true, 10.0, 0.01);
        assert!(vacma.is_braking);
        vacma.update(false, 0.0, 0.01);
        vacma.update(true, 0.0, 0.01);
        assert!(!vacma.is_braking);
    }
}
