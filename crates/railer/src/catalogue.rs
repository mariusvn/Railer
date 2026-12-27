//! The routes and trains found in `content`, for the launcher.

use std::fs;
use std::path::Path;

use anyhow::Context;
use railer_sim::equipment::EquipmentSettings;
use railer_sim::format::consist::ConsistFile;
use railer_sim::format::read_file;
use railer_sim::format::route::RouteFile;
use railer_sim::format::track::PlatformId;
use railer_sim::track::Track;
use railer_sim::trip::{PlatformCall, Trip};

use crate::simulation::{
    ensure_content_name, load_track, load_vehicles, maximum_speed, model_path,
};

pub struct Catalogue {
    pub routes: Vec<RouteEntry>,
    pub trains: Vec<TrainEntry>,
}

pub struct RouteEntry {
    /// Folder of `content/routes`.
    pub folder: String,
    /// That of the folder when the route cannot be read.
    pub name: String,
    /// Or why it cannot be read.
    pub content: Result<RouteContent, String>,
}

pub struct RouteContent {
    pub track: Track,
    /// Between its first and its last platform.
    pub length: f64,
}

pub struct TrainEntry {
    /// File of `content/consists`, without its extension.
    pub file_name: String,
    pub name: String,
    pub content: Result<TrainContent, String>,
}

pub struct TrainContent {
    pub length: f64,
    pub maximum_speed_kilometres_per_hour: Option<f64>,
    /// At least one of its vehicles cannot be drawn.
    pub is_model_missing: bool,
    pub is_powered: bool,
}

impl Catalogue {
    pub fn load() -> Self {
        let routes = content_names("content/routes")
            .into_iter()
            .map(|folder| match load_route(&folder) {
                Ok((name, content)) => RouteEntry {
                    folder,
                    name,
                    content: Ok(content),
                },
                Err(error) => RouteEntry {
                    name: folder.clone(),
                    folder,
                    content: Err(format!("{error:#}")),
                },
            })
            .collect();
        let trains = content_names("content/consists")
            .into_iter()
            .map(|file_name| match load_train(&file_name) {
                Ok((name, content)) => TrainEntry {
                    file_name,
                    name,
                    content: Ok(content),
                },
                Err(error) => TrainEntry {
                    name: file_name.clone(),
                    file_name,
                    content: Err(format!("{error:#}")),
                },
            })
            .collect();
        Self { routes, trains }
    }
}

/// Names of the files and folders of a folder, without their extension, in alphabetical order.
fn content_names(directory: &str) -> Vec<String> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            log::error!("cannot read {directory}: {error}");
            return Vec::new();
        }
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            Some(path.file_stem()?.to_str()?.to_owned())
        })
        .filter(|name| ensure_content_name(name).is_ok())
        .collect();
    names.sort();
    names
}

// shortcut: whole tracks are read to list the routes, until a real line makes it slow.
fn load_route(folder: &str) -> anyhow::Result<(String, RouteContent)> {
    let directory = Path::new("content/routes").join(folder);
    let route: RouteFile = read_file(&directory.join("route.ron"))?;
    let (_, track) = load_track(&directory)?;
    let ends = track.platforms().first().zip(track.platforms().last());
    let (first, last) = ends.context("this route has no platform")?;
    let trip = find_trip(&track, &[first.id, last.id], 0.0)?;
    let length = trip.stops[1].end_distance - trip.stops[0].end_distance;
    Ok((route.name, RouteContent { track, length }))
}

fn load_train(file_name: &str) -> anyhow::Result<(String, TrainContent)> {
    let consist = load_consist(file_name)?;
    let vehicles = load_vehicles(consist.vehicle_names())?;
    let content = TrainContent {
        length: vehicles
            .iter()
            .map(|vehicle| vehicle.file.shape.length)
            .sum(),
        maximum_speed_kilometres_per_hour: maximum_speed(&vehicles),
        is_model_missing: vehicles
            .iter()
            .any(|vehicle| !model_path(&vehicle.file.shape.model).exists()),
        is_powered: vehicles
            .iter()
            .flat_map(|vehicle| &vehicle.file.equipment)
            .any(|equipment| matches!(equipment, EquipmentSettings::ElectricTraction(_))),
    };
    Ok((consist.name, content))
}

pub fn load_consist(file_name: &str) -> anyhow::Result<ConsistFile> {
    ensure_content_name(file_name).context("train")?;
    read_file(
        &Path::new("content/consists")
            .join(file_name)
            .with_extension("ron"),
    )
}

/// With a stop at every platform.
pub fn find_trip(
    track: &Track,
    platforms: &[PlatformId],
    train_length: f64,
) -> anyhow::Result<Trip> {
    let calls: Vec<PlatformCall> = platforms
        .iter()
        .map(|&platform| PlatformCall {
            platform,
            is_stop: true,
        })
        .collect();
    Trip::find(track, &calls, train_length)
}
