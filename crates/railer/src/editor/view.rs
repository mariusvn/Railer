//! Where the author looks at the route from, what the interface of the editor shows, and what it can
//! ask for. The control API changes the same values.

use std::collections::BTreeSet;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::Instant;

use anyhow::Context;
use egui::{Pos2, Rect, Vec2, vec2};
use glam::{DQuat, DVec2, DVec3};
use railer_sim::format::terrain_layers::{TerrainGroupId, TerrainLayer};
use railer_sim::format::track::{LayoutElement, ProfileElement, SegmentId};
use serde::{Deserialize, Serialize};

use super::commands::EditCommand;
use super::elements::{ElementId, Pointer};
use super::import::{ImportJob, ImportPlan};
use super::layers::Layers;
use super::problems::Problem;
use super::storage;
use super::survey::{Survey, plan};
use super::test_drive::TestDriveRequest;
use super::workspace::{ImportRequest, LayerDisplay};
use super::{ApplyRequest, Editor, NewRoute};
use crate::game::GameState;
use crate::renderer::{MapView, Renderer};
use crate::scene::Camera;

/// Narrow, so that heights hardly move what is seen from above.
pub const TOP_FIELD_OF_VIEW: f32 = 10_f32.to_radians();
/// Also that of the views of a train.
pub const USUAL_FIELD_OF_VIEW: f32 = 60_f32.to_radians();
pub const SCALES: RangeInclusive<f64> = 0.06..=60.0;
/// When something is shown from close enough to work on it, in metres per point.
const WORKING_SCALE: f64 = 0.4;
const LARGEST_TILTED_SCALE: f64 = 0.6;
const DEFAULT_TILT: f64 = 0.42;
const TILTS: RangeInclusive<f64> = 0.05..=1.5;
/// The 3D view looks a little across the track.
const HEADING_OFFSET: f64 = 0.45;
const RADIANS_PER_POINT: f64 = 0.005;
/// Nothing closer to the camera is drawn over the image, in metres.
const NEAREST_DEPTH: f64 = 0.5;
/// Beyond, the 3D view shows no overlay, in metres.
const FARTHEST_OVERLAY: f64 = 4000.0;
/// Around what is framed, in points.
const FRAMING_MARGIN: f32 = 60.0;
/// Of a point shown in the middle of the view, in metres.
const LEAST_FRAMED_SIZE: f64 = 40.0;
/// Further than this, in points, the view jumps instead of moving.
const LARGEST_MOVEMENT: f64 = 300.0;
const NEW_ROUTE_FOLDER: &str = "new_route";

#[derive(Clone, Copy, PartialEq)]
pub struct Viewpoint {
    /// World position in the middle of the view.
    pub centre: DVec3,
    /// In the middle of the view.
    pub metres_per_point: f64,
    pub is_tilted: bool,
    /// Radians, clockwise from north. The view from above always has north at the top.
    pub heading: f64,
    /// Radians below the horizon, in the 3D view.
    pub tilt: f64,
}

impl Default for Viewpoint {
    fn default() -> Self {
        Self {
            centre: DVec3::ZERO,
            metres_per_point: 1.0,
            is_tilted: false,
            heading: 0.0,
            tilt: DEFAULT_TILT,
        }
    }
}

impl Viewpoint {
    pub fn set_scale(&mut self, metres_per_point: f64) {
        self.metres_per_point = metres_per_point.clamp(*SCALES.start(), *SCALES.end());
    }

    /// `track_heading` is that of the track in the middle of the view.
    pub fn set_tilted(&mut self, is_tilted: bool, track_heading: Option<f64>) {
        if is_tilted && !self.is_tilted {
            self.heading = track_heading.unwrap_or(HEADING_OFFSET) - HEADING_OFFSET;
            self.metres_per_point = self.metres_per_point.min(LARGEST_TILTED_SCALE);
        }
        self.is_tilted = is_tilted;
    }

    pub fn orbit(&mut self, movement: Vec2) {
        self.heading = (self.heading + f64::from(movement.x) * RADIANS_PER_POINT).rem_euclid(TAU);
        self.set_tilt(self.tilt + f64::from(movement.y) * RADIANS_PER_POINT);
    }

    pub fn set_tilt(&mut self, radians: f64) {
        self.tilt = radians.clamp(*TILTS.start(), *TILTS.end());
    }

    /// What was at `from` on the screen comes to `to`.
    pub fn pan(&mut self, frame: &ViewFrame, from: Pos2, to: Pos2) {
        if let Some((from, to)) = frame.ground(from).zip(frame.ground(to)) {
            let movement = from - to;
            self.centre += DVec3::new(movement.x, 0.0, -movement.y);
        }
    }

    /// The place under the pointer stays there.
    pub fn zoom(&mut self, frame: &ViewFrame, factor: f64, pointer: Pos2) {
        self.set_scale(self.metres_per_point * factor);
        let zoomed = ViewFrame {
            viewpoint: *self,
            ..*frame
        }
        .placed();
        if let Some((before, after)) = frame.ground(pointer).zip(zoomed.ground(pointer)) {
            let movement = before - after;
            self.centre += DVec3::new(movement.x, 0.0, -movement.y);
        }
    }

    /// Shows all these places at once.
    pub fn frame(&mut self, places: impl IntoIterator<Item = DVec3>, view: Vec2) {
        let (mut minimum, mut maximum) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        for place in places {
            minimum = minimum.min(place);
            maximum = maximum.max(place);
        }
        if !minimum.is_finite() {
            return;
        }
        self.centre = minimum.midpoint(maximum);
        let size = (maximum - minimum).max(DVec3::splat(LEAST_FRAMED_SIZE));
        let room = (view - Vec2::splat(2.0 * FRAMING_MARGIN)).max(Vec2::splat(1.0));
        self.set_scale((size.x / f64::from(room.x)).max(size.z / f64::from(room.y)));
    }
}

/// A box on the plan: `x` east, `y` north.
#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub minimum: DVec2,
    pub maximum: DVec2,
}

impl Bounds {
    pub fn around(places: impl IntoIterator<Item = DVec2>) -> Self {
        let empty = Self {
            minimum: DVec2::INFINITY,
            maximum: DVec2::NEG_INFINITY,
        };
        places.into_iter().fold(empty, |bounds, place| Self {
            minimum: bounds.minimum.min(place),
            maximum: bounds.maximum.max(place),
        })
    }

    pub fn expanded(self, margin: f64) -> Self {
        Self {
            minimum: self.minimum - margin,
            maximum: self.maximum + margin,
        }
    }

    pub fn touches(&self, other: &Self) -> bool {
        self.minimum.cmple(other.maximum).all() && self.maximum.cmpge(other.minimum).all()
    }

    pub fn contains(&self, place: DVec2) -> bool {
        place.cmpge(self.minimum).all() && place.cmple(self.maximum).all()
    }

    /// Zero inside.
    pub fn distance_to(&self, place: DVec2) -> f64 {
        place.distance(place.max(self.minimum).min(self.maximum))
    }
}

/// The way from the world to the screen, for one size of the screen. The renderer fills the whole
/// screen, and `view` is the part of it that the panels leave.
#[derive(Clone, Copy, PartialEq)]
pub struct ViewFrame {
    pub viewpoint: Viewpoint,
    pub view: Rect,
    pub camera: Camera,
    orientation: DQuat,
    screen: Rect,
    /// Points on the screen for one metre, one metre away.
    focal_length: f64,
}

impl ViewFrame {
    pub fn new(viewpoint: Viewpoint, screen: Rect, view: Rect) -> Self {
        let (vertical_field_of_view, yaw, pitch) = if viewpoint.is_tilted {
            (USUAL_FIELD_OF_VIEW, -viewpoint.heading, -viewpoint.tilt)
        } else {
            (TOP_FIELD_OF_VIEW, 0.0, -FRAC_PI_2)
        };
        let camera = Camera {
            position: DVec3::ZERO,
            yaw: yaw as f32,
            pitch: pitch as f32,
            vertical_field_of_view,
        };
        let half_height = f64::from(screen.height()) / 2.0;
        Self {
            viewpoint,
            view,
            camera,
            orientation: camera.orientation().as_dquat().normalize(),
            screen,
            focal_length: half_height / f64::from(vertical_field_of_view / 2.0).tan(),
        }
        .placed()
    }

    /// With the camera where the viewpoint wants it.
    fn placed(mut self) -> Self {
        let distance = self.viewpoint.metres_per_point * self.focal_length;
        self.camera.position =
            self.viewpoint.centre - self.direction(self.view.center()) * distance;
        self
    }

    /// Towards a point of the screen, one metre long along the axis of the camera.
    fn direction(&self, point: Pos2) -> DVec3 {
        let offset = point - self.screen.center();
        self.orientation
            * DVec3::new(
                f64::from(offset.x) / self.focal_length,
                -f64::from(offset.y) / self.focal_length,
                -1.0,
            )
    }

    /// X to the right, Y up, and Z towards the viewer.
    fn seen_from_camera(&self, position: DVec3) -> DVec3 {
        self.orientation.conjugate() * (position - self.camera.position)
    }

    fn on_screen(&self, seen: DVec3) -> Pos2 {
        let scale = self.focal_length / -seen.z;
        self.screen.center() + vec2((seen.x * scale) as f32, (-seen.y * scale) as f32)
    }

    /// Nothing behind the camera.
    pub fn project(&self, position: DVec3) -> Option<Pos2> {
        let seen = self.seen_from_camera(position);
        (-seen.z > NEAREST_DEPTH).then(|| self.on_screen(seen))
    }

    /// The visible parts of a line that goes through these places, cut where it passes behind the
    /// camera.
    pub fn project_line(
        &self,
        places: impl IntoIterator<Item = DVec3>,
    ) -> impl Iterator<Item = [Pos2; 2]> {
        let mut seen_places = places
            .into_iter()
            .map(move |place| self.seen_from_camera(place));
        let mut previous = seen_places.next();
        seen_places.filter_map(move |mut end| {
            let mut start = previous.replace(end)?;
            let (start_depth, end_depth) = (-start.z, -end.z);
            if start_depth <= NEAREST_DEPTH && end_depth <= NEAREST_DEPTH {
                return None;
            }
            let crossing = || {
                let share = (NEAREST_DEPTH - start_depth) / (end_depth - start_depth);
                start.lerp(end, share)
            };
            if start_depth < NEAREST_DEPTH {
                start = crossing();
            } else if end_depth < NEAREST_DEPTH {
                end = crossing();
            }
            Some([self.on_screen(start), self.on_screen(end)])
        })
    }

    /// The same projection, for the lines that the renderer draws.
    pub fn map_view(&self) -> MapView {
        MapView {
            camera: self.camera.position,
            camera_axes: DVec3::AXES.map(|axis| (self.orientation * axis).as_vec3()),
            focal_length: self.focal_length as f32,
            nearest_depth: NEAREST_DEPTH as f32,
            screen_centre: self.screen.center(),
            area: self.view,
            is_tilted: self.viewpoint.is_tilted,
        }
    }

    /// Metres for one point of the screen, at the distance of this place.
    pub fn scale_at(&self, position: DVec3) -> f64 {
        (-self.seen_from_camera(position).z).max(NEAREST_DEPTH) / self.focal_length
    }

    /// For `Editor::pick`, with a radius in points.
    pub fn pointer(&self, point: Pos2, radius: f64) -> Pointer {
        Pointer::Ray {
            origin: self.camera.position.to_array(),
            direction: self.direction(point).to_array(),
            radius_degrees: (radius / self.focal_length).atan().to_degrees(),
        }
    }

    /// East and north of a point of the screen, on a horizontal plane.
    pub fn at_height(&self, point: Pos2, height: f64) -> Option<DVec2> {
        let direction = self.direction(point);
        let distance = (height - self.camera.position.y) / direction.y;
        let farthest = 50.0 * self.viewpoint.metres_per_point * self.focal_length;
        (distance > 0.0 && distance < farthest)
            .then(|| plan(self.camera.position + direction * distance))
    }

    /// At the height of the middle of the view.
    pub fn ground(&self, point: Pos2) -> Option<DVec2> {
        self.at_height(point, self.viewpoint.centre.y)
    }

    /// What the view can show of the plan.
    pub fn visible_ground(&self) -> Bounds {
        let camera = plan(self.camera.position);
        let view = self.view;
        let corners = [
            view.left_top(),
            view.right_top(),
            view.right_bottom(),
            view.left_bottom(),
        ]
        .map(|corner| {
            if !self.viewpoint.is_tilted {
                return self.ground(corner).unwrap_or(camera);
            }
            let far_away = plan(self.direction(corner)).normalize_or_zero() * FARTHEST_OVERLAY;
            self.ground(corner)
                .filter(|place| place.distance(camera) < FARTHEST_OVERLAY)
                .unwrap_or(camera + far_away)
        });
        Bounds::around(corners).expanded(10.0 * self.viewpoint.metres_per_point)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Track,
    Profile,
    Terrain,
    Scenery,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    Select,
    Draw,
    Parallel,
    Switch,
    Cut,
    Signal,
    Sign,
    GradientPoint,
    Bridge,
    Tunnel,
    Object,
    Building,
    Platform,
    Vegetation,
    Catenary,
    TerrainRectangle,
    TerrainEllipse,
    TerrainPolygon,
    TerrainPath,
}

impl Mode {
    pub fn tools(self) -> &'static [Tool] {
        match self {
            Self::Track => &[
                Tool::Select,
                Tool::Draw,
                Tool::Parallel,
                Tool::Switch,
                Tool::Cut,
                Tool::Signal,
                Tool::Sign,
            ],
            Self::Profile => &[
                Tool::Select,
                Tool::GradientPoint,
                Tool::Bridge,
                Tool::Tunnel,
            ],
            Self::Terrain => &[
                Tool::Select,
                Tool::TerrainRectangle,
                Tool::TerrainEllipse,
                Tool::TerrainPolygon,
                Tool::TerrainPath,
            ],
            Self::Scenery => &[
                Tool::Select,
                Tool::Object,
                Tool::Building,
                Tool::Platform,
                Tool::Vegetation,
                Tool::Catenary,
            ],
        }
    }
}

/// Those opened with F1 to F4.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct EditorPanels {
    pub layers: bool,
    pub properties: bool,
    pub problems: bool,
    pub profile: bool,
}

/// Metres along the line shown by the profile.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ProfileDisplay {
    pub is_following: bool,
    pub start: f64,
    pub end: f64,
    /// The largest that fits when missing.
    pub vertical_scale: Option<u32>,
}

/// What is shown of the terrain layers, beside the selection.
#[derive(Clone, Debug, Serialize)]
pub struct TerrainDisplay {
    /// The effect whose settings are open, in the only selected layer.
    pub open_effect: Option<usize>,
    /// Of the path of the only selected layer.
    pub chosen_point: Option<usize>,
    pub closed_groups: BTreeSet<TerrainGroupId>,
    /// The map is seen from too far for the materials: painted places are drawn over the photo.
    pub shows_paint: bool,
}

impl Default for TerrainDisplay {
    fn default() -> Self {
        Self {
            open_effect: Some(0),
            chosen_point: None,
            closed_groups: BTreeSet::new(),
            shows_paint: true,
        }
    }
}

/// Opened over the rest.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorWindow {
    Menu,
    OpenRoute,
    /// The changes have to be saved or given up first.
    Leave(Destination),
    Import {
        /// The progress and the result of the last import, instead of the choice of an area.
        shows_result: bool,
    },
    TestDrive,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    Launcher,
    NewRoute,
    Route(String),
}

/// What the interface shows. A test drive leaves it as it is.
#[derive(Clone)]
pub struct EditorView {
    pub viewpoint: Viewpoint,
    /// Shows the selection, or the whole route without one. Only the interface knows the size of the
    /// view.
    pub must_frame: bool,
    pub mode: Mode,
    pub tool: Tool,
    pub panels: EditorPanels,
    /// The track is coloured by the height of the earth moved under it.
    pub shows_earth_moved: bool,
    /// The one whose details are shown.
    pub current_layer: Option<String>,
    pub profile: ProfileDisplay,
    pub terrain: TerrainDisplay,
    pub window: Option<EditorWindow>,
    /// Chosen in the list, until something else is selected or changed.
    pub shown_problem: Option<Problem>,
    /// What was just done.
    pub message: String,
    /// What was just refused, and why.
    pub failure: Option<String>,
    pub has_save_failed: bool,
    /// Tells this opening of a route from the others.
    pub opened_at: Instant,
}

impl Default for EditorView {
    fn default() -> Self {
        Self {
            viewpoint: Viewpoint::default(),
            must_frame: true,
            mode: Mode::Track,
            tool: Tool::Select,
            panels: EditorPanels {
                layers: true,
                properties: true,
                problems: true,
                profile: true,
            },
            shows_earth_moved: false,
            current_layer: None,
            profile: ProfileDisplay {
                is_following: true,
                start: 0.0,
                end: 1000.0,
                vertical_scale: None,
            },
            terrain: TerrainDisplay::default(),
            window: None,
            shown_problem: None,
            message: String::new(),
            failure: None,
            has_save_failed: false,
            opened_at: Instant::now(),
        }
    }
}

impl EditorView {
    pub fn choose_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.choose_tool(Tool::Select);
        self.panels.profile |= mode == Mode::Profile;
    }

    pub fn choose_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.message.clear();
        self.failure = None;
    }
}

/// What the interface asks for.
pub enum EditorAction {
    /// Sent first by each run of the interface, with the camera of the renderer.
    Show(Box<EditorView>, Camera),
    Apply(ApplyRequest),
    Undo,
    Redo,
    Save {
        overwrite: bool,
    },
    Recover {
        is_accepted: bool,
    },
    Select(Vec<ElementId>),
    ShowProblem(Box<Problem>),
    DisplayLayer(String, LayerDisplay),
    PlanImport(ImportRequest),
    /// The author has seen the servers it contacts.
    Import(ImportRequest),
    CancelImport,
    StartTest(TestDriveRequest),
    StopTest,
    Leave {
        destination: Destination,
        is_discarded: bool,
    },
}

/// What the interface reads.
impl Editor {
    /// Changes with the imported data.
    pub fn layers_revision(&self) -> u64 {
        self.layers_revision
    }

    pub fn survey(&self) -> &Arc<Survey> {
        &self.survey
    }

    pub fn layers(&self) -> &Layers {
        &self.layers
    }

    pub fn display(&self, layer: &str) -> LayerDisplay {
        self.workspace.display(layer)
    }

    pub fn selection(&self) -> &[ElementId] {
        &self.selection
    }

    /// The only selected element, when it is a terrain layer.
    pub fn selected_terrain_layer(&self) -> Option<&Arc<TerrainLayer>> {
        let [ElementId::Scenery(id)] = self.selection.as_slice() else {
            return None;
        };
        let layers = &self.content().scenery.terrain_layers;
        layers.iter().find(|layer| layer.id == *id)
    }

    pub fn undo_name(&self) -> Option<&str> {
        self.document.undo_name()
    }

    pub fn redo_name(&self) -> Option<&str> {
        self.document.redo_name()
    }

    pub fn import_plan(&self) -> Option<&ImportPlan> {
        self.import_plan.as_ref()
    }

    pub fn import_job(&self) -> Option<&ImportJob> {
        self.import.as_ref()
    }

    pub fn last_import(&self) -> Option<&ImportRequest> {
        self.workspace.import.as_ref()
    }

    pub fn is_testing(&self) -> bool {
        self.camera_before_test.is_some()
    }

    /// Seen from above, nothing changes on the screen until the author does something. In the 3D
    /// view, the wind moves the plants.
    pub fn is_still(&self) -> bool {
        !self.view.viewpoint.is_tilted
            && !self.ground.is_busy()
            && !self.is_drawing()
            && self.import.as_ref().is_none_or(|job| job.is_finished)
    }

    pub fn has_work_to_recover(&self) -> bool {
        self.recovery.is_some()
    }

    /// Nothing to look at yet.
    pub fn is_blank(&self) -> bool {
        self.content().is_empty() && self.layers.area.is_none()
    }

    pub fn show_problem(&mut self, problem: Problem) -> anyhow::Result<()> {
        self.select(vec![problem.element.clone()])?;
        self.view.viewpoint.centre = problem.position;
        self.view.viewpoint.set_scale(WORKING_SCALE);
        self.view.shown_problem = Some(problem);
        Ok(())
    }

    /// Returns what to tell the author.
    pub(super) fn select_from_interface(&mut self, elements: Vec<ElementId>) -> anyhow::Result<()> {
        self.view.shown_problem = None;
        if elements != self.selection {
            self.view.terrain.open_effect = Some(0);
            self.view.terrain.chosen_point = None;
        }
        self.select(elements)
    }

    pub(super) fn apply_and_select(&mut self, request: &ApplyRequest) -> anyhow::Result<String> {
        let outcome = self.apply(request)?;
        self.view.shown_problem = None;
        if !outcome.created.is_empty() {
            self.select_from_interface(outcome.created)?;
        } else if let Some(element) = request
            .commands
            .last()
            .and_then(|command| self.element_changed_by(command))
        {
            self.select(vec![element])?;
        }
        let name = self.document.undo_name().unwrap_or_default();
        Ok(match outcome.notes.as_slice() {
            [] => name.to_owned(),
            [note] => format!("{name}. {}", sentence(&note.text)),
            [note, others @ ..] => {
                for other in others {
                    log::info!("{}", other.text);
                }
                let first = sentence(&note.text);
                format!("{name}. {first} {} more in the log.", others.len())
            }
        })
    }

    /// Some elements are only known by their number, which a change gives to another one: the same
    /// place stays selected.
    fn element_changed_by(&self, command: &EditCommand) -> Option<ElementId> {
        let track = &self.content().track;
        let find_segment = |id: SegmentId| track.segments.iter().find(|known| known.id == id);
        match *command {
            EditCommand::SetStructure {
                segment,
                start_distance,
                end_distance,
                kind,
            } => {
                let middle = f64::midpoint(start_distance, end_distance);
                let index = track.structures.iter().position(|structure| {
                    structure.segment == segment
                        && Some(structure.kind) == kind
                        && (structure.start_distance..=structure.end_distance).contains(&middle)
                });
                Some(index.map_or(ElementId::Segment(segment), ElementId::Structure))
            }
            EditCommand::SetGradient {
                segment,
                start_distance,
                end_distance,
                ..
            } => {
                let lengths = find_segment(segment)?
                    .profile
                    .iter()
                    .map(ProfileElement::length);
                let middle = f64::midpoint(start_distance, end_distance);
                Some(ElementId::ProfileElement {
                    segment,
                    index: piece_at(lengths, middle),
                })
            }
            EditCommand::MoveTrackPoint {
                segment, distance, ..
            } if matches!(self.selection[..], [ElementId::LayoutElement { .. }]) => {
                let lengths = find_segment(segment)?
                    .layout
                    .iter()
                    .map(LayoutElement::length);
                Some(ElementId::LayoutElement {
                    segment,
                    index: piece_at(lengths, distance),
                })
            }
            _ => None,
        }
    }

    fn save_from_interface(&mut self, overwrite: bool) -> anyhow::Result<()> {
        let result = self.save(overwrite);
        self.view.has_save_failed = result.is_err();
        result
    }

    /// Another program wrote them since they were read. Saving is then refused.
    pub fn has_changed_files(&self) -> bool {
        storage::changed_files(&self.folders, &self.known_files)
            .is_ok_and(|files| !files.is_empty())
    }
}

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

/// Whether nothing of the previous image can be reused.
fn is_jump(previous: &Camera, next: &Camera, metres_per_point: f64) -> bool {
    let movement = plan(next.position).distance(plan(previous.position));
    previous.vertical_field_of_view != next.vertical_field_of_view
        || movement > LARGEST_MOVEMENT * metres_per_point
}

/// The number of the piece that holds a distance.
fn piece_at(lengths: impl Iterator<Item = f64>, distance: f64) -> usize {
    let mut last = 0;
    let mut end = 0.0;
    for (index, length) in lengths.enumerate() {
        last = index;
        end += length;
        if distance < end {
            break;
        }
    }
    last
}

/// The first name that no route has, saved or not.
fn free_folder() -> String {
    let is_free = |folder: &String| {
        let folders = storage::RouteFolders::new(folder);
        !folders.route.exists() && !folders.autosave.exists()
    };
    std::iter::once(NEW_ROUTE_FOLDER.to_owned())
        .chain((2..).map(|number| format!("{NEW_ROUTE_FOLDER}_{number}")))
        .find(is_free)
        .expect("there is always another number")
}

/// Errors start in lower case, to be put after others. Here they stand alone.
pub fn sentence(text: &str) -> String {
    let mut characters = text.chars();
    let mut sentence: String = characters
        .next()
        .map(|first| first.to_uppercase().collect())
        .unwrap_or_default();
    sentence.push_str(characters.as_str());
    if !sentence.ends_with(['.', '?', '!']) {
        sentence.push('.');
    }
    sentence
}

#[cfg(test)]
mod tests {
    use egui::pos2;

    use super::*;
    use crate::editor::survey::world;

    #[test]
    fn the_screen_and_the_world_agree_in_both_views() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));
        let view = Rect::from_min_max(pos2(300.0, 74.0), pos2(960.0, 499.0));
        for is_tilted in [false, true] {
            let mut viewpoint = Viewpoint {
                centre: world(DVec2::new(5200.0, -3100.0), 6.0),
                metres_per_point: 0.55,
                is_tilted,
                heading: 2.1,
                tilt: DEFAULT_TILT,
            };
            let frame = ViewFrame::new(viewpoint, screen, view);
            let centre = frame.project(viewpoint.centre).unwrap();
            assert!(centre.distance(view.center()) < 0.01, "{centre:?}");
            assert!((frame.scale_at(viewpoint.centre) - 0.55).abs() < 1e-3);

            // The same place stays under the pointer while zooming, and follows it while panning.
            let pointer = pos2(700.0, 400.0);
            let place = frame.ground(pointer).unwrap();
            viewpoint.zoom(&frame, 0.5, pointer);
            let zoomed = ViewFrame::new(viewpoint, screen, view);
            assert!(zoomed.ground(pointer).unwrap().distance(place) < 0.01);
            let destination = pos2(420.0, 300.0);
            viewpoint.pan(&zoomed, pointer, destination);
            let panned = ViewFrame::new(viewpoint, screen, view);
            assert!(panned.ground(destination).unwrap().distance(place) < 0.01);
        }
    }
}
