//! Who waits for whom in a saved world, now and later, without the game.
//!
//! `cargo run --release -p railer-play --example inspect_save -- <world.save> [minutes to run] [minutes between looks] [minute] [station]`
//!
//! With the last two, a driver takes the player's train to this station from this minute on, or goes
//! on with its present trip when the station is `-`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use railer_play::saves::{load_saved_vehicles, read_save};
use railer_play::simulation::{Simulation, load_track, maximum_speed};
use railer_play::trip_request::format_clock_time;
use railer_sim::ai_driver::AiDriver;
use railer_sim::day_traffic::{ConsistSize, DayTraffic};
use railer_sim::format::read_file;
use railer_sim::track::Track;

fn look(simulation: &Simulation) {
    let world = &simulation.world;
    println!("== {}", format_clock_time(world.clock_seconds()));
    for mission in simulation.missions.accepted() {
        println!("   mission: {} {:?}", mission.title, mission.kind);
    }
    for contract in &simulation.contracts.accepted {
        println!("   contract: {} {:?}", contract.title, contract.kind);
    }
    for (&id, train) in &world.trains {
        if !train.has_driver() && simulation.player_train_id() != Some(id) {
            continue;
        }
        let name = simulation
            .day_traffic()
            .and_then(|day| day.trains.get(&id))
            .map_or("(player)", |service| service.name.as_str());
        let (place, _) = train
            .travel_path()
            .locate(&world.track, train.front_distance());
        let arrivals = world.traffic.expected_arrivals.get(&id);
        println!(
            "{:>4} {name:<34} {:>4.0} km/h seg {:>5} {:>6.0} m | {} | {:?} | arrives {:?}",
            id.0,
            train.speed() * 3.6,
            place.segment.0,
            place.distance,
            world.describe_wait(id),
            world.ai_drivers.get(&id).map(|driver| driver.state()),
            arrivals
                .and_then(|times| times.last())
                .map(|&seconds| if seconds.is_finite() {
                    format_clock_time(seconds)
                } else {
                    "never".to_owned()
                }),
        );
    }
}

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let file = arguments.first().context("the path of a save is needed")?;
    let number = |index: usize, default: f64| {
        let text = arguments.get(index);
        text.and_then(|text| text.parse().ok()).unwrap_or(default)
    };
    let (minutes, step) = (number(1, 0.0), number(2, 1.0));
    let (header, mut saved) = read_save(Path::new(file))?;
    let route = Path::new("content/routes").join(&header.route);
    let (_, track) = load_track(&route)?;
    let track = Arc::new(track);
    let mut trains = BTreeMap::new();
    for (&id, vehicles) in &saved.simulation.fleet.trains {
        trains.insert(id, load_saved_vehicles(vehicles)?);
    }
    let mut consists = BTreeMap::new();
    for (name, vehicles) in &saved.simulation.fleet.consists {
        consists.insert(name.clone(), load_saved_vehicles(vehicles)?);
    }
    let sizes = consists
        .iter()
        .map(|(name, vehicles)| {
            let length = vehicles.iter().map(|vehicle| vehicle.file.shape.length);
            let size = ConsistSize {
                length: length.sum(),
                maximum_speed_kilometres_per_hour: maximum_speed(vehicles).unwrap_or(100.0),
            };
            (name.clone(), size)
        })
        .collect();
    let day = saved.simulation.day.take();
    let day = day.map(|day| DayTraffic::from_saved(day, sizes, &track));
    let yard = read_file(&route.join("yard.ron")).ok();
    let mut simulation = Simulation::new(Track::clone(&track));
    let services = read_file(&route.join("services.ron")).ok();
    simulation.resume(
        saved.simulation,
        [Arc::clone(&track), track],
        day,
        yard,
        services,
        &trains,
        consists,
    )?;
    println!("saved near {}", header.place);
    look(&simulation);
    let start = simulation.world.clock_seconds();
    let mut elapsed = step;
    let mut trip = arguments.get(4).map(|station| (number(3, 0.0), station));
    while elapsed <= minutes {
        if let Some((minute, station)) = trip
            && elapsed > minute
        {
            trip = None;
            let platforms: Vec<_> = simulation
                .world
                .track
                .platforms()
                .iter()
                .filter(|platform| platform.station == *station)
                .map(|platform| platform.id)
                .collect();
            let player = simulation
                .player_train_id()
                .context("nobody drives a train")?;
            let start = if station == "-" {
                Ok(())
            } else {
                let plan = simulation.plan_next_trip(&platforms, &[]);
                plan.and_then(|plan| simulation.start_next_trip(plan))
            };
            match start {
                Ok(()) => {
                    let speed = simulation.maximum_speed_kilometres_per_hour;
                    let driver = AiDriver::new(speed.unwrap_or(100.0));
                    simulation.world.ai_drivers.insert(player, driver);
                }
                Err(error) => println!("the player does not leave: {error:#}"),
            }
        }
        simulation.run_until(start + elapsed * 60.0, Duration::MAX);
        look(&simulation);
        elapsed += step;
    }
    Ok(())
}
