//! What can be selected, and how to find it from the mouse.

use glam::{DVec2, DVec3};
use railer_sim::format::scenery::{ObjectHeight, SceneryFile, SceneryId};
use railer_sim::format::structure::Structure;
use railer_sim::format::terrain_layers::{PathPoint, TerrainGroupId, TerrainShape};
use railer_sim::format::track::{
    NodeId, NodeKind, Platform, PlatformId, SegmentId, Side, SignId, SignalId, StartPose, TrackFile,
};
use railer_sim::format::yard::SidingId;
use serde::{Deserialize, Serialize};

use super::document::RouteContent;
use super::layers::Layers;
use super::structures::{StructureAxes, outlines};
use super::survey::{Survey, distance_to_outline, is_inside, nearest_on_line, plan, world};
use super::terrain_layers::{follows_path, footprint, main_size, visible_layers};
use super::workspace::Workspace;
use railer_scenery::terrain::path_curve;

pub const TRACK_LAYER: &str = "track";
pub const SCENERY_LAYER: &str = "scenery";
pub const TERRAIN_LAYERS_LAYER: &str = "terrain_layers";
/// Of the signals too.
pub const SIGNS_LAYER: &str = "signs";

const SEARCH_STEP: f64 = 10.0;
const REFINEMENT_COUNT: usize = 24;
/// Metres from its first corner to the ground under the pointer. A tall building seen from low down is
/// far from that ground.
const FARTHEST_PICKED_BUILDING: f64 = 800.0;
/// The same for areas of vegetation, which are larger.
const FARTHEST_PICKED_AREA: f64 = 5000.0;
/// Metres in height, between the ground and the place found on it.
const GROUND_TOLERANCE: f64 = 0.05;
/// Of one metre, up and down from the last guess, where the ground is steeper than the view.
const SEARCHED_STEPS: i32 = 50;
/// Metres from the middle of the track to the edge of a platform, then to its far side.
pub const PLATFORM_EDGES: (f64, f64) = (1.6, 5.0);

#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ElementId {
    Segment(SegmentId),
    /// A straight, an arc or a clothoid, counted from 0 at the start of the segment.
    LayoutElement {
        segment: SegmentId,
        index: usize,
    },
    /// A gradient or a rounding, counted in the same way.
    ProfileElement {
        segment: SegmentId,
        index: usize,
    },
    /// Between two layout elements: 0 is the start of the segment.
    Handle {
        segment: SegmentId,
        index: usize,
    },
    Node(NodeId),
    Platform(PlatformId),
    /// A track of a yard.
    Siding(SidingId),
    Signal(SignalId),
    Sign(SignId),
    /// A bridge or a tunnel, counted from 0 in the file.
    Structure(usize),
    /// An object, a building, a vegetation area, a stretch of catenary or a terrain layer.
    Scenery(SceneryId),
    TerrainGroup(TerrainGroupId),
    SourceFeature {
        source: String,
        feature: String,
    },
}

/// Lower goes first when several elements are under the mouse.
fn priority(element: &ElementId, scenery: &SceneryFile) -> u8 {
    match element {
        ElementId::Handle { .. } => 0,
        ElementId::Node(_) => 1,
        ElementId::Signal(_) | ElementId::Sign(_) => 2,
        ElementId::Scenery(id) if scenery.objects.iter().any(|object| object.id == *id) => 2,
        ElementId::Segment(_)
        | ElementId::LayoutElement { .. }
        | ElementId::ProfileElement { .. }
        | ElementId::Structure(_) => 3,
        ElementId::Platform(_) | ElementId::Siding(_) => 4,
        ElementId::Scenery(id) if scenery.buildings.iter().any(|building| building.id == *id) => 5,
        ElementId::Scenery(id) => {
            let mut layers = scenery.terrain_layers.iter();
            match layers.find(|layer| layer.id == *id) {
                // A path is thin: it goes before the areas it crosses.
                Some(layer) if layer.shape.is_path() => 7,
                Some(_) => 8,
                None => 6,
            }
        }
        ElementId::TerrainGroup(_) | ElementId::SourceFeature { .. } => 9,
    }
}

impl ElementId {
    pub fn exists(&self, content: &RouteContent, layers: &Layers) -> bool {
        let RouteContent {
            track,
            scenery,
            yard,
            ..
        } = content;
        let segment = |id: &SegmentId| track.segments.iter().find(|segment| segment.id == *id);
        match self {
            Self::Segment(id) => segment(id).is_some(),
            Self::LayoutElement { segment: id, index } => {
                segment(id).is_some_and(|segment| *index < segment.layout.len())
            }
            Self::ProfileElement { segment: id, index } => {
                segment(id).is_some_and(|segment| *index < segment.profile.len())
            }
            Self::Handle { segment: id, index } => {
                segment(id).is_some_and(|segment| *index <= segment.layout.len())
            }
            Self::Node(id) => track.nodes.iter().any(|node| node.id == *id),
            Self::Platform(id) => track.platforms.iter().any(|platform| platform.id == *id),
            Self::Siding(id) => yard.sidings.iter().any(|siding| siding.id == *id),
            Self::Signal(id) => track.signals.iter().any(|signal| signal.id == *id),
            Self::Sign(id) => track.signs.iter().any(|sign| sign.id == *id),
            Self::Structure(index) => *index < track.structures.len(),
            Self::Scenery(id) => scenery.ids().any(|known| known == *id),
            Self::TerrainGroup(id) => scenery.terrain_groups.iter().any(|group| group.id == *id),
            // Features are only looked for when they are used: there can be thousands.
            Self::SourceFeature { source, .. } => layers.contains(source),
        }
    }
}

/// Where the mouse points.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Pointer {
    /// Seen from above.
    Plan {
        /// East and north.
        position: [f64; 2],
        radius_metres: f64,
    },
    /// World axes: X east, Y up, Z south.
    Ray {
        origin: [f64; 3],
        direction: [f64; 3],
        /// Of the cone around the ray.
        radius_degrees: f64,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct Hit {
    pub element: ElementId,
    /// World axes.
    pub position: DVec3,
    /// 0 under the pointer, 1 at its radius.
    pub offset: f64,
}

pub struct Picker<'a> {
    pub content: &'a RouteContent,
    pub survey: &'a Survey,
    pub layers: &'a Layers,
    pub workspace: &'a Workspace,
}

/// A pointer, with the ground it touches.
struct Aim {
    ray: Option<(DVec3, DVec3)>,
    /// Per metre of distance along the ray, or the radius itself.
    tolerance: f64,
    ground: Option<DVec2>,
    ground_tolerance: f64,
}

impl Aim {
    /// From the ground under the pointer, in metres.
    fn is_far_from(&self, corner: [f64; 2], range: f64) -> bool {
        self.ground.is_some_and(|ground| {
            ground.distance_squared(DVec2::from_array(corner)) > range * range
        })
    }

    /// How far a point is from the pointer, 1 being its radius.
    fn offset(&self, point: DVec3) -> f64 {
        match (self.ray, self.ground) {
            (Some((origin, direction)), _) => {
                let along = (point - origin).dot(direction);
                if along <= 0.0 {
                    return f64::INFINITY;
                }
                let nearest = origin + direction * along;
                nearest.distance(point) / (along * self.tolerance)
            }
            (None, Some(ground)) => ground.distance(plan(point)) / self.tolerance,
            (None, None) => f64::INFINITY,
        }
    }

    /// The radius of the pointer there, in metres.
    fn radius_at(&self, point: DVec3) -> f64 {
        self.ray.map_or(self.tolerance, |(origin, _)| {
            origin.distance(point) * self.tolerance
        })
    }

    /// Where the pointer meets a horizontal plane.
    fn at_height(&self, height: f64) -> Option<DVec2> {
        let Some((origin, direction)) = self.ray else {
            return self.ground;
        };
        let along = (height - origin.y) / direction.y;
        (along.is_finite() && along > 0.0).then(|| plan(origin + direction * along))
    }
}

impl Picker<'_> {
    /// The best one first: by kind, then by distance to the pointer.
    pub fn pick(&self, pointer: Pointer) -> Vec<Hit> {
        let Some(aim) = self.aim(pointer) else {
            return Vec::new();
        };
        let mut hits = Vec::new();
        if self.workspace.display(TRACK_LAYER).is_visible {
            self.pick_track(&aim, &mut hits);
        }
        if self.workspace.display(SCENERY_LAYER).is_visible {
            self.pick_scenery(&aim, &mut hits);
        }
        if self.workspace.display(TERRAIN_LAYERS_LAYER).is_visible {
            self.pick_terrain_layers(&aim, &mut hits);
        }
        if self.workspace.display(SIGNS_LAYER).is_visible {
            hits.extend(self.signs().map(|(element, position)| Hit {
                element,
                position,
                offset: aim.offset(position),
            }));
        }
        self.pick_features(&aim, &mut hits);
        hits.retain(|hit| hit.offset <= 1.0);
        let scenery = &self.content.scenery;
        hits.sort_by(|first, second| {
            priority(&first.element, scenery)
                .cmp(&priority(&second.element, scenery))
                .then(first.offset.total_cmp(&second.offset))
        });
        hits
    }

    fn aim(&self, pointer: Pointer) -> Option<Aim> {
        match pointer {
            Pointer::Plan {
                position,
                radius_metres,
            } => Some(Aim {
                ray: None,
                tolerance: radius_metres,
                ground: Some(DVec2::from_array(position)),
                ground_tolerance: radius_metres,
            }),
            Pointer::Ray {
                origin,
                direction,
                radius_degrees,
            } => {
                let origin = DVec3::from_array(origin);
                let direction = DVec3::from_array(direction).try_normalize()?;
                let mut aim = Aim {
                    ray: Some((origin, direction)),
                    tolerance: radius_degrees.to_radians().tan(),
                    ground: None,
                    ground_tolerance: 0.0,
                };
                aim.ground = place_on_ground(
                    nearest_rail_height(self.content, plan(origin)),
                    |height| aim.at_height(height),
                    |place| self.shown_ground_height(place),
                );
                if let Some(ground) = aim.ground {
                    let height = self.shown_ground_height(ground);
                    aim.ground_tolerance = aim.radius_at(world(ground, height));
                }
                Some(aim)
            }
        }
    }

    /// Signals and signs, where they stand along the track.
    fn signs(&self) -> impl Iterator<Item = (ElementId, DVec3)> {
        let track = &self.content.track;
        let signals = track.signals.iter().map(|signal| {
            (
                ElementId::Signal(signal.id),
                signal.segment,
                signal.distance,
            )
        });
        let signs = track
            .signs
            .iter()
            .map(|sign| (ElementId::Sign(sign.id), sign.segment, sign.distance));
        signals
            .chain(signs)
            .filter_map(|(element, segment, distance)| {
                Some((element, self.survey.pose(segment, distance)?.position))
            })
    }

    fn pick_track(&self, aim: &Aim, hits: &mut Vec<Hit>) {
        let TrackFile {
            segments,
            nodes,
            platforms,
            ..
        } = self.content.track.as_ref();
        for segment in segments {
            let Some((distance, position, offset)) = self.nearest_on_segment(segment.id, aim)
            else {
                continue;
            };
            hits.push(Hit {
                element: ElementId::Segment(segment.id),
                position,
                offset,
            });
            let mut boundary = 0.0;
            for index in 0..=segment.layout.len() {
                if let Some(pose) = self.survey.pose(segment.id, boundary) {
                    hits.push(Hit {
                        element: ElementId::Handle {
                            segment: segment.id,
                            index,
                        },
                        position: pose.position,
                        offset: aim.offset(pose.position),
                    });
                }
                let Some(element) = segment.layout.get(index) else {
                    break;
                };
                let end = boundary + element.length();
                if (boundary..=end).contains(&distance) {
                    hits.push(Hit {
                        element: ElementId::LayoutElement {
                            segment: segment.id,
                            index,
                        },
                        position,
                        // Under the segment itself, which is the usual choice.
                        offset: offset + 1e-6,
                    });
                }
                boundary = end;
            }
            for siding in &self.content.yard.sidings {
                if siding.segment == segment.id
                    && (siding.start_distance..=siding.end_distance).contains(&distance)
                {
                    hits.push(Hit {
                        element: ElementId::Siding(siding.id),
                        position,
                        offset,
                    });
                }
            }
            for (index, structure) in self.content.track.structures.iter().enumerate() {
                if structure.segment == segment.id
                    && (structure.start_distance..=structure.end_distance).contains(&distance)
                {
                    hits.push(Hit {
                        element: ElementId::Structure(index),
                        position,
                        offset: offset + 2e-6,
                    });
                }
            }
        }
        for node in nodes {
            let NodeKind::Switch { stem, .. } = node.kind else {
                continue;
            };
            if let Some(pose) = self.survey.end_pose(stem) {
                hits.push(Hit {
                    element: ElementId::Node(node.id),
                    position: pose.position,
                    offset: aim.offset(pose.position),
                });
            }
        }
        for platform in platforms {
            let outline = platform_outline(self.survey, platform);
            let Some(pose) = self.survey.pose(
                platform.segment,
                f64::midpoint(platform.start_distance, platform.end_distance),
            ) else {
                continue;
            };
            let height = pose.position.y + platform.height;
            pick_outline(
                aim,
                &outline,
                &[height],
                hits,
                ElementId::Platform(platform.id),
            );
        }
    }

    /// Distance along the segment, position and offset of its nearest point.
    fn nearest_on_segment(&self, segment: SegmentId, aim: &Aim) -> Option<(f64, DVec3, f64)> {
        let length = self.survey.length(segment)?;
        let coarse = self
            .survey
            .samples(segment, 0.0, length, SEARCH_STEP)
            .map(|sample| (sample.distance, aim.offset(sample.pose.position)))
            .min_by(|first, second| first.1.total_cmp(&second.1))?;
        let mut low = (coarse.0 - SEARCH_STEP).max(0.0);
        let mut high = (coarse.0 + SEARCH_STEP).min(length);
        let geometry = self.survey.track.segment(segment)?;
        let offset_at = |distance: f64| aim.offset(geometry.pose_at(distance).position);
        for _ in 0..REFINEMENT_COUNT {
            let third = (high - low) / 3.0;
            if offset_at(low + third) < offset_at(high - third) {
                high -= third;
            } else {
                low += third;
            }
        }
        let distance = f64::midpoint(low, high);
        Some((
            distance,
            geometry.pose_at(distance).position,
            offset_at(distance),
        ))
    }

    fn pick_scenery(&self, aim: &Aim, hits: &mut Vec<Hit>) {
        let SceneryFile {
            objects,
            buildings,
            vegetation,
            catenary,
            ..
        } = self.content.scenery.as_ref();
        for object in objects {
            let position = DVec2::from_array(object.position);
            let height = match object.height {
                ObjectHeight::AboveGround { metres } => self.ground_height(position) + metres,
                ObjectHeight::Absolute { metres } => metres,
            };
            let position = world(position, height);
            let mut hit = Hit {
                element: ElementId::Scenery(object.id),
                position,
                offset: aim.offset(position),
            };
            if let Some(tunnel @ Structure::Tunnel(_)) = object.structure.as_deref() {
                let axes = StructureAxes::new(object.position, height, object.heading_degrees);
                for (position, offset) in places_on_walls(tunnel, &axes, aim) {
                    if offset < hit.offset {
                        (hit.position, hit.offset) = (position, offset);
                    }
                }
            }
            hits.push(hit);
        }
        // Asking for the ground under everything on a long route would be felt at each click.
        for building in buildings {
            if aim.is_far_from(building.footprint[0], FARTHEST_PICKED_BUILDING) {
                continue;
            }
            let ground = self.ground_height(DVec2::from_array(building.footprint[0]));
            let heights = [ground + building.height, ground];
            pick_outline(
                aim,
                &building.footprint,
                &heights,
                hits,
                ElementId::Scenery(building.id),
            );
        }
        for area in vegetation {
            if aim.is_far_from(area.outline[0], FARTHEST_PICKED_AREA) {
                continue;
            }
            let ground = self.ground_height(DVec2::from_array(area.outline[0]));
            let is_in_hole = aim.at_height(ground).is_some_and(|place| {
                let mut holes = area.holes.iter();
                holes.any(|hole| is_inside(hole, place))
            });
            if is_in_hole {
                continue;
            }
            pick_outline(
                aim,
                &area.outline,
                &[ground],
                hits,
                ElementId::Scenery(area.id),
            );
        }
        for range in catenary {
            if let Some((distance, position, offset)) = self.nearest_on_segment(range.segment, aim)
                && (range.start_distance..=range.end_distance).contains(&distance)
            {
                hits.push(Hit {
                    element: ElementId::Scenery(range.id),
                    position,
                    offset,
                });
            }
        }
    }

    /// Areas are touched inside their outline, paths over their width.
    fn pick_terrain_layers(&self, aim: &Aim, hits: &mut Vec<Hit>) {
        for layer in visible_layers(&self.content.scenery) {
            let element = ElementId::Scenery(layer.id);
            let TerrainShape::Path { points } = &layer.shape else {
                let touched = aim
                    .ground
                    .filter(|&ground| is_inside(&footprint(&layer.shape), ground));
                hits.extend(touched.map(|ground| Hit {
                    element,
                    position: world(ground, self.shown_ground_height(ground)),
                    offset: 0.0,
                }));
                continue;
            };
            let is_far = |point: &PathPoint| aim.is_far_from(point.position, FARTHEST_PICKED_AREA);
            if points.iter().all(is_far) {
                continue;
            }
            let has_heights =
                follows_path(layer) && points.iter().all(|point| point.height.is_some());
            let half_width = main_size(layer) / 2.0;
            let (curve, _) = path_curve(points);
            let places: Vec<DVec3> = curve
                .iter()
                .map(|place| {
                    let position = DVec2::new(place.position.x, -place.position.y);
                    let height = if has_heights {
                        place.height
                    } else {
                        self.shown_ground_height(position)
                    };
                    world(position, height)
                })
                .collect();
            let nearest = places
                .windows(2)
                .zip(&curve)
                .map(|(ends, place)| {
                    let middle = ends[0].midpoint(ends[1]);
                    let beside = aim.at_height(middle.y).and_then(|ground| {
                        let (metres, _) = nearest_on_line(&[plan(ends[0]), plan(ends[1])], ground)?;
                        let beyond = (metres - half_width * place.width_share).max(0.0);
                        Some(beyond / aim.radius_at(world(ground, middle.y)))
                    });
                    // Seen almost from the side, metres of ground are very thin on the screen.
                    let offset = beside.unwrap_or(f64::INFINITY).min(aim.offset(middle));
                    (offset, middle)
                })
                .min_by(|first, second| first.0.total_cmp(&second.0));
            hits.extend(nearest.map(|(offset, position)| Hit {
                element,
                position,
                offset,
            }));
        }
    }

    fn shown_ground_height(&self, position: DVec2) -> f64 {
        shown_ground_height(self.content, self.layers, position)
    }

    fn ground_height(&self, position: DVec2) -> f64 {
        ground_height(self.content, self.layers, position)
    }

    fn pick_features(&self, aim: &Aim, hits: &mut Vec<Hit>) {
        let Some(ground) = aim.ground else {
            return;
        };
        let height = self.ground_height(ground);
        for (source, features) in self.layers.features() {
            if !self.workspace.display(source).is_visible {
                continue;
            }
            let mut add = |feature: &str, metres: f64| {
                hits.push(Hit {
                    element: ElementId::SourceFeature {
                        source: source.to_owned(),
                        feature: feature.to_owned(),
                    },
                    position: world(ground, height),
                    offset: metres / aim.ground_tolerance,
                });
            };
            for track in &features.tracks {
                if let Some((offset, _)) = nearest_on_line(&track.shape, ground) {
                    add(&track.identifier, offset);
                }
            }
            for point in &features.points {
                if let Some(position) = point.position {
                    add(&point.identifier, position.distance(ground));
                }
            }
            for building in &features.buildings {
                let is_far = building.footprint.first().is_none_or(|corner| {
                    aim.is_far_from(corner.to_array(), FARTHEST_PICKED_BUILDING)
                });
                if is_far {
                    continue;
                }
                let outline: Vec<[f64; 2]> =
                    building.footprint.iter().map(DVec2::to_array).collect();
                add(&building.identifier, distance_to_outline(&outline, ground));
            }
        }
    }

    /// Elements entirely inside a shape drawn on the plan: a box from above, or the trapezium it
    /// becomes in a tilted view.
    pub fn inside(&self, corners: &[[f64; 2]]) -> Vec<ElementId> {
        let is_point_inside = |position: DVec2| is_inside(corners, position);
        let is_outline_inside = |outline: &[[f64; 2]]| {
            outline
                .iter()
                .all(|&corner| is_point_inside(DVec2::from_array(corner)))
        };
        let RouteContent { track, scenery, .. } = self.content;
        let mut elements = Vec::new();
        if self.workspace.display(TRACK_LAYER).is_visible {
            elements.extend(
                track
                    .segments
                    .iter()
                    .filter(|segment| {
                        self.survey
                            .samples(segment.id, 0.0, segment.length(), SEARCH_STEP)
                            .all(|sample| is_point_inside(plan(sample.pose.position)))
                    })
                    .map(|segment| ElementId::Segment(segment.id)),
            );
            elements.extend(
                track
                    .nodes
                    .iter()
                    .filter(|node| match node.kind {
                        NodeKind::Switch { stem, .. } => self
                            .survey
                            .end_pose(stem)
                            .is_some_and(|pose| is_point_inside(plan(pose.position))),
                        _ => false,
                    })
                    .map(|node| ElementId::Node(node.id)),
            );
            elements.extend(
                track
                    .platforms
                    .iter()
                    .filter(|platform| is_outline_inside(&platform_outline(self.survey, platform)))
                    .map(|platform| ElementId::Platform(platform.id)),
            );
        }
        if self.workspace.display(SCENERY_LAYER).is_visible {
            let is_in = |outline: &[[f64; 2]], id: SceneryId| {
                is_outline_inside(outline).then_some(ElementId::Scenery(id))
            };
            let objects = scenery.objects.iter();
            elements.extend(objects.filter_map(|object| is_in(&[object.position], object.id)));
            let buildings = scenery.buildings.iter();
            elements
                .extend(buildings.filter_map(|building| is_in(&building.footprint, building.id)));
            let vegetation = scenery.vegetation.iter();
            elements.extend(vegetation.filter_map(|area| is_in(&area.outline, area.id)));
        }
        if self.workspace.display(TERRAIN_LAYERS_LAYER).is_visible {
            elements.extend(
                visible_layers(scenery)
                    .filter(|layer| is_outline_inside(&footprint(&layer.shape)))
                    .map(|layer| ElementId::Scenery(layer.id)),
            );
        }
        if self.workspace.display(SIGNS_LAYER).is_visible {
            let signs = self.signs();
            elements.extend(
                signs
                    .filter(|(_, position)| is_point_inside(plan(*position)))
                    .map(|(element, _)| element),
            );
        }
        elements
    }
}

/// A tunnel is taken by its walls, all along: the track stays free in its middle.
fn places_on_walls(tunnel: &Structure, axes: &StructureAxes, aim: &Aim) -> Vec<(DVec3, f64)> {
    const STEP: f64 = 0.5;
    let walls = outlines(tunnel).into_iter().take(2);
    let pieces = walls.flat_map(|wall| {
        let places: Vec<DVec3> = wall.into_iter().map(|place| axes.world(place)).collect();
        let pairs = places.windows(2).map(|pair| [pair[0], pair[1]]);
        pairs.collect::<Vec<_>>()
    });
    let places = pieces.flat_map(|[start, end]| {
        let count = (start.distance(end) / STEP).ceil().max(1.0) as usize;
        (0..=count).map(move |index| start.lerp(end, index as f64 / count as f64))
    });
    places.map(|place| (place, aim.offset(place))).collect()
}

/// `heights` are those of the surfaces that can be clicked, the highest first.
fn pick_outline(
    aim: &Aim,
    outline: &[[f64; 2]],
    heights: &[f64],
    hits: &mut Vec<Hit>,
    element: ElementId,
) {
    let touched = heights.iter().find_map(|&height| {
        let ground = aim.at_height(height)?;
        is_inside(outline, ground).then(|| world(ground, height))
    });
    hits.extend(touched.map(|position| Hit {
        element,
        position,
        offset: 0.0,
    }));
}

/// Where a line of sight meets the ground. `at_height` is where it crosses a horizontal plane, and the
/// search starts at the height `start`.
pub fn place_on_ground(
    start: f64,
    at_height: impl Fn(f64) -> Option<DVec2>,
    ground: impl Fn(DVec2) -> f64,
) -> Option<DVec2> {
    let mut height = start;
    let mut place = at_height(height)?;
    // The ground is almost flat: a few corrections are enough, except along the side of a bank.
    for _ in 0..4 {
        let found = ground(place);
        if (found - height).abs() < GROUND_TOLERANCE {
            return Some(place);
        }
        height = found;
        place = at_height(height)?;
    }
    let is_below = |height: f64| at_height(height).filter(|&place| ground(place) >= height);
    let steps = (-SEARCHED_STEPS..=SEARCHED_STEPS).map(|step| height - f64::from(step));
    let Some(mut low) = steps.into_iter().find(|&height| is_below(height).is_some()) else {
        return Some(place);
    };
    let mut high = low + 1.0;
    for _ in 0..7 {
        let middle = f64::midpoint(low, high);
        if is_below(middle).is_some() {
            low = middle;
        } else {
            high = middle;
        }
    }
    at_height(low)
}

/// Like `ground_height`, with the earthworks of the track, as the 3D view shows it.
pub fn shown_ground_height(content: &RouteContent, layers: &Layers, position: DVec2) -> f64 {
    layers
        .shown_ground_height(position)
        .unwrap_or_else(|| nearest_rail_height(content, position))
}

/// The best guess where no source gives the ground is the height of the nearest track.
pub fn ground_height(content: &RouteContent, layers: &Layers, position: DVec2) -> f64 {
    layers
        .ground_height(position)
        .unwrap_or_else(|| nearest_rail_height(content, position))
}

fn nearest_rail_height(content: &RouteContent, position: DVec2) -> f64 {
    content
        .track
        .segments
        .iter()
        .map(|segment| segment.start)
        .min_by(|first, second| {
            let distance =
                |start: &StartPose| position.distance_squared(DVec2::new(start.east, start.north));
            distance(first).total_cmp(&distance(second))
        })
        .map_or(0.0, |start| start.height)
}

/// Seen from above.
fn platform_outline(survey: &Survey, platform: &Platform) -> Vec<[f64; 2]> {
    let sign = match platform.side {
        Side::Left => 1.0,
        Side::Right => -1.0,
    };
    let edge = |offset: f64| {
        survey
            .samples(
                platform.segment,
                platform.start_distance,
                platform.end_distance,
                SEARCH_STEP,
            )
            .map(move |sample| {
                let pose = sample.pose;
                plan(pose.position + pose.orientation * DVec3::X * (sign * offset)).to_array()
            })
            .collect::<Vec<_>>()
    };
    let mut outline = edge(PLATFORM_EDGES.0);
    outline.extend(edge(PLATFORM_EDGES.1).into_iter().rev());
    outline
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_is_found_below_the_last_guess_on_a_steep_bank() {
        // The guesses jump from one side of the bank to the other, and end 10 m above the ground.
        let bank = |place: DVec2| (-2.0 * place.x).clamp(-10.0, 10.0);
        let place = place_on_ground(1.0, |height| Some(DVec2::new(height, 0.0)), bank);
        assert!(place.is_some_and(|place| place.x.abs() < 0.01), "{place:?}");
    }
}
