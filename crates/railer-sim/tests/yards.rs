//! The sidings of the routes: a train with wagons can go from any of them to any other one.

use std::path::{Path as FilePath, PathBuf};

use railer_sim::format::read_file;
use railer_sim::format::route_files::read_track;
use railer_sim::format::track::TrackFile;
use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::YardFile;
use railer_sim::track::Track;
use railer_sim::yard_ways::sidings_out_of_reach;

fn content(path: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(path)
}

fn vehicle(name: &str) -> VehicleFile {
    read_file(&content(&format!("vehicles/{name}/vehicle.ron"))).unwrap()
}

fn read_route(route: &str) -> (TrackFile, YardFile) {
    let track: TrackFile = read_track(&content(&format!("routes/{route}"))).unwrap();
    let yard: YardFile = read_file(&content(&format!("routes/{route}/yard.ron"))).unwrap();
    yard.validate_on(&Track::new(&track).unwrap()).unwrap();
    (track, yard)
}

#[test]
fn every_siding_leads_to_every_other_one() {
    let (locomotive, wagon) = (vehicle("bb26000"), vehicle("eaos_wagon"));
    let vehicles = [&locomotive, &wagon, &wagon, &wagon, &wagon];
    for route in ["test_yard", "avignon_narbonne"] {
        let (track, yard) = read_route(route);
        let missing = sidings_out_of_reach(Track::new(&track).unwrap(), &yard, &vehicles).unwrap();
        assert!(missing.is_empty(), "{route}: {missing:?}");
    }
}

/// With a train too long for the places where it would turn back, some sidings are out of reach.
#[test]
fn a_long_train_does_not_go_everywhere() {
    let (locomotive, wagon) = (vehicle("bb26000"), vehicle("eaos_wagon"));
    let mut vehicles = vec![&locomotive];
    vehicles.extend([&wagon; 12]);
    let (track, yard) = read_route("test_yard");
    let missing = sidings_out_of_reach(Track::new(&track).unwrap(), &yard, &vehicles).unwrap();
    assert!(!missing.is_empty());
}
