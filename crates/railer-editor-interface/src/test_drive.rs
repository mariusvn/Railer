//! Choice of a test drive, and the bar shown above the driving screen during the test.

use std::sync::Arc;

use egui::{
    Align2, Area, Context, CornerRadius, Id, Order, Popup, Rect, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};
use railer_sim::format::track::{Platform, PlatformId, SegmentEnd};

use super::fields::{KeyButtonLook, key_button_width, show_key_button};
use super::names::platform_name;
use super::profile::ProfileLine;
use super::top_bar::show_bar_title;
use super::{BAR_HEIGHT, BAR_PADDING, EditorRun, show_bar};
use railer_editor::Editor;
use railer_editor::test_drive::{TestDrive, TestDriveRequest, TestStart};
use railer_editor::view::{EditorAction, EditorWindow, sentence};
use railer_play::catalogue::{Catalogue, TrainContent};
use railer_widgets::style::DARK;
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, PRIMARY_BUTTON_WIDTH, show_button, show_caption, show_choice,
    show_paragraph, show_text,
};

const WIDTH: f32 = 330.0;
const CAPTION_HEIGHT: f32 = 31.0;
const PADDING: f32 = 10.0;
const LABEL_WIDTH: f32 = 90.0;
const ROW_STEP: f32 = 34.0;
const MESSAGE_HEIGHT: f32 = 46.0;
const ANYWHERE: &str = "Anywhere";
const END_OF_TRACK: &str = "End of the track";

/// Kept while the editor is open.
#[derive(Default)]
pub struct TestChoice {
    start: Option<PlatformId>,
    is_backward: bool,
    destination: Option<PlatformId>,
    train: usize,
    /// Why the choice cannot be driven, for one version of the track.
    checked: Option<(TestKey, Option<String>)>,
}

#[derive(Clone, PartialEq)]
struct TestKey {
    start: PlatformId,
    is_backward: bool,
    destination: Option<PlatformId>,
    train: usize,
    /// Address of the track, which changes with it.
    track: usize,
}

fn find_platform(editor: &Editor, id: PlatformId) -> Option<&Platform> {
    let platforms = &editor.content().track.platforms;
    platforms.iter().find(|platform| platform.id == id)
}

impl TestChoice {
    fn start_platform<'a>(&self, editor: &'a Editor) -> Option<&'a Platform> {
        self.start
            .and_then(|id| find_platform(editor, id))
            .or_else(|| editor.content().track.platforms.first())
    }

    /// For the button that opens the choices.
    pub fn start_name(&self, editor: &Editor) -> String {
        self.start_platform(editor)
            .map_or_else(|| "No platform".to_owned(), platform_name)
    }

    /// From the properties of a platform.
    pub fn open_at(&mut self, run: &mut EditorRun<'_>, platform: PlatformId) {
        self.start = Some(platform);
        self.destination = None;
        run.view.window = Some(EditorWindow::TestDrive);
    }

    fn request(&self, run: &EditorRun<'_>) -> Option<TestDriveRequest> {
        Some(TestDriveRequest {
            train: run.catalogue.trains.get(self.train)?.file_name.clone(),
            start: TestStart::Platform(self.start_platform(run.editor)?.id),
            is_forward: !self.is_backward,
            destination: self.destination,
        })
    }

    /// Prepares the test, without starting it. Reads the files of the train: only after a change.
    fn problem(&mut self, run: &EditorRun<'_>) -> Option<String> {
        let start = self.start_platform(run.editor)?.id;
        let key = TestKey {
            start,
            is_backward: self.is_backward,
            destination: self.destination,
            train: self.train,
            track: Arc::as_ptr(&run.editor.content().track) as usize,
        };
        if let Some((known, problem)) = &self.checked
            && *known == key
        {
            return problem.clone();
        }
        let problem = match self.request(run) {
            None => Some("No train found in content/consists.".to_owned()),
            Some(request) => TestDrive::prepare(run.editor.content(), &request)
                .err()
                .map(|error| sentence(&format!("{error:#}"))),
        };
        self.checked = Some((key, problem.clone()));
        problem
    }

    /// Opens the choices instead when this one cannot be driven.
    pub fn start(&mut self, run: &mut EditorRun<'_>) {
        if self.start_platform(run.editor).is_none() {
            return;
        }
        let problem = self.problem(run);
        if let Some(request) = self.request(run).filter(|_| problem.is_none()) {
            run.actions.push(EditorAction::StartTest(request));
        } else {
            run.view.window = Some(EditorWindow::TestDrive);
        }
    }

    pub fn show(&mut self, context: &Context, right: f32, run: &mut EditorRun<'_>) {
        if run.view.window != Some(EditorWindow::TestDrive) {
            return;
        }
        let height =
            CAPTION_HEIGHT + PADDING + 4.0 * ROW_STEP + MESSAGE_HEIGHT + FIELD_HEIGHT + PADDING;
        let top_left = pos2(right - WIDTH, BAR_HEIGHT);
        let rect = Rect::from_min_size(top_left, vec2(WIDTH, height));
        let was_open = run.editor.view.window == Some(EditorWindow::TestDrive);
        // Its lists open over it, as other areas.
        let has_list = Popup::is_any_open(context);
        let area = Area::new(Id::unique("test drive choices"))
            .order(Order::Middle)
            .fixed_pos(rect.min)
            .default_size(rect.size())
            .fade_in(false)
            .show(context, |ui| {
                ui.allocate_rect(rect, Sense::click());
                self.show_choices(ui, rect, run);
            });
        if was_open && !has_list && area.response.clicked_elsewhere() {
            run.view.window = None;
        }
    }

    fn show_choices(&mut self, ui: &mut Ui, rect: Rect, run: &mut EditorRun<'_>) {
        ui.painter().rect(
            rect,
            CornerRadius::ZERO,
            DARK.window,
            Stroke::new(1.0, DARK.border),
            StrokeKind::Inside,
        );
        let inside = rect.shrink(1.0);
        let caption = inside.with_max_y(inside.top() + CAPTION_HEIGHT);
        show_caption(ui, caption, "Test drive", &DARK);
        let Some(start) = self.start_platform(run.editor) else {
            return;
        };
        let field = |index: usize| {
            let top = caption.bottom() + PADDING + ROW_STEP * index as f32;
            Rect::from_min_max(
                pos2(inside.left() + PADDING + LABEL_WIDTH, top),
                pos2(inside.right() - PADDING, top + FIELD_HEIGHT),
            )
        };
        for (index, name) in ["Start at", "Towards", "Ends at", "Train"]
            .into_iter()
            .enumerate()
        {
            let position = pos2(inside.left() + PADDING, field(index).center().y);
            show_text(ui, position, Align2::LEFT_CENTER, name, DARK.text);
        }

        let platforms = &run.editor.content().track.platforms;
        let names: Vec<String> = platforms.iter().map(platform_name).collect();
        let options: Vec<&str> = names.iter().map(String::as_str).collect();
        let shown = platform_name(start);
        if let Some(index) = show_choice(ui, field(0), "start", &shown, &options, |_| true) {
            self.start = Some(platforms[index].id);
            self.destination = None;
        }

        let row = field(1);
        let half = (row.width() - 4.0) / 2.0;
        let line = ProfileLine::new(run, start.segment);
        for (index, is_backward) in [false, true].into_iter().enumerate() {
            let stations = stations_ahead(run.editor, line.as_ref(), start, is_backward);
            let name = stations.last().copied().unwrap_or(END_OF_TRACK);
            let left = row.left() + (half + 4.0) * index as f32;
            let button = Rect::from_min_size(pos2(left, row.top()), vec2(half, FIELD_HEIGHT));
            let is_chosen = is_backward == self.is_backward;
            let id = format!("towards {index}");
            if show_button(ui, button, &id, name, ButtonKind::Normal, &DARK) && !is_chosen {
                self.is_backward = is_backward;
                self.destination = None;
            }
            if is_chosen {
                ui.painter().rect_stroke(
                    button,
                    CornerRadius::same(2),
                    Stroke::new(1.0, DARK.text),
                    StrokeKind::Inside,
                );
            }
        }

        let stations = stations_ahead(run.editor, line.as_ref(), start, self.is_backward);
        let ends: Vec<&Platform> = platforms
            .iter()
            .filter(|platform| stations.contains(&platform.station.as_str()))
            .collect();
        let end_names: Vec<String> = std::iter::once(ANYWHERE.to_owned())
            .chain(ends.iter().map(|platform| platform_name(platform)))
            .collect();
        let options: Vec<&str> = end_names.iter().map(String::as_str).collect();
        let selected = self
            .destination
            .and_then(|id| ends.iter().position(|platform| platform.id == id))
            .map_or(0, |index| index + 1);
        if let Some(index) = show_choice(ui, field(2), "end", options[selected], &options, |_| true)
        {
            self.destination = index.checked_sub(1).map(|index| ends[index].id);
        }

        let trains = &run.catalogue.trains;
        let options: Vec<&str> = trains.iter().map(|train| train.name.as_str()).collect();
        let shown = options.get(self.train).copied().unwrap_or_default();
        let is_readable = |index: usize| trains[index].content.is_ok();
        if let Some(index) = show_choice(ui, field(3), "train", shown, &options, is_readable) {
            self.train = index;
        }

        let problem = self.problem(run);
        let (message, colour) = match &problem {
            Some(problem) => (problem.as_str(), DARK.danger),
            None => (
                "Path set through every switch. No need to save first.",
                DARK.muted,
            ),
        };
        let position = pos2(inside.left() + PADDING, field(4).top());
        let width = inside.width() - 2.0 * PADDING;
        show_paragraph(ui, position, width, message, colour);
        let button = Rect::from_min_size(
            inside.max - vec2(PADDING + PRIMARY_BUTTON_WIDTH, PADDING + FIELD_HEIGHT),
            vec2(PRIMARY_BUTTON_WIDTH, FIELD_HEIGHT),
        );
        let kind = if problem.is_some() {
            ButtonKind::Disabled
        } else {
            ButtonKind::Primary
        };
        if show_button(ui, button, "start the test", "Start  F9", kind, &DARK) {
            self.start(run);
        }
    }

    /// A train that can move by itself, to start with.
    pub fn choose_first_train(&mut self, catalogue: &Catalogue) {
        let is_powered = |content: &TrainContent| content.is_powered;
        self.train = catalogue
            .trains
            .iter()
            .position(|train| train.content.as_ref().is_ok_and(is_powered))
            .unwrap_or(0);
    }
}

/// Those met after a platform, the nearest first, by the through branch of each switch. Backward
/// is towards the start of the segment of the platform.
fn stations_ahead<'a>(
    editor: &'a Editor,
    line: Option<&ProfileLine>,
    start: &Platform,
    is_backward: bool,
) -> Vec<&'a str> {
    let Some(line) = line else {
        return Vec::new();
    };
    let end = if is_backward {
        SegmentEnd::Start(start.segment)
    } else {
        SegmentEnd::End(start.segment)
    };
    let along = |platform: &Platform| {
        let middle = f64::midpoint(platform.start_distance, platform.end_distance);
        line.along(platform.segment, middle)
    };
    let (Some(origin), Some(ahead)) = (along(start), line.along_at_end(end)) else {
        return Vec::new();
    };
    let sign = if ahead > origin { 1.0 } else { -1.0 };
    let mut met: Vec<(f64, &str)> = editor
        .content()
        .track
        .platforms
        .iter()
        .filter(|platform| platform.station != start.station)
        .filter_map(|platform| {
            let distance = (along(platform)? - origin) * sign;
            (distance > 0.0).then_some((distance, platform.station.as_str()))
        })
        .collect();
    met.sort_by(|first, second| first.0.total_cmp(&second.0));
    let mut stations: Vec<&str> = Vec::new();
    for (_, station) in met {
        if !stations.contains(&station) {
            stations.push(station);
        }
    }
    stations
}

/// Above the driving screen. Returns true to go back to the editor.
pub fn show_test_bar(context: &Context, editor: &Editor) -> bool {
    let screen = context.content_rect();
    let bar = screen.with_max_y(screen.top() + BAR_HEIGHT);
    let title = format!("Test drive: {}", editor.content().route.name);
    let note = "Changes made in the editor are included, saved or not.";
    let mut is_over = false;
    Area::new(Id::unique("test drive bar"))
        .fixed_pos(bar.min)
        .default_size(bar.size())
        .fade_in(false)
        .show(context, |ui| {
            ui.allocate_rect(bar, Sense::hover());
            show_bar(ui, bar, DARK.caption);
            let title_right = show_bar_title(ui, bar, &title);
            let position = pos2(title_right + 12.0, bar.center().y);
            show_text(ui, position, Align2::LEFT_CENTER, note, DARK.muted);
            let (text, key) = ("Back to the editor", "F9");
            let left = bar.right() - BAR_PADDING - key_button_width(ui, text, key);
            let position = pos2(left, bar.top() + 4.0);
            is_over = show_key_button(ui, position, text, key, KeyButtonLook::Normal).clicked();
        });
    is_over
}
