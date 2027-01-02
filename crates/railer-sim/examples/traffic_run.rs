//! Hours of random traffic on a real line, without the game, to look for trains that block one
//! another. Trains go from one large station to another, half of them with every stop.
//!
//! `cargo run --release -p railer-sim --example traffic_run -- <trains> <hours> <seed> [breakdowns] [bad_player]`

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Instant;

use railer_sim::ai_driver::{AiDriver, DriverState};
use railer_sim::format::read_file;
use railer_sim::format::route_files::read_track;
use railer_sim::format::track::PlatformId;
use railer_sim::format::vehicle::{VehicleEnd, VehicleFile};
use railer_sim::track::Track;
use railer_sim::train::{DrivenBy, Handling, StartState, Train, TrainId, TrainStart};
use railer_sim::trip::{PlatformCall, Trip};
use railer_sim::world::World;

const LARGE_STATIONS: [&str; 8] = [
    "Avignon-Centre",
    "Nîmes",
    "Montpellier Saint-Roch",
    "Sète",
    "Béziers",
    "Narbonne",
    "Perpignan",
    "Port-Bou",
];
const MAXIMUM_SPEED: f64 = 160.0;
const PLAYER: TrainId = TrainId(1);
/// Still for longer than this with a trip, a train is worth a line in the report.
const LONG_WAIT_SECONDS: f64 = 1800.0;

struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % end
    }
}

fn content(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn platforms_of(world: &World, station: &str) -> Vec<PlatformId> {
    let platforms = world.track.platforms().iter();
    platforms
        .filter(|platform| platform.station == station)
        .map(|platform| platform.id)
        .collect()
}

fn set_speed(train: &mut Train, speed: f64) {
    let body_speed = match train.leading_end() {
        VehicleEnd::Front => speed,
        VehicleEnd::Rear => -speed,
    };
    for vehicle in &mut train.vehicles {
        vehicle.speed = body_speed;
    }
}

/// Standing at platforms drawn at random, without a trip.
fn world_with_trains(train_count: usize, random: &mut Random) -> World {
    let track_file = read_track(&content("routes/avignon_narbonne")).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let vehicle: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    let mut places: Vec<PlatformId> = LARGE_STATIONS
        .iter()
        .flat_map(|station| platforms_of(&world, station))
        .collect();
    for index in (1..places.len()).rev() {
        places.swap(index, random.below(index + 1));
    }
    let start = TrainStart {
        driven_by: DrivenBy::Ai,
        state: StartState::Ready,
        handling: Handling::Easy,
        speed: 0.0,
        is_service_brake_applied: true,
    };
    for place in places {
        if world.trains.len() == train_count {
            break;
        }
        // Any trip will do, to have a path to stand on.
        let trip = LARGE_STATIONS
            .iter()
            .flat_map(|station| platforms_of(&world, station))
            .filter(|&other| other != place)
            .find_map(|other| {
                let calls = [place, other].map(|platform| PlatformCall {
                    platform,
                    is_stop: true,
                });
                Trip::find(&world.track, &calls, vehicle.shape.length).ok()
            });
        let Some(trip) = trip else { continue };
        let front_distance = trip.start_distance().unwrap();
        let train = Train::new(trip.path.clone(), front_distance, &[&vehicle], &start).unwrap();
        let id = TrainId(world.trains.len() as u32 + 1);
        world.trains.insert(id, train);
        world.trips.insert(id, trip);
        world.cancel_trip(id);
        world.ai_drivers.insert(id, AiDriver::new(MAXIMUM_SPEED));
    }
    world.step();
    world.start_dispatching();
    world.step();
    world
}

/// Asks for a trip to a large station drawn at random. Whether it is on the line.
fn send(world: &mut World, id: TrainId, random: &mut Random) -> bool {
    let target = LARGE_STATIONS[random.below(LARGE_STATIONS.len())];
    let platforms = platforms_of(world, target);
    let is_stopping = random.below(2) == 0;
    let between: Vec<String> = if is_stopping {
        let stations = world.stations_along_line(id);
        let Some(distance) = stations
            .iter()
            .find(|station| station.station == target)
            .map(|station| station.distance)
        else {
            return false;
        };
        stations
            .into_iter()
            .filter(|station| {
                station.distance * distance > 0.0 && station.distance.abs() < distance.abs()
            })
            .map(|station| station.station)
            .collect()
    } else {
        Vec::new()
    };
    let start_seconds = world.clock_seconds();
    world
        .request_next_trip(id, platforms, between, MAXIMUM_SPEED, start_seconds)
        .is_ok()
}

/// What the bad player is doing, until the second given.
enum Whim {
    Drives,
    Sleeps,
    RunsAhead,
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let number = |index: usize, default: f64| {
        arguments
            .get(index)
            .and_then(|text| text.parse::<f64>().ok())
            .unwrap_or(default)
    };
    let (train_count, hours) = (number(0, 10.0) as usize, number(1, 1.0));
    let seed = number(2, 1.0) as u64;
    let has_breakdowns = arguments.iter().any(|text| text == "breakdowns");
    let has_bad_player = arguments.iter().any(|text| text == "bad_player");

    let mut random = Random(seed);
    let mut world = world_with_trains(train_count, &mut random);
    if has_bad_player {
        world.traffic.kept_trains.insert(PLAYER);
    }
    let placed_count = world.trains.len();
    let mut next_departure: BTreeMap<TrainId, f64> =
        world.trains.keys().map(|&id| (id, 0.0)).collect();
    let mut moved_at: BTreeMap<TrainId, (f64, f64)> = BTreeMap::new();
    let mut broken_down: Option<(TrainId, f64)> = None;
    let mut next_breakdown = 600.0;
    let (mut whim, mut whim_end) = (Whim::Drives, 900.0);
    let (mut arrival_count, mut failed_count, mut signal_count) = (0, 0, 0);
    let (mut longest_wait, mut late_seconds, mut worst_late) = (0.0f64, 0.0, 0.0f64);
    let mut planned_arrival: BTreeMap<TrainId, f64> = BTreeMap::new();
    let mut requested: BTreeSet<TrainId> = BTreeSet::new();
    let mut slowest_step = 0.0f64;
    let started_at = Instant::now();

    while world.elapsed_seconds() < hours * 3600.0 {
        let now = world.elapsed_seconds();
        if has_breakdowns && now > next_breakdown {
            let ids: Vec<TrainId> = world.trains.keys().copied().collect();
            broken_down = Some((ids[random.below(ids.len())], now + 900.0));
            next_breakdown = now + 1200.0;
        }
        if has_bad_player && now > whim_end {
            (whim, whim_end) = match random.below(4) {
                0 => (Whim::Sleeps, now + 900.0),
                1 => (Whim::RunsAhead, now + 40.0),
                2 => {
                    world.cancel_trip(PLAYER);
                    next_departure.insert(PLAYER, now + 300.0);
                    (Whim::Drives, now + 600.0)
                }
                _ => (Whim::Drives, now + 900.0),
            };
        }
        let ids: Vec<TrainId> = world.trains.keys().copied().collect();
        for id in ids {
            if let Some(answer) = world.traffic.take_answer(id) {
                requested.remove(&id);
                if answer.is_ok() {
                    next_departure.remove(&id);
                    moved_at.insert(id, (f64::NEG_INFINITY, now));
                    let timetable = &world.traffic.timetables[&id];
                    planned_arrival.insert(
                        id,
                        timetable.last().map_or(now, |stop| stop.arrival_seconds),
                    );
                } else {
                    failed_count += 1;
                    next_departure.insert(id, now + 30.0);
                }
            } else if let Some(&departure) = next_departure.get(&id) {
                if now < departure
                    || requested.contains(&id)
                    || world.trains[&id].speed().abs() > 0.001
                {
                    continue;
                }
                if send(&mut world, id, &mut random) {
                    requested.insert(id);
                }
            } else if world.ai_drivers[&id].has_finished() {
                arrival_count += 1;
                let late = now - planned_arrival[&id];
                late_seconds += late;
                worst_late = worst_late.max(late);
                next_departure.insert(id, now + 60.0);
            }
        }
        for _ in 0..10 {
            if let Some((id, end)) = broken_down
                && now < end
                && let Some(train) = world.trains.get_mut(&id)
            {
                set_speed(train, 0.0);
            }
            if has_bad_player && let Some(train) = world.trains.get_mut(&PLAYER) {
                match whim {
                    Whim::Sleeps => set_speed(train, 0.0),
                    Whim::RunsAhead if world.trips.contains_key(&PLAYER) => set_speed(train, 10.0),
                    Whim::Drives | Whim::RunsAhead => {}
                }
            }
            let begin = Instant::now();
            world.step();
            slowest_step = slowest_step.max(begin.elapsed().as_secs_f64() * 1e3);
            for event in &world.events {
                if let railer_sim::world::Event::SignalPassed { train, aspect, .. } = *event
                    && !(has_bad_player && train == PLAYER)
                    && world.signalling.aspect_at(aspect).stop.is_some()
                {
                    signal_count += 1;
                }
            }
        }
        for (&id, train) in &world.trains {
            if next_departure.contains_key(&id) {
                continue;
            }
            let front_distance = train.front_distance();
            let last = moved_at.entry(id).or_insert((front_distance, now));
            if (front_distance - last.0).abs() > 0.5 {
                *last = (front_distance, now);
            } else if broken_down.is_none_or(|(broken, _)| broken != id) {
                longest_wait = longest_wait.max(now - last.1);
            }
        }
    }

    let now = world.elapsed_seconds();
    let steps = now * 100.0;
    let stuck: Vec<TrainId> = world
        .trains
        .keys()
        .copied()
        .filter(|id| !next_departure.contains_key(id) && now - moved_at[id].1 > LONG_WAIT_SECONDS)
        .collect();
    println!(
        "{placed_count} trains, {hours} h, seed {seed}{}{}: {arrival_count} arrivals, {} stuck, {} removed, {signal_count} closed signals passed, \
         longest wait {:.0} min, late {:.0} s on average and {:.0} s at worst, {failed_count} searches without a way, \
         step {:.0} us on average and {slowest_step:.1} ms at worst",
        if has_breakdowns { ", breakdowns" } else { "" },
        if has_bad_player { ", bad player" } else { "" },
        stuck.len(),
        world.traffic.removed_trains.len(),
        longest_wait / 60.0,
        late_seconds / f64::from(arrival_count.max(1)),
        worst_late,
        started_at.elapsed().as_secs_f64() / steps * 1e6,
    );
    for id in stuck {
        let is_at_stop = world.ai_drivers[&id].state() == DriverState::AtStop;
        let mut report = world.describe_wait(id);
        let mut last = id;
        for _ in 0..4 {
            let Some(wait) = world.train_wait(last) else {
                break;
            };
            last = wait.waits_for;
            let trip = if world.trips.contains_key(&last) {
                "with a trip"
            } else {
                "without a trip"
            };
            report += &format!("; {} ({trip})", world.describe_wait(last));
        }
        let train = &world.trains[&id];
        let next = world
            .signalling
            .next_signal(train.travel_path(), train.front_distance());
        let aspect = next.map(|(signal, distance)| {
            let name = &world.signalling.aspect(signal).name;
            format!("signal {} shows {name} in {distance:.0} m", signal.0)
        });
        println!(
            "    {report}, at a stop: {is_at_stop}, {:?}, {aspect:?}, may depart {}, still for {:.0} min, safety {:?}",
            world.ai_drivers[&id].state(),
            world.signalling.may_depart(id),
            (now - moved_at[&id].1) / 60.0,
            train.safety_stop(),
        );
    }
    for removed in &world.traffic.removed_trains {
        println!(
            "    removed train {} at {:.0} s: {}",
            removed.train.0, removed.clock_seconds, removed.report
        );
    }
}
