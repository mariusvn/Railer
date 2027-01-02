//! The core of the route editor, without any interface: the document, imports, problems, picking and
//! test drives. The interface and the control API go through [`Editor`].

mod buildings;
pub mod commands;
mod document;
mod drawing;
pub mod elements;
mod ground;
pub mod import;
pub mod layers;
pub mod overlay;
pub mod problems;
mod saved_ground;
pub mod signals;
mod storage;
pub mod structures;
pub mod survey;
pub mod terrain_layers;
pub mod test_drive;
pub mod test_support;
#[cfg(test)]
mod tests;
pub mod view;
pub mod workspace;
pub mod yards;

use std::path::Path;
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, ensure};
use glam::{DVec2, DVec3};
use railer_sim::format::ContentFile;
use railer_sim::format::route::{Projection, RouteFile, default_line_voltage_volts};
use railer_sim::format::scenery::{PlacedObject, SceneryFile};
use railer_sim::format::track::TrackFile;
use railer_sim::format::yard::YardFile;
use railer_sim::track::Track;
use serde::Deserialize;

use buildings::EditorBuildings;
use commands::{EditCommand, EditOutcome};
use document::{Document, RouteContent};
use drawing::{TrackDrawing, Version};
use elements::{ElementId, Hit, Picker, Pointer};
use ground::{EditorGround, FollowedTrack, GroundViewer};
use import::{ImportJob, ImportPlan};
use layers::Layers;
use problems::{Problem, ProblemFinder, ProblemKey};
use railer_play::passengers::{PlatformGround, survey_platforms};
use railer_play::platform_furniture::place_all_pieces;
use railer_play::road_traffic::{CarParks, RoadNetwork, survey_roads};
use railer_play::scenery_objects::{
    LoadedObject, ObjectShape, ObjectShapes, RoadPiece, add_floors_along, object_instance,
};
use railer_play::simulation::ensure_content_name;
use railer_renderer::Renderer;
use railer_renderer::scene::{Camera, ModelInstance};
use railer_scenery::platform_mesh::TrackChords;
use railer_scenery::processor_cores::give_way;
use railer_scenery::signal_placement::place_signals;
use railer_scenery::terrain::{Terrain, terrain_directory};
use railer_scenery::vegetation::GrassField;
use storage::{KnownFiles, LoadedFiles, RouteFiles};
pub use storage::{RouteFolders, finish_interrupted_save, to_ron};
use structures::StructureFinder;
use survey::{Survey, plan};
use workspace::{ImportRequest, LayerDisplay, Workspace};

const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(60);
/// Without a change for this long, the terrain layers are no longer being dragged.
const TERRAIN_STILL_DELAY: Duration = Duration::from_millis(500);

/// What a new route starts from.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewRoute {
    pub name: String,
    /// Latitude and longitude. The first import moves it to the middle of its area.
    #[serde(default)]
    pub central_position: [f64; 2],
    #[serde(default)]
    pub utc_offset_hours: f64,
    #[serde(default)]
    pub has_summer_time: bool,
}

/// Changes applied together: all of them, or none.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplyRequest {
    pub commands: Vec<EditCommand>,
    /// For the undo button. That of the first command by default.
    #[serde(default)]
    pub name: Option<String>,
    /// Same number during a whole drag, and a new one for each drag. See `Document::change`.
    #[serde(default)]
    pub gesture: Option<u64>,
}

pub struct Editor {
    pub view: view::EditorView,
    /// Of `content/routes`.
    pub folder: String,
    folders: RouteFolders,
    document: Document,
    workspace: Workspace,
    /// An import is worth saving. The display of the layers is only saved with the rest.
    is_import_saved: bool,
    known_files: KnownFiles,
    /// Why imported buildings or vegetation are missing, until they are imported again.
    missing_warning: Option<String>,
    layers: Layers,
    layers_revision: u64,
    survey: Arc<Survey>,
    selection: Vec<ElementId>,
    import_plan: Option<ImportPlan>,
    plan_count: u32,
    import: Option<ImportJob>,
    problem_finder: ProblemFinder,
    /// Work of an earlier session that was not saved, until the author keeps or drops it.
    recovery: Option<SystemTime>,
    autosave: Autosave,
    drawing: TrackDrawing,
    buildings: EditorBuildings,
    /// When the terrain layers last changed.
    terrain_change: Option<Instant>,
    ground: EditorGround,
    opened_at: Instant,
    /// Of the placed objects and of the furniture.
    shapes: ObjectShapes,
    structure_finder: StructureFinder,
    /// During a test drive: where the camera goes back to.
    camera_before_test: Option<Camera>,
}

struct Autosave {
    /// Of the document when it was last written.
    revision: u64,
    last_time: Instant,
    writer: Option<JoinHandle<()>>,
}

impl Autosave {
    fn wait(&mut self) {
        if let Some(writer) = self.writer.take()
            && writer.join().is_err()
        {
            log::error!("the autosave stopped unexpectedly");
        }
    }
}

impl Editor {
    /// Reads the route, and the imported data from the download cache. Contacts no server.
    pub fn open(folder: &str, new_route: Option<NewRoute>) -> anyhow::Result<Self> {
        ensure_content_name(folder).context("route")?;
        let folders = RouteFolders::new(folder);
        storage::finish_interrupted_save(&folders)?;
        Self::open_in(folder, folders, new_route)
    }

    pub(crate) fn open_in(
        folder: &str,
        folders: RouteFolders,
        new_route: Option<NewRoute>,
    ) -> anyhow::Result<Self> {
        let is_on_disk = folders.route.join("route.ron").exists();
        let mut recovery = storage::autosave_time(&folders);
        let loaded = if let Some(new_route) = new_route {
            ensure!(!is_on_disk, "route: {folder} already exists");
            ensure!(
                recovery.is_none(),
                "route: {folder} was created but never saved, open it without `new` to find it back"
            );
            let content = new_route.content();
            content.validate()?;
            LoadedFiles {
                content,
                workspace: Workspace::default(),
                known_files: KnownFiles::none(),
                warning: None,
            }
        } else if !is_on_disk && recovery.take().is_some() {
            // Created, then never saved.
            storage::load_autosave(&folders)?
        } else {
            storage::load(&folders)?
        };
        let LoadedFiles {
            content,
            workspace,
            known_files,
            warning,
        } = loaded;

        let survey = Arc::new(Survey::new(&content.track)?);
        let document = Document::new(content, is_on_disk);
        let autosave = Autosave {
            revision: document.revision(),
            last_time: Instant::now(),
            writer: None,
        };
        let mut editor = Self {
            folder: folder.to_owned(),
            folders,
            document,
            workspace,
            is_import_saved: true,
            known_files,
            missing_warning: warning,
            layers: Layers::default(),
            layers_revision: 0,
            survey,
            selection: Vec::new(),
            import_plan: None,
            plan_count: 0,
            import: None,
            problem_finder: ProblemFinder::default(),
            recovery,
            autosave,
            drawing: TrackDrawing::default(),
            buildings: EditorBuildings::default(),
            terrain_change: None,
            ground: EditorGround::default(),
            opened_at: Instant::now(),
            shapes: ObjectShapes::default(),
            structure_finder: StructureFinder::default(),
            camera_before_test: None,
            view: view::EditorView::default(),
        };
        editor
            .layers
            .follow_terrain_layers(&editor.document.content().scenery);
        editor.read_layers_again();
        Ok(editor)
    }

    /// Before the editor is dropped. Refused while changes would be lost, unless they are given up.
    pub fn close(&mut self, is_discarded: bool) -> anyhow::Result<()> {
        ensure!(
            is_discarded || self.is_saved(),
            "the route has unsaved changes: save them, or give them up with discard"
        );
        self.autosave.wait();
        // Work offered for recovery stays: the author has not answered yet.
        if self.recovery.is_none() {
            storage::remove_autosave(&self.folders)?;
        }
        Ok(())
    }

    /// Where passengers stand on the platforms of the route as it is now.
    pub fn survey_platforms(&self, track: &Track) -> Vec<PlatformGround> {
        let content = self.content();
        let chords = TrackChords::new(track);
        let feet = place_signals(track).feet;
        let pieces = place_all_pieces(track, &chords, &content.scenery, &self.shapes, &feet);
        survey_platforms(
            track,
            &chords,
            &content.scenery,
            &self.shapes,
            &feet,
            &pieces,
        )
    }

    /// Where cars drive during a test drive, found on another thread. Nothing before the ground is read.
    pub fn survey_roads(&self) -> Option<mpsc::Receiver<(RoadNetwork, CarParks)>> {
        let terrain = self.ground.source()?;
        let file = Arc::clone(&self.content().track);
        let objects: Vec<LoadedObject> = self
            .shown_objects()
            .map(|(object, shape)| LoadedObject {
                object: Arc::clone(object),
                shape: Arc::clone(shape),
            })
            .collect();
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            give_way();
            if let Ok(track) = Track::new(&file) {
                // The test may be over.
                let _ = sender.send(survey_roads(&terrain, &file, &track, &objects));
            }
        });
        Some(receiver)
    }

    fn shown_objects(&self) -> impl Iterator<Item = (&Arc<PlacedObject>, &Arc<ObjectShape>)> {
        let objects = self.content().scenery.objects.iter();
        objects
            .filter(|object| self.layers.terrain_layers.shows_object(object))
            .filter_map(|object| Some((object, self.shapes.get(&object.model)?)))
    }

    /// Adds the floors of the objects along a road, in the world.
    pub fn add_floors_along(&self, road: &RoadPiece<'_>, floors: &mut Vec<[DVec3; 3]>) {
        let content = self.content();
        for (object, shape) in self.shown_objects() {
            let [east, north] = object.position;
            let offset = DVec2::new(east - road.middle.x, -north - road.middle.z);
            // Before its height, which takes longer.
            if offset.length() > shape.radius + road.reach {
                continue;
            }
            let instance = object_instance(object, shape, |position| {
                elements::ground_height(content, &self.layers, position)
            });
            add_floors_along(shape, &instance, road, floors);
        }
    }

    /// Remembers where the camera goes back to. Another test may already be running: its view is kept.
    pub fn begin_test(&mut self, camera: Camera) {
        self.camera_before_test.get_or_insert(camera);
    }

    /// Returns where the camera goes back to.
    pub fn end_test(&mut self) -> Option<Camera> {
        self.camera_before_test.take()
    }

    fn read_layers_again(&mut self) {
        let Some(request) = self.workspace.import.clone() else {
            return;
        };
        match self.plan_for(request) {
            Ok(plan) => self.import = Some(ImportJob::start(plan, true, None)),
            Err(error) => log::warn!("imported data cannot be shown: {error:#}"),
        }
    }

    /// Runs once per frame: collects what other threads found, and keeps unsaved work safe.
    pub fn update(&mut self) {
        self.collect_layers();
        // A search takes all the cores for seconds on a long route: not during a drag of a layer.
        if self
            .terrain_change
            .is_none_or(|change| change.elapsed() >= TERRAIN_STILL_DELAY)
        {
            let key = self.problem_key();
            self.problem_finder
                .update(key, self.document.content(), &self.layers);
        }
        self.write_autosave();
    }

    fn collect_layers(&mut self) {
        let Some(job) = &mut self.import else {
            return;
        };
        let layers = job.take_layers();
        if layers.is_empty() {
            return;
        }
        let known = self.workspace.import.as_ref();
        let completed = known.and_then(|known| known.completed_by(&job.request));
        if completed.is_none() {
            // Data of an earlier import is about another area.
            let chosen = &job.sources;
            self.layers
                .retain(|id| chosen.iter().any(|source| source.id == id));
        }
        let request = completed.unwrap_or_else(|| job.request.clone());
        if known != Some(&request) {
            self.workspace.import = Some(request);
            self.is_import_saved = false;
        }
        self.layers.area = Some(job.area);
        for layer in layers {
            self.layers.insert(layer);
        }
        self.layers_revision += 1;
    }

    fn write_autosave(&mut self) {
        let is_due = !self.document.is_saved()
            && self.document.revision() != self.autosave.revision
            && self.autosave.last_time.elapsed() >= AUTOSAVE_INTERVAL
            // It would erase the work that can still be recovered.
            && self.recovery.is_none()
            && self
                .autosave
                .writer
                .as_ref()
                .is_none_or(JoinHandle::is_finished);
        if !is_due {
            return;
        }
        self.autosave.wait();
        let folders = self.folders.clone();
        let content = self.document.content().clone();
        let workspace = self.workspace.clone();
        self.autosave = Autosave {
            revision: self.document.revision(),
            last_time: Instant::now(),
            writer: Some(thread::spawn(move || {
                let write =
                    || storage::write_autosave(&folders, &RouteFiles::new(&content, &workspace)?);
                if let Err(error) = write() {
                    log::error!("autosave: {error:#}");
                }
            })),
        };
    }

    pub fn content(&self) -> &RouteContent {
        self.document.content()
    }

    pub fn is_saved(&self) -> bool {
        self.document.is_saved() && self.is_import_saved
    }

    /// Why imported buildings or vegetation are missing. Nothing once they were imported again.
    pub fn missing_warning(&self) -> Option<&str> {
        let scenery = &self.content().scenery;
        let is_missing =
            scenery.imported_buildings.is_some() || scenery.imported_vegetation.is_some();
        self.missing_warning.as_deref().filter(|_| is_missing)
    }

    /// The only way to change the route.
    pub fn apply(&mut self, request: &ApplyRequest) -> anyhow::Result<EditOutcome> {
        ensure!(
            self.camera_before_test.is_none(),
            "a test drive is running: stop it before changing the route"
        );
        let first = request
            .commands
            .first()
            .context("commands: expected at least one")?;
        // Half of the heights would give a wrong profile, without any sign of it.
        let is_reading = self.import.as_ref().is_some_and(|job| !job.is_finished);
        ensure!(
            !is_reading || !request.commands.iter().any(EditCommand::needs_sources),
            "the imported data is still being read: try again in a moment"
        );
        let name = request.name.clone().unwrap_or_else(|| first.name());
        let layers = &self.layers;
        let mut outcome = EditOutcome::default();
        self.document.change(&name, request.gesture, |content| {
            for (index, command) in request.commands.iter().enumerate() {
                command
                    .apply(content, layers, &mut outcome)
                    .with_context(|| format!("command {}", index + 1))?;
            }
            Ok(())
        })?;
        self.follow_document()?;
        Ok(outcome)
    }

    /// Returns the name of what was undone.
    pub fn undo(&mut self) -> anyhow::Result<String> {
        self.travel(Document::undo, "nothing to undo")
    }

    pub fn redo(&mut self) -> anyhow::Result<String> {
        self.travel(Document::redo, "nothing to redo")
    }

    fn travel(
        &mut self,
        step: fn(&mut Document) -> Option<&str>,
        nothing_left: &'static str,
    ) -> anyhow::Result<String> {
        ensure!(
            self.camera_before_test.is_none(),
            "a test drive is running: stop it before changing the route"
        );
        let name = step(&mut self.document).context(nothing_left)?.to_owned();
        self.follow_document()?;
        Ok(name)
    }

    fn follow_document(&mut self) -> anyhow::Result<()> {
        let content = self.document.content();
        if !Arc::ptr_eq(&content.track, &self.survey.file) {
            self.survey = Arc::new(Survey::new(&content.track)?);
        }
        if self.layers.follow_terrain_layers(&content.scenery) {
            self.terrain_change = Some(Instant::now());
        }
        let layers = &self.layers;
        self.selection
            .retain(|element| element.exists(content, layers));
        Ok(())
    }

    pub fn save(&mut self, overwrite: bool) -> anyhow::Result<()> {
        ensure!(
            self.recovery.is_none(),
            "work of an earlier session was not saved: recover it or drop it first"
        );
        self.autosave.wait();
        let mut files = RouteFiles::new(self.document.content(), &self.workspace)?;
        files.leave_out_same_yard(&self.folders)?;
        storage::save(&self.folders, &files, &mut self.known_files, overwrite)?;
        self.document.mark_saved();
        self.is_import_saved = true;
        Ok(())
    }

    /// Recovered work replaces the content, as a change that can be undone.
    pub fn recover(&mut self, is_accepted: bool) -> anyhow::Result<()> {
        ensure!(self.recovery.is_some(), "there is no work to recover");
        if is_accepted {
            let recovered = storage::load_autosave(&self.folders)?;
            self.document
                .change("Unsaved work recovered", None, |content| {
                    *content = recovered.content;
                    Ok(())
                })?;
            self.workspace = recovered.workspace;
            self.missing_warning = recovered.warning;
            self.follow_document()?;
            self.layers = Layers::default();
            self.layers
                .follow_terrain_layers(&self.document.content().scenery);
            self.layers_revision += 1;
            self.read_layers_again();
        } else {
            storage::remove_autosave(&self.folders)?;
        }
        self.recovery = None;
        Ok(())
    }

    pub fn select(&mut self, elements: Vec<ElementId>) -> anyhow::Result<()> {
        for element in &elements {
            ensure!(
                element.exists(self.document.content(), &self.layers),
                "{element:?} does not exist"
            );
        }
        self.selection = elements;
        Ok(())
    }

    fn picker(&self) -> Picker<'_> {
        Picker {
            content: self.document.content(),
            survey: &self.survey,
            layers: &self.layers,
            workspace: &self.workspace,
        }
    }

    pub fn pick(&self, pointer: Pointer) -> Vec<Hit> {
        self.picker().pick(pointer)
    }

    pub fn elements_inside(&self, corners: &[[f64; 2]]) -> Vec<ElementId> {
        self.picker().inside(corners)
    }

    pub fn display_layer(&mut self, layer: &str, display: LayerDisplay) -> anyhow::Result<()> {
        ensure!(
            self.layers.contains(layer) || layers::ROUTE_LAYERS.contains(&layer),
            "layer: {layer:?} does not exist"
        );
        display.validate()?;
        self.workspace.layers.insert(layer.to_owned(), display);
        Ok(())
    }

    /// Describes an import. Nothing is contacted.
    pub fn plan_import(&mut self, request: ImportRequest) -> anyhow::Result<&ImportPlan> {
        let plan = self.plan_for(request)?;
        Ok(&*self.import_plan.insert(plan))
    }

    fn plan_for(&mut self, request: ImportRequest) -> anyhow::Result<ImportPlan> {
        import::check_request(&request)?;
        let content = self.document.content();
        let projection = if content.is_empty() {
            import::central_projection(&request)
        } else {
            content.route.projection
        };
        let laid_tracks = content
            .track
            .segments
            .iter()
            .map(|segment| {
                self.survey
                    .samples(segment.id, 0.0, segment.length(), 50.0)
                    .map(|sample| plan(sample.pose.position))
                    .collect()
            })
            .collect();
        self.plan_count += 1;
        ImportPlan::new(self.plan_count, request, projection, laid_tracks)
    }

    /// Starts the downloads the author has just seen in a plan.
    pub fn confirm_import(&mut self, plan_number: u32) -> anyhow::Result<()> {
        ensure!(
            self.import.as_ref().is_none_or(|job| job.is_finished),
            "an import is already running: cancel it first"
        );
        let plan = self
            .import_plan
            .take_if(|plan| plan.number == plan_number)
            .context("plan: this import is not the last one that was planned")?;
        let content = self.document.content();
        if !is_same_projection(&plan.projection, &content.route.projection) {
            ensure!(
                content.is_empty(),
                "the route is no longer empty: plan the import again"
            );
            // Nothing is placed yet, so nothing moves. Undo steps would bring the old centre back.
            let mut content = content.clone();
            Arc::make_mut(&mut content.route).projection = plan.projection;
            self.document = Document::new(content, false);
            self.layers = Layers::default();
            self.layers
                .follow_terrain_layers(&self.document.content().scenery);
        }
        let terrain_folder = Path::new("content-packs/routes")
            .join(&self.folder)
            .join("terrain");
        self.import = Some(ImportJob::start(plan, false, Some(terrain_folder)));
        Ok(())
    }

    pub fn cancel_import(&mut self) -> anyhow::Result<()> {
        let job = self.import.as_ref().filter(|job| !job.is_finished);
        job.context("no import is running")?.cancel();
        Ok(())
    }

    fn problem_key(&self) -> ProblemKey {
        (self.document.revision(), self.layers_revision)
    }

    /// Those of the last search: `update` refreshes them.
    pub fn problems(&self) -> &[Problem] {
        self.problem_finder.problems()
    }

    /// Waits for the problems of the current content.
    pub fn find_problems(&mut self) -> &[Problem] {
        let key = self.problem_key();
        self.problem_finder
            .finish(key, self.document.content(), &self.layers);
        self.problem_finder.problems()
    }

    /// Reads the models of the objects that are missing. Slow after the route was opened.
    pub fn load_models(&mut self, renderer: &mut Renderer) {
        let objects = &self.document.content().scenery.objects;
        let missing: Vec<&PlacedObject> = objects
            .iter()
            .map(Arc::as_ref)
            .filter(|object| !self.shapes.contains(object))
            .collect();
        // A single one is often a structure that is being dragged: threads would only delay it.
        if missing.len() > 1 {
            self.shapes.show_objects(&missing, renderer);
        }
        for object in missing {
            if let Some(shape) = self.shapes.load_object(object, renderer)
                && object.structure.is_none()
            {
                self.problem_finder
                    .set_model_box(&object.model, shape.minimum, shape.maximum);
            }
        }
    }

    /// Gives the renderer what it is missing. The track and the buildings are built on other threads, and
    /// `is_urgent` only waits for the track.
    pub fn draw(&mut self, is_urgent: bool, viewer: DVec3, renderer: &mut Renderer) {
        self.load_models(renderer);
        let RouteContent { scenery, .. } = self.document.content();
        let version = Version {
            survey: Arc::clone(&self.survey),
            scenery: Arc::clone(scenery),
        };
        let (metres_per_point, focus) = if self.is_testing() {
            (0.0, viewer)
        } else {
            let viewpoint = &self.view.viewpoint;
            (viewpoint.metres_per_point, viewpoint.centre)
        };
        let viewer = GroundViewer {
            position: viewer,
            metres_per_point,
            focus: DVec2::new(focus.x, focus.z),
        };
        self.drawing
            .update(&version, &viewer, is_urgent, &mut self.shapes, renderer);
        // It moves together with the track.
        if let Some(shown) = self.drawing.shown() {
            // Every frame, to receive the tiles that are ready.
            self.ground.update(
                [
                    &terrain_directory(&self.folder),
                    &self.folders.route.join("roads.ron"),
                ],
                &FollowedTrack {
                    survey: &shown.survey,
                    slope_degrees: shown.scenery.earthworks.slope_degrees,
                    scenery: &shown.scenery,
                },
                // Reading the layers again does not write any terrain.
                self.import
                    .as_ref()
                    .is_some_and(|job| !job.is_finished && !job.is_offline),
                &viewer,
                renderer,
            );
            if let Some(track) = self.ground.ground_track() {
                self.layers.follow_track(track);
            }
        }
        self.layers.follow_saved_ground(&self.ground.saved_ground);
        self.buildings.update(
            buildings::Version {
                scenery: Arc::clone(&self.document.content().scenery),
                layers: self.layers.clone(),
                survey: Arc::clone(&self.survey),
                layers_revision: self.layers_revision,
            },
            &self.ground,
            &viewer,
            renderer,
        );
    }

    pub fn is_loading_ground(&self) -> bool {
        self.ground.is_loading()
    }

    /// The track on the screen is not the last version yet.
    pub fn is_drawing(&self) -> bool {
        self.drawing.is_running()
    }

    /// The buildings near the place looked at are not those of the last version yet.
    pub fn is_busy(&self) -> bool {
        self.buildings.is_busy()
    }

    pub fn grass(&self) -> Option<(&Terrain, &GrassField)> {
        self.ground.grass()
    }

    /// The clock of the wind: no trip gives the time here.
    pub fn seconds_open(&self) -> f64 {
        self.opened_at.elapsed().as_secs_f64()
    }

    /// The placed objects and the furniture of the platforms, to be drawn with the trains.
    pub fn object_instances(&self) -> impl Iterator<Item = ModelInstance> {
        let content = self.document.content();
        let objects = self.shown_objects().map(move |(object, shape)| {
            object_instance(object, shape, |position| {
                elements::ground_height(content, &self.layers, position)
            })
        });
        objects.chain(self.drawing.furniture.instances.iter().cloned())
    }
}

impl NewRoute {
    fn content(&self) -> RouteContent {
        let [latitude, longitude] = self.central_position;
        RouteContent {
            route: Arc::new(RouteFile {
                version: RouteFile::VERSION,
                name: self.name.trim().to_owned(),
                projection: Projection {
                    central_latitude_degrees: latitude,
                    central_longitude_degrees: longitude,
                },
                utc_offset_hours: self.utc_offset_hours,
                has_summer_time: self.has_summer_time,
                line_voltage_volts: default_line_voltage_volts(),
                sources: Vec::new(),
            }),
            track: Arc::new(TrackFile {
                version: TrackFile::VERSION,
                segments: Vec::new(),
                nodes: Vec::new(),
                speed_limits: Vec::new(),
                platforms: Vec::new(),
                structures: Vec::new(),
                signals: Vec::new(),
                signs: Vec::new(),
            }),
            scenery: Arc::new(SceneryFile::empty()),
            yard: Arc::new(YardFile::empty()),
        }
    }
}

fn has_same_terrain_layers(first: &SceneryFile, second: &SceneryFile) -> bool {
    are_same(&first.terrain_layers, &second.terrain_layers)
        && first.terrain_groups == second.terrain_groups
}

fn are_same<T>(first: &[Arc<T>], second: &[Arc<T>]) -> bool {
    if std::ptr::eq(first, second) {
        return true;
    }
    first.len() == second.len()
        && first
            .iter()
            .zip(second)
            .all(|(first, second)| Arc::ptr_eq(first, second))
}

fn is_same_projection(first: &Projection, second: &Projection) -> bool {
    first.central_latitude_degrees == second.central_latitude_degrees
        && first.central_longitude_degrees == second.central_longitude_degrees
}
