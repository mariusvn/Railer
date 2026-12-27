//! Heights of the laid chains, from official gradients and the bare ground.

use glam::DVec2;

use super::LayingWarning;
use super::horizontal::{Attachment, LaidChain};
use super::least_squares::solve_rows;
use super::official::{OfficialData, OfficialSection, PlacedSection};
use super::partition::{partition, robust_cost};
use super::profile::{Level, Profile, ProfilePoint};
use super::rules::{MAXIMUM_GRADIENT, vertical_radius};
use crate::raster::ElevationGrid;

const SAMPLE_STEP: f64 = 10.0;
const SHORT_SAMPLE_STEP: f64 = 5.0;
const SHORT_CHAIN: f64 = 300.0;
/// Shorter chains, such as crossovers, only join the levels of their switches.
const SHORTEST_DETAILED_CHAIN: f64 = 200.0;
const GROUND_TOLERANCE: f64 = 0.12;
/// Around bridges and tunnels, the ground says nothing about the track.
const STRUCTURE_MARGIN: f64 = 12.0;
/// Gradients of another track hold within this distance.
const LARGEST_GRADIENT_OFFSET: f64 = 15.0;
/// Published with one decimal, in per mille.
const GRADIENT_TOLERANCE: f64 = 0.000_15;
/// Without information, slopes are as level as possible.
const UNKNOWN_GRADIENT_TOLERANCE: f64 = 0.02;
/// Neighbouring tracks have the same height, unless the ground says otherwise.
const NEIGHBOUR_DISTANCE: f64 = 12.0;
const CLOSE_NEIGHBOUR_DISTANCE: f64 = 6.0;
const NEIGHBOUR_HEIGHT_CHANGE: f64 = 0.4;
const NEIGHBOUR_TOLERANCE: f64 = 0.03;
/// Slopes guessed from the ground.
const SHORTEST_SLOPE: f64 = 200.0;
const SLOPE_COST: f64 = 15.0;
const SLOPE_NOISE: f64 = 0.15;
const SLOPE_BREAK: f64 = 0.1;
const LONGEST_SLOPE_SPAN: usize = 200;
/// Slopes kept after a switch, before changing.
const LONGEST_SWITCH_SLOPE: f64 = 50.0;
const SHORTEST_KEPT_SLOPE: f64 = 30.0;
const ROBUST_ITERATIONS: usize = 15;

struct Sample {
    distance: f64,
    position: DVec2,
    /// Expected height of the rails, unknown at bridges and where there is no data.
    height: Option<f64>,
    tolerance: f64,
    /// Whether the height is that of a neighbouring track.
    is_followed: bool,
}

pub(super) struct VerticalSources<'a> {
    pub official: &'a OfficialData,
    pub ground: &'a [ElevationGrid],
    pub rail_height_above_ground: f64,
}

/// Bilinear, `None` where the grids have no data.
pub(super) fn ground_height(grids: &[ElevationGrid], position: DVec2) -> Option<f64> {
    grids.iter().find_map(|grid| {
        let column = (position.x - grid.west) / grid.spacing;
        let row = (grid.north - position.y) / grid.spacing;
        if column < 0.0
            || row < 0.0
            || column > (grid.columns - 1) as f64
            || row > (grid.rows - 1) as f64
        {
            return None;
        }
        let first_column = (column as usize).min(grid.columns.saturating_sub(2));
        let first_row = (row as usize).min(grid.rows.saturating_sub(2));
        let height = |row: usize, column: usize| {
            let row = row.min(grid.rows - 1);
            let column = column.min(grid.columns - 1);
            f64::from(grid.heights[row * grid.columns + column])
        };
        let (across, down) = (column - first_column as f64, row - first_row as f64);
        let upper = height(first_row, first_column) * (1.0 - across)
            + height(first_row, first_column + 1) * across;
        let lower = height(first_row + 1, first_column) * (1.0 - across)
            + height(first_row + 1, first_column + 1) * across;
        let height = upper * (1.0 - down) + lower * down;
        height.is_finite().then_some(height)
    })
}

impl VerticalSources<'_> {
    /// One profile per chain. `structures` holds the distances of the bridges and tunnels of each.
    pub fn profiles(
        &self,
        laid: &[LaidChain],
        structures: &[Vec<(f64, f64)>],
        warnings: &mut Vec<LayingWarning>,
    ) -> Vec<Profile> {
        // Chains with official gradients first, so that their neighbours follow them. Attached
        // chains come after their hosts, which have a smaller index.
        let is_free = |index: &usize| laid[*index].attachments.iter().all(Option::is_none);
        let own_length = |index: usize| -> f64 {
            self.gradients(&laid[index])
                .iter()
                .filter(|(is_own, _)| *is_own)
                .map(|(_, section)| section.end - section.start)
                .sum()
        };
        let mut order: Vec<usize> = (0..laid.len()).filter(is_free).collect();
        order.sort_by(|&first, &second| own_length(second).total_cmp(&own_length(first)));
        order.extend((0..laid.len()).filter(|index| !is_free(index)));

        let mut profiles: Vec<Option<Profile>> = vec![None; laid.len()];
        for index in order {
            let profile = self.profile(index, laid, &profiles, &structures[index]);
            report_limits(&laid[index], &profile, warnings);
            profiles[index] = Some(profile);
        }
        profiles.into_iter().flatten().collect()
    }

    /// Official gradients along a chain, in order, without overlap, and whether they are those of
    /// this very track. Sources often publish them for one track of a line only.
    fn gradients(&self, chain: &LaidChain) -> Vec<(bool, PlacedSection)> {
        let mut sections: Vec<(bool, PlacedSection)> = Vec::new();
        if chain.source.length() < SHORTEST_DETAILED_CHAIN {
            return sections;
        }
        let line = chain.identity.line.as_deref();
        let track = chain.identity.track.as_deref();
        let (own, others): (Vec<&OfficialSection>, Vec<_>) = self
            .official
            .gradients
            .iter()
            .filter(|section| section.is_on_line(line))
            .partition(|section| section.is_on(line, track));
        let candidates = own
            .into_iter()
            .map(|section| (true, section))
            .chain(others.into_iter().map(|section| (false, section)));
        for (is_own, section) in candidates {
            let Some(mut placed) = section.place(&chain.source, LARGEST_GRADIENT_OFFSET) else {
                continue;
            };
            for (_, known) in &sections {
                if (known.start..known.end).contains(&placed.start) {
                    placed.start = known.end;
                }
                if placed.end > known.start && placed.end <= known.end {
                    placed.end = known.start;
                }
            }
            let is_new = placed.end - placed.start > 1.0
                && !sections
                    .iter()
                    .any(|(_, known)| placed.start < known.end && placed.end > known.start);
            if is_new {
                sections.push((is_own, placed));
                sections.sort_by(|first, second| first.1.start.total_cmp(&second.1.start));
            }
        }
        sections
    }

    fn profile(
        &self,
        index: usize,
        laid: &[LaidChain],
        profiles: &[Option<Profile>],
        structures: &[(f64, f64)],
    ) -> Profile {
        let chain = &laid[index];
        let length = chain.curve.length;
        let sections = self.gradients(chain);
        let mut samples = self.samples(chain, structures);
        let mut breaks = follow_neighbours(chain, &mut samples, &sections, laid, profiles);

        let is_followed = |samples: &[Sample], distance: f64| {
            nearest_sample(samples, distance).is_some_and(|sample| sample.is_followed)
        };
        for (_, section) in &sections {
            breaks.extend(
                [section.start, section.end]
                    .into_iter()
                    .filter(|&distance| !is_followed(&samples, distance)),
            );
        }
        breaks.extend(guessed_breaks(&samples, &sections));

        let levels = [0, 1].map(|end| {
            chain.attachments[end].and_then(|attachment| host_level(attachment, profiles))
        });
        let switch_slope = (length / 4.0).min(LONGEST_SWITCH_SLOPE);
        let mut distances = vec![0.0, length];
        let (mut first, mut last) = (0.0, length);
        if levels[0].is_some() {
            first = switch_slope;
            distances.push(first);
        }
        if levels[1].is_some() {
            last = length - switch_slope;
            distances.push(last);
        }
        breaks.sort_by(f64::total_cmp);
        for distance in breaks {
            let is_free = distance > first + SHORTEST_KEPT_SLOPE
                && distance < last - SHORTEST_KEPT_SLOPE
                && distances
                    .iter()
                    .all(|other| (distance - other).abs() > SHORTEST_KEPT_SLOPE);
            if is_free {
                distances.push(distance);
            }
        }
        distances.sort_by(f64::total_cmp);

        // Heights imposed by the switches. The second level goes against the chain.
        let mut heights: Vec<Option<f64>> = vec![None; distances.len()];
        let last_index = distances.len() - 1;
        if let Some(level) = levels[0] {
            heights[0] = Some(level.height);
            heights[1] = Some(level.height + level.gradient * switch_slope);
        }
        if let Some(level) = levels[1] {
            heights[last_index] = Some(level.height);
            heights[last_index - 1] = Some(level.height + level.gradient * switch_slope);
        }
        let gradients: Vec<Option<f64>> = distances
            .windows(2)
            .map(|pair| {
                let middle = (pair[0] + pair[1]) / 2.0;
                sections
                    .iter()
                    .find(|(_, section)| (section.start..=section.end).contains(&middle))
                    .filter(|_| !is_followed(&samples, middle))
                    .map(|(_, section)| section.value)
            })
            .collect();
        let heights = solve_heights(&distances, &heights, &gradients, &samples);

        let mut profile = Profile {
            points: distances
                .iter()
                .zip(heights)
                .map(|(&distance, height)| ProfilePoint {
                    distance,
                    height,
                    rounding: 0.0,
                })
                .collect(),
        };
        profile.round(|distance| chain.speed_at(distance));
        profile
    }

    fn samples(&self, chain: &LaidChain, structures: &[(f64, f64)]) -> Vec<Sample> {
        let length = chain.curve.length;
        let step = if length > SHORT_CHAIN {
            SAMPLE_STEP
        } else {
            SHORT_SAMPLE_STEP
        };
        let count = (length / step).floor().max(2.0);
        (0..=count as usize)
            .map(|index| {
                let distance = index as f64 / count * length;
                let position = chain.curve.pose_at(distance).position;
                let is_on_structure = structures.iter().any(|(start, end)| {
                    (start - STRUCTURE_MARGIN..end + STRUCTURE_MARGIN).contains(&distance)
                });
                Sample {
                    distance,
                    position,
                    height: ground_height(self.ground, position)
                        .filter(|_| !is_on_structure)
                        .map(|height| height + self.rail_height_above_ground),
                    tolerance: GROUND_TOLERANCE,
                    is_followed: false,
                }
            })
            .collect()
    }
}

/// Samples are at regular distances.
fn nearest_sample(samples: &[Sample], distance: f64) -> Option<&Sample> {
    let step = samples.get(1)?.distance;
    samples.get(((distance / step).round().max(0.0) as usize).min(samples.len() - 1))
}

/// Level of the host at a switch, going along the attached chain away from the switch.
fn host_level(attachment: Attachment, profiles: &[Option<Profile>]) -> Option<Level> {
    let level = profiles[attachment.host].as_ref()?.at(attachment.distance);
    Some(if attachment.is_forward {
        level
    } else {
        Level {
            gradient: -level.gradient,
            ..level
        }
    })
}

/// Takes the heights of the neighbouring tracks that already have a profile, except where the
/// chain has its own official gradients. Returns where the slopes of these tracks change.
fn follow_neighbours(
    chain: &LaidChain,
    samples: &mut [Sample],
    sections: &[(bool, PlacedSection)],
    laid: &[LaidChain],
    profiles: &[Option<Profile>],
) -> Vec<f64> {
    let mut breaks = Vec::new();
    for (host, profile) in laid.iter().zip(profiles) {
        let Some(profile) = profile else {
            continue;
        };
        let mut is_neighbour = false;
        for sample in samples.iter_mut() {
            let has_own_gradient = sections.iter().any(|(is_own, section)| {
                *is_own && (section.start..=section.end).contains(&sample.distance)
            });
            if sample.is_followed || has_own_gradient {
                continue;
            }
            let (offset, guess) = host.source.nearest(sample.position);
            if offset > 2.0 * NEIGHBOUR_DISTANCE {
                continue;
            }
            let distance = host.curve.project(sample.position, guess, 8);
            let offset = host
                .curve
                .pose_at(distance)
                .offset_of(sample.position)
                .abs();
            if offset > NEIGHBOUR_DISTANCE || !(0.0..=host.curve.length).contains(&distance) {
                continue;
            }
            let height = profile.at(distance).height;
            let is_level = offset < CLOSE_NEIGHBOUR_DISTANCE
                || sample
                    .height
                    .is_none_or(|ground| (ground - height).abs() < NEIGHBOUR_HEIGHT_CHANGE);
            if is_level {
                sample.height = Some(height);
                sample.tolerance = NEIGHBOUR_TOLERANCE;
                sample.is_followed = true;
                is_neighbour = true;
            }
        }
        if !is_neighbour {
            continue;
        }
        for point in &profile.points {
            let position = host.curve.pose_at(point.distance).position;
            let (offset, _) = chain.source.nearest(position);
            if offset > 2.0 * NEIGHBOUR_DISTANCE {
                continue;
            }
            let distance = chain.curve.nearest(position);
            let is_beside =
                chain.curve.pose_at(distance).position.distance(position) < NEIGHBOUR_DISTANCE;
            let is_followed =
                nearest_sample(samples, distance).is_some_and(|sample| sample.is_followed);
            if is_beside && is_followed {
                breaks.push(distance);
            }
        }
    }
    breaks
}

/// Where the slope of the ground changes, on the parts without any other information.
fn guessed_breaks(samples: &[Sample], sections: &[(bool, PlacedSection)]) -> Vec<f64> {
    let known: Vec<(usize, f64, f64)> = samples
        .iter()
        .enumerate()
        .filter(|(_, sample)| {
            !sample.is_followed
                && !sections
                    .iter()
                    .any(|(_, section)| (section.start..=section.end).contains(&sample.distance))
        })
        .filter_map(|(index, sample)| Some((index, sample.distance, sample.height?)))
        .collect();
    let mut breaks = Vec::new();
    // Bridges only make small holes.
    for part in known.chunk_by(|first, second| second.0 - first.0 <= 6) {
        // One sample in two is enough on long parts.
        let step = if part.len() > 60 { 2 } else { 1 };
        let (distances, heights): (Vec<f64>, Vec<f64>) = part
            .iter()
            .step_by(step)
            .map(|(_, distance, height)| (*distance, *height))
            .unzip();
        if distances.len() < 4 {
            continue;
        }
        let last_sample = distances.len() - 1;
        let spans = partition(
            distances.len(),
            1,
            LONGEST_SLOPE_SPAN,
            |first, last, _| {
                let length = distances[last] - distances[first];
                if length < SHORTEST_SLOPE && first > 0 && last < last_sample {
                    return None;
                }
                let (start, gradient) = fit_slope(&distances[first..=last], &heights[first..=last]);
                let residuals: Vec<f64> = (first..=last)
                    .map(|index| {
                        heights[index] - start - gradient * (distances[index] - distances[first])
                    })
                    .collect();
                Some((
                    SLOPE_COST + robust_cost(&residuals, SLOPE_NOISE),
                    (start, start + gradient * length),
                ))
            },
            |previous, next| ((previous.1 - next.0) / SLOPE_BREAK).powi(2),
        );
        breaks.extend(spans.iter().map(|span| distances[span.first]));
        breaks.push(distances[last_sample]);
    }
    breaks
}

/// Linear regression: height at the first distance, and rise per metre.
fn fit_slope(distances: &[f64], heights: &[f64]) -> (f64, f64) {
    let count = distances.len() as f64;
    let mean_distance = distances.iter().sum::<f64>() / count;
    let mean_height = heights.iter().sum::<f64>() / count;
    let (mut spread, mut common) = (0.0, 0.0);
    for (distance, height) in distances.iter().zip(heights) {
        spread += (distance - mean_distance).powi(2);
        common += (distance - mean_distance) * (height - mean_height);
    }
    let gradient = common / spread;
    (
        mean_height - gradient * (mean_distance - distances[0]),
        gradient,
    )
}

/// Heights at `distances`, joined by straight slopes. `known` heights stay as they are.
fn solve_heights(
    distances: &[f64],
    known: &[Option<f64>],
    gradients: &[Option<f64>],
    samples: &[Sample],
) -> Vec<f64> {
    let unknowns: Vec<usize> = (0..distances.len())
        .filter(|&index| known[index].is_none())
        .collect();
    let mut heights: Vec<f64> = known.iter().map(|height| height.unwrap_or(0.0)).collect();
    if unknowns.is_empty() {
        return heights;
    }
    let row = |terms: [(usize, f64); 2], expected: f64, tolerance: f64| {
        let mut coefficients = vec![0.0; unknowns.len()];
        let mut expected = expected;
        for (point, factor) in terms {
            match known[point] {
                Some(height) => expected -= factor * height,
                None => {
                    let column = unknowns.partition_point(|&unknown| unknown < point);
                    coefficients[column] += factor;
                }
            }
        }
        (coefficients, expected, tolerance.powi(-2))
    };
    let mut rows = Vec::new();
    for sample in samples {
        if let Some(height) = sample.height {
            let end = distances
                .partition_point(|&start| start <= sample.distance)
                .clamp(1, distances.len() - 1);
            let ratio =
                (sample.distance - distances[end - 1]) / (distances[end] - distances[end - 1]);
            rows.push(row(
                [(end - 1, 1.0 - ratio), (end, ratio)],
                height,
                sample.tolerance,
            ));
        }
    }
    let sample_count = rows.len();
    for (index, gradient) in gradients.iter().enumerate() {
        let factor = (distances[index + 1] - distances[index]).recip();
        let tolerance = if gradient.is_some() {
            GRADIENT_TOLERANCE
        } else {
            UNKNOWN_GRADIENT_TOLERANCE
        };
        rows.push(row(
            [(index, -factor), (index + 1, factor)],
            gradient.unwrap_or(0.0),
            tolerance,
        ));
    }
    // Holds everything at height 0 when no height is known at all.
    rows.push(row([(unknowns[0], 1.0), (unknowns[0], 0.0)], 0.0, 1e4));

    let base_weights: Vec<f64> = rows.iter().map(|(.., weight)| *weight).collect();
    for _ in 0..ROBUST_ITERATIONS {
        let Some(solution) = solve_rows(unknowns.len(), &rows) else {
            break;
        };
        for ((coefficients, expected, weight), base) in
            rows[..sample_count].iter_mut().zip(&base_weights)
        {
            let height: f64 = coefficients
                .iter()
                .zip(&solution)
                .map(|(coefficient, height)| coefficient * height)
                .sum();
            // Bumps, level crossings and forgotten bridges end up without any effect.
            let ratio = (height - *expected).powi(2) * base / 4.0;
            *weight = base / (1.0 + ratio).powi(2);
        }
        for (&index, height) in unknowns.iter().zip(solution) {
            heights[index] = height;
        }
    }
    heights
}

fn report_limits(chain: &LaidChain, profile: &Profile, warnings: &mut Vec<LayingWarning>) {
    for pair in profile.points.windows(2) {
        let per_mille =
            1000.0 * (pair[1].height - pair[0].height) / (pair[1].distance - pair[0].distance);
        if per_mille.abs() > MAXIMUM_GRADIENT {
            warnings.push(LayingWarning {
                position: chain
                    .curve
                    .pose_at((pair[0].distance + pair[1].distance) / 2.0)
                    .position,
                message: format!(
                    "gradient of {per_mille:.1} per mille, more than {MAXIMUM_GRADIENT}"
                ),
            });
        }
    }
    if let Some((radius, distance)) = profile.sharpest_rounding() {
        // The exceptional limit is half of the usual one.
        let least = vertical_radius(chain.speed_at(distance)) / 2.0;
        if radius < least {
            warnings.push(LayingWarning {
                position: chain.curve.pose_at(distance).position,
                message: format!(
                    "vertical radius of {radius:.0} m, less than {least:.0} m for this speed"
                ),
            });
        }
    }
}
