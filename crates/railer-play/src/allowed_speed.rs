//! The one speed that the driver has to stay under at any moment, whatever asks for it: the line, the
//! train, the signals, the end of the trip or the speed control.

use railer_sim::track::Path;
use railer_sim::train::ON_SIGHT_SPEED;

use crate::simulation::Simulation;

/// Metres ahead within which something may ask to slow down now.
const LOOK_AHEAD: f64 = 6000.0;
/// Of a full service braking: what is asked stays comfortable.
const BRAKING_SHARE: f64 = 0.7;
/// Metres per second squared. Like the speed control, never counts on more.
const STRONGEST_DECELERATION: f64 = 0.7;
const REACTION_SECONDS: f64 = 4.0;
const GRAVITY: f64 = 9.81;
const LOWEST_DECELERATION: f64 = 0.05;
/// Metres before a closed signal where the train should stand.
const STOP_MARGIN: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AllowedSpeed {
    pub kilometres_per_hour: f64,
    /// What asks for less than the limit of the place.
    pub slows_for: Option<SpeedAhead>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeedAhead {
    /// 0 for a stop.
    pub kilometres_per_hour: f64,
    pub distance: f64,
}

impl Simulation {
    /// Missing without a trip, or where nothing limits the speed.
    pub fn allowed_speed(&self) -> Option<AllowedSpeed> {
        let (train, ahead) = (self.player_train()?, self.running_ahead()?);
        let (trip, front) = (ahead.trip, ahead.front_distance);
        let here = self.speed_limit().unwrap_or(f64::INFINITY);
        let mut allowed = AllowedSpeed {
            kilometres_per_hour: here,
            slows_for: None,
        };
        let deceleration =
            (self.service_deceleration() * BRAKING_SHARE).min(STRONGEST_DECELERATION);
        let track = &self.world.track;
        let path = &trip.path;
        let mut slow_for = |kilometres_per_hour: f64, distance: f64| {
            let rise = mean_rise(path, track, front, front + distance);
            let speed = braking_speed(
                kilometres_per_hour,
                distance,
                (deceleration + GRAVITY * rise).max(LOWEST_DECELERATION),
            );
            if speed < allowed.kilometres_per_hour {
                allowed = AllowedSpeed {
                    kilometres_per_hour: speed,
                    slows_for: Some(SpeedAhead {
                        kilometres_per_hour,
                        distance,
                    }),
                };
            }
        };

        for section in &trip.speed_limits {
            let distance = section.start_distance - front;
            if let Some(limit) = section.value
                && limit < here
                && (0.0..LOOK_AHEAD).contains(&distance)
            {
                slow_for(limit, distance);
            }
        }
        if let Some(end) = &trip.shunting {
            slow_for(0.0, (end.end_distance - front).max(0.0));
        }
        let mut from = front;
        while let Some((signal, metres)) = self.world.signalling.next_signal(path, from)
            && from + metres < front + LOOK_AHEAD
        {
            let distance = from + metres - front;
            let aspect = self.world.signalling.aspect(signal);
            if aspect.stop.is_some() {
                slow_for(0.0, (distance - STOP_MARGIN).max(0.0));
                break;
            }
            if let Some(speed) = aspect.speed {
                slow_for(f64::from(speed), distance);
            }
            // Past it, whatever the rounding.
            from += metres + 0.01;
        }

        // It may still wait for a signal that has opened since, and it is the one that brakes.
        if !ahead.is_backwards
            && let Some(control) = train.speed_control()
            && let Some(permitted) = control.permitted_kilometres_per_hour
            && permitted < allowed.kilometres_per_hour
        {
            let signalling = &self.world.signalling;
            let is_next_signal_closed = signalling
                .next_signal(path, front)
                .is_some_and(|(signal, _)| signalling.aspect(signal).stop.is_some());
            allowed = AllowedSpeed {
                kilometres_per_hour: permitted,
                slows_for: control.target.map(|target| SpeedAhead {
                    kilometres_per_hour: if target.kilometres_per_hour == 0.0
                        && !is_next_signal_closed
                    {
                        ON_SIGHT_SPEED
                    } else {
                        target.kilometres_per_hour
                    },
                    distance: target.distance,
                }),
            };
        }
        allowed.kilometres_per_hour.is_finite().then_some(allowed)
    }
}

/// The highest speed from which the train still slows down in time, in kilometres per hour.
fn braking_speed(target_kilometres_per_hour: f64, distance: f64, deceleration: f64) -> f64 {
    let target = target_kilometres_per_hour / 3.6;
    let reaction_loss = deceleration * REACTION_SECONDS;
    let speed = (reaction_loss.powi(2) + target.powi(2) + 2.0 * deceleration * distance).sqrt()
        - reaction_loss;
    speed.max(target) * 3.6
}

/// Metres per metre, positive uphill, over what the train has left to brake.
fn mean_rise(path: &Path, track: &railer_sim::track::Track, from: f64, to: f64) -> f64 {
    if to - from < 1.0 {
        return 0.0;
    }
    let height = |distance| path.pose_at(track, distance).position.y;
    (height(to) - height(from)) / (to - from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_allowed_speed_falls_down_to_the_target_and_never_below() {
        let speeds: Vec<f64> = [3000.0, 1000.0, 300.0, 50.0, 0.0]
            .map(|distance| braking_speed(30.0, distance, 0.6))
            .to_vec();
        assert!(speeds.is_sorted_by(|a, b| a > b), "{speeds:?}");
        assert!((speeds[4] - 30.0).abs() < 0.001);
        assert_eq!(braking_speed(0.0, 0.0, 0.6), 0.0);
        // Slower than the speed control, which stops the train above its own curve.
        assert!(braking_speed(0.0, 1370.0, 0.7) < 160.0);
    }
}
