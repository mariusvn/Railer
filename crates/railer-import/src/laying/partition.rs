//! Cuts a list of points into the best few shapes, by dynamic programming.

use glam::DVec2;

use super::alignment::{Pose, heading_of, wrap_angle};
use super::least_squares::solve_rows;
use super::rules::SMALLEST_RADIUS;

/// Residuals above this many tolerances count linearly.
const OUTLIER: f64 = 2.0;
/// Cost of one more shape. Arcs have one more parameter than straights.
const STRAIGHT_COST: f64 = 7.0;
const ARC_COST: f64 = 9.0;
/// Noise of the points, in metres.
const POINT_TOLERANCE: f64 = 0.4;
const SHORTEST_SHAPE: f64 = 40.0;
/// Above this radius, a curve cannot be told from a straight.
const LARGEST_RADIUS: f64 = 12_000.0;
const LONGEST_SPAN: usize = 200;
/// Most that a break in direction between two shapes can cost.
const LARGEST_BREAK_COST: f64 = 50.0;

/// Points `first` to `last`, both included. The next span starts at `last`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Span<Shape> {
    pub first: usize,
    pub last: usize,
    pub shape: Shape,
}

#[derive(Clone, Copy)]
struct Choice<Shape> {
    cost: f64,
    span: Span<Shape>,
    previous_kind: usize,
}

/// `span_cost` gets the first and last points and the kind of shape. `joint_cost` compares two
/// consecutive shapes. Empty when no way covers all the points.
pub(super) fn partition<Shape: Copy>(
    point_count: usize,
    kind_count: usize,
    longest_span: usize,
    span_cost: impl Fn(usize, usize, usize) -> Option<(f64, Shape)>,
    joint_cost: impl Fn(&Shape, &Shape) -> f64,
) -> Vec<Span<Shape>> {
    let mut choices: Vec<Vec<Option<Choice<Shape>>>> = vec![vec![None; kind_count]; point_count];
    for last in 1..point_count {
        for first in last.saturating_sub(longest_span)..last {
            let least_cost = if first == 0 {
                0.0
            } else {
                choices[first]
                    .iter()
                    .flatten()
                    .map(|choice| choice.cost)
                    .fold(f64::INFINITY, f64::min)
            };
            for kind in 0..kind_count {
                let known_cost = choices[last][kind].map_or(f64::INFINITY, |choice| choice.cost);
                if least_cost >= known_cost {
                    continue;
                }
                let Some((cost, shape)) = span_cost(first, last, kind) else {
                    continue;
                };
                let span = Span { first, last, shape };
                let best = if first == 0 {
                    Some((cost, 0))
                } else {
                    choices[first]
                        .iter()
                        .enumerate()
                        .filter_map(|(previous_kind, choice)| {
                            let choice = choice.as_ref()?;
                            let joint = joint_cost(&choice.span.shape, &shape);
                            Some((choice.cost + joint + cost, previous_kind))
                        })
                        .min_by(|first, second| first.0.total_cmp(&second.0))
                };
                if let Some((cost, previous_kind)) = best
                    && cost < known_cost
                {
                    choices[last][kind] = Some(Choice {
                        cost,
                        span,
                        previous_kind,
                    });
                }
            }
        }
    }

    let mut spans = Vec::new();
    let mut choice = choices.last().and_then(|kinds| {
        kinds
            .iter()
            .flatten()
            .min_by(|first, second| first.cost.total_cmp(&second.cost))
    });
    while let Some(&Choice {
        span,
        previous_kind,
        ..
    }) = choice
    {
        spans.push(span);
        choice = choices[span.first][previous_kind].as_ref();
    }
    spans.reverse();
    spans
}

pub(super) fn robust_cost(residuals: &[f64], tolerance: f64) -> f64 {
    residuals
        .iter()
        .map(|residual| {
            let ratio = residual.abs() / tolerance;
            if ratio > OUTLIER {
                2.0 * OUTLIER * ratio - OUTLIER * OUTLIER
            } else {
                ratio * ratio
            }
        })
        .sum()
}

#[derive(Clone, Copy, Debug)]
struct Arc {
    /// 0 for a straight.
    curvature: f64,
    start_heading: f64,
    length: f64,
}

/// Straights and arcs along points, as start distance, end distance and curvature. Two straights
/// never follow each other.
pub(super) fn straights_and_arcs(points: &[DVec2], distances: &[f64]) -> Vec<(f64, f64, f64)> {
    let last_point = points.len().saturating_sub(1);
    // Three points of noise always make a curve, but a line drawn by hand may only have three.
    let shortest_arc = last_point.clamp(2, 3);
    let spans = partition(
        points.len(),
        2,
        LONGEST_SPAN,
        |first, last, kind| {
            let is_straight = kind == 0;
            let length = distances[last] - distances[first];
            if (length < SHORTEST_SHAPE && first > 0 && last < last_point)
                || (!is_straight && last - first < shortest_arc)
            {
                return None;
            }
            let (residuals, start_heading, curvature) =
                fit_arc(&points[first..=last], &distances[first..=last], is_straight)?;
            let is_curve =
                curvature.abs() > 1.0 / LARGEST_RADIUS && curvature.abs() < 1.0 / SMALLEST_RADIUS;
            if !is_straight && !is_curve {
                return None;
            }
            let cost = if is_straight { STRAIGHT_COST } else { ARC_COST };
            Some((
                cost + robust_cost(&residuals, POINT_TOLERANCE),
                Arc {
                    curvature,
                    start_heading,
                    length,
                },
            ))
        },
        |previous, next| {
            if previous.curvature == 0.0 && next.curvature == 0.0 {
                return f64::INFINITY;
            }
            let end_heading = previous.start_heading + previous.curvature * previous.length;
            let angle = wrap_angle(next.start_heading - end_heading);
            let gap = angle * previous.length.min(next.length) / 4.0;
            (gap / POINT_TOLERANCE).powi(2).min(LARGEST_BREAK_COST)
        },
    );
    spans
        .iter()
        .map(|span| {
            (
                distances[span.first],
                distances[span.last],
                span.shape.curvature,
            )
        })
        .collect()
}

/// Residuals, heading at the first point and curvature.
fn fit_arc(points: &[DVec2], distances: &[f64], is_straight: bool) -> Option<(Vec<f64>, f64, f64)> {
    let length = distances[distances.len() - 1] - distances[0];
    let mut start = points[0];
    let mut heading = heading_of(points[points.len() - 1] - start);
    let mut curvature = 0.0;
    let size = if is_straight { 2 } else { 3 };
    let offsets = |start: DVec2, heading: f64, curvature: f64| -> Vec<f64> {
        points
            .iter()
            .zip(distances)
            .map(|(point, distance)| {
                let travelled = distance - distances[0];
                let half_angle: f64 = curvature * travelled / 2.0;
                let chord = if half_angle.abs() < 1e-8 {
                    travelled
                } else {
                    travelled * half_angle.sin() / half_angle
                };
                let middle = heading + half_angle;
                let pose = Pose {
                    position: start + chord * DVec2::new(middle.sin(), middle.cos()),
                    heading: middle + half_angle,
                };
                pose.offset_of(*point)
            })
            .collect()
    };
    for _ in 0..if is_straight { 1 } else { 4 } {
        let rows: Vec<_> = offsets(start, heading, curvature)
            .into_iter()
            .zip(distances)
            .map(|(offset, distance)| {
                let ratio = (distance - distances[0]) / length;
                let mut coefficients = vec![1.0, ratio, ratio * ratio];
                coefficients.truncate(size);
                (coefficients, offset, 1.0)
            })
            .collect();
        let solution = solve_rows(size, &rows)?;
        let pose = Pose {
            position: start,
            heading,
        };
        start += pose.right() * solution[0];
        heading += solution[1] / length;
        if !is_straight {
            curvature += 2.0 * solution[2] / (length * length);
        }
    }
    Some((offsets(start, heading, curvature), heading, curvature))
}
