//! The routes and trains found in `content` and in the train folders, for the launcher.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use anyhow::Context;
use railer_sim::format::consist::ConsistFile;
use railer_sim::format::read_file;
use railer_sim::format::route::RouteFile;
use railer_sim::format::track::PlatformId;
use railer_sim::format::train::TrainFile;
use railer_sim::track::Track;
use railer_sim::train::{DrivenBy, Start, StartState};
use railer_sim::trip::{PlatformCall, Trip};
use railer_train::Handling;

use crate::simulation::{
    LoadedVehicle, ensure_content_name, load_track, load_vehicles, maximum_speed,
};
use crate::train_modules;

/// Beside `content`: one folder per train of the player or of another author.
pub const TRAINS_FOLDER: &str = "trains";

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
    /// File of `content/consists` without its extension, or `<train folder>/<index of the consist>`.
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
            .map(|file_name| train_entry(file_name.clone(), file_name))
            .chain(train_folders().into_iter().flat_map(train_folder_entries))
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

/// Names of the train folders, whether they can be read or not. None without `trains`.
fn train_folders() -> Vec<String> {
    let Ok(entries) = fs::read_dir(TRAINS_FOLDER) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            entry
                .path()
                .is_dir()
                .then(|| entry.file_name().to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    names
}

/// One per consist, or a single one that says why the folder cannot be read.
fn train_folder_entries(folder: String) -> Vec<TrainEntry> {
    match read_train_file(&folder) {
        Ok(train) => train
            .consists
            .iter()
            .enumerate()
            .map(|(index, consist)| train_entry(format!("{folder}/{index}"), consist.name.clone()))
            .collect(),
        Err(error) => vec![TrainEntry {
            name: folder.clone(),
            file_name: folder,
            content: Err(format!("{error:#}")),
        }],
    }
}

/// `name_on_error` is shown when the train cannot be read.
fn train_entry(file_name: String, name_on_error: String) -> TrainEntry {
    match load_train(&file_name) {
        Ok((name, content)) => TrainEntry {
            file_name,
            name,
            content: Ok(content),
        },
        Err(error) => TrainEntry {
            file_name,
            name: name_on_error,
            content: Err(format!("{error:#}")),
        },
    }
}

fn load_train(train: &str) -> anyhow::Result<(String, TrainContent)> {
    let (name, vehicles) = load_consist_vehicles(train)?;
    let content = TrainContent {
        length: vehicles
            .iter()
            .map(|vehicle| vehicle.file.shape.length)
            .sum(),
        maximum_speed_kilometres_per_hour: maximum_speed(&vehicles),
        is_model_missing: vehicles.iter().any(|vehicle| !vehicle.files.model.exists()),
        is_powered: is_powered(&vehicles)?,
    };
    Ok((name, content))
}

/// Creates the simulation of each kind of vehicle, which also finds those that cannot be.
fn is_powered(vehicles: &[LoadedVehicle]) -> anyhow::Result<bool> {
    let start = Start {
        driven_by: DrivenBy::Player,
        state: StartState::Ready,
        speed: 0.0,
        is_service_brake_applied: false,
        is_leading: true,
        handling: Handling::Easy,
    };
    let mut checked_vehicles = BTreeSet::new();
    let mut is_powered = false;
    for vehicle in vehicles {
        if checked_vehicles.insert(&vehicle.folder) {
            let created = train_modules::create(vehicle, &start)
                .with_context(|| format!("vehicle {}", vehicle.file.name))?;
            is_powered |= created.declaration.is_powered;
        }
    }
    Ok(is_powered)
}

fn read_train_file(folder: &str) -> anyhow::Result<TrainFile> {
    ensure_content_name(folder).context("train")?;
    read_file(&Path::new(TRAINS_FOLDER).join(folder).join("train.ron"))
}

/// The shown name and the vehicles of a train, as `TripRequest::train` names it.
pub fn load_consist_vehicles(train: &str) -> anyhow::Result<(String, Vec<LoadedVehicle>)> {
    let Some((folder, index)) = train.split_once('/') else {
        ensure_content_name(train).context("train")?;
        let path = Path::new("content/consists")
            .join(train)
            .with_extension("ron");
        let consist: ConsistFile = read_file(&path)?;
        let vehicles = load_vehicles(consist.vehicle_names(), None)?;
        return Ok((consist.name, vehicles));
    };
    let train_file = read_train_file(folder)?;
    let consist = index
        .parse::<usize>()
        .ok()
        .and_then(|index| train_file.consists.get(index))
        .with_context(|| format!("train {folder} has no consist {index:?}"))?;
    let vehicles = load_vehicles(consist.vehicle_names(), Some((folder, &train_file)))?;
    Ok((consist.name.clone(), vehicles))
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
