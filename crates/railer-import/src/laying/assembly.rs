//! Turns laid chains into a track file and its report.

use std::collections::{BTreeMap, HashSet};

use glam::DVec2;
use railer_sim::format::ContentFile;
use railer_sim::format::track::{
    CantPoint, LayoutElement, Node, NodeId, NodeKind, Platform, ProfileElement, Segment,
    SegmentEnd, SegmentId, Sign, Signal, SpeedLimit, StartPose, StructureKind, StructureSection,
    TrackFile,
};

use super::alignment::{Alignment, Pose};
use super::cant::{cant_at, plan_cant, slice};
use super::horizontal::{Attachment, LaidChain};
use super::profile::Profile;
use super::vertical::ground_height;
use super::{
    CurveComparison, ElementDeviation, GroundGap, LaidSegment, Laying, LayingReport, LayingSources,
    LayingWarning,
};
use crate::features::{Track, TrackStructure};

/// Platforms are within this distance of the point of their station.
const STATION_REACH: f64 = 300.0;
const SHORTEST_RANGE: f64 = 1.0;
/// Rails this far from the ground are on a bridge or in a tunnel.
const GROUND_GAP: f64 = 1.5;
const GROUND_GAP_STEP: f64 = 2.0;
/// Segments and nodes that moved less than this keep their identifiers.
const LARGEST_MOVE: f64 = 25.0;

/// A stretch of a chain with something constant.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stretch<Value> {
    pub start: f64,
    pub end: f64,
    pub value: Value,
}

/// Part of a chain between two switches.
#[derive(Clone, Copy, Debug)]
struct Part {
    chain: usize,
    start: f64,
    end: f64,
}

pub(super) struct Assembly<'a> {
    pub laid: &'a [LaidChain],
    pub profiles: &'a [Profile],
    pub structures: &'a [Vec<Stretch<StructureKind>>],
    pub stations: &'a [DVec2],
    pub sources: &'a LayingSources<'a>,
    pub rail_height_above_ground: f64,
    pub previous: Option<&'a TrackFile>,
}

/// Values are written with a micrometre or better. Adding 0 turns -0 into 0.
pub(super) fn rounded(value: f64) -> f64 {
    (value * 1e6).round() / 1e6 + 0.0
}

/// Consecutive edges of a chain with the same value.
fn stretches<Value: Copy + PartialEq>(
    chain: &LaidChain,
    value_of: impl Fn(usize) -> Option<Value>,
) -> Vec<Stretch<Value>> {
    let mut stretches: Vec<Stretch<Value>> = Vec::new();
    for (edge, ends) in chain.distances.windows(2).enumerate() {
        let Some(value) = value_of(edge) else {
            continue;
        };
        match stretches.last_mut() {
            Some(last) if last.value == value && last.end == ends[0] => last.end = ends[1],
            _ => stretches.push(Stretch {
                start: ends[0],
                end: ends[1],
                value,
            }),
        }
    }
    stretches
}

/// Bridges and tunnels of the sources.
pub(super) fn known_structures(chain: &LaidChain, tracks: &[Track]) -> Vec<Stretch<StructureKind>> {
    stretches(chain, |edge| {
        match tracks[chain.chain.tracks[edge]].structure? {
            TrackStructure::Ground => None,
            TrackStructure::Bridge => Some(StructureKind::Bridge),
            TrackStructure::Tunnel => Some(StructureKind::Tunnel),
        }
    })
}

/// A segment with rounded values.
pub(super) fn segment(
    id: SegmentId,
    start: Pose,
    start_height: f64,
    layout: Vec<LayoutElement>,
    profile: Vec<ProfileElement>,
    cant: Vec<CantPoint>,
) -> Segment {
    let layout = layout
        .into_iter()
        .map(|element| match element {
            LayoutElement::Straight { length } => LayoutElement::Straight {
                length: rounded(length),
            },
            LayoutElement::Arc { length, radius } => LayoutElement::Arc {
                length: rounded(length),
                radius: rounded(radius),
            },
            LayoutElement::Clothoid {
                length,
                start_radius,
                end_radius,
            } => LayoutElement::Clothoid {
                length: rounded(length),
                start_radius: start_radius.map(rounded),
                end_radius: end_radius.map(rounded),
            },
        })
        .filter(|element| element.length() > 0.0)
        .collect();
    let profile = profile
        .into_iter()
        .map(|element| match element {
            ProfileElement::Gradient { length, per_mille } => ProfileElement::Gradient {
                length: rounded(length),
                per_mille: rounded(per_mille),
            },
            ProfileElement::Rounding {
                length,
                start_per_mille,
                end_per_mille,
            } => ProfileElement::Rounding {
                length: rounded(length),
                start_per_mille: rounded(start_per_mille),
                end_per_mille: rounded(end_per_mille),
            },
        })
        .filter(|element| element.length() > 0.0)
        .collect();
    let mut segment = Segment {
        id,
        start: StartPose {
            east: rounded(start.position.x),
            north: rounded(start.position.y),
            height: rounded(start_height),
            // A kilometre further, 1e-9 degree is far below a micrometre.
            heading_degrees: (start.heading.to_degrees().rem_euclid(360.0) * 1e9).round() / 1e9,
        },
        layout,
        profile,
        cant: Vec::new(),
    };
    let length = segment.length();
    segment.cant = cant
        .into_iter()
        .map(|point| CantPoint {
            distance: rounded(point.distance.min(length)),
            millimetres: rounded(point.millimetres),
        })
        .collect();
    segment
}

/// Gives each new item the identifier of the nearest old one, or a new identifier. An item is
/// described by some of its points.
fn matched_ids(items: &[Vec<DVec2>], old_items: &[(u32, Vec<DVec2>)]) -> Vec<u32> {
    let mut pairs: Vec<(f64, usize, u32)> = Vec::new();
    for (index, points) in items.iter().enumerate() {
        for (id, old_points) in old_items {
            let distance = points
                .iter()
                .zip(old_points)
                .map(|(point, old_point)| point.distance(*old_point))
                .fold(0.0, f64::max);
            if distance < LARGEST_MOVE {
                pairs.push((distance, index, *id));
            }
        }
    }
    pairs.sort_by(|first, second| {
        first
            .0
            .total_cmp(&second.0)
            .then((first.1, first.2).cmp(&(second.1, second.2)))
    });
    let mut ids: Vec<Option<u32>> = vec![None; items.len()];
    let mut used = HashSet::new();
    for (_, index, id) in pairs {
        if ids[index].is_none() && used.insert(id) {
            ids[index] = Some(id);
        }
    }
    let mut last_id = old_items.iter().map(|(id, _)| *id).max().unwrap_or(0);
    ids.into_iter()
        .map(|id| {
            id.unwrap_or_else(|| {
                last_id += 1;
                last_id
            })
        })
        .collect()
}

impl Assembly<'_> {
    pub fn build(&self, mut warnings: Vec<LayingWarning>) -> Laying {
        let parts = self.parts();
        let ids = self.segment_ids(&parts);
        let cants = self.cants(&mut warnings);

        let mut segments = Vec::new();
        let mut speed_limits = Vec::new();
        let mut structures = Vec::new();
        let mut report = LayingReport::default();
        for (part, &id) in parts.iter().zip(&ids) {
            let chain = &self.laid[part.chain];
            let (start_height, profile) = self.profiles[part.chain].slice(part.start, part.end);
            let segment = segment(
                id,
                chain.curve.pose_at(part.start),
                start_height,
                chain.curve.elements(part.start, part.end),
                profile,
                slice(&cants[part.chain], part.start, part.end),
            );
            let length = segment.length();
            speed_limits.extend(on_part(&self.speeds(chain), part, length).map(|stretch| {
                SpeedLimit {
                    segment: id,
                    start_distance: stretch.start,
                    end_distance: stretch.end,
                    kilometres_per_hour: stretch.value,
                }
            }));
            structures.extend(
                on_part(&self.structures[part.chain], part, length).map(|stretch| {
                    StructureSection {
                        segment: id,
                        start_distance: stretch.start,
                        end_distance: stretch.end,
                        kind: stretch.value,
                    }
                }),
            );
            report.segments.push(self.laid_segment(part, &segment));
            report.ground_gaps.extend(self.ground_gaps(part, id));
            segments.push(segment);
        }
        report.official_curves = self.compared_curves();

        let nodes = self.nodes(&parts, &ids);
        let platforms = self.kept_platforms(&segments, &mut warnings);
        let (signals, signs) = self.kept_signals(&segments, &mut warnings);
        report.warnings = warnings;
        Laying {
            track: TrackFile {
                version: TrackFile::VERSION,
                segments,
                nodes,
                speed_limits,
                platforms,
                structures,
                signals,
                signs,
            },
            report,
        }
    }

    /// Switches on a chain, in order.
    fn switches(&self, host: usize) -> Vec<(usize, usize, Attachment)> {
        let mut switches: Vec<(usize, usize, Attachment)> = self
            .laid
            .iter()
            .enumerate()
            .flat_map(|(chain, laid)| {
                laid.attachments
                    .iter()
                    .enumerate()
                    .filter_map(move |(end, attachment)| Some((chain, end, (*attachment)?)))
            })
            .filter(|(.., attachment)| attachment.host == host)
            .collect();
        switches.sort_by(|first, second| first.2.distance.total_cmp(&second.2.distance));
        switches
    }

    /// Ordered by chain, then along it.
    fn parts(&self) -> Vec<Part> {
        let mut parts = Vec::new();
        for (chain, laid) in self.laid.iter().enumerate() {
            let mut start = 0.0;
            let ends = self
                .switches(chain)
                .into_iter()
                .map(|(.., attachment)| attachment.distance)
                .chain([laid.curve.length]);
            for end in ends {
                parts.push(Part { chain, start, end });
                start = end;
            }
        }
        parts
    }

    fn segment_ids(&self, parts: &[Part]) -> Vec<SegmentId> {
        let points: Vec<Vec<DVec2>> = parts
            .iter()
            .map(|part| {
                let curve = &self.laid[part.chain].curve;
                [part.start, (part.start + part.end) / 2.0, part.end]
                    .map(|distance| curve.pose_at(distance).position)
                    .to_vec()
            })
            .collect();
        let old_points: Vec<(u32, Vec<DVec2>)> = self
            .previous
            .iter()
            .flat_map(|track| &track.segments)
            .map(|segment| {
                let curve = Alignment::from_segment(segment).curve();
                let points = [0.0, curve.length / 2.0, curve.length]
                    .map(|distance| curve.pose_at(distance).position);
                (segment.id.0, points.to_vec())
            })
            .collect();
        matched_ids(&points, &old_points)
            .into_iter()
            .map(SegmentId)
            .collect()
    }

    fn nodes(&self, parts: &[Part], ids: &[SegmentId]) -> Vec<Node> {
        // First and last segment of a chain, then the ones around each of its switches.
        let chain_ids = |chain: usize| -> Vec<SegmentId> {
            parts
                .iter()
                .zip(ids)
                .filter(|(part, _)| part.chain == chain)
                .map(|(_, &id)| id)
                .collect()
        };
        let mut nodes = Vec::new();
        for (chain, laid) in self.laid.iter().enumerate() {
            let segments = chain_ids(chain);
            let last = segments.len() - 1;
            if laid.attachments[0].is_none() {
                nodes.push((
                    laid.curve.pose_at(0.0).position,
                    NodeKind::TrackEnd(SegmentEnd::Start(segments[0])),
                ));
            }
            for (index, (branch, end, attachment)) in self.switches(chain).into_iter().enumerate() {
                let before = SegmentEnd::End(segments[index]);
                let after = SegmentEnd::Start(segments[index + 1]);
                let branch_ids = chain_ids(branch);
                let diverging = if end == 0 {
                    SegmentEnd::Start(branch_ids[0])
                } else {
                    SegmentEnd::End(branch_ids[branch_ids.len() - 1])
                };
                let (stem, through) = if attachment.is_forward {
                    (before, after)
                } else {
                    (after, before)
                };
                nodes.push((
                    laid.curve.pose_at(attachment.distance).position,
                    NodeKind::Switch {
                        stem,
                        through,
                        diverging,
                    },
                ));
            }
            if laid.attachments[1].is_none() {
                nodes.push((
                    laid.curve.end.position,
                    NodeKind::TrackEnd(SegmentEnd::End(segments[last])),
                ));
            }
        }

        let old_points: Vec<(u32, Vec<DVec2>)> = self
            .previous
            .iter()
            .flat_map(|track| {
                let ends: BTreeMap<SegmentId, [DVec2; 2]> = track
                    .segments
                    .iter()
                    .map(|segment| {
                        let alignment = Alignment::from_segment(segment);
                        (
                            segment.id,
                            [alignment.start.position, alignment.curve().end.position],
                        )
                    })
                    .collect();
                track
                    .nodes
                    .iter()
                    .filter_map(|node| {
                        let position = match node.kind.segment_ends()[0] {
                            SegmentEnd::Start(id) => ends.get(&id)?[0],
                            SegmentEnd::End(id) => ends.get(&id)?[1],
                        };
                        Some((node.id.0, vec![position]))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        let positions: Vec<Vec<DVec2>> =
            nodes.iter().map(|(position, _)| vec![*position]).collect();
        matched_ids(&positions, &old_points)
            .into_iter()
            .zip(nodes)
            .map(|(id, (_, kind))| Node {
                id: NodeId(id),
                kind,
            })
            .collect()
    }

    fn cants(&self, warnings: &mut Vec<LayingWarning>) -> Vec<Vec<CantPoint>> {
        let mut cants: Vec<Vec<CantPoint>> = Vec::new();
        for (index, chain) in self.laid.iter().enumerate() {
            let switches: Vec<f64> = self
                .switches(index)
                .iter()
                .map(|(.., attachment)| attachment.distance)
                .collect();
            let stations: Vec<f64> = self
                .stations
                .iter()
                .filter_map(|&station| {
                    let distance = chain.curve.nearest(station);
                    let gap = chain.curve.pose_at(distance).position.distance(station);
                    (gap < STATION_REACH).then_some(distance)
                })
                .collect();
            let is_level = |start: f64, end: f64| {
                switches
                    .iter()
                    .any(|distance| (start..=end).contains(distance))
                    || stations.iter().any(|distance| {
                        distance + STATION_REACH > start && distance - STATION_REACH < end
                    })
            };
            // Hosts come first in the list. Seen the other way round, a cant changes sign.
            let ends = [(0, 1.0), (1, -1.0)].map(|(end, sign): (usize, f64)| {
                chain.attachments[end].map(|attachment| {
                    let host_cant = cant_at(&cants[attachment.host], attachment.distance);
                    sign * if attachment.is_forward {
                        host_cant
                    } else {
                        -host_cant
                    }
                })
            });
            cants.push(plan_cant(chain, is_level, ends, warnings));
        }
        cants
    }

    /// Nothing for tracks whose speed is only a guess.
    fn speeds(&self, chain: &LaidChain) -> Vec<Stretch<f64>> {
        let is_known = chain.attachments.iter().any(Option::is_some)
            || chain.identity.service.is_none()
            || chain.chain.tracks.iter().any(|&track| {
                self.sources.tracks[track]
                    .maximum_speed_kilometres_per_hour
                    .is_some()
            });
        if is_known {
            stretches(chain, |edge| Some(chain.speeds[edge]))
        } else {
            Vec::new()
        }
    }

    fn laid_segment(&self, part: &Part, segment: &Segment) -> LaidSegment {
        let chain = &self.laid[part.chain];
        let points: Vec<(f64, f64)> = chain
            .source
            .points
            .iter()
            .zip(&chain.distances)
            .filter(|(_, distance)| (part.start..=part.end).contains(*distance))
            .map(|(point, &distance)| {
                let gap = chain.curve.pose_at(distance).position.distance(*point);
                (distance - part.start, gap)
            })
            .collect();
        let mut start_distance = 0.0;
        let deviations = segment
            .layout
            .iter()
            .map(|element| {
                let start = start_distance;
                start_distance += element.length();
                let gaps: Vec<f64> = points
                    .iter()
                    .filter(|(distance, _)| (start..=start_distance).contains(distance))
                    .map(|(_, gap)| *gap)
                    .collect();
                ElementDeviation {
                    start_distance: start,
                    end_distance: start_distance,
                    maximum: gaps.iter().copied().fold(0.0, f64::max),
                    mean: gaps.iter().sum::<f64>() / gaps.len().max(1) as f64,
                    point_count: gaps.len(),
                }
            })
            .collect();
        let mut sources: Vec<String> = Vec::new();
        for (edge, ends) in chain.distances.windows(2).enumerate() {
            let identifier = &self.sources.tracks[chain.chain.tracks[edge]].identifier;
            if ends[1] > part.start && ends[0] < part.end && !sources.contains(identifier) {
                sources.push(identifier.clone());
            }
        }
        LaidSegment {
            segment: segment.id,
            line: chain.identity.line.clone(),
            track: chain.identity.track.clone(),
            service: chain.identity.service.clone(),
            sources,
            deviations,
        }
    }

    fn compared_curves(&self) -> Vec<CurveComparison> {
        self.laid
            .iter()
            .flat_map(|chain| {
                chain
                    .official_curves
                    .iter()
                    .filter(|section| section.value != 0.0)
                    .map(|section| {
                        let middle = chain.source.at((section.start + section.end) / 2.0);
                        let distance = chain.curve.nearest(middle);
                        let curvature = chain.curve.curvature_at(distance);
                        CurveComparison {
                            position: middle,
                            official_radius: section.value.recip(),
                            laid_radius: (curvature != 0.0).then(|| curvature.recip()),
                        }
                    })
            })
            .collect()
    }

    fn ground_gaps(&self, part: &Part, segment: SegmentId) -> Vec<GroundGap> {
        let curve = &self.laid[part.chain].curve;
        let profile = &self.profiles[part.chain];
        let known = &self.structures[part.chain];
        let mut gaps: Vec<GroundGap> = Vec::new();
        let count = ((part.end - part.start) / GROUND_GAP_STEP).floor() as usize;
        let mut is_open = false;
        for index in 0..=count {
            let distance = part.start + index as f64 * GROUND_GAP_STEP;
            let position = curve.pose_at(distance).position;
            let height = ground_height(self.sources.ground, position)
                .map(|ground| profile.at(distance).height - ground - self.rail_height_above_ground);
            let Some(height) = height.filter(|height| height.abs() > GROUND_GAP) else {
                is_open = false;
                continue;
            };
            let along = distance - part.start;
            match gaps.last_mut() {
                Some(gap) if is_open && (gap.height > 0.0) == (height > 0.0) => {
                    gap.end_distance = along;
                    if height.abs() > gap.height.abs() {
                        gap.height = height;
                        gap.position = position;
                    }
                }
                _ => gaps.push(GroundGap {
                    segment,
                    start_distance: along,
                    end_distance: along,
                    position,
                    height,
                    known_structure: known
                        .iter()
                        .find(|stretch| {
                            distance > stretch.start - 10.0 && distance < stretch.end + 10.0
                        })
                        .map(|stretch| stretch.value),
                }),
            }
            is_open = true;
        }
        gaps
    }

    fn kept_platforms(
        &self,
        segments: &[Segment],
        warnings: &mut Vec<LayingWarning>,
    ) -> Vec<Platform> {
        let mut kept = Vec::new();
        for platform in self.previous.iter().flat_map(|track| &track.platforms) {
            let segment = segments
                .iter()
                .find(|segment| segment.id == platform.segment);
            let end_distance = segment.map_or(0.0, |segment| {
                platform.end_distance.min(rounded(segment.length()))
            });
            if end_distance > platform.start_distance {
                kept.push(Platform {
                    end_distance,
                    ..platform.clone()
                });
            } else {
                warnings.push(LayingWarning {
                    position: self.laid[0].source.points[0],
                    message: format!(
                        "platform {} of {}: its track is not there any more, place it again",
                        platform.track, platform.station
                    ),
                });
            }
        }
        kept
    }

    fn kept_signals(
        &self,
        segments: &[Segment],
        warnings: &mut Vec<LayingWarning>,
    ) -> (Vec<Signal>, Vec<Sign>) {
        let Some(previous) = self.previous else {
            return (Vec::new(), Vec::new());
        };
        let mut is_kept = |id: SegmentId, distance: f64, name: String| {
            let is_there = segments
                .iter()
                .any(|segment| segment.id == id && distance <= segment.length());
            if !is_there {
                warnings.push(LayingWarning {
                    position: self.laid[0].source.points[0],
                    message: format!("{name}: its track is not there any more, place it again"),
                });
            }
            is_there
        };
        let mut signals = previous.signals.clone();
        signals.retain(|signal| {
            let name = format!("signal {} {}", signal.id.0, signal.name);
            is_kept(signal.segment, signal.distance, name)
        });
        let mut signs = previous.signs.clone();
        signs.retain(|sign| {
            let name = format!("sign {} {:?}", sign.id.0, sign.kind);
            is_kept(sign.segment, sign.distance, name)
        });
        (signals, signs)
    }
}

/// The stretches of a chain that touch a part, with distances along that part.
fn on_part<Value: Copy>(
    stretches: &[Stretch<Value>],
    part: &Part,
    length: f64,
) -> impl Iterator<Item = Stretch<Value>> {
    stretches
        .iter()
        .map(move |stretch| Stretch {
            start: rounded((stretch.start - part.start).max(0.0)),
            end: rounded((stretch.end - part.start).min(length)),
            ..*stretch
        })
        .filter(|stretch| stretch.end - stretch.start >= SHORTEST_RANGE)
}
