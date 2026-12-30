//! Trains that share a line by its services, without one that blocks another.

use std::path::Path as FilePath;

use railer_sim::day_traffic::{ConsistSize, DayTraffic};
use railer_sim::format::read_file;
use railer_sim::format::services::{ServicesFile, TrafficLevel};
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::track::Track;
use railer_sim::train::{Train, TrainId};
use railer_sim::world::{Event, World};

#[test]
fn trains_of_the_services_run_without_blocking_one_another() {
    let content = |path: &str| {
        FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../content")
            .join(path)
    };
    let track_file = read_file(&content("routes/vic_mireval_sete/track.ron")).unwrap();
    let services: ServicesFile =
        read_file(&content("routes/vic_mireval_sete/services.ron")).unwrap();
    let rules = read_file(&content("signalling/france.ron")).unwrap();
    let vehicle: VehicleFile = read_file(&content("vehicles/z27500/vehicle.ron")).unwrap();
    let size = ConsistSize {
        length: vehicle.shape.length,
        maximum_speed_kilometres_per_hour: 160.0,
    };
    let sizes = [("z27500_4_cars".to_owned(), size)].into();
    let mut world = World::with_signalling(Track::new(&track_file).unwrap(), rules);
    world.start_seconds = 7.6 * 3600.0;
    let mut make_train = |_: TrainId, _: &str, path, front_distance, start: &_| {
        Train::new(path, front_distance, &[&vehicle], start)
    };
    let mut day = DayTraffic::new(services, TrafficLevel::Heavy, sizes, &world.track);
    world.start_dispatching();
    day.start(&mut world, &mut make_train);

    let mut arrivals = 0;
    let mut most_trains = 0;
    let mut finished = std::collections::BTreeSet::new();
    while world.elapsed_seconds() < 2400.0 {
        world.step();
        day.step(&mut world, &mut make_train);
        most_trains = most_trains.max(world.trains.len());
        for event in &world.events {
            if let Event::SignalPassed { signal, aspect, .. } = *event {
                let aspect = world.signalling.aspect_at(aspect);
                assert!(aspect.stop.is_none(), "{signal:?} shows {}", aspect.name);
            }
        }
        for (&id, driver) in &world.ai_drivers {
            if !driver.has_finished() {
                finished.remove(&id);
            } else if finished.insert(id) {
                arrivals += 1;
            }
        }
    }
    let removed = &world.traffic.removed_trains;
    assert!(removed.is_empty(), "{}", removed[0].report);
    assert!(
        most_trains >= 3 && arrivals >= 4,
        "{most_trains} trains, {arrivals} arrivals"
    );
}
