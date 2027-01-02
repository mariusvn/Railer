//! A day of the services of a route, without the game.
//!
//! `cargo run --release -p railer-sim --example traffic_day -- <route> <first hour> <hours> [light|heavy] [breakdowns]`

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use railer_sim::day_traffic::{ConsistSize, DayTraffic};
use railer_sim::format::read_file;
use railer_sim::format::route_files::read_track;
use railer_sim::format::services::{ServicesFile, TrafficLevel};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::track::Track;
use railer_sim::train::{Train, TrainId};
use railer_sim::world::{Event, World};

fn content(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let route = arguments.first().map_or("vic_mireval_sete", String::as_str);
    let number = |index: usize, default: f64| {
        arguments
            .get(index)
            .and_then(|text| text.parse::<f64>().ok())
            .unwrap_or(default)
    };
    let (first_hour, hours) = (number(1, 7.0), number(2, 1.0));
    let has = |word: &str| arguments.iter().any(|text| text == word);
    let level = if has("light") {
        TrafficLevel::Light
    } else if has("heavy") {
        TrafficLevel::Heavy
    } else {
        TrafficLevel::Normal
    };

    let track_file = read_track(&content(&format!("routes/{route}"))).unwrap();
    let services: ServicesFile =
        read_file(&content(&format!("routes/{route}/services.ron"))).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let vehicle: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
    let sizes: BTreeMap<String, ConsistSize> = [(
        "z27500_4_cars".to_owned(),
        ConsistSize {
            length: vehicle.shape.length,
            maximum_speed_kilometres_per_hour: 160.0,
        },
    )]
    .into();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    world.start_seconds = first_hour * 3600.0;
    let mut make_train = |_: TrainId, _: &str, path, front_distance, start: &_| {
        Train::new(path, front_distance, &[&vehicle], start)
    };

    let begin = Instant::now();
    let mut day = DayTraffic::new(services, level, sizes, &world.track);
    let ways_seconds = begin.elapsed().as_secs_f64();
    world.start_dispatching();
    let begin = Instant::now();
    day.start(&mut world, &mut make_train);
    println!(
        "{} trains on the line at the start, ways {ways_seconds:.2} s, placed in {:.2} s, {} departures given up",
        world.trains.len(),
        begin.elapsed().as_secs_f64(),
        day.given_up_count()
    );
    let given_up_at_start = day.given_up_count();

    let mut late: BTreeMap<TrainId, (usize, f64)> = BTreeMap::new();
    let (mut arrival_count, mut late_seconds, mut worst_late) = (0u32, 0.0, 0.0f64);
    let (mut signal_count, mut most_trains, mut slowest_step) = (0, 0, 0.0f64);
    let mut broken_down: Option<(TrainId, f64)> = None;
    let begin = Instant::now();
    while world.elapsed_seconds() < hours * 3600.0 {
        let now = world.elapsed_seconds();
        if has("breakdowns") && broken_down.is_none_or(|(_, end)| now > end + 900.0) {
            let count = world.trains.len().max(1);
            let index = (now as usize * 7919) % count;
            broken_down = world.trains.keys().nth(index).map(|&id| (id, now + 600.0));
        }
        for _ in 0..100 {
            if let Some((id, end)) = broken_down
                && now < end
                && let Some(train) = world.trains.get_mut(&id)
            {
                for vehicle in &mut train.vehicles {
                    vehicle.speed = 0.0;
                }
            }
            let step = Instant::now();
            world.step();
            day.step(&mut world, &mut make_train);
            slowest_step = slowest_step.max(step.elapsed().as_secs_f64() * 1e3);
            for event in &world.events {
                if let Event::SignalPassed { aspect, .. } = *event
                    && world.signalling.aspect_at(aspect).stop.is_some()
                {
                    signal_count += 1;
                }
            }
        }
        most_trains = most_trains.max(world.trains.len());
        // Late at each stop, against the timetable.
        for (&id, timetable) in &world.traffic.timetables {
            let Some(trip) = world.trips.get(&id) else {
                continue;
            };
            let front = world.trains[&id].front_distance();
            let first = trip.stops.len() - timetable.len();
            let reached = trip.stops[first..]
                .iter()
                .filter(|stop| stop.end_distance < front + 6.0)
                .count();
            let known = late.entry(id).or_insert((0, 0.0));
            if reached < known.0 {
                known.0 = 0;
            }
            if reached > known.0 {
                let delay = world.clock_seconds() - timetable[reached - 1].arrival_seconds;
                *known = (reached, delay);
                arrival_count += 1;
                late_seconds += delay;
                worst_late = worst_late.max(delay);
            }
        }
    }
    println!(
        "{route} from {first_hour} h for {hours} h: {arrival_count} stops made, late {:.0} s on average and {worst_late:.0} s at worst, \
         {} departures given up, {most_trains} trains at most, {} removed, {signal_count} closed signals passed, \
         step {:.0} us on average and {slowest_step:.1} ms at worst",
        late_seconds / f64::from(arrival_count.max(1)),
        day.given_up_count() - given_up_at_start,
        world.traffic.removed_trains.len(),
        begin.elapsed().as_secs_f64() / (hours * 360_000.0) * 1e6,
    );
    for problem in &day.problems {
        println!("    {problem}");
    }
    for removed in &world.traffic.removed_trains {
        println!(
            "    removed at {:.0} s: {}",
            removed.clock_seconds, removed.report
        );
    }
    for (id, train) in &day.trains {
        if let Some(wait) = world.train_wait(*id)
            && world.trips.contains_key(id)
        {
            println!(
                "    {} now waits for {}",
                train.name,
                day.trains
                    .get(&wait.waits_for)
                    .map_or("an unknown train", |other| other.name.as_str())
            );
        }
    }
}
