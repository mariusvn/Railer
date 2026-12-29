//! Lays chains seen from above: straights, clothoids and arcs through noisy source points.

use glam::DVec2;

use super::LayingWarning;
use super::alignment::{Alignment, Bend, Curve, Pose, heading_of, wrap_angle};
use super::fit::{BendGoal, FitProblem, Target, Variable, end_gap, fit, satisfy};
use super::graph::{Chain, Graph};
use super::official::{OfficialData, OfficialSection, PlacedSection};
use super::partition::{partition, straights_and_arcs};
use super::polyline::Polyline;
use super::rules::{TURNOUTS, Turnout, shorten_to_fit, transition_length};

/// Shorter chains, such as crossovers, are laid from their switches only.
const SHORTEST_DETAILED_CHAIN: f64 = 200.0;
/// Noise of the source points, in metres.
const POINT_TOLERANCE: f64 = 0.4;
/// Official sections are further from the source track than this only by mistake.
const LARGEST_OFFICIAL_OFFSET: f64 = 10.0;
const OFFICIAL_LENGTH_TOLERANCE: f64 = 15.0;
const OFFICIAL_CURVATURE_TOLERANCE: f64 = 0.02;
const GUESSED_LENGTH_TOLERANCE: f64 = 40.0;
const GUESSED_CURVATURE_TOLERANCE: f64 = 0.3;
const FIRST_LENGTH_TOLERANCE: f64 = 8.0;
/// Opposite turn, in radians, that proves that an official direction is wrong.
const OPPOSITE_TURN: f64 = 0.01;
const SHORTEST_BEND: f64 = 15.0;
/// Increase of the cost that a bend is worth.
const BEND_COST: f64 = 9.0;
/// Curves above this radius are laid straight.
const LARGEST_RADIUS: f64 = 15_000.0;
/// Clothoids take at most this share of a bend.
const TRANSITION_SHARE: f64 = 0.8;
/// Tracks closer than this can be parallel.
const LARGEST_SPACING: f64 = 15.0;
const SPACING_NOISE: f64 = 0.5;
const SPACING_CHANGE_COST: f64 = 15.0;
const LONGEST_SPACING_SPAN: usize = 400;
const SHORTEST_PARALLEL: f64 = 300.0;
const PARALLEL_STEP: f64 = 20.0;
const PARALLEL_TOLERANCE: f64 = 0.05;
/// Length used to recognise a turnout.
const TURNOUT_REACH: f64 = 70.0;
const TURNOUT_STEP: f64 = 5.0;
const TURNOUT_LENGTH_TOLERANCE: f64 = 20.0;
/// Relative change accepted on the radius of a turnout that does not fit otherwise.
const TURNOUT_CURVATURE_TOLERANCE: f64 = 0.1;
/// Half of the distance between the two switches that replace a slip.
const SLIP_HALF_LENGTH: f64 = 6.0;
const SWITCH_SPACING: f64 = 2.0;
const DIRECTION_REACH: f64 = 25.0;
const START_HEADING_REACH: f64 = 60.0;
const SIDING_SPEED: f64 = 30.0;
const MAIN_LINE_SPEED: f64 = 100.0;

/// Where a chain leaves another one, by a switch.
#[derive(Clone, Copy, Debug)]
pub(super) struct Attachment {
    /// Index among the laid chains.
    pub host: usize,
    /// Along the host.
    pub distance: f64,
    /// Whether a train leaving by the switch was going towards the end of the host.
    pub is_forward: bool,
    pub turnout: Turnout,
}

#[derive(Clone, Debug)]
pub(super) struct Identity {
    pub line: Option<String>,
    pub track: Option<String>,
    pub service: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct LaidChain {
    pub chain: Chain,
    pub source: Polyline,
    pub identity: Identity,
    pub attachments: [Option<Attachment>; 2],
    pub curve: Curve,
    pub alignment: Alignment,
    /// Distance along the laid track of each source point, never decreasing.
    pub distances: Vec<f64>,
    /// For each edge of the source, in km/h.
    pub speeds: Vec<f64>,
    pub official_curves: Vec<PlacedSection>,
}

impl LaidChain {
    pub fn speed_at(&self, distance: f64) -> f64 {
        let edge = self
            .distances
            .partition_point(|&start| start <= distance)
            .clamp(1, self.speeds.len());
        self.speeds[edge - 1]
    }
}

/// Part of a chain with a constant curvature, before fitting.
#[derive(Clone, Copy, Debug)]
struct PlannedBend {
    start: f64,
    end: f64,
    curvature: f64,
    is_official: bool,
}

/// Part of a chain that keeps the same distance to a laid one.
#[derive(Clone, Copy, Debug)]
struct Parallel {
    host: usize,
    /// Positive to the right of the host.
    offset: f64,
    start: f64,
    end: f64,
    host_start: f64,
    host_end: f64,
}

/// The first metres of a chain after a switch.
#[derive(Clone, Copy, Debug)]
struct Departure {
    /// Going away from the switch.
    pose: Pose,
    attachment: Attachment,
    /// Of the arc of the turnout, going away from the switch.
    curvature: f64,
    /// 1 when it leaves to the right, -1 to the left.
    side: f64,
}

pub(super) struct HorizontalSources<'a> {
    pub graph: &'a Graph<'a>,
    pub official: &'a OfficialData,
}

impl HorizontalSources<'_> {
    /// `known_speeds` has one value per edge of the chain. The hosts must be laid.
    pub fn lay(
        &self,
        chain: Chain,
        identity: Identity,
        known_speeds: &[Option<f64>],
        laid: &[LaidChain],
        warnings: &mut Vec<LayingWarning>,
    ) -> LaidChain {
        let source = self.graph.polyline(&chain.vertices);
        let length = source.length();
        let departures = [false, true].map(|is_end| {
            chain.is_attached[usize::from(is_end)]
                .then(|| self.departure(&chain, &source, is_end, laid))
                .flatten()
        });
        let default_speed = departures
            .iter()
            .flatten()
            .map(|departure| departure.attachment.turnout.speed)
            .reduce(f64::min)
            .unwrap_or(if identity.service.is_some() {
                SIDING_SPEED
            } else {
                MAIN_LINE_SPEED
            });
        let speeds: Vec<f64> = known_speeds
            .iter()
            .map(|speed| speed.unwrap_or(default_speed))
            .collect();
        let speed_at = |distance: f64| speeds[source.edge_at(distance)];

        let turnout_length = |departure: &Option<Departure>| {
            departure.as_ref().map_or(0.0, |departure| {
                departure.attachment.turnout.arc_length().min(0.45 * length)
            })
        };
        let start = turnout_length(&departures[0]);
        let end = length - turnout_length(&departures[1]);

        let mut parallels = find_parallels(&source, laid);
        let official_curves = self.official_curves(&source, &identity, warnings);
        let mut linked = Vec::new();
        for (departure, is_end) in departures.iter().zip([false, true]) {
            if let Some(departure) = departure {
                linked.extend(join_parallel(
                    departure,
                    is_end,
                    length,
                    &mut parallels,
                    laid,
                ));
            }
        }
        linked.extend(
            parallels
                .iter()
                .flat_map(|parallel| host_bends(parallel, laid, parallel.start, parallel.end)),
        );
        linked.sort_by(|first, second| first.start.total_cmp(&second.start));

        let official = official_bends(&official_curves, speed_at);
        let guessed = guessed_bends(&source, &official, start, end);
        let own = stitch(&official, &guessed, start, end);
        let plan = tidy(stitch(&linked, &own, start, end), start, end);

        let mut bends = Vec::new();
        let mut goals = Vec::new();
        let mut add = |length: f64, curvature: f64, goal: BendGoal| {
            bends.push(Bend {
                length,
                curvature,
                transition: 0.0,
            });
            goals.push(goal);
        };
        let turnout_goal = |length: f64, curvature: f64| BendGoal {
            length,
            length_tolerance: TURNOUT_LENGTH_TOLERANCE,
            curvature,
            curvature_tolerance: TURNOUT_CURVATURE_TOLERANCE * curvature.abs() + 1e-6,
            is_curvature_fixed: true,
            is_optional: false,
        };
        if let Some(departure) = &departures[0] {
            add(
                start,
                departure.curvature,
                turnout_goal(start, departure.curvature),
            );
        }
        for bend in &plan {
            let bend_length = bend.end - bend.start;
            let (length_tolerance, curvature_tolerance) = if bend.is_official {
                (OFFICIAL_LENGTH_TOLERANCE, OFFICIAL_CURVATURE_TOLERANCE)
            } else {
                (GUESSED_LENGTH_TOLERANCE, GUESSED_CURVATURE_TOLERANCE)
            };
            add(
                bend_length,
                bend.curvature,
                BendGoal {
                    length: bend_length,
                    length_tolerance,
                    curvature: bend.curvature,
                    curvature_tolerance: (curvature_tolerance * bend.curvature.abs()).max(1e-6),
                    is_curvature_fixed: false,
                    is_optional: !bend.is_official,
                },
            );
        }
        if let Some(departure) = &departures[1] {
            let curvature = -departure.curvature;
            add(
                length - end,
                curvature,
                turnout_goal(length - end, curvature),
            );
        }

        let first_pose = departures[0].map_or_else(
            || Pose {
                position: source.points[0],
                heading: heading_of(source.at(START_HEADING_REACH) - source.points[0]),
            },
            |departure| departure.pose,
        );
        let mut layout = Layout {
            alignment: Alignment {
                start: first_pose,
                bends,
            },
            goals,
            targets: targets(&source, &parallels, laid),
            is_start_fixed: departures[0].is_some(),
            end: departures[1].map(|departure| departure.pose.reversed()),
            cost: f64::INFINITY,
        };
        let mut attachments = departures.map(|departure| departure.map(|known| known.attachment));
        if !layout.fit(&speed_at) {
            attachments[1] = None;
            warnings.push(LayingWarning {
                position: source.points[source.points.len() - 1],
                message: "the track cannot reach this switch: left unconnected".to_owned(),
            });
        }

        let alignment = layout.alignment;
        let curve = alignment.curve();
        let mut last_distance = 0.0_f64;
        let distances = source
            .points
            .iter()
            .zip(&source.distances)
            .map(|(point, distance)| {
                last_distance = curve
                    .project(*point, *distance, 8)
                    .clamp(last_distance, curve.length);
                last_distance
            })
            .collect();
        LaidChain {
            chain,
            source,
            identity,
            attachments,
            curve,
            alignment,
            distances,
            speeds,
            official_curves,
        }
    }

    fn departure(
        &self,
        chain: &Chain,
        source: &Polyline,
        is_end: bool,
        laid: &[LaidChain],
    ) -> Option<Departure> {
        let vertex = chain.end_vertex(is_end);
        let (host_index, host) = laid
            .iter()
            .enumerate()
            .find(|(_, host)| host.chain.is_through(vertex))?;
        let vertex_index = host
            .chain
            .vertices
            .iter()
            .position(|other| *other == vertex)?;
        let length = source.length();
        let outward_point =
            |distance: f64| source.at(if is_end { length - distance } else { distance });

        let node_distance = host.distances[vertex_index];
        let direction = outward_point(DIRECTION_REACH) - outward_point(0.0);
        let is_forward = direction.dot(host.curve.pose_at(node_distance).forward()) > 0.0;
        let sign = if is_forward { 1.0 } else { -1.0 };
        let slip_shift = if self.graph.slips.contains(&vertex) {
            SLIP_HALF_LENGTH
        } else {
            0.0
        };
        let distance = free_place(
            node_distance + sign * slip_shift,
            sign,
            host.curve.length,
            laid.iter()
                .flat_map(|other| other.attachments.iter().flatten())
                .filter(|other| other.host == host_index)
                .map(|other| other.distance),
        );
        let host_pose = host.curve.pose_at(distance);
        let pose = if is_forward {
            host_pose
        } else {
            host_pose.reversed()
        };
        let host_curvature = sign * host.curve.curvature_at(distance);

        let reach = TURNOUT_REACH.min(length / 2.0);
        let count = (reach / TURNOUT_STEP).floor().max(1.0) as usize;
        // Distance ahead of the switch and offset from the main track.
        let places: Vec<(f64, f64)> = (1..=count)
            .map(|index| {
                let point = outward_point(index as f64 * TURNOUT_STEP);
                let ahead = (point - pose.position).dot(pose.forward());
                let offset = pose.offset_of(point) - host_curvature * ahead * ahead / 2.0;
                (ahead, offset)
            })
            .collect();
        let side = if places[places.len() - 1].1 > 0.0 {
            1.0
        } else {
            -1.0
        };
        let misfit = |turnout: &Turnout| -> f64 {
            places
                .iter()
                .map(|(ahead, offset)| {
                    let arc = turnout.arc_length();
                    let expected = if *ahead < arc {
                        ahead * ahead / (2.0 * turnout.radius)
                    } else {
                        arc * arc / (2.0 * turnout.radius) + turnout.tangent * (ahead - arc)
                    };
                    (side * offset - expected).powi(2)
                })
                .sum()
        };
        let turnout = *TURNOUTS
            .iter()
            .min_by(|first, second| misfit(first).total_cmp(&misfit(second)))?;
        Some(Departure {
            pose,
            attachment: Attachment {
                host: host_index,
                distance,
                is_forward,
                turnout,
            },
            curvature: host_curvature + side / turnout.radius,
            side,
        })
    }

    /// Official sections along the chain, with their direction checked against the map.
    fn official_curves(
        &self,
        source: &Polyline,
        identity: &Identity,
        warnings: &mut Vec<LayingWarning>,
    ) -> Vec<PlacedSection> {
        let length = source.length();
        if length < SHORTEST_DETAILED_CHAIN {
            return Vec::new();
        }
        let is_own = |section: &&OfficialSection| {
            section.is_on(identity.line.as_deref(), identity.track.as_deref())
        };
        let mut placed: Vec<PlacedSection> = self
            .official
            .curves
            .iter()
            .filter(is_own)
            .filter_map(|section| section.place(source, LARGEST_OFFICIAL_OFFSET))
            .collect();
        placed.sort_by(|first, second| first.start.total_cmp(&second.start));
        let mut last_end = 0.0;
        placed.retain_mut(|section| {
            section.start = section.start.max(last_end);
            let is_kept = section.end > section.start + 1.0;
            if is_kept {
                last_end = section.end;
            }
            is_kept
        });
        let heading_at =
            |distance: f64| heading_of(source.at(distance + 50.0) - source.at(distance - 50.0));
        for section in &mut placed {
            if section.value == 0.0 || section.start < 50.0 || section.end > length - 50.0 {
                continue;
            }
            let turn = wrap_angle(heading_at(section.end) - heading_at(section.start));
            if turn * section.value < 0.0 && turn.abs() > OPPOSITE_TURN {
                warnings.push(LayingWarning {
                    position: source.at((section.start + section.end) / 2.0),
                    message: format!(
                        "official curve of {:.0} m radius: the map turns the other way and is followed",
                        section.value.recip().abs()
                    ),
                });
                section.value = -section.value;
            }
        }
        placed
    }
}

/// Moves a switch away from its neighbours on the same track.
fn free_place(wanted: f64, sign: f64, length: f64, neighbours: impl Iterator<Item = f64>) -> f64 {
    let mut neighbours: Vec<f64> = neighbours.map(|distance| sign * distance).collect();
    neighbours.sort_by(f64::total_cmp);
    let mut place = sign * wanted;
    for neighbour in neighbours {
        if (place - neighbour).abs() < SWITCH_SPACING {
            place = neighbour + SWITCH_SPACING;
        }
    }
    (sign * place).clamp(
        SWITCH_SPACING.min(length / 2.0),
        (length - SWITCH_SPACING).max(length / 2.0),
    )
}

/// Official sections include their clothoids: the middle of a clothoid is inside the curve.
fn official_bends(sections: &[PlacedSection], speed_at: impl Fn(f64) -> f64) -> Vec<PlannedBend> {
    let mut bends: Vec<PlannedBend> = sections
        .iter()
        .map(|section| PlannedBend {
            start: section.start,
            end: section.end,
            curvature: section.value,
            is_official: true,
        })
        .collect();
    for index in 1..bends.len() {
        let (before, after) = (bends[index - 1], bends[index]);
        let is_joint = (before.end - after.start).abs() < 1.0;
        if !is_joint || (before.curvature == 0.0) == (after.curvature == 0.0) {
            continue;
        }
        let (curve, sign) = if before.curvature == 0.0 {
            (after, 1.0)
        } else {
            (before, -1.0)
        };
        let transition =
            transition_length(before.curvature, after.curvature, speed_at(after.start));
        let shift = sign * (transition / 2.0).min((curve.end - curve.start) / 4.0);
        bends[index - 1].end += shift;
        bends[index].start += shift;
    }
    bends
}

/// What the points show, where there are no official curves.
fn guessed_bends(
    source: &Polyline,
    official: &[PlannedBend],
    start: f64,
    end: f64,
) -> Vec<PlannedBend> {
    let covered: f64 = stitch(official, &[], start, end)
        .iter()
        .map(|bend| bend.end - bend.start)
        .sum();
    if covered > end - start - 1.0 {
        return Vec::new();
    }
    let mut points = vec![source.at(start)];
    let mut distances = vec![start];
    for (point, &distance) in source.points.iter().zip(&source.distances) {
        if distance > start + 1.0 && distance < end - 1.0 {
            points.push(*point);
            distances.push(distance);
        }
    }
    points.push(source.at(end));
    distances.push(end);
    straights_and_arcs(&points, &distances)
        .into_iter()
        .map(|(start, end, curvature)| PlannedBend {
            start,
            end,
            curvature,
            is_official: false,
        })
        .collect()
}

fn clipped(bends: &[PlannedBend], start: f64, end: f64) -> impl Iterator<Item = PlannedBend> {
    bends
        .iter()
        .map(move |bend| PlannedBend {
            start: bend.start.max(start),
            end: bend.end.min(end),
            ..*bend
        })
        .filter(|bend| bend.end - bend.start > 1e-6)
}

/// `first` where it is known, `second` elsewhere. Both are in order.
fn stitch(first: &[PlannedBend], second: &[PlannedBend], start: f64, end: f64) -> Vec<PlannedBend> {
    let mut bends = Vec::new();
    let mut reached = start;
    for bend in clipped(first, start, end) {
        bends.extend(clipped(second, reached, bend.start));
        if bend.end > reached {
            bends.push(PlannedBend {
                start: bend.start.max(reached),
                ..bend
            });
            reached = bend.end;
        }
    }
    bends.extend(clipped(second, reached, end));
    bends
}

/// Fills the holes, then merges similar neighbours and removes tiny bends.
fn tidy(mut bends: Vec<PlannedBend>, start: f64, end: f64) -> Vec<PlannedBend> {
    let is_same = |first: f64, second: f64| {
        (first == 0.0 && second == 0.0)
            || (first * second > 0.0
                && (first - second).abs() < 0.15 * first.abs().max(second.abs()))
            || (first - second).abs() < 1.0 / 20_000.0
    };
    let length_of = |bend: &PlannedBend| bend.end - bend.start;
    if bends.is_empty() {
        bends.push(PlannedBend {
            start,
            end,
            curvature: 0.0,
            is_official: false,
        });
    }
    let last = bends.len() - 1;
    bends[0].start = start;
    bends[last].end = end;
    for index in 1..bends.len() {
        bends[index].start = bends[index - 1].end;
    }
    while bends.len() > 1 {
        let twins = (1..bends.len())
            .find(|&index| is_same(bends[index - 1].curvature, bends[index].curvature));
        if let Some(index) = twins {
            let second = bends.remove(index);
            let first = &mut bends[index - 1];
            let longest = if length_of(first) >= length_of(&second) {
                *first
            } else {
                second
            };
            *first = PlannedBend {
                start: first.start,
                end: second.end,
                ..longest
            };
            continue;
        }
        let Some(shortest) = (0..bends.len())
            .min_by(|&first, &second| {
                length_of(&bends[first]).total_cmp(&length_of(&bends[second]))
            })
            .filter(|&index| length_of(&bends[index]) < SHORTEST_BEND)
        else {
            break;
        };
        let removed = bends.remove(shortest);
        if shortest == 0 {
            bends[0].start = removed.start;
        } else if shortest == bends.len() {
            bends[shortest - 1].end = removed.end;
        } else {
            let middle = (removed.start + removed.end) / 2.0;
            bends[shortest - 1].end = middle;
            bends[shortest].start = middle;
        }
    }
    bends
}

fn find_parallels(source: &Polyline, laid: &[LaidChain]) -> Vec<Parallel> {
    if source.length() < SHORTEST_DETAILED_CHAIN {
        return Vec::new();
    }
    // Nearest laid track of each point: its index, the distance along it and the offset.
    let nearest: Vec<Option<(usize, f64, f64)>> = source
        .points
        .iter()
        .map(|&point| {
            laid.iter()
                .enumerate()
                .filter_map(|(index, host)| {
                    let (offset, guess) = host.source.nearest(point);
                    if offset > 2.0 * LARGEST_SPACING {
                        return None;
                    }
                    let distance = host.curve.project(point, guess, 8);
                    let offset = host.curve.pose_at(distance).offset_of(point);
                    let is_beside = distance > -1.0 && distance < host.curve.length + 1.0;
                    (is_beside && offset.abs() < LARGEST_SPACING)
                        .then_some((index, distance, offset))
                })
                .min_by(|first, second| first.2.abs().total_cmp(&second.2.abs()))
        })
        .collect();

    let mut parallels = Vec::new();
    let mut first = 0;
    while first < nearest.len() {
        let Some((host, ..)) = nearest[first] else {
            first += 1;
            continue;
        };
        let places: Vec<(f64, f64)> = nearest[first..]
            .iter()
            .map_while(|place| {
                place
                    .filter(|(index, ..)| *index == host)
                    .map(|(_, distance, offset)| (distance, offset))
            })
            .collect();
        let offset_of = |index: usize| places[index].1;
        let spans = partition(
            places.len(),
            1,
            LONGEST_SPACING_SPAN,
            |start, end, _| {
                let mut offsets: Vec<f64> = (start..=end).map(offset_of).collect();
                offsets.sort_by(f64::total_cmp);
                let median = offsets[offsets.len() / 2];
                let spread: f64 = offsets
                    .iter()
                    .map(|offset| ((offset - median) / SPACING_NOISE).powi(2))
                    .sum();
                Some((SPACING_CHANGE_COST + spread, median))
            },
            |_, _| 0.0,
        );
        for span in spans {
            let (mut start, mut end) = (span.first, span.last);
            while start < end && (offset_of(start) - span.shape).abs() > SPACING_NOISE {
                start += 1;
            }
            while start < end && (offset_of(end) - span.shape).abs() > SPACING_NOISE {
                end -= 1;
            }
            let parallel = Parallel {
                host,
                offset: span.shape,
                start: source.distances[first + start],
                end: source.distances[first + end],
                host_start: places[start].0,
                host_end: places[end].0,
            };
            if parallel.end - parallel.start >= SHORTEST_PARALLEL {
                parallels.push(parallel);
            }
        }
        first += places.len();
    }
    parallels
}

/// The bends of the host, seen from a parallel chain, between two distances of the chain.
fn host_bends(parallel: &Parallel, laid: &[LaidChain], start: f64, end: f64) -> Vec<PlannedBend> {
    let bends = &laid[parallel.host].alignment.bends;
    let ratio = (parallel.end - parallel.start) / (parallel.host_end - parallel.host_start);
    let place = |host_distance: f64| parallel.start + (host_distance - parallel.host_start) * ratio;
    let mut joint = 0.0;
    let mut seen = Vec::new();
    for (index, bend) in bends.iter().enumerate() {
        // The outer bends go on beyond the ends.
        let first = if index == 0 { -1e9 } else { joint };
        joint += bend.length;
        let last = if index + 1 == bends.len() { 1e9 } else { joint };
        let (one, other) = (place(first), place(last));
        let (bend_start, bend_end) = (one.min(other).max(start), one.max(other).min(end));
        if bend_end - bend_start > 1e-6 {
            seen.push(PlannedBend {
                start: bend_start,
                end: bend_end,
                curvature: ratio.signum() * bend.curvature
                    / (1.0 - bend.curvature * parallel.offset),
                is_official: false,
            });
        }
    }
    seen.sort_by(|first, second| first.start.total_cmp(&second.start));
    seen
}

/// When a chain leaves a track by a switch, then runs parallel to it, an opposite arc brings it
/// back to the same direction. Returns that part and starts the parallel after it.
fn join_parallel(
    departure: &Departure,
    is_end: bool,
    length: f64,
    parallels: &mut [Parallel],
    laid: &[LaidChain],
) -> Vec<PlannedBend> {
    let Attachment { host, turnout, .. } = departure.attachment;
    let arc = turnout.arc_length();
    for parallel in parallels.iter_mut() {
        if parallel.host != host {
            continue;
        }
        let needed = 2.0 * arc + (parallel.offset.abs() / turnout.tangent - arc).max(0.0);
        let gap = if is_end {
            length - parallel.end
        } else {
            parallel.start
        };
        let cut = needed.max(gap);
        if needed > length / 2.0
            || gap > needed + 60.0
            || parallel.end - parallel.start - (cut - gap) < 100.0
        {
            continue;
        }
        let ratio = (parallel.host_end - parallel.host_start) / (parallel.end - parallel.start);
        let curvature = departure.side / turnout.radius;
        // Going from the start of the chain, a left curve of the last switch is a right one.
        let (straight, opposite, change) = if is_end {
            parallel.host_end -= (cut - gap) * ratio;
            parallel.end = length - cut;
            (
                (length - cut + arc, length - arc),
                (length - cut, length - cut + arc),
                curvature,
            )
        } else {
            parallel.host_start += (cut - gap) * ratio;
            parallel.start = cut;
            ((arc, cut - arc), (cut - arc, cut), -curvature)
        };
        let mut bends = host_bends(parallel, laid, straight.0, straight.1);
        bends.extend(
            host_bends(parallel, laid, opposite.0, opposite.1)
                .into_iter()
                .map(|bend| PlannedBend {
                    curvature: bend.curvature + change,
                    ..bend
                }),
        );
        return bends;
    }
    Vec::new()
}

fn targets(source: &Polyline, parallels: &[Parallel], laid: &[LaidChain]) -> Vec<Target> {
    let mut targets: Vec<Target> = source
        .points
        .iter()
        .zip(&source.distances)
        .filter(|(_, distance)| {
            !parallels
                .iter()
                .any(|parallel| (parallel.start..=parallel.end).contains(*distance))
        })
        .map(|(&position, &distance)| Target {
            position,
            distance,
            tolerance: POINT_TOLERANCE,
        })
        .collect();
    for parallel in parallels {
        let curve = &laid[parallel.host].curve;
        let count = ((parallel.end - parallel.start) / PARALLEL_STEP).ceil();
        for index in 0..=count as usize {
            let ratio = index as f64 / count;
            let between = |start: f64, end: f64| start + ratio * (end - start);
            let pose = curve.pose_at(between(parallel.host_start, parallel.host_end));
            targets.push(Target {
                position: pose.position + pose.right() * parallel.offset,
                distance: between(parallel.start, parallel.end),
                tolerance: PARALLEL_TOLERANCE,
            });
        }
    }
    targets.sort_by(|first, second| first.distance.total_cmp(&second.distance));
    targets
}

/// A chain being fitted.
#[derive(Clone)]
struct Layout {
    alignment: Alignment,
    goals: Vec<BendGoal>,
    targets: Vec<Target>,
    is_start_fixed: bool,
    end: Option<Pose>,
    cost: f64,
}

impl Layout {
    /// Returns whether the end is reached exactly.
    fn fit(&mut self, speed_at: &impl Fn(f64) -> f64) -> bool {
        self.set_transitions(speed_at);
        if self.goals.len() > 4 {
            self.unroll();
        }
        self.reach_free_ends();
        for _ in 0..3 {
            self.improve(40);
            self.set_transitions(speed_at);
        }
        self.improve(40);
        self.prune(speed_at);
        if self.straighten() {
            self.set_transitions(speed_at);
            self.improve(40);
        }
        for _ in 0..3 {
            if !self.shorten_overlaps() {
                break;
            }
            self.improve(40);
        }
        self.shorten_overlaps();
        let Some(end) = self.end else {
            return true;
        };
        if self.close(end) {
            return true;
        }
        // The turnouts chosen are too large for the space there is.
        for goal in &mut self.goals {
            goal.is_curvature_fixed = false;
        }
        self.improve(40);
        self.shorten_overlaps();
        self.close(end)
    }

    /// A fit may leave a bend shorter than its share of the clothoids around it. Returns whether
    /// there was one.
    fn shorten_overlaps(&mut self) -> bool {
        let is_overlapping =
            (0..self.alignment.bends.len()).any(|bend| self.alignment.plain_length(bend) < -1e-6);
        let bends = &mut self.alignment.bends;
        let lengths: Vec<f64> = bends.iter().map(|bend| bend.length).collect();
        let last = bends.len() - 1;
        let mut transitions: Vec<f64> = bends[..last].iter().map(|bend| bend.transition).collect();
        shorten_to_fit(&mut transitions, &lengths, 1.0);
        for (bend, transition) in bends.iter_mut().zip(transitions) {
            bend.transition = transition;
        }
        is_overlapping
    }

    fn improve(&mut self, iterations: usize) {
        (self.alignment, self.cost) = fit(
            &self.alignment,
            &FitProblem {
                targets: &self.targets,
                goals: &self.goals,
                is_start_fixed: self.is_start_fixed,
                end: self.end,
            },
            iterations,
        );
        self.reach_free_ends();
    }

    /// The points only hold the track sideways: nothing stops it from sliding along itself where
    /// it just starts or stops.
    fn reach_free_ends(&mut self) {
        if !self.is_start_fixed {
            self.reach_first_target();
        }
        if self.end.is_none() {
            self.reach_last_target();
        }
    }

    fn reach_first_target(&mut self) {
        let Some(target) = self.targets.first() else {
            return;
        };
        let curve = self.alignment.curve();
        let next = self.alignment.bends.len().min(2) - 1;
        let shortest = self.alignment.transition_before(next) / 2.0 + 1.0;
        let first = &mut self.alignment.bends[0];
        let excess = curve
            .project(target.position, 0.0, 8)
            .min(first.length - shortest);
        self.alignment.start = curve.pose_at(excess);
        first.length -= excess;
        self.goals[0].length = first.length;
        for target in &mut self.targets {
            target.distance -= excess;
        }
    }

    fn reach_last_target(&mut self) {
        let Some(target) = self.targets.last() else {
            return;
        };
        let last = self.goals.len() - 1;
        let shortest = self.alignment.transition_before(last) / 2.0 + 1.0;
        for _ in 0..3 {
            let curve = self.alignment.curve();
            let missing = curve.project(target.position, curve.length, 8) - curve.length;
            let bend = &mut self.alignment.bends[last];
            bend.length = (bend.length + missing).max(shortest);
            self.goals[last].length = bend.length;
        }
    }

    /// Removes the guessed bends that are not worth their place, the least visible one first.
    fn prune(&mut self, speed_at: &impl Fn(f64) -> f64) {
        loop {
            let bends = &self.alignment.bends;
            let mut candidates: Vec<(f64, usize)> = (0..bends.len())
                .filter(|&index| self.goals[index].is_optional)
                .filter_map(|index| {
                    let change = [index.checked_sub(1), Some(index + 1)]
                        .into_iter()
                        .flatten()
                        .filter_map(|neighbour| bends.get(neighbour))
                        .map(|neighbour| (neighbour.curvature - bends[index].curvature).abs())
                        .reduce(f64::min)?;
                    let visible = change * bends[index].length.powi(2) / 8.0;
                    (visible < 1.0).then_some((visible, index))
                })
                .collect();
            candidates.sort_by(|first, second| first.0.total_cmp(&second.0));
            let simpler = candidates.into_iter().find_map(|(_, index)| {
                let mut simpler = self.without(index)?;
                simpler.set_transitions(speed_at);
                simpler.improve(15);
                (simpler.cost < self.cost + BEND_COST).then_some(simpler)
            });
            match simpler {
                Some(simpler) => *self = simpler,
                None => break,
            }
        }
    }

    fn without(&self, index: usize) -> Option<Self> {
        let mut layout = self.clone();
        let removed = layout.alignment.bends.remove(index);
        layout.goals.remove(index);
        let neighbours: Vec<usize> = [index.checked_sub(1), Some(index)]
            .into_iter()
            .flatten()
            .filter(|&neighbour| neighbour < layout.goals.len())
            .collect();
        let share = removed.length / neighbours.len().max(1) as f64;
        for neighbour in neighbours {
            layout.alignment.bends[neighbour].length += share;
            layout.goals[neighbour].length += share;
        }
        layout.merge_straights();
        layout
            .goals
            .iter()
            .any(|goal| !goal.is_curvature_fixed)
            .then_some(layout)
    }

    /// Fits more and more bends from the start: a small error on the first curve would otherwise
    /// move the end of a long track by hundreds of metres.
    fn unroll(&mut self) {
        let goals: Vec<BendGoal> = self
            .goals
            .iter()
            .map(|goal| BendGoal {
                length_tolerance: goal.length_tolerance.min(FIRST_LENGTH_TOLERANCE),
                ..*goal
            })
            .collect();
        let planned = self.alignment.bends.clone();
        let mut alignment = Alignment {
            start: self.alignment.start,
            bends: Vec::new(),
        };
        let mut length = 0.0;
        for (index, bend) in planned.iter().enumerate() {
            if let Some(previous) = alignment.bends.last_mut() {
                previous.transition = planned[index - 1].transition;
            }
            alignment.bends.push(Bend {
                transition: 0.0,
                ..*bend
            });
            length += bend.length;
            let known = self
                .targets
                .partition_point(|target| target.distance <= length + 1.0);
            if known < 2 {
                continue;
            }
            (alignment, _) = fit(
                &alignment,
                &FitProblem {
                    targets: &self.targets[..known],
                    goals: &goals[..=index],
                    is_start_fixed: self.is_start_fixed,
                    end: None,
                },
                5,
            );
        }
        self.alignment = alignment;
    }

    /// Clothoids that suit the speed, none next to the arc of a turnout.
    fn set_transitions(&mut self, speed_at: &impl Fn(f64) -> f64) {
        let bends = &mut self.alignment.bends;
        let mut joint = 0.0;
        let mut transitions: Vec<f64> = (1..bends.len())
            .map(|index| {
                joint += bends[index - 1].length;
                if self.goals[index - 1].is_curvature_fixed || self.goals[index].is_curvature_fixed
                {
                    return 0.0;
                }
                transition_length(
                    bends[index - 1].curvature,
                    bends[index].curvature,
                    speed_at(joint),
                )
            })
            .collect();
        let lengths: Vec<f64> = bends.iter().map(|bend| bend.length).collect();
        shorten_to_fit(&mut transitions, &lengths, TRANSITION_SHARE);
        for (bend, transition) in bends.iter_mut().zip(transitions) {
            bend.transition = transition;
        }
    }

    /// Lays the widest curves straight. Returns whether there were any.
    fn straighten(&mut self) -> bool {
        let bends = &mut self.alignment.bends;
        let mut is_changed = false;
        for (bend, goal) in bends.iter_mut().zip(&mut self.goals) {
            if bend.curvature != 0.0
                && bend.curvature.abs() < 1.0 / LARGEST_RADIUS
                && !goal.is_curvature_fixed
            {
                bend.curvature = 0.0;
                goal.curvature = 0.0;
                is_changed = true;
            }
        }
        if !is_changed {
            return false;
        }
        self.merge_straights();
        true
    }

    fn merge_straights(&mut self) {
        let bends = &mut self.alignment.bends;
        let mut index = 1;
        while index < bends.len() {
            let is_pair = bends[index - 1].curvature == 0.0
                && bends[index].curvature == 0.0
                && !self.goals[index - 1].is_curvature_fixed
                && !self.goals[index].is_curvature_fixed;
            if !is_pair {
                index += 1;
                continue;
            }
            let removed = bends.remove(index);
            self.goals.remove(index);
            let length = bends[index - 1].length + removed.length;
            bends[index - 1].length = length;
            bends[index - 1].transition = removed.transition;
            self.goals[index - 1] = BendGoal {
                length,
                length_tolerance: GUESSED_LENGTH_TOLERANCE,
                ..self.goals[index - 1]
            };
        }
    }

    fn close(&mut self, end: Pose) -> bool {
        let variables: Vec<Variable> = self
            .goals
            .iter()
            .enumerate()
            .flat_map(|(bend, goal)| {
                let is_free = goal.curvature != 0.0 && !goal.is_curvature_fixed;
                [
                    Some(Variable::Length(bend)),
                    is_free.then_some(Variable::Curvature(bend)),
                ]
            })
            .flatten()
            .collect();
        let gap = end_gap(&self.alignment, end);
        let is_near = DVec2::new(gap[0], gap[1]).length() < 1.0;
        let closed = is_near
            .then(|| {
                satisfy(&self.alignment, &variables, |alignment| {
                    end_gap(alignment, end).to_vec()
                })
            })
            .flatten();
        if let Some(alignment) = closed {
            self.alignment = alignment;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_clothoids_are_shortened_without_changing_the_length() {
        let bend = |length: f64, curvature: f64, transition: f64| Bend {
            length,
            curvature,
            transition,
        };
        let bends = vec![
            bend(300.0, 0.0, 120.0),
            bend(50.0, 1.0 / 8000.0, 100.0),
            bend(300.0, -1.0 / 3000.0, 0.0),
        ];
        let mut layout = Layout {
            alignment: Alignment {
                start: Pose {
                    position: DVec2::ZERO,
                    heading: 0.0,
                },
                bends,
            },
            goals: Vec::new(),
            targets: Vec::new(),
            is_start_fixed: false,
            end: None,
            cost: 0.0,
        };
        assert!(layout.shorten_overlaps());
        assert!(!layout.shorten_overlaps());
        let curve = layout.alignment.curve();
        let laid: f64 = curve
            .elements(0.0, curve.length)
            .iter()
            .map(|element| element.length())
            .sum();
        assert!((laid - 650.0).abs() < 1e-6);
    }
}
