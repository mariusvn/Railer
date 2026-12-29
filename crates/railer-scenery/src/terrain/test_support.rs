//! For the tests of this crate and of those that use it.

use std::path::Path;

use railer_sim::format::read_file;
use railer_sim::format::track::TrackFile;

use super::natural::NaturalTile;
use super::*;

pub fn test_route() -> (TrackFile, Track, GroundTrack) {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/routes/test_route/track.ron");
    let file: TrackFile = read_file(&path).unwrap();
    let track = Track::new(&file).unwrap();
    let ground_track = GroundTrack::new(&file, &track, EarthworkSlopes::default());
    (file, track, ground_track)
}

/// Hills up to 20 m above and below the track, with small bumps.
pub fn synthetic_height(position: DVec2) -> f64 {
    let DVec2 { x, y } = position;
    6.0 * (x / 90.0 + 1.0).sin() * (y / 130.0).cos()
        + 14.0 * (x / 310.0 + y / 420.0).sin()
        + 0.4 * (x / 7.0).sin() * (y / 9.0).sin()
        + 3.0
}

pub fn natural_tile(coordinates: TileCoordinates, intervals: usize) -> NaturalTile {
    let spacing = TILE_SIZE / intervals as f64;
    let heights = (0..=intervals)
        .flat_map(|row| (0..=intervals).map(move |column| (row, column)))
        .map(|(row, column)| {
            let offset = DVec2::new(column as f64, row as f64) * spacing;
            let height = synthetic_height(coordinates.corner() + offset);
            ((height * 64.0).round() / 64.0) as f32
        })
        .collect();
    NaturalTile {
        intervals,
        heights,
        water: None,
    }
}

pub fn displayed_tile(coordinates: TileCoordinates, ground_track: &GroundTrack) -> DisplayedTile {
    DisplayedTile::new(
        coordinates,
        &natural_tile(coordinates, FINEST_INTERVALS),
        None,
        &ground_track.runs_near(coordinates),
        ground_track.slopes,
        &TerrainLayers::default(),
        [None; 4],
    )
}
