//! Repeats the closed signals in the cab, and stops the train of a driver who does not react.
//! Section 10 of docs/vehicles/z27500.md.

use serde::Deserialize;

use super::{CabLamp, Effort, Equipment, EquipmentInput, TracksideMessage, VehicleStatus};
use crate::format::ensure_positive;
use crate::world::STEP_SECONDS;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignalRepetitionSettings {
    /// Time the driver has to press and release the button.
    pub acknowledge_seconds: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SignalRepetitionState {
    /// Flashes until the driver reacts, then stays on until the next open signal.
    pub lamp: CabLamp,
    /// Before the emergency braking. Missing when there is nothing to acknowledge.
    pub seconds_to_acknowledge: Option<f64>,
    /// Until the driver acknowledges.
    pub is_emergency_braking: bool,
}

struct SignalRepetition {
    settings: SignalRepetitionSettings,
    state: SignalRepetitionState,
    was_button_held: bool,
}

impl SignalRepetitionSettings {
    pub(super) fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("acknowledge_seconds", self.acknowledge_seconds)
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(SignalRepetition {
            settings: self.clone(),
            state: SignalRepetitionState::default(),
            was_button_held: false,
        })
    }
}

impl Equipment for SignalRepetition {
    fn step(&mut self, input: &EquipmentInput, status: &mut VehicleStatus) -> Effort {
        let is_button_held = input.controls.acknowledge;
        let is_button_released = self.was_button_held && !is_button_held;
        self.was_button_held = is_button_held;
        if !input.reads_signals {
            self.state = SignalRepetitionState::default();
            status.signal_repetition = None;
            return Effort::default();
        }

        let state = &mut self.state;
        if let Some(seconds) = &mut state.seconds_to_acknowledge {
            *seconds = (*seconds - STEP_SECONDS).max(0.0);
            state.is_emergency_braking |= *seconds == 0.0;
            if is_button_held {
                state.lamp = CabLamp::Steady;
            }
            // A button blocked down must not acknowledge every signal.
            if is_button_released {
                *state = SignalRepetitionState {
                    lamp: CabLamp::Steady,
                    ..Default::default()
                };
            }
        }
        status.signal_repetition = Some(*state);
        Effort::default()
    }

    fn receive(&mut self, message: &TracksideMessage) {
        match message {
            TracksideMessage::Crocodile {
                is_signal_closed: true,
            } => {
                self.state.lamp = CabLamp::Flashing;
                self.state.seconds_to_acknowledge = Some(self.settings.acknowledge_seconds);
            }
            TracksideMessage::Crocodile {
                is_signal_closed: false,
            } if self.state.seconds_to_acknowledge.is_none() => self.state.lamp = CabLamp::Off,
            _ => {}
        }
    }
}
