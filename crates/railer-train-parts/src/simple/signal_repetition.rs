//! Repeats the closed signals in the cab, and stops the train of a driver who does not react.
//! Section 10 of docs/vehicles/z27500.md.

use railer_train::{CabLamp, StepOutput, TracksideMessage};
use serde::{Deserialize, Serialize};

use super::{Equipment, EquipmentInput, EquipmentState, VehicleStatus};
use crate::checks::ensure_positive;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignalRepetitionSettings {
    /// Time the driver has to press and release the button.
    pub acknowledge_seconds: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct SignalRepetitionState {
    /// Flashes until the driver reacts, then stays on until the next open signal.
    pub lamp: CabLamp,
    /// Before the emergency braking. Missing when there is nothing to acknowledge.
    pub seconds_to_acknowledge: Option<f64>,
    /// Until the driver acknowledges.
    pub is_emergency_braking: bool,
}

/// What changes, for a saved game.
#[derive(Deserialize, Serialize)]
pub struct SignalRepetitionMemory {
    state: SignalRepetitionState,
    was_button_held: bool,
}

pub struct SignalRepetition {
    settings: SignalRepetitionSettings,
    state: SignalRepetitionState,
    was_button_held: bool,
}

impl SignalRepetitionSettings {
    pub fn validate(&self) -> anyhow::Result<()> {
        ensure_positive("acknowledge_seconds", self.acknowledge_seconds)
    }

    pub(super) fn build(&self) -> Box<dyn Equipment> {
        Box::new(SignalRepetition::new(self.clone()))
    }
}

impl SignalRepetition {
    pub fn new(settings: SignalRepetitionSettings) -> Self {
        Self {
            settings,
            state: SignalRepetitionState::default(),
            was_button_held: false,
        }
    }

    pub fn memory(&self) -> SignalRepetitionMemory {
        SignalRepetitionMemory {
            state: self.state,
            was_button_held: self.was_button_held,
        }
    }

    pub fn restore_memory(&mut self, memory: SignalRepetitionMemory) {
        self.state = memory.state;
        self.was_button_held = memory.was_button_held;
    }

    /// Missing, and forgotten, while it does not read the signals.
    pub fn update(
        &mut self,
        is_button_held: bool,
        reads_signals: bool,
        step_seconds: f64,
    ) -> Option<SignalRepetitionState> {
        let is_button_released = self.was_button_held && !is_button_held;
        self.was_button_held = is_button_held;
        if !reads_signals {
            self.state = SignalRepetitionState::default();
            return None;
        }

        let state = &mut self.state;
        if let Some(seconds) = &mut state.seconds_to_acknowledge {
            *seconds = (*seconds - step_seconds).max(0.0);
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
        Some(*state)
    }

    pub fn receive(&mut self, message: &TracksideMessage) {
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

impl Equipment for SignalRepetition {
    fn step(
        &mut self,
        input: &EquipmentInput,
        status: &mut VehicleStatus,
        _output: &mut StepOutput,
    ) {
        status.signal_repetition = self.update(
            input.controls.acknowledge,
            input.reads_signals,
            input.step_seconds,
        );
    }

    fn start(&mut self, _is_ready: bool, status: &mut VehicleStatus) {
        status.acknowledge_limit_seconds = Some(self.settings.acknowledge_seconds);
    }

    fn receive(&mut self, message: &TracksideMessage) {
        SignalRepetition::receive(self, message);
    }

    fn state(&self) -> EquipmentState {
        EquipmentState::SignalRepetition(self.memory())
    }

    fn set_state(&mut self, state: EquipmentState) {
        if let EquipmentState::SignalRepetition(memory) = state {
            self.restore_memory(memory);
        }
    }
}
