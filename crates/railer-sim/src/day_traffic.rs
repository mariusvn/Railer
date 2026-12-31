//! The trains of a day: puts them on the line by the services of the route, and gives each one its next
//! departure when it arrives.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::Context;
use serde::{Deserialize, Serialize};

use crate::ai_driver::AiDriver;
use crate::format::services::{Departure, Service, ServicesFile, TrafficLevel};
use crate::format::track::{PlatformId, SegmentId};
use crate::signals::dispatcher::TrainPosition;
use crate::timetable::{DWELL_SECONDS, RunningProfile, RunningSettings};
use crate::track::{Path, PathPlatform, Track};
use crate::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use crate::trip::{PlatformCall, Trip};
use crate::world::{STANDSTILL_SPEED, World};

const DAY_SECONDS: f64 = 86_400.0;
/// No service lasts longer: older departures have arrived when a day starts.
const LONGEST_RUN_SECONDS: f64 = 5.0 * 3600.0;
/// A train appears this long before its departure, when none is there for it.
const EARLY_SECONDS: f64 = 600.0;
/// A departure is given up when no train could take it by then.
const LATEST_SECONDS: f64 = 1800.0;
/// Between an arrival and the next departure of the same train, at least.
const TURNAROUND_SECONDS: f64 = 180.0;
/// A train with nothing to do for this long leaves the line, once out of sight: platforms are few.
const LONGEST_REST_SECONDS: f64 = 1500.0;
/// A train that arrives takes a departure this late, rather than none.
const TAKEN_LATE_SECONDS: f64 = 1200.0;
const RETRY_SECONDS: f64 = 30.0;
/// Good enough, compared with a run without any other train.
const ACCEPTED_DELAY_SECONDS: f64 = 180.0;
/// Without any train, around one placed on the move.
const CLEAR_DISTANCE: f64 = 2500.0;
const STEPS_BETWEEN_LOOKS: u64 = 100;

/// Creates the train of a consist, as this one has to know how to draw it.
pub type TrainMaker<'a> =
    dyn FnMut(TrainId, &str, Path, f64, &TrainStart) -> anyhow::Result<Train> + 'a;

/// Of the files of `content/consists` that the services name.
#[derive(Clone, Copy, Debug)]
pub struct ConsistSize {
    pub length: f64,
    pub maximum_speed_kilometres_per_hour: f64,
}

/// What a train of the day is doing.
#[derive(Clone, Deserialize, Serialize)]
pub struct ServiceTrain {
    /// Such as `Sète - Nîmes 08:21`.
    pub name: String,
    departure: usize,
    state: ServiceState,
    /// The player took `departure` from it: it stands where that one starts, not where it ends.
    stands_at_origin: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
enum ServiceState {
    /// It asked for the way of its next departure.
    Asking,
    AskingAgain {
        at_seconds: f64,
    },
    Running,
    /// It arrived, and no departure was found for it yet.
    Resting {
        since_seconds: f64,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
enum DepartureState {
    Waiting,
    Taken,
    GivenUp,
    /// The player has it.
    Player,
}

#[derive(Clone, Deserialize, Serialize)]
struct DayDeparture {
    departure: Departure,
    state: DepartureState,
    retry_seconds: f64,
}

/// What changes in a day of traffic. The ways of the services are found again from the track.
#[derive(Deserialize, Serialize)]
pub struct SavedDay {
    services: ServicesFile,
    level: TrafficLevel,
    departures: Vec<DayDeparture>,
    known_until_seconds: f64,
    trains: BTreeMap<TrainId, ServiceTrain>,
    next_train_number: u32,
}

/// A service as the player is offered it, from their station on, run without any other train.
pub(crate) struct ServiceRun {
    /// The first one is that of the player.
    pub stations: Vec<String>,
    /// Where the service starts, when that is not there.
    pub comes_from: Option<String>,
    pub departure_seconds: f64,
    /// At each station but the first.
    pub arrival_seconds: Vec<f64>,
    pub metres: f64,
    pub maximum_speed_kilometres_per_hour: f64,
}

/// Where the train lent for a reserved departure appears.
pub struct LentStart {
    pub consist: String,
    pub trip: Trip,
    pub front_distance: f64,
    pub departure_seconds: f64,
}

/// A way to run a service, from one platform to another.
struct ServiceWay {
    trip: Trip,
    front_distance: f64,
    profile: RunningProfile,
}

pub struct DayTraffic {
    services: ServicesFile,
    sizes: BTreeMap<String, ConsistSize>,
    level: TrafficLevel,
    departures: Vec<DayDeparture>,
    /// Up to this second, `departures` is complete.
    known_until_seconds: f64,
    /// Per service and direction, the best first.
    ways: BTreeMap<(usize, bool), Arc<Vec<ServiceWay>>>,
    pub trains: BTreeMap<TrainId, ServiceTrain>,
    /// To write in the log.
    pub problems: Vec<String>,
    next_train_number: u32,
}

impl DayTraffic {
    /// `sizes` holds every consist that the services name.
    pub fn new(
        services: ServicesFile,
        level: TrafficLevel,
        sizes: BTreeMap<String, ConsistSize>,
        track: &Track,
    ) -> Self {
        let mut ways = BTreeMap::new();
        let mut problems = Vec::new();
        for (index, service) in services.services.iter().enumerate() {
            let Some(size) = sizes.get(&service.train) else {
                continue;
            };
            let directions: &[bool] = if service.is_both_ways {
                &[false, true]
            } else {
                &[false]
            };
            for &is_reversed in directions {
                let stations = stations_of(service, is_reversed);
                let found = ways_of(track, &stations, size);
                if found.is_empty() {
                    problems.push(format!(
                        "service {:?}: no way along {stations:?}",
                        service.name
                    ));
                }
                ways.insert((index, is_reversed), Arc::new(found));
            }
        }
        Self {
            services,
            sizes,
            level,
            departures: Vec::new(),
            known_until_seconds: 0.0,
            ways,
            trains: BTreeMap::new(),
            problems,
            next_train_number: 1000,
        }
    }

    pub fn save(&self) -> SavedDay {
        SavedDay {
            services: self.services.clone(),
            level: self.level,
            departures: self.departures.clone(),
            known_until_seconds: self.known_until_seconds,
            trains: self.trains.clone(),
            next_train_number: self.next_train_number,
        }
    }

    /// `sizes` holds every consist that the saved services name.
    pub fn from_saved(
        saved: SavedDay,
        sizes: BTreeMap<String, ConsistSize>,
        track: &Track,
    ) -> Self {
        let mut day = Self::new(saved.services, saved.level, sizes, track);
        day.departures = saved.departures;
        day.known_until_seconds = saved.known_until_seconds;
        day.trains = saved.trains;
        day.next_train_number = saved.next_train_number;
        day
    }

    /// Puts every train where its timetable says for the present time. The train of the player, if
    /// any, must have its run already.
    pub fn start(&mut self, world: &mut World, make_train: &mut TrainMaker) {
        let now = world.clock_seconds();
        self.known_until_seconds =
            ((now - LONGEST_RUN_SECONDS) / DAY_SECONDS).floor() * DAY_SECONDS;
        self.learn_departures(now);
        for index in 0..self.departures.len() {
            let departure = self.departures[index].departure;
            let elapsed = now - departure.departure_seconds;
            if elapsed <= 0.0 {
                continue;
            }
            // One that has arrived is of the past.
            let key = (departure.service, departure.is_reversed);
            let is_running = self.ways.get(&key).is_some_and(|ways| {
                ways.first()
                    .is_some_and(|way| way.place_after(elapsed).is_some())
            });
            self.departures[index].state = DepartureState::Taken;
            if is_running
                && self
                    .place_running(world, index, elapsed, make_train)
                    .is_none()
            {
                self.give_up(index);
            }
        }
    }

    /// Once per step of the world.
    pub fn step(&mut self, world: &mut World, make_train: &mut TrainMaker) {
        for index in std::mem::take(&mut world.returned_departures) {
            self.release(index, world.clock_seconds());
        }
        if !world.step_count().is_multiple_of(STEPS_BETWEEN_LOOKS) {
            return;
        }
        let now = world.clock_seconds();
        self.learn_departures(now);
        self.trains.retain(|id, _| world.trains.contains_key(id));
        let ids: Vec<TrainId> = self.trains.keys().copied().collect();
        for id in ids {
            self.follow_train(world, id, now);
        }
        // One at a time: each one costs a search.
        let missing = self.departures.iter().position(|day| {
            day.state == DepartureState::Waiting
                && now >= day.departure.departure_seconds - EARLY_SECONDS
                && now >= day.retry_seconds
        });
        if let Some(index) = missing {
            if now > self.departures[index].departure.departure_seconds + LATEST_SECONDS {
                self.give_up(index);
            } else if self.place_standing(world, index, now, make_train).is_some() {
                self.departures[index].state = DepartureState::Taken;
            } else {
                self.departures[index].retry_seconds = now + RETRY_SECONDS;
            }
        }
    }

    fn learn_departures(&mut self, now: f64) {
        while self.known_until_seconds < now + LONGEST_RUN_SECONDS {
            let day_start = self.known_until_seconds;
            let departures = self.services.departures(self.level).into_iter();
            self.departures
                .extend(departures.map(|departure| DayDeparture {
                    departure: Departure {
                        departure_seconds: departure.departure_seconds + day_start,
                        ..departure
                    },
                    state: DepartureState::Waiting,
                    retry_seconds: f64::NEG_INFINITY,
                }));
            self.known_until_seconds += DAY_SECONDS;
        }
    }

    fn follow_train(&mut self, world: &mut World, id: TrainId, now: f64) {
        let Some(train) = self.trains.get_mut(&id) else {
            return;
        };
        match train.state {
            ServiceState::Running => {
                if world
                    .ai_drivers
                    .get(&id)
                    .is_some_and(AiDriver::has_finished)
                {
                    train.state = ServiceState::Resting { since_seconds: now };
                }
            }
            ServiceState::Resting { since_seconds } => {
                let service = &self.departures[train.departure].departure;
                let (consist, station) = {
                    let known = &self.services.services[service.service];
                    let stations = stations_of(known, service.is_reversed);
                    let end = if train.stands_at_origin {
                        0
                    } else {
                        stations.len() - 1
                    };
                    (known.train.clone(), stations[end].to_owned())
                };
                let platform = platform_under(world, id);
                let next = self.departures.iter().position(|day| {
                    let service = &self.services.services[day.departure.service];
                    let key = (day.departure.service, day.departure.is_reversed);
                    day.state == DepartureState::Waiting
                        && day.departure.departure_seconds
                            >= since_seconds + TURNAROUND_SECONDS - TAKEN_LATE_SECONDS
                        && service.train == consist
                        && stations_of(service, day.departure.is_reversed)[0] == station
                        // Some platforms do not lead to every destination.
                        && self.ways.get(&key).is_some_and(|ways| {
                            ways.iter().any(|way| way.origin() == platform)
                        })
                });
                let next = next.filter(|&index| {
                    self.departures[index].departure.departure_seconds < now + LONGEST_REST_SECONDS
                });
                if let Some(index) = next {
                    self.departures[index].state = DepartureState::Taken;
                    train.departure = index;
                    train.stands_at_origin = false;
                    train.state = ServiceState::AskingAgain {
                        at_seconds: (since_seconds + TURNAROUND_SECONDS).max(now),
                    };
                } else if !world.is_in_sight_of_player(id) {
                    world.remove_train(id);
                    self.trains.remove(&id);
                }
            }
            ServiceState::AskingAgain { at_seconds } => {
                let day = &self.departures[train.departure];
                if now < at_seconds {
                    return;
                }
                if now > day.departure.departure_seconds + LATEST_SECONDS {
                    // It stays where it stands, for another departure.
                    train.stands_at_origin = true;
                    train.state = ServiceState::Resting { since_seconds: now };
                    let index = train.departure;
                    self.give_up(index);
                    if !world.is_in_sight_of_player(id) {
                        world.remove_train(id);
                        self.trains.remove(&id);
                    }
                    return;
                }
                let service = &self.services.services[day.departure.service];
                let stations = stations_of(service, day.departure.is_reversed);
                let Some((destination, between)) = stations[1..].split_last() else {
                    return;
                };
                let request = world.request_next_trip(
                    id,
                    platforms_of(&world.track, destination),
                    between.iter().map(|&station| station.to_owned()).collect(),
                    self.sizes[&service.train].maximum_speed_kilometres_per_hour,
                    day.departure.departure_seconds.max(now),
                );
                if request.is_ok() {
                    train.state = ServiceState::Asking;
                }
            }
            ServiceState::Asking => match world.traffic.take_answer(id) {
                None => {}
                Some(Ok(())) => {
                    train.name = self.services.name_of(&self.departures[train.departure]);
                    train.state = ServiceState::Running;
                }
                Some(Err(_)) => {
                    train.state = ServiceState::AskingAgain {
                        at_seconds: now + RETRY_SECONDS,
                    };
                }
            },
        }
    }

    /// A train that left before now, where it should be.
    fn place_running(
        &mut self,
        world: &mut World,
        index: usize,
        elapsed_seconds: f64,
        make_train: &mut TrainMaker,
    ) -> Option<TrainId> {
        let departure = self.departures[index].departure;
        let ways = Arc::clone(self.ways.get(&(departure.service, departure.is_reversed))?);
        ways.iter().find_map(|way| {
            let (front_distance, speed) = way.place_after(elapsed_seconds)?;
            self.place(world, index, way, front_distance, speed, None, make_train)
        })
    }

    /// A train for a departure to come, at its platform.
    fn place_standing(
        &mut self,
        world: &mut World,
        index: usize,
        now: f64,
        make_train: &mut TrainMaker,
    ) -> Option<TrainId> {
        let departure = self.departures[index].departure;
        let ways = Arc::clone(self.ways.get(&(departure.service, departure.is_reversed))?);
        let start_seconds = departure.departure_seconds.max(now);
        ways.iter().find_map(|way| {
            let position = way.trip.path.pose_at(&world.track, way.front_distance);
            if world.is_in_sight(position.position) {
                return None;
            }
            self.place(
                world,
                index,
                way,
                way.front_distance,
                0.0,
                Some(start_seconds),
                make_train,
            )
        })
    }

    /// When the place is free and a run is found from there.
    #[expect(clippy::too_many_arguments, reason = "all of them say where and when")]
    fn place(
        &mut self,
        world: &mut World,
        index: usize,
        way: &ServiceWay,
        front_distance: f64,
        speed: f64,
        start_seconds: Option<f64>,
        make_train: &mut TrainMaker,
    ) -> Option<TrainId> {
        let day = &self.departures[index];
        let consist = &self.services.services[day.departure.service].train;
        let size = self.sizes[consist];
        let position = TrainPosition {
            front_distance,
            rear_distance: front_distance - size.length,
            // The first axle is a little behind: the signal in front is then never passed by mistake.
            first_axle_distance: front_distance - 2.0,
            is_standing: speed < STANDSTILL_SPEED,
        };
        let id = TrainId(self.next_train_number);
        let planning = world.planning();
        let clear_distance = if start_seconds.is_some() {
            0.0
        } else {
            CLEAR_DISTANCE
        };
        if !planning.is_free_around(&way.trip.path, &position, clear_distance) {
            return None;
        }
        let now = world.clock_seconds();
        let found = planning.find_run(
            id,
            &way.trip,
            &position,
            size.maximum_speed_kilometres_per_hour,
            start_seconds.unwrap_or(now),
        )?;
        // On the move, it cannot wait where it is.
        if start_seconds.is_none() && found.planned.start_seconds > now + 1.0 {
            return None;
        }
        let free_seconds = way.duration_from(front_distance);
        let arrival = found.planned.arrival_seconds.last()?;
        if arrival - start_seconds.unwrap_or(now) > free_seconds + 10.0 * ACCEPTED_DELAY_SECONDS {
            return None;
        }

        let start = TrainStart {
            driven_by: DrivenBy::Ai,
            state: StartState::Ready,
            handling: Handling::Easy,
            speed,
            is_service_brake_applied: position.is_standing,
        };
        let path = way.trip.path.clone();
        let train = match make_train(id, consist, path, front_distance, &start) {
            Ok(train) => train,
            Err(error) => {
                self.problems.push(format!(
                    "a train of the service could not be made: {error:#}"
                ));
                return None;
            }
        };
        self.next_train_number += 1;
        world.trains.insert(id, train);
        world.trips.insert(id, way.trip.clone());
        let driver = AiDriver::new(size.maximum_speed_kilometres_per_hour);
        world.ai_drivers.insert(id, driver);
        world.give_run(id, found, start_seconds);
        self.trains.insert(
            id,
            ServiceTrain {
                name: self.services.name_of(day),
                departure: index,
                state: ServiceState::Running,
                stands_at_origin: false,
            },
        );
        Some(id)
    }
}

impl DayTraffic {
    fn give_up(&mut self, index: usize) {
        let day = &mut self.departures[index];
        day.state = DepartureState::GivenUp;
        let name = self.services.name_of(&self.departures[index]);
        self.problems.push(format!("{name} was given up"));
    }

    /// Departures that no train could take.
    pub fn given_up_count(&self) -> usize {
        let departures = self.departures.iter();
        departures
            .filter(|day| day.state == DepartureState::GivenUp)
            .count()
    }
}

/// What the missions of the player do with the departures.
impl DayTraffic {
    /// A free platform for this reserved departure now. None while every one is taken.
    pub fn lent_start(&self, world: &World, departure: usize) -> Option<LentStart> {
        let day = self.departures.get(departure)?;
        if day.state != DepartureState::Player {
            return None;
        }
        let day = day.departure;
        let consist = &self.services.services[day.service].train;
        let length = self.sizes.get(consist)?.length;
        let planning = world.planning();
        let ways = self.ways.get(&(day.service, day.is_reversed))?;
        let way = ways.iter().find(|way| {
            let position = TrainPosition {
                front_distance: way.front_distance,
                rear_distance: way.front_distance - length,
                first_axle_distance: way.front_distance - 2.0,
                is_standing: true,
            };
            planning.is_free_around(&way.trip.path, &position, 0.0)
        })?;
        Some(LentStart {
            consist: consist.clone(),
            trip: way.trip.clone(),
            front_distance: way.front_distance,
            departure_seconds: day.departure_seconds,
        })
    }

    /// Services that the player may take, each with the station it is taken from and the train that
    /// would be replaced. That station is `on_the_way` when the service stops there and goes on,
    /// else its first one. None has left the station where it starts.
    pub(crate) fn departures_offered<'a>(
        &'a self,
        world: &'a World,
        on_the_way: Option<String>,
        // Every consist when missing.
        consist_names: Option<&'a [String]>,
    ) -> impl Iterator<Item = (usize, String, Option<TrainId>)> + 'a {
        let now = world.clock_seconds();
        let departures = self.departures.iter().enumerate();
        departures.filter_map(move |(index, day)| {
            let service = &self.services.services[day.departure.service];
            let is_of_another_train =
                consist_names.is_some_and(|names| !names.contains(&service.train));
            if day.departure.departure_seconds < now || is_of_another_train {
                return None;
            }
            let holder = match day.state {
                DepartureState::Waiting => None,
                DepartureState::Taken => Some(self.holder_at_origin(world, index)?),
                DepartureState::GivenUp | DepartureState::Player => return None,
            };
            let stations = stations_of(service, day.departure.is_reversed);
            let (_, before_last) = stations.split_last()?;
            let station = before_last
                .iter()
                .find(|&&station| on_the_way.as_deref() == Some(station))
                .or(before_last.first())?;
            Some((index, (*station).to_owned(), holder))
        })
    }

    /// The train of this departure, while it has not left.
    fn holder_at_origin(&self, world: &World, index: usize) -> Option<TrainId> {
        let departure = &self.departures[index].departure;
        let service = &self.services.services[departure.service];
        let station = stations_of(service, departure.is_reversed)[0];
        let (&id, service_train) = self.trains.iter().find(|(_, train)| {
            train.departure == index && !matches!(train.state, ServiceState::Resting { .. })
        })?;
        let has_left = match service_train.state {
            // The answer to its search would still start it.
            ServiceState::Asking => true,
            ServiceState::AskingAgain { .. } | ServiceState::Resting { .. } => false,
            ServiceState::Running => {
                let train = world.trains.get(&id)?;
                let origin = world.trips.get(&id)?.stops.first()?;
                let platform = world.track.platform(origin.platform)?;
                platform.station != station
                    || train.speed().abs() >= STANDSTILL_SPEED
                    || train.front_distance() > origin.end_distance + 1.0
            }
        };
        (!has_left).then_some(id)
    }

    /// From this station on, by this platform when a way stops there. Missing when no way was found
    /// for the service, or when it does not go on from this station.
    pub(crate) fn service_run(
        &self,
        index: usize,
        station: &str,
        platform: Option<PlatformId>,
    ) -> Option<ServiceRun> {
        let departure = self.departures.get(index)?.departure;
        let service = &self.services.services[departure.service];
        let ways = self.ways.get(&(departure.service, departure.is_reversed))?;
        let stations = stations_of(service, departure.is_reversed);
        let first = stations.iter().position(|&known| known == station)?;
        if first + 1 == stations.len() {
            return None;
        }
        let way = ways
            .iter()
            .find(|way| {
                let stop = way.trip.stops.get(first);
                stop.is_some_and(|stop| Some(stop.platform) == platform)
            })
            .or_else(|| ways.first())?;
        let start_seconds = way.seconds_at(way.front_distance);
        let arrival_at = |stop: &PathPlatform| {
            departure.departure_seconds + way.seconds_at(stop.end_distance) - start_seconds
        };
        let (departure_seconds, start_distance) = if first == 0 {
            (departure.departure_seconds, way.front_distance)
        } else {
            let stop = way.trip.stops.get(first)?;
            (arrival_at(stop) + DWELL_SECONDS, stop.end_distance)
        };
        Some(ServiceRun {
            comes_from: (first > 0).then(|| stations[0].to_owned()),
            stations: stations[first..]
                .iter()
                .map(|&station| station.to_owned())
                .collect(),
            departure_seconds,
            arrival_seconds: way
                .trip
                .stops
                .iter()
                .skip(first + 1)
                .map(arrival_at)
                .collect(),
            metres: way.trip.stops.last()?.end_distance - start_distance,
            maximum_speed_kilometres_per_hour: self.sizes[&service.train]
                .maximum_speed_kilometres_per_hour,
        })
    }

    /// The best way of its service, with where its front starts.
    pub(crate) fn way_of_departure(&self, index: usize) -> Option<(&Trip, f64)> {
        let departure = self.departures.get(index)?.departure;
        let ways = self.ways.get(&(departure.service, departure.is_reversed))?;
        ways.first().map(|way| (&way.trip, way.front_distance))
    }

    /// With the train that has it, when the player may have it.
    fn holder_to_free(&self, world: &World, index: usize) -> Option<Option<TrainId>> {
        match self.departures.get(index)?.state {
            DepartureState::Waiting => Some(None),
            DepartureState::Taken => self.holder_at_origin(world, index).map(Some),
            DepartureState::GivenUp | DepartureState::Player => None,
        }
    }

    pub(crate) fn can_reserve(&self, world: &World, index: usize) -> bool {
        self.holder_to_free(world, index).is_some()
    }

    /// The departure is the player's from now on. The train that had it stays, and rests.
    pub(crate) fn reserve(&mut self, world: &mut World, index: usize) -> bool {
        let Some(holder) = self.holder_to_free(world, index) else {
            return false;
        };
        if let Some(id) = holder
            && let Some(train) = self.trains.get_mut(&id)
        {
            train.state = ServiceState::Resting {
                since_seconds: world.clock_seconds(),
            };
            train.stands_at_origin = true;
            world.cancel_trip(id);
            world.traffic.timetables.remove(&id);
            world.traffic.expected_arrivals.remove(&id);
        }
        self.departures[index].state = DepartureState::Player;
        true
    }

    /// The player does not run it after all.
    pub(crate) fn release(&mut self, index: usize, now: f64) {
        let Some(day) = self.departures.get_mut(index) else {
            return;
        };
        if day.state != DepartureState::Player {
            return;
        }
        if now <= day.departure.departure_seconds + LATEST_SECONDS {
            day.state = DepartureState::Waiting;
            day.retry_seconds = now;
        } else {
            self.give_up(index);
        }
    }

    /// Whether the way of a service goes over this segment.
    pub(crate) fn is_on_a_service(&self, segment: SegmentId) -> bool {
        self.ways.values().flat_map(|ways| ways.iter()).any(|way| {
            let end = way.trip.stops.last().map_or(0.0, |stop| stop.end_distance);
            way.trip
                .path
                .segments_between(0.0, end)
                .any(|(step, _)| step.segment == segment)
        })
    }
}

impl ServicesFile {
    fn name_of(&self, day: &DayDeparture) -> String {
        let service = &self.services[day.departure.service];
        let stations = stations_of(service, day.departure.is_reversed);
        let minutes = (day.departure.departure_seconds / 60.0).round() as u64 % 1440;
        format!(
            "{} - {} {:02}:{:02}",
            stations[0],
            stations[stations.len() - 1],
            minutes / 60,
            minutes % 60
        )
    }
}

impl ServiceWay {
    fn origin(&self) -> Option<PlatformId> {
        self.trip.stops.first().map(|stop| stop.platform)
    }

    /// Running and dwell times, from the start to when the front leaves this distance.
    fn seconds_at(&self, distance: f64) -> f64 {
        let stops = self.trip.stops_ahead(self.front_distance);
        let left_count = stops
            .iter()
            .filter(|stop| stop.end_distance < distance)
            .count();
        self.profile.seconds_at(distance) + left_count as f64 * DWELL_SECONDS
    }

    fn duration_from(&self, distance: f64) -> f64 {
        let end = self.trip.stops.last().map_or(0.0, |stop| stop.end_distance);
        self.seconds_at(end) - self.seconds_at(distance)
    }

    /// Where the front is after this time, and its speed in metres per second. Missing when it has
    /// arrived.
    fn place_after(&self, elapsed_seconds: f64) -> Option<(f64, f64)> {
        let end = self.trip.stops.last()?.end_distance;
        if self.seconds_at(end) <= elapsed_seconds + DWELL_SECONDS {
            return None;
        }
        let (mut low, mut high) = (self.front_distance, end);
        while high - low > 0.5 {
            let middle = (low + high) / 2.0;
            if self.seconds_at(middle) <= elapsed_seconds {
                low = middle;
            } else {
                high = middle;
            }
        }
        let seconds_per_metre = self.profile.seconds_at(low + 5.0) - self.profile.seconds_at(low);
        let speed = (5.0 / seconds_per_metre.max(0.1)).min(50.0);
        // So close to a stop, it is standing there.
        let is_stopping = self
            .trip
            .stops
            .iter()
            .any(|stop| (stop.end_distance - low).abs() < 20.0);
        if is_stopping || speed < 3.0 {
            let stop = self
                .trip
                .stops
                .iter()
                .find(|stop| (stop.end_distance - low).abs() < 60.0);
            return Some((stop.map_or(low, |stop| stop.end_distance - 3.0), 0.0));
        }
        Some((low, speed))
    }
}

fn stations_of(service: &Service, is_reversed: bool) -> Vec<&str> {
    let mut stations: Vec<&str> = service.stations.iter().map(String::as_str).collect();
    if is_reversed {
        stations.reverse();
    }
    stations
}

pub(crate) fn platforms_of(track: &Track, station: &str) -> Vec<PlatformId> {
    let platforms = track.platforms().iter();
    platforms
        .filter(|platform| platform.station == station)
        .map(|platform| platform.id)
        .collect()
}

/// From each platform of the first station to each one of the last, the cheapest first.
/// The last one under the train, in its direction.
fn platform_under(world: &World, id: TrainId) -> Option<PlatformId> {
    let train = world.trains.get(&id)?;
    let platforms = train.travel_path().platforms(&world.track);
    let under = platforms.into_iter().rfind(|platform| {
        platform.start_distance < train.front_distance()
            && train.rear_distance() < platform.end_distance
    })?;
    Some(under.platform)
}

fn ways_of(track: &Track, stations: &[&str], size: &ConsistSize) -> Vec<ServiceWay> {
    let settings = RunningSettings {
        maximum_speed_kilometres_per_hour: size.maximum_speed_kilometres_per_hour,
        train_length: size.length,
    };
    let mut ways: Vec<(u64, ServiceWay)> = Vec::new();
    for origin in platforms_of(track, stations[0]) {
        for destination in platforms_of(track, stations[stations.len() - 1]) {
            let between = &stations[1..stations.len() - 1];
            // Not every platform leads to every other one.
            let trip = way_between(track, origin, destination, between, size.length);
            if let Ok(trip) = trip
                && let Some(front_distance) = trip.start_distance()
            {
                let way = ServiceWay {
                    profile: RunningProfile::new(&trip, front_distance, &settings),
                    front_distance,
                    trip,
                };
                ways.push((way.trip.path.cost(track), way));
            }
        }
    }
    ways.sort_by_key(|(cost, _)| *cost);
    // Those that go a long way round, or far on the wrong track, are for nobody.
    let longest_cost = ways.first().map_or(0, |(cost, _)| cost + cost * 3 / 5);
    ways.into_iter()
        .take_while(|(cost, _)| *cost <= longest_cost)
        .map(|(_, way)| way)
        .collect()
}

fn way_between(
    track: &Track,
    origin: PlatformId,
    destination: PlatformId,
    between: &[&str],
    train_length: f64,
) -> anyhow::Result<Trip> {
    let call = |platform| PlatformCall {
        platform,
        is_stop: true,
    };
    // Without the stations first: the way decides at which platform of each one it stops.
    let direct = Trip::find(track, &[call(origin), call(destination)], train_length)?;
    let mut calls = vec![call(origin)];
    for &station in between {
        let met = direct.platforms.iter().find(|met| {
            track
                .platform(met.platform)
                .is_some_and(|platform| platform.station == station)
        });
        let met = met.with_context(|| format!("{station} is not on the way"))?;
        calls.push(call(met.platform));
    }
    calls.push(call(destination));
    Trip::find(track, &calls, train_length)
}
