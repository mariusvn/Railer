//! What the safety systems of the leading cab show, rebuilt from the values they publish.

use railer_train::names::values;
use railer_train::{CabLamp, ShortText, Value};

use super::Train;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SignalRepetitionState {
    /// Flashes until the driver reacts, then stays on until the next open signal.
    pub lamp: CabLamp,
    /// Before the emergency braking. Missing when there is nothing to acknowledge.
    pub seconds_to_acknowledge: Option<f64>,
    /// Until the driver acknowledges.
    pub is_emergency_braking: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpeedControlState {
    /// Now, to respect all that the balises have announced. Missing until the first ones.
    pub permitted_kilometres_per_hour: Option<f64>,
    /// The limit that holds here, whatever comes next.
    pub limit_kilometres_per_hour: Option<f64>,
    /// The next lower speed, or closed signal, that the balises have announced.
    pub target: Option<SpeedTarget>,
    /// Up to three characters, yellow, on the left.
    pub auxiliary_display: ShortText,
    /// Up to three characters, green, on the right.
    pub main_display: ShortText,
    /// Lamp V and its sound.
    pub is_alarm_on: bool,
    pub is_emergency_braking: bool,
    /// Of the button that lets a train pass a closed signal.
    pub pass_button_lamp: CabLamp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeedTarget {
    /// 0 for a signal that may be closed.
    pub kilometres_per_hour: f64,
    pub distance: f64,
}

impl Train {
    /// Of the leading cab. Missing when it has none, or when it is isolated.
    pub fn signal_repetition(&self) -> Option<SignalRepetitionState> {
        let leading = self.leading_vehicle();
        let Value::Lamp(lamp) = leading.read(values::SIGNAL_REPETITION_LAMP) else {
            return None;
        };
        Some(SignalRepetitionState {
            lamp,
            seconds_to_acknowledge: leading.number(values::SECONDS_TO_ACKNOWLEDGE),
            is_emergency_braking: leading.flag(values::SIGNAL_REPETITION_BRAKING),
        })
    }

    /// Of the leading cab. Missing when it has none, or when it is isolated.
    pub fn speed_control(&self) -> Option<SpeedControlState> {
        let leading = self.leading_vehicle();
        let Value::Lamp(pass_button_lamp) = leading.read(values::PASS_BUTTON_LAMP) else {
            return None;
        };
        let target = leading
            .number(values::SPEED_TARGET_KILOMETRES_PER_HOUR)
            .zip(leading.number(values::SPEED_TARGET_DISTANCE))
            .map(|(kilometres_per_hour, distance)| SpeedTarget {
                kilometres_per_hour,
                distance,
            });
        Some(SpeedControlState {
            permitted_kilometres_per_hour: leading
                .number(values::SPEED_PERMITTED_KILOMETRES_PER_HOUR),
            limit_kilometres_per_hour: leading.number(values::SPEED_LIMIT_KILOMETRES_PER_HOUR),
            target,
            auxiliary_display: leading
                .text(values::SPEED_CONTROL_AUXILIARY)
                .unwrap_or_default(),
            main_display: leading.text(values::SPEED_CONTROL_MAIN).unwrap_or_default(),
            is_alarm_on: leading.flag(values::SPEED_CONTROL_ALARM),
            is_emergency_braking: leading.flag(values::SPEED_CONTROL_BRAKING),
            pass_button_lamp,
        })
    }
}
