//! How far the route is from what the sources say.

use egui::{Align2, CornerRadius, Shape, Stroke, StrokeKind, Ui, pos2};
use glam::DVec2;
use railer_import::{
    CurveSection, ElevationContent, ElevationGrid, GradientSection, LineSection, RailwayPoint,
    RailwayPointKind, RunningDirection,
};
use railer_sim::format::track::SegmentId;

use super::EditorRun;
use super::colours::source_colour;
use super::fields::SourceRow;
use crate::editor::layers::LayerData;
use crate::editor::overlay::{LineSample, SourceLook};
use crate::editor::survey::plan;
use crate::interface::style::DARK;
use crate::interface::widgets::{allocate_row, show_text};

/// Beyond, a track is reported as a problem, in metres.
pub const LARGEST_DEVIATION: f64 = 1.5;
/// Beyond, the nearest track of the source is another one.
const LARGEST_SOURCE_OFFSET: f64 = 10.0;
/// Beyond, a signal of the source is another one, in metres.
const LARGEST_SIGNAL_OFFSET: f64 = 200.0;
const COMPARED_PLACES: usize = 120;
const CHART_HEIGHT: f32 = 62.0;
const CHART_POINTS_PER_METRE: f32 = 9.0;

pub struct TrackDeviation {
    segment: SegmentId,
    start: f64,
    end: f64,
    /// Metres to the right of the source, evenly spaced. Missing where the source has no track.
    offsets: Vec<Option<f64>>,
    pub largest: f64,
    pub largest_distance: f64,
    /// Where the source has the track, there.
    pub source_position: DVec2,
    mean: f64,
}

/// Between two distances along a segment. Nothing without a source for the tracks.
pub fn track_deviation(
    run: &EditorRun<'_>,
    segment: SegmentId,
    (start, end): (f64, f64),
) -> Option<TrackDeviation> {
    let source = run.overlay.track_source(run.editor)?;
    let line = run.overlay.line(segment)?;
    let mut deviation = TrackDeviation {
        segment,
        start,
        end,
        offsets: Vec::with_capacity(COMPARED_PLACES + 1),
        largest: 0.0,
        largest_distance: start,
        source_position: DVec2::ZERO,
        mean: 0.0,
    };
    let mut sum = 0.0;
    for index in 0..=COMPARED_PLACES {
        let sample = line.at(start + (end - start) * index as f64 / COMPARED_PLACES as f64);
        let position = plan(sample.position);
        let nearest = source.nearest_track(position, LARGEST_SOURCE_OFFSET);
        let offset = nearest.map(|nearest| {
            let offset = (position - nearest.position).dot(sample.right);
            sum += offset.abs();
            if offset.abs() >= deviation.largest {
                deviation.largest = offset.abs();
                deviation.largest_distance = sample.distance;
                deviation.source_position = nearest.position;
            }
            offset
        });
        deviation.offsets.push(offset);
    }
    let compared_count = deviation.offsets.iter().flatten().count();
    deviation.mean = sum / compared_count as f64;
    (compared_count > 0).then_some(deviation)
}

impl TrackDeviation {
    pub fn rows(&self, run: &EditorRun<'_>) -> Vec<SourceRow> {
        let place = run.overlay.line(self.segment).map(|line| {
            let place = line.place_text(self.largest_distance);
            format!("{} {place}", line.place_name())
        });
        vec![
            SourceRow {
                source: "OpenStreetMap, largest".to_owned(),
                value: place.unwrap_or_default(),
                deviation: format!("{:.1} m", self.largest),
                is_too_far: self.largest > LARGEST_DEVIATION,
            },
            SourceRow {
                source: "OpenStreetMap, mean".to_owned(),
                value: String::new(),
                deviation: format!("{:.1} m", self.mean),
                is_too_far: false,
            },
        ]
    }

    /// The offsets along the element, between the limits.
    pub fn show_chart(&self, ui: &mut Ui, run: &EditorRun<'_>) {
        let row = allocate_row(ui, CHART_HEIGHT + 6.0);
        let chart = row.with_min_y(row.top() + 6.0);
        let painter = ui.painter_at(chart);
        painter.rect(
            chart,
            CornerRadius::ZERO,
            DARK.field,
            Stroke::new(1.0, DARK.border),
            StrokeKind::Inside,
        );
        let middle = chart.center().y;
        let limit = LARGEST_DEVIATION as f32 * CHART_POINTS_PER_METRE;
        for y in [middle - limit, middle + limit] {
            let ends = [pos2(chart.left(), y), pos2(chart.right(), y)];
            painter.extend(Shape::dashed_line(
                &ends,
                Stroke::new(1.0, DARK.warning),
                4.0,
                4.0,
            ));
        }
        painter.hline(
            chart.x_range(),
            middle,
            Stroke::new(1.0, source_colour(SourceLook::RealTracks)),
        );
        let half_height = CHART_HEIGHT / 2.0 - 1.0;
        let point_of = |index: usize, offset: f64| {
            let x = chart.left() + chart.width() * index as f32 / COMPARED_PLACES as f32;
            let y = (offset as f32 * CHART_POINTS_PER_METRE).clamp(-half_height, half_height);
            pos2(x, middle - y)
        };
        for (index, pair) in self.offsets.windows(2).enumerate() {
            if let [Some(start), Some(end)] = *pair {
                painter.line_segment(
                    [point_of(index, start), point_of(index + 1, end)],
                    Stroke::new(1.6, DARK.text),
                );
            }
        }

        let captions = allocate_row(ui, 20.0);
        let Some(line) = run.overlay.line(self.segment) else {
            return;
        };
        let limit = format!("limit ±{LARGEST_DEVIATION} m");
        for (position, anchor, text) in [
            (
                captions.left_center(),
                Align2::LEFT_CENTER,
                line.place_text(self.start),
            ),
            (captions.center(), Align2::CENTER_CENTER, limit),
            (
                captions.right_center(),
                Align2::RIGHT_CENTER,
                line.place_text(self.end),
            ),
        ] {
            show_text(ui, position, anchor, &text, DARK.muted);
        }
    }
}

/// The section of an official list that is about this place of a line.
fn find_section<'a, T>(
    run: &EditorRun<'_>,
    sample: &LineSample,
    sections: impl Iterator<Item = &'a T>,
    section_of: impl Fn(&T) -> &LineSection,
) -> Option<&'a T> {
    let place = run.editor.layers().kilometre_place(plan(sample.position))?;
    let mut sections = sections;
    sections.find(|candidate| {
        let section = section_of(candidate);
        section.line == place.line
            && (section.start_kilometre_point..=section.end_kilometre_point)
                .contains(&place.kilometre_point)
    })
}

pub fn official_curve<'a>(run: &EditorRun<'a>, sample: &LineSample) -> Option<&'a CurveSection> {
    let features = run.editor.layers().features();
    let curves = features.flat_map(|(_, features)| &features.curves);
    find_section(run, sample, curves, |curve| &curve.section)
}

pub fn official_gradient<'a>(
    run: &EditorRun<'a>,
    sample: &LineSample,
) -> Option<&'a GradientSection> {
    let features = run.editor.layers().features();
    let gradients = features.flat_map(|(_, features)| &features.gradients);
    find_section(run, sample, gradients, |gradient| &gradient.section)
}

/// Kilometre point, in metres, of the nearest signal or sign of a source for the same trains.
pub fn official_signal(
    run: &EditorRun<'_>,
    sample: &LineSample,
    is_increasing: bool,
    is_same: impl Fn(&RailwayPoint) -> bool,
) -> Option<f64> {
    let layers = run.editor.layers();
    let place = layers.kilometre_place(plan(sample.position))?;
    let direction = if is_increasing {
        RunningDirection::IncreasingKilometrePoints
    } else {
        RunningDirection::DecreasingKilometrePoints
    };
    layers
        .features()
        .flat_map(|(_, features)| &features.points)
        .filter(|point| {
            point.kind == RailwayPointKind::Signal
                && point.direction == Some(direction)
                && point.line.as_deref() == Some(place.line)
                && is_same(point)
        })
        .filter_map(|point| {
            let kilometre_point = point.kilometre_point?;
            let offset = (kilometre_point - place.kilometre_point).abs();
            (offset <= LARGEST_SIGNAL_OFFSET).then_some((offset, kilometre_point))
        })
        .min_by(|first, second| first.0.total_cmp(&second.0))
        .map(|(_, kilometre_point)| kilometre_point)
}

/// Metres to the nearest switch of a source.
pub fn nearest_switch(run: &EditorRun<'_>, position: DVec2) -> Option<f64> {
    run.editor
        .layers()
        .features()
        .flat_map(|(_, features)| &features.points)
        .filter(|point| point.kind == RailwayPointKind::Switch)
        .filter_map(|point| Some(point.position?.distance(position)))
        .min_by(f64::total_cmp)
}

/// What each source of heights says of a place: its name, the height, and whether it is that of the
/// bare ground.
pub fn surveyed_heights(run: &EditorRun<'_>, position: DVec2) -> Vec<(String, f64, bool)> {
    let layers = run.editor.layers().iter();
    layers
        .filter_map(|(_, layer)| {
            let LayerData::Elevation(grids) = &layer.data else {
                return None;
            };
            let content = layer.source.elevation;
            if content == ElevationContent::HeightAboveGround {
                return None;
            }
            let height = grids
                .iter()
                .find_map(|grid| nearest_height(grid, position))?;
            let is_ground = content == ElevationContent::Ground;
            Some((layer.source.name.clone(), height, is_ground))
        })
        .collect()
}

fn nearest_height(grid: &ElevationGrid, position: DVec2) -> Option<f64> {
    let column = ((position.x - grid.west) / grid.spacing).round();
    let row = ((grid.north - position.y) / grid.spacing).round();
    let is_covered =
        (0.0..grid.columns as f64).contains(&column) && (0.0..grid.rows as f64).contains(&row);
    if !is_covered {
        return None;
    }
    let height = grid.heights[row as usize * grid.columns + column as usize];
    height.is_finite().then(|| f64::from(height))
}
