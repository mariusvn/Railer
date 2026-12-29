//! The profile of the selected path, docked under the view: its heights, the ground before and after
//! the terrain layers, and the slope between its points.

use std::sync::Arc;

use egui::{
    Align2, CornerRadius, CursorIcon, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};
use glam::DVec2;
use railer_sim::format::scenery::{SceneryFile, SceneryId};
use railer_sim::format::terrain_layers::{
    HeightChange, PathPoint, TerrainEffectKind, TerrainLayer, TerrainShape,
};

use super::EditorRun;
use super::colours::{GROUND, INK, RAIL, SELECTED};
use super::fields::{PANEL_HEADER_HEIGHT, show_panel_header};
use super::line_mesh::LineMesh;
use railer_editor::Editor;
use railer_editor::commands::EditCommand;
use railer_editor::terrain_layers::layers_below;
use railer_scenery::terrain::{TerrainLayers, path_curve};
use railer_widgets::style::{DARK, heading_font};
use railer_widgets::widgets::{ButtonKind, show_button, show_text, text_width};

const LEFT_MARGIN: f32 = 58.0;
const RIGHT_MARGIN: f32 = 22.0;
const TOP_MARGIN: f32 = 12.0;
const BOTTOM_MARGIN: f32 = 26.0;
const LARGEST_SAMPLE_COUNT: usize = 400;
const HEIGHT_STEPS: [f64; 5] = [1.0, 2.0, 5.0, 10.0, 20.0];
const MOST_HEIGHT_LINES: f64 = 4.0;
/// Half of the side of the zone that grabs a point.
const GRAB_REACH: f32 = 10.0;
const SQUARE_SIDE: f32 = 9.5;
const HEADER_GAP: f32 = 14.0;

/// Kept from one frame to the next.
#[derive(Default)]
pub struct PathProfile {
    ground: Option<Ground>,
    drag: Option<PointDrag>,
}

/// Measured along a path, again only when what it depends on changes.
// shortcut: ground imported while the path stays selected shows after the next change of the scenery.
struct Ground {
    scenery: Arc<SceneryFile>,
    layer: SceneryId,
    track_revision: u64,
    width: f32,
    /// The layers under this one.
    below: TerrainLayers,
    samples: Vec<Sample>,
    /// Of each point, along the curve.
    point_distances: Vec<f64>,
    slopes: Vec<f64>,
}

struct Sample {
    distance: f64,
    path: f64,
    before: Option<f64>,
    after: Option<f64>,
}

/// Everything is computed from the path as it was: the changes do not add up.
struct PointDrag {
    gesture: u64,
    layer: SceneryId,
    point: usize,
    points: Vec<PathPoint>,
    pointer_height: f32,
    /// The scale must not depend on what it changes.
    range: (f64, f64),
}

struct Chart {
    rect: Rect,
    plot: Rect,
    low: f64,
    high: f64,
    length: f64,
}

impl Chart {
    fn x(&self, distance: f64) -> f32 {
        self.plot.left() + (distance / self.length) as f32 * self.plot.width()
    }

    fn y(&self, height: f64) -> f32 {
        self.plot.bottom()
            - ((height - self.low) / (self.high - self.low)) as f32 * self.plot.height()
    }

    fn metres_per_point(&self) -> f64 {
        (self.high - self.low) / f64::from(self.plot.height().max(1.0))
    }
}

/// Per cent between each point and the next one, along the curve.
pub fn slopes(points: &[PathPoint]) -> Vec<f64> {
    let (places, point_places) = path_curve(points);
    points
        .windows(2)
        .zip(point_places.windows(2))
        .map(|(pair, ends)| {
            let run = places[ends[1]].distance - places[ends[0]].distance;
            let rise = pair[1].height.unwrap_or(0.0) - pair[0].height.unwrap_or(0.0);
            if run > 1e-6 { rise / run * 100.0 } else { 0.0 }
        })
        .collect()
}

impl PathProfile {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        panel: Rect,
        run: &mut EditorRun<'_>,
        last_gesture: &mut u64,
    ) {
        let editor: &Editor = run.editor;
        let Some(layer) = editor.selected_terrain_layer() else {
            return;
        };
        let TerrainShape::Path { points } = &layer.shape else {
            return;
        };
        ui.painter()
            .rect_filled(panel, CornerRadius::ZERO, DARK.field);
        let header = panel.with_max_y(panel.top() + PANEL_HEADER_HEIGHT);
        let area = panel.with_min_y(header.bottom());
        let is_followed = is_followed(layer);
        self.measure(editor, layer, points, area.width());
        let Some(ground) = &self.ground else {
            return;
        };
        show_header(ui, header, run, layer, points, is_followed, ground);

        let chart = self.chart(area, layer.id, ground, is_followed);
        let id = ui.make_persistent_id("path profile chart");
        let response = ui.interact(area, id, Sense::click_and_drag());
        if is_followed {
            self.handle_pointer(ui, &response, &chart, run, layer.id, points, last_gesture);
        } else {
            self.drag = None;
        }
        if let Some(ground) = &self.ground {
            let chosen = run.view.terrain.chosen_point;
            paint(ui, &chart, ground, is_followed.then_some(points), chosen);
        }
    }

    fn measure(&mut self, editor: &Editor, layer: &TerrainLayer, points: &[PathPoint], width: f32) {
        let scenery = &editor.content().scenery;
        let is_current = self.ground.as_ref().is_some_and(|ground| {
            Arc::ptr_eq(&ground.scenery, scenery)
                && ground.layer == layer.id
                && ground.track_revision == editor.layers().track_revision
                && (ground.width - width).abs() < 0.5
        });
        if !is_current {
            self.ground = Some(measure_ground(editor, layer, points, width));
        }
    }

    fn chart(&self, area: Rect, layer: SceneryId, ground: &Ground, is_followed: bool) -> Chart {
        let plot = Rect::from_min_max(
            area.min + vec2(LEFT_MARGIN, TOP_MARGIN),
            area.max - vec2(RIGHT_MARGIN, BOTTOM_MARGIN),
        );
        let heights = ground.samples.iter().flat_map(|sample| {
            let path = is_followed.then_some(sample.path);
            [sample.before, sample.after, path].into_iter().flatten()
        });
        let (low, high) = heights
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), height| {
                (low.min(height), high.max(height))
            });
        let (low, high) = if low <= high { (low, high) } else { (0.0, 0.0) };
        let range = self
            .drag
            .as_ref()
            .filter(|drag| drag.layer == layer)
            .map_or(((low - 0.5).floor(), (high + 0.5).ceil()), |drag| {
                drag.range
            });
        Chart {
            rect: area,
            plot,
            low: range.0,
            high: range.1,
            length: ground
                .point_distances
                .last()
                .copied()
                .unwrap_or_default()
                .max(1e-6),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_pointer(
        &mut self,
        ui: &Ui,
        response: &Response,
        chart: &Chart,
        run: &mut EditorRun<'_>,
        layer: SceneryId,
        points: &[PathPoint],
        last_gesture: &mut u64,
    ) {
        let Some(ground) = &self.ground else {
            return;
        };
        let point_at = |pointer: Pos2| {
            points
                .iter()
                .zip(&ground.point_distances)
                .enumerate()
                .map(|(index, (point, &distance))| {
                    let height = point.height.unwrap_or(0.0);
                    let centre = pos2(chart.x(distance), chart.y(height));
                    (index, (pointer - centre).abs())
                })
                .filter(|(_, offset)| offset.x <= GRAB_REACH && offset.y <= GRAB_REACH)
                .min_by(|first, second| first.1.length().total_cmp(&second.1.length()))
                .map(|(index, _)| index)
        };
        if response.hover_pos().and_then(point_at).is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }

        if response.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|input| input.pointer.press_origin());
            self.drag = origin.and_then(|origin| {
                let point = point_at(origin)?;
                run.view.terrain.chosen_point = Some(point);
                *last_gesture += 1;
                Some(PointDrag {
                    gesture: *last_gesture,
                    layer,
                    point,
                    points: points.to_vec(),
                    pointer_height: origin.y,
                    range: (chart.low, chart.high),
                })
            });
        }
        if let Some(drag) = &self.drag
            && drag.layer == layer
            && response.dragged()
            && response.drag_delta() != Vec2::ZERO
            && let Some(pointer) = response.interact_pointer_pos()
        {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            let mut moved = drag.points.clone();
            if let Some(point) = moved.get_mut(drag.point) {
                let rise = f64::from(drag.pointer_height - pointer.y) * chart.metres_per_point();
                point.height = Some(rounded(point.height.unwrap_or(0.0) + rise));
                run.drag(drag.gesture, change_points(layer, moved));
            }
        }
        if response.drag_stopped() {
            self.drag = None;
        }
        if response.clicked()
            && let Some(point) = response.interact_pointer_pos().and_then(point_at)
        {
            run.view.terrain.chosen_point = Some(point);
        }
    }
}

fn is_followed(layer: &TerrainLayer) -> bool {
    layer.effects.iter().any(|effect| {
        effect.is_enabled
            && matches!(
                effect.kind,
                TerrainEffectKind::Height {
                    change: HeightChange::FollowPath,
                    ..
                }
            )
    })
}

fn measure_ground(
    editor: &Editor,
    layer: &TerrainLayer,
    points: &[PathPoint],
    width: f32,
) -> Ground {
    let scenery = &editor.content().scenery;
    let below = layers_below(scenery, layer.id);

    let (places, point_places) = path_curve(points);
    let count = (width.max(2.0) as usize).min(LARGEST_SAMPLE_COUNT);
    let mut chosen: Vec<usize> = (0..places.len())
        .step_by(places.len().div_ceil(count).max(1))
        .chain(point_places.iter().copied())
        .collect();
    chosen.sort_unstable();
    chosen.dedup();
    let samples = chosen
        .into_iter()
        .map(|index| {
            let place = &places[index];
            let position = DVec2::new(place.position.x, -place.position.y);
            Sample {
                distance: place.distance,
                path: place.height,
                before: editor.layers().shown_ground_height_with(&below, position),
                after: editor.layers().shown_ground_height(position),
            }
        })
        .collect();

    Ground {
        scenery: Arc::clone(scenery),
        layer: layer.id,
        track_revision: editor.layers().track_revision,
        width,
        below,
        samples,
        point_distances: point_places
            .iter()
            .map(|&index| places[index].distance)
            .collect(),
        slopes: slopes(points),
    }
}

fn rounded(height: f64) -> f64 {
    (height * 100.0).round() / 100.0
}

fn change_points(layer: SceneryId, points: Vec<PathPoint>) -> EditCommand {
    EditCommand::ChangeTerrainLayer {
        layer,
        name: None,
        is_visible: None,
        shape: Some(TerrainShape::Path { points }),
        effects: None,
    }
}

fn show_header(
    ui: &Ui,
    header: Rect,
    run: &mut EditorRun<'_>,
    layer: &TerrainLayer,
    points: &[PathPoint],
    is_followed: bool,
    ground: &Ground,
) {
    let title = format!("Profile of {}", layer.name);
    if show_panel_header(ui, header, &title) {
        run.view.panels.profile = false;
    }
    let centre = header.center().y - 0.5;
    let title_width = ui
        .painter()
        .layout_no_wrap(title, heading_font(), DARK.text)
        .size()
        .x;
    let mut left = header.left() + 10.0 + title_width + HEADER_GAP;

    let legends = ["Path", "Ground before", "Ground after"];
    let buttons = ["Even slope", "Put on the ground"];
    let legends_width: f32 = legends
        .iter()
        .map(|text| 24.0 + text_width(ui, text) + HEADER_GAP)
        .sum();
    let buttons_width: f32 = buttons
        .iter()
        .map(|text| 18.0 + text_width(ui, text) + HEADER_GAP)
        .sum();
    if left + legends_width + buttons_width < header.right() - 30.0 {
        for (index, text) in legends.into_iter().enumerate() {
            match index {
                0 => {
                    let stroke = Stroke::new(2.0, SELECTED);
                    ui.painter().hline(left..=left + 18.0, centre, stroke);
                }
                1 => {
                    let ends = [pos2(left, centre), pos2(left + 18.0, centre)];
                    let stroke = Stroke::new(2.0, DARK.muted);
                    ui.painter()
                        .extend(Shape::dashed_line(&ends, stroke, 4.0, 3.0));
                }
                _ => {
                    let swatch = Rect::from_min_size(pos2(left, centre - 4.0), vec2(18.0, 8.0));
                    ui.painter().rect_filled(swatch, CornerRadius::ZERO, GROUND);
                }
            }
            let position = pos2(left + 24.0, centre);
            left =
                show_text(ui, position, Align2::LEFT_CENTER, text, DARK.text).right() + HEADER_GAP;
        }
    }

    let kind = if is_followed {
        ButtonKind::Normal
    } else {
        ButtonKind::Disabled
    };
    for (index, text) in buttons.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(left, centre - 12.0),
            vec2(text_width(ui, text) + 18.0, 24.0),
        );
        left = rect.right() + HEADER_GAP;
        if !show_button(ui, rect, text, text, kind, &DARK) {
            continue;
        }
        let mut changed = points.to_vec();
        if index == 0 {
            even_slope(&mut changed, &ground.point_distances);
        } else {
            for point in &mut changed {
                let position = DVec2::from_array(point.position);
                // Where nothing was imported, the height stays.
                let layers = run.editor.layers();
                if let Some(height) = layers.shown_ground_height_with(&ground.below, position) {
                    point.height = Some(rounded(height));
                }
            }
        }
        if changed != points {
            run.apply(change_points(layer.id, changed));
        }
    }
}

fn even_slope(points: &mut [PathPoint], distances: &[f64]) {
    let height_of = |point: Option<&PathPoint>| point.and_then(|point| point.height);
    let (Some(start), Some(end)) = (height_of(points.first()), height_of(points.last())) else {
        return;
    };
    let Some(&length) = distances.last().filter(|length| **length > 1e-6) else {
        return;
    };
    for (point, &distance) in points.iter_mut().zip(distances) {
        point.height = Some(rounded(start + (end - start) * distance / length));
    }
}

/// `points` only when the path is followed.
fn paint(
    ui: &Ui,
    chart: &Chart,
    ground: &Ground,
    points: Option<&[PathPoint]>,
    chosen: Option<usize>,
) {
    let painter = ui.painter_at(chart.rect);
    let border = Stroke::new(1.0, DARK.border);
    let plot = chart.plot;

    let step = HEIGHT_STEPS
        .into_iter()
        .find(|step| (chart.high - chart.low) / step <= MOST_HEIGHT_LINES)
        .unwrap_or(50.0);
    let first = (chart.low / step).ceil() as i64;
    let last = (chart.high / step).floor() as i64;
    for index in first..=last {
        let height = index as f64 * step;
        let y = chart.y(height);
        painter.hline(plot.x_range(), y, border);
        let position = pos2(chart.rect.left() + 50.0, y);
        let text = format!("{height} m");
        show_text(ui, position, Align2::RIGHT_CENTER, &text, DARK.muted);
    }

    let mut mesh = LineMesh::new(chart.rect, ui.pixels_per_point());
    for pair in ground.samples.windows(2) {
        if let (Some(start), Some(end)) = (pair[0].after, pair[1].after) {
            let [left, right] = [&pair[0], &pair[1]].map(|sample| chart.x(sample.distance));
            mesh.quad(
                [
                    pos2(left, chart.y(start)),
                    pos2(right, chart.y(end)),
                    pos2(right, plot.bottom()),
                    pos2(left, plot.bottom()),
                ],
                GROUND,
            );
        }
    }
    mesh.show(&painter);
    for stretch in ground.samples.split(|sample| sample.before.is_none()) {
        let line: Vec<Pos2> = stretch
            .iter()
            .filter_map(|sample| Some(pos2(chart.x(sample.distance), chart.y(sample.before?))))
            .collect();
        let stroke = Stroke::new(1.5, DARK.muted);
        painter.extend(Shape::dashed_line(&line, stroke, 5.0, 4.0));
    }

    let row = chart.rect.bottom() - 12.0;
    let Some(points) = points else {
        let position = pos2(plot.left(), row);
        let text = "The path lies on the ground. A height effect that follows the path gives it its \
                    own slopes.";
        show_text(ui, position, Align2::LEFT_CENTER, text, DARK.muted);
        return;
    };

    let mut mesh = LineMesh::new(chart.rect, ui.pixels_per_point());
    for pair in ground.samples.windows(2) {
        let ends =
            [&pair[0], &pair[1]].map(|sample| pos2(chart.x(sample.distance), chart.y(sample.path)));
        mesh.line(ends, 2.0, SELECTED);
    }
    mesh.show(&painter);

    for (index, (point, &distance)) in points.iter().zip(&ground.point_distances).enumerate() {
        let x = chart.x(distance);
        painter.vline(x, plot.bottom()..=chart.rect.bottom(), border);
        let centre = pos2(x, chart.y(point.height.unwrap_or(0.0)));
        let is_chosen = chosen == Some(index);
        let fill = if is_chosen { RAIL } else { SELECTED };
        let mut mesh = LineMesh::new(chart.rect, ui.pixels_per_point());
        mesh.square(centre, SQUARE_SIDE, fill, INK);
        mesh.show(&painter);
        if is_chosen {
            let ring = Rect::from_center_size(centre, Vec2::splat(16.0));
            let stroke = Stroke::new(1.0, RAIL);
            painter.rect_stroke(ring, CornerRadius::ZERO, stroke, StrokeKind::Middle);
        }
    }

    for (ends, &slope) in ground.point_distances.windows(2).zip(&ground.slopes) {
        let (left, right) = (chart.x(ends[0]), chart.x(ends[1]));
        let sign = if slope > 0.05 {
            "+"
        } else if slope < -0.05 {
            "−"
        } else {
            ""
        };
        let text = format!("{sign}{:.1} %", slope.abs());
        if right - left > text_width(ui, &text) + 6.0 {
            let position = pos2(f32::midpoint(left, right), row);
            show_text(ui, position, Align2::CENTER_CENTER, &text, DARK.text);
        }
    }
    let position = pos2(chart.rect.left() + 50.0, row);
    show_text(ui, position, Align2::RIGHT_CENTER, "Slope", DARK.muted);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slopes_of_a_straight_path() {
        let points = [(0.0, 10.0), (100.0, 12.0), (200.0, 11.0)].map(|(east, height)| PathPoint {
            position: [east, 0.0],
            height: Some(height),
            width_share: 1.0,
        });
        let found = slopes(&points);
        assert_eq!(found.len(), 2);
        assert!((found[0] - 2.0).abs() < 1e-6);
        assert!((found[1] + 1.0).abs() < 1e-6);
    }
}
