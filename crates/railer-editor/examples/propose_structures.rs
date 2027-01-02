//! Finds the bridges and the level crossings that a route does not have yet, from its track, its roads
//! and its ground:
//! `cargo run -p railer-editor --example propose_structures -- <route> [under|over|crossing] [--write]`
//!
//! Prints what it found. With `--write`, adds it to the scenery of the route: look at the
//! difference, and delete what should not be there.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, ensure};
use railer_editor::survey::Survey;
use railer_editor::{RouteFolders, rewrite};
use railer_scenery::structures::fitting::{Fitter, is_taken, natural_ground};
use railer_scenery::terrain::{TerrainFolder, terrain_directory};
use railer_sim::format::route_files;
use railer_sim::format::scenery::SceneryId;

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
    let pack = RouteFolders::new(route).pack;
    let read = route_files::read_from(&directory, &pack);
    let route_file = route_files::parse_route(&read)?;
    let file = Arc::new(route_files::parse_track(&route_file, &read, None)?);
    let (scenery, _) = route_files::parse_scenery(&route_file, &read, None)?;
    let folder = TerrainFolder {
        path: terrain_directory(route),
    };
    ensure!(
        folder.path.is_dir(),
        "{} does not exist: the roads and the ground come from it",
        folder.path.display()
    );
    let roads = folder.read_paving()?.all_roads();
    let survey = Arc::new(Survey::new(&file)?);
    let fitter = Fitter::new(Arc::clone(&file), survey, &roads, natural_ground(folder));
    let first_id = scenery.ids().map(|id| id.0).max().unwrap_or(0) + 1;
    let missing = fitter
        .propose()
        .into_iter()
        .filter(|fitted| !is_taken(&scenery, fitted.position));
    let found: Vec<_> = (first_id..)
        .zip(missing)
        .map(|(id, fitted)| fitted.object(SceneryId(id)))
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
        rewrite(route, |content| {
            let scenery = Arc::make_mut(&mut content.scenery);
            scenery.objects.extend(found.into_iter().map(Arc::new));
            Ok(())
        })?;
    }
    Ok(())
}
