//! What the driver tells the speed control about the train, with one wheel for each digit: top speed
//! in tens of km/h, length in hundreds of metres, deceleration in cm/s2.

use serde::{Deserialize, Serialize};

use super::rules::{Positions, TRAIN_DATA_DIGITS};
use super::speed_control::SpeedControlSettings;

/// Metres per second squared: three digits cannot tell more, and 0 would never stop.
const LARGEST_DECELERATION: f64 = 9.99;
const SMALLEST_DECELERATION: f64 = 0.1;
/// Estimated: what the slower brakes of a freight train leave.
const FREIGHT_DECELERATION_SHARE: f64 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct TrainData {
    pub maximum_speed_kilometres_per_hour: f64,
    /// Metres.
    pub train_length: f64,
    /// Metres per second squared.
    pub deceleration: f64,
}

impl TrainData {
    /// What a careful driver would give.
    pub(super) fn of_train(
        settings: &SpeedControlSettings,
        train_length: f64,
        is_freight: bool,
    ) -> Self {
        let share = if is_freight {
            FREIGHT_DECELERATION_SHARE
        } else {
            1.0
        };
        Self {
            maximum_speed_kilometres_per_hour: settings.maximum_speed_kilometres_per_hour,
            train_length,
            deceleration: settings.deceleration * share,
        }
    }

    /// The length is rounded up, the rest down: on the safe side.
    pub(super) fn digits(&self) -> [f64; 6] {
        let digit = |number: f64, unit: f64| (number / unit).floor() % 10.0;
        let speed = (self.maximum_speed_kilometres_per_hour / 10.0).floor();
        let length = (self.train_length / 100.0).ceil().min(9.0);
        // The small part makes up for numbers such as 0.57, a little below 57 hundredths.
        let deceleration = (self.deceleration.min(LARGEST_DECELERATION) * 100.0 + 1e-6).floor();
        [
            digit(speed, 10.0),
            digit(speed, 1.0),
            length,
            digit(deceleration, 100.0),
            digit(deceleration, 10.0),
            digit(deceleration, 1.0),
        ]
    }

    pub(super) fn read(positions: &Positions) -> Self {
        let [
            speed_1,
            speed_2,
            length,
            deceleration_1,
            deceleration_2,
            deceleration_3,
        ] = TRAIN_DATA_DIGITS.map(|control| positions[control]);
        Self {
            maximum_speed_kilometres_per_hour: speed_1 * 100.0 + speed_2 * 10.0,
            train_length: length * 100.0,
            deceleration: (deceleration_1 + deceleration_2 / 10.0 + deceleration_3 / 100.0)
                .max(SMALLEST_DECELERATION),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheels_give_back_the_data_of_the_train() {
        let data = TrainData {
            maximum_speed_kilometres_per_hour: 160.0,
            train_length: 312.0,
            deceleration: 0.57,
        };
        let digits = data.digits();
        assert_eq!(digits, [1.0, 6.0, 4.0, 0.0, 5.0, 7.0]);
        let mut positions = Positions::default();
        for (control, digit) in TRAIN_DATA_DIGITS.into_iter().zip(digits) {
            positions.set(control, digit);
        }
        let read = TrainData::read(&positions);
        assert_eq!(read.maximum_speed_kilometres_per_hour, 160.0);
        assert_eq!(read.train_length, 400.0);
        assert!((read.deceleration - 0.57).abs() < 1e-9);
    }
}
