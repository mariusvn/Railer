//! The emergency loop, KVB, signal repetition, VACMA, and the traction cut that follows any stop.
//! A system without supply leaves its contact open. Its isolating switch closes it.

use railer_train::{CabLamp, SafetyStop, StepInput, TracksideMessage};
use railer_train_parts::parts::is_safety_loop_closed;
use railer_train_parts::simple::signal_repetition::{
    SignalRepetition, SignalRepetitionMemory, SignalRepetitionSettings,
};
use railer_train_parts::simple::speed_control::{
    SpeedControl, SpeedControlInput, SpeedControlMemory, SpeedControlSettings,
};
use railer_train_parts::simple::vigilance::Vacma;
use serde::{Deserialize, Serialize};

use crate::controls::{Control, Positions};
use crate::vehicle::Links;

/// What changes, for a saved game.
#[derive(Deserialize, Serialize)]
pub(crate) struct SafetyMemory {
    speed_control: Option<SpeedControlMemory>,
    signal_repetition: Option<SignalRepetitionMemory>,
    vacma: Vacma,
    is_traction_cut: bool,
    has_been_prepared: bool,
}

pub(crate) struct Safety {
    speed_control: Option<SpeedControl>,
    signal_repetition: Option<SignalRepetition>,
    vacma: Vacma,
    /// The traction only comes back once the power lever has gone through zero.
    is_traction_cut: bool,
    /// The 72 V of a train that was never prepared is not lost.
    has_been_prepared: bool,
}

impl Safety {
    pub fn new(
        is_ready: bool,
        speed_control: Option<&SpeedControlSettings>,
        signal_repetition: Option<&SignalRepetitionSettings>,
    ) -> Self {
        Self {
            speed_control: speed_control.cloned().map(SpeedControl::new),
            signal_repetition: signal_repetition.cloned().map(SignalRepetition::new),
            vacma: Vacma::default(),
            is_traction_cut: !is_ready,
            has_been_prepared: is_ready,
        }
    }

    pub fn memory(&self) -> SafetyMemory {
        SafetyMemory {
            speed_control: self.speed_control.as_ref().map(SpeedControl::memory),
            signal_repetition: self
                .signal_repetition
                .as_ref()
                .map(SignalRepetition::memory),
            vacma: self.vacma,
            is_traction_cut: self.is_traction_cut,
            has_been_prepared: self.has_been_prepared,
        }
    }

    pub fn has_the_systems_of(&self, memory: &SafetyMemory) -> bool {
        self.speed_control.is_some() == memory.speed_control.is_some()
            && self.signal_repetition.is_some() == memory.signal_repetition.is_some()
    }

    pub fn restore_memory(&mut self, memory: SafetyMemory) {
        if let (Some(speed_control), Some(saved)) = (&mut self.speed_control, memory.speed_control)
        {
            speed_control.restore_memory(saved);
        }
        if let (Some(repetition), Some(saved)) =
            (&mut self.signal_repetition, memory.signal_repetition)
        {
            repetition.restore_memory(saved);
        }
        self.vacma = memory.vacma;
        self.is_traction_cut = memory.is_traction_cut;
        self.has_been_prepared = memory.has_been_prepared;
    }

    /// Returns why the train brakes by itself.
    pub fn step(
        &mut self,
        positions: &Positions,
        input: &StepInput,
        is_train_line_on: bool,
        links: &mut Links,
    ) -> Option<SafetyStop> {
        self.has_been_prepared |= links.is_prepared;
        // Only the systems of the leading cab watch. Each is active, or isolated, or without
        // supply, which opens its contact.
        let is_prepared = links.is_prepared;
        let supply_of = |breaker: Control, isolating: Control| {
            let is_wanted = input.is_leading
                && !positions.is_on(isolating)
                && !positions.is_on(Control::SafetyIsolation);
            let is_fed = is_prepared && positions.is_on(breaker);
            (is_wanted && is_fed, is_wanted && !is_fed)
        };
        let (reads_speed, is_speed_unfed) = supply_of(Control::BreakerKvb, Control::IsolateKvb);
        let (reads_signals, is_repetition_unfed) = supply_of(
            Control::BreakerSignalRepetition,
            Control::IsolateSignalRepetition,
        );
        let (is_vigilance_on, is_vigilance_unfed) =
            supply_of(Control::BreakerVigilance, Control::IsolateVigilance);

        links.speed_control = self.speed_control.as_mut().and_then(|speed_control| {
            speed_control.update(&SpeedControlInput {
                speed: input.speed,
                step_seconds: input.step_seconds,
                train_length: input.train_length,
                reads_signals: reads_speed,
                power: positions.get(Control::Power),
                pass_closed_signal: positions.is_on(Control::PassClosedSignal),
                train_data: None,
            })
        });
        links.signal_repetition = self.signal_repetition.as_mut().and_then(|repetition| {
            repetition.update(
                positions.is_on(Control::Acknowledge),
                reads_signals,
                input.step_seconds,
            )
        });
        links.vigilance_lamp = if is_vigilance_on {
            self.vacma.update(
                positions.is_on(Control::Vigilance),
                input.speed,
                input.step_seconds,
            )
        } else {
            self.vacma = Vacma::default();
            CabLamp::Off
        };
        links.is_vigilance_stop = self.vacma.is_braking;

        let speed_cause = links.speed_control.and_then(|state| state.emergency_cause);
        let is_not_acknowledged = links
            .signal_repetition
            .is_some_and(|state| state.is_emergency_braking);
        links.is_emergency_ordered = !is_safety_loop_closed(
            links.is_prepared,
            &[
                !positions.is_brake_handle_in_emergency(),
                !is_speed_unfed && speed_cause.is_none(),
                !is_repetition_unfed && !is_not_acknowledged,
                !is_vigilance_unfed && !links.is_vigilance_stop,
            ],
        );
        links.is_emergency_loop_closed = !links.is_emergency_ordered && !is_train_line_on;
        let is_button_pressed = positions.is_on(Control::EmergencyButton);
        links.is_emergency = !links.is_emergency_loop_closed || is_button_pressed;

        if links.is_emergency || !links.is_door_loop_closed || !links.is_line_breaker_closed {
            self.is_traction_cut = true;
        } else if positions.get(Control::Power) <= 0.0 {
            self.is_traction_cut = false;
        }
        links.is_traction_allowed = !self.is_traction_cut;

        let is_supply_lost =
            !links.is_prepared || is_speed_unfed || is_repetition_unfed || is_vigilance_unfed;
        if speed_cause == Some(SafetyStop::ClosedSignalPassed) {
            speed_cause
        } else if is_not_acknowledged {
            Some(SafetyStop::NotAcknowledged)
        } else if speed_cause.is_some() {
            speed_cause
        } else if links.is_vigilance_stop {
            Some(SafetyStop::Vigilance)
        } else if self.has_been_prepared && is_supply_lost {
            Some(SafetyStop::PowerLost)
        } else {
            is_button_pressed.then_some(SafetyStop::EmergencyButton)
        }
    }

    pub fn receive(&mut self, message: &TracksideMessage) {
        if let Some(speed_control) = &mut self.speed_control {
            speed_control.receive(message);
        }
        if let Some(signal_repetition) = &mut self.signal_repetition {
            signal_repetition.receive(message);
        }
    }
}
