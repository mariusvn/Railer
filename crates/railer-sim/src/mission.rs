//! What the player does in free drive: see "Missions" in docs/WORLD.md. A mission only reads the
//! world, gives the player's train its way, and never makes, moves or removes a train.

use serde::{Deserialize, Serialize};

use anyhow::{Context, bail, ensure};
use glam::DVec3;

use crate::day_traffic::{DayTraffic, ServiceRun, platforms_of};
use crate::format::track::{PlatformId, SegmentId};
use crate::next_trip::PlannedTrip;
use crate::track::{Path, Track};
use crate::traffic::StopTime;
use crate::train::{Handling, TrainId};
use crate::trip_report::{TripReport, TripWatch, mark};
use crate::world::{STANDSTILL_SPEED, World};

/// The services offered leave within this.
const OFFERED_SECONDS: f64 = 3600.0;
/// Before the departure, when the way is asked.
const WAY_SECONDS: f64 = 240.0;
/// Between two asks, after a refusal.
const RETRY_SECONDS: f64 = 20.0;
/// A train that has not left this long after its time gives the way back.
const LATE_SECONDS: f64 = 300.0;
/// After its departure, a service whose train never came is given up.
const MISSED_SECONDS: f64 = 600.0;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MissionId(pub u32);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum MissionKind {
    /// A trip chosen by the player.
    Free,
    /// `departure` is one of `DayTraffic`.
    Service { departure: usize },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum Task {
    /// To a stop at each of these stations.
    Run { stations: Vec<String> },
}

#[derive(Deserialize, Serialize)]
pub struct Mission {
    pub id: MissionId,
    pub kind: MissionKind,
    pub title: String,
    pub departure_seconds: Option<f64>,
    /// Empty for a free trip.
    pub tasks: Vec<Task>,
    /// In `tasks`: the present one.
    pub task_index: usize,
    /// Grows each time the mission gives the train a way, which may move the driver to the other
    /// cab.
    pub run_count: u32,
    player: TrainId,
    handling: Handling,
    maximum_speed_kilometres_per_hour: f64,
    /// Of a service: where its train is waited for.
    start_station: String,
    /// Of a service, without the other trains: lateness is counted on these.
    planned_stops: Vec<PlannedStation>,
    way: Way,
    retry_seconds: f64,
    watch: Option<TripWatch>,
}

#[derive(Clone, Deserialize, Serialize)]
struct PlannedStation {
    station: String,
    arrival_seconds: f64,
    departure_seconds: Option<f64>,
}

/// The way of a service.
#[derive(Clone, Copy, Deserialize, Serialize)]
enum Way {
    ToAsk,
    Given {
        seconds: f64,
    },
    /// Until the player closes the doors or moves the power.
    TakenBack {
        were_doors_closed: bool,
        was_power_off: bool,
    },
}

#[derive(Clone, Debug)]
pub struct MissionOffer {
    pub kind: MissionKind,
    pub title: String,
    pub departure_seconds: Option<f64>,
    pub arrival_seconds: Option<f64>,
    pub metres: f64,
    pub stop_count: usize,
    /// Where a service starts, when that is before the station of the player.
    pub comes_from: Option<String>,
    /// The AI train that would be replaced.
    pub takes_over: Option<TrainId>,
    /// Station it starts from.
    pub place: String,
    /// In a straight line from the player's train to where it starts, in metres. 0 without a train.
    pub empty_metres: f64,
}

/// To draw a mission or an offer on a map.
pub struct MissionWay {
    pub path: Option<Path>,
    pub from_distance: f64,
    pub to_distance: f64,
    /// Of the places it starts and ends at.
    pub ends: [DVec3; 2],
    /// Along the path, with the name of the station.
    pub stops: Vec<(f64, String)>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FinishedMission {
    pub kind: MissionKind,
    pub title: String,
    pub report: TripReport,
    pub points: u32,
    pub end_seconds: f64,
}

/// What the status bar shows.
#[derive(Clone, Debug)]
pub struct PresentTask {
    /// Such as `Next stop: Nîmes`.
    pub instruction: String,
    /// Of the next stop.
    pub planned_seconds: Option<f64>,
    pub late_seconds: f64,
}

/// What the player does now and has done.
#[derive(Default, Deserialize, Serialize)]
pub struct MissionBook {
    /// A free trip or a service.
    pub current: Option<Mission>,
    pub done: Vec<FinishedMission>,
    /// Off in the game: also offers the services that pass where the train stands.
    pub offers_services_on_their_way: bool,
    next_mission_number: u32,
}

impl MissionBook {
    pub fn accepted(&self) -> impl Iterator<Item = &Mission> {
        self.current.iter()
    }

    /// `consist_names` are those of the services made of the same vehicles as the player's train.
    pub fn offers(
        &self,
        world: &World,
        day: Option<&DayTraffic>,
        player: Option<TrainId>,
        consist_names: &[String],
    ) -> Vec<MissionOffer> {
        let (Some(day), Some(player)) = (day, player) else {
            return Vec::new();
        };
        let front = front_of(world, player);
        let now = world.clock_seconds();
        let offered_seconds = now..=now + OFFERED_SECONDS;
        let mut offers: Vec<MissionOffer> = self
            .service_runs(world, day, player, consist_names)
            .filter(|service| offered_seconds.contains(&service.3.departure_seconds))
            .map(|service| service_offer(world, front, service))
            .collect();
        let departure_of = |offer: &MissionOffer| offer.departure_seconds.unwrap_or_default();
        offers.sort_by(|a, b| departure_of(a).total_cmp(&departure_of(b)));
        offers
    }

    /// When the next service on offer leaves, however far that is.
    pub fn next_departure_seconds(
        &self,
        world: &World,
        day: &DayTraffic,
        player: TrainId,
        consist_names: &[String],
    ) -> Option<f64> {
        self.service_runs(world, day, player, consist_names)
            .map(|(_, _, _, run)| run.departure_seconds)
            .min_by(f64::total_cmp)
    }

    /// With the station each one is taken from, and the train that would be replaced.
    fn service_runs<'a>(
        &'a self,
        world: &'a World,
        day: &'a DayTraffic,
        player: TrainId,
        consist_names: &'a [String],
    ) -> impl Iterator<Item = (usize, String, Option<TrainId>, ServiceRun)> + 'a {
        let standing = station_of(world, player);
        let on_the_way = standing
            .as_ref()
            .filter(|_| self.offers_services_on_their_way)
            .map(|(station, _)| station.clone());
        day.departures_offered(world, on_the_way, consist_names)
            .filter_map(move |(departure, station, takes_over)| {
                let platform = standing
                    .as_ref()
                    .filter(|(known, _)| *known == station)
                    .map(|&(_, platform)| platform);
                let run = day.service_run(departure, &station, platform)?;
                Some((departure, station, takes_over, run))
            })
    }

    /// Nothing changes when the offer is refused. A service closes a free trip.
    pub fn take(
        &mut self,
        world: &mut World,
        mut day: Option<&mut DayTraffic>,
        player: TrainId,
        offer: &MissionOffer,
        handling: Handling,
    ) -> anyhow::Result<()> {
        ensure!(world.trains.contains_key(&player), "there is no such train");
        let MissionKind::Service { departure } = offer.kind else {
            bail!("a free trip is not on offer");
        };
        let has_service = self
            .current
            .as_ref()
            .is_some_and(|mission| mission.kind != MissionKind::Free);
        ensure!(!has_service, "one passenger service at a time");
        let mut mission = Mission::new(
            MissionId(self.next_mission_number),
            offer.kind.clone(),
            offer.title.clone(),
            player,
            handling,
        );
        let present_day = day.as_deref_mut().context("there is no traffic")?;
        let platform = station_of(world, player)
            .filter(|(station, _)| *station == offer.place)
            .map(|(_, platform)| platform);
        let run = present_day
            .service_run(departure, &offer.place, platform)
            .context("this service does not leave from there")?;
        ensure!(
            present_day.reserve(world, departure),
            "this departure is not free any more"
        );
        mission.plan_service(offer.place.clone(), &run);
        if let Some(free) = self.current.take() {
            self.close(free, world, day);
        }
        world.cancel_trip(player);
        self.next_mission_number += 1;
        self.current = Some(mission);
        Ok(())
    }

    /// A trip outside the services. `plan` is started here; without one, the trip that the train has
    /// already is followed, such as the first one of a game. A service that waits for the train at its
    /// station is kept.
    pub fn start_free(
        &mut self,
        world: &mut World,
        day: Option<&mut DayTraffic>,
        player: TrainId,
        plan: Option<PlannedTrip>,
        handling: Handling,
        maximum_speed_kilometres_per_hour: f64,
    ) -> anyhow::Result<()> {
        if let Some(plan) = plan {
            world.start_next_trip(player, plan, handling)?;
        }
        if self.current.as_ref().is_some_and(Mission::is_waiting) {
            return Ok(());
        }
        let trip = world.trips.get(&player).context("this train has no trip")?;
        let destination = trip
            .stops
            .last()
            .and_then(|stop| world.track.platform(stop.platform));
        let title = destination.map_or_else(
            || "Shunting".to_owned(),
            |platform| format!("To {}", platform.station),
        );
        ensure!(world.trains.contains_key(&player), "there is no such train");
        let mut mission = Mission::new(
            MissionId(self.next_mission_number),
            MissionKind::Free,
            title,
            player,
            handling,
        );
        self.next_mission_number += 1;
        let times = TripWatch::times_of(world, player, maximum_speed_kilometres_per_hour);
        mission.watch = TripWatch::new(world, player, times);
        if let Some(previous) = self.current.take() {
            self.close(previous, world, day);
        }
        self.current = Some(mission);
        Ok(())
    }

    /// Gives it up, and its trip. A departure that had not left is given back.
    pub fn give_up(&mut self, world: &mut World, day: Option<&mut DayTraffic>, id: MissionId) {
        let Some(mission) = self.remove(id) else {
            return;
        };
        let player = mission.player;
        self.close(mission, world, day);
        world.cancel_trip(player);
    }

    /// For tests of the game: it ends here, as if it had been driven without a fault.
    pub fn complete(&mut self, world: &mut World, id: MissionId) {
        let Some(mission) = self.remove(id) else {
            return;
        };
        let now = world.clock_seconds();
        self.record(&mission, TripReport::empty(now), now);
        world.cancel_trip(mission.player);
    }

    fn remove(&mut self, id: MissionId) -> Option<Mission> {
        self.current.take_if(|mission| mission.id == id)
    }

    /// Once after each step of the world. How many missions have just finished: they are the last
    /// ones of `done`.
    pub fn follow(&mut self, world: &mut World) -> usize {
        let done_before = self.done.len();
        if let Some(mission) = &mut self.current {
            if let MissionKind::Service { departure } = mission.kind
                && mission.is_missed(world)
            {
                world.returned_departures.push(departure);
                self.current = None;
            } else {
                if matches!(mission.kind, MissionKind::Service { .. }) {
                    mission.follow_way(world);
                }
                let report = mission.watch.as_mut().and_then(|watch| watch.follow(world));
                if let Some(report) = report
                    && let Some(mission) = self.current.take()
                {
                    self.record(&mission, report, world.clock_seconds());
                }
            }
        }
        self.done.len() - done_before
    }

    pub fn present_task(&self, world: &World) -> Option<PresentTask> {
        self.accepted().next()?.present_task(world)
    }

    pub fn task_of(&self, world: &World, id: MissionId) -> Option<PresentTask> {
        self.accepted()
            .find(|mission| mission.id == id)?
            .present_task(world)
    }

    fn close(&mut self, mission: Mission, world: &World, day: Option<&mut DayTraffic>) {
        // One that never left is as if it had not been taken.
        let Some(watch) = mission.watch.as_ref().filter(|watch| watch.has_moved()) else {
            if let MissionKind::Service { departure } = mission.kind
                && let Some(day) = day
            {
                day.release(departure, world.clock_seconds());
            }
            return;
        };
        let mut report = watch.report().clone();
        report.end_seconds = world.clock_seconds();
        report.is_given_up = report
            .stops
            .last()
            .is_some_and(|stop| stop.arrival_seconds.is_none());
        self.record(&mission, report, world.clock_seconds());
    }

    fn record(&mut self, mission: &Mission, report: TripReport, end_seconds: f64) {
        self.done.push(FinishedMission {
            kind: mission.kind.clone(),
            title: mission.title.clone(),
            points: mark(&report).points,
            report,
            end_seconds,
        });
    }
}

impl Mission {
    fn new(
        id: MissionId,
        kind: MissionKind,
        title: String,
        player: TrainId,
        handling: Handling,
    ) -> Self {
        Self {
            id,
            kind,
            title,
            departure_seconds: None,
            tasks: Vec::new(),
            task_index: 0,
            run_count: 0,
            player,
            handling,
            maximum_speed_kilometres_per_hour: 0.0,
            start_station: String::new(),
            planned_stops: Vec::new(),
            way: Way::ToAsk,
            retry_seconds: 0.0,
            watch: None,
        }
    }

    /// A service that has no way yet, or not any more.
    fn is_waiting(&self) -> bool {
        matches!(self.kind, MissionKind::Service { .. }) && !matches!(self.way, Way::Given { .. })
    }

    fn has_left(&self) -> bool {
        self.watch.as_ref().is_some_and(TripWatch::has_moved)
    }

    fn is_at_start(&self, world: &World) -> bool {
        station_of(world, self.player).is_some_and(|(station, _)| station == self.start_station)
    }

    fn plan_service(&mut self, start_station: String, run: &ServiceRun) {
        let stops = &run.stations[1..];
        self.start_station = start_station;
        self.departure_seconds = Some(run.departure_seconds);
        self.maximum_speed_kilometres_per_hour = run.maximum_speed_kilometres_per_hour;
        self.tasks = vec![Task::Run {
            stations: stops.to_vec(),
        }];
        self.planned_stops = stops
            .iter()
            .zip(&run.arrival_seconds)
            .enumerate()
            .map(|(index, (station, &arrival_seconds))| PlannedStation {
                station: station.clone(),
                arrival_seconds,
                departure_seconds: (index + 1 < stops.len())
                    .then_some(arrival_seconds + crate::timetable::DWELL_SECONDS),
            })
            .collect();
    }

    /// Whether the train of a service did not come in time.
    fn is_missed(&self, world: &World) -> bool {
        self.is_waiting()
            && !self.has_left()
            && self
                .departure_seconds
                .is_some_and(|departure| world.clock_seconds() >= departure + MISSED_SECONDS)
            && !self.is_at_start(world)
    }

    fn present_task(&self, world: &World) -> Option<PresentTask> {
        let simple = |instruction| {
            Some(PresentTask {
                instruction,
                planned_seconds: None,
                late_seconds: 0.0,
            })
        };
        let now = world.clock_seconds();
        if self.is_waiting() && !self.has_left() && !self.is_at_start(world) {
            return Some(PresentTask {
                instruction: format!("Go to {}", self.start_station),
                planned_seconds: self.departure_seconds,
                late_seconds: self
                    .departure_seconds
                    .map_or(0.0, |departure| (now - departure).max(0.0)),
            });
        }
        let stops = self.watch.as_ref().map(|watch| &watch.report().stops);
        let next = stops.and_then(|stops| stops.iter().find(|stop| stop.arrival_seconds.is_none()));
        let (station, planned_seconds) = match (next, stops) {
            (Some(stop), _) => (stop.station.clone(), stop.planned_arrival_seconds),
            // Before the way is given.
            (None, None) => match self.planned_stops.first() {
                Some(stop) => (stop.station.clone(), Some(stop.arrival_seconds)),
                None => return simple("Shunting".to_owned()),
            },
            (None, Some(stops)) => match stops.last() {
                Some(stop) => return simple(format!("Open the doors at {}", stop.station)),
                None => return simple("Shunting".to_owned()),
            },
        };
        let has_left = self.watch.as_ref().is_some_and(TripWatch::has_moved);
        let departure_delay = self
            .departure_seconds
            .filter(|_| !has_left)
            .map_or(0.0, |departure| now - departure);
        let arrival_delay = planned_seconds.map_or(0.0, |planned| now - planned);
        Some(PresentTask {
            instruction: format!("Next stop: {station}"),
            planned_seconds,
            late_seconds: departure_delay.max(arrival_delay).max(0.0),
        })
    }

    /// Asks the way of a service in time, and gives it back when the train does not use it.
    fn follow_way(&mut self, world: &mut World) {
        let Some(departure_seconds) = self.departure_seconds else {
            return;
        };
        let now = world.clock_seconds();
        let Some(train) = world.trains.get(&self.player) else {
            return;
        };
        let are_doors_closed = train.are_doors_closed();
        let is_power_off = train.controls().power == 0.0;
        let has_left = self.has_left();
        // A change of cab, a coupling or a cut removes the trip.
        if matches!(self.way, Way::Given { .. }) && !world.trips.contains_key(&self.player) {
            if !has_left {
                self.watch = None;
            }
            // Asked again once the driver is ready, not against what they are doing.
            self.way = Way::TakenBack {
                were_doors_closed: are_doors_closed,
                was_power_off: is_power_off,
            };
            return;
        }
        match self.way {
            Way::ToAsk => {
                if now >= departure_seconds - WAY_SECONDS
                    && now >= self.retry_seconds
                    && (has_left || self.is_at_start(world))
                    && self.ask_way(world, departure_seconds).is_err()
                {
                    self.retry_seconds = now + RETRY_SECONDS;
                }
            }
            Way::Given { seconds } => {
                if now >= departure_seconds.max(seconds) + LATE_SECONDS && !has_left {
                    world.cancel_trip(self.player);
                    self.watch = None;
                    self.way = Way::TakenBack {
                        were_doors_closed: are_doors_closed,
                        was_power_off: is_power_off,
                    };
                }
            }
            Way::TakenBack {
                were_doors_closed,
                was_power_off,
            } => {
                let is_ready =
                    (are_doors_closed && !were_doors_closed) || (!is_power_off && was_power_off);
                if is_ready {
                    self.way = Way::ToAsk;
                    self.retry_seconds = now;
                } else {
                    self.way = Way::TakenBack {
                        were_doors_closed: are_doors_closed,
                        was_power_off: is_power_off,
                    };
                }
            }
        }
    }

    fn ask_way(&mut self, world: &mut World, departure_seconds: f64) -> anyhow::Result<()> {
        // Of those of the report: what is left of a service under way.
        let served_count = self.watch.as_ref().and_then(|watch| {
            let stops = &watch.report().stops;
            stops
                .iter()
                .rposition(|stop| stop.arrival_seconds.is_some())
        });
        let first_left = served_count
            .map_or(0, |index| index + 1)
            .min(self.planned_stops.len().saturating_sub(1));
        let (destination, between) = self.planned_stops[first_left..]
            .split_last()
            .context("this service goes nowhere")?;
        let between: Vec<&str> = between.iter().map(|stop| stop.station.as_str()).collect();
        let plan = world.plan_next_trip(
            self.player,
            &platforms_of(&world.track, &destination.station),
            &between,
            self.maximum_speed_kilometres_per_hour,
        )?;
        let now = world.clock_seconds();
        world.start_next_trip_from(self.player, plan, self.handling, departure_seconds.max(now))?;
        let trip = world.trips.get(&self.player).context("no trip was given")?;
        let times = trip
            .stops
            .iter()
            .filter_map(|stop| {
                let station = &world.track.platform(stop.platform)?.station;
                let planned = self.planned_stops.iter().find(|p| p.station == *station)?;
                Some(StopTime {
                    platform: stop.platform,
                    arrival_seconds: planned.arrival_seconds,
                    departure_seconds: planned.departure_seconds,
                })
            })
            .collect();
        match &mut self.watch {
            Some(watch) if watch.has_moved() => watch.resume(world),
            _ => self.watch = TripWatch::new(world, self.player, times),
        }
        self.way = Way::Given { seconds: now };
        self.run_count += 1;
        Ok(())
    }
}

/// The station of the platform where the train stands.
fn station_of(world: &World, id: TrainId) -> Option<(String, PlatformId)> {
    let train = world.trains.get(&id)?;
    if train.speed().abs() >= STANDSTILL_SPEED {
        return None;
    }
    let platforms = train.travel_path().platforms(&world.track);
    let under = platforms.iter().find(|platform| {
        platform.start_distance < train.front_distance()
            && train.rear_distance() < platform.end_distance
    })?;
    let platform = world.track.platform(under.platform)?;
    Some((platform.station.clone(), under.platform))
}

/// Of the front of the train.
fn front_of(world: &World, id: TrainId) -> Option<DVec3> {
    let train = world.trains.get(&id)?;
    let path = train.travel_path();
    Some(path.pose_at(&world.track, train.front_distance()).position)
}

fn position_on(track: &Track, segment: SegmentId, distance: f64) -> Option<DVec3> {
    Some(track.segment(segment)?.pose_at(distance).position)
}

fn service_offer(
    world: &World,
    front: Option<DVec3>,
    (departure, station, takes_over, run): (usize, String, Option<TrainId>, ServiceRun),
) -> MissionOffer {
    let start = platforms_of(&world.track, &station)
        .first()
        .and_then(|&id| world.track.platform(id))
        .and_then(|platform| {
            let distance = (platform.start_distance + platform.end_distance) / 2.0;
            position_on(&world.track, platform.segment, distance)
        });
    let stop_count = run.arrival_seconds.len();
    MissionOffer {
        kind: MissionKind::Service { departure },
        title: format!("{station} - {}", run.stations[run.stations.len() - 1]),
        departure_seconds: Some(run.departure_seconds),
        arrival_seconds: run.arrival_seconds.last().copied(),
        metres: run.metres,
        stop_count,
        comes_from: run.comes_from,
        takes_over,
        place: station,
        empty_metres: front
            .zip(start)
            .map_or(0.0, |(front, start)| front.distance(start)),
    }
}

pub fn way_of(world: &World, day: Option<&DayTraffic>, kind: &MissionKind) -> Option<MissionWay> {
    let track = &world.track;
    match *kind {
        MissionKind::Free => None,
        MissionKind::Service { departure } => {
            let (trip, from_distance) = day?.way_of_departure(departure)?;
            let to_distance = trip.stops.last()?.end_distance;
            Some(MissionWay {
                from_distance,
                to_distance,
                ends: [from_distance, to_distance]
                    .map(|distance| trip.path.pose_at(track, distance).position),
                stops: trip
                    .stops
                    .iter()
                    .filter_map(|stop| {
                        let platform = track.platform(stop.platform)?;
                        Some((stop.end_distance, platform.station.clone()))
                    })
                    .collect(),
                path: Some(trip.path.clone()),
            })
        }
    }
}
