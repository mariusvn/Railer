//! Trains moved, left and boarded again, and the free places where they may be put.

use anyhow::{Context, ensure};

use crate::area::is_on;
use crate::format::yard::{Siding, YardFile};
use crate::track::{Direction, Path, TrackPosition};
use crate::train::{BrakeHandle, Handling, TrainId};
use crate::world::{STANDSTILL_SPEED, World};

/// Metres of path kept past both ends of a train that is moved.
const PATH_MARGIN: f64 = 100.0;
/// Metres between a train put somewhere and another one.
const PLACE_MARGIN: f64 = 2.0;
/// Keeps rounding from putting a rear end just outside its siding.
const END_CLEARANCE: f64 = 0.1;

impl World {
    /// A free place for a train of this length: the siding and where its front goes, along its
    /// segment. Empty sidings come first.
    pub fn free_place(
        &self,
        yard: &YardFile,
        length: f64,
        is_depot_only: bool,
    ) -> Option<(Siding, f64)> {
        self.free_place_ignoring(yard, length, is_depot_only, &[])
    }

    /// The same, as if these trains were gone.
    pub fn free_place_ignoring(
        &self,
        yard: &YardFile,
        length: f64,
        is_depot_only: bool,
        ignored: &[TrainId],
    ) -> Option<(Siding, f64)> {
        let mut sidings: Vec<&Siding> = yard
            .sidings
            .iter()
            .filter(|siding| siding.is_depot || !is_depot_only)
            .collect();
        sidings.sort_by_key(|siding| !self.taken_stretches(siding, ignored).is_empty());
        sidings.into_iter().find_map(|siding| {
            let front_distance = self.free_front_on(siding, length, ignored)?;
            Some((siding.clone(), front_distance))
        })
    }

    /// Where the front of such a train goes on this siding, `ignored` aside.
    pub(crate) fn free_front_on(
        &self,
        siding: &Siding,
        length: f64,
        ignored: &[TrainId],
    ) -> Option<f64> {
        let mut taken = self.taken_stretches(siding, ignored);
        taken.sort_by(|a, b| a.0.total_cmp(&b.0));
        taken.push((f64::INFINITY, f64::INFINITY));
        let mut free_from = siding.start_distance;
        for (start, end) in taken {
            let free_to = (start - PLACE_MARGIN).min(siding.end_distance);
            // Against one end of the gap: what is left stays in one piece.
            let front = free_from + END_CLEARANCE + length;
            if front <= free_to {
                return Some(front);
            }
            free_from = free_from.max(end + PLACE_MARGIN);
        }
        None
    }

    /// Of the vehicles on the segment of the siding, along that segment.
    fn taken_stretches(&self, siding: &Siding, ignored: &[TrainId]) -> Vec<(f64, f64)> {
        let mut stretches = Vec::new();
        for (_, train) in self.every_train().filter(|(id, _)| !ignored.contains(id)) {
            let path = train.body_path();
            for vehicle in &train.vehicles {
                let (rear, front) = (
                    vehicle.front_distance - vehicle.shape.length,
                    vehicle.front_distance,
                );
                if path
                    .segments_between(rear, front)
                    .all(|(step, _)| step.segment != siding.segment)
                {
                    continue;
                }
                let [first, last] =
                    [rear, front].map(|distance| path.locate(&self.network, distance).0);
                stretches.push(
                    if first.segment == siding.segment && last.segment == siding.segment {
                        (
                            first.distance.min(last.distance),
                            first.distance.max(last.distance),
                        )
                    } else {
                        // It goes past an end of the segment.
                        (siding.start_distance, siding.end_distance)
                    },
                );
            }
        }
        stretches
    }

    /// Moves a train there at a stand, brakes applied, without a trip. Out of the area, it sleeps, and
    /// nobody can drive it.
    pub fn relocate_train(
        &mut self,
        id: TrainId,
        siding: &Siding,
        front_distance: f64,
    ) -> anyhow::Result<()> {
        let train = self.train(id).context("there is no such train")?;
        let segment = self.network.segment(siding.segment);
        let segment_length = segment.context("there is no such segment")?.length();
        let rear_distance = front_distance - train.length();
        ensure!(
            rear_distance >= 0.0 && front_distance <= segment_length,
            "the train does not fit there"
        );
        let origin = TrackPosition {
            segment: siding.segment,
            distance: rear_distance,
        };
        let mut path = Path::find(&self.network, origin, Direction::Forward, &[])?;
        let front_distance = front_distance + path.extend_behind(&self.network, PATH_MARGIN);
        path.extend_ahead(&self.network, PATH_MARGIN);
        ensure!(
            !train.has_driver() || is_on(&path, &self.track),
            "the area of {} is not loaded",
            siding.name
        );
        let train = self.train_mut(id).context("there is no such train")?;
        train.move_to(path, front_distance);
        if train.has_driver() {
            let mut orders = train.controls();
            orders.power = 0.0;
            orders.brake = BrakeHandle::Apply;
            train.set_controls(&orders)?;
        }
        self.settle_train(id);
        self.forget_way(id);
        Ok(())
    }

    /// The driver leaves: it stands as wagons do.
    pub fn leave_train(&mut self, id: TrainId) -> anyhow::Result<()> {
        let train = self.trains.get_mut(&id).context("there is no such train")?;
        ensure!(train.has_driver(), "nobody drives this train");
        ensure!(
            train.speed().abs() < STANDSTILL_SPEED,
            "the train is moving"
        );
        let mut orders = train.controls();
        orders.power = 0.0;
        train.set_controls(&orders)?;
        train.leave_standing();
        self.ai_drivers.remove(&id);
        self.forget_way(id);
        Ok(())
    }

    /// A driver gets in the cab of the first powered vehicle. The error says why not.
    pub fn board_train(&mut self, id: TrainId, handling: Handling) -> anyhow::Result<()> {
        ensure!(
            !self.sleeping_trains.contains_key(&id),
            "the area of this train is not loaded"
        );
        let train = self.trains.get_mut(&id).context("there is no such train")?;
        ensure!(!train.has_driver(), "this train has a driver already");
        ensure!(
            train.speed().abs() < STANDSTILL_SPEED,
            "the train is moving"
        );
        train.take_seat(handling)?;
        self.review_soon();
        Ok(())
    }

    fn forget_way(&mut self, id: TrainId) {
        self.cancel_trip(id);
        self.traffic.timetables.remove(&id);
        self.traffic.expected_arrivals.remove(&id);
    }
}
