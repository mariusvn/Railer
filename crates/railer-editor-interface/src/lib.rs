//! The route editor. Mockups: docs/ui-mockups/editor.html and editor-import.html.

mod colours;
mod comparison;
mod dialogs;
mod fields;
#[cfg(test)]
mod gesture_tests;
mod import_window;
mod layers_panel;
mod line_mesh;
mod map;
mod map_painting;
mod marks;
mod missing_structures;
mod names;
mod outline_grid;
mod path_profile;
mod problems_panel;
mod profile;
mod profile_view;
mod properties;
mod scenery_properties;
mod signal_properties;
mod status;
mod structure_properties;
mod terrain_list;
mod terrain_map;
mod terrain_properties;
mod test_drive;
mod tool_row;
mod top_bar;
mod track_properties;
mod yard_properties;

use egui::{
    Align2, Color32, Context, CornerRadius, Key, Modifiers, Popup, Rect, Sense, Stroke, StrokeKind,
    Ui, pos2, vec2,
};
use railer_sim::format::track::{NodeKind, SegmentId};

use dialogs::show_dialog;
use fields::{FieldEdit, take_dragged_number};
use import_window::{ImportForm, first_source_file, show_import_window};
use layers_panel::show_layers;
use map::MapState;
use map_painting::{KeptLines, paint_map};
use missing_structures::MissingStructures;
use path_profile::PathProfile;
use problems_panel::{measure_problems, show_problems};
use profile_view::ProfileState;
use properties::show_properties;
use railer_editor::commands::EditCommand;
use railer_editor::elements::ElementId;
use railer_editor::overlay::{ElementShape, Overlay, SegmentLine};
use railer_editor::problems::Problem;
use railer_editor::survey::plan;
use railer_editor::view::{
    Destination, EditorAction, EditorView, EditorWindow, Mode, Tool, ViewFrame,
};
use railer_editor::{ApplyRequest, Editor};
use railer_play::catalogue::Catalogue;
use railer_renderer::MapLines;
use railer_renderer::scene::Camera;
use railer_widgets::style::DARK;
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, PRIMARY_BUTTON_WIDTH, show_button, show_caption, show_text,
};
use status::{Geography, show_status};
use terrain_list::{LayerAction, TerrainList};
use test_drive::TestChoice;
pub use test_drive::show_test_bar;
use tool_row::{describe_tool, show_tool_row};
use top_bar::{MODES, show_top_bar};

/// In the order of `MODES`. F9 starts the test drive.
const MODE_KEYS: [Key; MODES.len()] = [Key::F5, Key::F6, Key::F7, Key::F8, Key::F10];

pub const BAR_HEIGHT: f32 = 37.0;
pub const BAR_PADDING: f32 = 10.0;
pub const BUTTON_SPACING: f32 = 4.0;
pub const GROUP_SPACING: f32 = 12.0;

const LAYERS_WIDTH: f32 = 300.0;
/// Of the layers of the map, below the terrain layers.
const MAP_LAYERS_HEIGHT: f32 = 236.0;
const RIGHT_WIDTH: f32 = 320.0;
const PROFILE_HEIGHT: f32 = 208.0;
/// On a small screen.
const LOW_PROFILE_HEIGHT: f32 = 184.0;
const LOW_SCREEN_HEIGHT: f32 = 800.0;
/// Shares of the height between the bars.
const TALL_PROFILE_SHARE: f32 = 0.52;
const PROBLEMS_SHARE: f32 = 0.42;
/// Gestures of the control API are small numbers: they never meet those of the mouse.
const FIRST_GESTURE: u64 = 1 << 32;

/// What the panels read, and what they ask for, during one run of the interface.
pub struct EditorRun<'a> {
    pub editor: &'a Editor,
    pub overlay: &'a Overlay,
    pub catalogue: &'a Catalogue,
    /// For a route that never imported anything.
    pub source_file: &'a str,
    /// Sent back to the editor at the end.
    pub view: EditorView,
    pub asks_to_overwrite: bool,
    pub actions: Vec<EditorAction>,
}

impl EditorRun<'_> {
    pub fn apply(&mut self, command: EditCommand) {
        self.apply_all(vec![command]);
    }

    /// In a single undo step.
    pub fn apply_all(&mut self, commands: Vec<EditCommand>) {
        // The last one says the most: the others make room for it.
        let Some(last) = commands.last() else {
            return;
        };
        self.actions.push(EditorAction::Apply(ApplyRequest {
            name: Some(last.name()),
            commands,
            gesture: None,
        }));
    }

    /// A step of a drag, which replaces the previous one.
    pub fn drag(&mut self, gesture: u64, command: EditCommand) {
        self.actions.push(EditorAction::Apply(ApplyRequest {
            commands: vec![command],
            name: None,
            gesture: Some(gesture),
        }));
    }

    pub fn select(&mut self, elements: Vec<ElementId>) {
        self.actions.push(EditorAction::Select(elements));
    }

    /// `is_added` keeps the selection, and takes out of it what was already there.
    fn select_with(&mut self, element: Option<ElementId>, is_added: bool) {
        if !is_added {
            return self.select(element.into_iter().collect());
        }
        let Some(element) = element else {
            return;
        };
        let mut selection = self.editor.selection().to_vec();
        if let Some(index) = selection.iter().position(|known| *known == element) {
            selection.remove(index);
        } else {
            selection.push(element);
        }
        self.select(selection);
    }

    /// Where an element is along its segment.
    pub fn track_range(&self, element: &ElementId) -> Option<(SegmentId, f64, f64)> {
        match self.overlay.shape(self.editor, element)? {
            ElementShape::Track {
                segment,
                start,
                end,
            } => Some((segment, start, end)),
            _ => None,
        }
    }

    /// The kilometre point of an element, or nothing without a line.
    fn place_text(&self, element: &ElementId) -> String {
        let place = if let Some((segment, start, end)) = self.track_range(element) {
            let line = self.overlay.line(segment);
            line.map(|line| (line, f64::midpoint(start, end)))
        } else {
            let places = self.overlay.places_of(self.editor, element);
            let position = places.first().map(|&place| plan(place));
            position.and_then(|position| {
                let (line, distance, _) = self.overlay.nearest_line(position)?;
                Some((line, distance))
            })
        };
        place.map_or_else(String::new, |(line, distance): (&SegmentLine, f64)| {
            line.place_text(distance)
        })
    }

    /// Pieces of a segment, joints and imported features only go with the rest.
    pub fn can_delete(&self) -> bool {
        let nodes = &self.editor.content().track.nodes;
        let selection = self.editor.selection();
        !selection.is_empty()
            && selection.iter().all(|element| match element {
                ElementId::Segment(_)
                | ElementId::Platform(_)
                | ElementId::Siding(_)
                | ElementId::Signal(_)
                | ElementId::Sign(_)
                | ElementId::Structure(_)
                | ElementId::Scenery(_)
                | ElementId::TerrainGroup(_) => true,
                ElementId::Node(id) => nodes
                    .iter()
                    .any(|node| node.id == *id && matches!(node.kind, NodeKind::Switch { .. })),
                _ => false,
            })
    }

    pub fn delete_selection(&mut self) {
        if self.can_delete() {
            let elements = self.editor.selection().to_vec();
            self.apply(EditCommand::Delete { elements });
        }
    }

    /// The line with the most tracks, so that sidings of other lines stay out. All of them when the
    /// source names no line.
    pub fn lay_from_sources(&mut self) {
        let Some((_, features)) = self.editor.layers().track_source() else {
            return;
        };
        let codes: Vec<&str> = features
            .tracks
            .iter()
            .filter_map(|track| track.line.as_deref())
            .collect();
        let count = |code: &str| codes.iter().filter(|known| **known == code).count();
        let line = codes.iter().max_by_key(|code| count(code));
        let line = line.map(|code| (*code).to_owned());
        self.apply(EditCommand::LayFromSources { line });
    }

    pub fn save(&mut self) {
        if self.editor.has_changed_files() {
            self.asks_to_overwrite = true;
        } else {
            self.actions.push(EditorAction::Save { overwrite: false });
        }
    }

    pub fn open_import(&mut self) {
        let is_running = self
            .editor
            .import_job()
            .is_some_and(|job| !job.is_finished && !job.is_offline);
        self.view.window = Some(EditorWindow::Import {
            shows_result: is_running,
        });
    }

    fn toggle_window(&mut self, window: EditorWindow) {
        let is_open = self.view.window.as_ref() == Some(&window);
        self.view.window = (!is_open).then_some(window);
    }

    fn leave(&mut self, destination: Destination) {
        self.view.window = None;
        self.actions.push(EditorAction::Leave {
            destination,
            is_discarded: false,
        });
    }

    fn tilt_view(&mut self, is_tilted: bool) {
        let heading = track_heading(self.overlay, &self.view);
        self.view.viewpoint.set_tilted(is_tilted, heading);
    }
}

/// Of the track nearest to the middle of the view.
pub fn track_heading(overlay: &Overlay, view: &EditorView) -> Option<f64> {
    let (line, distance, _) = overlay.nearest_line(plan(view.viewpoint.centre))?;
    Some(line.at(distance).heading())
}

pub fn show_bar(ui: &Ui, bar: Rect, fill: Color32) {
    ui.painter().rect_filled(bar, CornerRadius::ZERO, fill);
    ui.painter().hline(
        bar.x_range(),
        bar.bottom() - 0.5,
        Stroke::new(1.0, DARK.border),
    );
}

/// Where everything stands. Panels that are closed have no place.
struct Places {
    top_bar: Rect,
    tool_row: Rect,
    /// Only in the terrain function, above the layers of the map.
    terrain_layers: Option<Rect>,
    layers: Option<Rect>,
    view: Rect,
    profile: Option<Rect>,
    properties: Option<Rect>,
    problems: Option<Rect>,
    status: Rect,
}

impl Places {
    fn new(screen: Rect, view: &EditorView, problems_height: f32) -> Self {
        let panels = view.panels;
        let top_bar = screen.with_max_y(screen.top() + BAR_HEIGHT);
        let tool_row = top_bar.translate(vec2(0.0, BAR_HEIGHT));
        let status = screen.with_min_y(screen.bottom() - BAR_HEIGHT);
        let mut rest = Rect::from_min_max(tool_row.left_bottom(), status.right_top());

        let has_right = panels.properties || panels.problems;
        let mut properties = None;
        let mut problems = None;
        if has_right {
            // One point for the line between the view and the panels.
            let right = rest.with_min_x(rest.right() - RIGHT_WIDTH + 1.0);
            rest = rest.with_max_x(right.left() - 1.0);
            let split = match (panels.properties, panels.problems) {
                (true, true) => {
                    right.bottom() - problems_height.min(right.height() * PROBLEMS_SHARE)
                }
                (true, false) => right.bottom(),
                _ => right.top(),
            };
            properties = panels
                .properties
                .then(|| right.with_max_y(split.round() - 1.0));
            problems = panels.problems.then(|| right.with_min_y(split.round()));
        }
        let profile = panels.profile.then(|| {
            let height = if view.mode == Mode::Profile {
                (rest.height() * TALL_PROFILE_SHARE).round()
            } else if screen.height() <= LOW_SCREEN_HEIGHT {
                LOW_PROFILE_HEIGHT
            } else {
                PROFILE_HEIGHT
            };
            rest.with_min_y(rest.bottom() - height + 1.0)
        });
        if let Some(profile) = profile {
            rest = rest.with_max_y(profile.top() - 1.0);
        }
        let mut layers = panels
            .layers
            .then(|| rest.with_max_x(rest.left() + LAYERS_WIDTH - 1.0));
        if let Some(layers) = layers {
            rest = rest.with_min_x(layers.right() + 1.0);
        }
        let mut terrain_layers = None;
        if view.mode == Mode::Terrain
            && let Some(panel) = &mut layers
        {
            let split = panel.bottom() - MAP_LAYERS_HEIGHT.min(panel.height() / 2.0).round();
            terrain_layers = Some(panel.with_max_y(split - 1.0));
            *panel = panel.with_min_y(split);
        }
        Self {
            terrain_layers,
            top_bar,
            tool_row,
            layers,
            view: rest,
            profile,
            properties,
            problems,
            status,
        }
    }

    /// The lines between the panels.
    fn show_borders(&self, ui: &Ui) {
        let line = Stroke::new(1.0, DARK.border);
        let painter = ui.painter();
        if let Some(layers) = self.layers {
            let top = self.terrain_layers.unwrap_or(layers).top();
            painter.vline(layers.right() + 0.5, top..=layers.bottom(), line);
            if self.terrain_layers.is_some() {
                painter.hline(layers.x_range(), layers.top() - 0.5, line);
            }
        }
        if let Some(profile) = self.profile {
            painter.hline(profile.x_range(), profile.top() - 0.5, line);
        }
        if let Some(right) = self.properties.or(self.problems) {
            let y = self.tool_row.bottom()..=self.status.top();
            painter.vline(right.left() - 0.5, y, line);
        }
        if let (Some(properties), Some(problems)) = (self.properties, self.problems) {
            painter.hline(properties.x_range(), problems.top() - 0.5, line);
        }
    }
}

/// Everything that is lost when the editor is closed.
pub struct EditorInterface {
    overlay: Option<Overlay>,
    /// Always there between two runs.
    catalogue: Option<Catalogue>,
    source_file: String,
    /// Of the last run, for the renderer.
    camera: Option<Camera>,
    /// Of the last run too, until the renderer gets them.
    pub map_lines: Option<MapLines>,
    edit: Option<FieldEdit>,
    /// Escape takes the focus away before the interface runs.
    was_typing: bool,
    map: MapState,
    kept_lines: KeptLines,
    profile: ProfileState,
    terrain_list: TerrainList,
    missing_structures: MissingStructures,
    path_profile: PathProfile,
    import_form: Option<ImportForm>,
    test: TestChoice,
    geography: Geography,
    asks_to_overwrite: bool,
    last_gesture: u64,
    is_number_dragged: bool,
}

impl Default for EditorInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorInterface {
    pub fn new() -> Self {
        let catalogue = Catalogue::load();
        let mut test = TestChoice::default();
        test.choose_first_train(&catalogue);
        Self {
            overlay: None,
            catalogue: Some(catalogue),
            source_file: first_source_file(),
            camera: None,
            map_lines: None,
            edit: None,
            was_typing: false,
            map: MapState::new(),
            kept_lines: KeptLines::default(),
            profile: ProfileState::default(),
            terrain_list: TerrainList::default(),
            missing_structures: MissingStructures::default(),
            path_profile: PathProfile::default(),
            import_form: None,
            test,
            geography: Geography::default(),
            asks_to_overwrite: false,
            last_gesture: FIRST_GESTURE,
            is_number_dragged: false,
        }
    }

    /// The one that matches the last image of the interface, whatever its size.
    pub fn camera(&self) -> Option<Camera> {
        self.camera
    }

    pub fn show(&mut self, ui: &mut Ui, editor: &Editor, actions: &mut Vec<EditorAction>) {
        let mut overlay = self.overlay.take().unwrap_or_else(|| Overlay::new(editor));
        let is_track_changed = overlay.refresh(editor);
        let catalogue = self.catalogue.take().unwrap_or_else(Catalogue::load);
        let source_file = std::mem::take(&mut self.source_file);
        let mut run = EditorRun {
            editor,
            overlay: &overlay,
            catalogue: &catalogue,
            source_file: &source_file,
            view: editor.view.clone(),
            asks_to_overwrite: self.asks_to_overwrite,
            actions: Vec::new(),
        };
        let camera = self.show_run(ui, &mut run, is_track_changed);
        self.asks_to_overwrite = run.asks_to_overwrite;
        let show = EditorAction::Show(Box::new(run.view), camera);
        actions.push(show);
        actions.extend(run.actions);
        self.camera = Some(camera);
        self.overlay = Some(overlay);
        self.catalogue = Some(catalogue);
        self.source_file = source_file;
    }

    fn show_run(&mut self, ui: &mut Ui, run: &mut EditorRun<'_>, is_track_changed: bool) -> Camera {
        let context = ui.ctx().clone();
        let screen = context.content_rect();
        self.profile.refresh(run, is_track_changed);
        let is_typing = self.was_typing || context.text_edit_focused();
        // The first press of Escape closes the open list, or leaves the field.
        if !Popup::is_any_open(&context) {
            if !is_dialog_open(run) {
                self.use_keys(&context, run, is_typing);
            } else if !is_typing && context.input(|input| input.key_pressed(Key::Escape)) {
                close_dialog(run);
            }
        }

        let problems: &[Problem] = run.editor.problems();
        let problem_rows = measure_problems(ui, RIGHT_WIDTH - 1.0, problems);
        let places = Places::new(screen, &run.view, problem_rows.height);
        self.frame_selection(run, places.view);
        let frame = ViewFrame::new(run.view.viewpoint, screen, places.view);
        let id = ui.make_persistent_id("view of the route");
        let response = ui.interact(places.view, id, Sense::click_and_drag());
        if !run.editor.is_blank() {
            let pointed = self.map.handle_pointer(
                ui,
                &response,
                run,
                &frame,
                self.profile.line.as_ref(),
                &mut self.last_gesture,
            );
            self.profile.pointed = pointed;
        }

        // Again: the view may have moved.
        let frame = ViewFrame::new(run.view.viewpoint, screen, places.view);
        self.profile.follow_view(run, &frame);
        let pointer = response.hover_pos();
        let shows_path = run.view.mode == Mode::Terrain
            && (run.editor.selected_terrain_layer()).is_some_and(|layer| layer.shape.is_path());
        if let Some(rect) = places.profile {
            if shows_path {
                self.path_profile
                    .show(ui, rect, run, &mut self.last_gesture);
            } else {
                self.profile
                    .show(ui, rect, run, &mut self.edit, &mut self.last_gesture);
            }
        }
        let shows_missing = run.view.shows_missing_structures && run.view.mode == Mode::Scenery;
        let missing = shows_missing.then(|| self.missing_structures.current().cloned());
        self.map.missing_structure = missing.flatten();
        self.map_lines = paint_map(
            ui,
            run,
            &frame,
            &self.map,
            &self.profile,
            pointer,
            &mut self.kept_lines,
        );
        if run.editor.is_blank() {
            show_blank_route(ui, places.view, run);
        }

        if let Some(rect) = places.terrain_layers {
            self.terrain_list.show(ui, rect, run);
        }
        if let Some(rect) = places.layers {
            if shows_missing {
                self.missing_structures.show(ui, rect, run);
            } else {
                show_layers(ui, rect, run);
            }
        }
        if let Some(rect) = places.properties {
            show_properties(ui, rect, run, &mut self.edit, &mut self.test);
        }
        if let Some(rect) = places.problems {
            show_problems(ui, rect, &problem_rows, run);
        }
        let test_right = show_top_bar(ui, places.top_bar, run, &mut self.test);
        show_tool_row(
            ui,
            places.tool_row,
            run,
            &mut self.map.options,
            &mut self.edit,
        );
        let ground = pointer.and_then(|pointer| frame.ground(pointer));
        show_status(ui, places.status, run, &frame, ground, &mut self.geography);
        places.show_borders(ui);

        self.test.show(&context, test_right, run);
        show_import_window(&context, run, &mut self.import_form, &mut self.edit);
        show_dialog(&context, run);
        self.join_number_drag(ui, run);
        if run.view.tool != run.editor.view.tool {
            self.map.drawing.clear();
        }
        self.was_typing = context.text_edit_focused();
        frame.camera
    }

    /// All the changes of one drag on a number make a single undo step.
    fn join_number_drag(&mut self, ui: &Ui, run: &mut EditorRun<'_>) {
        let is_dragged = take_dragged_number(ui);
        if is_dragged {
            if !self.is_number_dragged {
                self.last_gesture += 1;
            }
            for action in &mut run.actions {
                if let EditorAction::Apply(request) = action {
                    request.gesture.get_or_insert(self.last_gesture);
                }
            }
        }
        self.is_number_dragged = is_dragged;
    }

    fn frame_selection(&self, run: &mut EditorRun<'_>, view: Rect) {
        let chosen = std::mem::take(&mut run.view.frame_places);
        if !chosen.is_empty() {
            return run.view.viewpoint.frame(chosen, view.size());
        }
        if !run.view.must_frame || run.editor.is_blank() {
            return;
        }
        let mut places: Vec<_> = run
            .editor
            .selection()
            .iter()
            .flat_map(|element| run.overlay.places_of(run.editor, element))
            .collect();
        if places.is_empty() {
            let lines = run.overlay.lines.iter().flat_map(|line| &line.samples);
            places.extend(lines.map(|sample| sample.position));
        }
        if places.is_empty() {
            let tracks = run.overlay.sources.iter().flat_map(|source| &source.tracks);
            places.extend(tracks.flat_map(|(_, track)| track.places.iter().copied()));
        }
        // The data of an import comes little by little.
        run.view.must_frame = places.is_empty();
        run.view.viewpoint.frame(places, view.size());
    }

    fn use_keys(&mut self, context: &Context, run: &mut EditorRun<'_>, is_typing: bool) {
        let is_pressed =
            |key: Key| context.input(|input| input.key_pressed(key) && !input.modifiers.any());
        let panels = &mut run.view.panels;
        for (key, is_open) in [
            (Key::F1, &mut panels.layers),
            (Key::F2, &mut panels.properties),
            (Key::F3, &mut panels.problems),
            (Key::F4, &mut panels.profile),
        ] {
            *is_open ^= is_pressed(key);
        }
        let is_blank = run.editor.is_blank();
        for (key, (mode, ..)) in MODE_KEYS.into_iter().zip(MODES) {
            if is_pressed(key) && !is_blank {
                run.view.choose_mode(mode);
            }
        }
        if is_pressed(Key::F9) && !is_blank {
            self.test.start(run);
        }
        if is_typing {
            return;
        }

        let has_command =
            |key: Key| context.input_mut(|input| input.consume_key(Modifiers::COMMAND, key));
        if has_command(Key::Z) {
            run.actions.push(EditorAction::Undo);
        } else if has_command(Key::Y) {
            run.actions.push(EditorAction::Redo);
        } else if has_command(Key::S) {
            if !run.editor.is_saved() {
                run.save();
            }
        } else if has_command(Key::I) {
            run.open_import();
        } else if run.view.mode == Mode::Terrain {
            if has_command(Key::D) {
                terrain_list::act_on_layers(run, LayerAction::Copy);
            } else if has_command(Key::G) {
                terrain_list::act_on_layers(run, LayerAction::Group);
            } else if is_pressed(Key::PageUp) {
                terrain_list::act_on_layers(run, LayerAction::Up);
            } else if is_pressed(Key::PageDown) {
                terrain_list::act_on_layers(run, LayerAction::Down);
            }
        }
        if is_blank {
            if is_pressed(Key::Escape) {
                run.view.window = Some(EditorWindow::Menu);
            }
            return;
        }
        for (key, is_tilted) in [(Key::Num1, false), (Key::Num2, true)] {
            if is_pressed(key) {
                run.tilt_view(is_tilted);
            }
        }
        run.view.must_frame |= is_pressed(Key::F);
        for &tool in run.view.mode.tools() {
            if is_pressed(describe_tool(tool).key) {
                run.view.choose_tool(tool);
            }
        }
        if is_pressed(Key::R) {
            self.map.turn(run);
        }
        if is_pressed(Key::Enter) {
            self.map.finish_drawing(run);
        }
        if is_pressed(Key::Delete) && !terrain_map::delete_chosen_point(run) {
            run.delete_selection();
        }
        if is_pressed(Key::Escape) {
            self.give_up(run);
        }
    }

    /// One thing at a time, the last one first.
    fn give_up(&mut self, run: &mut EditorRun<'_>) {
        if run.view.window == Some(EditorWindow::TestDrive) {
            run.view.window = None;
        } else if !self.map.drawing.is_empty() {
            self.map.drawing.clear();
        } else if run.view.tool != Tool::Select {
            run.view.choose_tool(Tool::Select);
        } else if !run.editor.selection().is_empty() {
            run.select(Vec::new());
        } else {
            run.view.window = Some(EditorWindow::Menu);
        }
    }
}

/// The test drive is only a panel: the rest still works.
fn is_dialog_open(run: &EditorRun<'_>) -> bool {
    run.editor.has_work_to_recover()
        || run.asks_to_overwrite
        || !matches!(run.view.window, None | Some(EditorWindow::TestDrive))
}

/// Without choosing anything. What was found from an earlier session needs an answer, and a running
/// import has its own button.
fn close_dialog(run: &mut EditorRun<'_>) {
    let job = run.editor.import_job();
    let is_importing = matches!(run.view.window, Some(EditorWindow::Import { .. }))
        && job.is_some_and(|job| !job.is_finished && !job.is_offline);
    if run.asks_to_overwrite {
        run.asks_to_overwrite = false;
    } else if !run.editor.has_work_to_recover() && !is_importing {
        run.view.window = None;
    }
}

fn show_blank_route(ui: &Ui, view: Rect, run: &mut EditorRun<'_>) {
    let size = vec2(380.0, 116.0);
    let centre = pos2(view.center().x, view.top() + view.height() * 0.45);
    let rect = Rect::from_min_size((centre - size / 2.0).round(), size);
    ui.painter().rect(
        rect,
        CornerRadius::ZERO,
        DARK.window,
        Stroke::new(1.0, DARK.border),
        StrokeKind::Inside,
    );
    let inside = rect.shrink(1.0);
    let caption = inside.with_max_y(inside.top() + 31.0);
    show_caption(ui, caption, "This route is empty", &DARK);
    show_text(
        ui,
        pos2(inside.left() + 12.0, caption.bottom() + 22.0),
        Align2::LEFT_CENTER,
        "Import real data for an area, then lay the track on it.",
        DARK.text,
    );
    let button = Rect::from_min_size(
        pos2(inside.left() + 12.0, caption.bottom() + 42.0),
        vec2(PRIMARY_BUTTON_WIDTH, FIELD_HEIGHT),
    );
    if show_button(
        ui,
        button,
        "import first",
        "Import area",
        ButtonKind::Primary,
        &DARK,
    ) {
        run.open_import();
    }
}
