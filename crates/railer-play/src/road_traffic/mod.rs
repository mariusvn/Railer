//! Cars on the roads near the track: they drive on the right, follow each other, give way at junctions
//! and stop at level crossings.
//!
//! Everything is deterministic: the same seed and the same steps give the same cars. Nothing is drawn
//! here.
//!
//! Others stand on the car parks, see `parked.rs`.
//!
//! Left out: overtaking, several lanes in one direction, traffic lights, roundabouts and road signs,
//! and any reaction to the train away from level crossings. Narrow, one lane and gravel roads carry no
//! traffic.

use glam::DVec2;
use railer_scenery::building_mesh;
use railer_scenery::platform_mesh::TrackChords;
use railer_scenery::terrain::TerrainSource;
use railer_sim::format::track::TrackFile;
use railer_sim::track::Track;

use crate::scenery_objects::LoadedObject;

mod cars;
mod drawn;
mod network;
mod parked;
mod surface;

pub use cars::{
    ACTIVE_RANGE, CAR_STEP_SECONDS, CarKind, CarView, Conditions, RoadPlace, RoadTraffic, Turn,
};
pub use drawn::{CarModel, CarView3d, RoadCars, read_cars};
pub use network::{CrossingPlace, RoadNetwork};
pub use parked::CarParks;
pub use surface::{RoadGround, RoadHeights};
use surface::{crossing_places, roads_clear_of_track};

/// Metres from the track to the roads where cars drive.
const ROAD_REACH: f64 = 350.0;

/// Where cars drive and stand. Slow for a long route.
pub fn survey_roads(
    terrain: &TerrainSource,
    file: &TrackFile,
    track: &Track,
    objects: &[LoadedObject],
) -> (RoadNetwork, CarParks) {
    let crossings = crossing_places(objects);
    let roads = roads_clear_of_track(
        terrain.roads(),
        track,
        &TrackChords::new(track),
        &file.structures,
        &crossings,
        objects,
    );
    let points: Vec<DVec2> = building_mesh::track_points(track)
        .iter()
        .map(|point| DVec2::new(point.x, point.z))
        .collect();
    let all_roads: Vec<_> = terrain.roads().collect();
    (
        RoadNetwork::new(&roads, &crossings, &points, ROAD_REACH),
        CarParks::new(terrain.paved_areas(), &all_roads, &points, ROAD_REACH),
    )
}

/// Share of the traffic of the busiest hour at each hour of the day.
const DENSITY_BY_HOUR: [(f64, f64); 13] = [
    (0.0, 0.08),
    (3.0, 0.03),
    (5.0, 0.12),
    (6.0, 0.35),
    (8.0, 1.0),
    (9.5, 0.6),
    (12.0, 0.7),
    (14.0, 0.55),
    (16.0, 0.75),
    (17.5, 1.0),
    (19.0, 0.7),
    (21.0, 0.35),
    (24.0, 0.08),
];

/// How busy the roads are, from 0 to 1. `clock_seconds` counts from any midnight.
pub fn density_at(clock_seconds: f64) -> f64 {
    let hour = (clock_seconds / 3600.0).rem_euclid(24.0);
    DENSITY_BY_HOUR
        .windows(2)
        .find(|pair| hour <= pair[1].0)
        .map_or(DENSITY_BY_HOUR[0].1, |pair| {
            let [(from, low), (to, high)] = [pair[0], pair[1]];
            low + (high - low) * ((hour - from) / (to - from))
        })
}
