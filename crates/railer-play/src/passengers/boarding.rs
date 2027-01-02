//! Passengers and trains: who sits where, and who goes through which door.
//!
//! When a train stands at a platform, those who wait for it gather beside its doors. Once these are open,
//! those who leave go first, then the others get on while there are seats. When the doors close, whoever has
//! not begun to go through stays on their side. The train never waits.

use std::collections::VecDeque;
use std::f64::consts::PI;
use std::sync::Arc;

use glam::{DVec2, DVec3, dvec2};
use railer_sim::format::track::Side;
use railer_sim::format::vehicle::{Saloon, SaloonDoor, SeatRow, VehicleEnd};
use railer_sim::track::TrackPose;
use railer_sim::train::{DoorState, Train, TrainId, VehicleShape};

use super::ground::PlatformGround;
use super::person::{Frame, Goal, Passenger, Waypoint};
use super::{
    Passengers, Surroundings, TICK_SECONDS, TRAIN_RANGE, about, choose_exit, heading_of, inside,
    plan, rush, way_from, way_on,
};
use crate::dice::{between, pick, roll, share};

/// Metres from the edge of a platform to a door, across, and between their heights.
const DOOR_ACROSS: [f64; 2] = [-0.9, 0.4];
const LARGEST_STEP: f64 = 1.1;
/// Two persons side by side go through a door.
const LANE_OFFSET: f64 = 0.33;
/// Seconds between two persons in a lane.
const LANE_SECONDS: [f64; 2] = [0.85, 1.9];
/// Metres from the closed doors to those who stand inside, and on the platform.
const INNER_DEPTH: f64 = 0.55;
const OUTER_DEPTH: f64 = 0.75;
/// Metres from the middle of a door to those who wait beside it, along the platform then across.
const QUEUE_ALONG: [f64; 2] = [1.3, 4.2];
const QUEUE_ACROSS: [f64; 2] = [0.8, 2.3];
const QUEUE_GAP: f64 = 0.68;
/// Metres across where those who get off turn, beyond those who wait.
const CORRIDOR_ACROSS: [f64; 2] = [2.5, 3.4];
/// In each lane of a door, those who walk to it and those who wait at it.
const LANE_ROOM: usize = 2;
/// Metres around the other side of a door that must be free before the next one goes through.
const LANDING_GAP: f64 = 0.5;
/// Seconds before someone who waits goes to the train that stopped, then before someone gets up from their
/// seat in it.
const LONGEST_REACTION: f64 = 7.0;
const LONGEST_GETTING_UP: f64 = 9.0;
/// Of the stops in a busy hour, those with someone who comes running, and when, in seconds.
const LATE_SHARE: f64 = 0.45;
const LATE_SECONDS: [f64; 2] = [4.0, 16.0];
/// Of those who get off, who stops for a moment on the platform, and for how many seconds.
const PAUSE_SHARE: f64 = 0.28;
const COMPANION_GAP: f64 = 0.75;
const PAUSE_SECONDS: [f64; 2] = [3.0, 14.0];
/// Of two neighbours in a full train, those who travel together.
const COMPANION_SHARE: f64 = 0.45;
/// Metres of way that one person in front of a door is worth.
const QUEUE_COST: f64 = 2.5;
/// Metres from the hips of someone seated to where they stand up in the aisle.
const KNEE_ROOM: f64 = 0.25;
/// Of those who wait, who wants this train and not another one.
const BOARDING_SHARE: f64 = 0.85;
/// Of the seats, with a busy line and without.
const TAKEN_SEATS: [f64; 2] = [0.12, 0.62];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DoorKey {
    pub train: TrainId,
    /// Counted from 0, like the next ones.
    pub vehicle: usize,
    pub saloon: usize,
    pub door: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SeatKey {
    pub train: TrainId,
    pub vehicle: usize,
    pub saloon: usize,
    pub row: usize,
    pub seat: usize,
}

/// A door of a train that stands at a platform.
struct DoorStop {
    key: DoorKey,
    /// On the platform, in its axes.
    place: DVec2,
    is_narrow: bool,
    /// Seconds at which the next one can go through, for each lane.
    lanes: [f64; 2],
}

impl DoorStop {
    fn is_same_opening(&self, other: &Self) -> bool {
        self.key.vehicle == other.key.vehicle && (self.place.x - other.place.x).abs() < 0.3
    }
}

struct TrainStop {
    platform: usize,
    side: Side,
    doors: Vec<DoorStop>,
    /// The train goes no farther.
    is_last: bool,
    /// Seconds of the life of the passengers.
    start: f64,
    have_doors_opened: bool,
    /// When someone comes running, if anybody does.
    late_arrival: Option<f64>,
}

pub struct CarriedTrain {
    /// Of each vehicle.
    saloons: Vec<Arc<[Saloon]>>,
    pub(super) seats: Vec<(SeatKey, Option<u64>)>,
    stop: Option<TrainStop>,
    /// Of its stops since it came.
    stop_count: u64,
    are_doors_open: bool,
}

impl CarriedTrain {
    fn new(id: TrainId, train: &Train) -> Self {
        let saloons: Vec<Arc<[Saloon]>> = train
            .vehicles
            .iter()
            .map(|vehicle| Arc::clone(&vehicle.saloons))
            .collect();
        let mut seats = Vec::new();
        for (vehicle, saloons) in saloons.iter().enumerate() {
            for (saloon, content) in saloons.iter().enumerate() {
                for (row, content) in content.seat_rows.iter().enumerate() {
                    seats.extend((0..content.across.len()).map(|seat| {
                        let key = SeatKey {
                            train: id,
                            vehicle,
                            saloon,
                            row,
                            seat,
                        };
                        (key, None)
                    }));
                }
            }
        }
        Self {
            saloons,
            seats,
            stop: None,
            stop_count: 0,
            are_doors_open: false,
        }
    }

    #[cfg(test)]
    pub fn saloons_of(&self, vehicle: usize) -> &[Saloon] {
        &self.saloons[vehicle]
    }

    pub fn seat_count(&self) -> usize {
        self.seats.len()
    }

    /// Where it stands.
    pub fn platform(&self) -> Option<usize> {
        self.stop.as_ref().map(|stop| stop.platform)
    }

    pub fn open_door_count(&self) -> usize {
        let stop = self.stop.as_ref().filter(|_| self.are_doors_open);
        stop.map_or(0, |stop| stop.doors.len())
    }

    fn saloon(&self, vehicle: usize, saloon: usize) -> &Saloon {
        &self.saloons[vehicle][saloon]
    }

    fn set_seat(&mut self, seat: SeatKey, person: Option<u64>) {
        if let Some((_, taken)) = self.seats.iter_mut().find(|(key, _)| *key == seat) {
            *taken = person;
        }
    }

    /// In the saloon of this door, rather near it.
    fn choose_seat(&self, door: DoorKey, id: u64, companion: Option<u64>) -> Option<SeatKey> {
        let saloon = self.saloon(door.vehicle, door.saloon);
        let door_along = saloon.doors[door.door].along;
        self.seats
            .iter()
            .filter(|(key, taken)| {
                taken.is_none() && (key.vehicle, key.saloon) == (door.vehicle, door.saloon)
            })
            .map(|(key, _)| {
                let way = (saloon.seat_rows[key.row].along - door_along).abs();
                // Nobody sits beside a stranger when there is another seat.
                let neighbours = self.seats.iter().filter(|(other, taken)| {
                    taken.is_some()
                        && (other.vehicle, other.saloon, other.row)
                            == (key.vehicle, key.saloon, key.row)
                        && other.seat.abs_diff(key.seat) == 1
                });
                let liking = neighbours.fold(0.0, |liking, (_, taken)| {
                    liking + if *taken == companion { 20.0 } else { -4.0 }
                });
                let question = [about::SEAT, id, key.row as u64, key.seat as u64];
                let dislike = way + between(&question, 0.0, 5.0);
                (dislike - liking, *key)
            })
            .min_by(|(first, _), (second, _)| first.total_cmp(second))
            .map(|(_, key)| key)
    }
}

/// Where the floor of the aisle is, in the axes of the body.
fn aisle_place(saloon: &Saloon, along: f64) -> DVec3 {
    let place = saloon
        .aisle
        .windows(2)
        .find(|points| along >= points[1].along)
        .map(|points| {
            let (front, rear) = (points[0], points[1]);
            let share = ((along - rear.along) / (front.along - rear.along)).clamp(0.0, 1.0);
            let across = rear.across + (front.across - rear.across) * share;
            let floor = rear.floor + (front.floor - rear.floor) * share;
            inside(along, across, floor)
        });
    place.unwrap_or_else(|| {
        let last = saloon.aisle[saloon.aisle.len() - 1];
        inside(along, last.across, last.floor)
    })
}

/// Through the aisle, both ends included.
fn aisle_way(saloon: &Saloon, from: f64, to: f64) -> Vec<DVec3> {
    let is_between = |along: f64| (from.min(to) + 0.05..from.max(to) - 0.05).contains(&along);
    let mut corners: Vec<f64> = saloon
        .aisle
        .iter()
        .map(|point| point.along)
        .filter(|along| is_between(*along))
        .collect();
    if to > from {
        corners.reverse();
    }
    std::iter::once(from)
        .chain(corners)
        .chain([to])
        .map(|along| aisle_place(saloon, along))
        .collect()
}

fn row_of(saloon: &Saloon, seat: SeatKey) -> &SeatRow {
    &saloon.seat_rows[seat.row]
}

/// On the cushion, and where the person looks.
fn seat_place(saloon: &Saloon, seat: SeatKey) -> (DVec3, f64) {
    let row = row_of(saloon, seat);
    let height = row.floor + saloon.cushion_height;
    let heading = match row.faces {
        VehicleEnd::Front => 0.0,
        VehicleEnd::Rear => PI,
    };
    (inside(row.along, row.across[seat.seat], height), heading)
}

/// In the aisle, beside the knees of the person.
fn standing_along(row: &SeatRow) -> f64 {
    match row.faces {
        VehicleEnd::Front => row.along + KNEE_ROOM,
        VehicleEnd::Rear => row.along - KNEE_ROOM,
    }
}

fn side_sign(side: Side) -> f64 {
    match side {
        Side::Left => 1.0,
        Side::Right => -1.0,
    }
}

fn body_of(shape: &VehicleShape, saloon: &Saloon) -> usize {
    saloon.body.min(shape.bodies.len() - 1)
}

impl Passengers {
    /// Fills the trains that come near, and finds where the doors of those that stand are.
    pub(super) fn follow_trains(&mut self, around: &Surroundings<'_>) {
        let world = around.world;
        self.poses.clear();
        let known: Vec<TrainId> = self.trains.keys().copied().collect();
        for id in known {
            let is_kept = world.trains.get(&id).is_some_and(|train| {
                let known = &self.trains[&id].saloons;
                let is_same = known.len() == train.vehicles.len()
                    && known
                        .iter()
                        .zip(&train.vehicles)
                        .all(|(known, vehicle)| Arc::ptr_eq(known, &vehicle.saloons));
                is_same && distance_to(train, around) < TRAIN_RANGE[1]
            });
            if !is_kept {
                self.forget_train(id);
            }
        }
        for (&id, train) in &world.trains {
            if train
                .vehicles
                .iter()
                .all(|vehicle| vehicle.saloons.is_empty())
            {
                continue;
            }
            let is_known = self.trains.contains_key(&id);
            if !is_known && distance_to(train, around) > TRAIN_RANGE[0] {
                continue;
            }
            if !is_known {
                self.trains.insert(id, CarriedTrain::new(id, train));
                if (around.carries_passengers)(id, train) {
                    self.fill_train(id, world.clock_seconds());
                }
            }
            self.follow_stop(id, train, around);
        }
    }

    /// Those who were about to board stay on the platform, and those who just left go on.
    fn forget_train(&mut self, id: TrainId) {
        self.trains.remove(&id);
        let outside: Vec<u64> = self
            .people
            .values()
            .filter(|person| {
                let is_of_train = match person.goal {
                    Goal::Ride(seat) | Goal::Alight { seat, .. } => seat.train == id,
                    Goal::Queue { door, .. } => door.train == id,
                    _ => false,
                };
                is_of_train && person.frame == Frame::World
            })
            .map(|person| person.id)
            .collect();
        for person in outside {
            self.send_back_to_platform(person, None);
        }
        self.people.retain(|_, person| {
            let is_aboard = matches!(person.frame, Frame::Body { train, .. } if train == id);
            let goes_there = match person.goal {
                Goal::Ride(seat) | Goal::Alight { seat, .. } => seat.train == id,
                _ => false,
            };
            !is_aboard && !goes_there
        });
    }

    fn fill_train(&mut self, id: TrainId, clock_seconds: f64) {
        let [least, most] = TAKEN_SEATS;
        let share_taken = (least + (most - least) * rush(clock_seconds)) * self.density.min(1.5);
        let seats: Vec<SeatKey> = self.trains[&id].seats.iter().map(|(key, _)| *key).collect();
        for (index, seat) in seats.into_iter().enumerate() {
            let question = [about::SEAT, u64::from(id.0), index as u64];
            if share(&question) >= share_taken {
                continue;
            }
            let train = &self.trains[&id];
            let saloon = train.saloon(seat.vehicle, seat.saloon);
            let (position, heading) = seat_place(saloon, seat);
            let frame = Frame::Body {
                train: id,
                vehicle: seat.vehicle,
                body: saloon.body,
            };
            let person = self.add_person(frame, position, Goal::Ride(seat));
            let seconds = self.seconds();
            if let Some(passenger) = self.people.get_mut(&person) {
                passenger.settle(heading, true, seconds);
            }
            let Some(train) = self.trains.get_mut(&id) else {
                return;
            };
            train.set_seat(seat, Some(person));
            let beside = train.seats.iter().find_map(|(other, taken)| {
                let is_beside = (other.vehicle, other.saloon, other.row)
                    == (seat.vehicle, seat.saloon, seat.row)
                    && other.seat + 1 == seat.seat;
                taken.filter(|_| is_beside)
            });
            let is_alone = |id: &u64| {
                self.people
                    .get(id)
                    .is_some_and(|other| other.companion.is_none())
            };
            if let Some(beside) = beside.filter(is_alone)
                && share(&[about::PARTY, u64::from(id.0), index as u64]) < COMPANION_SHARE
            {
                self.join(beside, person);
            }
        }
    }

    fn follow_stop(&mut self, id: TrainId, train: &Train, around: &Surroundings<'_>) {
        let has_stop = self.trains[&id].stop.is_some();
        if train.speed() != 0.0 {
            if has_stop && let Some(carried) = self.trains.get_mut(&id) {
                carried.stop = None;
                carried.are_doors_open = false;
            }
            return;
        }
        if !(around.carries_passengers)(id, train) {
            return;
        }
        if !has_stop {
            let stop = self.find_stop(id, train, around);
            if let (Some(stop), Some(carried)) = (stop, self.trains.get_mut(&id)) {
                carried.stop = Some(stop);
                carried.stop_count += 1;
                self.choose_alighters(id);
            }
        }
        let Some(carried) = self.trains.get_mut(&id) else {
            return;
        };
        let Some(stop) = &mut carried.stop else {
            return;
        };
        carried.are_doors_open = train.door_state(stop.side) == Some(DoorState::Open);
        stop.have_doors_opened |= carried.are_doors_open;
        for (index, vehicle) in train.vehicles.iter().enumerate() {
            let placement = vehicle.shape.place(
                &around.world.track,
                train.body_path(),
                vehicle.front_distance,
            );
            self.poses.insert((id, index), placement.bodies);
        }
    }

    /// Nothing when no door of the train is at an active platform.
    fn find_stop(
        &self,
        id: TrainId,
        train: &Train,
        around: &Surroundings<'_>,
    ) -> Option<TrainStop> {
        let world = around.world;
        let mut doors = Vec::new();
        for (index, vehicle) in train.vehicles.iter().enumerate() {
            let placement =
                vehicle
                    .shape
                    .place(&world.track, train.body_path(), vehicle.front_distance);
            for (saloon_index, saloon) in vehicle.saloons.iter().enumerate() {
                let pose = placement.bodies[body_of(&vehicle.shape, saloon)];
                for (door_index, door) in saloon.doors.iter().enumerate() {
                    let key = DoorKey {
                        train: id,
                        vehicle: index,
                        saloon: saloon_index,
                        door: door_index,
                    };
                    let floor = aisle_place(saloon, door.along).y;
                    for side in [Side::Left, Side::Right] {
                        let local = inside(door.along, side_sign(side) * door.threshold, floor);
                        doors.push((key, side, pose.position + pose.orientation * local));
                    }
                }
            }
        }
        let (platform, side) = self.platforms.keys().find_map(|&platform| {
            let ground = &self.grounds[platform];
            let (_, side, _) = doors
                .iter()
                .find(|(_, _, position)| door_place(ground, *position).is_some())?;
            Some((platform, *side))
        })?;
        let ground = &self.grounds[platform];
        let doors = doors
            .iter()
            .filter(|(_, door_side, _)| *door_side == side)
            .filter_map(|(key, _, position)| {
                let saloon = &train.vehicles[key.vehicle].saloons[key.saloon];
                Some(DoorStop {
                    key: *key,
                    is_narrow: is_narrow(&saloon.doors[key.door]),
                    place: door_place(ground, *position)?,
                    lanes: [0.0; 2],
                })
            })
            .collect();
        let is_last = world.trips.get(&id).is_some_and(|trip| {
            !trip.stops.is_empty() && trip.stops_ahead(train.front_distance()).is_empty()
        });
        let question = [
            about::LATE,
            ground.seed(),
            u64::from(id.0),
            self.trains[&id].stop_count,
        ];
        let is_someone_late = share(&question) < LATE_SHARE * rush(world.clock_seconds());
        let delay = between(
            &[question[1], question[2], question[3]],
            LATE_SECONDS[0],
            LATE_SECONDS[1],
        );
        Some(TrainStop {
            platform,
            side,
            doors,
            is_last,
            start: self.seconds(),
            have_doors_opened: false,
            late_arrival: is_someone_late.then_some(delay),
        })
    }

    /// Gives new goals to those that a train concerns, and lets people through its doors.
    pub(super) fn choose_moves(&mut self, around: &Surroundings<'_>) {
        self.turn_back_from_closed_doors();
        let stopped: Vec<TrainId> = self
            .trains
            .iter()
            .filter(|(_, train)| train.stop.is_some())
            .map(|(id, _)| *id)
            .collect();
        for id in stopped {
            self.call_to_doors(id);
            self.bring_late_one(id, around);
            self.send_aboard(id);
            self.open_lanes(id, around);
        }
    }

    /// Whether those who wait for a door can still hope: it is open, or has not opened yet.
    fn is_door_promising(&self, door: DoorKey) -> bool {
        self.trains.get(&door.train).is_some_and(|train| {
            train.stop.as_ref().is_some_and(|stop| {
                (train.are_doors_open || !stop.have_doors_opened)
                    && stop.doors.iter().any(|known| known.key == door)
            })
        })
    }

    /// Those who wait for a door that closed, or whose train left.
    fn turn_back_from_closed_doors(&mut self) {
        let mut outside = Vec::new();
        let mut aboard = Vec::new();
        for person in self.people.values() {
            let awaited = person.way.iter().find_map(|waypoint| waypoint.door);
            match person.goal {
                // Waiting beside a door that is still closed is fine.
                Goal::Queue { platform, door } => {
                    let is_there = self
                        .trains
                        .get(&door.train)
                        .and_then(|train| train.stop.as_ref())
                        .is_some_and(|stop| stop.platform == platform);
                    if !is_there {
                        outside.push((person.id, None));
                    }
                }
                Goal::Ride(seat) => {
                    if awaited.is_some_and(|door| !self.is_door_promising(door)) {
                        outside.push((person.id, Some(seat)));
                    }
                }
                Goal::Alight { seat, .. } => {
                    if awaited.is_some_and(|door| !self.is_door_promising(door)) {
                        aboard.push((person.id, seat));
                    }
                }
                Goal::Wait { .. } | Goal::Leave { .. } => {}
            }
        }
        for (id, seat) in outside {
            self.send_back_to_platform(id, seat);
        }
        for (id, seat) in aboard {
            self.send_to_seat(id, seat, None);
        }
    }

    fn send_back_to_platform(&mut self, id: u64, seat: Option<SeatKey>) {
        if let Some(seat) = seat
            && let Some(train) = self.trains.get_mut(&seat.train)
        {
            train.set_seat(seat, None);
        }
        let Some(person) = self.people.get(&id) else {
            return;
        };
        let position = person.positions[1];
        let nearest = self.platforms.keys().copied().min_by(|first, second| {
            let distance = |index: usize| {
                let ground = &self.grounds[index];
                ground.position(ground.locate(position)).distance(position)
            };
            distance(*first).total_cmp(&distance(*second))
        });
        let grounds = Arc::clone(&self.grounds);
        let place = nearest.and_then(|platform| {
            let place = self.choose_place(platform, &grounds[platform], id)?;
            Some((platform, place))
        });
        match (place, nearest) {
            (Some((platform, place)), _) => {
                self.take_place(platform, place, id);
                if let Some(person) = self.people.get_mut(&id) {
                    person.goal = Goal::Wait { platform, place };
                    person.is_late = false;
                }
                self.walk_to_place(id, &grounds[platform], place);
            }
            (None, Some(platform)) => self.send_away(id, platform, position),
            (None, None) => {
                self.people.remove(&id);
            }
        }
    }

    fn send_away(&mut self, id: u64, platform: usize, viewer: DVec3) {
        let here = self.people.get(&id).map(|person| person.positions[1]);
        if let Some(here) = here.map(|here| self.grounds[platform].locate(here)) {
            self.send_away_from(id, platform, here, viewer);
        }
    }

    /// From a place of the platform that they are about to reach.
    fn send_away_from(&mut self, id: u64, platform: usize, here: DVec2, viewer: DVec3) {
        let ground = &self.grounds[platform];
        let Some(person) = self.people.get_mut(&id) else {
            return;
        };
        let chance = roll(&[about::EXIT, person.party]);
        let mut exit = choose_exit(ground, chance, Some(here), viewer);
        exit.y += between(&[about::EXIT, id, 1], -0.25, 0.25) * ground.width(exit.x);
        person.goal = Goal::Leave { platform };
        person.way = way_from(ground, person, here, exit);
        // A call to take, a bag to close, a friend to find: not everyone leaves at once.
        if share(&[about::PAUSE, person.party]) < PAUSE_SHARE && person.way.len() > 1 {
            let first = person.way[0];
            let place = ground.locate(first.position);
            // Two persons together side by side.
            let beside = if person.party == person.id {
                0.0
            } else {
                COMPANION_GAP
            };
            let along = place.x + beside + between(&[about::PAUSE, person.party, 2], -1.5, 1.5);
            let aside = dvec2(along, ground.width(along) - 0.6);
            let position = if ground.is_free(aside) {
                ground.position(aside)
            } else {
                first.position
            };
            let question = [about::PAUSE, person.party, 1];
            person.way[0] = Waypoint {
                position,
                pause: between(&question, PAUSE_SECONDS[0], PAUSE_SECONDS[1]),
                ..first
            };
        }
    }

    /// From anywhere in the saloon, or through a door of it.
    fn send_to_seat(&mut self, id: u64, seat: SeatKey, door: Option<DoorKey>) {
        let (Some(train), Some(person)) = (self.trains.get(&seat.train), self.people.get_mut(&id))
        else {
            return;
        };
        // Had not got up yet.
        if door.is_none() && person.is_sitting() {
            person.goal = Goal::Ride(seat);
            person.way.clear();
            return;
        }
        let saloon = train.saloon(seat.vehicle, seat.saloon);
        let frame = Frame::Body {
            train: seat.train,
            vehicle: seat.vehicle,
            body: saloon.body,
        };
        let (seat_position, heading) = seat_place(saloon, seat);
        let mut way = VecDeque::new();
        let mut start = person.positions[1].z;
        if let Some(key) = door
            && let Some(stop) = &train.stop
        {
            let door = &saloon.doors[key.door];
            let across = side_sign(stop.side) * (door.threshold - INNER_DEPTH);
            let floor = aisle_place(saloon, door.along).y;
            let along = door.along + lane_offset(id, is_narrow(door));
            let position = inside(along, across, floor);
            way.push_back(Waypoint::new(frame, position).through(key));
            start = door.along;
        }
        let row = row_of(saloon, seat);
        way.extend(
            aisle_way(saloon, start, standing_along(row))
                .into_iter()
                .map(|position| Waypoint::new(frame, position))
                .chain([Waypoint::new(frame, seat_position).on_seat()]),
        );
        person.goal = Goal::Ride(seat);
        person.final_heading = heading;
        person.way = way;
    }

    /// Once for each stop, as soon as the train stands: they get up one after the other, some before the
    /// doors open and some after.
    fn choose_alighters(&mut self, id: TrainId) {
        let Some(train) = self.trains.get(&id) else {
            return;
        };
        let Some(stop) = &train.stop else {
            return;
        };
        let station = self.grounds[stop.platform].station_platform_count as f64;
        let share_leaving = if stop.is_last {
            1.0
        } else {
            (0.12 + 0.05 * station).min(0.5)
        };
        let side = stop.side;
        let mut leaving = Vec::new();
        for (seat, person) in &train.seats {
            let Some(person) = person.and_then(|person| self.people.get(&person)) else {
                continue;
            };
            let question = [about::ALIGHTING, person.party, train.stop_count];
            if share(&question) >= share_leaving {
                continue;
            }
            let along = train.saloon(seat.vehicle, seat.saloon).seat_rows[seat.row].along;
            let door = stop_doors(train.stop.as_ref(), seat).min_by(|first, second| {
                let distance = |key: &DoorKey| {
                    let saloon = train.saloon(key.vehicle, key.saloon);
                    (saloon.doors[key.door].along - along).abs()
                };
                distance(first).total_cmp(&distance(second))
            });
            // Two thirds are quick, the others put their things away first.
            let delay = share(&[about::DELAY, person.party, train.stop_count]).powi(2);
            let start = self.seconds() + delay * LONGEST_GETTING_UP;
            leaving.extend(door.map(|door| (person.id, *seat, door, start)));
        }
        for (person, seat, door, start) in leaving {
            self.send_to_door(person, seat, door, side);
            if let Some(person) = self.people.get_mut(&person) {
                person.start_time = start;
            }
        }
    }

    fn send_to_door(&mut self, id: u64, seat: SeatKey, key: DoorKey, side: Side) {
        let (Some(train), Some(person)) = (self.trains.get(&key.train), self.people.get_mut(&id))
        else {
            return;
        };
        let Some(stop) = &train.stop else {
            return;
        };
        let Some(door_stop) = stop.doors.iter().find(|door| door.key == key) else {
            return;
        };
        // Someone who was still going to their seat goes on to it.
        if !person.way.is_empty() {
            return;
        }
        let ground = &self.grounds[stop.platform];
        let saloon = train.saloon(key.vehicle, key.saloon);
        let door = &saloon.doors[key.door];
        let lane = lane_offset(id, door_stop.is_narrow);
        let frame = person.frame;
        let floor = aisle_place(saloon, door.along).y;
        let inner = inside(
            door.along + lane,
            side_sign(side) * (door.threshold - INNER_DEPTH),
            floor,
        );
        let row = row_of(saloon, seat);
        let mut way: VecDeque<Waypoint> = aisle_way(saloon, standing_along(row), door.along)
            .into_iter()
            .chain([inner])
            .map(|position| Waypoint::new(frame, position))
            .collect();
        // Straight on, or already towards their way.
        let slant = between(&[about::WAY, id], -0.15, 0.15);
        let outside = ground.position(dvec2(door_stop.place.x + lane + slant, OUTER_DEPTH));
        way.push_back(Waypoint::new(Frame::World, outside).through(key));
        person.goal = Goal::Alight { seat, door: key };
        person.way = way;
    }

    /// Those who wait go to the nearest door, while the train has seats. Each one in their own time.
    fn call_to_doors(&mut self, id: TrainId) {
        let Some(stop) = self.trains[&id].stop.as_ref().filter(|stop| !stop.is_last) else {
            return;
        };
        let platform = stop.platform;
        let waited = self.seconds() - stop.start;
        let waiting: Vec<u64> = self
            .people
            .values()
            .filter(|person| {
                let is_here =
                    matches!(person.goal, Goal::Wait { platform: here, .. } if here == platform);
                let wants = share(&[about::LINE, person.party, u64::from(id.0)]);
                let reaction = share(&[about::DELAY, person.party, u64::from(id.0)]);
                is_here && wants < BOARDING_SHARE && reaction * LONGEST_REACTION < waited
            })
            .map(|person| person.id)
            .collect();
        // When the train is full, everyone would look for a door again at each tick.
        let carried = &self.trains[&id];
        let has_door = |seat: &SeatKey| {
            stop.doors
                .iter()
                .any(|door| (door.key.vehicle, door.key.saloon) == (seat.vehicle, seat.saloon))
        };
        let seats = carried.seats.iter();
        let free = seats.filter(|(seat, taken)| taken.is_none() && has_door(seat));
        let queues = self.people.values();
        let queue = queues
            .filter(|person| matches!(person.goal, Goal::Queue { door, .. } if door.train == id));
        if queue.count() >= free.count() {
            return;
        }
        for person in waiting {
            self.call_to_door(person, id);
        }
    }

    /// Nothing happens when the train is full.
    fn call_to_door(&mut self, id: u64, train: TrainId) {
        let grounds = Arc::clone(&self.grounds);
        let Some(carried) = self.trains.get(&train) else {
            return;
        };
        let (Some(stop), Some(person)) = (&carried.stop, self.people.get(&id)) else {
            return;
        };
        let ground = &grounds[stop.platform];
        let here = ground.locate(person.positions[1]);
        let queues = |key: DoorKey| {
            self.people
                .values()
                .filter(move |other| matches!(other.goal, Goal::Queue { door, .. } if door == key))
        };
        let companion_door =
            person
                .companion
                .and_then(|other| match self.people.get(&other)?.goal {
                    Goal::Queue { door, .. } => Some(door),
                    _ => None,
                });
        let has_room = |key: &DoorKey| {
            let is_same =
                |vehicle: usize, saloon: usize| (vehicle, saloon) == (key.vehicle, key.saloon);
            let free = carried
                .seats
                .iter()
                .filter(|(seat, taken)| taken.is_none() && is_same(seat.vehicle, seat.saloon))
                .count();
            let waiting: usize = stop
                .doors
                .iter()
                .filter(|door| is_same(door.key.vehicle, door.key.saloon))
                .map(|door| queues(door.key).count())
                .sum();
            waiting < free
        };
        let chosen =
            stop.doors
                .iter()
                .filter(|door| has_room(&door.key))
                .min_by(|first, second| {
                    let cost = |door: &DoorStop| {
                        if companion_door == Some(door.key) {
                            return 0.0;
                        }
                        (door.place.x - here.x).abs() + queues(door.key).count() as f64 * QUEUE_COST
                    };
                    cost(first).total_cmp(&cost(second))
                });
        let Some(door) = chosen else {
            return;
        };
        let key = door.key;
        let taken: Vec<DVec2> = queues(key)
            .map(|other| {
                let last = other
                    .way
                    .back()
                    .map_or(other.positions[1], |last| last.position);
                ground.locate(last)
            })
            .collect();
        let spot = queue_place(ground, door.place, id, here, &taken);
        let towards = ground.position(door.place) - ground.position(spot);
        let (platform, goal) = (stop.platform, person.goal);
        self.free_place(goal);
        if let Some(person) = self.people.get_mut(&id) {
            let was_sitting = person.is_sitting();
            person.goal = Goal::Queue {
                platform,
                door: key,
            };
            person.way = way_on(ground, person, spot);
            if was_sitting && let Goal::Wait { place, .. } = goal {
                let stand = ground.position(ground.places[place].stand);
                person.way.push_front(Waypoint::new(Frame::World, stand));
            }
            person.final_heading = heading_of(towards) + between(&[about::HEADING, id], -0.5, 0.5);
        }
    }

    /// Someone who runs for the train, and may miss it.
    fn bring_late_one(&mut self, id: TrainId, around: &Surroundings<'_>) {
        let seconds = self.seconds();
        let Some(stop) = self
            .trains
            .get_mut(&id)
            .and_then(|train| train.stop.as_mut())
        else {
            return;
        };
        let is_time = stop
            .late_arrival
            .is_some_and(|delay| seconds > stop.start + delay);
        if !is_time || stop.is_last {
            return;
        }
        stop.late_arrival = None;
        let platform = stop.platform;
        let grounds = Arc::clone(&self.grounds);
        let ground = &grounds[platform];
        let Some(place) = self.choose_place(platform, ground, self.next_id) else {
            return;
        };
        let chance = roll(&[about::LATE, self.next_id]);
        let exit = choose_exit(ground, chance, None, around.viewer);
        let goal = Goal::Wait { platform, place };
        let person = self.add_person(Frame::World, ground.position(exit), goal);
        self.take_place(platform, place, person);
        if let Some(person) = self.people.get_mut(&person) {
            person.is_late = true;
        }
        self.walk_to_place(person, ground, place);
        self.call_to_door(person, id);
    }

    /// From beside an open door, once those who leave are out.
    fn send_aboard(&mut self, id: TrainId) {
        if !self.trains[&id].are_doors_open {
            return;
        }
        let Some(stop) = &self.trains[&id].stop else {
            return;
        };
        let is_leaving = |door: &DoorStop| {
            self.people.values().any(|person| match person.goal {
                Goal::Alight { door: key, .. } => {
                    let mut doors = stop.doors.iter();
                    doors.any(|other| other.key == key && other.is_same_opening(door))
                }
                _ => false,
            })
        };
        let mut boarders = Vec::new();
        for door in &stop.doors {
            if is_leaving(door) {
                continue;
            }
            let mut room = [LANE_ROOM; 2];
            let coming = self.people.values().filter(|person| {
                let mut way = person.way.iter();
                way.any(|waypoint| waypoint.door == Some(door.key))
            });
            for person in coming {
                let lane = &mut room[lane_of(person.id, door.is_narrow)];
                *lane = lane.saturating_sub(1);
            }
            let ready = self.people.values().filter(|person| {
                matches!(person.goal, Goal::Queue { door: key, .. } if key == door.key)
                    && person.way.len() <= 1
            });
            let mut ready: Vec<(f64, u64)> = ready
                .map(|person| {
                    let place = self.grounds[stop.platform].locate(person.positions[1]);
                    (place.distance(door.place), person.id)
                })
                .collect();
            ready.sort_by(|(first, _), (second, _)| first.total_cmp(second));
            for (_, id) in ready {
                let lane = &mut room[lane_of(id, door.is_narrow)];
                if *lane > 0 {
                    *lane -= 1;
                    boarders.push((id, door.key));
                }
            }
        }
        for (person, door) in boarders {
            let Some(train) = self.trains.get_mut(&id) else {
                return;
            };
            let companion = self.people.get(&person).and_then(|person| person.companion);
            match train.choose_seat(door, person, companion) {
                Some(seat) => {
                    train.set_seat(seat, Some(person));
                    self.send_to_seat(person, seat, Some(door));
                    self.approach_door(person, door);
                }
                None => self.send_back_to_platform(person, None),
            }
        }
    }

    /// The step on the platform just before the door.
    fn approach_door(&mut self, id: u64, key: DoorKey) {
        let Some(stop) = self
            .trains
            .get(&key.train)
            .and_then(|train| train.stop.as_ref())
        else {
            return;
        };
        let Some(door) = stop.doors.iter().find(|door| door.key == key) else {
            return;
        };
        let lane = lane_offset(id, door.is_narrow);
        let position =
            self.grounds[stop.platform].position(dvec2(door.place.x + lane, OUTER_DEPTH));
        if let Some(person) = self.people.get_mut(&id) {
            person.way.push_front(Waypoint::new(Frame::World, position));
        }
    }

    /// Lets through the first one of each lane, when the one before is far enough.
    fn open_lanes(&mut self, id: TrainId, around: &Surroundings<'_>) {
        let seconds = self.seconds();
        let Some(train) = self.trains.get_mut(&id) else {
            return;
        };
        if !train.are_doors_open {
            return;
        }
        let mut seats_left = Vec::new();
        let mut gone = Vec::new();
        let pose_of = |frame: Frame| match frame {
            Frame::Body {
                train,
                vehicle,
                body,
            } if train == id => self.poses.get(&(id, vehicle))?.get(body).copied(),
            _ => None,
        };
        let on_foot: Vec<(u64, DVec2)> = self
            .people
            .values()
            .filter(|person| !person.is_sitting())
            .filter_map(|person| match person.frame {
                Frame::World => Some((person.id, plan(person.positions[1]))),
                frame => {
                    let pose = pose_of(frame)?;
                    let place = pose.position + pose.orientation * person.positions[1];
                    Some((person.id, plan(place)))
                }
            })
            .collect();
        let Some(stop) = &mut train.stop else {
            return;
        };
        for index in 0..stop.doors.len() {
            let is_narrow = stop.doors[index].is_narrow;
            // The two floors of a car have the same door.
            let same: Vec<usize> = (0..stop.doors.len())
                .filter(|&other| stop.doors[index].is_same_opening(&stop.doors[other]))
                .collect();
            // Once for both, with the people of both floors.
            if same[0] != index {
                continue;
            }
            let keys: Vec<DoorKey> = same.iter().map(|&other| stop.doors[other].key).collect();
            for lane in 0..2 {
                if same
                    .iter()
                    .any(|&other| seconds < stop.doors[other].lanes[lane])
                {
                    continue;
                }
                let waits_here = |person: &Passenger| {
                    lane_of(person.id, is_narrow) == lane
                        && person
                            .way
                            .front()
                            .and_then(|waypoint| waypoint.door)
                            .is_some_and(|door| keys.contains(&door))
                };
                // The first to have come.
                let next = self
                    .people
                    .values_mut()
                    .filter(|person| waits_here(person))
                    .min_by(|first, second| first.start_time.total_cmp(&second.start_time));
                let Some(person) = next else {
                    continue;
                };
                let landing = person.way[0];
                let inside = match person.frame {
                    Frame::World => landing.frame,
                    frame => frame,
                };
                let pose: Option<TrackPose> = pose_of(inside);
                let Some(pose) = pose else {
                    continue;
                };
                let landing = match landing.frame {
                    Frame::World => landing.position,
                    _ => pose.position + pose.orientation * landing.position,
                };
                // Nobody stops in a door because someone stands right behind it.
                let is_taken = on_foot.iter().any(|(other, place)| {
                    *other != person.id && place.distance(plan(landing)) < LANDING_GAP
                });
                if is_taken {
                    continue;
                }
                let question = [about::DELAY, person.id, 1];
                let free_from = seconds + between(&question, LANE_SECONDS[0], LANE_SECONDS[1]);
                for &other in &same {
                    stop.doors[other].lanes[lane] = free_from;
                }
                person.change_frame(person.way[0].frame, &pose);
                person.way[0].door = None;
                if let Goal::Alight { seat, .. } = person.goal {
                    seats_left.push(seat);
                    gone.push(person.id);
                }
            }
        }
        let platform = stop.platform;
        for seat in seats_left {
            train.set_seat(seat, None);
        }
        for id in gone {
            self.leave_from_door(id, platform, around.viewer);
        }
    }

    /// Straight out of the door and between those who wait, then along the platform.
    fn leave_from_door(&mut self, id: u64, platform: usize, viewer: DVec3) {
        let first = self
            .people
            .get(&id)
            .and_then(|person| person.way.front().copied());
        let Some(first) = first else {
            return;
        };
        let ground = &self.grounds[platform];
        let out = ground.locate(first.position);
        let dice =
            |axis: u64, reach: [f64; 2]| between(&[about::WAY, id, axis], reach[0], reach[1]);
        let most = ground.width(out.x) - 0.6;
        let turn = dvec2(
            out.x + dice(1, [-0.3, 0.3]),
            dice(2, CORRIDOR_ACROSS).min(most),
        );
        let has_corridor = turn.y > out.y + 0.5 && ground.is_open(out, turn);
        let corner = has_corridor.then(|| Waypoint::new(Frame::World, ground.position(turn)));
        self.send_away_from(id, platform, if has_corridor { turn } else { out }, viewer);
        if let Some(person) = self.people.get_mut(&id) {
            for waypoint in corner.into_iter().chain([first]) {
                person.way.push_front(waypoint);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn is_going_through(&self, id: u64) -> bool {
        let Some(person) = self.people.get(&id) else {
            return false;
        };
        let Frame::Body { train, vehicle, .. } = person.frame else {
            return false;
        };
        let Some(carried) = self.trains.get(&train) else {
            return false;
        };
        carried.saloons[vehicle].iter().any(|saloon| {
            saloon.doors.iter().any(|door| {
                let place = person.positions[1];
                (place.z - door.along).abs() < 1.0 && place.x.abs() > door.threshold - 0.3
            })
        })
    }
}

fn distance_to(train: &Train, around: &Surroundings<'_>) -> f64 {
    let distance = train.vehicles[train.vehicles.len() / 2].front_distance;
    let pose = train.body_path().pose_at(&around.world.track, distance);
    plan(pose.position).distance(plan(around.viewer))
}

/// The doors of the saloon of a seat.
fn stop_doors<'a>(
    stop: Option<&'a TrainStop>,
    seat: &'a SeatKey,
) -> impl Iterator<Item = DoorKey> + 'a {
    stop.into_iter()
        .flat_map(|stop| &stop.doors)
        .map(|door| door.key)
        .filter(|key| (key.vehicle, key.saloon) == (seat.vehicle, seat.saloon))
}

/// On the platform, in its axes. Nothing when the door is not beside it.
fn door_place(ground: &PlatformGround, position: DVec3) -> Option<DVec2> {
    let place = ground.locate(position);
    let height = position.y - ground.position(place).y;
    let is_beside = (ground.start..=ground.end).contains(&place.x)
        && (DOOR_ACROSS[0]..=DOOR_ACROSS[1]).contains(&place.y)
        && height.abs() < LARGEST_STEP;
    is_beside.then_some(dvec2(place.x, 0.0))
}

/// Somewhere beside the door, rather on the side they come from, and not on the toes of the others.
fn queue_place(
    ground: &PlatformGround,
    door: DVec2,
    id: u64,
    from: DVec2,
    taken: &[DVec2],
) -> DVec2 {
    let side = if from.x < door.x { -1.0 } else { 1.0 };
    let candidates = (0..28_u64).map(|attempt| {
        let dice = |axis: u64| share(&[about::PLACE, id, attempt, axis]);
        // The first ones try to be near the door.
        let reach = (dice(0) * (0.3 + attempt as f64 / 20.0)).min(1.0);
        let along = QUEUE_ALONG[0] + (QUEUE_ALONG[1] - QUEUE_ALONG[0]) * reach;
        let across = between(
            &[about::PLACE, id, attempt, 1],
            QUEUE_ACROSS[0],
            QUEUE_ACROSS[1],
        );
        let side = if dice(2) < 0.75 { side } else { -side };
        dvec2(
            (door.x + side * along).clamp(ground.start, ground.end),
            across.min(ground.width(door.x) - 0.3),
        )
    });
    let gap = |place: DVec2| {
        taken
            .iter()
            .map(|other| other.distance(place))
            .fold(f64::INFINITY, f64::min)
    };
    let mut best = None;
    for place in candidates.filter(|place| ground.is_free(*place)) {
        if gap(place) > QUEUE_GAP {
            return place;
        }
        if best.is_none_or(|best| gap(place) > gap(best)) {
            best = Some(place);
        }
    }
    best.unwrap_or(dvec2(door.x + side * QUEUE_ALONG[0], QUEUE_ACROSS[0]))
}

/// Only one person at a time goes through.
fn is_narrow(door: &SaloonDoor) -> bool {
    door.half_width < LANE_OFFSET + 0.2
}

fn lane_of(id: u64, is_narrow: bool) -> usize {
    if is_narrow {
        0
    } else {
        pick(&[about::EXIT, id, 1], 2)
    }
}

/// From the middle of the door, towards the front.
fn lane_offset(id: u64, is_narrow: bool) -> f64 {
    match (is_narrow, lane_of(id, is_narrow)) {
        (true, _) => 0.0,
        (false, 0) => LANE_OFFSET,
        (false, _) => -LANE_OFFSET,
    }
}

const _: () = assert!(LANE_SECONDS[0] > TICK_SECONDS);
