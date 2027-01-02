//! Eases the effort on wheels that slip or slide, until they roll again. The game computes the slip.

use serde::Deserialize;

// What the protection does. Estimated.
/// It acts above this slip, in metres per second, plus a share of the speed of the train.
const TOLERATED_SLIP: f64 = 0.3;
const TOLERATED_SLIP_SHARE: f64 = 0.05;
/// To cut the whole effort, and to give it back once the wheels roll again.
const CUT_SECONDS: f64 = 0.5;
const RETURN_SECONDS: f64 = 3.0;
// A cruder protection, which the driver feels and sand helps. Estimated.
const SIMPLE_EXTRA_SLIP: f64 = 0.8;
const SIMPLE_CUT_SECONDS: f64 = 1.5;
const SIMPLE_RETURN_SECONDS: f64 = 6.0;

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub enum SlipControl {
    #[default]
    Electronic,
    Simple,
    None,
}

/// Of a group of axles.
pub struct SlipProtection {
    control: SlipControl,
    /// What the protection lets through, from 0 to 1.
    pub effort_share: f64,
}

impl SlipProtection {
    pub fn new(is_protected: bool) -> Self {
        Self::with_control(if is_protected {
            SlipControl::Electronic
        } else {
            SlipControl::None
        })
    }

    pub fn with_control(control: SlipControl) -> Self {
        Self {
            control,
            effort_share: 1.0,
        }
    }

    pub fn update(&mut self, slip_speed: f64, speed: f64, step_seconds: f64) {
        let (extra_slip, cut_seconds, return_seconds) = match self.control {
            SlipControl::Electronic => (0.0, CUT_SECONDS, RETURN_SECONDS),
            SlipControl::Simple => (SIMPLE_EXTRA_SLIP, SIMPLE_CUT_SECONDS, SIMPLE_RETURN_SECONDS),
            SlipControl::None => return,
        };
        let is_slip_too_fast =
            slip_speed > TOLERATED_SLIP + extra_slip + TOLERATED_SLIP_SHARE * speed;
        if is_slip_too_fast {
            self.effort_share = (self.effort_share - step_seconds / cut_seconds).max(0.0);
        } else if slip_speed == 0.0 {
            self.effort_share = (self.effort_share + step_seconds / return_seconds).min(1.0);
        }
    }
}
