//! Finds where a structure is missing, and gives it the place, the angles and the sizes of the road and
//! of the tracks that meet there.
//!
//! Nothing is proposed near a model placed by hand. What is proposed is only a start: the types are
//! guessed from the sizes, and the author can change or delete each one.

use std::collections::HashMap;

use glam::{DVec2, DVec3, IVec2};
use railer_sim::format::scenery::{ObjectHeight, PlacedObject, SceneryFile, SceneryId};
use railer_sim::format::structure::{
    Bridge, BridgeStyle, Carried, CrossedTrack, GENERATED_FOLDER, LevelCrossing, Masonry, Paint,
    Pier, PierKind, Railing, Structure, WingWalls,
};
use railer_sim::format::track::{SegmentId, StructureKind, StructureSection, TrackFile};
use railer_sim::track::{SegmentGeometry, Track};

use crate::terrain::{GroundSurface, Road};

/// Metres of track taken as straight.
const PIECE_LENGTH: f64 = 5.0;
/// From a model placed by hand to a proposal.
const LANDMARK_REACH: f64 = 45.0;
/// Parts of the names of the models that already do the work of a generated one.
const LANDMARKS: [&str; 10] = [
    "bridge", "viaduct", "crossing", "flyover", "trench", "tunnel", "portal", "cut", "covered",
    "slab",
];
/// From the outer track to the edge of a deck.
const DECK_MARGIN: f64 = 3.6;
/// Between a road below and each abutment.
const ROAD_CLEARANCE: f64 = 1.0;
/// Of a deck over the line: from the rails to its underside.
const WIRE_CLEARANCE: f64 = 5.9;
const NARROWEST_ROAD: f64 = 2.5;
const STEEPEST_SKEW: f64 = 65.0;
/// How deep the supports go into the ground.
const FOUNDATION: f64 = 1.0;

/// What the structures are fitted to.
pub struct Surroundings<'a> {
    pub file: &'a TrackFile,
    pub track: &'a Track,
    pub scenery: &'a SceneryFile,
    pub roads: &'a [Road],
    /// Of the natural ground, at x and z in the world.
    pub ground: &'a dyn Fn(DVec2) -> Option<f64>,
}

/// Where a road and a track meet, seen from above.
struct Meeting {
    segment: SegmentId,
    distance: f64,
    position: DVec3,
    /// Unit vectors, level.
    track_direction: DVec3,
    road_direction: DVec3,
    road_width: f64,
}

/// The place and the heading of an object, to express the rest in its axes.
struct Axes {
    origin: DVec3,
    forward: DVec3,
}

impl Axes {
    /// `[left, up, forward]`.
    fn local(&self, position: DVec3) -> DVec3 {
        let offset = position - self.origin;
        DVec3::new(
            offset.dot(DVec3::Y.cross(self.forward)),
            offset.y,
            offset.dot(self.forward),
        )
    }

    fn object(&self, id: u32, structure: Structure) -> PlacedObject {
        PlacedObject {
            id: SceneryId(id),
            model: format!("{GENERATED_FOLDER}{id}{}", structure.model_ending()),
            position: [self.origin.x, -self.origin.z].map(rounded),
            height: ObjectHeight::Absolute {
                metres: rounded(self.origin.y),
            },
            heading_degrees: rounded(
                self.forward
                    .x
                    .atan2(-self.forward.z)
                    .to_degrees()
                    .rem_euclid(360.0),
            ),
            is_always_shown: false,
            structure: Some(structure.into()),
        }
    }
}

/// To the millimetre: people read the file too.
fn rounded(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// How far the direction of a line slides forward for each metre to the left, as an angle.
fn skew_of(direction: DVec3, axes: &Axes) -> f64 {
    let local = axes.local(axes.origin + direction);
    let angle = (local.z / local.x).atan().to_degrees();
    rounded(angle.clamp(-STEEPEST_SKEW, STEEPEST_SKEW))
}

fn plan(position: DVec3) -> DVec2 {
    DVec2::new(position.x, position.z)
}

/// Shares of both lines where they cross, seen from above.
fn crossing_shares(first: [DVec2; 2], second: [DVec2; 2]) -> Option<[f64; 2]> {
    let (along, across) = (first[1] - first[0], second[1] - second[0]);
    let area = along.perp_dot(across);
    if area.abs() < 1e-9 {
        return None;
    }
    let between = second[0] - first[0];
    let shares = [
        between.perp_dot(across) / area,
        between.perp_dot(along) / area,
    ];
    shares
        .iter()
        .all(|share| (0.0..1.0).contains(share))
        .then_some(shares)
}

/// Straight pieces of all tracks, by the square of the ground where they start.
struct TrackPieces(HashMap<IVec2, Vec<TrackPiece>>);

struct TrackPiece {
    segment: SegmentId,
    start_distance: f64,
    length: f64,
    ends: [DVec3; 2],
}

impl TrackPieces {
    const SQUARE: f64 = 50.0;

    fn new(track: &Track) -> Self {
        let mut squares: HashMap<IVec2, Vec<TrackPiece>> = HashMap::new();
        for (id, segment) in track.segments() {
            let count = (segment.length() / PIECE_LENGTH).ceil().max(1.0) as usize;
            let length = segment.length() / count as f64;
            for index in 0..count {
                let start_distance = length * index as f64;
                let ends = [start_distance, start_distance + length]
                    .map(|distance| segment.pose_at(distance).position);
                let piece = TrackPiece {
                    segment: id,
                    start_distance,
                    length,
                    ends,
                };
                let square = Self::square(plan(ends[0]));
                squares.entry(square).or_default().push(piece);
            }
        }
        Self(squares)
    }

    fn square(place: DVec2) -> IVec2 {
        (place / Self::SQUARE).floor().as_ivec2()
    }

    /// Where a road crosses the tracks.
    fn meetings(&self, road: &Road) -> Vec<Meeting> {
        let mut meetings = Vec::new();
        for pair in road.shape.windows(2) {
            let line = [pair[0], pair[1]];
            let direction = (line[1] - line[0]).normalize_or_zero();
            let low = Self::square(line[0].min(line[1]) - PIECE_LENGTH);
            let high = Self::square(line[0].max(line[1]) + PIECE_LENGTH);
            for x in low.x..=high.x {
                for y in low.y..=high.y {
                    for piece in self.0.get(&IVec2::new(x, y)).into_iter().flatten() {
                        let Some([share, _]) = crossing_shares(piece.ends.map(plan), line) else {
                            continue;
                        };
                        let [start, end] = piece.ends;
                        meetings.push(Meeting {
                            segment: piece.segment,
                            distance: piece.start_distance + piece.length * share,
                            position: start.lerp(end, share),
                            track_direction: (end - start).with_y(0.0).normalize(),
                            road_direction: DVec3::new(direction.x, 0.0, direction.y),
                            road_width: road.width,
                        });
                    }
                }
            }
        }
        meetings
    }
}

/// Every missing structure, with ids after those of the scenery.
pub fn propose(surroundings: &Surroundings<'_>) -> Vec<PlacedObject> {
    let first_id = surroundings.scenery.ids().map(|id| id.0).max().unwrap_or(0) + 1;
    let mut proposals: Vec<PlacedObject> = Vec::new();
    let pieces = TrackPieces::new(surroundings.track);
    let roads = surroundings.roads.iter();
    let meetings: Vec<Meeting> = roads.flat_map(|road| pieces.meetings(road)).collect();
    let mut add = |found: Vec<(Axes, Structure)>| {
        for (axes, structure) in found {
            let is_taken = proposals.iter().any(|known| {
                let [east, north] = known.position;
                DVec2::new(east, -north).distance(plan(axes.origin)) < 8.0
            });
            if !is_taken && !surroundings.has_landmark(plan(axes.origin)) {
                let id = first_id + proposals.len() as u32;
                proposals.push(axes.object(id, structure));
            }
        }
    };
    add(surroundings.bridges_under(&meetings));
    add(surroundings.bridges_over(&pieces));
    add(surroundings.level_crossings(&meetings));
    proposals
}

impl Surroundings<'_> {
    fn has_landmark(&self, place: DVec2) -> bool {
        self.scenery.objects.iter().any(|object| {
            let name = object.model.rsplit('/').next().unwrap_or_default();
            let [east, north] = object.position;
            DVec2::new(east, -north).distance(place) < LANDMARK_REACH
                && LANDMARKS.iter().any(|landmark| name.contains(landmark))
        })
    }

    fn structure_at(&self, segment: SegmentId, distance: f64) -> Option<StructureKind> {
        const MARGIN: f64 = 6.0;
        let holds = |section: &&StructureSection| {
            section.segment == segment
                && section.start_distance - MARGIN < distance
                && distance < section.end_distance + MARGIN
        };
        self.file
            .structures
            .iter()
            .find(holds)
            .map(|section| section.kind)
    }

    fn lowest_ground(&self, places: impl Iterator<Item = DVec3>) -> Option<f64> {
        places
            .filter_map(|place| (self.ground)(plan(place)))
            .reduce(f64::min)
    }

    /// One for each place where the line is on a bridge, for all its tracks.
    fn bridges_under(&self, meetings: &[Meeting]) -> Vec<(Axes, Structure)> {
        let middle_of = |section: &StructureSection| {
            let segment = self.track.segment(section.segment)?;
            let distance = section.start_distance.midpoint(section.end_distance);
            Some((segment, distance))
        };
        let sections: Vec<&StructureSection> = self
            .file
            .structures
            .iter()
            .filter(|section| section.kind == StructureKind::Bridge)
            .collect();
        let mut is_done = vec![false; sections.len()];
        let mut found = Vec::new();
        for index in 0..sections.len() {
            let Some((segment, distance)) = middle_of(sections[index]).filter(|_| !is_done[index])
            else {
                continue;
            };
            is_done[index] = true;
            let own_length = sections[index].end_distance - sections[index].start_distance;
            let pose = segment.pose_at(distance);
            let rough = Axes {
                origin: pose.position,
                forward: pose.forward().with_y(0.0).normalize(),
            };
            // The other tracks on the same bridge.
            let mut offsets = vec![0.0];
            for other in index + 1..sections.len() {
                let Some((other_segment, other_distance)) = middle_of(sections[other]) else {
                    continue;
                };
                let middle = other_segment.pose_at(other_distance);
                let place = rough.local(middle.position);
                let is_beside = place.x.abs() < 40.0
                    && place.z.abs() < own_length / 2.0 + 8.0
                    && place.y.abs() < 1.0;
                if is_beside && !is_done[other] {
                    is_done[other] = true;
                    // Brought back in front of this track.
                    let direction = rough.local(rough.origin + middle.forward());
                    offsets.push(place.x - place.z * direction.x / direction.z);
                }
            }
            let road = meetings
                .iter()
                .filter(|meeting| {
                    meeting.segment == sections[index].segment
                        && (meeting.distance - distance).abs() < own_length / 2.0 + 4.0
                })
                .max_by(|first, second| first.road_width.total_cmp(&second.road_width));
            found.extend(self.bridge_under(segment, [distance, own_length], &offsets, road));
        }
        found
    }

    fn bridge_under(
        &self,
        segment: &SegmentGeometry,
        [middle, own_length]: [f64; 2],
        offsets: &[f64],
        road: Option<&Meeting>,
    ) -> Option<(Axes, Structure)> {
        const BEARINGS: f64 = 1.6;
        const LONGEST_SPAN: f64 = 18.0;
        let center = road.map_or(middle, |road| road.distance);
        let pose = segment.pose_at(center);
        let axes = Axes {
            origin: pose.position,
            forward: pose.forward().with_y(0.0).normalize(),
        };
        let skew = road.map_or(0.0, |road| skew_of(road.road_direction, &axes));
        let needed = road.map_or(0.0, |road| {
            (road.road_width + 2.0 * ROAD_CLEARANCE) / skew.to_radians().cos()
        });
        let length = own_length.max(needed).max(1.5) + BEARINGS;
        let path = self.track_path(segment, center, length, &axes);

        let span_count = ((length - BEARINGS) / LONGEST_SPAN).ceil().max(1.0) as usize;
        let mut piers: Vec<Pier> = (1..span_count)
            .map(|index| {
                let mut distance = length * index as f64 / span_count as f64;
                // Beside the road rather than on it.
                let from_road = distance - length / 2.0;
                if from_road.abs() < needed / 2.0 + 0.5 {
                    distance = length / 2.0 + (needed / 2.0 + 0.5).copysign(from_road);
                }
                Pier {
                    distance: rounded(distance),
                    thickness: 0.8,
                    kind: PierKind::Wall,
                }
            })
            .collect();
        piers.retain(|pier| pier.distance > 3.0 && pier.distance < length - 3.0);
        let span = length / (piers.len() + 1) as f64;
        let depth = 0.3 + 0.05 * span;
        let underside = -0.79 - depth;
        let places = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|share| {
            let across = road.map_or(DVec3::Y.cross(axes.forward), |road| road.road_direction);
            axes.origin + across * share * 6.0
        });
        let ground = self
            .lowest_ground(places.into_iter())
            .map_or(underside - 3.0, |ground| ground - axes.origin.y);
        let (low, high) = offsets
            .iter()
            .fold((0.0_f64, 0.0_f64), |(low, high), offset| {
                (low.min(*offset), high.max(*offset))
            });
        let bridge = Bridge {
            carries: Carried::Track,
            path,
            left: rounded(high + DECK_MARGIN),
            right: rounded(-low + DECK_MARGIN),
            skew_degrees: [skew; 2],
            style: if span > 9.0 {
                BridgeStyle::ConcreteBeams
            } else {
                BridgeStyle::ConcreteSlab
            },
            depth: rounded(depth),
            foot: rounded(ground.min(underside - 1.0) - FOUNDATION),
            piers,
            supports: if span > 9.0 {
                Masonry::Concrete
            } else {
                Masonry::Stone
            },
            paint: Paint::Grey,
            railing: Railing::Rails,
            wing_walls: WingWalls::Along,
            screens: None,
        };
        Some((axes, Structure::Bridge(bridge)))
    }

    /// The rails around a distance, straight on beyond the ends of the segment.
    fn track_path(
        &self,
        segment: &SegmentGeometry,
        center: f64,
        length: f64,
        axes: &Axes,
    ) -> Vec<[f64; 3]> {
        /// Between the rails and the straight pieces of the path.
        const LARGEST_ERROR: f64 = 0.002;
        let curvature = [-0.5, -0.25, 0.0, 0.25, 0.5]
            .map(|share| {
                let distance = (center + share * length).clamp(0.0, segment.length());
                segment.curvature_at(distance).abs()
            })
            .into_iter()
            .fold(1e-6, f64::max);
        let longest = (8.0 * LARGEST_ERROR / curvature).sqrt();
        let count = (length / longest).ceil().max(1.0) as usize;
        (0..=count)
            .map(|index| {
                let distance = center + length * (index as f64 / count as f64 - 0.5);
                let inside = distance.clamp(0.0, segment.length());
                let pose = segment.pose_at(inside);
                axes.local(pose.position + pose.forward() * (distance - inside))
                    .to_array()
                    .map(rounded)
            })
            .collect()
    }

    /// The imported roads stop where a bridge starts: two ends that face each other over the line are
    /// those of a missing deck.
    fn bridges_over(&self, pieces: &TrackPieces) -> Vec<(Axes, Structure)> {
        const LONGEST: f64 = 130.0;
        const LEAST_ALIGNMENT: f64 = 0.93;
        let key = |place: DVec2| (place * 100.0).round().as_i64vec2();
        let mut uses = HashMap::new();
        for road in self.roads {
            for end in [road.shape.first(), road.shape.last()]
                .into_iter()
                .flatten()
            {
                *uses.entry(key(*end)).or_insert(0) += 1;
            }
        }
        // With the direction in which each one would go on.
        let mut ends: Vec<(DVec2, DVec2, f64)> = Vec::new();
        for road in self
            .roads
            .iter()
            .filter(|road| road.width >= NARROWEST_ROAD)
        {
            let count = road.shape.len();
            if count < 2 {
                continue;
            }
            for (end, before) in [(0, 1), (count - 1, count - 2)] {
                let (end, before) = (road.shape[end], road.shape[before]);
                if uses[&key(end)] == 1 {
                    ends.push((end, (end - before).normalize_or_zero(), road.width));
                }
            }
        }
        let mut found = Vec::new();
        for (index, (start, start_direction, width)) in ends.iter().enumerate() {
            let best = ends[index + 1..]
                .iter()
                .filter(|(end, end_direction, other_width)| {
                    let across = *end - *start;
                    let length = across.length();
                    let direction = across.normalize_or_zero();
                    (6.0..LONGEST).contains(&length)
                        && direction.dot(*start_direction) > LEAST_ALIGNMENT
                        && direction.dot(*end_direction) < -LEAST_ALIGNMENT
                        && (width - other_width).abs() < 2.5
                })
                .min_by(|first, second| {
                    let distance = |end: &DVec2| end.distance(*start);
                    distance(&first.0).total_cmp(&distance(&second.0))
                });
            let Some((end, ..)) = best else {
                continue;
            };
            let road = Road {
                shape: vec![*start, *end],
                surface: GroundSurface::Asphalt,
                width: *width,
                lane_count: 2,
                is_main: false,
            };
            let meetings = pieces.meetings(&road);
            found.extend(self.bridge_over([*start, *end], *width, &meetings));
        }
        found
    }

    fn bridge_over(
        &self,
        ends: [DVec2; 2],
        width: f64,
        meetings: &[Meeting],
    ) -> Option<(Axes, Structure)> {
        let is_open = |meeting: &&Meeting| {
            self.structure_at(meeting.segment, meeting.distance)
                .is_none()
        };
        let meetings: Vec<&Meeting> = meetings.iter().filter(is_open).collect();
        let nearest_middle =
            |meeting: &&&Meeting| plan(meeting.position).distance(ends[0].midpoint(ends[1]));
        let main = meetings
            .iter()
            .min_by(|first, second| nearest_middle(first).total_cmp(&nearest_middle(second)))?;
        let axes = Axes {
            origin: main.position,
            forward: main.road_direction,
        };
        let skew = skew_of(main.track_direction, &axes);
        let heights = ends.map(|end| (self.ground)(end).map(|ground| ground - axes.origin.y));
        let [Some(start_height), Some(end_height)] = heights else {
            return None;
        };
        let at = |end: DVec2, height: f64| {
            let place = axes.local(DVec3::new(end.x, axes.origin.y, end.y));
            [place.x, height, place.z].map(rounded)
        };
        let tracks: Vec<f64> = meetings
            .iter()
            .map(|meeting| axes.local(meeting.position).z)
            .collect();
        let (first, last) = tracks
            .iter()
            .fold((f64::MAX, f64::MIN), |(first, last), track| {
                (first.min(*track), last.max(*track))
            });
        let length = ends[0].distance(ends[1]);
        let start = at(ends[0], 0.0)[2];
        // Clear of the trains, on both sides of the tracks.
        let gap = 3.4 / skew.to_radians().cos();
        let piers: Vec<Pier> = [first - gap, last + gap]
            .iter()
            .map(|forward| forward - start)
            .filter(|distance| *distance > 6.0 && *distance < length - 6.0)
            .map(|distance| Pier {
                distance: rounded(distance),
                thickness: 0.8,
                kind: PierKind::Columns,
            })
            .collect();
        let supports: Vec<f64> = std::iter::once(0.0)
            .chain(piers.iter().map(|pier| pier.distance))
            .chain([length])
            .collect();
        let span = supports
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .fold(0.0, f64::max);
        let depth = (0.3 + 0.035 * span).min(1.8);
        // A road too low for the wires: its ends come from a ground without its bank.
        let least = WIRE_CLEARANCE + depth;
        let share = -start / length;
        let height_there = start_height + (end_height - start_height) * share;
        if height_there < least - 2.5 {
            return None;
        }
        let mut path = vec![at(ends[0], start_height), at(ends[1], end_height)];
        if height_there < least {
            // A rounded crest that goes through both ends and over the wires.
            const PIECES: u32 = 10;
            let share = share.clamp(0.2, 0.8);
            let rise = (least - height_there) / (share * (1.0 - share));
            path = (0..=PIECES)
                .map(|index| {
                    let along = f64::from(index) / f64::from(PIECES);
                    let level = start_height + (end_height - start_height) * along;
                    let place = ends[0].lerp(ends[1], along);
                    at(place, level + rise * along * (1.0 - along))
                })
                .collect();
        }
        let footway = if width > 5.0 { 1.2 } else { 0.0 };
        let half = width / 2.0 + footway + 0.35;
        let along = (0..=10).map(|step| {
            let place = ends[0].lerp(ends[1], f64::from(step) / 10.0);
            DVec3::new(place.x, 0.0, place.y)
        });
        let ground = self
            .lowest_ground(along)
            .map_or(-1.0, |ground| ground - axes.origin.y);
        let bridge = Bridge {
            carries: Carried::Road {
                footways: [footway; 2],
            },
            path,
            left: half,
            right: half,
            skew_degrees: [skew; 2],
            style: if span > 9.0 {
                BridgeStyle::ConcreteBeams
            } else {
                BridgeStyle::ConcreteSlab
            },
            depth: rounded(depth),
            foot: rounded(ground.min(-0.5) - FOUNDATION),
            piers,
            supports: Masonry::Concrete,
            paint: Paint::Grey,
            railing: Railing::Rails,
            wing_walls: WingWalls::Along,
            screens: {
                let reach = 3.0 + gap;
                let range = [first - reach - start, last + reach - start];
                Some(range.map(|distance| rounded(distance).clamp(0.0, rounded(length) - 0.01)))
            },
        };
        Some((axes, Structure::Bridge(bridge)))
    }

    /// Where a road on the ground meets the line on the ground.
    fn level_crossings(&self, meetings: &[Meeting]) -> Vec<(Axes, Structure)> {
        const ROAD_LENGTH: f64 = 12.0;
        const CHECKED_DISTANCE: f64 = 7.0;
        const LARGEST_STEP: f64 = 0.9;
        let open: Vec<&Meeting> = meetings
            .iter()
            .filter(|meeting| {
                meeting.road_width >= NARROWEST_ROAD
                    && self
                        .structure_at(meeting.segment, meeting.distance)
                        .is_none()
            })
            .collect();
        let mut is_done = vec![false; open.len()];
        let mut found = Vec::new();
        for index in 0..open.len() {
            if is_done[index] {
                continue;
            }
            let main = open[index];
            let axes = Axes {
                origin: main.position,
                forward: main.road_direction,
            };
            let steepness = skew_of(main.track_direction, &axes).abs();
            let mut tracks = Vec::new();
            for other in index..open.len() {
                let place = axes.local(open[other].position);
                if is_done[other] || place.x.abs() > 4.0 || place.z.abs() > 40.0 {
                    continue;
                }
                is_done[other] = true;
                tracks.push(CrossedTrack {
                    forward: rounded(place.z),
                    height: rounded(place.y),
                    skew_degrees: skew_of(open[other].track_direction, &axes),
                    slope: rounded(self.cant_slope(open[other])),
                });
            }
            // Almost along the track: a road badly drawn, not a crossing.
            if steepness >= STEEPEST_SKEW - 0.1 {
                continue;
            }
            // Lower or higher than the rails on one side: the road goes under or over the line.
            let is_level = [-1.0, 1.0].iter().all(|side| {
                let reach = side * (CHECKED_DISTANCE + main.road_width / 2.0);
                let far = if *side < 0.0 {
                    tracks
                        .iter()
                        .map(|track| track.forward)
                        .fold(f64::MAX, f64::min)
                } else {
                    tracks
                        .iter()
                        .map(|track| track.forward)
                        .fold(f64::MIN, f64::max)
                };
                (self.ground)(plan(axes.origin + axes.forward * (far + reach)))
                    .is_some_and(|ground| (ground - axes.origin.y).abs() < LARGEST_STEP)
            });
            if !is_level {
                continue;
            }
            tracks.sort_by(|first, second| first.forward.total_cmp(&second.forward));
            let half = main.road_width / 2.0;
            let slant = half * steepness.to_radians().tan();
            let end = |track: &CrossedTrack, side: f64| {
                let forward = track.forward + side * (ROAD_LENGTH + slant);
                let place = axes.origin + axes.forward * forward;
                let ground = (self.ground)(plan(place)).map(|ground| ground - axes.origin.y);
                // A few centimetres over the ground, which has its own road.
                let height = ground.map_or(track.height, |ground| ground + 0.03);
                [
                    height.clamp(track.height - 1.2, track.height + 1.2),
                    forward,
                ]
            };
            let (first, last) = (tracks[0], tracks[tracks.len() - 1]);
            let crossing = LevelCrossing {
                road_width: main.road_width,
                road_ends: [end(&first, -1.0), end(&last, 1.0)],
                hut: Some(
                    [
                        half + 4.0,
                        first.forward - 5.5 / steepness.to_radians().cos()
                            + (half + 4.0) * first.skew_degrees.to_radians().tan(),
                    ]
                    .map(rounded),
                ),
                tracks,
            };
            found.push((axes, Structure::LevelCrossing(crossing)));
        }
        found
    }

    /// Rise of the plane of the rails for each metre along the road.
    fn cant_slope(&self, meeting: &Meeting) -> f64 {
        self.track.segment(meeting.segment).map_or(0.0, |segment| {
            let up = segment.pose_at(meeting.distance).orientation * DVec3::Y;
            -up.dot(meeting.road_direction) / up.y
        })
    }
}
