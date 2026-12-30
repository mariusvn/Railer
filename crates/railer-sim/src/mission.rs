//! What the player does: see "Missions" in docs/MISSIONS.md. A mission only reads the world, gives
//! the player's train its way, and never makes, moves or removes a train.

use serde::{Deserialize, Serialize};

use anyhow::{Context, bail, ensure};

use crate::day_traffic::{DayTraffic, platforms_of};
use crate::format::track::{PlatformId, Side};
use crate::format::yard::{Siding, SidingId, YardFile};
use crate::next_trip::PlannedTrip;
use crate::track::Path;
use crate::traffic::StopTime;
use crate::train::{Handling, Train, TrainId};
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
const LARGEST_WAGON_OFFERS: usize = 3;
/// Metres past the ends of a siding where wagons still count as being on it.
const SIDING_MARGIN: f64 = 5.0;
/// Kilometres per hour, to find which sidings can be reached.
const SHUNTING_SPEED: f64 = 30.0;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum MissionKind {
    /// A trip chosen by the player.
    Free,
    /// `departure` is one of `DayTraffic`.
    Service { departure: usize },
    Wagons {
        from: SidingId,
        to: SidingId,
        vehicle_count: usize,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum Task {
    /// To a stop at each of these stations.
    Run { stations: Vec<String> },
    /// Couple to the wagons that stand there.
    Fetch { siding: Siding },
    /// Leave them there.
    Bring { siding: Siding },
}

#[derive(Deserialize, Serialize)]
pub struct Mission {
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
    /// Without the wagons.
    own_vehicle_count: usize,
    /// Of a service, without the other trains: lateness is counted on these.
    planned_stops: Vec<PlannedStation>,
    way: Way,
    retry_seconds: f64,
    watch: Option<TripWatch>,
    /// Of the trips before the one watched.
    earlier: Option<TripReport>,
    /// Of the trip of `watch`.
    watched_path: Option<Path>,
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
    /// The AI train that would be replaced.
    pub takes_over: Option<TrainId>,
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
    /// Such as `Next stop: Nîmes` or `Couple to the wagons in Depot 1`.
    pub instruction: String,
    /// Of the next stop.
    pub planned_seconds: Option<f64>,
    pub late_seconds: f64,
}

/// What the player does now and has done.
#[derive(Default, Deserialize, Serialize)]
pub struct MissionBook {
    pub current: Option<Mission>,
    pub done: Vec<FinishedMission>,
}

impl MissionBook {
    /// `consist_names` are those of the services made of the same vehicles as the player's train.
    pub fn offers(
        &self,
        world: &World,
        day: Option<&DayTraffic>,
        yard: Option<&YardFile>,
        player: TrainId,
        consist_names: &[String],
    ) -> Vec<MissionOffer> {
        let mut offers = Vec::new();
        if let Some(day) = day
            && let Some((station, platform)) = station_of(world, player)
        {
            let latest_seconds = world.clock_seconds() + OFFERED_SECONDS;
            for (departure, takes_over) in day.departures_from(world, &station, consist_names) {
                let Some(run) = day.service_run(departure, platform) else {
                    continue;
                };
                if run.departure_seconds > latest_seconds {
                    break;
                }
                offers.push(MissionOffer {
                    kind: MissionKind::Service { departure },
                    title: format!("{station} - {}", run.stations[run.stations.len() - 1]),
                    departure_seconds: Some(run.departure_seconds),
                    arrival_seconds: run.arrival_seconds.last().copied(),
                    metres: run.metres,
                    stop_count: run.arrival_seconds.len(),
                    takes_over,
                });
            }
        }
        if let Some(yard) = yard {
            offers.extend(wagon_offers(world, day, yard, player));
        }
        offers
    }

    /// When the next service leaves from the station of the player, however far that is.
    pub fn next_departure_seconds(
        &self,
        world: &World,
        day: &DayTraffic,
        player: TrainId,
        consist_names: &[String],
    ) -> Option<f64> {
        let (station, platform) = station_of(world, player)?;
        day.departures_from(world, &station, consist_names)
            .find_map(|(departure, _)| day.service_run(departure, platform))
            .map(|run| run.departure_seconds)
    }

    /// Closes the present mission. Nothing changes when the offer is refused.
    pub fn take(
        &mut self,
        world: &mut World,
        mut day: Option<&mut DayTraffic>,
        yard: Option<&YardFile>,
        player: TrainId,
        offer: &MissionOffer,
        handling: Handling,
    ) -> anyhow::Result<()> {
        let own_vehicle_count = world
            .trains
            .get(&player)
            .context("there is no such train")?
            .vehicles
            .len();
        let mut mission = Mission::new(
            offer.kind.clone(),
            offer.title.clone(),
            player,
            handling,
            own_vehicle_count,
        );
        match offer.kind {
            MissionKind::Free => bail!("a free trip is not on offer"),
            MissionKind::Service { departure } => {
                let day = day.as_deref_mut().context("there is no traffic")?;
                let (station, platform) =
                    station_of(world, player).context("the train does not stand at a station")?;
                let run = day
                    .service_run(departure, platform)
                    .filter(|run| run.stations[0] == station)
                    .context("this service does not leave from here")?;
                ensure!(
                    day.reserve(world, departure, &station),
                    "this departure is not free any more"
                );
                let stops = &run.stations[1..];
                mission.departure_seconds = Some(run.departure_seconds);
                mission.maximum_speed_kilometres_per_hour = run.maximum_speed_kilometres_per_hour;
                mission.tasks = vec![Task::Run {
                    stations: stops.to_vec(),
                }];
                mission.planned_stops = stops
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
            MissionKind::Wagons { from, to, .. } => {
                let yard = yard.context("there is no yard")?;
                ensure!(
                    wagon_offers(world, day.as_deref(), yard, player)
                        .iter()
                        .any(|known| known.kind == offer.kind),
                    "these wagons cannot be moved any more"
                );
                let siding = |id| {
                    let siding = yard.sidings.iter().find(|siding| siding.id == id);
                    siding.cloned().context("there is no such siding")
                };
                mission.tasks = vec![
                    Task::Fetch {
                        siding: siding(from)?,
                    },
                    Task::Bring {
                        siding: siding(to)?,
                    },
                ];
            }
        }
        self.close(world, day);
        world.cancel_trip(player);
        self.current = Some(mission);
        Ok(())
    }

    /// A trip outside the services. `plan` is started here; without one, the trip that the train has
    /// already is followed, such as the first one of a game. During a mission that moves wagons, a
    /// shunting trip is part of it.
    pub fn start_free(
        &mut self,
        world: &mut World,
        day: Option<&mut DayTraffic>,
        player: TrainId,
        plan: Option<PlannedTrip>,
        handling: Handling,
        maximum_speed_kilometres_per_hour: f64,
    ) -> anyhow::Result<()> {
        let is_part_of_the_mission = self
            .current
            .as_ref()
            .is_some_and(|mission| matches!(mission.kind, MissionKind::Wagons { .. }))
            && plan
                .as_ref()
                .is_some_and(|plan| plan.trip.shunting.is_some());
        if let Some(plan) = plan {
            world.start_next_trip(player, plan, handling)?;
        }
        if is_part_of_the_mission {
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
        let own_vehicle_count = world
            .trains
            .get(&player)
            .context("there is no such train")?
            .vehicles
            .len();
        let mut mission = Mission::new(
            MissionKind::Free,
            title,
            player,
            handling,
            own_vehicle_count,
        );
        let times = TripWatch::times_of(world, player, maximum_speed_kilometres_per_hour);
        mission.watch = TripWatch::new(world, player, times);
        self.close(world, day);
        self.current = Some(mission);
        Ok(())
    }

    /// The trip is cancelled. A departure that had not left is given back.
    pub fn give_up(&mut self, world: &mut World, day: Option<&mut DayTraffic>) {
        let Some(player) = self.current.as_ref().map(|mission| mission.player) else {
            return;
        };
        self.close(world, day);
        world.cancel_trip(player);
    }

    /// Once after each step of the world. Returns a mission that has just finished.
    pub fn follow(&mut self, world: &mut World) -> Option<&FinishedMission> {
        let mission = self.current.as_mut()?;
        let report = match mission.kind {
            MissionKind::Free => mission.watch.as_mut()?.follow(world)?,
            MissionKind::Service { .. } => {
                mission.follow_way(world);
                mission.watch.as_mut()?.follow(world)?
            }
            MissionKind::Wagons { .. } => {
                if !mission.follow_wagons(world) {
                    return None;
                }
                mission.take_report(world)?
            }
        };
        let mission = self.current.take()?;
        self.record(mission.kind, mission.title, report, world.clock_seconds());
        self.done.last()
    }

    pub fn present_task(&self, world: &World) -> Option<PresentTask> {
        let mission = self.current.as_ref()?;
        let simple = |instruction| {
            Some(PresentTask {
                instruction,
                planned_seconds: None,
                late_seconds: 0.0,
            })
        };
        match mission.tasks.get(mission.task_index) {
            Some(Task::Fetch { siding }) => {
                return simple(format!("Couple to the wagons in {}", siding.name));
            }
            Some(Task::Bring { siding }) => {
                return simple(format!("Leave the wagons in {}", siding.name));
            }
            Some(Task::Run { .. }) | None => {}
        }
        let stops = mission.watch.as_ref().map(|watch| &watch.report().stops);
        let next = stops.and_then(|stops| stops.iter().find(|stop| stop.arrival_seconds.is_none()));
        let (station, planned_seconds) = match (next, stops) {
            (Some(stop), _) => (stop.station.clone(), stop.planned_arrival_seconds),
            // Before the way is given.
            (None, None) => match mission.planned_stops.first() {
                Some(stop) => (stop.station.clone(), Some(stop.arrival_seconds)),
                None => return simple("Shunting".to_owned()),
            },
            (None, Some(stops)) => match stops.last() {
                Some(stop) => return simple(format!("Open the doors at {}", stop.station)),
                None => return simple("Shunting".to_owned()),
            },
        };
        let now = world.clock_seconds();
        let has_left = mission.watch.as_ref().is_some_and(TripWatch::has_moved);
        let departure_delay = mission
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

    fn close(&mut self, world: &World, day: Option<&mut DayTraffic>) {
        let Some(mut mission) = self.current.take() else {
            return;
        };
        let has_moved = mission.watch.as_ref().is_some_and(TripWatch::has_moved)
            || mission
                .earlier
                .as_ref()
                .is_some_and(|report| report.metres_run > 0.0);
        // One that never left is as if it had not been taken.
        if !has_moved {
            if let MissionKind::Service { departure } = mission.kind
                && let Some(day) = day
            {
                day.release(departure, world.clock_seconds());
            }
            return;
        }
        if let Some(mut report) = mission.take_report(world) {
            report.is_given_up = matches!(mission.kind, MissionKind::Wagons { .. })
                || report
                    .stops
                    .last()
                    .is_some_and(|stop| stop.arrival_seconds.is_none());
            self.record(mission.kind, mission.title, report, world.clock_seconds());
        }
    }

    fn record(&mut self, kind: MissionKind, title: String, report: TripReport, end_seconds: f64) {
        self.done.push(FinishedMission {
            kind,
            title,
            points: mark(&report).points,
            report,
            end_seconds,
        });
    }
}

impl Mission {
    fn new(
        kind: MissionKind,
        title: String,
        player: TrainId,
        handling: Handling,
        own_vehicle_count: usize,
    ) -> Self {
        Self {
            kind,
            title,
            departure_seconds: None,
            tasks: Vec::new(),
            task_index: 0,
            run_count: 0,
            player,
            handling,
            maximum_speed_kilometres_per_hour: 0.0,
            own_vehicle_count,
            planned_stops: Vec::new(),
            way: Way::ToAsk,
            retry_seconds: 0.0,
            watch: None,
            earlier: None,
            watched_path: None,
        }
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
        match self.way {
            Way::ToAsk => {
                if now >= departure_seconds - WAY_SECONDS
                    && now >= self.retry_seconds
                    && self.ask_way(world, departure_seconds).is_err()
                {
                    self.retry_seconds = now + RETRY_SECONDS;
                }
            }
            Way::Given { seconds } => {
                if now >= departure_seconds.max(seconds) + LATE_SECONDS
                    && !self.watch.as_ref().is_some_and(TripWatch::has_moved)
                {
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
        let (destination, between) = self
            .planned_stops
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
        self.watch = TripWatch::new(world, self.player, times);
        self.way = Way::Given { seconds: now };
        self.run_count += 1;
        Ok(())
    }

    /// Watches each trip that the player starts. Returns whether the wagons are where they belong.
    fn follow_wagons(&mut self, world: &World) -> bool {
        let path = world.trips.get(&self.player).map(|trip| &trip.path);
        if path.is_some() && path != self.watched_path.as_ref() {
            self.watched_path = path.cloned();
            self.earlier = self.take_report(world);
            // No time limit.
            self.watch = TripWatch::new(world, self.player, Vec::new());
        }
        if let Some(report) = self.watch.as_mut().and_then(|watch| watch.follow(world)) {
            self.watch = None;
            match &mut self.earlier {
                Some(earlier) => earlier.add(report),
                None => self.earlier = Some(report),
            }
        }

        let MissionKind::Wagons { vehicle_count, .. } = self.kind else {
            return false;
        };
        let Some(train) = world.trains.get(&self.player) else {
            return false;
        };
        match self.tasks.get(self.task_index) {
            Some(Task::Fetch { .. }) => {
                if train.vehicles.len() >= self.own_vehicle_count + vehicle_count {
                    self.task_index += 1;
                }
                false
            }
            Some(Task::Bring { siding }) => {
                train.vehicles.len() <= self.own_vehicle_count
                    && world.trains.values().any(|wagons| {
                        !wagons.has_driver()
                            && wagons.vehicles.len() == vehicle_count
                            && stands_on(world, wagons, siding)
                    })
            }
            _ => false,
        }
    }

    /// Of all the trips so far, which are then no longer watched.
    fn take_report(&mut self, world: &World) -> Option<TripReport> {
        let present = self.watch.take().map(|watch| watch.give_up(world));
        let report = match (self.earlier.take(), present) {
            (Some(mut earlier), Some(present)) => {
                earlier.add(present);
                Some(earlier)
            }
            (earlier, present) => earlier.or(present),
        };
        report.map(|mut report| {
            report.is_given_up = false;
            report
        })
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

fn wagon_offers(
    world: &World,
    day: Option<&DayTraffic>,
    yard: &YardFile,
    player: TrainId,
) -> Vec<MissionOffer> {
    let mut offers = Vec::new();
    let Some(train) = world.trains.get(&player) else {
        return offers;
    };
    // A locomotive, not a trainset.
    let can_pull = train.has_driver()
        && train.speed().abs() < STANDSTILL_SPEED
        && train
            .vehicles
            .iter()
            .any(|vehicle| vehicle.systems.declaration().is_powered)
        && [Side::Left, Side::Right]
            .iter()
            .all(|&side| train.door_state(side).is_none());
    // shortcut: a train that can reach any siding can reach them all, turning back there. Search
    // ways with turns back when a route has yards that are apart.
    if !can_pull
        || !yard.sidings.iter().any(|siding| {
            world
                .plan_shunting(player, &siding.into(), SHUNTING_SPEED)
                .is_ok()
        })
    {
        return offers;
    }
    let mut destinations: Vec<SidingId> = Vec::new();
    let standing = world.trains.values().filter(|wagons| {
        !wagons.has_driver()
            && wagons
                .vehicles
                .iter()
                .all(|vehicle| vehicle.cabs.is_empty())
    });
    for wagons in standing {
        let Some(from) = yard
            .sidings
            .iter()
            .find(|siding| stands_on(world, wagons, siding))
        else {
            continue;
        };
        let length = train.length() + wagons.length();
        let Some(to) = yard.sidings.iter().find(|siding| {
            siding.id != from.id
                && !destinations.contains(&siding.id)
                && siding.length() >= length
                && is_empty(world, siding)
                && !day.is_some_and(|day| day.is_on_a_service(siding.segment))
        }) else {
            continue;
        };
        destinations.push(to.id);
        let middle = |siding: &Siding| {
            let segment = world.track.segment(siding.segment)?;
            let distance = (siding.start_distance + siding.end_distance) / 2.0;
            Some(segment.pose_at(distance).position)
        };
        let vehicle_count = wagons.vehicles.len();
        offers.push(MissionOffer {
            kind: MissionKind::Wagons {
                from: from.id,
                to: to.id,
                vehicle_count,
            },
            title: format!("{vehicle_count} wagons from {} to {}", from.name, to.name),
            departure_seconds: None,
            arrival_seconds: None,
            // As the crow flies: the way depends on where the driver turns back.
            metres: middle(from)
                .zip(middle(to))
                .map_or(0.0, |(from, to)| from.distance(to)),
            stop_count: 0,
            takes_over: None,
        });
        if offers.len() == LARGEST_WAGON_OFFERS {
            break;
        }
    }
    offers
}

/// Whether all of the train is on the siding, but for a small margin.
fn stands_on(world: &World, train: &Train, siding: &Siding) -> bool {
    train.vehicles.iter().all(|vehicle| {
        [
            vehicle.front_distance,
            vehicle.front_distance - vehicle.shape.length,
        ]
        .into_iter()
        .all(|distance| {
            let (position, _) = train.body_path().locate(&world.track, distance);
            position.segment == siding.segment
                && position.distance >= siding.start_distance - SIDING_MARGIN
                && position.distance <= siding.end_distance + SIDING_MARGIN
        })
    })
}

/// Whether no train touches the segment of the siding.
fn is_empty(world: &World, siding: &Siding) -> bool {
    world.trains.values().all(|train| {
        let (Some(first), Some(last)) = (train.vehicles.first(), train.vehicles.last()) else {
            return true;
        };
        let rear = last.front_distance - last.shape.length;
        train
            .body_path()
            .segments_between(rear, first.front_distance)
            .all(|(step, _)| step.segment != siding.segment)
    })
}
