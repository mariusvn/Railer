//! Cant along a laid chain.

use railer_sim::format::track::CantPoint;

use super::LayingWarning;
use super::horizontal::LaidChain;
use super::rules::{MAXIMUM_CANT_DEFICIENCY, MAXIMUM_CANT_RAMP, equilibrium_cant, planned_cant};

/// Usual ramp between the cant of a main track and the one of a track that leaves it, in mm/m.
const SWITCH_RAMP: f64 = 2.0;
const CANT_ROUNDING: f64 = 5.0;

/// Like the simulation: interpolated, constant beyond the ends.
pub(super) fn cant_at(points: &[CantPoint], distance: f64) -> f64 {
    let next = points.partition_point(|point| point.distance <= distance);
    match (
        next.checked_sub(1).map(|index| points[index]),
        points.get(next),
    ) {
        (Some(before), Some(after)) => {
            let ratio = (distance - before.distance) / (after.distance - before.distance);
            before.millimetres + ratio * (after.millimetres - before.millimetres)
        }
        (Some(only), None) => only.millimetres,
        (None, Some(only)) => only.millimetres,
        (None, None) => 0.0,
    }
}

/// Between two distances, with distances from the first one.
pub(super) fn slice(points: &[CantPoint], from: f64, to: f64) -> Vec<CantPoint> {
    let mut sliced = vec![CantPoint {
        distance: 0.0,
        millimetres: cant_at(points, from),
    }];
    sliced.extend(
        points
            .iter()
            .filter(|point| point.distance > from + 1e-3 && point.distance < to - 1e-3)
            .map(|point| CantPoint {
                distance: point.distance - from,
                millimetres: point.millimetres,
            }),
    );
    sliced.push(CantPoint {
        distance: to - from,
        millimetres: cant_at(points, to),
    });
    if sliced.iter().all(|point| point.millimetres == 0.0) {
        sliced.clear();
    }
    sliced
}

/// Cant for the speed, ramped along the clothoids. None in switches and stations, as long as
/// trains can do without. `is_level` tells whether a stretch holds one. `ends` are the cants of
/// the hosts, for the ends that leave another track.
pub(super) fn plan_cant(
    chain: &LaidChain,
    is_level: impl Fn(f64, f64) -> bool,
    ends: [Option<f64>; 2],
    warnings: &mut Vec<LayingWarning>,
) -> Vec<CantPoint> {
    let alignment = &chain.alignment;
    let mut joint = 0.0;
    // Start and end of the constant curvature, then equilibrium.
    let stretches: Vec<(f64, f64, f64)> = alignment
        .bends
        .iter()
        .enumerate()
        .map(|(index, bend)| {
            let start = joint + alignment.transition_before(index) / 2.0;
            joint += bend.length;
            let end = joint - bend.transition / 2.0;
            let speed = chain.speed_at((start + end) / 2.0);
            (start, end, equilibrium_cant(speed, bend.curvature))
        })
        .collect();
    let last = stretches.len() - 1;
    let mut cants: Vec<f64> = stretches
        .iter()
        .zip(&alignment.bends)
        .enumerate()
        .map(|(index, (&(start, end, equilibrium), bend))| {
            let is_turnout =
                (index == 0 && ends[0].is_some()) || (index == last && ends[1].is_some());
            if is_turnout || is_level(start, end) {
                let needed = (equilibrium.abs() - MAXIMUM_CANT_DEFICIENCY).max(0.0);
                (needed / CANT_ROUNDING).ceil() * CANT_ROUNDING * equilibrium.signum()
            } else {
                planned_cant(chain.speed_at((start + end) / 2.0), bend.curvature)
            }
        })
        .collect();

    // Ramps that are too steep lower the highest cant.
    let mut is_changed = true;
    while is_changed {
        is_changed = false;
        for index in 1..cants.len() {
            let largest_change = MAXIMUM_CANT_RAMP * alignment.bends[index - 1].transition;
            let change = cants[index] - cants[index - 1];
            if change.abs() <= largest_change + 1e-6 {
                continue;
            }
            let (high, low) = if cants[index].abs() > cants[index - 1].abs() {
                (index, index - 1)
            } else {
                (index - 1, index)
            };
            let lowered = cants[low] + largest_change * (cants[high] - cants[low]).signum();
            cants[high] = if lowered * cants[high] > 0.0 {
                lowered
            } else {
                0.0
            };
            is_changed = true;
        }
    }

    let mut points: Vec<CantPoint> = Vec::new();
    for (&(start, end, equilibrium), &millimetres) in stretches.iter().zip(&cants) {
        if equilibrium.abs() - millimetres.abs() > MAXIMUM_CANT_DEFICIENCY + 1.0 {
            warnings.push(LayingWarning {
                position: chain.curve.pose_at((start + end) / 2.0).position,
                message: format!(
                    "the curve needs {:.0} mm of cant at this speed but only has {:.0}",
                    equilibrium.abs(),
                    millimetres.abs()
                ),
            });
        }
        for distance in [start, end] {
            if points
                .last()
                .is_none_or(|point| distance > point.distance + 1e-3)
            {
                points.push(CantPoint {
                    distance,
                    millimetres,
                });
            }
        }
    }

    let length = chain.curve.length;
    if let Some(host_cant) = ends[0]
        && host_cant != cant_at(&points, 0.0)
    {
        let change = (host_cant - cant_at(&points, 0.0)).abs();
        let ramp = (change / SWITCH_RAMP).min(length / 3.0);
        let reached = cant_at(&points, ramp);
        points.retain(|point| point.distance > ramp + 1e-3);
        points.insert(
            0,
            CantPoint {
                distance: ramp,
                millimetres: reached,
            },
        );
        points.insert(
            0,
            CantPoint {
                distance: 0.0,
                millimetres: host_cant,
            },
        );
    }
    if let Some(host_cant) = ends[1]
        && host_cant != cant_at(&points, length)
    {
        let change = (host_cant - cant_at(&points, length)).abs();
        let ramp = length - (change / SWITCH_RAMP).min(length / 3.0);
        let reached = cant_at(&points, ramp);
        points.retain(|point| point.distance < ramp - 1e-3);
        points.push(CantPoint {
            distance: ramp,
            millimetres: reached,
        });
        points.push(CantPoint {
            distance: length,
            millimetres: host_cant,
        });
    }
    points
}
