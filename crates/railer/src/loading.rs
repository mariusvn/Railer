//! Prepares a trip a little at a time, one piece per frame, so that the loading screen stays alive.

use std::collections::BTreeSet;
use std::fs;
use std::thread;
use std::time::Duration;

<<<<<<< current
use glam::{DVec2, DVec3};
=======
use glam::DVec3;
>>>>>>> streaming
use railer_sim::format::imported_buildings::{self, BUILDINGS_FILE};
use railer_sim::format::read_file;
use railer_sim::format::route::RouteFile;
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::{PlatformId, TrackFile};
use railer_sim::track::Track;
use railer_sim::trip::Trip;
use railer_sim::world::World;

use crate::catalogue::load_consist;
use crate::editor::{RouteFolders, finish_interrupted_save};
use crate::game::{CurrentTrip, GameState, LoadedRoute};
use crate::platform_mesh::build_platform_meshes;
use crate::renderer::{Renderer, StaticMeshGroup};
use crate::scenery_objects::load_objects;
use crate::simulation::{LoadedVehicle, ensure_content_name, load_track, load_vehicles};
use crate::streaming::{Streaming, Viewer};
use crate::terrain::Terrain;
use crate::track_mesh::build_track_meshes;
use crate::trip_request::{TripRequest, parse_clock_time};
use crate::vegetation::{GrassField, Obstacles, Planter};

/// Metres between two points of the track kept to place the trackside camera.
const TRACK_POINT_SPACING: f64 = 5.0;

const ROUTE_ERROR: &str = "The route could not be loaded";

pub struct Loading {
    pub request: TripRequest,
    pub route_name: String,
    pub train_name: String,
    /// Such as `Vic-Mireval to Sète`.
    pub trip_name: String,
    /// The sources of the route, as their licences require.
    pub credits: String,
    pub track_step: LoadingStep,
    pub train_step: LoadingStep,
    /// Why the trip cannot start. Loading then stops until the player leaves.
    pub error: Option<LoadingError>,
    content: Option<TripContent>,
    /// To know how far the loading is.
    most_missing_tiles: usize,
}

pub struct LoadingStep {
    pub name: &'static str,
    pub unit: &'static str,
    pub loaded_count: usize,
    pub total_count: usize,
    pub state: LoadingStepState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadingStepState {
    Waiting,
    Loading,
    Loaded,
    Failed,
}

pub struct LoadingError {
    pub title: &'static str,
    /// From the file to the faulty field.
    pub causes: Vec<String>,
}

struct TripContent {
    route: RouteFile,
    track_file: TrackFile,
    track: Track,
    scenery: Option<SceneryFile>,
    vehicles: Vec<LoadedVehicle>,
    models: Vec<String>,
    /// Seconds since midnight.
    start_time: f64,
}

impl LoadingStep {
    fn new(name: &'static str, unit: &'static str) -> Self {
        Self {
            name,
            unit,
            loaded_count: 0,
            total_count: 0,
            state: LoadingStepState::Waiting,
        }
    }

    pub fn progress(&self) -> f32 {
        match self.state {
            LoadingStepState::Loaded => 1.0,
            _ if self.total_count == 0 => 0.0,
            _ => self.loaded_count as f32 / self.total_count as f32,
        }
    }
}

impl Loading {
    /// Reads the files of the trip. The slower work is left to `advance`.
    pub fn new(request: TripRequest) -> Self {
        let mut loading = Self {
            route_name: request.route.clone(),
            train_name: request.train.clone(),
            trip_name: String::new(),
            credits: String::new(),
            track_step: LoadingStep::new("Track", "segments"),
            train_step: LoadingStep::new("Train", "models"),
            error: None,
            content: None,
            most_missing_tiles: 1,
            request,
        };
        match loading.read_files() {
            Ok(content) => {
                loading.track_step.state = LoadingStepState::Loading;
                loading.content = Some(content);
            }
            Err(error) => {
                let (step, title) = if loading.track_step.total_count == 0 {
                    (&mut loading.track_step, ROUTE_ERROR)
                } else {
                    (&mut loading.train_step, "The train could not be loaded")
                };
                step.state = LoadingStepState::Failed;
                loading.error = Some(LoadingError::new(title, &error));
            }
        }
        loading
    }

    fn read_files(&mut self) -> anyhow::Result<TripContent> {
        let start_time = parse_clock_time(&self.request.start_time)?;
        ensure_content_name(&self.request.route)?;
        let folders = RouteFolders::new(&self.request.route);
        finish_interrupted_save(&folders)?;
        let directory = &folders.route;
        let route: RouteFile = read_file(&directory.join("route.ron"))?;
        self.route_name.clone_from(&route.name);
        self.credits = route
            .sources
            .iter()
            .map(|source| {
                format!(
                    "{}: {}, {}.",
                    source.name, source.attribution, source.licence
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        let (track_file, track) = load_track(directory)?;
        let scenery_path = directory.join("scenery.ron");
        let mut scenery: Option<SceneryFile> = scenery_path
            .exists()
            .then(|| read_file(&scenery_path))
            .transpose()?;
        if let Some(scenery) = &mut scenery {
            let buildings = fs::read(folders.pack.join(BUILDINGS_FILE)).ok();
            if let Err(error) = imported_buildings::merge(scenery, buildings.as_deref()) {
                log::warn!("{}: {error:#}", directory.display());
            }
        }
        let station_name = |platform: PlatformId| {
            track
                .platform(platform)
                .map_or("?", |platform| platform.station.as_str())
        };
        self.trip_name = format!(
            "{} to {}",
            station_name(self.request.origin),
            station_name(self.request.destination)
        );
        self.track_step.total_count = track_file.segments.len();

        let consist = load_consist(&self.request.train)?;
        self.train_name.clone_from(&consist.name);
        let vehicles = load_vehicles(consist.vehicle_names())?;
        let models: BTreeSet<String> = vehicles
            .iter()
            .map(|vehicle| vehicle.file.shape.model.clone())
            .collect();
        self.train_step.total_count = models.len();
        Ok(TripContent {
            route,
            track_file,
            track,
            scenery,
            vehicles,
            models: models.into_iter().collect(),
            start_time,
        })
    }

    /// Returns true once the train stands at its platform.
    pub fn advance(&mut self, state: &mut GameState, renderer: &mut Renderer) -> bool {
        if self.error.is_some() {
            return false;
        }
        let Some(content) = &self.content else {
            return false;
        };
        if self.track_step.state != LoadingStepState::Loaded {
            let step = &mut self.track_step;
            match load_surroundings(&self.request, content, state, renderer) {
                Ok(0) => {
                    step.loaded_count = step.total_count;
                    step.state = LoadingStepState::Loaded;
                    self.train_step.state = LoadingStepState::Loading;
                }
                Ok(missing_count) => {
                    self.most_missing_tiles = self.most_missing_tiles.max(missing_count);
                    let ready_count = self.most_missing_tiles - missing_count;
                    step.loaded_count = step.total_count * ready_count / self.most_missing_tiles;
                }
                Err(error) => {
                    step.state = LoadingStepState::Failed;
                    self.error = Some(LoadingError::new(ROUTE_ERROR, &error));
                }
            }
            return false;
        }
        if let Some(model) = content.models.get(self.train_step.loaded_count) {
            // A missing model is reported in the log and in the list of trains.
            state.simulation.load_model(model, renderer);
            self.train_step.loaded_count += 1;
            return false;
        }
        self.train_step.state = LoadingStepState::Loaded;
        match self.start_trip(state) {
            Ok(()) => true,
            Err(error) => {
                self.error = Some(LoadingError::new("The trip could not start", &error));
                false
            }
        }
    }

    fn start_trip(&mut self, state: &mut GameState) -> anyhow::Result<()> {
        let Some(content) = self.content.take() else {
            return Ok(());
        };
        let train_length = content
            .vehicles
            .iter()
            .map(|vehicle| vehicle.file.shape.length)
            .sum();
        let trip = Trip::find(&content.track, &self.request.calls(), train_length)?;
        state.simulation.world = World::new(content.track);
        state.simulation.start_trip(trip, &content.vehicles)?;
        state.current_trip = Some(CurrentTrip {
            request: self.request.clone(),
            train_name: self.train_name.clone(),
            start_time: content.start_time,
            route: content.route,
        });
        Ok(())
    }
}

impl LoadingError {
    fn new(title: &'static str, error: &anyhow::Error) -> Self {
        Self {
            title,
            causes: error.chain().map(ToString::to_string).collect(),
        }
    }
}

/// Everything that does not follow the train: the track, its platforms and the models along it.
fn load_route(
    folder: &str,
    content: &TripContent,
    state: &mut GameState,
    renderer: &mut Renderer,
) -> anyhow::Result<()> {
    state.loaded_route = None;
    renderer.clear_all_static_meshes();
    renderer.clear_terrain();
<<<<<<< current
    let ground_track = GroundTrack::new(
        &content.track_file,
        &content.track,
        EarthworkSlopes::default(),
    );
    let mut loader =
        TerrainLoader::new(terrain_directory(folder), ground_track.clone(), DVec2::ZERO)?;
    let mut terrain = Terrain::default();
    let empty_scenery = SceneryFile::empty();
    let scenery = content.scenery.as_ref().unwrap_or(&empty_scenery);
    let planter = Planter::new(
        &scenery.vegetation,
        Obstacles::new(&content.track_file, &content.track, scenery),
    );
    let mut grass_field = GrassField::new(&planter);
    while loader.is_loading() {
        let tiles = loader.take_ready(usize::MAX);
        if tiles.is_empty() {
            thread::sleep(Duration::from_millis(1));
        }
        for tile in tiles {
            for place in &tile.earthworks {
                log::warn!(
                    "segment {} from {:.0} to {:.0} m: the platform is {:+.1} m from the natural ground",
                    place.segment.0,
                    place.start_distance,
                    place.end_distance,
                    place.height
                );
            }
            renderer.upload_terrain_tile(&tile);
            let plants = planter.plant(&tile.displayed);
            renderer.upload_tile_plants(&plants);
            grass_field.insert(plants);
            terrain.insert(tile.displayed);
        }
=======
    for mesh in build_track_meshes(&content.track_file, &content.track) {
        renderer.add_static_mesh(StaticMeshGroup::Track, mesh);
    }
    for mesh in build_platform_meshes(&content.track) {
        renderer.add_static_mesh(StaticMeshGroup::Track, mesh);
    }
    let scenery = content.scenery.as_ref();
    let objects = scenery
        .map(|scenery| load_objects(scenery, renderer))
        .unwrap_or_default();
    state.loaded_route = Some(LoadedRoute {
        folder: folder.to_owned(),
        track_points: track_points(&content.track),
        terrain: Terrain::default(),
        objects: Vec::new(),
        streaming: Some(Streaming::new(
            folder,
            &content.track_file,
            &content.track,
            scenery,
            objects,
            renderer,
        )?),
    });
    Ok(())
}

/// The ground and the buildings around the place where the trip starts. The others load while the
/// train runs. Returns the number of tiles still missing.
fn load_surroundings(
    request: &TripRequest,
    content: &TripContent,
    state: &mut GameState,
    renderer: &mut Renderer,
) -> anyhow::Result<usize> {
    let is_loaded = |route: &LoadedRoute| route.folder == request.route;
    if !state.loaded_route.as_ref().is_some_and(is_loaded) {
        load_route(&request.route, content, state, renderer)?;
    }
    let Some(route) = &mut state.loaded_route else {
        return Ok(0);
    };
    let Some(streaming) = &mut route.streaming else {
        return Ok(0);
    };
    let origin = content.track.platform(request.origin).and_then(|platform| {
        let middle = f64::midpoint(platform.start_distance, platform.end_distance);
        let segment = content.track.segment(platform.segment)?;
        Some(segment.pose_at(middle).position)
    });
    let viewer = Viewer {
        camera: origin.unwrap_or_default(),
        way: None,
    };
    streaming.set_hurried(true);
    let has_ground_changed = streaming.update(&viewer, &mut route.terrain, renderer);
    let missing_count = streaming.missing_count(viewer.camera);
    if missing_count > 0 {
        if !has_ground_changed {
            thread::sleep(Duration::from_millis(1));
        }
        return Ok(missing_count);
>>>>>>> streaming
    }
    streaming.set_hurried(false);
    route.objects = streaming.place_objects(&route.terrain);
    if cfg!(debug_assertions) {
        let faults = route
            .terrain
            .platform_faults(streaming.ground_track(), &content.track);
        for fault in faults {
            log::error!(
                "segment {} at {:.0} m, level {}: the ground is {:.3} m above the ballast foot",
                fault.segment.0,
                fault.distance,
                fault.level,
                fault.rise
            );
        }
    }
<<<<<<< current
    renderer.add_track(build_track_meshes(&content.track_file, &content.track));
    for mesh in build_platform_meshes(&content.track) {
        renderer.add_static_mesh(StaticMeshGroup::Track, mesh);
    }
    let ground_height = |east, north| terrain.ground_height(east, north);
    for mesh in build_building_meshes(&scenery.buildings, &content.track, ground_height) {
        renderer.add_static_mesh(StaticMeshGroup::Buildings, mesh);
    }
    let track_points = track_points(&content.track);
    state.loaded_route = Some(LoadedRoute {
        folder: folder.to_owned(),
        track_points,
        objects: place_objects(scenery, &terrain, renderer),
        terrain,
        grass_field: Some(grass_field),
    });
    Ok(())
=======
    Ok(0)
>>>>>>> streaming
}

/// Along every track, a few metres apart.
pub fn track_points(track: &Track) -> Vec<DVec3> {
    track
        .segments()
        .flat_map(|(_, segment)| {
            let interval_count = (segment.length() / TRACK_POINT_SPACING).ceil() as usize;
            (0..=interval_count).map(move |index| {
                let distance = (index as f64 * TRACK_POINT_SPACING).min(segment.length());
                segment.pose_at(distance).position
            })
        })
        .collect()
}
