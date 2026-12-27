//! Import of real data: the servers it will contact, its progress and what it found. Mockup:
//! docs/ui-mockups/editor-import.html.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use egui::{
    Align, Align2, Area, Color32, Context, CornerRadius, Id, Layout, Order, Pos2, Rect, ScrollArea,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use railer_import::SourceFile;
use railer_sim::format::read_file;
use serde_json::json;

use super::EditorRun;
use super::fields::{FieldEdit, FieldLook, parse_number, show_text_field};
use super::layers_panel::server_of;
use crate::editor::import::{ImportJob, ImportPlan, SourceState};
use crate::editor::overlay::thousands;
use crate::editor::view::{EditorAction, EditorWindow};
use crate::editor::workspace::ImportRequest;
use crate::interface::style::{DARK, heading_font};
use crate::interface::widgets::{
    ButtonKind, FIELD_HEIGHT, FOOTER_HEIGHT, PRIMARY_BUTTON_WIDTH, allocate_row, child_ui,
    show_button, show_caption, show_checkbox, show_field_frame, show_paragraph, show_text,
    show_text_in, show_text_within, text_width,
};

const SOURCE_FOLDER: &str = "content/sources";
const NOTHING_FOUND: &str = "Nothing in this area";
/// The core refuses a smaller one.
const SMALLEST_MARGIN: f64 = 100.0;
const USUAL_MARGIN: f64 = 1000.0;
const METRES_PER_DEGREE: f64 = 111_200.0;

const BEHIND: Color32 = Color32::from_rgb(0x17, 0x1b, 0x1d);
const LARGEST_SIZE: Vec2 = vec2(880.0, 760.0);
const WINDOW_MARGIN: f32 = 32.0;
const CAPTION_HEIGHT: f32 = 31.0;
const PADDING: f32 = 12.0;
const AREA_HEIGHT: f32 = 143.0;
const FIELD_STEP: f32 = 36.0;
const LABEL_WIDTH: f32 = 122.0;
const PREVIEW_SIZE: Vec2 = vec2(230.0, 118.0);
const ROW_HEIGHT: f32 = 24.0;
const LINE_HEIGHT: f32 = 20.0;
const SKIPPED_HEIGHT: f32 = 150.0;
const PROGRESS_HEIGHT: f32 = 14.0;
/// Shares of the width of the table.
const SECOND_COLUMN: f32 = 0.52;
const THIRD_COLUMN: f32 = 0.82;

/// The first source file installed, for a route that never imported anything.
pub fn first_source_file() -> String {
    let mut names: Vec<String> = fs::read_dir(SOURCE_FOLDER)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let is_source_file = path.extension()? == "ron";
            is_source_file.then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .collect();
    names.sort();
    names.into_iter().next().unwrap_or_default()
}

/// What is written in the window, while it is open.
pub struct ImportForm {
    file_name: String,
    /// Missing when it cannot be read.
    file: Option<SourceFile>,
    points: [String; 2],
    margin: String,
    /// Sources left out.
    excluded: BTreeSet<String>,
    /// For what the window does not show.
    previous: Option<ImportRequest>,
    /// The one that the core has to measure, for the sizes.
    planned: Option<ImportRequest>,
}

fn point_text([latitude, longitude]: [f64; 2]) -> String {
    format!("{latitude:.5}, {longitude:.5}")
}

fn parse_point(text: &str) -> Option<[f64; 2]> {
    let (latitude, longitude) = text.split_once(',')?;
    let latitude: f64 = latitude.trim().parse().ok()?;
    let longitude: f64 = longitude.trim().parse().ok()?;
    let is_on_earth = latitude.abs() < 90.0 && longitude.abs() <= 180.0;
    is_on_earth.then_some([latitude, longitude])
}

impl ImportForm {
    /// With what was planned or imported last.
    fn new(run: &EditorRun<'_>) -> Self {
        let planned = run.editor.import_plan().map(|plan| &plan.request);
        let previous = planned.or(run.editor.last_import());
        let file_name = previous.map_or(run.source_file, |request| &request.source_file);
        let path = Path::new(SOURCE_FOLDER)
            .join(file_name)
            .with_extension("ron");
        let file: Option<SourceFile> = read_file(&path)
            .inspect_err(|error| log::warn!("{error:#}"))
            .ok();
        let chosen = previous.and_then(|request| request.sources.as_ref());
        let excluded = file
            .iter()
            .flat_map(|file| &file.sources)
            .filter(|source| chosen.is_some_and(|chosen| !chosen.contains(&source.id)));
        Self {
            file_name: file_name.to_owned(),
            excluded: excluded.map(|source| source.id.clone()).collect(),
            points: previous.map_or_else(Default::default, |request| {
                [request.first_point, request.second_point].map(point_text)
            }),
            margin: thousands(
                previous.map_or(USUAL_MARGIN, |request| request.margin_metres),
                0,
            ),
            file,
            previous: previous.cloned(),
            planned: None,
        }
    }

    /// Of every source: those that are left out keep their size.
    fn whole_request(&self) -> Result<ImportRequest, &'static str> {
        let [Some(first_point), Some(second_point)] =
            [&self.points[0], &self.points[1]].map(|text| parse_point(text))
        else {
            return Err("Write each point as latitude, longitude.");
        };
        let margin_metres = parse_number(&self.margin)
            .filter(|margin| *margin >= SMALLEST_MARGIN)
            .ok_or("The margin must be at least 100 m.")?;
        if let Some(previous) = &self.previous {
            return Ok(ImportRequest {
                first_point,
                second_point,
                margin_metres,
                sources: None,
                ..previous.clone()
            });
        }
        // The usual values are those of the format.
        serde_json::from_value(json!({
            "source_file": self.file_name,
            "first_point": first_point,
            "second_point": second_point,
            "margin_metres": margin_metres,
        }))
        .map_err(|_| "This area cannot be imported.")
    }

    fn chosen_sources(&self) -> Vec<String> {
        let sources = self.file.iter().flat_map(|file| &file.sources);
        sources
            .map(|source| source.id.clone())
            .filter(|id| !self.excluded.contains(id))
            .collect()
    }

    fn chosen_request(&self) -> Option<ImportRequest> {
        let request = self.whole_request().ok()?;
        Some(ImportRequest {
            sources: Some(self.chosen_sources()),
            ..request
        })
    }

    /// Why the import cannot start.
    fn problem(&self, run: &EditorRun<'_>) -> Option<String> {
        if self.file.is_none() {
            return Some(format!("{}.ron cannot be read.", self.file_name));
        }
        if let Err(problem) = self.whole_request() {
            return Some(problem.to_owned());
        }
        if self.chosen_sources().is_empty() {
            return Some("Choose at least one source.".to_owned());
        }
        // Such as an area that is too large.
        run.view.failure.clone()
    }
}

/// Two bars of the table, or a row of a source.
struct Table {
    left: f32,
    second: f32,
    third_right: f32,
}

impl Table {
    fn new(rect: Rect) -> Self {
        Self {
            left: rect.left() + PADDING,
            second: rect.left() + rect.width() * SECOND_COLUMN + PADDING,
            third_right: rect.right() - PADDING,
        }
    }

    fn show(&self, ui: &Ui, row: Rect, texts: [&str; 3], colours: [Color32; 3]) {
        let first = Rect::from_min_max(
            pos2(self.left, row.top()),
            pos2(self.second - PADDING, row.bottom()),
        );
        show_text_within(ui, first, texts[0], colours[0]);
        let third_left = row.left() + row.width() * THIRD_COLUMN;
        let second =
            Rect::from_min_max(pos2(self.second, row.top()), pos2(third_left, row.bottom()));
        show_text_within(ui, second, texts[1], colours[1]);
        let position = pos2(self.third_right, row.center().y);
        show_text(ui, position, Align2::RIGHT_CENTER, texts[2], colours[2]);
    }
}

pub fn show_import_window(
    context: &Context,
    run: &mut EditorRun<'_>,
    form: &mut Option<ImportForm>,
    edit: &mut Option<FieldEdit>,
) {
    let Some(EditorWindow::Import { shows_result }) = run.view.window else {
        *form = None;
        return;
    };
    let form = form.get_or_insert_with(|| ImportForm::new(run));
    // Imports read again from this computer are not worth a word.
    let job = run.editor.import_job().filter(|job| !job.is_offline);
    let job = job.filter(|job| shows_result && !(job.is_finished && job.is_cancelled()));

    let screen = context.content_rect();
    Area::new(Id::unique("import"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .default_size(screen.size())
        .fade_in(false)
        .show(context, |ui| {
            ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen, CornerRadius::ZERO, BEHIND);
            let size = LARGEST_SIZE.min(screen.size() - Vec2::splat(WINDOW_MARGIN));
            let window = Rect::from_min_size((screen.center() - size / 2.0).round(), size);
            ui.painter().rect(
                window,
                CornerRadius::ZERO,
                DARK.window,
                Stroke::new(1.0, DARK.border),
                StrokeKind::Inside,
            );
            let inside = window.shrink(1.0);
            let caption = inside.with_max_y(inside.top() + CAPTION_HEIGHT);
            show_caption(ui, caption, "Import real data", &DARK);
            let content = Rect::from_min_max(
                caption.left_bottom(),
                pos2(inside.right(), inside.bottom() - FOOTER_HEIGHT),
            );
            let footer = inside.with_min_y(content.bottom());
            show_line(ui, footer, footer.top());
            match job {
                Some(job) if !job.is_finished => show_progress(ui, content, footer, run, form, job),
                Some(job) => show_result(ui, content, footer, run, form, job),
                None => show_choice_of_area(ui, content, footer, run, form, edit),
            }
        });
}

fn show_line(ui: &Ui, rect: Rect, y: f32) {
    ui.painter()
        .hline(rect.x_range(), y + 0.5, Stroke::new(1.0, DARK.border));
}

/// Returns the place of the message, on the left of the buttons, and the button just clicked.
fn show_footer(ui: &Ui, footer: Rect, buttons: &[(&str, ButtonKind)]) -> (Rect, Option<usize>) {
    let top = footer.top() + (FOOTER_HEIGHT - FIELD_HEIGHT) / 2.0;
    let mut right = footer.right() - PADDING;
    let mut clicked = None;
    for (index, (text, kind)) in buttons.iter().enumerate().rev() {
        let mut width = text_width(ui, text) + 30.0;
        if index > 0 {
            width = width.max(PRIMARY_BUTTON_WIDTH);
        }
        let rect = Rect::from_min_size(pos2(right - width, top), vec2(width, FIELD_HEIGHT));
        if show_button(ui, rect, text, text, *kind, &DARK) {
            clicked = Some(index);
        }
        right = rect.left() - 8.0;
    }
    let message = Rect::from_min_max(
        pos2(footer.left() + PADDING, footer.top()),
        pos2(right - 8.0, footer.bottom()),
    );
    (message, clicked)
}

fn megabytes_text(megabytes: f64) -> String {
    if megabytes < 1.0 {
        "under 1 MB".to_owned()
    } else {
        format!("{} MB", thousands(megabytes, 0))
    }
}

fn show_choice_of_area(
    ui: &mut Ui,
    content: Rect,
    footer: Rect,
    run: &mut EditorRun<'_>,
    form: &mut ImportForm,
    edit: &mut Option<FieldEdit>,
) {
    show_area_fields(ui, content, form, edit);
    if let Ok(request) = form.whole_request() {
        if form.planned.as_ref() != Some(&request) {
            form.planned = Some(request.clone());
            run.view.failure = None;
        }
        let known = run.editor.import_plan();
        let is_planned = known.is_some_and(|plan| plan.request == request);
        if !is_planned && run.view.failure.is_none() {
            run.actions.push(EditorAction::PlanImport(request));
        }
    }
    let plan = run
        .editor
        .import_plan()
        .filter(|plan| form.planned.as_ref() == Some(&plan.request));
    show_preview(ui, content, form, plan);

    let mut top = content.top() + AREA_HEIGHT;
    show_line(ui, content, top);
    top = show_servers(ui, content, top, run, form, plan);
    show_line(ui, content, top);
    show_source_choices(ui, content.with_min_y(top + 1.0), form, plan);

    let problem = form.problem(run);
    let download_kind = if problem.is_some() || plan.is_none() {
        ButtonKind::Disabled
    } else {
        ButtonKind::Primary
    };
    let buttons = [("Cancel", ButtonKind::Normal), ("Download", download_kind)];
    let (message, clicked) = show_footer(ui, footer, &buttons);
    match problem {
        Some(problem) => show_text_within(ui, message, &problem, DARK.danger),
        None => {
            let file = format!("Sources: {SOURCE_FOLDER}/{}.ron", form.file_name);
            show_text_within(ui, message, &file, DARK.muted)
        }
    };
    match clicked {
        Some(0) => run.view.window = None,
        Some(_) => run
            .actions
            .extend(form.chosen_request().map(EditorAction::Import)),
        None => {}
    }
}

fn show_area_fields(
    ui: &mut Ui,
    content: Rect,
    form: &mut ImportForm,
    edit: &mut Option<FieldEdit>,
) {
    let left = content.left() + PADDING;
    let row = |index: usize, width: f32| {
        let top = content.top() + PADDING + FIELD_STEP * index as f32;
        Rect::from_min_size(pos2(left + LABEL_WIDTH, top), vec2(width, FIELD_HEIGHT))
    };
    let show_label = |ui: &Ui, position: Pos2, text: &str, colour: Color32| {
        show_text(ui, position, Align2::LEFT_CENTER, text, colour);
    };
    for (index, name) in ["First point", "Second point"].into_iter().enumerate() {
        let rect = row(index, 190.0);
        show_label(ui, pos2(left, rect.center().y), name, DARK.text);
        let look = FieldLook {
            is_number: false,
            is_enabled: true,
        };
        if let Some(text) = show_text_field(ui, rect, name, &form.points[index], look, edit) {
            form.points[index] = text;
        }
    }
    let note = row(0, 190.0).right_center() + vec2(PADDING, 0.0);
    show_label(ui, note, "latitude, longitude", DARK.muted);
    let rect = row(2, 84.0);
    let name = "Margin around";
    show_label(ui, pos2(left, rect.center().y), name, DARK.text);
    let look = FieldLook {
        is_number: true,
        is_enabled: true,
    };
    if let Some(text) = show_text_field(ui, rect, name, &form.margin, look, edit) {
        form.margin = text;
    }
    let unit = rect.right_center() + vec2(5.0, 0.0);
    show_label(ui, unit, "m", DARK.text);
}

/// The shape of the area, with the two points.
fn show_preview(ui: &Ui, content: Rect, form: &ImportForm, plan: Option<&ImportPlan>) {
    let top_left = pos2(
        content.right() - PADDING - PREVIEW_SIZE.x,
        content.top() + PADDING,
    );
    let frame = Rect::from_min_size(top_left, PREVIEW_SIZE);
    show_field_frame(ui, frame, &DARK);
    let Ok(request) = form.whole_request() else {
        return;
    };
    // Close enough for a drawing, before the core measures the area.
    let [first, second] = [request.first_point, request.second_point];
    let east = METRES_PER_DEGREE * first[0].to_radians().cos() * (second[1] - first[1]);
    let north = METRES_PER_DEGREE * (second[0] - first[0]);
    let margin = 2.0 * request.margin_metres;
    let (width, height) = plan.map_or((east.abs() + margin, north.abs() + margin), |plan| {
        (plan.area.width(), plan.area.height())
    });
    let scale = (150.0 / width).min(88.0 / height);
    let size = vec2((width * scale) as f32, (height * scale) as f32);
    let area = Rect::from_min_size(
        pos2(frame.left() + 12.0, frame.center().y - size.y / 2.0),
        size,
    );
    let painter = ui.painter_at(frame);
    painter.rect(
        area,
        CornerRadius::ZERO,
        DARK.hover,
        Stroke::new(1.0, DARK.text),
        StrokeKind::Inside,
    );
    let half = vec2((east * scale / 2.0) as f32, (-north * scale / 2.0) as f32);
    let points = [area.center() - half, area.center() + half];
    painter.extend(Shape::dashed_line(
        &points,
        Stroke::new(1.0, DARK.muted),
        4.0,
        4.0,
    ));
    for point in points {
        painter.circle_filled(point, 4.0, DARK.text);
    }
    let position = pos2(area.right() + 8.0, area.top() + 7.0);
    for (line, text) in [
        format!("{:.1} km", width / 1000.0),
        format!("× {:.1} km", height / 1000.0),
    ]
    .iter()
    .enumerate()
    {
        let position = position + vec2(0.0, 17.0 * line as f32);
        show_text(ui, position, Align2::LEFT_CENTER, text, DARK.text);
    }
}

/// Before anything is sent: who will be contacted, and for how much. Returns the bottom.
fn show_servers(
    ui: &Ui,
    content: Rect,
    top: f32,
    run: &EditorRun<'_>,
    form: &ImportForm,
    plan: Option<&ImportPlan>,
) -> f32 {
    let position = pos2(content.left() + PADDING, top + 8.0);
    let width = content.width() - 2.0 * PADDING;
    let mut bottom = position.y + LINE_HEIGHT;
    if let Some(plan) = plan {
        let contacted = plan
            .sources
            .iter()
            .filter(|planned| !planned.is_on_disk && !form.excluded.contains(&planned.source.id));
        let hosts: BTreeSet<&str> = contacted
            .clone()
            .filter_map(|planned| planned.host.as_deref())
            .collect();
        let megabytes: f64 = contacted
            .filter_map(|planned| planned.estimated_megabytes)
            .sum();
        let text = if hosts.is_empty() {
            "Everything is already on this computer.".to_owned()
        } else {
            format!(
                "{} server{} will be contacted, for about {} MB. They receive the area and your IP address. Nothing has been sent yet.",
                hosts.len(),
                if hosts.len() == 1 { "" } else { "s" },
                thousands(megabytes.ceil(), 0)
            )
        };
        bottom = show_paragraph(ui, position, width, &text, DARK.text);
    }
    if run.editor.last_import().is_some() {
        let text = "Imported data is replaced. What you edited in the route stays.";
        bottom = show_paragraph(ui, pos2(position.x, bottom), width, text, DARK.muted);
    }
    bottom + 8.0
}

/// The header of the table, which stays in place while the rows scroll. Returns the rows.
fn show_table_header(ui: &mut Ui, rect: Rect, titles: [&str; 3]) -> (Table, Ui) {
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, DARK.field);
    let table = Table::new(rect);
    let header = rect.with_max_y(rect.top() + ROW_HEIGHT);
    table.show(ui, header, titles, [DARK.muted; 3]);
    show_line(ui, header, header.bottom() - 1.0);
    let rows = rect.with_min_y(header.bottom());
    let layout = Layout::top_down(Align::Min);
    let mut rows_ui = child_ui(ui, rows.min, rows.size(), layout);
    rows_ui.spacing_mut().item_spacing = Vec2::ZERO;
    (table, rows_ui)
}

fn show_server(ui: &mut Ui, table: &Table, server: &str, size: &str) {
    let row = allocate_row(ui, ROW_HEIGHT);
    ui.painter()
        .rect_filled(row, CornerRadius::ZERO, DARK.caption);
    table.show(ui, row, [server, "", size], [DARK.text; 3]);
}

/// In the order of the file, those of the same server together.
fn servers<T>(sources: &[T], address: impl Fn(&T) -> &str) -> Vec<(String, Vec<&T>)> {
    let mut servers: Vec<(String, Vec<&T>)> = Vec::new();
    for source in sources {
        let server = server_of(address(source)).unwrap_or("This computer");
        match servers.iter_mut().find(|(known, _)| known == server) {
            Some((_, sources)) => sources.push(source),
            None => servers.push((server.to_owned(), vec![source])),
        }
    }
    servers
}

fn show_source_choices(ui: &mut Ui, rect: Rect, form: &mut ImportForm, plan: Option<&ImportPlan>) {
    let (table, mut rows_ui) = show_table_header(ui, rect, ["Source", "Licence", "Size, about"]);
    let Some(file) = &form.file else {
        return;
    };
    let size_of = |id: &str| {
        let mut planned = plan?
            .sources
            .iter()
            .filter(|planned| planned.source.id == id);
        planned.next()
    };
    ScrollArea::vertical()
        .id_salt("sources to import")
        .auto_shrink(false)
        .show(&mut rows_ui, |ui| {
            for (server, sources) in servers(&file.sources, |source| &source.address) {
                let megabytes: f64 = sources
                    .iter()
                    .filter(|source| !form.excluded.contains(&source.id))
                    .filter_map(|source| size_of(&source.id)?.estimated_megabytes)
                    .sum();
                let size = if megabytes > 0.0 {
                    megabytes_text(megabytes)
                } else {
                    String::new()
                };
                show_server(ui, &table, &server, &size);
                for source in sources {
                    let row = allocate_row(ui, ROW_HEIGHT);
                    let layout = Layout::left_to_right(Align::Center);
                    let place = pos2(table.left, row.top());
                    let mut box_ui = child_ui(ui, place, vec2(20.0, ROW_HEIGHT), layout);
                    let mut is_chosen = !form.excluded.contains(&source.id);
                    let is_changed = box_ui
                        .push_id(&source.id, |ui| {
                            show_checkbox(ui, &mut is_chosen, "", &DARK).changed()
                        })
                        .inner;
                    if is_changed && is_chosen {
                        form.excluded.remove(&source.id);
                    } else if is_changed {
                        form.excluded.insert(source.id.clone());
                    }
                    let planned = size_of(&source.id);
                    let (size, size_colour) = match planned {
                        Some(planned) if planned.is_on_disk => ("on disk".to_owned(), DARK.muted),
                        Some(planned) => (
                            planned
                                .estimated_megabytes
                                .map_or_else(|| "unknown".to_owned(), megabytes_text),
                            DARK.text,
                        ),
                        None => (String::new(), DARK.text),
                    };
                    let name = Table {
                        left: table.left + 21.0,
                        ..table
                    };
                    name.show(
                        ui,
                        row,
                        [&source.name, &source.licence, &size],
                        [DARK.text, DARK.text, size_colour],
                    );
                }
            }
        });
}

fn show_progress_bar(ui: &Ui, rect: Rect, progress: f64) {
    show_field_frame(ui, rect, &DARK);
    let inside = rect.shrink(1.0);
    let width = inside.width() * progress.clamp(0.0, 1.0) as f32;
    let done = inside.with_max_x(inside.left() + width);
    ui.painter()
        .rect_filled(done, CornerRadius::ZERO, DARK.accent);
}

/// The sources of a job, with the address of each one, from the file that was imported.
fn sources_of(run: &EditorRun<'_>, form: &ImportForm, job: &ImportJob) -> Vec<(String, usize)> {
    let address = |id: &str| {
        let from_file = form.file.iter().flat_map(|file| &file.sources);
        let from_layers = run.editor.layers().iter().map(|(_, layer)| &layer.source);
        from_file
            .chain(from_layers)
            .find(|source| source.id == id)
            .map_or_else(String::new, |source| source.address.clone())
    };
    job.sources
        .iter()
        .enumerate()
        .map(|(index, source)| (address(&source.id), index))
        .collect()
}

fn show_progress(
    ui: &mut Ui,
    content: Rect,
    footer: Rect,
    run: &mut EditorRun<'_>,
    form: &ImportForm,
    job: &ImportJob,
) {
    let expected = |index: usize| job.sources[index].estimated_megabytes.unwrap_or(0.0);
    let total: f64 = (0..job.sources.len()).map(expected).sum();
    let received: f64 = job
        .sources
        .iter()
        .enumerate()
        .map(|(index, source)| match source.state {
            SourceState::Waiting => 0.0,
            SourceState::Reading { progress } => progress * expected(index),
            SourceState::Done { .. } | SourceState::Failed { .. } => expected(index),
        })
        .sum();
    let text = format!(
        "{} of {} MB. Cancelling keeps the finished sources on this computer.",
        thousands(received, 0),
        thousands(total.ceil(), 0)
    );
    let left = content.left() + PADDING;
    let position = pos2(left, content.top() + 8.0);
    let width = content.width() - 2.0 * PADDING;
    let bottom = show_paragraph(ui, position, width, &text, DARK.text);
    let bar = Rect::from_min_size(pos2(left, bottom + 6.0), vec2(width, PROGRESS_HEIGHT));
    show_progress_bar(ui, bar, received / total.max(0.001));
    let top = bar.bottom() + 8.0;
    show_line(ui, content, top);

    let rect = content.with_min_y(top + 1.0);
    let (table, mut rows_ui) = show_table_header(ui, rect, ["Source", "Progress", ""]);
    let sources = sources_of(run, form, job);
    ScrollArea::vertical()
        .id_salt("sources being imported")
        .auto_shrink(false)
        .show(&mut rows_ui, |ui| {
            for (server, sources) in servers(&sources, |(address, _)| address) {
                show_server(ui, &table, &server, "");
                for &(_, index) in sources {
                    let source = &job.sources[index];
                    let megabytes = expected(index);
                    let row = allocate_row(ui, ROW_HEIGHT);
                    let (found, state, colours) = match &source.state {
                        SourceState::Waiting => ("Waiting", String::new(), [DARK.muted; 3]),
                        SourceState::Reading { progress } => {
                            let size = format!(
                                "{} of {} MB",
                                thousands(progress * megabytes, 0),
                                thousands(megabytes.ceil(), 0)
                            );
                            let cell = Rect::from_min_max(
                                pos2(table.second, row.center().y - PROGRESS_HEIGHT / 2.0),
                                pos2(
                                    row.left() + row.width() * THIRD_COLUMN - PADDING,
                                    row.center().y + PROGRESS_HEIGHT / 2.0,
                                ),
                            );
                            show_progress_bar(ui, cell, *progress);
                            ("", size, [DARK.text; 3])
                        }
                        SourceState::Done { found, .. } => {
                            (found.as_str(), "Done".to_owned(), [DARK.text; 3])
                        }
                        SourceState::Failed { error } => (
                            error.as_str(),
                            "Failed".to_owned(),
                            [DARK.text, DARK.danger, DARK.danger],
                        ),
                    };
                    table.show(ui, row, [&source.name, found, &state], colours);
                }
            }
        });
    let (_, clicked) = show_footer(ui, footer, &[("Cancel", ButtonKind::Normal)]);
    if clicked.is_some() {
        run.actions.push(EditorAction::CancelImport);
        run.view.window = Some(EditorWindow::Import {
            shows_result: false,
        });
    }
}

fn show_result(
    ui: &mut Ui,
    content: Rect,
    footer: Rect,
    run: &mut EditorRun<'_>,
    form: &ImportForm,
    job: &ImportJob,
) {
    let failed_count = job
        .sources
        .iter()
        .filter(|source| matches!(source.state, SourceState::Failed { .. }))
        .count();
    let has_nothing = job.sources.iter().all(|source| match &source.state {
        SourceState::Done { found, .. } => found == NOTHING_FOUND,
        _ => false,
    });
    let empty_names: Vec<&str> = job
        .sources
        .iter()
        .filter(|source| {
            matches!(&source.state, SourceState::Done { found, .. } if found == NOTHING_FOUND)
        })
        .map(|source| source.name.as_str())
        .collect();
    let mut lines: Vec<(String, Color32)> = Vec::new();
    if has_nothing {
        lines.push(("Nothing found in this area.".to_owned(), DARK.danger));
        let advice =
            "No source has data here. Check that latitude is written before longitude.".to_owned();
        lines.push((advice, DARK.text));
    } else if failed_count > 0 {
        let text = format!(
            "{failed_count} source{} failed. The others are ready to use.",
            if failed_count == 1 { "" } else { "s" }
        );
        lines.push((text, DARK.danger));
    } else if empty_names.is_empty() {
        lines.push(("Import finished.".to_owned(), DARK.text));
    } else {
        let names = empty_names.join("; ");
        let text = format!("Import finished. Nothing in this area: {names}.");
        lines.push((text, DARK.text));
    }
    lines.extend(job.errors.iter().map(|error| (error.clone(), DARK.danger)));
    let mut top = content.top() + 8.0;
    for (text, colour) in &lines {
        let position = pos2(content.left() + PADDING, top);
        top = show_paragraph(ui, position, content.width() - 2.0 * PADDING, text, *colour);
    }
    top += 8.0;
    show_line(ui, content, top);

    let skipped = skipped_features(job);
    let skipped_height = if skipped.is_empty() {
        0.0
    } else {
        (LINE_HEIGHT * (skipped.len() + 1) as f32 + 20.0).min(SKIPPED_HEIGHT)
    };
    let rect = Rect::from_min_max(
        pos2(content.left(), top + 1.0),
        content.max - vec2(0.0, skipped_height),
    );
    show_found(ui, rect, run, form, job);
    if !skipped.is_empty() {
        show_skipped(ui, content.with_min_y(rect.bottom()), &skipped);
    }

    let (title, kind) = if has_nothing {
        ("Change the area", ButtonKind::Primary)
    } else if failed_count > 0 {
        ("Try again", ButtonKind::Primary)
    } else if run.editor.layers().track_source().is_some() {
        ("Lay the track", ButtonKind::Primary)
    } else {
        ("Lay the track", ButtonKind::Disabled)
    };
    let (_, clicked) = show_footer(ui, footer, &[("Close", ButtonKind::Normal), (title, kind)]);
    match clicked {
        Some(0) => run.view.window = None,
        Some(_) if has_nothing => {
            run.view.window = Some(EditorWindow::Import {
                shows_result: false,
            });
        }
        Some(_) if failed_count > 0 => {
            run.actions.push(EditorAction::Import(job.request.clone()));
        }
        Some(_) => {
            run.view.window = None;
            run.lay_from_sources();
        }
        None => {}
    }
}

fn show_found(ui: &mut Ui, rect: Rect, run: &EditorRun<'_>, form: &ImportForm, job: &ImportJob) {
    let (table, mut rows_ui) = show_table_header(ui, rect, ["Source", "Found", "Skipped"]);
    let sources = sources_of(run, form, job);
    ScrollArea::vertical()
        .id_salt("imported sources")
        .auto_shrink(false)
        .show(&mut rows_ui, |ui| {
            for (server, sources) in servers(&sources, |(address, _)| address) {
                show_server(ui, &table, &server, "");
                for &(_, index) in sources {
                    let source = &job.sources[index];
                    let row = allocate_row(ui, ROW_HEIGHT);
                    let (found, skipped, colours) = match &source.state {
                        SourceState::Done { found, skipped } => {
                            let count = if skipped.is_empty() {
                                String::new()
                            } else {
                                skipped.len().to_string()
                            };
                            let colour = if found == NOTHING_FOUND {
                                DARK.muted
                            } else {
                                DARK.text
                            };
                            (found.as_str(), count, [colour; 3])
                        }
                        SourceState::Failed { error } => (
                            error.as_str(),
                            String::new(),
                            [DARK.text, DARK.danger, DARK.text],
                        ),
                        _ => ("", String::new(), [DARK.muted; 3]),
                    };
                    table.show(ui, row, [&source.name, found, &skipped], colours);
                }
            }
        });
}

struct SkippedRow<'a> {
    feature: String,
    reason: &'a str,
    detail: &'a str,
}

fn skipped_features(job: &ImportJob) -> Vec<SkippedRow<'_>> {
    job.sources
        .iter()
        .flat_map(|source| {
            let skipped = match &source.state {
                SourceState::Done { skipped, .. } => skipped.as_slice(),
                _ => &[],
            };
            skipped.iter().map(move |skipped| SkippedRow {
                feature: format!("{}, {}", source.name, skipped.identifier),
                reason: &skipped.reason,
                detail: &skipped.detail,
            })
        })
        .collect()
}

fn show_skipped(ui: &mut Ui, rect: Rect, skipped: &[SkippedRow<'_>]) {
    show_line(ui, rect, rect.top());
    let title = format!("{} skipped, not usable", skipped.len());
    show_text_in(
        ui,
        rect.min + vec2(PADDING, 18.0),
        Align2::LEFT_CENTER,
        &title,
        heading_font(),
        DARK.text,
    );
    let rows = rect.with_min_y(rect.top() + 28.0);
    let layout = Layout::top_down(Align::Min);
    let mut rows_ui = child_ui(ui, rows.min, rows.size(), layout);
    rows_ui.spacing_mut().item_spacing = Vec2::ZERO;
    ScrollArea::vertical()
        .id_salt("skipped features")
        .auto_shrink(false)
        .show(&mut rows_ui, |ui| {
            for feature in skipped {
                let row = allocate_row(ui, LINE_HEIGHT);
                if !ui.is_rect_visible(row) {
                    continue;
                }
                let table = Table::new(row);
                let texts = [feature.feature.as_str(), feature.reason, ""];
                table.show(ui, row, texts, [DARK.text, DARK.muted, DARK.muted]);
                let id = Id::unique(("skipped", &feature.feature));
                ui.interact(row, id, Sense::hover())
                    .on_hover_text(feature.detail);
            }
        });
}
