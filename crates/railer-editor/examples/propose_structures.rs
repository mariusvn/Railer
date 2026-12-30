//! Finds the bridges and the level crossings that a route does not have yet, from its track, its roads
//! and its ground:
//! `cargo run -p railer-editor --example propose_structures -- <route> [under|over|crossing] [--write]`
//!
//! Prints what it found. With `--write`, adds it to the `scenery.ron` of the route: look at the
//! difference, and delete what should not be there.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, ensure};
use glam::DVec2;
use railer_editor::to_ron;
use railer_scenery::structures::fitting::{Surroundings, propose};
use railer_scenery::terrain::{
    NaturalTile, TILE_SIZE, TerrainFolder, TileCoordinates, surface_height, terrain_directory,
};
use railer_sim::format::read_file;
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::TrackFile;
use railer_sim::track::Track;

fn main() -> anyhow::Result<()> {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let is_writing = arguments.iter().any(|argument| argument == "--write");
    arguments.retain(|argument| argument != "--write");
    let route = arguments.first().context("give the name of a route")?;
    let wanted = arguments.get(1).map_or("", String::as_str);
    let ending = match wanted {
        "under" => "_rail_bridge",
        "over" => "_road_bridge",
        "crossing" => "_level_crossing",
        "" => "",
        other => anyhow::bail!("expected under, over or crossing, got {other}"),
    };
    let directory = Path::new("content/routes").join(route);
    let file: TrackFile = read_file(&directory.join("track.ron"))?;
    let track = Track::new(&file)?;
    let scenery_path = directory.join("scenery.ron");
    let mut scenery: SceneryFile = read_file(&scenery_path)?;
    let folder = TerrainFolder {
        path: terrain_directory(route),
    };
    ensure!(
        folder.path.is_dir(),
        "{} does not exist: the roads and the ground come from it",
        folder.path.display()
    );
    let roads = folder.read_paving()?.all_roads();
    let tiles: RefCell<HashMap<TileCoordinates, Option<NaturalTile>>> = RefCell::default();
    let ground = |place: DVec2| {
        let coordinates = TileCoordinates::containing(place);
        let mut tiles = tiles.borrow_mut();
        let tile = tiles
            .entry(coordinates)
            .or_insert_with(|| folder.read_natural(coordinates).ok())
            .as_ref()?;
        let intervals = tile.intervals;
        let cell = (place - coordinates.corner()) / TILE_SIZE * intervals as f64;
        Some(surface_height(&tile.heights, intervals, cell.x, cell.y))
    };
    let found = propose(&Surroundings {
        file: &file,
        track: &track,
        scenery: &scenery,
        roads: &roads,
        ground: &ground,
    });
    let found: Vec<_> = found
        .into_iter()
        .filter(|object| object.model.ends_with(ending))
        .collect();
    for object in &found {
        println!(
            "{} at {:.0}, {:.0}",
            object.model, object.position[0], object.position[1]
        );
    }
    let count = |ending: &str| {
        let matching = found.iter().filter(|object| object.model.ends_with(ending));
        matching.count()
    };
    println!(
        "{} under the line, {} over it, {} level crossings",
        count("_rail_bridge"),
        count("_road_bridge"),
        count("_level_crossing")
    );
    if is_writing {
        scenery.objects.extend(found.into_iter().map(Arc::new));
        std::fs::write(&scenery_path, to_ron(&scenery)?)?;
    }
    Ok(())
}
