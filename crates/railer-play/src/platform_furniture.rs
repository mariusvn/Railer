//! Furniture of the platforms: lamp posts, signs, benches and so on. Placed by rule from the platform
//! alone, so that the editor and the game show the same.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::{DVec2, DVec3, Mat4, Quat, Vec3, dvec3};
use railer_sim::format::scenery::{GeneratedBuilding, SceneryFile};
use railer_sim::format::track::{Platform, PlatformId};
use railer_sim::track::Track;

use crate::scenery_objects::{ObjectShape, ObjectShapes, add_solids_near, object_instance};
use crate::sign_painter::{STATION_COLORS, SignPainter};
use railer_renderer::scene::{InstanceLight, ModelId, ModelInstance};
use railer_renderer::{ModelData, ModelSink};
use railer_scenery::platform_mesh::{
    KERB_WIDTH, LINE_END, Section, TrackChords, island_middle, section_at,
};
use railer_scenery::processor_cores::map_in_parallel;

/// Apart from the instances of trains and of placed objects.
const FURNITURE_INSTANCES: u64 = 0xFFFE << 48;

/// Metres between two lamp posts, before it is rounded to share the platform evenly.
const LAMP_SPACING: f64 = 25.0;
const LEAST_SHELTERED_LENGTH: f64 = 100.0;
const LEAST_CLOCK_LENGTH: f64 = 60.0;
/// Below this many lamp posts, the benches stand beside the signs.
const LAMPS_OF_A_LONG_PLATFORM: usize = 4;

/// Metres from the edge to the front of the furniture.
const FREE_STRIP: f64 = LINE_END + 0.1;
const BACK_MARGIN: f64 = KERB_WIDTH + 0.03;
/// Between two pieces, and around them.
const SPACING: f64 = 0.3;
/// Metres along the platform that a piece can move to avoid something. Farther, it is left out.
const LARGEST_MOVE: f64 = 5.0;
const MOVE_STEP: f64 = 0.5;
/// Metres above the platform. Lower, it is the floor of a building or a step.
const LOWEST_OBSTACLE: f64 = 0.15;
const HEADROOM: f64 = 2.0;
/// Half of the way kept free from the edge to each piece: none ends up behind a wall.
const HALF_WAY: f64 = 0.3;
/// Metres above the platform between which something is taken for a roof.
const ROOF_HEIGHTS: [f64; 2] = [2.2, 12.0];
/// Metres behind the platform where a shelter still serves it.
const ROOF_REACH: f64 = 2.0;
/// Of what is kept free around the foot of a signal. Lower than a roof.
const SIGNAL_HALF_WIDTH: f64 = 0.6;
const SIGNAL_HEIGHT: f64 = 2.1;
/// Metres of platform searched at once for a roof.
const ROOF_STEP: f64 = 5.0;
/// Metres around a platform where an object can stand on it.
const REACH: f64 = 6.0;
/// Of the walls of a generated building near a platform, on each side of its surface. Their ground is
/// not known yet when the furniture is placed.
const WALL_REACH: f64 = 12.0;

/// Pixels in one metre of a sign.
const SIGN_RESOLUTION: f64 = 800.0;
/// Just in front of both faces of the sign frame: assets/cad/vic_mireval_station/REFERENCES.md.
const NAME_PLATE: [Vec3; 2] = [Vec3::new(-0.72, 2.58, -0.064), Vec3::new(0.72, 2.92, 0.064)];
/// Fixed to a lamp post, across the platform. X goes away from the post.
const TRACK_PLATE: [Vec3; 2] = [Vec3::new(0.05, 2.5, -0.015), Vec3::new(0.5, 2.95, 0.015)];

pub(crate) type Triangle = [DVec3; 3];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Piece {
    Shelter,
    LampPost,
    NameSign,
    Clock,
    TicketMachine,
    Bench,
    Bin,
}

/// All those that can stand on a platform.
pub fn model_names() -> impl Iterator<Item = &'static str> {
    [
        Piece::Shelter,
        Piece::LampPost,
        Piece::NameSign,
        Piece::Clock,
        Piece::TicketMachine,
        Piece::Bench,
        Piece::Bin,
    ]
    .into_iter()
    .map(Piece::model)
}

/// Metres from the origin of the model, which is on the ground.
struct PieceSize {
    half_length: f64,
    back: f64,
    front: f64,
    height: f64,
    /// Above the heads: the lamp and the roof. From the back to the front.
    overhang: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedPiece {
    platform: PlatformId,
    piece: Piece,
    /// On the platform.
    position: DVec3,
    /// Around Y, in radians. The front of the piece, its Z axis, looks at the track.
    turn: f64,
    has_track_plate: bool,
}

/// What the renderer shows, and the signs already painted.
#[derive(Default)]
pub struct PlatformFurniture {
    pub instances: Vec<ModelInstance>,
    /// Of the pieces, each model once.
    shapes: Vec<Arc<ObjectShape>>,
    painter: Option<SignPainter>,
    /// By text and by width in millimetres. Nothing for those that failed.
    plates: BTreeMap<(String, u32), Option<ModelId>>,
}

impl Piece {
    /// Sizes of assets/cad/vic_mireval_station/platform_furniture.py.
    fn seats(self) -> Option<PieceSeats> {
        match self {
            Self::Bench => Some(PieceSeats {
                across: &[-0.45, 0.45],
                forward: 0.0,
                height: 0.45,
            }),
            Self::Shelter => Some(PieceSeats {
                across: &[-1.3, -0.65, 0.0, 0.65, 1.3],
                forward: -0.62,
                height: 0.45,
            }),
            _ => None,
        }
    }

    fn model(self) -> &'static str {
        match self {
            Self::Shelter => "structures/platform_furniture_glass_shelter",
            Self::LampPost => "structures/platform_furniture_lamp_post",
            Self::NameSign => "structures/platform_furniture_sign_frame",
            Self::Clock => "structures/platform_furniture_clock",
            Self::TicketMachine => "structures/platform_furniture_ticket_machine",
            Self::Bench => "structures/platform_furniture_bench",
            Self::Bin => "structures/platform_furniture_bin",
        }
    }

    fn size(self) -> PieceSize {
        let size = |half_length: f64, depth: f64, height: f64| PieceSize {
            half_length,
            back: depth,
            front: depth,
            height,
            overhang: [depth, depth],
        };
        match self {
            Self::Shelter => PieceSize {
                overhang: [1.35, 1.55],
                ..size(2.4, 1.04, 2.55)
            },
            Self::LampPost => PieceSize {
                overhang: [0.15, 0.62],
                ..size(0.15, 0.15, 5.05)
            },
            Self::NameSign => size(0.75, 0.13, 2.95),
            Self::Clock => size(0.35, 0.15, 3.5),
            Self::TicketMachine => size(0.32, 0.30, 1.9),
            Self::Bench => size(0.8, 0.25, 0.65),
            Self::Bin => size(0.27, 0.27, 0.95),
        }
    }
}

impl PlatformFurniture {
    /// For another part of the same network: empty, but with the models already read.
    pub fn with_same_models(&self) -> Self {
        Self {
            shapes: self.shapes.clone(),
            plates: self.plates.clone(),
            ..Self::default()
        }
    }

    /// `pieces` has a list for each platform of the track.
    pub fn show(
        &mut self,
        track: &Track,
        pieces: &[Vec<PlacedPiece>],
        shapes: &mut ObjectShapes,
        models: &mut impl ModelSink,
    ) {
        self.instances.clear();
        for (platform, pieces) in track.platforms().iter().zip(pieces) {
            let mut instances = Vec::new();
            for placed in pieces {
                let Some(shape) = shapes.load(placed.piece.model(), models) else {
                    continue;
                };
                if self.shapes.iter().all(|known| known.model != shape.model) {
                    self.shapes.push(Arc::clone(&shape));
                }
                instances.push(ModelInstance {
                    light: InstanceLight {
                        night_lamps: shape.night_lamps.clone(),
                        ..InstanceLight::default()
                    },
                    ..placed.instance(shape.model, 0.0)
                });
                if placed.piece == Piece::NameSign {
                    let plate = self.plate(&platform.station, NAME_PLATE, models);
                    instances.extend(plate.map(|plate| placed.instance(plate, 0.0)));
                }
                if placed.has_track_plate {
                    let plate = self.plate(&platform.track, TRACK_PLATE, models);
                    let across = -std::f64::consts::FRAC_PI_2;
                    instances.extend(plate.map(|plate| placed.instance(plate, across)));
                }
            }
            for (index, instance) in instances.iter_mut().enumerate() {
                instance.instance_id =
                    FURNITURE_INSTANCES | (u64::from(platform.id.0) << 16) | index as u64;
            }
            self.instances.append(&mut instances);
        }
    }

    /// Adds the triangles of the pieces within `reach` metres of a place, in the world.
    pub fn add_solids_near(&self, place: DVec3, reach: f64, solids: &mut Vec<[DVec3; 3]>) {
        for instance in &self.instances {
            let has_model = |shape: &&Arc<ObjectShape>| shape.model == instance.model;
            if let Some(shape) = self.shapes.iter().find(has_model) {
                add_solids_near(shape, instance, place, reach, solids);
            }
        }
    }

    fn plate(
        &mut self,
        text: &str,
        [low, high]: [Vec3; 2],
        models: &mut impl ModelSink,
    ) -> Option<ModelId> {
        let size = (high - low).as_dvec3();
        let key = (text.to_owned(), (size.x * 1000.0).round() as u32);
        if let Some(plate) = self.plates.get(&key) {
            return *plate;
        }
        let pixels = [size.x, size.y].map(|metres| (metres * SIGN_RESOLUTION).round() as usize);
        let painter = self.painter.get_or_insert_with(SignPainter::new);
        let identifier = format!("platform sign {}: {text}", key.1);
        let model = ModelData::plate(
            &identifier,
            painter.paint(text, pixels, &STATION_COLORS),
            low,
            high,
        );
        let plate = models
            .add(model)
            .inspect_err(|error| log::warn!("{identifier}: {error:#}"))
            .ok();
        self.plates.insert(key, plate);
        plate
    }
}

/// Where someone can sit, in the axes of a piece, whose Z axis looks at the track.
struct PieceSeats {
    /// Metres along the piece.
    across: &'static [f64],
    forward: f64,
    height: f64,
}

/// On the platform: the cushion, then the radians around Y of who sits there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FurnitureSeat {
    pub position: DVec3,
    pub heading: f64,
    /// Metres from the cushion to where its user stands up, in front of the piece.
    pub reach: f64,
}

impl PlacedPiece {
    /// Those of the benches and of the shelters.
    pub(crate) fn seats(&self) -> Vec<FurnitureSeat> {
        let Some(seats) = self.piece.seats() else {
            return Vec::new();
        };
        let front = DVec3::new(self.turn.sin(), 0.0, self.turn.cos());
        let along = DVec3::new(front.z, 0.0, -front.x);
        let reach = self.piece.size().front + 0.45 - seats.forward;
        seats
            .across
            .iter()
            .map(|across| FurnitureSeat {
                position: self.position
                    + along * *across
                    + front * seats.forward
                    + DVec3::Y * seats.height,
                heading: self.turn,
                reach,
            })
            .collect()
    }

    /// Its middle on the platform, then metres on each side of it along the platform and across.
    pub(crate) fn footprint(&self) -> (DVec3, [f64; 2]) {
        let size = self.piece.size();
        (self.position, [size.half_length, size.back.max(size.front)])
    }

    fn instance(&self, model: ModelId, added_turn: f64) -> ModelInstance {
        ModelInstance {
            instance_id: FURNITURE_INSTANCES,
            model,
            node: None,
            position: self.position,
            orientation: Quat::from_rotation_y((self.turn + added_turn) as f32),
            scale: Vec3::ONE,
            light: InstanceLight::default(),
        }
    }
}

/// Around the footprint of each building: its lowest x and z in the world, then its highest ones.
pub struct BuildingAreas(Vec<[DVec2; 2]>);

impl BuildingAreas {
    pub fn new(scenery: &SceneryFile) -> Self {
        let area = |building: &Arc<GeneratedBuilding>| {
            let corners = || corners_of(building);
            [
                corners().fold(DVec2::INFINITY, DVec2::min),
                corners().fold(DVec2::NEG_INFINITY, DVec2::max),
            ]
        };
        Self(scenery.buildings.iter().map(area).collect())
    }
}

/// As x and z in the world.
fn corners_of(building: &GeneratedBuilding) -> impl Iterator<Item = DVec2> + Clone {
    let corners = building.footprint.iter();
    corners.map(|[east, north]| DVec2::new(*east, -*north))
}

/// A list for each platform of the track. Like `place_pieces`, on several threads.
pub fn place_all_pieces(
    track: &Track,
    chords: &TrackChords,
    scenery: &SceneryFile,
    shapes: &ObjectShapes,
    signal_feet: &[DVec3],
) -> Vec<Vec<PlacedPiece>> {
    let areas = BuildingAreas::new(scenery);
    map_in_parallel(track.platforms(), |platform| {
        place_pieces(
            track,
            chords,
            platform,
            scenery,
            &areas,
            shapes,
            signal_feet,
        )
    })
}

/// Any thread can do it. The shapes of the placed objects must be loaded: the others are not avoided.
/// `chords` and `signal_feet` are those of the whole track, and `areas` those of the whole scenery.
pub fn place_pieces(
    track: &Track,
    chords: &TrackChords,
    platform: &Platform,
    scenery: &SceneryFile,
    areas: &BuildingAreas,
    shapes: &ObjectShapes,
    signal_feet: &[DVec3],
) -> Vec<PlacedPiece> {
    let mut obstacles = list_obstacles(track, chords, platform, scenery, areas, shapes);
    obstacles.extend(signal_feet.iter().flat_map(|foot| signal_box(*foot)));
    furnish(track, chords, platform, &obstacles)
}

/// The pieces and their places, in metres from the middle of the platform. Both halves mirror each
/// other, except for what is there only once. The first ones have priority.
fn wanted_pieces(length: f64, needs_shelter: bool, sells_tickets: bool) -> Vec<(Piece, f64)> {
    let lamp_count = (length / LAMP_SPACING).round().max(1.0) as usize;
    let spacing = length / lamp_count as f64;
    let from_middle = |steps: f64| (steps - (lamp_count as f64 - 1.0) / 2.0) * spacing;

    let mut pieces = Vec::new();
    if needs_shelter && length >= LEAST_SHELTERED_LENGTH {
        pieces.push((Piece::Shelter, 7.0));
    }
    pieces.extend((0..lamp_count).map(|lamp| (Piece::LampPost, from_middle(lamp as f64))));
    if length >= LEAST_CLOCK_LENGTH {
        pieces.push((Piece::Clock, -2.4));
    }
    if sells_tickets {
        pieces.push((Piece::TicketMachine, 3.0));
    }
    if lamp_count == 1 {
        pieces.push((Piece::NameSign, length / 4.0));
        pieces.push((Piece::Bench, -length / 4.0));
    }
    // Between two lamp posts: a sign or a bench in turn.
    for bay in 1..lamp_count {
        let middle = from_middle(bay as f64 - 0.5);
        let side = if middle < -0.01 { -1.0 } else { 1.0 };
        let has_sign = rank_from_middle(middle, spacing).is_multiple_of(2);
        if has_sign {
            pieces.push((Piece::NameSign, middle));
        }
        if !has_sign || lamp_count < LAMPS_OF_A_LONG_PLATFORM {
            let bench = middle + if has_sign { side * 2.4 } else { 0.0 };
            pieces.push((Piece::Bench, bench));
            pieces.push((Piece::Bin, bench + side * 1.5));
        }
    }
    pieces
}

/// 0 for the nearest to the middle on each side, then 1, whether one stands in the middle or not.
fn rank_from_middle(offset: f64, spacing: f64) -> usize {
    (offset.abs() / spacing + 0.25) as usize
}

/// `obstacles` are those near this platform, in the world.
fn furnish(
    track: &Track,
    chords: &TrackChords,
    platform: &Platform,
    obstacles: &[Triangle],
) -> Vec<PlacedPiece> {
    let Some(segment) = track
        .segment(platform.segment)
        .filter(|_| platform.is_furnished)
    else {
        return Vec::new();
    };
    // Both sides of an island are furnished back to back, whatever their ends.
    let middle = track
        .platforms()
        .iter()
        .filter(|other| other.id < platform.id && other.is_furnished)
        .find_map(|other| island_middle(track, chords, other, platform))
        .unwrap_or_else(|| f64::midpoint(platform.start_distance, platform.end_distance));
    let half_length = (middle - platform.start_distance).min(platform.end_distance - middle);
    let sections_at = |offset: f64| section_at(track, chords, platform, segment, middle + offset);

    let is_first_of_station = !track.platforms().iter().any(|other| {
        other.id < platform.id && other.is_furnished && other.station == platform.station
    });
    let is_sheltered = (0..=(2.0 * half_length / ROOF_STEP) as usize).any(|step| {
        let section = sections_at(step as f64 * ROOF_STEP - half_length);
        has_obstacle(
            &section,
            obstacles,
            dvec3(-ROOF_STEP / 2.0, ROOF_HEIGHTS[0], FREE_STRIP),
            dvec3(ROOF_STEP / 2.0, ROOF_HEIGHTS[1], section.width + ROOF_REACH),
        )
    });

    let lamp_count = (2.0 * half_length / LAMP_SPACING).round().max(1.0);
    let lamp_spacing = 2.0 * half_length / lamp_count;
    let mut taken: Vec<(f64, f64)> = Vec::new();
    let mut placed = Vec::new();
    for (piece, wanted) in wanted_pieces(2.0 * half_length, !is_sheltered, is_first_of_station) {
        let size = piece.size();
        let side = if wanted < -0.01 { -1.0 } else { 1.0 };
        let step_count = (LARGEST_MOVE / MOVE_STEP) as i32;
        let moves = (0..=step_count).flat_map(|step| {
            let distance = f64::from(step) * MOVE_STEP * side;
            [distance, -distance]
        });
        let place = moves.map(|change| wanted + change).find_map(|offset| {
            let is_on_platform = offset.abs() + size.half_length <= half_length;
            let is_free = taken.iter().all(|(other, other_half_length)| {
                (offset - other).abs() >= size.half_length + other_half_length + SPACING
            });
            if !is_on_platform || !is_free {
                return None;
            }
            let section = sections_at(offset);
            let across = place_for(&section, &size, obstacles)?;
            Some((offset, section, across))
        });
        let Some((offset, section, across)) = place else {
            continue;
        };
        taken.push((offset, size.half_length));
        placed.push(PlacedPiece {
            platform: platform.id,
            piece,
            position: section.edge + section.outward * across,
            turn: (-section.outward.x).atan2(-section.outward.z),
            has_track_plate: piece == Piece::LampPost
                && rank_from_middle(wanted, lamp_spacing).is_multiple_of(2),
        });
    }
    placed
}

/// Metres from the edge to a piece at the back of the platform. Nothing when it has no room.
fn place_for(section: &Section, size: &PieceSize, obstacles: &[Triangle]) -> Option<f64> {
    let across = section.width - BACK_MARGIN - size.back;
    if across - size.front < FREE_STRIP {
        return None;
    }
    let [back, front] = size.overhang;
    let around = size.half_length + SPACING / 2.0;
    let is_blocked = has_obstacle(
        section,
        obstacles,
        dvec3(-around, LOWEST_OBSTACLE, across - front - SPACING / 2.0),
        dvec3(around, size.height, across + back),
    ) || has_obstacle(
        section,
        obstacles,
        dvec3(-HALF_WAY, LOWEST_OBSTACLE, 0.0),
        dvec3(HALF_WAY, HEADROOM, across),
    );
    (!is_blocked).then_some(across)
}

/// In a box, from the top of the edge: along the platform, up, then away from the track.
fn has_obstacle(section: &Section, obstacles: &[Triangle], low: DVec3, high: DVec3) -> bool {
    let along = DVec3::Y.cross(section.outward);
    let reach = low.abs().max(high.abs()).length();
    obstacles.iter().any(|triangle| {
        is_near_box(triangle, section.edge - reach, section.edge + reach)
            && enters_box(
                triangle.map(|corner| {
                    let offset = corner - section.edge;
                    dvec3(offset.dot(along), offset.y, offset.dot(section.outward))
                }),
                low,
                high,
            )
    })
}

/// Only compares the box around the triangle.
fn is_near_box([first, second, third]: &Triangle, low: DVec3, high: DVec3) -> bool {
    first.max(*second).max(*third).cmpge(low).all()
        && first.min(*second).min(*third).cmple(high).all()
}

/// Cuts away what is outside each face of the box: something is left when the triangle enters it.
pub(crate) fn enters_box(triangle: Triangle, low: DVec3, high: DVec3) -> bool {
    if !is_near_box(&triangle, low, high) {
        return false;
    }
    let mut polygon = triangle.to_vec();
    for axis in 0..3 {
        for (limit, direction) in [(low[axis], 1.0), (high[axis], -1.0)] {
            let depth = |corner: DVec3| (corner[axis] - limit) * direction;
            let mut kept = Vec::with_capacity(polygon.len() + 1);
            for (index, &corner) in polygon.iter().enumerate() {
                let next = polygon[(index + 1) % polygon.len()];
                let (here, there) = (depth(corner), depth(next));
                if here >= 0.0 {
                    kept.push(corner);
                }
                if (here >= 0.0) != (there >= 0.0) {
                    kept.push(corner.lerp(next, here / (here - there)));
                }
            }
            polygon = kept;
        }
    }
    !polygon.is_empty()
}

/// Two crossed walls around the mast of a signal.
pub(crate) fn signal_box(foot: DVec3) -> [Triangle; 4] {
    let wall = |across: DVec3| {
        let [low, high] = [-1.0, 1.0].map(|side| foot + across * side * SIGNAL_HALF_WIDTH);
        let up = DVec3::Y * SIGNAL_HEIGHT;
        [[low, high, high + up], [low, high + up, low + up]]
    };
    let [[first, second], [third, fourth]] = [wall(DVec3::X), wall(DVec3::Z)];
    [first, second, third, fourth]
}

/// The placed models and the walls of the generated buildings around a platform.
pub(crate) fn list_obstacles(
    track: &Track,
    chords: &TrackChords,
    platform: &Platform,
    scenery: &SceneryFile,
    areas: &BuildingAreas,
    shapes: &ObjectShapes,
) -> Vec<Triangle> {
    let Some(segment) = track
        .segment(platform.segment)
        .filter(|_| platform.is_furnished)
    else {
        return Vec::new();
    };
    let length = platform.end_distance - platform.start_distance;
    let step_count = (length / ROOF_STEP).ceil().max(1.0) as usize;
    let corners: Vec<DVec3> = (0..=step_count)
        .flat_map(|step| {
            let distance = platform.start_distance + length * step as f64 / step_count as f64;
            let section = section_at(track, chords, platform, segment, distance);
            [section.edge, section.edge + section.outward * section.width]
        })
        .collect();
    let low = corners.iter().copied().fold(DVec3::INFINITY, DVec3::min) - REACH;
    let high = corners
        .iter()
        .copied()
        .fold(DVec3::NEG_INFINITY, DVec3::max)
        + dvec3(REACH, ROOF_HEIGHTS[1], REACH);
    let touches = |first: DVec3, last: DVec3| last.cmpge(low).all() && first.cmple(high).all();

    let mut obstacles = Vec::new();
    for object in &scenery.objects {
        let Some(shape) = shapes.get(&object.model) else {
            continue;
        };
        // shortcut: an object that follows the terrain is taken to stand at the level of the rails,
        // since the ground is not loaded yet. Wait for it when such objects stand on platforms.
        let rail_height = corners[0].y - platform.height;
        let instance = object_instance(object, shape, |_| rail_height);
        let reach = DVec3::new(shape.radius, f64::INFINITY, shape.radius);
        if !touches(instance.position - reach, instance.position + reach) {
            continue;
        }
        let turn = Mat4::from_quat(instance.orientation);
        let triangles = shape.triangles.iter().map(|triangle| {
            triangle.map(|corner| instance.position + turn.transform_point3(corner).as_dvec3())
        });
        obstacles.extend(triangles.filter(|triangle| is_near_box(triangle, low, high)));
    }
    for (building, [first, last]) in scenery.buildings.iter().zip(&areas.0) {
        let footprint = || corners_of(building);
        if !touches(
            dvec3(first.x, low.y, first.y),
            dvec3(last.x, high.y, last.y),
        ) {
            continue;
        }
        let bottom = low.y - WALL_REACH;
        let top = high.y + WALL_REACH;
        for (start, end) in footprint().zip(footprint().cycle().skip(1)) {
            let [start_low, end_low, end_high, start_high] =
                [(start, bottom), (end, bottom), (end, top), (start, top)]
                    .map(|(corner, height)| dvec3(corner.x, height, corner.y));
            obstacles.push([start_low, end_low, end_high]);
            obstacles.push([start_low, end_high, start_high]);
        }
    }
    obstacles
}

#[cfg(test)]
mod tests {
    use super::*;
    use railer_scenery::terrain::test_support::test_route;

    /// The first platform runs north from (0, 120) to (0, 280), on the left of its track.
    fn places(track: &Track, obstacles: &[Triangle]) -> Vec<(Piece, DVec2)> {
        let platform = &track.platforms()[0];
        furnish(track, &TrackChords::new(track), platform, obstacles)
            .into_iter()
            .map(|placed| {
                assert!((placed.position.y - 0.55).abs() < 1e-9);
                let front = Quat::from_rotation_y(placed.turn as f32) * Vec3::Z;
                assert!(front.distance(Vec3::X) < 1e-5);
                let across = -placed.position.x - 1.70;
                (placed.piece, DVec2::new(-placed.position.z, across))
            })
            .collect()
    }

    #[test]
    fn furniture_is_regular_repeatable_and_leaves_the_edge_free() {
        let (mut file, track, _) = test_route();
        let pieces = places(&track, &[]);
        assert_eq!(pieces, places(&track, &[]));
        for wanted in [
            Piece::Shelter,
            Piece::NameSign,
            Piece::Clock,
            Piece::TicketMachine,
            Piece::Bench,
            Piece::Bin,
        ] {
            assert!(
                pieces.iter().any(|(piece, _)| *piece == wanted),
                "{wanted:?}"
            );
        }
        let lamps: Vec<f64> = pieces
            .iter()
            .filter(|(piece, _)| *piece == Piece::LampPost)
            .map(|(_, place)| place.x)
            .collect();
        assert_eq!(lamps.len(), 6);
        for pair in lamps.windows(2) {
            assert!((pair[1] - pair[0] - 160.0 / 6.0).abs() < 1e-6, "{lamps:?}");
        }
        for (index, (piece, place)) in pieces.iter().enumerate() {
            let size = piece.size();
            assert!(place.y - size.front > LINE_END, "{piece:?}");
            assert!(
                (120.0 + size.half_length..=280.0 - size.half_length).contains(&place.x),
                "{piece:?}"
            );
            for (other, other_place) in &pieces[index + 1..] {
                let gap = (place.x - other_place.x).abs();
                assert!(
                    gap > size.half_length + other.size().half_length,
                    "{piece:?} {other:?}"
                );
            }
        }

        file.platforms[0].is_furnished = false;
        assert!(places(&Track::new(&file).unwrap(), &[]).is_empty());
    }

    #[test]
    fn furniture_makes_room_for_what_already_stands_there() {
        let (_, track, _) = test_route();
        // A small house around the place of a lamp post, across the back of the platform.
        let lamp = 200.0 + 160.0 / 12.0;
        let (first, last) = (lamp - 1.0, lamp + 1.5);
        let wall = |[start_x, start_north]: [f64; 2], [end_x, end_north]: [f64; 2]| {
            let corner = |x: f64, north: f64, height: f64| dvec3(x, height, -north);
            [
                [
                    corner(start_x, start_north, 0.0),
                    corner(end_x, end_north, 0.0),
                    corner(end_x, end_north, 4.0),
                ],
                [
                    corner(start_x, start_north, 0.0),
                    corner(end_x, end_north, 4.0),
                    corner(start_x, start_north, 4.0),
                ],
            ]
        };
        let (front, back) = (-3.5, -8.0);
        let house = [
            wall([front, first], [front, last]),
            wall([front, last], [back, last]),
            wall([back, last], [back, first]),
            wall([back, first], [front, first]),
        ]
        .concat();
        let pieces = places(&track, &house);
        // Its roof shelters the passengers.
        assert!(pieces.iter().all(|(piece, _)| *piece != Piece::Shelter));
        let lamps = pieces.iter().filter(|(piece, _)| *piece == Piece::LampPost);
        assert_eq!(lamps.count(), 6);
        for (piece, place) in &pieces {
            let reach = piece.size().half_length;
            assert!(
                place.x + reach < first || place.x - reach > last,
                "{piece:?} at {place}"
            );
        }
    }
}
