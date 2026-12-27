//! Wheels asked for more than the rails can take: they slip when they pull and slide when they brake,
//! until the protection of the vehicle eases the effort.

use crate::world::STEP_SECONDS;

/// Share of the grip left when the wheels slip fast, and how soon it drops there, in seconds per metre.
/// Measured with a locomotive on wet rails: O. Polach, Contact of wheel and rail in computer
/// simulation, Communications 1/2001, <https://doi.org/10.26552/com.C.2001.1.11-19>.
const FAST_SLIP_GRIP: f64 = 0.5;
const GRIP_DECAY: f64 = 0.16;
/// Metres per second squared, of wheels asked for twice what a grip of 0.1 can take: they rotate with
/// 6% of the mass that rests on them.
const SLIP_ACCELERATION: f64 = 0.1 * 9.81 / 0.06;

// What the protection does. Estimated.
/// It acts above this slip, in metres per second, plus a share of the speed of the train.
const TOLERATED_SLIP: f64 = 0.3;
const TOLERATED_SLIP_SHARE: f64 = 0.05;
/// To cut the whole effort, and to give it back once the wheels roll again.
const CUT_SECONDS: f64 = 0.5;
const RETURN_SECONDS: f64 = 3.0;

/// Of a group of axles.
pub(super) struct WheelGrip {
    is_protected: bool,
    /// Between the wheels and the rails, in metres per second. Never negative.
    pub slip_speed: f64,
    /// What the protection lets through, from 0 to 1.
    pub effort_share: f64,
}

impl WheelGrip {
    pub fn new(is_protected: bool) -> Self {
        Self {
            is_protected,
            slip_speed: 0.0,
            effort_share: 1.0,
        }
    }

    /// What the rails receive, in newtons. `largest_slip` is the speed of the train for a brake: it
    /// can lock the wheels, but not turn them backwards.
    pub fn transmit(
        &mut self,
        asked_newtons: f64,
        grip_newtons: f64,
        speed: f64,
        largest_slip: f64,
    ) -> f64 {
        let applied = asked_newtons * self.effort_share;
        let transmitted = if self.slip_speed == 0.0 && applied <= grip_newtons {
            applied
        } else {
            let grip_share =
                FAST_SLIP_GRIP + (1.0 - FAST_SLIP_GRIP) * (-GRIP_DECAY * self.slip_speed).exp();
            let held = grip_newtons * grip_share;
            let excess = (applied - held) / grip_newtons.max(1.0);
            self.slip_speed = (self.slip_speed + excess * SLIP_ACCELERATION * STEP_SECONDS)
                .clamp(0.0, largest_slip);
            held
        };
        let is_slip_too_fast = self.slip_speed > TOLERATED_SLIP + TOLERATED_SLIP_SHARE * speed;
        if self.is_protected && is_slip_too_fast {
            self.effort_share = (self.effort_share - STEP_SECONDS / CUT_SECONDS).max(0.0);
        } else if self.slip_speed == 0.0 {
            self.effort_share = (self.effort_share + STEP_SECONDS / RETURN_SECONDS).min(1.0);
        }
        transmitted
    }
}
