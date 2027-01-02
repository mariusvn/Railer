//! Passengers and trains: who sits where, and who goes through which door.
//!
//! When a train stands at a platform, those who wait for it gather beside its doors. Once these are open,
//! those who leave go first, then the others get on while there are seats. When the doors close, whoever has
//! not begun to go through stays on their side. The train never waits.

use std::collections::{BTreeMap, VecDeque};
use std::f64::consts::PI;
use std::sync::Arc;

use glam::{DVec2, DVec3, dvec2};
use railer_sim::format::track::Side;
use railer_sim::format::vehicle::{Saloon, SeatRow, VehicleEnd};
use railer_sim::track::TrackPose;
use railer_sim::train::{DoorState, Train, TrainId, VehicleShape};

use super::ground::PlatformGround;
use super::{
    Frame, Goal, Passengers, Surroundings, TICK_SECONDS, TRAIN_RANGE, Waypoint, about, choose_exit,
    heading_of, inside, plan, rush, way_on,
};
use crate::dice::{between, pick, roll, share};

/// Metres from the edge of a platform to a door, across, and between their heights.
const DOOR_ACROSS: [f64; 2] = [-0.9, 0.4];
const LARGEST_STEP: f64 = 0.8;
/// Two persons side by side go through a door.
const LANE_OFFSET: f64 = 0.33;
/// Seconds between two persons in a lane.
const LANE_SECONDS: f64 = 1.1;
/// Metres from the closed doors to those who stand inside, and on the platform.
const INNER_DEPTH: f64 = 0.55;
const OUTER_DEPTH: f64 = 0.75;
/// Metres from the middle of a door to the first of those who wait beside it, then between two of them.
const QUEUE_START: f64 = 1.15;
const QUEUE_GAP: f64 = 0.65;
const QUEUE_ACROSS: [f64; 2] = [0.95, 1.55];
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
    /// Seconds at which the next one can go through, for each lane.
    lanes: [f64; 2],
}

struct TrainStop {
    platform: usize,
    side: Side,
    doors: Vec<DoorStop>,
    are_alighters_chosen: bool,
    /// The train goes no farther.
    is_last: bool,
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

    pub fn seat_count(&self) -> usize {
        self.seats.len()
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
    fn choose_seat(&self, door: DoorKey, id: u64) -> Option<SeatKey> {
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
                let has_neighbour = self.seats.iter().any(|(other, taken)| {
                    taken.is_some()
                        && (other.vehicle, other.saloon, other.row)
                            == (key.vehicle, key.saloon, key.row)
                        && other.seat.abs_diff(key.seat) == 1
                });
                let question = [about::SEAT, id, key.row as u64, key.seat as u64];
                let dislike = way + between(&question, 0.0, 5.0);
                (dislike + if has_neighbour { 4.0 } else { 0.0 }, *key)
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

    fn forget_train(&mut self, id: TrainId) {
        self.trains.remove(&id);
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
            if let Some(passenger) = self.people.get_mut(&person) {
                passenger.headings = [heading; 2];
                passenger.final_heading = heading;
                passenger.rest(0.0);
                passenger.former = None;
            }
            if let Some(train) = self.trains.get_mut(&id) {
                train.set_seat(seat, Some(person));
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
            }
        }
        let Some(carried) = self.trains.get_mut(&id) else {
            return;
        };
        let Some(stop) = &carried.stop else {
            return;
        };
        carried.are_doors_open = train.door_state(stop.side) == Some(DoorState::Open);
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
                Some(DoorStop {
                    key: *key,
                    place: door_place(ground, *position)?,
                    lanes: [0.0; 2],
                })
            })
            .collect();
        let is_last = world.trips.get(&id).is_some_and(|trip| {
            !trip.stops.is_empty() && trip.stops_ahead(train.front_distance()).is_empty()
        });
        Some(TrainStop {
            platform,
            side,
            doors,
            are_alighters_chosen: false,
            is_last,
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
            self.choose_alighters(id);
            self.call_to_doors(id);
            self.send_aboard(id);
            self.open_lanes(id, around);
        }
    }

    fn is_door_open(&self, door: DoorKey) -> bool {
        self.trains.get(&door.train).is_some_and(|train| {
            train.are_doors_open
                && train
                    .stop
                    .as_ref()
                    .is_some_and(|stop| stop.doors.iter().any(|known| known.key == door))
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
                    if awaited.is_some_and(|door| !self.is_door_open(door)) {
                        outside.push((person.id, Some(seat)));
                    }
                }
                Goal::Alight { seat, .. } => {
                    if awaited.is_some_and(|door| !self.is_door_open(door)) {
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
            let place = self.choose_place(platform, &grounds[platform])?;
            Some((platform, place))
        });
        match (place, nearest) {
            (Some((platform, place)), _) => {
                self.take_place(platform, place, id);
                if let Some(person) = self.people.get_mut(&id) {
                    person.goal = Goal::Wait { platform, place };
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
        let ground = &self.grounds[platform];
        if let Some(person) = self.people.get_mut(&id) {
            let position = person.positions[1];
            let chance = roll(&[about::EXIT, id]);
            let exit = choose_exit(ground, chance, Some(ground.locate(position)), viewer);
            person.goal = Goal::Leave { platform };
            person.way = way_on(ground, position, exit);
        }
    }

    /// From anywhere in the saloon, or through a door of it.
    fn send_to_seat(&mut self, id: u64, seat: SeatKey, door: Option<DoorKey>) {
        let (Some(train), Some(person)) = (self.trains.get(&seat.train), self.people.get_mut(&id))
        else {
            return;
        };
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
            let lane = lane_of(id);
            let across = side_sign(stop.side) * (door.threshold - INNER_DEPTH);
            let floor = aisle_place(saloon, door.along).y;
            way.push_back(Waypoint {
                frame,
                position: inside(door.along + lane_side(lane) * LANE_OFFSET, across, floor),
                door: Some(key),
            });
            start = door.along;
        }
        let row = row_of(saloon, seat);
        way.extend(
            aisle_way(saloon, start, standing_along(row))
                .into_iter()
                .chain([seat_position])
                .map(|position| Waypoint {
                    frame,
                    position,
                    door: None,
                }),
        );
        person.goal = Goal::Ride(seat);
        person.final_heading = heading;
        person.way = way;
    }

    /// Once for each stop, as soon as the doors are open.
    fn choose_alighters(&mut self, id: TrainId) {
        let Some(train) = self.trains.get_mut(&id) else {
            return;
        };
        let (stop_count, are_doors_open) = (train.stop_count, train.are_doors_open);
        let Some(stop) = &mut train.stop else {
            return;
        };
        if !are_doors_open || std::mem::replace(&mut stop.are_alighters_chosen, true) {
            return;
        }
        let station = self.grounds[stop.platform].station_platform_count as f64;
        let share_leaving = if stop.is_last {
            1.0
        } else {
            (0.12 + 0.05 * station).min(0.5)
        };
        let side = stop.side;
        let mut leaving = Vec::new();
        for (seat, person) in &train.seats {
            let Some(person) = *person else {
                continue;
            };
            let question = [about::ALIGHTING, person, stop_count];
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
            leaving.extend(door.map(|door| (person, *seat, door)));
        }
        for (person, seat, door) in leaving {
            self.send_to_door(person, seat, door, side);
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
        let lane = lane_side(lane_of(id)) * LANE_OFFSET;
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
            .map(|position| Waypoint {
                frame,
                position,
                door: None,
            })
            .collect();
        way.push_back(Waypoint {
            frame: Frame::World,
            position: ground.position(dvec2(door_stop.place.x + lane, OUTER_DEPTH)),
            door: Some(key),
        });
        person.goal = Goal::Alight { seat, door: key };
        person.way = way;
    }

    /// Those who wait go to the nearest door, while the train has seats.
    fn call_to_doors(&mut self, id: TrainId) {
        let Some(stop) = self.trains[&id].stop.as_ref().filter(|stop| !stop.is_last) else {
            return;
        };
        let platform = stop.platform;
        let mut free_seats: BTreeMap<(usize, usize), isize> = BTreeMap::new();
        for (seat, person) in &self.trains[&id].seats {
            if person.is_none() {
                *free_seats.entry((seat.vehicle, seat.saloon)).or_default() += 1;
            }
        }
        let mut queues: BTreeMap<DoorKey, usize> = BTreeMap::new();
        for person in self.people.values() {
            if let Goal::Queue { door, .. } = person.goal {
                *queues.entry(door).or_default() += 1;
                if door.train == id {
                    *free_seats.entry((door.vehicle, door.saloon)).or_default() -= 1;
                }
            }
        }
        let doors: Vec<(DoorKey, DVec2)> = stop
            .doors
            .iter()
            .map(|door| (door.key, door.place))
            .collect();
        let waiting: Vec<(u64, DVec3)> = self
            .people
            .values()
            .filter(|person| {
                matches!(person.goal, Goal::Wait { platform: here, .. } if here == platform)
            })
            .filter(|person| {
                share(&[about::LINE, person.id, u64::from(id.0)]) < BOARDING_SHARE
            })
            .map(|person| (person.id, person.positions[1]))
            .collect();
        let grounds = Arc::clone(&self.grounds);
        let ground = &grounds[platform];
        for (person, position) in waiting {
            let here = ground.locate(position);
            let chosen = doors
                .iter()
                .filter(|(key, _)| free_seats.get(&(key.vehicle, key.saloon)) > Some(&0))
                .min_by(|(first, first_place), (second, second_place)| {
                    let cost = |key: &DoorKey, place: DVec2| {
                        let queue = queues.get(key).copied().unwrap_or(0);
                        (place.x - here.x).abs() + queue as f64 * QUEUE_COST
                    };
                    cost(first, *first_place).total_cmp(&cost(second, *second_place))
                });
            let Some(&(key, place)) = chosen else {
                break;
            };
            *free_seats.entry((key.vehicle, key.saloon)).or_default() -= 1;
            let queue = queues.entry(key).or_default();
            let spot = queue_place(ground, place, *queue);
            *queue += 1;
            let towards = ground.position(place) - ground.position(spot);
            let goal = self.people.get(&person).map(|person| person.goal);
            if let Some(goal) = goal {
                self.free_place(goal);
            }
            if let Some(passenger) = self.people.get_mut(&person) {
                passenger.goal = Goal::Queue {
                    platform,
                    door: key,
                };
                passenger.way = way_on(ground, position, spot);
                passenger.final_heading = heading_of(towards);
            }
        }
    }

    /// From beside an open door, once those who leave are out.
    fn send_aboard(&mut self, id: TrainId) {
        if !self.trains[&id].are_doors_open {
            return;
        }
        let is_leaving = |door: DoorKey| {
            self.people
                .values()
                .any(|person| matches!(person.goal, Goal::Alight { door: key, .. } if key == door))
        };
        let Some(stop) = &self.trains[&id].stop else {
            return;
        };
        let mut boarders = Vec::new();
        for door in &stop.doors {
            if is_leaving(door.key) {
                continue;
            }
            // Two at a time are on their way to the door.
            let already = self
                .people
                .values()
                .filter(|person| {
                    person
                        .way
                        .iter()
                        .any(|waypoint| waypoint.door == Some(door.key))
                })
                .count();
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
            let room = 2_usize.saturating_sub(already);
            boarders.extend(ready.into_iter().take(room).map(|(_, id)| (id, door.key)));
        }
        for (person, door) in boarders {
            let Some(train) = self.trains.get_mut(&id) else {
                return;
            };
            match train.choose_seat(door, person) {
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
        let lane = lane_side(lane_of(id)) * LANE_OFFSET;
        let position =
            self.grounds[stop.platform].position(dvec2(door.place.x + lane, OUTER_DEPTH));
        if let Some(person) = self.people.get_mut(&id) {
            person.way.push_front(Waypoint {
                frame: Frame::World,
                position,
                door: None,
            });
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
        let Some(stop) = &mut train.stop else {
            return;
        };
        for door in &mut stop.doors {
            for (lane, free_from) in door.lanes.iter_mut().enumerate() {
                if seconds < *free_from {
                    continue;
                }
                let next = self.people.values_mut().find(|person| {
                    lane_of(person.id) == lane
                        && person
                            .way
                            .front()
                            .is_some_and(|waypoint| waypoint.door == Some(door.key))
                });
                let Some(person) = next else {
                    continue;
                };
                let pose: Option<TrackPose> = match (person.frame, person.way[0].frame) {
                    (Frame::World, Frame::Body { vehicle, body, .. })
                    | (Frame::Body { vehicle, body, .. }, _) => self
                        .poses
                        .get(&(id, vehicle))
                        .and_then(|bodies| bodies.get(body))
                        .copied(),
                    _ => None,
                };
                let Some(pose) = pose else {
                    continue;
                };
                *free_from = seconds + LANE_SECONDS;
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

    /// Straight out of the door, then along the platform.
    fn leave_from_door(&mut self, id: u64, platform: usize, viewer: DVec3) {
        let first = self
            .people
            .get(&id)
            .and_then(|person| person.way.front().copied());
        self.send_away(id, platform, viewer);
        if let (Some(first), Some(person)) = (first, self.people.get_mut(&id)) {
            person.way.push_front(first);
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

/// Beside the door, on both sides in turn.
fn queue_place(ground: &PlatformGround, door: DVec2, rank: usize) -> DVec2 {
    let side = if rank.is_multiple_of(2) { 1.0 } else { -1.0 };
    let pair = rank / 2;
    let row = pair % QUEUE_ACROSS.len();
    let step = (pair / QUEUE_ACROSS.len()) as f64;
    let wanted = dvec2(
        door.x + side * (QUEUE_START + step * QUEUE_GAP + row as f64 * 0.3),
        QUEUE_ACROSS[row],
    );
    let jitter = between(&[about::PLACE, ground.seed(), rank as u64], -0.12, 0.12);
    dvec2(
        (wanted.x + jitter).clamp(ground.start, ground.end),
        wanted.y.min(ground.width(door.x) - 0.3),
    )
}

fn lane_of(id: u64) -> usize {
    pick(&[about::EXIT, id, 1], 2)
}

fn lane_side(lane: usize) -> f64 {
    if lane == 0 { 1.0 } else { -1.0 }
}

const _: () = assert!(LANE_SECONDS > TICK_SECONDS);
