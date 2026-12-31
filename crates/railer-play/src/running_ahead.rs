//! What lies ahead of the train the way it really goes: that of its speed, or of its reverser while it
//! stands. The path of the train always looks out of the cab, even when it is pushed back.

use railer_sim::train::{Reverser, Train};
use railer_sim::trip::Trip;

use crate::simulation::Simulation;

/// Metres per second, under which the reverser tells the way.
const STANDING_SPEED: f64 = 0.05;

pub struct RunningAhead<'a> {
    pub trip: &'a Trip,
    /// Of the end that leads, along the path of `trip`.
    pub front_distance: f64,
    pub is_backwards: bool,
}

fn is_backwards(train: &Train) -> bool {
    let speed = train.speed();
    if speed.abs() > STANDING_SPEED {
        speed < 0.0
    } else {
        train.controls().reverser == Reverser::Reverse
    }
}

impl Simulation {
    /// Missing without a trip.
    pub fn running_ahead(&self) -> Option<RunningAhead<'_>> {
        let (train, trip) = (self.player_train()?, self.trip()?);
        match &self.backward_trip {
            Some(trip) if is_backwards(train) => Some(RunningAhead {
                trip,
                front_distance: trip.path.length() - train.rear_distance(),
                is_backwards: true,
            }),
            _ => Some(RunningAhead {
                trip,
                front_distance: train.front_distance(),
                is_backwards: false,
            }),
        }
    }

    /// After the steps of a frame. Only made again when the path changes.
    pub(crate) fn follow_backward_trip(&mut self) {
        let path = self
            .player_train()
            .filter(|train| is_backwards(train))
            .map(|train| train.travel_path().reversed());
        let Some(path) = path else {
            self.backward_trip = None;
            return;
        };
        let is_same = self
            .backward_trip
            .as_ref()
            .is_some_and(|known| known.path == path);
        if !is_same {
            self.backward_trip = Some(Trip::along(&self.world.track, path));
        }
    }
}
