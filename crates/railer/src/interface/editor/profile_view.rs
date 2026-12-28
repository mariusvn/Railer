//! The profile docked under the view, laid out like a French "profil en long": heights above, then
//! gradients, layout and kilometre points.

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Layout, Painter, PointerButton, Pos2, Rect,
    Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use railer_sim::format::track::{Segment, SegmentId, StructureKind};

use super::EditorRun;
use super::colours::{BRIDGE, GROUND, INK, RAIL, SELECTED};
use super::fields::{
    FieldEdit, FieldLook, PANEL_HEADER_HEIGHT, parse_number, show_panel_header, show_text_field,
};
use super::line_mesh::{LineMesh, visible_share};
use super::names::{find_segment, structure_name};
use super::profile::{ProfileLine, gradient_towards, stretch_moving};
use crate::editor::commands::EditCommand;
use crate::editor::elements::ElementId;
use crate::editor::overlay::{height_of_ground, thousands};
use crate::editor::problems::Problem;
use crate::editor::survey::plan;
use crate::editor::view::{EditorAction, Mode, Tool, ViewFrame};
use crate::interface::style::DARK;
use crate::interface::widgets::{
    ButtonKind, child_ui, show_button, show_checkbox, show_text, text_width,
};

const LEFT_MARGIN: f32 = 74.0;
const RIGHT_MARGIN: f32 = 12.0;
const TOP_MARGIN: f32 = 20.0;
const ROW_HEIGHT: f32 = 22.0;
const ROWS_HEIGHT: f32 = 64.0;
/// Between two columns where the rail and the ground are measured, in points.
const COLUMN_WIDTH: f32 = 3.0;
const LARGEST_VERTICAL_SCALE: f64 = 400.0;
const LEAST_HEIGHT_RANGE: f64 = 1.5;
const HEIGHT_STEPS: [f64; 7] = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0];
const LEAST_HEIGHT_STEP: f64 = 19.0;
/// Between two kilometre points written below, in metres.
const PLACE_STEPS: [f64; 9] = [
    10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0,
];
const LEAST_PLACE_STEP: f64 = 60.0;
const SHORTEST_RANGE: f64 = 50.0;
const ZOOM_PER_STEP: f64 = 1.18;
const POINT_RADIUS: f32 = 6.0;
const GRAB_RADIUS: f32 = 10.0;
/// Bridges and tunnels shorter than this, in points, are still drawn as wide.
const LEAST_STRUCTURE_WIDTH: f32 = 4.0;
const LEGEND_LEAST_WIDTH: f32 = 860.0;

/// Kept from one frame to the next.
#[derive(Default)]
pub struct ProfileState {
    pub line: Option<ProfileLine>,
    root: Option<SegmentId>,
    drag: Option<ProfileDrag>,
    /// Where the pointer is, along the line, over the profile or over the view.
    pub pointed: Option<f64>,
}

enum ProfileDrag {
    /// Of the range shown.
    Pan,
    /// Everything is computed from the segment as it was: the changes do not add up.
    Point {
        gesture: u64,
        segment: Box<Segment>,
        distance: f64,
        stretch: (f64, f64),
        heights: HeightScale,
    },
    Structure {
        kind: StructureKind,
        start: f64,
    },
}

#[derive(Clone, Copy)]
struct HeightScale {
    points_per_metre: f64,
    /// Height drawn half-way.
    middle: f64,
}

struct Column {
    x: f32,
    rail: f64,
    ground: Option<f64>,
}

/// The way from the line to the chart.
struct Chart {
    rect: Rect,
    /// Of the heights.
    plot: Rect,
    start: f64,
    points_per_metre: f64,
    heights: HeightScale,
    vertical_scale: f64,
    columns: Vec<Column>,
}

impl Chart {
    fn x(&self, along: f64) -> f32 {
        self.plot.left() + ((along - self.start) * self.points_per_metre) as f32
    }

    fn along(&self, x: f32) -> f64 {
        self.start + f64::from(x - self.plot.left()) / self.points_per_metre
    }

    fn y(&self, height: f64) -> f32 {
        let above = (height - self.heights.middle) * self.heights.points_per_metre;
        self.plot.center().y - above as f32
    }

    fn height(&self, y: f32) -> f64 {
        self.heights.middle + f64::from(self.plot.center().y - y) / self.heights.points_per_metre
    }

    /// The visible part of a stretch.
    fn x_range(&self, start: f64, end: f64) -> Option<(f32, f32)> {
        let first = self.x(start).max(self.plot.left());
        let last = self.x(end).min(self.plot.right());
        (first < last).then_some((first, last))
    }

    fn row(&self, index: usize) -> Rect {
        let top = self.plot.bottom() + ROW_HEIGHT * index as f32;
        Rect::from_min_max(
            pos2(self.plot.left(), top),
            pos2(self.plot.right(), top + ROW_HEIGHT),
        )
    }
}

impl ProfileState {
    /// Follows the selected segment, or stays on the same line.
    pub fn refresh(&mut self, run: &EditorRun<'_>, is_track_changed: bool) {
        let selected = run
            .editor
            .selection()
            .iter()
            .find_map(|element| run.track_range(element))
            .map(|(segment, ..)| segment);
        let known = self.root.filter(|root| run.overlay.line(*root).is_some());
        let longest = || {
            let lines = run.overlay.lines.iter();
            lines
                .max_by(|first, second| first.length().total_cmp(&second.length()))
                .map(|line| line.id)
        };
        self.root = selected.or(known).or_else(longest);
        let is_shown = |root: SegmentId| self.line.as_ref().is_some_and(|line| line.contains(root));
        if is_track_changed || !self.root.is_some_and(is_shown) {
            self.line = self.root.and_then(|root| ProfileLine::new(run, root));
            self.pointed = None;
        }
    }

    /// The part of the line that the view shows.
    pub fn follow_view(&self, run: &mut EditorRun<'_>, frame: &ViewFrame) {
        let Some(line) = &self.line else {
            return;
        };
        let end = line.length;
        if run.view.profile.is_following && self.drag.is_none() {
            let visible = frame.visible_ground();
            let mut seen: Option<(f64, f64)> = None;
            let wider = |range: Option<(f64, f64)>, (start, end): (f64, f64)| {
                Some(range.map_or((start, end), |(low, high)| (low.min(start), high.max(end))))
            };
            for id in line.segments() {
                let Some(segment_line) = run.overlay.line(id) else {
                    continue;
                };
                if !segment_line.bounds.touches(&visible) {
                    continue;
                }
                // Along the segment.
                let mut seen_part: Option<(f64, f64)> = None;
                for pair in segment_line.samples.windows(2) {
                    let places = [pair[0].position, pair[1].position];
                    let Some([from, to]) = frame.project_line(places).next() else {
                        continue;
                    };
                    let Some((first, last)) = visible_share(frame.view, from, to - from) else {
                        continue;
                    };
                    let step = pair[1].distance - pair[0].distance;
                    let [first, last] =
                        [first, last].map(|share| pair[0].distance + step * f64::from(share));
                    seen_part = wider(seen_part, (first, last));
                }
                if let Some(range) = seen_part.and_then(|part| line.range(id, part)) {
                    seen = wider(seen, range);
                }
            }
            if let Some((first, last)) = seen {
                (run.view.profile.start, run.view.profile.end) = (first, last);
            }
        }
        let profile = &mut run.view.profile;
        profile.end = profile.end.clamp(SHORTEST_RANGE.min(end), end);
        profile.start = profile
            .start
            .clamp(0.0, (profile.end - SHORTEST_RANGE).max(0.0));
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        panel: Rect,
        run: &mut EditorRun<'_>,
        edit: &mut Option<FieldEdit>,
        next_gesture: &mut u64,
    ) {
        ui.painter()
            .rect_filled(panel, CornerRadius::ZERO, DARK.field);
        let header = panel.with_max_y(panel.top() + PANEL_HEADER_HEIGHT);
        let area = panel.with_min_y(header.bottom());
        let chart = self.line.as_ref().map(|line| self.chart(area, line, run));
        self.show_header(ui, header, run, edit, chart.as_ref());
        let Some(chart) = chart else {
            let position = area.min + vec2(10.0, 18.0);
            show_text(
                ui,
                position,
                Align2::LEFT_CENTER,
                "No track yet.",
                DARK.muted,
            );
            return;
        };
        let id = ui.make_persistent_id("profile chart");
        let response = ui.interact(area, id, Sense::click_and_drag());
        self.handle_pointer(ui, &response, &chart, run, next_gesture);
        self.paint(ui, &chart, run);
    }

    fn show_header(
        &self,
        ui: &mut Ui,
        header: Rect,
        run: &mut EditorRun<'_>,
        edit: &mut Option<FieldEdit>,
        chart: Option<&Chart>,
    ) {
        if show_panel_header(ui, header, "Profile") {
            run.view.panels.profile = false;
        }
        let centre = header.center().y - 0.5;
        let show_label = |ui: &Ui, left: f32, text: &str| {
            let position = pos2(left, centre);
            show_text(ui, position, Align2::LEFT_CENTER, text, DARK.text).right()
        };
        let mut left = show_label(ui, header.left() + 73.0, "Vertical scale ×") + 6.0;
        let field_rect = |left: f32, width: f32| {
            Rect::from_min_size(pos2(left, centre - 12.0), vec2(width, 24.0))
        };
        let value = chart.map_or_else(String::new, |chart| thousands(chart.vertical_scale, 0));
        let look = FieldLook {
            is_number: true,
            is_enabled: chart.is_some(),
        };
        let rect = field_rect(left, 52.0);
        if let Some(text) = show_text_field(ui, rect, "vertical scale", &value, look, edit) {
            run.view.profile.vertical_scale = parse_number(&text)
                .map(|scale| scale.round().clamp(0.0, 1000.0) as u32)
                .filter(|scale| *scale > 0);
        }
        let rect = field_rect(rect.right() + 6.0, 38.0);
        if show_button(ui, rect, "fit heights", "Fit", ButtonKind::Normal, &DARK) {
            run.view.profile.vertical_scale = None;
        }

        left = rect.right() + 16.0;
        let layout = Layout::left_to_right(Align::Center);
        let width = text_width(ui, "Follow the view") + 30.0;
        let mut box_ui = child_ui(ui, pos2(left, centre - 14.0), vec2(width, 28.0), layout);
        show_checkbox(
            &mut box_ui,
            &mut run.view.profile.is_following,
            "Follow the view",
            &DARK,
        );
        if header.width() < LEGEND_LEAST_WIDTH {
            return;
        }
        left += width + 10.0;
        let line = left..=left + 18.0;
        ui.painter()
            .hline(line, centre, Stroke::new(2.0, DARK.text));
        left = show_label(ui, left + 24.0, "Rail") + 16.0;
        let swatch = Rect::from_min_size(pos2(left, centre - 4.0), vec2(18.0, 8.0));
        ui.painter().rect_filled(swatch, CornerRadius::ZERO, GROUND);
        show_label(ui, left + 24.0, "Ground");
    }

    fn chart(&self, area: Rect, line: &ProfileLine, run: &EditorRun<'_>) -> Chart {
        let plot = Rect::from_min_max(
            area.min + vec2(LEFT_MARGIN, TOP_MARGIN),
            area.max - vec2(RIGHT_MARGIN, ROWS_HEIGHT),
        );
        let profile = run.view.profile;
        let points_per_metre = f64::from(plot.width()) / (profile.end - profile.start).max(1.0);
        let column_count = (plot.width() / COLUMN_WIDTH).max(1.0) as usize;
        let columns: Vec<Column> = (0..=column_count)
            .filter_map(|index| {
                let x = plot.left() + plot.width() * index as f32 / column_count as f32;
                let along = profile.start + f64::from(x - plot.left()) / points_per_metre;
                let sample = line.sample(run.overlay, along)?;
                let ground = run.editor.layers().ground_height(plan(sample.position));
                Some(Column {
                    x,
                    rail: sample.position.y,
                    ground,
                })
            })
            .collect();

        let heights = columns
            .iter()
            .flat_map(|column| [Some(column.rail), column.ground])
            .flatten();
        let (low, high) = heights
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), height| {
                (low.min(height), high.max(height))
            });
        let (low, high) = if low <= high { (low, high) } else { (0.0, 1.0) };
        let fitted = f64::from(plot.height().max(1.0))
            / (high - low + 0.8).max(LEAST_HEIGHT_RANGE)
            / points_per_metre;
        let vertical_scale = profile.vertical_scale.map_or_else(
            || fitted.floor().clamp(1.0, LARGEST_VERTICAL_SCALE),
            f64::from,
        );
        let mut heights = HeightScale {
            points_per_metre: points_per_metre * vertical_scale,
            middle: f64::midpoint(low, high),
        };
        // The height under the pointer must not depend on what it changes.
        if let Some(ProfileDrag::Point {
            heights: frozen, ..
        }) = &self.drag
        {
            heights = *frozen;
        }
        Chart {
            rect: area,
            plot,
            start: profile.start,
            points_per_metre,
            vertical_scale: heights.points_per_metre / points_per_metre,
            heights,
            columns,
        }
    }

    fn handle_pointer(
        &mut self,
        ui: &Ui,
        response: &Response,
        chart: &Chart,
        run: &mut EditorRun<'_>,
        next_gesture: &mut u64,
    ) {
        let Some(line) = &self.line else {
            return;
        };
        if let Some(pointer) = response.hover_pos() {
            let is_over_line = chart.plot.x_range().contains(pointer.x);
            self.pointed = is_over_line.then(|| chart.along(pointer.x));
            let steps = ui.input(|input| input.smooth_scroll_delta().y) / 50.0;
            if steps != 0.0 {
                let factor = ZOOM_PER_STEP.powf(-f64::from(steps));
                let centre = chart.along(pointer.x);
                let profile = &mut run.view.profile;
                profile.is_following = false;
                profile.start = centre - (centre - profile.start) * factor;
                profile.end = centre + (profile.end - centre) * factor;
            }
            if find_point(chart, line, run, pointer).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            }
        }

        if response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = ui.input(|input| input.pointer.press_origin())
        {
            self.drag = Some(begin_drag(chart, line, run, origin, next_gesture));
        }
        if let Some(pointer) = response.interact_pointer_pos()
            && response.dragged()
        {
            match &self.drag {
                Some(ProfileDrag::Pan) => {
                    let movement = f64::from(response.drag_delta().x) / chart.points_per_metre;
                    let profile = &mut run.view.profile;
                    if movement != 0.0 {
                        profile.is_following = false;
                        let furthest = line.length - (profile.end - profile.start);
                        let start = (profile.start - movement).clamp(0.0, furthest.max(0.0));
                        profile.end += start - profile.start;
                        profile.start = start;
                    }
                }
                Some(ProfileDrag::Point {
                    gesture,
                    segment,
                    distance,
                    stretch,
                    ..
                }) if response.drag_delta() != Vec2::ZERO => {
                    let height = (chart.height(pointer.y) * 100.0).round() / 100.0;
                    let command = EditCommand::SetGradient {
                        segment: segment.id,
                        start_distance: stretch.0,
                        end_distance: stretch.1,
                        per_mille: gradient_towards(segment, *stretch, *distance, height),
                    };
                    run.drag(*gesture, command);
                }
                _ => {}
            }
        }
        if response.drag_stopped() {
            if let Some(ProfileDrag::Structure { kind, start }) = self.drag
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let end = chart.along(pointer.x);
                let commands = line
                    .stretches(start.min(end), start.max(end))
                    .into_iter()
                    .map(
                        |(segment, start_distance, end_distance)| EditCommand::SetStructure {
                            segment,
                            start_distance,
                            end_distance,
                            kind: Some(kind),
                        },
                    )
                    .collect();
                run.apply_all(commands);
            }
            self.drag = None;
        }
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            click(chart, line, run, pointer);
        }
    }

    fn paint(&self, ui: &Ui, chart: &Chart, run: &EditorRun<'_>) {
        let Some(line) = &self.line else {
            return;
        };
        let painter = ui.painter_at(chart.rect);
        let border = Stroke::new(1.0, DARK.border);
        paint_heights(ui, chart);

        let mut mesh = LineMesh::new(chart.rect, ui.pixels_per_point());
        for pair in chart.columns.windows(2) {
            if let (Some(start), Some(end)) = (pair[0].ground, pair[1].ground) {
                let bottom = chart.plot.bottom();
                let top = |height: f64| chart.y(height).min(bottom);
                mesh.quad(
                    [
                        pos2(pair[0].x, top(start)),
                        pos2(pair[1].x, top(end)),
                        pos2(pair[1].x, bottom),
                        pos2(pair[0].x, bottom),
                    ],
                    GROUND,
                );
            }
        }
        mesh.show(&painter);
        let names = paint_structures(ui, chart, line, run);
        let mut mesh = LineMesh::new(chart.rect, ui.pixels_per_point());
        for pair in chart.columns.windows(2) {
            let ends = [&pair[0], &pair[1]].map(|column| pos2(column.x, chart.y(column.rail)));
            mesh.line(ends, 2.0, RAIL);
        }
        mesh.show(&painter);
        paint_names(ui, chart, names);

        for index in 0..3 {
            let top = chart.row(index).top();
            painter.hline(chart.rect.x_range(), top, border);
        }
        let place_name = if line.has_kilometre_points {
            "KP"
        } else {
            "km"
        };
        for (index, name) in ["Grad. ‰", "Layout", place_name].into_iter().enumerate() {
            let position = pos2(chart.rect.left() + 8.0, chart.row(index).center().y);
            show_text(ui, position, Align2::LEFT_CENTER, name, DARK.muted);
        }
        paint_gradients(ui, chart, line, run);
        paint_layout(ui, chart, line, run);
        paint_places(ui, chart, line);

        if run.view.mode == Mode::Profile {
            for (_, along, height) in movable_points(line, run) {
                let centre = pos2(chart.x(along), chart.y(height));
                if chart.plot.contains(centre) {
                    painter.circle(centre, POINT_RADIUS, SELECTED, Stroke::new(1.5, INK));
                }
            }
        }
        if let Some(along) = self.pointed {
            let x = chart.x(along);
            if chart.plot.x_range().contains(x) {
                let y = chart.rect.top() + 18.0..=chart.row(2).top();
                painter.vline(x, y, Stroke::new(1.0, Color32::WHITE));
            }
            if let Some(ProfileDrag::Structure { start, .. }) = self.drag
                && let Some((first, last)) = chart.x_range(start.min(along), start.max(along))
            {
                let chosen = Rect::from_x_y_ranges(first..=last, chart.plot.y_range());
                painter.rect_filled(chosen, CornerRadius::ZERO, SELECTED.gamma_multiply(0.14));
            }
        }
    }
}

struct FoundPoint {
    segment: SegmentId,
    distance: f64,
    stretch: (f64, f64),
}

/// Those between two gradients of the same segment that the core can move, with their place along
/// the line and their height.
fn movable_points<'a>(
    line: &'a ProfileLine,
    run: &'a EditorRun<'_>,
) -> impl Iterator<Item = (FoundPoint, f64, f64)> + 'a {
    line.cells.windows(2).filter_map(move |pair| {
        if pair[0].segment != pair[1].segment {
            return None;
        }
        // Along a segment that the line follows backwards, cells come in the other order.
        let is_reversed = pair[0].cell.start.distance > pair[1].cell.start.distance;
        let (before, after) = if is_reversed {
            (pair[1].cell, pair[0].cell)
        } else {
            (pair[0].cell, pair[1].cell)
        };
        let segment = find_segment(run.editor, pair[0].segment)?;
        let distance = before.end.distance;
        let stretch = stretch_moving(
            segment,
            (before.start.distance, distance, after.end.distance),
        )?;
        let point = FoundPoint {
            segment: segment.id,
            distance,
            stretch,
        };
        Some((point, pair[0].end, before.end.height))
    })
}

fn find_point(
    chart: &Chart,
    line: &ProfileLine,
    run: &EditorRun<'_>,
    pointer: Pos2,
) -> Option<FoundPoint> {
    if run.view.mode != Mode::Profile || !chart.plot.expand(GRAB_RADIUS).contains(pointer) {
        return None;
    }
    movable_points(line, run)
        .map(|(point, along, height)| {
            let distance = pos2(chart.x(along), chart.y(height)).distance(pointer);
            (point, distance)
        })
        .filter(|(_, distance)| *distance <= GRAB_RADIUS)
        .min_by(|first, second| first.1.total_cmp(&second.1))
        .map(|(point, _)| point)
}

/// Anywhere on a gradient, for a new point.
fn point_at(line: &ProfileLine, run: &EditorRun<'_>, along: f64) -> Option<FoundPoint> {
    let (id, distance) = line.track_place(along)?;
    let segment = find_segment(run.editor, id)?;
    let cell = line
        .cells
        .iter()
        .find(|cell| cell.segment == id && (cell.start..=cell.end).contains(&along))?;
    let stretch = stretch_moving(
        segment,
        (cell.cell.start.distance, distance, cell.cell.end.distance),
    )?;
    Some(FoundPoint {
        segment: id,
        distance,
        stretch,
    })
}

fn begin_drag(
    chart: &Chart,
    line: &ProfileLine,
    run: &EditorRun<'_>,
    origin: Pos2,
    next_gesture: &mut u64,
) -> ProfileDrag {
    let along = chart.along(origin.x);
    let is_in_plot = chart.plot.contains(origin);
    let found = match run.view.tool {
        Tool::Bridge | Tool::Tunnel if is_in_plot => {
            let kind = if run.view.tool == Tool::Bridge {
                StructureKind::Bridge
            } else {
                StructureKind::Tunnel
            };
            return ProfileDrag::Structure { kind, start: along };
        }
        Tool::GradientPoint if is_in_plot => {
            find_point(chart, line, run, origin).or_else(|| point_at(line, run, along))
        }
        _ => find_point(chart, line, run, origin),
    };
    let moved = found.and_then(|point| {
        let segment = find_segment(run.editor, point.segment)?.clone();
        Some((point, segment))
    });
    let Some((point, segment)) = moved else {
        return ProfileDrag::Pan;
    };
    *next_gesture += 1;
    ProfileDrag::Point {
        gesture: *next_gesture,
        segment: Box::new(segment),
        distance: point.distance,
        stretch: point.stretch,
        heights: chart.heights,
    }
}

fn click(chart: &Chart, line: &ProfileLine, run: &mut EditorRun<'_>, pointer: Pos2) {
    let along = chart.along(pointer.x);
    if chart.row(0).contains(pointer) {
        let mut cells = line.cells.iter();
        if let Some(cell) = cells.find(|cell| (cell.start..=cell.end).contains(&along)) {
            run.select(vec![ElementId::ProfileElement {
                segment: cell.segment,
                index: cell.cell.element,
            }]);
        }
        return;
    }
    if chart.row(1).contains(pointer) {
        let mut elements = line.elements.iter();
        if let Some(element) = elements.find(|known| (known.start..=known.end).contains(&along)) {
            run.select(vec![ElementId::LayoutElement {
                segment: element.segment,
                index: element.index,
            }]);
        }
        return;
    }
    if !chart.plot.x_range().contains(pointer.x) {
        return;
    }
    if run.view.tool == Tool::GradientPoint {
        if let Some(point) = point_at(line, run, along)
            && let Some(segment) = find_segment(run.editor, point.segment)
        {
            let height = chart.height(pointer.y);
            let per_mille = gradient_towards(segment, point.stretch, point.distance, height);
            run.apply(EditCommand::SetGradient {
                segment: point.segment,
                start_distance: point.stretch.0,
                end_distance: point.stretch.1,
                per_mille,
            });
        }
        return;
    }
    let margin = f64::from(LEAST_STRUCTURE_WIDTH) / chart.points_per_metre;
    let is_at = |start: f64, end: f64| (start - margin..=end + margin).contains(&along);
    if let Some((problem, ..)) =
        missing_structures(line, run).find(|(_, _, start, end)| is_at(*start, *end))
    {
        let problem = Box::new(problem.clone());
        run.actions.push(EditorAction::ShowProblem(problem));
        return;
    }
    let structures = &run.editor.content().track.structures;
    let clicked = structures.iter().position(|structure| {
        let range = (structure.start_distance, structure.end_distance);
        line.range(structure.segment, range)
            .is_some_and(|(start, end)| is_at(start, end))
    });
    if let Some(index) = clicked {
        run.select(vec![ElementId::Structure(index)]);
        return;
    }
    if let Some(sample) = line.sample(run.overlay, along) {
        run.view.viewpoint.centre = sample.position;
    }
}

/// The problems that a bridge or a tunnel would solve, along the line.
fn missing_structures<'a>(
    line: &'a ProfileLine,
    run: &EditorRun<'a>,
) -> impl Iterator<Item = (&'a Problem, StructureKind, f64, f64)> + use<'a> {
    run.editor.problems().iter().filter_map(move |problem| {
        let EditCommand::SetStructure {
            segment,
            start_distance,
            end_distance,
            kind: Some(kind),
        } = problem.fix.as_ref()?.command
        else {
            return None;
        };
        let (start, end) = line.range(segment, (start_distance, end_distance))?;
        Some((problem, kind, start, end))
    })
}

fn paint_heights(ui: &Ui, chart: &Chart) {
    let step = HEIGHT_STEPS
        .into_iter()
        .find(|step| step * chart.heights.points_per_metre > LEAST_HEIGHT_STEP)
        .unwrap_or(100.0);
    let line = Stroke::new(1.0, DARK.border.gamma_multiply(0.55));
    let first = (chart.height(chart.plot.bottom()) / step).ceil() as i64;
    let last = (chart.height(chart.rect.top() + 12.0) / step).floor() as i64;
    for index in first..=last {
        let height = index as f64 * step;
        let y = chart.y(height);
        ui.painter_at(chart.rect)
            .hline(chart.plot.x_range(), y, line);
        if y < chart.plot.bottom() - 5.0 {
            let position = pos2(chart.plot.left() - 8.0, y);
            let text = format!("{height} m");
            show_text(ui, position, Align2::RIGHT_CENTER, &text, DARK.muted);
        }
    }
}

struct NameAbove {
    x: f32,
    text: String,
    is_problem: bool,
}

/// Returns what to write above them.
fn paint_structures(
    ui: &Ui,
    chart: &Chart,
    line: &ProfileLine,
    run: &EditorRun<'_>,
) -> Vec<NameAbove> {
    let painter = ui.painter_at(chart.rect);
    let mut names = Vec::new();
    let mut paint = |start: f64, end: f64, name: String, is_chosen: bool, is_problem: bool| {
        let Some((left, right)) = chart.x_range(start, end) else {
            return;
        };
        let right = right.max(left + LEAST_STRUCTURE_WIDTH);
        let middle = f64::midpoint(start, end);
        let Some(sample) = line.sample(run.overlay, middle) else {
            return;
        };
        let top = chart.y(sample.position.y);
        if is_problem {
            let position = plan(sample.position);
            let ground = chart.y(height_of_ground(run.editor, position));
            let gap = Rect::from_x_y_ranges(left..=right, top.min(ground)..=top.max(ground));
            let stroke = Stroke::new(1.0, DARK.warning);
            paint_hatching(&ui.painter_at(gap.intersect(chart.rect)), gap);
            painter.rect_stroke(gap, CornerRadius::ZERO, stroke, StrokeKind::Inside);
        } else {
            let deck = Rect::from_min_max(pos2(left, top), pos2(right, top + 7.0));
            painter.rect_filled(deck, CornerRadius::ZERO, BRIDGE);
        }
        if is_chosen {
            let zone =
                Rect::from_x_y_ranges(left..=right, chart.rect.top() + 1.0..=chart.plot.bottom());
            painter.rect(
                zone,
                CornerRadius::ZERO,
                SELECTED.gamma_multiply(0.14),
                Stroke::new(1.0, SELECTED),
                StrokeKind::Inside,
            );
        }
        names.push(NameAbove {
            x: f32::midpoint(left, right),
            text: name,
            is_problem,
        });
    };
    for (problem, kind, start, end) in missing_structures(line, run) {
        let shown = run.view.shown_problem.as_ref();
        let is_chosen = shown.is_some_and(|shown| shown.position == problem.position);
        let name = match kind {
            StructureKind::Bridge => "Not on a bridge",
            StructureKind::Tunnel => "Not in a tunnel",
            StructureKind::Covered => "Not covered",
        };
        paint(start, end, name.to_owned(), is_chosen, true);
    }
    let track = &run.editor.content().track;
    for (index, structure) in track.structures.iter().enumerate() {
        let range = (structure.start_distance, structure.end_distance);
        if let Some((start, end)) = line.range(structure.segment, range) {
            let selection = run.editor.selection();
            let is_chosen = selection.contains(&ElementId::Structure(index));
            let name = structure_name(structure.kind).to_owned();
            paint(start, end, name, is_chosen, false);
        }
    }
    let mut stations: Vec<&str> = Vec::new();
    for platform in &track.platforms {
        let middle = f64::midpoint(platform.start_distance, platform.end_distance);
        let Some(along) = line.along(platform.segment, middle) else {
            continue;
        };
        let x = chart.x(along);
        if chart.plot.x_range().contains(x) && !stations.contains(&platform.station.as_str()) {
            stations.push(&platform.station);
            names.push(NameAbove {
                x,
                text: platform.station.clone(),
                is_problem: false,
            });
        }
    }
    names
}

fn paint_hatching(painter: &Painter, rect: Rect) {
    let height = rect.height();
    let mut left = rect.left() - height;
    while left < rect.right() {
        let ends = [pos2(left, rect.bottom()), pos2(left + height, rect.top())];
        painter.line_segment(ends, Stroke::new(2.0, DARK.warning));
        left += 10.0;
    }
}

/// Problems come first, then from left to right. A name that has no room is left out.
fn paint_names(ui: &Ui, chart: &Chart, mut names: Vec<NameAbove>) {
    names.sort_by(|first, second| {
        let by_problem = second.is_problem.cmp(&first.is_problem);
        by_problem.then(first.x.total_cmp(&second.x))
    });
    let mut taken: Vec<(f32, f32)> = Vec::new();
    for name in names {
        let half = text_width(ui, &name.text) / 2.0 + 6.0;
        let (low, high) = (chart.plot.left() + half, chart.plot.right() - half);
        if low > high {
            continue;
        }
        let x = name.x.clamp(low, high);
        if taken
            .iter()
            .any(|&(left, right)| x + half > left && x - half < right)
        {
            continue;
        }
        taken.push((x - half, x + half));
        let colour = if name.is_problem {
            DARK.warning
        } else {
            DARK.text
        };
        let position = pos2(x, chart.rect.top() + 10.0);
        show_text(ui, position, Align2::CENTER_CENTER, &name.text, colour);
    }
}

fn paint_gradients(ui: &Ui, chart: &Chart, line: &ProfileLine, run: &EditorRun<'_>) {
    let row = chart.row(0);
    for cell in &line.cells {
        let Some((left, right)) = chart.x_range(cell.start, cell.end) else {
            continue;
        };
        let rect = Rect::from_x_y_ranges(left..=right, row.y_range());
        let element = ElementId::ProfileElement {
            segment: cell.segment,
            index: cell.cell.element,
        };
        if run.editor.selection().contains(&element) {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, DARK.accent);
        }
        ui.painter()
            .vline(right, row.y_range(), Stroke::new(1.0, DARK.border));
        let mut text = if cell.per_mille.abs() < 0.05 {
            "0".to_owned()
        } else {
            format!("{:+.1}", cell.per_mille)
        };
        if !cell.is_official && rect.width() > 180.0 {
            text.push_str(", from the ground");
        }
        if rect.width() > text_width(ui, &text) + 4.0 {
            show_text(ui, rect.center(), Align2::CENTER_CENTER, &text, DARK.text);
        }
    }
}

/// Curves to the right are drawn above the middle of the row.
fn paint_layout(ui: &Ui, chart: &Chart, line: &ProfileLine, run: &EditorRun<'_>) {
    let row = chart.row(1);
    let painter = ui.painter_at(row);
    for element in &line.elements {
        let Some((left, right)) = chart.x_range(element.start, element.end) else {
            continue;
        };
        let id = ElementId::LayoutElement {
            segment: element.segment,
            index: element.index,
        };
        let is_selected = run.editor.selection().contains(&id);
        let rect = Rect::from_x_y_ranges(left..=right, row.y_range());
        if is_selected {
            painter.rect_filled(rect, CornerRadius::ZERO, DARK.accent);
        }
        let level = |curvature: f64| {
            let side = if curvature == 0.0 {
                0.0
            } else {
                curvature.signum() as f32
            };
            row.center().y - 6.0 * side
        };
        let (first, last) = element.curvatures;
        let ends = [
            pos2(chart.x(element.start), level(first)),
            pos2(chart.x(element.end), level(last)),
        ];
        painter.line_segment(ends, Stroke::new(1.5, DARK.text));
        if !element.is_arc {
            continue;
        }
        let side = if first > 0.0 { "right" } else { "left" };
        let text = format!("{} m {side}", thousands(first.recip().abs(), 0));
        let width = text_width(ui, &text) + 8.0;
        if rect.width() > width {
            let back = Rect::from_center_size(rect.center(), vec2(width, ROW_HEIGHT - 4.0));
            let fill = if is_selected { DARK.accent } else { DARK.field };
            painter.rect_filled(back, CornerRadius::ZERO, fill);
            show_text(ui, rect.center(), Align2::CENTER_CENTER, &text, DARK.text);
        }
    }
}

fn paint_places(ui: &Ui, chart: &Chart, line: &ProfileLine) {
    let row = chart.row(2);
    let step = PLACE_STEPS
        .into_iter()
        .find(|step| step * chart.points_per_metre > LEAST_PLACE_STEP)
        .unwrap_or(10_000.0);
    let digits = if step < 100.0 { 2 } else { 1 };
    let end = chart.along(chart.plot.right());
    let first = (line.place(chart.start) / step).ceil() as i64;
    let last = (line.place(end) / step).floor() as i64;
    for index in first..=last {
        let place = index as f64 * step;
        let Some(along) = line.along_at_place(place) else {
            continue;
        };
        let x = chart.x(along);
        let tick = row.top()..=row.top() + 4.0;
        ui.painter().vline(x, tick, Stroke::new(1.0, DARK.muted));
        if x > chart.plot.left() + 16.0 && x < chart.plot.right() - 20.0 {
            let text = format!("{:.digits$}", place / 1000.0);
            let position = pos2(x, row.center().y + 1.0);
            show_text(ui, position, Align2::CENTER_CENTER, &text, DARK.text);
        }
    }
}
