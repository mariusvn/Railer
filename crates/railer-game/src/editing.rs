//! What the route editor changes in the game: opening it, leaving it, and the test drives.

use std::collections::BTreeSet;
use std::iter;
use std::sync::Arc;

use anyhow::{Context, ensure};
use glam::DVec3;
use railer_editor::survey::plan;
use railer_editor::test_drive::{TestDrive, TestDriveRequest};
use railer_editor::view::{Destination, EditorAction, EditorWindow, USUAL_FIELD_OF_VIEW, sentence};
use railer_editor::{Editor, NewRoute, RouteFolders};
use railer_play::cameras::View;
use railer_play::passengers::PlatformGround;
use railer_play::platform_furniture::PlatformFurniture;
use railer_play::scenery_objects::ObjectShapes;
use railer_play::sound_state::SoundState;
use railer_play::trip_request::{DEFAULT_START_TIME, parse_clock_time};
use railer_renderer::scene::Camera;
use railer_renderer::{Renderer, StaticMeshGroup};
use railer_scenery::terrain::Terrain;
use railer_sim::format::track::SegmentId;
use railer_sim::format::yard::YardFile;
use railer_sim::world::World;

use crate::driving::LeverMemory;
use crate::game::{GameState, LoadedRoute, Screen, TestRoads};
use crate::loading::track_points;

/// Further than this, in points, the view jumps instead of moving.
const LARGEST_MOVEMENT: f64 = 300.0;
const NEW_ROUTE_FOLDER: &str = "new_route";

/// What was refused stays written until something else is done.
impl GameState {
    pub fn act_in_editor(&mut self, action: EditorAction, renderer: &mut Renderer) {
        // Leaving asks a question first, which repeats why saving failed.
        let keeps_message = matches!(action, EditorAction::Show(..) | EditorAction::Leave { .. });
        let result = self.perform_in_editor(action, renderer);
        let Some(editor) = &mut self.editor else {
            if let Err(error) = result {
                log::warn!("{error:#}");
            }
            return;
        };
        match result {
            Ok(_) if keeps_message => {}
            Ok(message) => {
                editor.view.message = message;
                editor.view.failure = None;
            }
            Err(error) => editor.view.failure = Some(sentence(&format!("{error:#}"))),
        }
    }

    /// Returns what to tell the author, if anything.
    fn perform_in_editor(
        &mut self,
        action: EditorAction,
        renderer: &mut Renderer,
    ) -> anyhow::Result<String> {
        let editor = self.editor.as_mut().context("no route is being edited")?;
        let nothing = String::new();
        match action {
            EditorAction::Show(view, camera) => {
                let scale = view.viewpoint.metres_per_point;
                if is_jump(&self.scene.camera, &camera, scale) {
                    self.scene.camera_cut_count = self.scene.camera_cut_count.wrapping_add(1);
                }
                editor.view = *view;
                self.scene.camera = camera;
                Ok(nothing)
            }
            EditorAction::Apply(request) => editor.apply_and_select(&request),
            EditorAction::Undo => Ok(format!("Undone: {}", editor.undo()?)),
            EditorAction::Redo => Ok(format!("Redone: {}", editor.redo()?)),
            EditorAction::Save { overwrite } => {
                editor.save_from_interface(overwrite).map(|()| nothing)
            }
            EditorAction::Recover { is_accepted } => editor.recover(is_accepted).map(|()| nothing),
            EditorAction::Select(elements) => {
                editor.select_from_interface(elements).map(|()| nothing)
            }
            EditorAction::ShowProblem(problem) => editor.show_problem(*problem).map(|()| nothing),
            EditorAction::DisplayLayer(layer, display) => {
                editor.display_layer(&layer, display).map(|()| nothing)
            }
            EditorAction::PlanImport(request) => editor.plan_import(request).map(|_| nothing),
            EditorAction::Import(request) => {
                let number = editor.plan_import(request)?.number;
                editor.confirm_import(number)?;
                editor.view.window = Some(EditorWindow::Import { shows_result: true });
                Ok(nothing)
            }
            EditorAction::CancelImport => editor.cancel_import().map(|()| nothing),
            EditorAction::StartTest(request) => {
                editor.view.window = None;
                self.start_test_drive(&request, renderer).map(|()| nothing)
            }
            EditorAction::StopTest => self.stop_test_drive().map(|()| nothing),
            EditorAction::Leave {
                destination,
                is_discarded,
            } => self
                .leave_editor(destination, is_discarded, renderer)
                .map(|()| nothing),
        }
    }

    /// Asks first when changes would be lost.
    fn leave_editor(
        &mut self,
        destination: Destination,
        is_discarded: bool,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        let editor = self.editor.as_mut().context("no route is being edited")?;
        if !is_discarded && !editor.is_saved() {
            editor.view.window = Some(EditorWindow::Leave(destination));
            return Ok(());
        }
        match &destination {
            Destination::Launcher => return self.close_editor(true, renderer),
            // The one being edited stays open when the other cannot be read.
            Destination::Route(folder) => drop(Editor::open(folder, None)?),
            Destination::NewRoute => {}
        }
        self.close_editor(true, renderer)?;
        match destination {
            Destination::Route(folder) => self.open_editor(&folder, None, renderer),
            _ => {
                let new_route = NewRoute {
                    name: "New route".to_owned(),
                    central_position: [0.0; 2],
                    utc_offset_hours: 0.0,
                    has_summer_time: false,
                };
                self.open_editor(&free_folder(), Some(new_route), renderer)
            }
        }
    }
}

/// Changes of the game as a whole.
impl GameState {
    pub fn open_editor(
        &mut self,
        folder: &str,
        new_route: Option<NewRoute>,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        ensure!(
            self.screen != Screen::Loading,
            "a trip is loading: wait for its end"
        );
        ensure!(
            self.editor.as_ref().is_none_or(Editor::is_saved),
            "the route being edited has unsaved changes: save it, or close it without saving"
        );
        self.show_editor(Editor::open(folder, new_route)?, renderer);
        Ok(())
    }

    /// `editor` was just opened. Its track and its ground arrive during the next frames.
    pub fn show_editor(&mut self, editor: Editor, renderer: &mut Renderer) {
        self.leave_train();
        let first_pose = editor
            .survey()
            .file
            .segments
            .first()
            .and_then(|segment| editor.survey().pose(segment.id, 0.0));
        if let Some(pose) = first_pose {
            self.scene.camera.position = pose.position - pose.forward() * 40.0 + DVec3::Y * 20.0;
            self.scene.camera.look_at(pose.position);
        }
        self.cameras.select(View::Free);
        self.cameras.cut();
        self.editor = Some(editor);
        self.screen = Screen::Editor;
        // Of the last trip, or of the route that was edited before.
        renderer.clear_static_meshes(StaticMeshGroup::Track);
        self.draw_editor(false, renderer);
    }

    pub fn close_editor(
        &mut self,
        is_discarded: bool,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        let editor = self.editor.as_mut().context("no route is being edited")?;
        editor.close(is_discarded)?;
        self.leave_train();
        self.editor = None;
        renderer.clear_all_static_meshes();
        renderer.clear_terrain();
        self.screen = Screen::Launcher;
        Ok(())
    }

    /// Runs once per frame.
    pub fn update_editor(&mut self, renderer: &mut Renderer) {
        match &self.test_roads {
            TestRoads::None => {}
            // The ground of the editor may not be read yet.
            TestRoads::Wanted => {
                if let Some(roads) = self.editor.as_ref().and_then(Editor::survey_roads) {
                    self.test_roads = TestRoads::Coming(roads);
                }
            }
            TestRoads::Coming(roads) => {
                if let Ok((network, car_parks)) = roads.try_recv() {
                    self.test_roads = TestRoads::None;
                    let road_cars = &mut self.simulation.road_cars;
                    road_cars.set_network(Some(Arc::new(network)), Some(Arc::new(car_parks)));
                }
            }
        }
        if let Some(editor) = &mut self.editor {
            editor.update();
            self.draw_editor(false, renderer);
        }
    }

    pub fn draw_editor(&mut self, is_urgent: bool, renderer: &mut Renderer) {
        if let Some(editor) = &mut self.editor {
            editor.draw(is_urgent, self.scene.camera.position, renderer);
        }
    }

    /// On the route as it is now, saved or not.
    pub fn start_test_drive(
        &mut self,
        request: &TestDriveRequest,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        let editor = self.editor.as_mut().context("no route is being edited")?;
        let test = TestDrive::prepare(editor.content(), request)?;
        let standing_vehicles = test.standing_consists.values().flatten();
        for vehicle in test.vehicles.iter().chain(standing_vehicles) {
            self.simulation.load_model(&vehicle.files, renderer);
        }
        let platform_grounds: Arc<[PlatformGround]> = editor.survey_platforms(&test.track).into();
        let mut yard = YardFile::clone(&editor.content().yard);
        let folder = editor.folder.clone();
        let points = track_points(&test.track);
        let camera = self.scene.camera;
        self.leave_train();
        self.simulation.world = World::new(test.track);
        self.simulation.world.start_seconds = parse_clock_time(DEFAULT_START_TIME).unwrap_or(0.0);
        self.simulation
            .start_trip_at(test.trip, test.front_distance, &test.vehicles)?;
        self.loaded_route = Some(LoadedRoute {
            folder,
            track_points: points,
            terrain: Terrain::default(),
            objects: Vec::new(),
            shapes: ObjectShapes::default(),
            furniture: PlatformFurniture::default(),
            platform_grounds: Arc::clone(&platform_grounds),
            platforms: BTreeSet::new(),
            streaming: None,
            late_models: None,
        });
        self.simulation
            .passengers
            .change(|people| people.restart(platform_grounds));
        // The test may start in the middle of the yard.
        if let Some(train) = self.simulation.player_train() {
            let front = train.front_distance();
            let taken = train.body_path();
            let taken = taken.segments_between(front - train.length(), front);
            let taken: Vec<SegmentId> = taken.map(|(step, _)| step.segment).collect();
            let sidings = &yard.sidings;
            yard.standing_trains.retain(|entry| {
                let mut sidings = sidings.iter();
                let siding = sidings.find(|siding| siding.id == entry.siding);
                siding.is_some_and(|siding| !taken.contains(&siding.segment))
            });
        }
        self.simulation
            .place_standing_trains(&yard, &test.standing_consists);
        self.simulation.restart_yard_staff();
        if let Some(editor) = &mut self.editor {
            editor.begin_test(camera);
            self.test_roads = TestRoads::Wanted;
        }
        self.draw_editor(true, renderer);
        self.cameras.select(View::Cab);
        self.cameras.cut();
        self.screen = Screen::Driving;
        Ok(())
    }

    /// Back to the same view and the same selection.
    pub fn stop_test_drive(&mut self) -> anyhow::Result<()> {
        let camera = self
            .editor
            .as_mut()
            .and_then(Editor::end_test)
            .context("no test drive is running")?;
        self.leave_train();
        self.scene.camera = camera;
        self.cameras.select(View::Free);
        self.cameras.cut();
        self.screen = Screen::Editor;
        Ok(())
    }

    /// The route of a trip is read again after the editor: it may have changed.
    fn leave_train(&mut self) {
        self.restore_after_photo();
        self.leave_company();
        // The top view of the editor uses a narrow one.
        self.scene.camera.vertical_field_of_view = USUAL_FIELD_OF_VIEW;
        self.simulation.remove_all_trains();
        // The editor shows the same world, without anybody in it.
        self.simulation
            .passengers
            .change(|people| people.restart(Arc::new([])));
        self.simulation.road_cars.set_network(None, None);
        self.test_roads = TestRoads::None;
        self.current_trip = None;
        self.cab_fade = None;
        self.loaded_route = None;
        self.levers = LeverMemory::default();
        self.input.release_scripts();
        self.sound = SoundState::default();
    }
}

/// Whether nothing of the previous image can be reused.
fn is_jump(previous: &Camera, next: &Camera, metres_per_point: f64) -> bool {
    let movement = plan(next.position).distance(plan(previous.position));
    previous.vertical_field_of_view != next.vertical_field_of_view
        || movement > LARGEST_MOVEMENT * metres_per_point
}

/// The first name that no route has, saved or not.
fn free_folder() -> String {
    let is_free = |folder: &String| {
        let folders = RouteFolders::new(folder);
        !folders.route.exists() && !folders.autosave.exists()
    };
    iter::once(NEW_ROUTE_FOLDER.to_owned())
        .chain((2..).map(|number| format!("{NEW_ROUTE_FOLDER}_{number}")))
        .find(is_free)
        .expect("there is always another number")
}
