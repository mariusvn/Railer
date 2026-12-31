//! Where the speed of the train goes if the driver touches nothing: the effort and the brakes of now,
//! on the gradients ahead.

use railer_sim::format::vehicle::VehicleEnd;
use railer_sim::train::Train;

use crate::simulation::Simulation;

const GRAVITY: f64 = 9.81;
/// Metres between two points of the curve.
const SPACING: f64 = 20.0;
/// Metres per second, above which a motor gives its power rather than its effort. Estimated.
const FULL_POWER_SPEED: f64 = 15.0;

/// What holds the train back at this speed, whatever the driver does, in newtons.
fn running_resistance(train: &Train, metres_per_second: f64) -> f64 {
    let speed = metres_per_second * 3.6;
    train
        .vehicles
        .iter()
        .map(|vehicle| {
            let resistance = &vehicle.running_resistance;
            vehicle.mass_kilograms / 1000.0
                * (resistance.constant_per_tonne + resistance.linear_per_tonne * speed)
                + resistance.quadratic * speed.powi(2)
        })
        .sum()
}

impl Simulation {
    /// Metres ahead of the front of the train and kilometres per hour, up to `metres` or to the stop.
    /// Empty for a train that stands and stays there, or that runs backwards.
    pub fn predicted_speeds(&self, metres: f64) -> Vec<(f64, f64)> {
        let Some(train) = self.player_train() else {
            return Vec::new();
        };
        let start_speed = train.speed();
        if start_speed < 0.0 {
            return Vec::new();
        }
        let travel_sign = match train.leading_end() {
            VehicleEnd::Front => 1.0,
            VehicleEnd::Rear => -1.0,
        };
        let sum = |value: fn(&railer_sim::train::Vehicle) -> f64| -> f64 {
            train.vehicles.iter().map(value).sum()
        };
        let weight = sum(|vehicle| vehicle.mass_kilograms) * GRAVITY;
        let moving_mass = sum(|vehicle| vehicle.moving_mass());
        let path = train.travel_path();
        let (front, length) = (train.front_distance(), train.length());
        let slope_force = |ahead: f64| {
            let gradient: f64 = [0.0, 0.5, 1.0]
                .map(|share| {
                    let distance = (front + ahead - share * length).clamp(0.0, path.length());
                    path.gradient_at(&self.world.track, distance)
                })
                .iter()
                .sum();
            weight * gradient / 3.0
        };
        // The driving force of a vehicle holds its gradient already.
        let effort = travel_sign * sum(|vehicle| vehicle.driving_force) + slope_force(0.0);
        let brakes = (sum(|vehicle| vehicle.braking_force)
            - running_resistance(train, start_speed))
        .max(0.0);

        let mut speed = start_speed;
        let mut points = vec![(0.0, speed * 3.6)];
        let mut ahead = 0.0;
        while ahead < metres.min(path.length() - front) {
            let share = if effort > 0.0 {
                start_speed.max(FULL_POWER_SPEED) / speed.max(start_speed).max(FULL_POWER_SPEED)
            } else {
                1.0
            };
            let force =
                effort * share - brakes - running_resistance(train, speed) - slope_force(ahead);
            let squared = speed.powi(2) + 2.0 * force / moving_mass * SPACING;
            if squared <= 0.0 {
                // Where it stops, between these two points.
                let left = speed.powi(2) * moving_mass / (-2.0 * force);
                points.push((ahead + left, 0.0));
                break;
            }
            speed = squared.sqrt();
            ahead += SPACING;
            points.push((ahead, speed * 3.6));
        }
        if points.iter().all(|&(_, speed)| speed < 0.5) {
            points.clear();
        }
        points
    }
}
