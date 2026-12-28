//! Puts the signals and signs of a source on a laid track.
//!
//! The segments of a laid track have no name: the source tracks beside them give it. Kilometre
//! points give the distances. In the SNCF copy of 2018, the positions of the signals are computed
//! from the kilometre points on a rough shape of the line: up to 23 m from the gantries seen on
//! aerial photos, against 8 m for the kilometre points placed with the gradients.

use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, bail, ensure};
use glam::DVec2;
use railer_sim::format::track::{
    NodeKind, SegmentEnd, SegmentId, Sign, SignId, SignKind, Signal, SignalId, SignalKind,
    SignalMount, TrackFile, TravelDirection,
};

use super::alignment::{Alignment, Curve};
use super::assembly::rounded;
use super::official::track_name;
use super::polyline::Polyline;
use super::{LayingWarning, check};
use crate::KilometreReference;
use crate::features::{ImportedFeatures, RailwayPoint, RailwayPointKind, RunningDirection, Side};

/// Signs of the SNCF that are only shown, with their code as text.
const PLATES: [&str; 7] = [
    "CHEVRON", "G", "BP DIS", "BP EXE", "BP FIN", "CC EXE", "CC FIN",
];
/// On average, between a segment and the source track that gives its name.
const LARGEST_NAME_OFFSET: f64 = 1.5;
/// Between a kilometre point on the line and the track of its signal.
const LARGEST_OFFSET: f64 = 30.0;
/// Kilometre points this far beyond the end of a track are still on it.
const END_TOLERANCE: f64 = 1.0;
/// To know which way kilometre points increase.
const DIRECTION_STEP: f64 = 10.0;
/// From the middle of the track to a post beside it.
const POST_OFFSET: f64 = 2.6;
/// From this post to the middle of another track.
const POST_CLEARANCE: f64 = 2.2;
/// A signal or sign of the same kind this close is the same one, moved by the author.
const SAME_PLACE: f64 = 20.0;
/// The limits come from another source than the signs: the next one may start this much before its
/// sign.
const ZONE_END_MARGIN: f64 = 150.0;
/// Kilometres per hour that signals can show.
const REDUCED_SPEEDS: (u32, u32) = (30, 60);

#[derive(Clone, Debug)]
pub struct SignalImport {
    pub track: TrackFile,
    pub signal_count: usize,
    pub sign_count: usize,
    /// Already on the track.
    pub known_count: usize,
    pub left_out: Vec<LayingWarning>,
}

/// Line and name on this line.
type TrackName = (String, String);

#[derive(Clone, Copy)]
struct Place {
    segment: SegmentId,
    distance: f64,
    direction: TravelDirection,
}

enum Kind {
    Signal(SignalKind),
    Sign(SignKind),
    /// The speed is not in the source.
    Announcement,
}

struct Placed<'a> {
    point: &'a RailwayPoint,
    kind: Kind,
    place: Place,
    mount: SignalMount,
}

/// Adds the signals and signs of the sources that are not there yet. Speeds are estimated: those
/// announced by signs from the limits of the track, those shown by signals from its switches.
pub fn add_signals(track: &TrackFile, features: &ImportedFeatures) -> anyhow::Result<SignalImport> {
    let points: Vec<&RailwayPoint> = features
        .points
        .iter()
        .filter(|point| {
            point.kind == RailwayPointKind::Signal
                && point.category.is_some()
                && point.kilometre_point.is_some()
        })
        .collect();
    ensure!(
        !points.is_empty(),
        "no signal with a kilometre point was imported"
    );

    let mut left_out = Vec::new();
    let mut placed = Vec::new();
    let placer = Placer::new(track, features)?;
    for point in points {
        match placer.place(point) {
            Ok(found) => placed.push(found),
            Err(error) => left_out.push(warning(point, &format!("{error:#}"))),
        }
    }

    let network = Network::new(track);
    let zone_marks: Vec<(Place, bool)> = placed
        .iter()
        .filter_map(|found| match found.kind {
            Kind::Sign(SignKind::ZoneStarts) => Some((found.place, true)),
            Kind::Sign(SignKind::ZoneEnds) => Some((found.place, false)),
            _ => None,
        })
        .collect();
    placed.retain_mut(|found| {
        if matches!(found.kind, Kind::Announcement) {
            match network.announced_speed(found.place, &zone_marks) {
                Ok(speed) => found.kind = Kind::Sign(SignKind::SpeedAnnounced(speed)),
                Err(error) => {
                    left_out.push(warning(found.point, &format!("{error:#}")));
                    return false;
                }
            }
        }
        true
    });
    let is_on_track = |kind: SignalKind, place: Place| {
        track
            .signals
            .iter()
            .any(|signal| signal.kind == kind && placer.is_same_place(place, place_of(signal)))
    };
    let is_main =
        |kind: SignalKind| matches!(kind, SignalKind::Block | SignalKind::ProtectedStop);
    let mut main_signals: Vec<Place> = track
        .signals
        .iter()
        .filter(|signal| is_main(signal.kind))
        .map(place_of)
        .collect();
    main_signals.extend(placed.iter().filter_map(|found| match found.kind {
        Kind::Signal(kind) if is_main(kind) && !is_on_track(kind, found.place) => Some(found.place),
        _ => None,
    }));

    let mut result = track.clone();
    let signal_ids = track.signals.iter().map(|signal| signal.id.0);
    let sign_ids = track.signs.iter().map(|sign| sign.id.0);
    let mut last_signal_id = signal_ids.max().unwrap_or(0);
    let mut last_sign_id = sign_ids.max().unwrap_or(0);
    let mut known_count = 0;
    for found in placed {
        let Place {
            segment,
            distance,
            direction,
        } = found.place;
        match found.kind {
            Kind::Signal(kind) => {
                if is_on_track(kind, found.place) {
                    known_count += 1;
                    continue;
                }
                let shows_reduced_speed = match kind {
                    SignalKind::Shunting => None,
                    _ => network.reduced_speed(found.place, &main_signals),
                };
                last_signal_id += 1;
                result.signals.push(Signal {
                    id: SignalId(last_signal_id),
                    name: plate_text(found.point),
                    kind,
                    segment,
                    distance,
                    direction,
                    mount: found.mount,
                    shows_reduced_speed,
                });
            }
            Kind::Sign(kind) => {
                let is_known = track.signs.iter().any(|sign| {
                    let place = Place {
                        segment: sign.segment,
                        distance: sign.distance,
                        direction: sign.direction,
                    };
                    sign.kind == kind && placer.is_same_place(found.place, place)
                });
                if is_known {
                    known_count += 1;
                    continue;
                }
                last_sign_id += 1;
                result.signs.push(Sign {
                    id: SignId(last_sign_id),
                    kind,
                    segment,
                    distance,
                    direction,
                    mount: found.mount,
                });
            }
            Kind::Announcement => {}
        }
    }
    check(&result)?;
    Ok(SignalImport {
        signal_count: result.signals.len() - track.signals.len(),
        sign_count: result.signs.len() - track.signs.len(),
        known_count,
        left_out,
        track: result,
    })
}

fn place_of(signal: &Signal) -> Place {
    Place {
        segment: signal.segment,
        distance: signal.distance,
        direction: signal.direction,
    }
}

fn warning(point: &RailwayPoint, reason: &str) -> LayingWarning {
    let code = point.category.as_deref().unwrap_or_default();
    let name = point.name.as_deref().unwrap_or_default();
    let label = format!("{code} {name}");
    LayingWarning {
        position: point.position.unwrap_or_default(),
        message: format!(
            "{} on track {}, kilometre point {:.3}: {reason}",
            label.trim_end(),
            point.track.as_deref().unwrap_or_default(),
            point.kilometre_point.unwrap_or_default() / 1000.0,
        ),
    }
}

/// The spaces differ from one record to the next.
fn plate_text(point: &RailwayPoint) -> String {
    let name = point.name.as_deref().unwrap_or_default();
    name.split_whitespace().collect()
}

fn kind_of(point: &RailwayPoint) -> Option<Kind> {
    Some(match point.category.as_deref()? {
        "S" => Kind::Signal(SignalKind::Block),
        "CARRE" => Kind::Signal(SignalKind::ProtectedStop),
        "CV" => Kind::Signal(SignalKind::Shunting),
        "GA" => Kind::Sign(SignKind::StopBoard),
        "Z" => Kind::Sign(SignKind::ZoneStarts),
        "R" => Kind::Sign(SignKind::ZoneEnds),
        "TIV D FIXE" => Kind::Announcement,
        // Where trains stop, by their number of coaches.
        "ARRET VOY" => Kind::Sign(SignKind::Plate(plate_text(point))),
        code if PLATES.contains(&code) => Kind::Sign(SignKind::Plate(code.to_owned())),
        _ => return None,
    })
}

fn end_segment(end: SegmentEnd) -> SegmentId {
    let (SegmentEnd::Start(segment) | SegmentEnd::End(segment)) = end;
    segment
}

/// Finds the place of a record on the track.
struct Placer<'a> {
    curves: Vec<(SegmentId, Curve)>,
    names: HashMap<SegmentId, TrackName>,
    lines: Vec<Line<'a>>,
}

struct Line<'a> {
    code: &'a str,
    part: Option<&'a str>,
    reference: KilometreReference,
    is_calibrated: bool,
}

impl<'a> Placer<'a> {
    fn new(track: &TrackFile, features: &'a ImportedFeatures) -> anyhow::Result<Self> {
        let curves: Vec<(SegmentId, Curve)> = track
            .segments
            .iter()
            .map(|segment| (segment.id, Alignment::from_segment(segment).curve()))
            .collect();

        let mut sources: BTreeMap<TrackName, Vec<Polyline>> = BTreeMap::new();
        for source in &features.tracks {
            if let (Some(line), Some(name)) = (&source.line, &source.track)
                && source.shape.len() >= 2
            {
                sources
                    .entry((line.clone(), track_name(name).to_owned()))
                    .or_default()
                    .push(Polyline::new(source.shape.clone()));
            }
        }
        let names = curves
            .iter()
            .filter_map(|(id, curve)| {
                let places = [0.1, 0.3, 0.5, 0.7, 0.9]
                    .map(|share| curve.pose_at(share * curve.length).position);
                let mean_offset = |shapes: &[Polyline]| {
                    let offset = |place: &DVec2| {
                        shapes
                            .iter()
                            .map(|shape| shape.nearest(*place).0)
                            .fold(f64::INFINITY, f64::min)
                    };
                    places.iter().map(offset).sum::<f64>() / places.len() as f64
                };
                let (name, offset) = sources
                    .iter()
                    .map(|(name, shapes)| (name, mean_offset(shapes)))
                    .min_by(|first, second| first.1.total_cmp(&second.1))?;
                (offset <= LARGEST_NAME_OFFSET).then(|| (*id, name.clone()))
            })
            .collect();

        let gradients = ImportedFeatures {
            gradients: features.gradients.clone(),
            ..ImportedFeatures::default()
        };
        let mut lines = Vec::new();
        for shape in &features.line_shapes {
            let known_points = gradients.known_kilometre_points(shape);
            lines.push(Line {
                code: &shape.line,
                part: shape.line_part.as_deref(),
                reference: KilometreReference::new(shape, &known_points)
                    .with_context(|| format!("shape of the line {}", shape.line))?,
                is_calibrated: !known_points.is_empty(),
            });
        }
        ensure!(
            !lines.is_empty(),
            "no line shape was imported: it is needed to place kilometre points"
        );
        Ok(Self {
            curves,
            names,
            lines,
        })
    }

    fn place(&self, point: &'a RailwayPoint) -> anyhow::Result<Placed<'a>> {
        let kind = kind_of(point).context("the game has no such sign")?;
        let kilometre_point = point.kilometre_point.context("no kilometre point")?;
        let is_increasing = match point.direction {
            Some(RunningDirection::IncreasingKilometrePoints) => true,
            Some(RunningDirection::DecreasingKilometrePoints) => false,
            _ => bail!("no direction"),
        };
        let mount = match point.side.context("no side")? {
            Side::Left => SignalMount::Left,
            Side::Right => SignalMount::Right,
            Side::Above => SignalMount::Above,
        };

        let code = point.line.as_deref().context("no line")?;
        let line = self
            .lines
            .iter()
            .filter(|line| line.code == code)
            .find(|line| {
                (line.part.is_none()
                    || point.line_part.is_none()
                    || line.part == point.line_part.as_deref())
                    && line.reference.position(kilometre_point).is_some()
            })
            .context("its kilometre point is not on a known line")?;
        let on_line = line
            .reference
            .position(kilometre_point)
            .context("its kilometre point is not on a known line")?;
        let position = match point.position {
            Some(position) if !line.is_calibrated => position,
            _ => on_line,
        };
        let step = |metres: f64| {
            line.reference
                .position(kilometre_point + metres)
                .unwrap_or(on_line)
        };
        let increasing = step(DIRECTION_STEP) - step(-DIRECTION_STEP);

        let name = track_name(point.track.as_deref().context("no track")?);
        let (segment, curve, distance, offset) = self
            .curves
            .iter()
            .filter(|(id, _)| {
                self.names
                    .get(id)
                    .is_some_and(|(line, track)| line == code && track == name)
            })
            .map(|(id, curve)| {
                let distance = curve.nearest(position);
                let inside = distance.clamp(0.0, curve.length);
                let offset = curve.pose_at(inside).position.distance(position);
                (*id, curve, distance, offset)
            })
            .min_by(|first, second| first.3.total_cmp(&second.3))
            .context("the route does not have this track")?;
        ensure!(
            offset <= LARGEST_OFFSET
                && (-END_TOLERANCE..=curve.length + END_TOLERANCE).contains(&distance),
            "the route does not have this track there"
        );
        let distance = rounded(distance.clamp(0.0, curve.length));
        let is_forward = (curve.pose_at(distance).forward().dot(increasing) > 0.0) == is_increasing;
        let place = Place {
            segment,
            distance,
            direction: if is_forward {
                TravelDirection::Forward
            } else {
                TravelDirection::Backward
            },
        };
        Ok(Placed {
            point,
            kind,
            place,
            mount: self.possible_mount(mount, place),
        })
    }

    /// The other side when a post would stand on the next track.
    fn possible_mount(&self, mount: SignalMount, place: Place) -> SignalMount {
        let opposite = match mount {
            SignalMount::Left => SignalMount::Right,
            SignalMount::Right => SignalMount::Left,
            SignalMount::Above => return mount,
        };
        let Some((_, curve)) = self.curves.iter().find(|(id, _)| *id == place.segment) else {
            return mount;
        };
        let pose = match place.direction {
            TravelDirection::Forward => curve.pose_at(place.distance),
            TravelDirection::Backward => curve.pose_at(place.distance).reversed(),
        };
        let is_free = |mount: SignalMount| {
            let offset = match mount {
                SignalMount::Left => -POST_OFFSET,
                _ => POST_OFFSET,
            };
            let post = pose.position + pose.right() * offset;
            self.curves.iter().all(|(_, curve)| {
                let nearest = curve.nearest(post).clamp(0.0, curve.length);
                curve.pose_at(nearest).position.distance(post) >= POST_CLEARANCE
            })
        };
        if !is_free(mount) && is_free(opposite) {
            opposite
        } else {
            mount
        }
    }

    /// On the same track, that a switch may have cut between the two. Its segments may have no name:
    /// the sources of this import can stop before their end.
    fn is_same_place(&self, first: Place, second: Place) -> bool {
        let pose = |place: Place| {
            let (_, curve) = self.curves.iter().find(|(id, _)| *id == place.segment)?;
            let pose = curve.pose_at(place.distance);
            Some(match place.direction {
                TravelDirection::Forward => pose,
                TravelDirection::Backward => pose.reversed(),
            })
        };
        let (Some(first_pose), Some(second_pose)) = (pose(first), pose(second)) else {
            return false;
        };
        let gap = second_pose.position - first_pose.position;
        gap.length() <= SAME_PLACE
            && gap.dot(first_pose.right()).abs() <= LARGEST_NAME_OFFSET
            && first_pose.forward().dot(second_pose.forward()) > 0.0
    }
}

/// Part of a segment on the way of a train.
struct Stretch {
    segment: SegmentId,
    direction: TravelDirection,
    from: f64,
    to: f64,
    /// The diverging track of the switch at its end, unless the train comes from the other branch.
    branch: Option<SegmentId>,
}

struct Network<'a> {
    track: &'a TrackFile,
    lengths: HashMap<SegmentId, f64>,
}

impl<'a> Network<'a> {
    fn new(track: &'a TrackFile) -> Self {
        Self {
            track,
            lengths: track
                .segments
                .iter()
                .map(|segment| (segment.id, segment.length()))
                .collect(),
        }
    }

    /// Where a train goes from a segment end when no switch makes it diverge, and the diverging
    /// track there.
    fn beyond(&self, end: SegmentEnd) -> (Option<SegmentEnd>, Option<SegmentId>) {
        self.track
            .nodes
            .iter()
            .find_map(|node| match node.kind {
                NodeKind::Joint(first, second) if first == end => Some((Some(second), None)),
                NodeKind::Joint(first, second) if second == end => Some((Some(first), None)),
                NodeKind::Switch {
                    stem,
                    through,
                    diverging,
                } => {
                    let branch = Some(end_segment(diverging));
                    if end == stem {
                        Some((Some(through), branch))
                    } else if end == through {
                        Some((Some(stem), None))
                    } else {
                        (end == diverging).then_some((Some(stem), branch))
                    }
                }
                _ => None,
            })
            .unwrap_or((None, None))
    }

    fn straight_on(&self, place: Place) -> Vec<Stretch> {
        let mut way = Vec::new();
        let mut seen = HashSet::new();
        let Place {
            mut segment,
            distance: mut from,
            mut direction,
        } = place;
        while seen.insert((segment, direction)) {
            let (to, end) = match direction {
                TravelDirection::Forward => (self.lengths[&segment], SegmentEnd::End(segment)),
                TravelDirection::Backward => (0.0, SegmentEnd::Start(segment)),
            };
            let (next, branch) = self.beyond(end);
            way.push(Stretch {
                segment,
                direction,
                from,
                to,
                branch,
            });
            (segment, from, direction) = match next {
                Some(SegmentEnd::Start(next)) => (next, 0.0, TravelDirection::Forward),
                Some(SegmentEnd::End(next)) => {
                    (next, self.lengths[&next], TravelDirection::Backward)
                }
                None => break,
            };
        }
        way
    }

    /// Lowest limit of a segment, or at a place of it.
    fn limit(&self, segment: SegmentId, distance: Option<f64>) -> f64 {
        self.track
            .speed_limits
            .iter()
            .filter(|limit| {
                limit.segment == segment
                    && distance.is_none_or(|distance| {
                        (limit.start_distance..=limit.end_distance).contains(&distance)
                    })
            })
            .map(|limit| limit.kilometres_per_hour)
            .fold(f64::INFINITY, f64::min)
    }

    /// What a signal can ask before a diverging branch met before the next main signal, or before
    /// the following one. Routes over several branches are not looked at.
    fn reduced_speed(&self, place: Place, main_signals: &[Place]) -> Option<u32> {
        let slowest_branch = |place: Place| {
            let way = self.straight_on(place);
            let next = first_ahead(&way, main_signals.iter());
            let count = next.map_or(way.len(), |(step, _)| step);
            let slowest = way[..count]
                .iter()
                .filter_map(|stretch| stretch.branch)
                .map(|branch| self.limit(branch, None))
                .fold(f64::INFINITY, f64::min);
            (slowest, next.map(|(_, index)| main_signals[index]))
        };
        let (own, next) = slowest_branch(place);
        let slowest = own.min(next.map_or(f64::INFINITY, |next| slowest_branch(next).0));
        let (slow, less_slow) = REDUCED_SPEEDS;
        let is_shown = slowest <= f64::from(less_slow)
            && slowest < self.limit(place.segment, Some(place.distance));
        is_shown.then_some(if slowest < f64::from(less_slow) {
            slow
        } else {
            less_slow
        })
    }

    /// Speed of the next zone: the lowest limit of the track in it.
    fn announced_speed(&self, place: Place, zone_marks: &[(Place, bool)]) -> anyhow::Result<u32> {
        let ahead = |way: &[Stretch]| first_ahead(way, zone_marks.iter().map(|(mark, _)| mark));
        let (zone, _) = ahead(&self.straight_on(place))
            .map(|(_, index)| zone_marks[index])
            .filter(|(_, is_start)| *is_start)
            .context("it announces no zone of this track")?;

        let way = self.straight_on(zone);
        let end = ahead(&way);
        let mut length = 0.0;
        let mut limits = Vec::new();
        for (step, stretch) in way.iter().enumerate() {
            let zone_end = end
                .filter(|(end_step, _)| *end_step == step)
                .map(|(_, index)| zone_marks[index].0.distance);
            let to = zone_end.unwrap_or(stretch.to);
            let (low, high) = (stretch.from.min(to), stretch.from.max(to));
            for limit in &self.track.speed_limits {
                let start = limit.start_distance.max(low);
                let end = limit.end_distance.min(high);
                if limit.segment == stretch.segment && start < end {
                    let entered = match stretch.direction {
                        TravelDirection::Forward => start - low,
                        TravelDirection::Backward => high - end,
                    };
                    limits.push((length + entered, limit.kilometres_per_hour));
                }
            }
            length += high - low;
            if zone_end.is_some() {
                break;
            }
        }
        let speed = limits
            .iter()
            .filter(|(entered, _)| *entered < (length - ZONE_END_MARGIN).max(1.0))
            .map(|(_, speed)| *speed)
            .fold(f64::INFINITY, f64::min);
        let line_speed = self
            .track
            .speed_limits
            .iter()
            .map(|limit| limit.kilometres_per_hour)
            .fold(0.0, f64::max);
        ensure!(
            speed < line_speed,
            "its speed is unknown: the track has no lower limit in the zone"
        );
        Ok(speed.round() as u32)
    }
}

/// The nearest of the places met on a way, after its start: index of the stretch and of the place.
fn first_ahead<'p>(
    way: &[Stretch],
    places: impl Iterator<Item = &'p Place> + Clone,
) -> Option<(usize, usize)> {
    way.iter().enumerate().find_map(|(step, stretch)| {
        places
            .clone()
            .enumerate()
            .filter(|(_, place)| {
                place.segment == stretch.segment && place.direction == stretch.direction
            })
            .map(|(index, place)| {
                let travelled = match stretch.direction {
                    TravelDirection::Forward => place.distance - stretch.from,
                    TravelDirection::Backward => stretch.from - place.distance,
                };
                (index, travelled)
            })
            .filter(|(_, travelled)| *travelled > 0.0 || (step > 0 && *travelled == 0.0))
            .min_by(|first, second| first.1.total_cmp(&second.1))
            .map(|(index, _)| (step, index))
    })
}

#[cfg(test)]
mod tests {
    use glam::dvec2;
    use railer_sim::format::parse;

    use super::*;
    use crate::features::{LineShape, Track};

    /// Two tracks to the east, 3.6 m apart. The first one is cut at 1500 m by a switch.
    const TRACK: &str = r#"(
        version: 1,
        segments: [
            (id: 1, start: (east: 0, north: 0, height: 0, heading_degrees: 90),
             layout: [Straight(length: 1500)], profile: [Gradient(length: 1500, per_mille: 0)]),
            (id: 2, start: (east: 0, north: -3.6, height: 0, heading_degrees: 90),
             layout: [Straight(length: 2000)], profile: [Gradient(length: 2000, per_mille: 0)]),
            (id: 3, start: (east: 1500, north: 0, height: 0, heading_degrees: 90),
             layout: [Straight(length: 500)], profile: [Gradient(length: 500, per_mille: 0)]),
            (id: 4, start: (east: 1500, north: 0, height: 0, heading_degrees: 90),
             layout: [Arc(length: 100, radius: -500)],
             profile: [Gradient(length: 100, per_mille: 0)]),
        ],
        nodes: [
            (id: 1, kind: TrackEnd(Start(1))),
            (id: 2, kind: Switch(stem: End(1), through: Start(3), diverging: Start(4))),
            (id: 3, kind: TrackEnd(End(3))),
            (id: 4, kind: TrackEnd(End(4))),
            (id: 5, kind: TrackEnd(Start(2))),
            (id: 6, kind: TrackEnd(End(2))),
        ],
        speed_limits: [
            (segment: 1, start_distance: 0, end_distance: 1000, kilometres_per_hour: 160),
            (segment: 1, start_distance: 1000, end_distance: 1500, kilometres_per_hour: 90),
            (segment: 2, start_distance: 0, end_distance: 2000, kilometres_per_hour: 160),
            (segment: 3, start_distance: 0, end_distance: 500, kilometres_per_hour: 90),
            (segment: 4, start_distance: 0, end_distance: 100, kilometres_per_hour: 40),
        ],
    )"#;

    fn source_track(name: &str, north: f64) -> Track {
        Track {
            identifier: name.to_owned(),
            shape: vec![dvec2(0.0, north), dvec2(2000.0, north)],
            name: None,
            line: Some("1".to_owned()),
            track: Some(name.to_owned()),
            service: None,
            gauges_millimetres: Vec::new(),
            electrification: None,
            voltages: Vec::new(),
            frequency: None,
            maximum_speed_kilometres_per_hour: None,
            structure: None,
            layer: 0,
        }
    }

    fn record(category: &str, track: &str, is_increasing: bool, metres: f64) -> RailwayPoint {
        RailwayPoint {
            identifier: String::new(),
            kind: RailwayPointKind::Signal,
            position: None,
            name: Some("C 1".to_owned()),
            category: Some(category.to_owned()),
            line: Some("1".to_owned()),
            line_part: None,
            track: Some(track.to_owned()),
            kilometre_point: Some(metres),
            direction: Some(if is_increasing {
                RunningDirection::IncreasingKilometrePoints
            } else {
                RunningDirection::DecreasingKilometrePoints
            }),
            side: Some(Side::Left),
        }
    }

    #[test]
    fn records_become_signals_and_signs_of_their_track() {
        let track: TrackFile = parse(TRACK).unwrap();
        let features = ImportedFeatures {
            tracks: vec![source_track("1", 0.0), source_track("2", -3.6)],
            points: vec![
                record("S", "V1", true, 500.0),
                record("CARRE", "V1", true, 1400.0),
                record("S", "V2", false, 500.0),
                record("TIV D FIXE", "V1", true, 600.0),
                record("Z", "V1", true, 900.0),
                // There is no room on its left, between the tracks.
                record("CHEVRON", "V1", false, 1700.0),
                record("TIV D FIXE", "V2", false, 1000.0),
                record("DIVERS", "V1", true, 700.0),
                record("S", "V3", true, 700.0),
            ],
            line_shapes: vec![LineShape {
                identifier: String::new(),
                line: "1".to_owned(),
                line_part: None,
                name: None,
                start_kilometre_point: 0.0,
                end_kilometre_point: 2000.0,
                shape: vec![DVec2::ZERO, dvec2(2000.0, 0.0)],
            }],
            ..ImportedFeatures::default()
        };
        let import = add_signals(&track, &features).unwrap();
        assert_eq!(import.left_out.len(), 3, "{:?}", import.left_out);

        use SignalMount::{Left, Right};
        use TravelDirection::{Backward, Forward};
        let signals: Vec<_> = import
            .track
            .signals
            .iter()
            .map(|signal| {
                (
                    signal.kind,
                    signal.segment.0,
                    signal.distance,
                    signal.direction,
                    signal.shows_reduced_speed,
                )
            })
            .collect();
        assert_eq!(
            signals,
            [
                (SignalKind::Block, 1, 500.0, Forward, Some(30)),
                (SignalKind::ProtectedStop, 1, 1400.0, Forward, Some(30)),
                (SignalKind::Block, 2, 500.0, Backward, None),
            ]
        );
        assert_eq!(import.track.signals[0].name, "C1");
        let signs: Vec<_> = import
            .track
            .signs
            .iter()
            .map(|sign| (sign.kind.clone(), sign.segment.0, sign.distance, sign.mount))
            .collect();
        assert_eq!(
            signs,
            [
                (SignKind::SpeedAnnounced(90), 1, 600.0, Left),
                (SignKind::ZoneStarts, 1, 900.0, Left),
                (SignKind::Plate("CHEVRON".to_owned()), 3, 200.0, Right),
            ]
        );

        let again = add_signals(&import.track, &features).unwrap();
        assert_eq!((again.signal_count, again.sign_count), (0, 0));
        assert_eq!(again.known_count, 6);

        // Between it and the switch stand two signals of the first import.
        let first_signal = ImportedFeatures {
            points: vec![record("S", "V1", true, 100.0)],
            ..features.clone()
        };
        let later = add_signals(&import.track, &first_signal).unwrap();
        assert_eq!(later.track.signals[3].shows_reduced_speed, None);
    }
}
