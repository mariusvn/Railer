//! Eases the effort on wheels that slip or slide, until they roll again. The game computes the slip.

// What the protection does. Estimated.
/// It acts above this slip, in metres per second, plus a share of the speed of the train.
const TOLERATED_SLIP: f64 = 0.3;
const TOLERATED_SLIP_SHARE: f64 = 0.05;
/// To cut the whole effort, and to give it back once the wheels roll again.
const CUT_SECONDS: f64 = 0.5;
const RETURN_SECONDS: f64 = 3.0;

/// Of a group of axles.
pub struct SlipProtection {
    is_protected: bool,
    /// What the protection lets through, from 0 to 1.
    pub effort_share: f64,
}

impl SlipProtection {
    pub fn new(is_protected: bool) -> Self {
        Self {
            is_protected,
            effort_share: 1.0,
        }
    }

    pub fn update(&mut self, slip_speed: f64, speed: f64, step_seconds: f64) {
        let is_slip_too_fast = slip_speed > TOLERATED_SLIP + TOLERATED_SLIP_SHARE * speed;
        if self.is_protected && is_slip_too_fast {
            self.effort_share = (self.effort_share - step_seconds / CUT_SECONDS).max(0.0);
        } else if slip_speed == 0.0 {
            self.effort_share = (self.effort_share + step_seconds / RETURN_SECONDS).min(1.0);
        }
    }
}
