//! The part of a network that is loaded around the player of a company. The next one is read and made
//! on another thread, long before its edge can be seen or met, then takes the place of the present one
//! between two frames. Nothing of it shows: see "Network" in docs/PLAN.md.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Context;
use glam::DVec3;
use railer_editor::RouteFolders;
use railer_play::cameras::View;
use railer_play::platform_furniture::PlatformFurniture;
use railer_play::scenery_objects::ObjectShapes;
use railer_play::signal_scenery::SignalScenery;
use railer_play::simulation::new_area;
use railer_play::streaming::TileUploaders;
use railer_play::yard_staff::YardBeats;
use railer_renderer::level_crossings::place_level_crossings;
use railer_renderer::scene::ModelId;
use railer_renderer::{ModelData, ModelSink, ModelUploader, Renderer, UploadedModel};
use railer_scenery::mesh::{PreparedMesh, TrackPart};
use railer_scenery::platform_mesh::TrackChords;
use railer_scenery::processor_cores::give_way;
use railer_scenery::signal_placement::place_signals;
use railer_scenery::track_mesh::TrackMeshes;
use railer_sim::area::Area;
use railer_sim::format::route_files;
use railer_sim::format::squares::SquareId;
use railer_sim::format::track::PlatformId;
use railer_sim::format::yard::YardFile;
use railer_sim::track::Track;
use serde::Serialize;

use crate::game::{GameState, LoadedRoute};
use crate::loading::report_slow_step;
use crate::trip_preparation::{
    LoadedSquares, Place, PlacedSignals, PreparedRoute, platform_meshes, read_scenery,
};

/// Of a frame, for the models of the next area.
const MODELS_TIME_PER_FRAME: Duration = Duration::from_millis(1);
/// The same while the player waits for it.
const HURRIED_MODELS_TIME: Duration = Duration::from_millis(30);
/// After an area that could not be read.
const RETRY_AFTER: Duration = Duration::from_secs(20);

pub(crate) struct LoadedArea {
    squares: LoadedSquares,
    next: Option<NextArea>,
    failed_at: Option<Instant>,
}

struct NextArea {
    squares: BTreeSet<SquareId>,
    results: Receiver<anyhow::Result<Box<PreparedArea>>>,
    models: Receiver<UploadedModel>,
    /// Waits for the last of its models.
    prepared: Option<Box<PreparedArea>>,
}

struct PreparedArea {
    area: Area,
    yard_beats: YardBeats,
    platforms: Vec<(PlatformId, Vec<PreparedMesh>)>,
    route: PreparedRoute,
    signals: SignalScenery,
}

/// What the thread needs of the present area.
struct Known {
    route: String,
    squares: BTreeSet<SquareId>,
    yard: Option<YardFile>,
    shapes: ObjectShapes,
    furniture: PlatformFurniture,
    signals: SignalScenery,
    focus: DVec3,
}

/// Uploads the models on the thread that reads them.
#[derive(Clone)]
struct AreaModels {
    uploader: ModelUploader,
    sender: mpsc::Sender<UploadedModel>,
}

impl ModelSink for AreaModels {
    fn add(&mut self, model: ModelData) -> anyhow::Result<ModelId> {
        let model = self.uploader.upload(model)?;
        let id = model.id;
        self.sender.send(model)?;
        Ok(id)
    }
}

impl LoadedArea {
    pub fn new(squares: LoadedSquares) -> Self {
        Self {
            squares,
            next: None,
            failed_at: None,
        }
    }
}

impl PreparedArea {
    fn new(known: Known, uploaders: TileUploaders, models: &AreaModels) -> anyhow::Result<Self> {
        let Known {
            route: name,
            squares,
            yard,
            shapes,
            furniture,
            mut signals,
            focus,
        } = known;
        let folders = RouteFolders::new(&name);
        let read = route_files::read_from(&folders.route, &folders.pack);
        let route = route_files::parse_route(&read)?;
        let track_file = Arc::new(route_files::parse_track(&route, &read, Some(&squares))?);
        let track = Arc::new(Track::new(&track_file)?);
        let scenery = read_scenery(&route, &folders, Some(&squares))?;
        let chords = TrackChords::new(&track);
        let mut placement = place_signals(&track);
        let sight_lines = std::mem::take(&mut placement.sight_lines);
        let feet = placement.feet.clone();
        signals.prepare(placement, &mut models.clone());
        let place = Place {
            route: &name,
            track_file: &track_file,
            track: &track,
            scenery: &scenery,
            yard: yard.as_ref(),
            focus,
        };
        let placed = PlacedSignals {
            feet: &feet,
            sight_lines: &sight_lines,
        };
        let known = (shapes, furniture);
        let route = place.prepare(&chords, &placed, known, uploaders, [models, models])?;
        let yard_beats = YardBeats::new(&track, &chords, yard.as_ref());
        let platforms = track
            .platforms()
            .iter()
            .map(|platform| (platform.id, platform_meshes(&track, &chords, platform)))
            .collect();
        Ok(Self {
            area: new_area(track),
            yard_beats,
            platforms,
            route,
            signals,
        })
    }
}

impl LoadedRoute {
    /// What both areas have stays as it is shown.
    pub(crate) fn show_platforms(
        &mut self,
        platforms: Vec<(PlatformId, Vec<PreparedMesh>)>,
        renderer: &mut Renderer,
    ) {
        let wanted: BTreeSet<PlatformId> = platforms.iter().map(|(id, _)| *id).collect();
        for &gone in self.platforms.difference(&wanted) {
            renderer.remove_track_part(TrackPart::Platform(gone));
        }
        for (id, meshes) in platforms {
            if !self.platforms.contains(&id) {
                let meshes = TrackMeshes {
                    equipment: meshes,
                    ..TrackMeshes::default()
                };
                renderer.add_track_part(TrackPart::Platform(id), meshes);
            }
        }
        self.platforms = wanted;
    }
}

/// For the control API.
#[derive(Serialize)]
pub struct AreaFigures {
    pub squares: Vec<String>,
    /// While another area is being read.
    pub next_squares: Option<Vec<String>>,
    pub length_kilometres: f64,
    /// Those that stand out of it.
    pub sleeping_trains: Vec<u32>,
}

impl GameState {
    /// Missing when the whole route is loaded.
    pub fn area_figures(&self) -> Option<AreaFigures> {
        let area = self.area.as_ref()?;
        let names =
            |squares: &BTreeSet<SquareId>| squares.iter().map(SquareId::to_string).collect();
        let world = &self.simulation.world;
        let lengths = world.track.segments().map(|(_, segment)| segment.length());
        Some(AreaFigures {
            squares: names(&area.squares.present),
            next_squares: area.next.as_ref().map(|next| names(&next.squares)),
            length_kilometres: lengths.sum::<f64>() / 1000.0,
            sleeping_trains: world.sleeping_trains.keys().map(|id| id.0).collect(),
        })
    }

    /// Where everything must be loaded. Only the destination during a jump: nothing else is seen.
    fn area_places(&self) -> Vec<DVec3> {
        if let Some(destination) = self.jump_destination() {
            return vec![destination];
        }
        let train = self.simulation.player_train_id();
        let train = train.and_then(|id| self.simulation.place_of_train(id));
        // In any other view it is beside the train, but for the frame that follows a jump.
        let is_camera_free = train.is_none() || self.cameras.view() == View::Free;
        let camera = is_camera_free.then_some(self.scene.camera.position);
        train.into_iter().chain(camera).collect()
    }

    /// Whether the present area has all that must be around a place.
    pub(crate) fn has_area_around(&self, place: DVec3) -> bool {
        self.area.as_ref().is_none_or(|area| {
            let LoadedSquares { index, present } = &area.squares;
            let wanted = index.around(&[[place.x, -place.z]], &BTreeSet::new());
            wanted.is_subset(present)
        })
    }

    /// Once per frame, between two steps of the simulation.
    pub(crate) fn follow_area(&mut self, renderer: &mut Renderer) {
        let is_hurried = self.jump_destination().is_some();
        let places: Vec<[f64; 2]> = self
            .area_places()
            .into_iter()
            .map(|place| [place.x, -place.z])
            .collect();
        let Some(area) = &mut self.area else {
            return;
        };
        if let Some(next) = &mut area.next {
            match next.advance(is_hurried, renderer) {
                None => return,
                Some(Ok(prepared)) => {
                    let squares = std::mem::take(&mut next.squares);
                    area.next = None;
                    let start = Instant::now();
                    match self.show_area(*prepared, renderer) {
                        Ok(()) => {
                            log::debug!("an area of {} squares", squares.len());
                            if let Some(area) = &mut self.area {
                                area.squares.present = squares;
                            }
                        }
                        Err(error) => self.report_area_failure(&error),
                    }
                    report_slow_step("the next area", start);
                }
                Some(Err(error)) => {
                    area.next = None;
                    self.report_area_failure(&error);
                }
            }
            return;
        }
        let wanted = area.squares.index.around(&places, &area.squares.present);
        let is_waiting = area
            .failed_at
            .is_some_and(|failed_at| failed_at.elapsed() < RETRY_AFTER);
        if wanted == area.squares.present || wanted.is_empty() || is_waiting {
            return;
        }
        let Some(route) = &self.loaded_route else {
            return;
        };
        let focus = places
            .first()
            .map_or(DVec3::ZERO, |&[east, north]| DVec3::new(east, 0.0, -north));
        let known = Known {
            route: route.folder.clone(),
            squares: wanted,
            yard: self.simulation.yard().cloned(),
            shapes: route.shapes.clone(),
            furniture: route.furniture.with_same_models(),
            signals: self.signal_scenery.with_same_models(),
            focus,
        };
        area.next = Some(NextArea::start(known, renderer));
    }

    fn report_area_failure(&mut self, error: &anyhow::Error) {
        log::error!("the next area could not be loaded: {error:#}");
        if let Some(area) = &mut self.area {
            area.failed_at = Some(Instant::now());
        }
        self.cancel_jump_to_area(error);
    }

    fn show_area(&mut self, prepared: PreparedArea, renderer: &mut Renderer) -> anyhow::Result<()> {
        let PreparedArea {
            area,
            yard_beats,
            platforms,
            route,
            signals,
        } = prepared;
        let loaded = self.loaded_route.as_mut().context("no route is loaded")?;
        let streaming = loaded.streaming.as_mut().context("no ground is loaded")?;
        // First: what is shown stays when it is refused.
        self.simulation.change_area(area)?;
        streaming.follow(route.surroundings, &mut loaded.terrain, renderer);
        loaded.objects = streaming.place_objects(&loaded.terrain);
        loaded.shapes = route.shapes;
        loaded.furniture = route.furniture;
        loaded.track_points = route.track_points;
        // Those around the player stay where they are.
        let grounds = Arc::clone(&route.platform_grounds);
        self.simulation
            .passengers
            .change(|people| people.change_grounds(grounds));
        loaded.platform_grounds = route.platform_grounds;
        self.simulation.yard_staff.change_beats(yard_beats);
        let (roads, car_parks) = (streaming.road_network(), streaming.car_parks());
        self.simulation
            .road_cars
            .change_network(Arc::clone(roads), Arc::clone(car_parks));
        loaded.show_platforms(platforms, renderer);
        let world = &mut self.simulation.world;
        let crossings = place_level_crossings(&loaded.objects, &world.track);
        world.replace_level_crossings(crossings);
        self.signal_scenery = signals;
        self.place_signals(renderer);
        // Lit at once, as they already were.
        let seconds = self.simulation.displayed_seconds();
        let signalling = &self.simulation.world.signalling;
        self.signal_scenery
            .update_lamps(signalling, seconds, Duration::ZERO);
        Ok(())
    }
}

impl NextArea {
    fn start(known: Known, renderer: &Renderer) -> Self {
        let (result_sender, results) = mpsc::channel();
        let (sender, models) = mpsc::channel();
        let uploader = renderer.model_uploader();
        let uploaders = TileUploaders::of(renderer);
        let squares = known.squares.clone();
        thread::spawn(move || {
            give_way();
            let models = AreaModels { uploader, sender };
            let prepared = PreparedArea::new(known, uploaders, &models).map(Box::new);
            // Nobody waits for it when the player already left.
            let _ = result_sender.send(prepared);
        });
        Self {
            squares,
            results,
            models,
            prepared: None,
        }
    }

    /// Nothing until it is there with all its models.
    fn advance(
        &mut self,
        is_hurried: bool,
        renderer: &mut Renderer,
    ) -> Option<anyhow::Result<Box<PreparedArea>>> {
        if self.prepared.is_none() {
            match self.results.try_recv() {
                Ok(Ok(prepared)) => self.prepared = Some(prepared),
                Ok(Err(error)) => return Some(Err(error)),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    return Some(Err(anyhow::anyhow!("its preparation stopped unexpectedly")));
                }
            }
        }
        let start = Instant::now();
        let longest = if is_hurried {
            HURRIED_MODELS_TIME
        } else {
            MODELS_TIME_PER_FRAME
        };
        while start.elapsed() < longest {
            match self.models.try_recv() {
                Ok(model) => {
                    renderer.show_model(model);
                }
                // They all come before the result.
                Err(_) => return self.prepared.take().map(Ok),
            }
        }
        None
    }
}
