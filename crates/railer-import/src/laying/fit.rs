//! Least squares on whole alignments, and exact adjustments.

use glam::DVec2;

use super::alignment::{Alignment, Curve, Piece, Pose, wrap_angle};
use super::least_squares::solve_symmetric;
use super::rules::SMALLEST_RADIUS;

/// Residuals above this many tolerances count linearly (Huber), so that mistakes in the sources
/// do not bend the track.
const OUTLIER: f64 = 2.0;
/// Bends keep at least this much constant curvature, softly.
const SHORTEST_PLAIN_LENGTH: f64 = 15.0;
const PLAIN_LENGTH_TOLERANCE: f64 = 2.0;
const END_POSITION_TOLERANCE: f64 = 0.001;
const END_HEADING_TOLERANCE: f64 = 0.00001;
const CURVATURE_STEP: f64 = 1e-9;
const DAMPING_TRIALS: usize = 12;
/// Metres per radian, to compare headings with positions.
const HEADING_SCALE: f64 = 100.0;

/// A point the track should pass through.
#[derive(Clone, Copy, Debug)]
pub(super) struct Target {
    pub position: DVec2,
    /// Expected distance along the track.
    pub distance: f64,
    pub tolerance: f64,
}

/// What is known about a bend before fitting.
#[derive(Clone, Copy, Debug)]
pub(super) struct BendGoal {
    pub length: f64,
    pub length_tolerance: f64,
    /// Straights stay straight.
    pub curvature: f64,
    pub curvature_tolerance: f64,
    pub is_curvature_fixed: bool,
    /// Whether the bend is only a guess, that a simpler track could do without.
    pub is_optional: bool,
}

pub(super) struct FitProblem<'a> {
    pub targets: &'a [Target],
    pub goals: &'a [BendGoal],
    pub is_start_fixed: bool,
    pub end: Option<Pose>,
}

#[derive(Clone, Copy, Debug)]
enum Unknown {
    StartEast,
    StartNorth,
    StartHeading,
    Length(usize),
    Curvature(usize),
}

struct Evaluation {
    alignment: Alignment,
    curve: Curve,
    distances: Vec<f64>,
    residuals: Vec<f64>,
    cost: f64,
}

/// Effect of an unknown on everything after `distance`: a rigid movement.
struct Movement {
    distance: f64,
    centre: DVec2,
    shift: DVec2,
    turn: f64,
}

impl Movement {
    fn at(&self, position: DVec2) -> DVec2 {
        let arm = position - self.centre;
        self.shift + self.turn * DVec2::new(arm.y, -arm.x)
    }
}

/// Levenberg-Marquardt. Also returns the cost: the sum of the squared residuals, in tolerances.
pub(super) fn fit(
    alignment: &Alignment,
    problem: &FitProblem,
    iterations: usize,
) -> (Alignment, f64) {
    let unknowns = problem.unknowns();
    let guesses: Vec<f64> = problem
        .targets
        .iter()
        .map(|target| target.distance)
        .collect();
    let mut best = problem.evaluate(alignment.clone(), &guesses, 6);
    if unknowns.is_empty() {
        return (best.alignment, best.cost);
    }
    let mut damping = 1e-6_f64;
    for _ in 0..iterations {
        let Some((next, next_damping)) = problem.improve(&best, &unknowns, damping) else {
            break;
        };
        damping = next_damping;
        let is_done = best.cost - next.cost < 1e-5 * best.cost + 1e-9;
        best = next;
        if is_done {
            break;
        }
    }
    (best.alignment, best.cost)
}

impl FitProblem<'_> {
    fn unknowns(&self) -> Vec<Unknown> {
        let mut unknowns = Vec::new();
        if !self.is_start_fixed {
            unknowns.extend([
                Unknown::StartEast,
                Unknown::StartNorth,
                Unknown::StartHeading,
            ]);
        }
        for (bend, goal) in self.goals.iter().enumerate() {
            // The length of the last bend changes nothing when the end is free.
            if bend + 1 < self.goals.len() || self.end.is_some() {
                unknowns.push(Unknown::Length(bend));
            }
            if goal.curvature != 0.0 && !goal.is_curvature_fixed {
                unknowns.push(Unknown::Curvature(bend));
            }
        }
        unknowns
    }

    /// First row of the residuals that never count as outliers.
    fn strict_row(&self) -> usize {
        self.targets.len() + 2 * self.goals.len()
    }

    /// Rows: one per target, two per bend for its goal, one per bend against tiny ones, then
    /// three for the end.
    fn evaluate(&self, alignment: Alignment, guesses: &[f64], projections: usize) -> Evaluation {
        let curve = alignment.curve();
        let mut residuals = Vec::with_capacity(self.strict_row() + self.goals.len() + 3);
        let mut distances = Vec::with_capacity(self.targets.len());
        for (target, &guess) in self.targets.iter().zip(guesses) {
            let distance = curve.project(target.position, guess, projections);
            distances.push(distance);
            residuals.push(curve.pose_at(distance).offset_of(target.position) / target.tolerance);
        }
        for (bend, goal) in alignment.bends.iter().zip(self.goals) {
            residuals.push((bend.length - goal.length) / goal.length_tolerance);
            residuals.push((bend.curvature - goal.curvature) / goal.curvature_tolerance);
        }
        for bend in 0..alignment.bends.len() {
            residuals.push(if self.is_too_short(&alignment, bend) {
                (SHORTEST_PLAIN_LENGTH - alignment.plain_length(bend)) / PLAIN_LENGTH_TOLERANCE
            } else {
                0.0
            });
        }
        if let Some(end) = self.end {
            let gap = (curve.end.position - end.position) / END_POSITION_TOLERANCE;
            residuals.extend([
                gap.x,
                gap.y,
                wrap_angle(curve.end.heading - end.heading) / END_HEADING_TOLERANCE,
            ]);
        }
        let strict_row = self.strict_row();
        let cost = residuals
            .iter()
            .enumerate()
            .map(|(row, residual)| {
                if row < strict_row && residual.abs() > OUTLIER {
                    2.0 * OUTLIER * residual.abs() - OUTLIER * OUTLIER
                } else {
                    residual * residual
                }
            })
            .sum();
        Evaluation {
            alignment,
            curve,
            distances,
            residuals,
            cost,
        }
    }

    fn is_too_short(&self, alignment: &Alignment, bend: usize) -> bool {
        self.goals.len() > 1 && alignment.plain_length(bend) < SHORTEST_PLAIN_LENGTH
    }

    /// One step, with the damping to use for the next one. `None` when nothing is better.
    fn improve(
        &self,
        current: &Evaluation,
        unknowns: &[Unknown],
        mut damping: f64,
    ) -> Option<(Evaluation, f64)> {
        let size = unknowns.len();
        let jacobian = self.jacobian(current, unknowns);
        let strict_row = self.strict_row();
        let mut matrix = vec![0.0; size * size];
        let mut gradient = vec![0.0; size];
        for (row, (coefficients, &residual)) in jacobian
            .chunks_exact(size)
            .zip(&current.residuals)
            .enumerate()
        {
            let weight = if row < strict_row && residual.abs() > OUTLIER {
                OUTLIER / residual.abs()
            } else {
                1.0
            };
            for (first, coefficient) in coefficients.iter().enumerate() {
                if *coefficient == 0.0 {
                    continue;
                }
                gradient[first] += weight * coefficient * residual;
                for (second, other) in coefficients.iter().enumerate() {
                    matrix[first * size + second] += weight * coefficient * other;
                }
            }
        }
        // Unknowns have very different scales: metres and curvatures.
        let scales: Vec<f64> = (0..size)
            .map(|index| matrix[index * size + index].sqrt() + 1e-12)
            .collect();
        for first in 0..size {
            gradient[first] /= -scales[first];
            for second in 0..size {
                matrix[first * size + second] /= scales[first] * scales[second];
            }
        }
        for _ in 0..DAMPING_TRIALS {
            let mut damped = matrix.clone();
            for index in 0..size {
                damped[index * size + index] += damping;
            }
            if let Some(mut changes) = solve_symmetric(damped, gradient.clone()) {
                for (change, scale) in changes.iter_mut().zip(&scales) {
                    *change /= scale;
                }
                let candidate = changed(&current.alignment, unknowns, &changes);
                if is_plausible(&candidate) {
                    let next = self.evaluate(candidate, &current.distances, 3);
                    if next.cost < current.cost {
                        return Some((next, (damping / 10.0).max(1e-12)));
                    }
                }
            }
            damping = damping.max(1e-9) * 6.0;
        }
        None
    }

    fn jacobian(&self, current: &Evaluation, unknowns: &[Unknown]) -> Vec<f64> {
        let Evaluation {
            alignment,
            curve,
            distances,
            ..
        } = current;
        let size = unknowns.len();
        let mut jacobian = vec![0.0; current.residuals.len() * size];
        let poses: Vec<Pose> = distances
            .iter()
            .map(|&distance| curve.pose_at(distance))
            .collect();
        let mut group_starts = Vec::with_capacity(alignment.bends.len());
        let mut joint = 0.0;
        for (bend, shape) in alignment.bends.iter().enumerate() {
            group_starts.push(joint - alignment.transition_before(bend) / 2.0);
            joint += shape.length;
        }

        for (column, unknown) in unknowns.iter().enumerate() {
            let start = alignment.start;
            let from_start = |shift: DVec2, turn: f64| Movement {
                distance: f64::NEG_INFINITY,
                centre: start.position,
                shift,
                turn,
            };
            let movement = match *unknown {
                Unknown::StartEast => from_start(DVec2::X, 0.0),
                Unknown::StartNorth => from_start(DVec2::Y, 0.0),
                Unknown::StartHeading => from_start(DVec2::ZERO, 1.0),
                Unknown::Length(bend) => {
                    let goal_row = self.targets.len() + 2 * bend;
                    jacobian[goal_row * size + column] = 1.0 / self.goals[bend].length_tolerance;
                    if self.is_too_short(alignment, bend) {
                        jacobian[(self.strict_row() + bend) * size + column] =
                            -1.0 / PLAIN_LENGTH_TOLERANCE;
                    }
                    let distance = group_starts[bend]
                        + alignment.transition_before(bend)
                        + alignment.plain_length(bend);
                    let pose = curve.pose_at(distance);
                    Movement {
                        distance,
                        centre: pose.position,
                        shift: pose.forward(),
                        turn: alignment.bends[bend].curvature,
                    }
                }
                Unknown::Curvature(bend) => {
                    let goal_row = self.targets.len() + 2 * bend + 1;
                    jacobian[goal_row * size + column] = 1.0 / self.goals[bend].curvature_tolerance;
                    let group_start = group_starts[bend];
                    let mut before = curve.pose_at(group_start);
                    let mut after = before;
                    let mut distance = group_start;
                    for (piece, bent_piece) in curvature_pieces(alignment, bend) {
                        let piece = Piece {
                            start: before,
                            ..piece
                        };
                        let bent_piece = Piece {
                            start: after,
                            ..bent_piece
                        };
                        let end_distance = distance + piece.length;
                        for (row, &target_distance) in distances.iter().enumerate() {
                            if target_distance > distance && target_distance <= end_distance {
                                let pose = piece.pose_at(target_distance - distance);
                                let bent_pose = bent_piece.pose_at(target_distance - distance);
                                jacobian[row * size + column] = -pose.offset_of(bent_pose.position)
                                    / CURVATURE_STEP
                                    / self.targets[row].tolerance;
                            }
                        }
                        before = piece.end();
                        after = bent_piece.end();
                        distance = end_distance;
                    }
                    Movement {
                        distance,
                        centre: before.position,
                        shift: (after.position - before.position) / CURVATURE_STEP,
                        turn: (after.heading - before.heading) / CURVATURE_STEP,
                    }
                }
            };
            for (row, pose) in poses.iter().enumerate() {
                if distances[row] > movement.distance {
                    jacobian[row * size + column] =
                        -movement.at(pose.position).dot(pose.right()) / self.targets[row].tolerance;
                }
            }
            if self.end.is_some() {
                let end_row = self.strict_row() + self.goals.len();
                let shift = movement.at(curve.end.position) / END_POSITION_TOLERANCE;
                jacobian[end_row * size + column] = shift.x;
                jacobian[(end_row + 1) * size + column] = shift.y;
                jacobian[(end_row + 2) * size + column] = movement.turn / END_HEADING_TOLERANCE;
            }
        }
        jacobian
    }
}

/// The pieces shaped by the curvature of a bend, as they are and with a little more curvature.
fn curvature_pieces(alignment: &Alignment, bend: usize) -> Vec<(Piece, Piece)> {
    let curvature = alignment.bends[bend].curvature;
    let bent = curvature + CURVATURE_STEP;
    let curvature_of = |index: Option<usize>| {
        index
            .and_then(|index| alignment.bends.get(index))
            .map_or(0.0, |bend| bend.curvature)
    };
    let previous = curvature_of(bend.checked_sub(1));
    let next = curvature_of(Some(bend + 1));
    let start = alignment.start;
    [
        (
            alignment.transition_before(bend),
            (previous, curvature),
            (previous, bent),
        ),
        (
            alignment.plain_length(bend),
            (curvature, curvature),
            (bent, bent),
        ),
        (
            alignment.bends[bend].transition,
            (curvature, next),
            (bent, next),
        ),
    ]
    .into_iter()
    .filter(|(length, ..)| *length != 0.0)
    .map(|(length, plain, bent)| {
        let piece = |(start_curvature, end_curvature): (f64, f64)| Piece {
            start_distance: 0.0,
            start,
            length,
            start_curvature,
            end_curvature,
        };
        (piece(plain), piece(bent))
    })
    .collect()
}

fn changed(alignment: &Alignment, unknowns: &[Unknown], changes: &[f64]) -> Alignment {
    let mut alignment = alignment.clone();
    for (unknown, change) in unknowns.iter().zip(changes) {
        match *unknown {
            Unknown::StartEast => alignment.start.position.x += change,
            Unknown::StartNorth => alignment.start.position.y += change,
            Unknown::StartHeading => alignment.start.heading += change,
            Unknown::Length(bend) => alignment.bends[bend].length += change,
            Unknown::Curvature(bend) => alignment.bends[bend].curvature += change,
        }
    }
    alignment
}

fn is_plausible(alignment: &Alignment) -> bool {
    alignment
        .bends
        .iter()
        .all(|bend| bend.length > 1.0 && bend.curvature.abs() < 1.0 / SMALLEST_RADIUS)
}

/// What an exact adjustment may change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Variable {
    Length(usize),
    Curvature(usize),
}

impl Variable {
    /// Changes of the same cost: 1 m of length or this much curvature.
    fn scale(self) -> f64 {
        match self {
            Self::Length(_) => 1.0,
            Self::Curvature(_) => 1e-5,
        }
    }

    fn value(self, alignment: &mut Alignment) -> &mut f64 {
        match self {
            Self::Length(bend) => &mut alignment.bends[bend].length,
            Self::Curvature(bend) => &mut alignment.bends[bend].curvature,
        }
    }
}

/// Gap between the end of an alignment and where it should be, in metres.
pub(super) fn end_gap(alignment: &Alignment, end: Pose) -> [f64; 3] {
    let reached = alignment.curve().end;
    let gap = end.position - reached.position;
    [
        gap.x,
        gap.y,
        wrap_angle(end.heading - reached.heading) * HEADING_SCALE,
    ]
}

/// Brings every gap to 0 with the smallest changes. `None` when it cannot.
pub(super) fn satisfy(
    alignment: &Alignment,
    variables: &[Variable],
    gaps: impl Fn(&Alignment) -> Vec<f64>,
) -> Option<Alignment> {
    let mut alignment = alignment.clone();
    for _ in 0..30 {
        let current = gaps(&alignment);
        if current.iter().all(|gap| gap.abs() < 1e-9) {
            break;
        }
        // Effect of each variable on the gaps, by finite differences.
        let columns: Vec<Vec<f64>> = variables
            .iter()
            .map(|variable| {
                let step = variable.scale() * 1e-4;
                let mut moved = alignment.clone();
                *variable.value(&mut moved) += step;
                gaps(&moved)
                    .iter()
                    .zip(&current)
                    .map(|(moved, current)| (current - moved) / 1e-4)
                    .collect()
            })
            .collect();
        let size = current.len();
        let mut matrix = vec![0.0; size * size];
        for column in &columns {
            for row in 0..size {
                for other in 0..size {
                    matrix[row * size + other] += column[row] * column[other];
                }
            }
        }
        let multipliers = solve_symmetric(matrix, current)?;
        for (variable, column) in variables.iter().zip(&columns) {
            let change: f64 = column
                .iter()
                .zip(&multipliers)
                .map(|(effect, multiplier)| effect * multiplier)
                .sum();
            *variable.value(&mut alignment) += change * variable.scale();
        }
        if !is_plausible_adjustment(&alignment) {
            return None;
        }
    }
    gaps(&alignment)
        .iter()
        .all(|gap| gap.abs() < 1e-6)
        .then_some(alignment)
}

fn is_plausible_adjustment(alignment: &Alignment) -> bool {
    (0..alignment.bends.len()).all(|bend| {
        alignment.plain_length(bend) > -1e-6
            && alignment.bends[bend].curvature.abs() < 1.0 / SMALLEST_RADIUS
    })
}
