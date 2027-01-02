//! Reads and computes everything that a trip needs, away from the thread of the frames: that one only
//! receives the results, a few milliseconds per frame, and the window never stops answering.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use anyhow::{Context, anyhow};
use glam::{DVec2, DVec3};
use railer_editor::{RouteFolders, finish_interrupted_save};
use railer_play::catalogue::load_consist_vehicles;
use railer_play::company::COMPANY_STATION;
use railer_play::passengers::{PlatformGround, survey_platforms};
use railer_play::platform_furniture::{self, PlatformFurniture, place_all_pieces};
use railer_play::saves::{Fingerprints, SavedFleet, load_saved_vehicles};
use railer_play::scenery_objects::{ObjectShapes, load_objects};
use railer_play::signal_scenery::SignalScenery;
use railer_play::simulation::{
    LoadedModel, LoadedVehicle, UNKNOWN_MAXIMUM_SPEED, VehicleFiles, ensure_content_name,
    maximum_speed, read_vehicle_model,
};
use railer_play::streaming::{StreamedRoute, Surroundings, TileUploaders};
use railer_play::train_modules;
use railer_play::trip_request::{TripRequest, parse_clock_time};
use railer_play::yard_signs;
use railer_renderer::scene::ModelId;
use railer_renderer::{ModelData, ModelSink, ModelUploader, Renderer, UploadedModel};
use railer_scenery::mesh::PreparedMesh;
use railer_scenery::platform_mesh::{TrackChords, build_platform};
use railer_scenery::processor_cores::{give_way, map_in_parallel};
use railer_scenery::signal_placement::{SightLine, place_signals};
use railer_scenery::terrain::TerrainLayers;
use railer_scenery::track_mesh::TrackBlocks;
use railer_sim::day_traffic::{ConsistSize, DayTraffic, SavedDay};
use railer_sim::format::read_file;
use railer_sim::format::route::RouteFile;
use railer_sim::format::route_files::{self, Squares};
use railer_sim::format::scenery::{PlacedObject, SceneryFile};
use railer_sim::format::services::{ServicesFile, TrafficLevel};
use railer_sim::format::shop::{ShopFile, ShopItem};
use railer_sim::format::squares::{SquareId, SquareIndexFile};
use railer_sim::format::track::{Platform, PlatformId, TrackFile};
use railer_sim::format::yard::YardFile;
use railer_sim::track::Track;
use railer_sim::train::{DrivenBy, Start, TrainId};

use crate::cab::Cab;
use crate::loading::track_points;

/// Metres around the start within which the models of the objects, such as the stations, must be there.
/// The others arrive behind it.
const START_MODELS_RANGE: f64 = 3000.0;

/// What a trip is made from, once its files are read.
pub struct TripContent {
    pub route: RouteFile,
    pub track_file: Arc<TrackFile>,
    pub track: Arc<Track>,
    /// Everything there is, simplified, when the track is only an area. Otherwise the same.
    pub network: Arc<Track>,
    /// Missing when the whole route was read.
    pub squares: Option<LoadedSquares>,
    /// Without what the terrain layers clear.
    pub scenery: SceneryFile,
    pub train_name: String,
    pub vehicles: Vec<LoadedVehicle>,
    /// The services of the route. Missing when the trip has no other train.
    pub traffic: Option<ServicesFile>,
    /// Missing when the route has no standing train nor siding.
    pub yard: Option<YardFile>,
    /// What a company can buy. Empty in free driving.
    pub shop: Vec<ShopItem>,
    /// The vehicles of each consist that the services, the yard or the shop name.
    pub consists: BTreeMap<String, Vec<LoadedVehicle>>,
    /// The files of one vehicle per model.
    pub models: Vec<VehicleFiles>,
    /// Seconds since midnight.
    pub start_time: f64,
    /// Of each train of a resumed trip.
    pub saved_trains: BTreeMap<TrainId, Vec<LoadedVehicle>>,
    /// Around which the ground is loaded.
    pub start_places: [DVec3; 3],
    /// Of the files read, for the saves of this trip.
    pub fingerprints: Fingerprints,
}

/// The part of a route that was read.
#[derive(Clone)]
pub struct LoadedSquares {
    /// Of the whole route.
    pub index: Arc<SquareIndexFile>,
    pub present: BTreeSet<SquareId>,
}

/// What a saved trip needs read.
pub struct ResumedContent {
    pub train_name: String,
    pub player: Option<TrainId>,
    pub fleet: SavedFleet,
    pub day: Option<SavedDay>,
    /// Of the front of the player's train, or of the camera without one.
    pub position: DVec3,
}

/// Everything that does not follow the train.
pub struct PreparedRoute {
    pub surroundings: Surroundings,
    /// The models read for its objects and its furniture, for the next area.
    pub shapes: ObjectShapes,
    pub furniture: PlatformFurniture,
    pub platform_grounds: Arc<[PlatformGround]>,
    /// Along every track, a few metres apart.
    pub track_points: Vec<DVec3>,
}

pub enum Prepared {
    RouteFiles {
        route: RouteFile,
        trip_name: String,
        segment_count: usize,
    },
    /// Always before the next ones.
    Content(Arc<TripContent>),
    Platform(PlatformId, Vec<PreparedMesh>),
    PlatformsDone,
    Route(Box<PreparedRoute>),
    /// Of the place in `TripContent::models`. Nothing when it cannot be read.
    VehicleModel(usize, Option<LoadedModel>),
    /// Missing without a cab model.
    Cab(Option<Box<Cab>>),
    Signals(Box<SignalScenery>),
    /// Missing when the trip has no other train.
    Traffic(Option<Box<DayTraffic>>),
    Failed(PreparationError),
}

impl Prepared {
    /// For the log.
    pub fn name(&self) -> &'static str {
        match self {
            Self::RouteFiles { .. } => "track read",
            Self::Content(_) => "files read",
            Self::Platform(..) => "part of a platform built",
            Self::PlatformsDone => "platforms built",
            Self::Route(_) => "route prepared",
            Self::VehicleModel(..) => "vehicle read",
            Self::Cab(_) => "cab read",
            Self::Signals(_) => "signals placed",
            Self::Traffic(_) => "traffic prepared",
            Self::Failed(_) => "preparation failed",
        }
    }
}

pub struct PreparationError {
    pub is_about_train: bool,
    pub error: anyhow::Error,
}

/// What is already there from the previous trip.
pub struct KnownContent {
    /// Not of the previous trip: the world of a company starts without a train of the player.
    pub is_company: bool,
    /// The track, the ground and the objects of this route.
    pub is_route_loaded: bool,
    pub vehicle_models: Vec<String>,
    /// The name of its folder.
    pub cab: Option<String>,
    /// With the models of the signals that it has already read.
    pub signals: SignalScenery,
}

/// The preparation stops by itself once this is dropped.
pub struct Preparation {
    results: Receiver<Prepared>,
    models: Receiver<UploadedModel>,
    /// Those that the start does not wait for.
    late_models: Receiver<UploadedModel>,
}

impl Preparation {
    pub fn start(
        request: TripRequest,
        resumed: Option<ResumedContent>,
        known: KnownContent,
        renderer: &Renderer,
    ) -> Self {
        let (result_sender, results) = mpsc::channel();
        let (model_sender, models) = mpsc::channel();
        let (late_model_sender, late_models) = mpsc::channel();
        let models_to_send = ModelSender {
            uploader: renderer.model_uploader(),
            sender: model_sender,
            waiting: None,
        };
        let far_models = ModelSender {
            sender: late_model_sender,
            waiting: Some(Arc::default()),
            ..models_to_send.clone()
        };
        let uploaders = TileUploaders::of(renderer);
        thread::spawn(move || {
            give_way();
            let result = prepare(
                &request,
                resumed,
                known,
                uploaders,
                &models_to_send,
                &far_models,
                &result_sender,
            );
            if let Err(error) = result {
                // Nobody waits for it when the player already left.
                let _ = result_sender.send(Prepared::Failed(error));
            }
        });
        Self {
            results,
            models,
            late_models,
        }
    }

    /// Those of a result are there before it.
    pub fn next_model(&self) -> Option<UploadedModel> {
        self.models.try_recv().ok()
    }

    pub fn next_late_model(&self) -> Option<UploadedModel> {
        self.late_models.try_recv().ok()
    }

    /// Disconnected once everything was received.
    pub fn next_result(&self) -> Result<Prepared, TryRecvError> {
        self.results.try_recv()
    }
}

/// Uploads the models on the thread that reads them.
#[derive(Clone)]
struct ModelSender {
    uploader: ModelUploader,
    sender: Sender<UploadedModel>,
    /// When there is one, the models only get their places, and wait there until `send_waiting`. Those of
    /// a whole route take much longer than what is seen from its first station.
    waiting: Option<Arc<Mutex<Vec<ModelData>>>>,
}

impl ModelSender {
    /// Uploads those that wait, on several threads. Stops when the player left.
    fn send_waiting(&self) {
        let Some(waiting) = &self.waiting else {
            return;
        };
        let models = std::mem::take(&mut *waiting.lock().unwrap_or_else(PoisonError::into_inner));
        let models: Vec<Mutex<Option<ModelData>>> = models
            .into_iter()
            .map(|model| Mutex::new(Some(model)))
            .collect();
        let is_stopped = AtomicBool::new(false);
        map_in_parallel(&models, |model| {
            let model = model.lock().unwrap_or_else(PoisonError::into_inner).take();
            let Some(model) = model.filter(|_| !is_stopped.load(Ordering::Relaxed)) else {
                return;
            };
            let identifier = model.summary.identifier.clone();
            match self.uploader.upload(model) {
                Ok(model) => {
                    if self.sender.send(model).is_err() {
                        is_stopped.store(true, Ordering::Relaxed);
                    }
                }
                Err(error) => log::warn!("objects without their model {identifier}: {error:#}"),
            }
        });
    }
}

impl ModelSink for ModelSender {
    fn add(&mut self, model: ModelData) -> anyhow::Result<ModelId> {
        if let Some(waiting) = &self.waiting {
            let id = self.uploader.reserve(&model);
            let mut waiting = waiting.lock().unwrap_or_else(PoisonError::into_inner);
            waiting.push(model);
            return Ok(id);
        }
        let model = self.uploader.upload(model)?;
        let id = model.id;
        self.sender.send(model)?;
        Ok(id)
    }
}

fn prepare(
    request: &TripRequest,
    mut resumed: Option<ResumedContent>,
    known: KnownContent,
    uploaders: TileUploaders,
    models: &ModelSender,
    far_models: &ModelSender,
    results: &Sender<Prepared>,
) -> Result<(), PreparationError> {
    let content = Arc::new(read_files(request, resumed.as_ref(), &known, results)?);
    let saved_day = resumed.as_mut().and_then(|resumed| resumed.day.take());
    // An error only means that the player left: the next one is soon.
    let send = |result| results.send(result).is_ok();
    send(Prepared::Content(Arc::clone(&content)));
    let KnownContent {
        is_company,
        is_route_loaded,
        vehicle_models,
        cab,
        mut signals,
    } = known;
    thread::scope(|scope| {
        scope.spawn(|| {
            give_way();
            prepare_train(request, &content, &vehicle_models, cab, models, results);
        });
        scope.spawn(|| {
            give_way();
            // A company has no other train.
            let traffic = (!is_company)
                .then(|| prepare_traffic(request, saved_day, &content))
                .flatten();
            send(Prepared::Traffic(traffic));
        });
        let mut placement = place_signals(&content.track);
        let sight_lines = std::mem::take(&mut placement.sight_lines);
        let feet = placement.feet.clone();
        scope.spawn(move || {
            give_way();
            signals.prepare(placement, &mut models.clone());
            send(Prepared::Signals(Box::new(signals)));
        });
        if is_route_loaded {
            return Ok(());
        }
        let chords = Arc::new(TrackChords::new(&content.track));
        let content = &content;
        let platform_chords = Arc::clone(&chords);
        scope.spawn(move || {
            give_way();
            for platform in content.track.platforms() {
                let meshes = platform_meshes(&content.track, &platform_chords, platform);
                send(Prepared::Platform(platform.id, meshes));
            }
            send(Prepared::PlatformsDone);
        });
        let place = Place {
            route: &request.route,
            track_file: &content.track_file,
            track: &content.track,
            scenery: &content.scenery,
            yard: content.yard.as_ref(),
            focus: content.start_places[0],
        };
        let signals = PlacedSignals {
            feet: &feet,
            sight_lines: &sight_lines,
        };
        let route = place.prepare(
            &chords,
            &signals,
            (ObjectShapes::default(), PlatformFurniture::default()),
            uploaders,
            [models, far_models],
        );
        let route = route.map_err(|error| PreparationError {
            is_about_train: false,
            error,
        })?;
        send(Prepared::Route(Box::new(route)));
        far_models.send_waiting();
        Ok(())
    })
}

/// Without the scenery when the route is already loaded.
fn read_files(
    request: &TripRequest,
    resumed: Option<&ResumedContent>,
    known: &KnownContent,
    results: &Sender<Prepared>,
) -> Result<TripContent, PreparationError> {
    let about_route = |error| PreparationError {
        is_about_train: false,
        error,
    };
    let about_train = |error| PreparationError {
        is_about_train: true,
        error,
    };
    let start_time = parse_clock_time(&request.start_time).map_err(about_route)?;
    let RouteContent {
        route,
        track_file,
        track,
        network,
        squares,
        scenery,
    } = read_route(request, resumed, known, results).map_err(about_route)?;
    let mut consists = BTreeMap::new();
    let mut saved_trains = BTreeMap::new();
    let (train_name, vehicles) = match resumed {
        None if known.is_company => Default::default(),
        None => load_consist_vehicles(&request.train).map_err(about_train)?,
        Some(resumed) => {
            for (&id, vehicles) in &resumed.fleet.trains {
                let vehicles = load_saved_vehicles(vehicles).map_err(about_train)?;
                saved_trains.insert(id, vehicles);
            }
            for (name, vehicles) in &resumed.fleet.consists {
                let vehicles = load_saved_vehicles(vehicles).map_err(about_train)?;
                consists.insert(name.clone(), vehicles);
            }
            match resumed.player {
                Some(player) => {
                    let vehicles = saved_trains
                        .get(&player)
                        .cloned()
                        .context("the train of the player is not in this save")
                        .map_err(about_train)?;
                    (resumed.train_name.clone(), vehicles)
                }
                None => Default::default(),
            }
        }
    };
    let yard = read_yard(request, &network, &mut consists).map_err(about_route)?;
    let shop = if known.is_company {
        read_shop(&mut consists).map_err(about_train)?
    } else {
        Vec::new()
    };
    // A save of free driving has its own copy of the services. A company reads them again.
    let traffic = if resumed.is_some() && !known.is_company {
        None
    } else {
        read_traffic(request, &mut consists).unwrap_or_else(|error| {
            log::error!("no traffic: {error:#}");
            None
        })
    };
    let every_vehicle = || {
        vehicles
            .iter()
            .chain(consists.values().flatten())
            .chain(saved_trains.values().flatten())
    };
    let models: BTreeMap<&str, &VehicleFiles> = every_vehicle()
        .map(|vehicle| (vehicle.files.model_name.as_str(), &vehicle.files))
        .collect();
    let models = models.into_values().cloned().collect();
    let fingerprints =
        Fingerprints::of(&track_file, squares.is_none(), every_vehicle()).map_err(about_route)?;
    let start_places = match resumed {
        Some(resumed) => [resumed.position; 3],
        None => {
            let origin = if known.is_company {
                let mut platforms = track.platforms().iter();
                platforms
                    .find(|platform| platform.station == COMPANY_STATION)
                    .map(|platform| platform.id)
            } else {
                Some(request.origin)
            };
            origin
                .and_then(|origin| start_places(&track, origin))
                .unwrap_or_default()
        }
    };
    Ok(TripContent {
        route,
        track_file,
        track,
        network,
        squares,
        scenery,
        train_name,
        vehicles,
        traffic,
        yard,
        shop,
        consists,
        models,
        start_time,
        saved_trains,
        start_places,
        fingerprints,
    })
}

fn read_yard(
    request: &TripRequest,
    network: &Track,
    consists: &mut BTreeMap<String, Vec<LoadedVehicle>>,
) -> anyhow::Result<Option<YardFile>> {
    let path = RouteFolders::new(&request.route).route.join("yard.ron");
    if !path.exists() {
        return Ok(None);
    }
    let yard: YardFile = read_file(&path)?;
    yard.validate_on(network)
        .with_context(|| format!("invalid file {}", path.display()))?;
    for entry in &yard.standing_trains {
        read_consist(&entry.train, consists)?;
    }
    Ok(Some(yard))
}

fn read_shop(consists: &mut BTreeMap<String, Vec<LoadedVehicle>>) -> anyhow::Result<Vec<ShopItem>> {
    let path = Path::new("content/shop.ron");
    if !path.exists() {
        log::warn!("nothing to buy: there is no {}", path.display());
        return Ok(Vec::new());
    }
    let shop: ShopFile = read_file(path)?;
    for item in &shop.items {
        read_consist(&item.consist, consists)?;
    }
    Ok(shop.items)
}

/// Read once, however often it is named.
fn read_consist(
    name: &str,
    consists: &mut BTreeMap<String, Vec<LoadedVehicle>>,
) -> anyhow::Result<()> {
    if !consists.contains_key(name) {
        let (_, vehicles) =
            load_consist_vehicles(name).with_context(|| format!("consist {name:?}"))?;
        consists.insert(name.to_owned(), vehicles);
    }
    Ok(())
}

fn read_traffic(
    request: &TripRequest,
    consists: &mut BTreeMap<String, Vec<LoadedVehicle>>,
) -> anyhow::Result<Option<ServicesFile>> {
    if request.traffic == TrafficLevel::None {
        return Ok(None);
    }
    let path = RouteFolders::new(&request.route).route.join("services.ron");
    if !path.exists() {
        log::info!("no traffic: route {} has no services.ron", request.route);
        return Ok(None);
    }
    let services: ServicesFile = read_file(&path)?;
    let names: BTreeSet<&str> = services
        .services
        .iter()
        .map(|service| service.train.as_str())
        .collect();
    for name in names {
        read_consist(name, consists)?;
    }
    Ok(Some(services))
}

/// Searches the ways of every service, which takes a while.
fn prepare_traffic(
    request: &TripRequest,
    saved_day: Option<SavedDay>,
    content: &TripContent,
) -> Option<Box<DayTraffic>> {
    if saved_day.is_none() && content.traffic.is_none() {
        return None;
    }
    let sizes = content
        .consists
        .iter()
        .map(|(name, vehicles)| {
            let size = ConsistSize {
                length: vehicles
                    .iter()
                    .map(|vehicle| vehicle.file.shape.length)
                    .sum(),
                maximum_speed_kilometres_per_hour: maximum_speed(vehicles)
                    .unwrap_or(UNKNOWN_MAXIMUM_SPEED),
            };
            (name.clone(), size)
        })
        .collect();
    let day = match saved_day {
        Some(saved) => DayTraffic::from_saved(saved, sizes, &content.track),
        None => DayTraffic::new(
            content.traffic.clone()?,
            request.traffic,
            sizes,
            &content.track,
        ),
    };
    Some(Box::new(day))
}

struct RouteContent {
    route: RouteFile,
    track_file: Arc<TrackFile>,
    track: Arc<Track>,
    network: Arc<Track>,
    squares: Option<LoadedSquares>,
    /// Without what the terrain layers clear.
    scenery: SceneryFile,
}

/// Whole, but for a company on a route that is cut: then only the area where it starts.
// shortcut: free driving reads everything, for its traffic. See the roadmap of the network.
fn read_route(
    request: &TripRequest,
    resumed: Option<&ResumedContent>,
    known: &KnownContent,
    results: &Sender<Prepared>,
) -> anyhow::Result<RouteContent> {
    ensure_content_name(&request.route)?;
    let folders = RouteFolders::new(&request.route);
    finish_interrupted_save(&folders)?;
    let directory = &folders.route;
    let read = route_files::read_from(directory, &folders.pack);
    let route = route_files::parse_route(&read)?;
    let mut network = None;
    let mut squares = None;
    if known.is_company && route.square_side.is_some() {
        let whole = route_files::parse_network(&read)?;
        let place = match resumed {
            Some(resumed) => Some(resumed.position),
            None => start_of_company(&whole),
        };
        let place = place.with_context(|| format!("there is no station {COMPANY_STATION}"))?;
        let index = Arc::new(route_files::parse_index(&read)?);
        squares = Some(LoadedSquares {
            present: index.around(&[[place.x, -place.z]], &BTreeSet::new()),
            index,
        });
        network = Some(Arc::new(whole));
    }
    let present = squares.as_ref().map(|squares| &squares.present);
    let track_file = Arc::new(route_files::parse_track(&route, &read, present)?);
    let track = Arc::new(Track::new(&track_file)?);
    let station_name = |platform: PlatformId| {
        track
            .platform(platform)
            .map_or("?", |platform| platform.station.as_str())
    };
    // The loading screen can already show them.
    let _ = results.send(Prepared::RouteFiles {
        route: route.clone(),
        trip_name: if known.is_company {
            COMPANY_STATION.to_owned()
        } else {
            format!(
                "{} to {}",
                station_name(request.origin),
                station_name(request.destination)
            )
        },
        segment_count: track_file.segments.len(),
    });
    let scenery = if known.is_route_loaded {
        SceneryFile::empty()
    } else {
        read_scenery(&route, &folders, present)?
    };
    Ok(RouteContent {
        route,
        network: network.unwrap_or_else(|| Arc::clone(&track)),
        track_file,
        track,
        squares,
        scenery,
    })
}

/// What the terrain layers clear is left out.
pub fn read_scenery(
    route: &RouteFile,
    folders: &RouteFolders,
    squares: Squares,
) -> anyhow::Result<SceneryFile> {
    let read = route_files::read_from(&folders.route, &folders.pack);
    let (scenery, warning) = route_files::parse_scenery(route, &read, squares)
        .with_context(|| format!("route {}", folders.route.display()))?;
    if let Some(warning) = warning {
        log::warn!("{}: {warning}", folders.route.display());
    }
    Ok(TerrainLayers::new(&scenery).shown_scenery(&scenery))
}

fn start_of_company(network: &Track) -> Option<DVec3> {
    let mut platforms = network.platforms().iter();
    let platform = platforms.find(|platform| platform.station == COMPANY_STATION)?;
    let segment = network.segment(platform.segment)?;
    Some(segment.pose_at(platform.start_distance).position)
}

fn prepare_train(
    request: &TripRequest,
    content: &TripContent,
    known_models: &[String],
    known_cab: Option<String>,
    models: &ModelSender,
    results: &Sender<Prepared>,
) {
    thread::scope(|scope| {
        scope.spawn(|| {
            give_way();
            let cab = prepare_cab(request, content, known_cab, models);
            let _ = results.send(Prepared::Cab(cab.map(Box::new)));
        });
        let indices: Vec<usize> = (0..content.models.len()).collect();
        map_in_parallel(&indices, |&index| {
            let files = &content.models[index];
            if known_models.contains(&files.model_name) {
                return;
            }
            let model = read_vehicle_model(files, &mut models.clone());
            let _ = results.send(Prepared::VehicleModel(index, model));
        });
    });
}

/// Nothing without a model, which is only reported once the train is there, or when it is known.
fn prepare_cab(
    request: &TripRequest,
    content: &TripContent,
    known_cab: Option<String>,
    models: &ModelSender,
) -> Option<Cab> {
    let leading = content.vehicles.first()?;
    let files = &leading.files;
    if known_cab.as_ref() == Some(&files.cab_name) || !files.cab_folder.exists() {
        return None;
    }
    let start = Start {
        driven_by: DrivenBy::Player,
        state: request.train_state.start_state(),
        speed: 0.0,
        is_service_brake_applied: false,
        is_leading: true,
        handling: request.handling.handling(),
    };
    let declaration = train_modules::create(leading, &start).ok()?.declaration;
    Cab::load(
        &files.cab_name,
        &files.cab_folder,
        &declaration,
        &mut models.clone(),
    )
    .ok()
}

pub fn platform_meshes(
    track: &Track,
    chords: &TrackChords,
    platform: &Platform,
) -> Vec<PreparedMesh> {
    let meshes = build_platform(track, chords, platform);
    meshes.into_iter().filter_map(PreparedMesh::new).collect()
}

/// A part of a route, or all of it, to be shown.
pub struct Place<'a> {
    pub route: &'a str,
    pub track_file: &'a Arc<TrackFile>,
    pub track: &'a Arc<Track>,
    /// Without what the terrain layers clear.
    pub scenery: &'a SceneryFile,
    pub yard: Option<&'a YardFile>,
    /// Where models are needed first.
    pub focus: DVec3,
}

pub struct PlacedSignals<'a> {
    pub feet: &'a [DVec3],
    pub sight_lines: &'a [SightLine],
}

impl Place<'_> {
    /// `known` are the models that were already read. The first ones of `models` and `far_models` are
    /// for what is near the focus.
    pub fn prepare<Models: ModelSink + Clone + Send + Sync>(
        &self,
        chords: &TrackChords,
        signals: &PlacedSignals,
        known: (ObjectShapes, PlatformFurniture),
        uploaders: TileUploaders,
        [models, far_models]: [&Models; 2],
    ) -> anyhow::Result<PreparedRoute> {
        let Self {
            route,
            track_file,
            track,
            scenery,
            yard,
            focus,
        } = *self;
        let (mut shapes, mut furniture) = known;
        let is_near = |object: &&Arc<PlacedObject>| {
            let [east, north] = object.position;
            DVec2::new(east - focus.x, -north - focus.z).length() < START_MODELS_RANGE
        };
        let near_objects: Vec<&PlacedObject> = scenery
            .objects
            .iter()
            .filter(is_near)
            .map(Arc::as_ref)
            .collect();
        let furniture_names: Vec<&str> = platform_furniture::model_names().collect();
        shapes.load_all(&furniture_names, models);
        shapes.load_objects(&near_objects, models);
        let all_objects: Vec<&PlacedObject> = scenery.objects.iter().map(Arc::as_ref).collect();
        shapes.load_objects(&all_objects, far_models);
        let objects = load_objects(scenery, &mut shapes, &mut models.clone());
        thread::scope(|scope| {
            let blocks = scope.spawn(|| {
                give_way();
                let (file, track) = (Arc::clone(track_file), Arc::clone(track));
                TrackBlocks::new(file, track, scenery, signals.sight_lines.to_vec())
            });
            let furniture = scope.spawn(|| {
                give_way();
                let mut shapes = shapes.clone();
                let pieces = place_all_pieces(track, chords, scenery, &shapes, signals.feet);
                let grounds: Arc<[PlatformGround]> =
                    survey_platforms(track, chords, scenery, &shapes, signals.feet, &pieces).into();
                furniture.show(track, &pieces, &mut shapes, &mut models.clone());
                if let Some(yard) = yard {
                    let signs =
                        yard_signs::sign_instances(track, track_file, yard, &mut models.clone());
                    furniture.instances.extend(signs);
                }
                (furniture, grounds)
            });
            let points = scope.spawn(|| track_points(track));
            let blocks = blocks
                .join()
                .map_err(|_| anyhow!("the preparation of the track stopped"))?;
            let route = StreamedRoute {
                name: route,
                file: track_file,
                track,
                scenery,
                objects,
                sight_lines: signals.sight_lines,
                blocks,
            };
            let surroundings = Surroundings::new(route, uploaders)?;
            let (furniture, platform_grounds) = furniture
                .join()
                .unwrap_or_else(|_| (PlatformFurniture::default(), Arc::new([])));
            Ok(PreparedRoute {
                surroundings,
                furniture,
                platform_grounds,
                track_points: points.join().unwrap_or_default(),
                shapes: shapes.clone(),
            })
        })
    }
}

/// The middle of the platform where the trip starts, then its two ends: the train can stand anywhere
/// along it.
fn start_places(track: &Track, origin: PlatformId) -> Option<[DVec3; 3]> {
    let platform = track.platform(origin)?;
    let segment = track.segment(platform.segment)?;
    let (start, end) = (platform.start_distance, platform.end_distance);
    Some([f64::midpoint(start, end), start, end].map(|along| segment.pose_at(along).position))
}
