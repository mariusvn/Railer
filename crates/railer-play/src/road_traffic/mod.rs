//! Cars on the roads near the track: they drive on the right, follow each other, give way at junctions
//! and stop at level crossings.
//!
//! Everything is deterministic: the same seed and the same steps give the same cars. Nothing is drawn
//! here.
//!
//! Others stand on the car parks, see `parked.rs`.
//!
//! Narrow streets have one way, chosen here: the data does not tell it.
//!
//! Left out: overtaking, several lanes in one direction, traffic lights, roundabouts and road signs,
//! and any reaction to the train away from level crossings. Gravel roads and paths carry no traffic.

use glam::{DVec2, DVec3, dvec2};
use railer_scenery::building_mesh;
use railer_scenery::platform_mesh::{TrackChords, extent_with_ramps, section_at};
use railer_scenery::terrain::TerrainSource;
use railer_sim::format::track::{Platform, TrackFile};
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
use parked::Railway;
pub use surface::{RoadGround, RoadHeights};
use surface::{crossing_places, roads_clear_of_track};

/// Metres between two corners of the outline of a platform, and around it.
const PLATFORM_STEP: f64 = 8.0;
const PLATFORM_MARGIN: f64 = 0.8;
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
    let chords = TrackChords::new(track);
    let platforms = platform_outlines(track, &chords);
    let roads = roads_clear_of_track(
        terrain.roads(),
        (track, &platforms),
        &chords,
        &file.structures,
        &crossings,
        objects,
    );
    let points: Vec<DVec2> = building_mesh::track_points(track)
        .iter()
        .map(|point| DVec2::new(point.x, point.z))
        .collect();
    let all_roads: Vec<_> = terrain.roads().collect();
    let railway = Railway {
        is_track_near: &|place, reach| {
            let place = DVec3::new(place.x, 0.0, place.y);
            let beside = chords.tracks_beside(track, place, reach);
            beside.iter().any(|beside| beside.offset.abs() < reach)
        },
        platforms: &platforms,
    };
    let areas = terrain.paved_areas();
    (
        RoadNetwork::new(&roads, &crossings, &points, ROAD_REACH),
        CarParks::new(areas, &all_roads, &railway, &points, ROAD_REACH),
    )
}

/// x and z in the world, with a little room around.
fn platform_outlines(track: &Track, chords: &TrackChords) -> Vec<Vec<DVec2>> {
    let outline = |platform: &Platform| {
        let segment = track.segment(platform.segment)?;
        let [start, end] = extent_with_ramps(platform, segment);
        let count = ((end - start) / PLATFORM_STEP).ceil().max(1.0) as usize;
        let sides = (0..=count).map(|step| {
            let distance = start + (end - start) * step as f64 / count as f64;
            let section = section_at(track, chords, platform, segment, distance);
            [-PLATFORM_MARGIN, section.width + PLATFORM_MARGIN].map(|across| {
                let place = section.edge + section.outward * across;
                dvec2(place.x, place.z)
            })
        });
        let (front, back): (Vec<DVec2>, Vec<DVec2>) =
            sides.map(|[front, back]| (front, back)).unzip();
        Some(front.into_iter().chain(back.into_iter().rev()).collect())
    };
    track.platforms().iter().filter_map(outline).collect()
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
