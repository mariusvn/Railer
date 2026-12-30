//! Structures in the editor: where they are missing, how they fit the roads and the tracks, and what the
//! handles of the map change.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use glam::{DVec2, DVec3};
use railer_scenery::structures::Level;
use railer_scenery::structures::fitting::tunnel::{TunnelJoint, joints_of};
use railer_scenery::structures::fitting::{Fitted, FittedKind, Fitter, natural_ground};
use railer_scenery::structures::way::{Way, pier_limits, pier_way};
use railer_scenery::terrain::{TerrainFolder, terrain_directory};
use railer_sim::format::scenery::{ObjectHeight, PlacedObject, SceneryFile, SceneryId};
use railer_sim::format::structure::{
    Bridge, BridgeStyle, Carried, LevelCrossing, Pier, PierKind, Structure, Tunnel, TunnelPortal,
    TunnelSize, path_length,
};
use railer_sim::format::track::TrackFile;

use super::Editor;
use super::commands::EditCommand;

/// Metres. The least of a deck, of its half width and of a road.
const SHORTEST_DECK: f64 = 1.0;
const NARROWEST_HALF: f64 = 0.8;
const STEEPEST_SKEW: f64 = 70.0;
const NARROWEST_TUNNEL: f64 = 2.0;
const SHORTEST_LINING: f64 = 2.0;
/// The handle of an end is this far beyond it, clear of those of its size.
const END_HANDLE_DISTANCE: f64 = 3.0;
/// Under a deck, for the wires: 5.5 m of the contact wire, and the other one just above.
pub const WIRE_CLEARANCE: f64 = 5.75;

/// For one state of the track.
pub struct FoundStructures {
    pub fitter: Fitter,
    /// Whatever is already placed there.
    pub proposals: Vec<Fitted>,
}

/// Looks for the structures on another thread, only once something asks for them.
#[derive(Default)]
pub struct StructureFinder(Mutex<FinderState>);

#[derive(Default)]
struct FinderState {
    search: Option<Receiver<FoundStructures>>,
    /// Of the last search.
    file: Option<Arc<TrackFile>>,
    found: Option<Arc<FoundStructures>>,
}

impl Editor {
    /// Those of an older track while the search for this one goes on. Nothing the first time.
    pub fn found_structures(&self) -> Option<Arc<FoundStructures>> {
        let mut state = self
            .structure_finder
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(search) = &state.search {
            match search.try_recv() {
                Ok(found) => {
                    state.found = Some(Arc::new(found));
                    state.search = None;
                }
                Err(TryRecvError::Disconnected) => state.search = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        let track = &self.content().track;
        let is_known = state
            .file
            .as_ref()
            .is_some_and(|file| Arc::ptr_eq(file, track));
        if !is_known && state.search.is_none() {
            state.file = Some(Arc::clone(track));
            let (sender, receiver) = mpsc::channel();
            state.search = Some(receiver);
            let (file, survey) = (Arc::clone(track), Arc::clone(&self.survey));
            let folder = TerrainFolder {
                path: terrain_directory(&self.folder),
            };
            thread::spawn(move || {
                let roads = folder.read_paving().map(|paving| paving.all_roads());
                let roads = roads.unwrap_or_else(|error| {
                    log::warn!("structures are placed without the roads: {error:#}");
                    Vec::new()
                });
                let fitter = Fitter::new(file, survey, &roads, natural_ground(folder));
                let proposals = fitter.propose();
                // The editor may be closed.
                let _ = sender.send(FoundStructures { fitter, proposals });
            });
        }
        state.found.clone()
    }

    pub fn is_searching_structures(&self) -> bool {
        let state = self.structure_finder.0.lock();
        let state = state.unwrap_or_else(PoisonError::into_inner);
        state.search.is_some()
    }
}

pub fn kind_of(structure: &Structure) -> FittedKind {
    match structure {
        Structure::Bridge(Bridge {
            carries: Carried::Track,
            ..
        }) => FittedKind::BridgeUnder,
        Structure::Bridge(_) => FittedKind::BridgeOver,
        Structure::LevelCrossing(_) => FittedKind::LevelCrossing,
        Structure::RetainingWall(_) => FittedKind::RetainingWall,
        Structure::TunnelPortal(_) => FittedKind::TunnelPortal,
        Structure::Tunnel(_) => FittedKind::Tunnel,
    }
}

pub fn kind_title(kind: FittedKind) -> &'static str {
    match kind {
        FittedKind::BridgeUnder => "Bridge under the line",
        FittedKind::BridgeOver => "Bridge over the line",
        FittedKind::LevelCrossing => "Level crossing",
        FittedKind::RetainingWall => "Retaining wall",
        FittedKind::TunnelPortal => "Tunnel mouth",
        FittedKind::Tunnel => "Tunnel",
    }
}

/// What the author calls it.
pub fn structure_title(structure: &Structure) -> &'static str {
    match structure {
        Structure::Bridge(bridge) if bridge.is_away_from_line => "Road bridge",
        _ => kind_title(kind_of(structure)),
    }
}

/// The axes of a structure on the route.
#[derive(Clone, Copy)]
pub struct StructureAxes {
    pub origin: DVec3,
    forward: DVec3,
}

impl StructureAxes {
    /// `position` is east and north.
    pub fn new(position: [f64; 2], altitude: f64, heading_degrees: f64) -> Self {
        let (sine, cosine) = heading_degrees.to_radians().sin_cos();
        Self {
            origin: DVec3::new(position[0], altitude, -position[1]),
            forward: DVec3::new(sine, 0.0, -cosine),
        }
    }

    /// `ground` is the height under the object.
    pub fn of(object: &PlacedObject, ground: impl FnOnce(DVec2) -> f64) -> Self {
        let altitude = match object.height {
            ObjectHeight::Absolute { metres } => metres,
            ObjectHeight::AboveGround { metres } => {
                ground(DVec2::from_array(object.position)) + metres
            }
        };
        Self::new(object.position, altitude, object.heading_degrees)
    }

    pub fn heading_degrees(&self) -> f64 {
        let heading = self.forward.x.atan2(-self.forward.z);
        heading.to_degrees().rem_euclid(360.0)
    }

    /// From `[left, up, forward]`.
    pub fn world(&self, local: DVec3) -> DVec3 {
        self.origin
            + DVec3::Y.cross(self.forward) * local.x
            + DVec3::Y * local.y
            + self.forward * local.z
    }

    /// Of a place seen from above, as east and north.
    pub fn local(&self, place: DVec2) -> DVec2 {
        let offset = DVec3::new(place.x, 0.0, -place.y) - self.origin.with_y(0.0);
        DVec2::new(
            offset.dot(DVec3::Y.cross(self.forward)),
            offset.dot(self.forward),
        )
    }
}

/// What can be taken on the map. The first number is an end, the second one a side: 0 on the left.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StructureHandle {
    End(usize),
    Side(usize),
    Corner(usize, usize),
    /// Of a wall.
    Point(usize),
    /// The width of a tunnel at one of its points: the point, then the side. A mouth has two of them,
    /// at its face and at the end of its lining.
    Width(usize, usize),
    /// The middle of a tunnel at one of its points.
    Middle(usize),
    /// Of a bridge, along its deck.
    Pier(usize),
    /// Beyond an end of a road that crosses the line, on a bridge or not, which turns with it.
    Turn(usize),
    /// Of a road over the line, up and down.
    Height(RoadPart),
}

/// What goes up and down by itself in a road over the line. The road slopes evenly between two parts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoadPart {
    Start,
    /// Between the piers on both sides of the tracks.
    Middle,
    End,
}

pub const ROAD_PARTS: [RoadPart; 3] = [RoadPart::Start, RoadPart::Middle, RoadPart::End];

fn deck(bridge: &Bridge) -> Way {
    Way::new(&bridge.path, bridge.skew_degrees, Level::Full)
}

/// `[left, up, forward]` of the lines that show it on the map. Closed ones repeat their first point.
pub fn outlines(structure: &Structure) -> Vec<Vec<DVec3>> {
    match structure {
        Structure::Bridge(bridge) => {
            let way = deck(bridge);
            let stations = way.stations(0.0..way.length());
            let edge = |offset: f64| {
                let places = stations
                    .iter()
                    .map(|station| way.place(*station, offset, 0.0));
                places.collect::<Vec<_>>()
            };
            let mut outline = edge(bridge.left);
            outline.extend(edge(-bridge.right).into_iter().rev());
            outline.push(outline[0]);
            let mut lines = vec![outline];
            for pier in &bridge.piers {
                let ends = [bridge.left - 0.4, -bridge.right + 0.4];
                let limits = pier_limits(bridge, pier, &way, 1.0);
                let ends = [ends[0].min(limits[0]), ends[1].max(limits[1])];
                let (way, _) = pier_way(bridge, pier, &way);
                lines.push(ends.map(|end| way.place(pier.distance, end, 0.0)).to_vec());
            }
            lines
        }
        Structure::LevelCrossing(crossing) => {
            let half = crossing.road_width / 2.0;
            let [[low, first], [high, last]] = crossing.road_ends;
            let mut outline = vec![
                DVec3::new(half, low, first),
                DVec3::new(half, high, last),
                DVec3::new(-half, high, last),
                DVec3::new(-half, low, first),
            ];
            outline.push(outline[0]);
            let mut lines = vec![outline];
            if let Some([left, forward]) = crossing.hut {
                let corners = [
                    (1.2, 1.2),
                    (1.2, -1.2),
                    (-1.2, -1.2),
                    (-1.2, 1.2),
                    (1.2, 1.2),
                ];
                let corner = |(x, z)| DVec3::new(left + x, 0.0, forward + z);
                lines.push(corners.map(corner).to_vec());
            }
            lines
        }
        Structure::RetainingWall(wall) => {
            vec![wall.path.iter().copied().map(DVec3::from_array).collect()]
        }
        Structure::TunnelPortal(portal) => {
            let way = Way::new(&portal.path, [0.0; 2], Level::Full);
            let face = portal.width / 2.0;
            let stations = way.stations(0.0..way.length());
            let (opening, end) = (portal.opening(), portal.end_of_lining());
            let size_at = |distance: f64| opening.lerp(end, distance / way.length());
            let mut lining = tunnel_edge(&way, &stations, size_at, 0);
            lining.extend(tunnel_edge(&way, &stations, size_at, 1).into_iter().rev());
            vec![
                [face, -face]
                    .map(|offset| way.place(0.0, offset, 0.0))
                    .to_vec(),
                lining,
            ]
        }
        Structure::Tunnel(tunnel) => {
            let way = Way::new(&tunnel.path, [0.0; 2], Level::Full);
            let mut stations = way.stations(0.0..way.length());
            stations.extend(tunnel.points.iter().map(|point| point.distance));
            stations.sort_by(f64::total_cmp);
            let size_at = |distance: f64| tunnel.size_at(distance);
            let mut lines: Vec<Vec<DVec3>> = [0, 1]
                .map(|side| tunnel_edge(&way, &stations, size_at, side))
                .to_vec();
            for point in &tunnel.points {
                let place = |side| tunnel_side(&way, point.distance, point.size, side);
                lines.push([0, 1].map(place).to_vec());
            }
            lines
        }
    }
}

/// `side` is 0 on the left.
fn tunnel_side(way: &Way, distance: f64, size: TunnelSize, side: usize) -> DVec3 {
    let half = size.width / 2.0;
    let from_middle = if side == 0 { half } else { -half };
    way.place(distance, size.offset + from_middle, 0.0)
}

fn tunnel_edge(
    way: &Way,
    stations: &[f64],
    size_at: impl Fn(f64) -> TunnelSize,
    side: usize,
) -> Vec<DVec3> {
    let places = stations.iter();
    places
        .map(|distance| tunnel_side(way, *distance, size_at(*distance), side))
        .collect()
}

/// Of the size at one point of a tunnel, or of the lining of a mouth.
fn size_handles(
    way: &Way,
    index: usize,
    distance: f64,
    size: TunnelSize,
) -> [(StructureHandle, DVec3); 3] {
    let side = |side| {
        let place = tunnel_side(way, distance, size, side);
        (StructureHandle::Width(index, side), place)
    };
    let middle = way.place(distance, size.offset, 0.0);
    [side(0), side(1), (StructureHandle::Middle(index), middle)]
}

/// Its walls or its middle once a handle is at this offset from the path.
fn moved_size(size: TunnelSize, handle: StructureHandle, offset: f64) -> TunnelSize {
    match handle {
        StructureHandle::Width(_, side) => {
            let from_middle = if side == 0 {
                offset - size.offset
            } else {
                size.offset - offset
            };
            TunnelSize {
                width: (2.0 * from_middle).max(NARROWEST_TUNNEL),
                ..size
            }
        }
        _ => TunnelSize { offset, ..size },
    }
}

/// So that the face stays around its opening.
pub fn widen_face(portal: &mut TunnelPortal) {
    const LEAST_BORDER: f64 = 1.2;
    let opening = portal.opening();
    let least = opening.width + 2.0 * opening.offset.abs() + LEAST_BORDER;
    portal.width = portal.width.max(least);
    portal.height = portal.height.max(opening.height + LEAST_BORDER);
}

/// Where the tunnels of the route can be joined, but for one object.
pub fn joints(scenery: &SceneryFile, left_out: Option<SceneryId>) -> Vec<TunnelJoint> {
    let objects = scenery.objects.iter();
    objects
        .filter(|object| Some(object.id) != left_out)
        .flat_map(|object| joints_of(object))
        .collect()
}

fn world_path(axes: &StructureAxes, tunnel: &Tunnel) -> Vec<DVec3> {
    let points = tunnel.path.iter();
    points
        .map(|point| axes.world(DVec3::from_array(*point)))
        .collect()
}

/// A tunnel on its tracks again, or with one of its ends at a new place.
pub fn fitted_tunnel(
    fitter: &Fitter,
    scenery: &SceneryFile,
    object: SceneryId,
    (axes, tunnel): (&StructureAxes, &Tunnel),
    moved: Option<(usize, [f64; 2])>,
) -> Option<Fitted> {
    let joints = joints(scenery, Some(object));
    fitter.tunnel_again(&world_path(axes, tunnel), tunnel, moved, &joints)
}

/// What the end of a tunnel or of the lining of a mouth does once its handle is at `place`, as east and
/// north. Nothing for the other structures.
pub fn with_end_at(
    fitter: &Fitter,
    scenery: &SceneryFile,
    object: &PlacedObject,
    (axes, structure): (&StructureAxes, &Structure),
    end: usize,
    place: DVec2,
) -> Option<EditCommand> {
    match structure {
        Structure::Tunnel(tunnel) => {
            let way = Way::new(&tunnel.path, [0.0; 2], Level::Full);
            let distance = if end == 0 { 0.0 } else { way.length() };
            let outward = way.forward(distance) * if end == 0 { -1.0 } else { 1.0 };
            let outward = axes.world(outward) - axes.origin;
            let place = place - DVec2::new(outward.x, -outward.z) * END_HANDLE_DISTANCE;
            let moved = Some((end, place.to_array()));
            let fitted = fitted_tunnel(fitter, scenery, object.id, (axes, tunnel), moved)?;
            Some(EditCommand::ChangeStructure {
                object: object.id,
                structure: Box::new(fitted.structure),
                position: Some(fitted.position),
                altitude: Some(fitted.altitude),
                heading_degrees: Some(fitted.heading_degrees),
            })
        }
        Structure::TunnelPortal(portal) => {
            let way = Way::new(&portal.path, [0.0; 2], Level::Full);
            let place = axes.local(place);
            let [along, _] = way.locate(DVec3::new(place.x, 0.0, place.y));
            let length = along - END_HANDLE_DISTANCE;
            with_lining_length(fitter, object, portal, length)
        }
        _ => None,
    }
}

/// A road that goes towards another heading over the same tracks: the panels of a level crossing and the
/// piers of a bridge stay along them. Nothing when it would be almost parallel to them, or for what the
/// track carries or gives its heading.
pub fn with_heading(
    fitter: Option<&Fitter>,
    object: SceneryId,
    (axes, structure): (&StructureAxes, &Structure),
    heading_degrees: f64,
) -> Option<EditCommand> {
    let old_heading = axes.heading_degrees();
    match structure {
        Structure::LevelCrossing(crossing) => {
            let origin = axes.origin;
            let fitted = fitter?.turned_crossing(origin, old_heading, crossing, heading_degrees)?;
            Some(EditCommand::ChangeStructure {
                object,
                structure: Box::new(fitted.structure),
                position: Some(fitted.position),
                altitude: Some(fitted.altitude),
                heading_degrees: Some(fitted.heading_degrees),
            })
        }
        Structure::Bridge(bridge) if !matches!(bridge.carries, Carried::Track) => {
            let bridge = turned_bridge(bridge, heading_degrees - old_heading)?;
            Some(EditCommand::ChangeStructure {
                object,
                structure: Box::new(Structure::Bridge(bridge)),
                position: None,
                altitude: None,
                heading_degrees: Some(heading_degrees.rem_euclid(360.0)),
            })
        }
        _ => None,
    }
}

/// Whether it is a road that turns while something under it stays along the tracks.
pub fn turns_over_tracks(structure: &Structure) -> bool {
    match structure {
        Structure::LevelCrossing(_) => true,
        Structure::Bridge(bridge) => !matches!(bridge.carries, Carried::Track),
        _ => false,
    }
}

/// Of a pier, from square to the deck.
pub fn pier_skew(bridge: &Bridge, pier: &Pier) -> f64 {
    pier_way(bridge, pier, &deck(bridge)).1
}

/// Gives a pier its own angle. Its thickness is the one that was seen, which was measured along the deck.
pub fn set_pier_skew(bridge: &mut Bridge, index: usize, degrees: f64) {
    let Some(pier) = bridge.piers.get(index).copied() else {
        return;
    };
    let old = pier_skew(bridge, &pier);
    let pier = &mut bridge.piers[index];
    if pier.skew_degrees.is_none() && pier.kind == PierKind::Wall {
        pier.thickness *= old.to_radians().cos();
    }
    pier.skew_degrees = Some(degrees.clamp(-STEEPEST_SKEW, STEEPEST_SKEW));
}

/// The deck turns to the right around the origin, and each pier stays on its line on the ground.
fn turned_bridge(bridge: &Bridge, degrees: f64) -> Option<Bridge> {
    let (sine, cosine) = degrees.to_radians().sin_cos();
    // What stays in the world, as left and forward for the deck once it turned.
    let seen = |place: DVec3| {
        DVec2::new(
            place.x * cosine + place.z * sine,
            place.z * cosine - place.x * sine,
        )
    };
    let flat = |place: DVec3| DVec2::new(place.x, place.z);
    let old_deck = deck(bridge);
    let is_arched = matches!(bridge.style, BridgeStyle::Arches { .. });
    let mut turned = bridge.clone();
    if is_arched {
        // The vaults join the piers and both abutments, which turn together.
        for skew in &mut turned.skew_degrees {
            *skew -= degrees;
        }
    }
    for (index, pier) in bridge.piers.iter().enumerate() {
        let (way, _) = pier_way(bridge, pier, &old_deck);
        let [middle, aside] = [0.0, 1.0].map(|offset| way.place(pier.distance, offset, 0.0));
        let (line, along) = (seen(middle), seen(aside - middle).normalize());
        // Where the deck meets this line. More than one step where its path bends.
        let mut distance = pier.distance;
        for _ in 0..12 {
            let forward = flat(old_deck.forward(distance));
            let slope = forward.perp_dot(along);
            if slope.abs() < STEEPEST_SKEW.to_radians().cos() {
                return None;
            }
            let place = flat(old_deck.square_place(distance, 0.0, 0.0));
            distance -= (place - line).perp_dot(along) / slope;
        }
        let forward = old_deck.forward(distance);
        let across = along.dot(flat(DVec3::Y.cross(forward)));
        let skew = (along.dot(flat(forward)) / across).atan().to_degrees();
        if !is_arched {
            set_pier_skew(&mut turned, index, skew);
        }
        turned.piers[index].distance = distance;
    }
    let piers = &mut turned.piers;
    piers.sort_by(|first, second| first.distance.total_cmp(&second.distance));
    let is_possible = turned
        .skew_degrees
        .iter()
        .all(|skew| skew.abs() <= STEEPEST_SKEW);
    let is_possible = is_possible && Structure::Bridge(turned.clone()).validate().is_ok();
    is_possible.then_some(turned)
}

/// The heading that brings a handle of `Turn` to `place`, as east and north.
pub fn heading_towards(
    axes: &StructureAxes,
    structure: &Structure,
    end: usize,
    place: DVec2,
) -> Option<f64> {
    let pivot = match structure {
        Structure::LevelCrossing(crossing) => {
            let (first, last) = (crossing.tracks.first()?, crossing.tracks.last()?);
            DVec3::new(0.0, 0.0, first.forward.midpoint(last.forward))
        }
        _ => DVec3::ZERO,
    };
    let (_, handle) = handles(structure)
        .into_iter()
        .find(|(handle, _)| *handle == StructureHandle::Turn(end))?;
    let on_plan = |place: DVec3| DVec2::new(place.x, -place.z);
    let pivot = on_plan(axes.world(pivot));
    let bearing = |place: DVec2| {
        let away = place - pivot;
        (away.length() > 1.0).then(|| away.x.atan2(away.y).to_degrees())
    };
    let change = bearing(place)? - bearing(on_plan(axes.world(handle)))?;
    let heading = axes.heading_degrees() + change;
    Some(((heading * 10.0).round() / 10.0).rem_euclid(360.0))
}

/// How far the panels of a level crossing are from its rails, in metres. Its road can go anywhere.
pub fn crossing_misfit(
    fitter: &Fitter,
    axes: &StructureAxes,
    crossing: &LevelCrossing,
) -> Option<f64> {
    /// Metres from the middle of the road to where an angle is measured.
    const EDGE: f64 = 3.0;
    let heading = axes.heading_degrees();
    let fitted = fitter.turned_crossing(axes.origin, heading, crossing, heading)?;
    let Structure::LevelCrossing(wanted) = &fitted.structure else {
        return None;
    };
    let wanted_axes = StructureAxes::new(fitted.position, fitted.altitude, fitted.heading_degrees);
    let places = |axes: &StructureAxes, crossing: &LevelCrossing| {
        let places = crossing.tracks.iter().flat_map(|track| {
            let rise = track.skew_degrees.to_radians().tan();
            [-EDGE, EDGE]
                .map(|left| axes.world(DVec3::new(left, track.height, track.forward + left * rise)))
        });
        places.collect::<Vec<_>>()
    };
    let pairs = places(axes, crossing);
    let pairs = pairs.into_iter().zip(places(&wanted_axes, wanted));
    Some(
        pairs
            .map(|(now, wanted)| now.distance(wanted))
            .fold(0.0, f64::max),
    )
}

pub fn with_lining_length(
    fitter: &Fitter,
    object: &PlacedObject,
    portal: &TunnelPortal,
    length: f64,
) -> Option<EditCommand> {
    const LONGEST_LINING: f64 = 200.0;
    let length = length.clamp(SHORTEST_LINING, LONGEST_LINING);
    let portal = TunnelPortal {
        path: fitter.lining_path(object, length)?,
        ..portal.clone()
    };
    Some(EditCommand::ChangeStructure {
        object: object.id,
        structure: Box::new(Structure::TunnelPortal(portal)),
        position: None,
        altitude: None,
        heading_degrees: None,
    })
}

/// The farthest that a tunnel is from where its track wants it, in metres.
pub fn tunnel_misfit(axes: &StructureAxes, tunnel: &Tunnel, fitted: &Fitted) -> f64 {
    let Structure::Tunnel(wanted) = &fitted.structure else {
        return 0.0;
    };
    let wanted_axes = StructureAxes::new(fitted.position, fitted.altitude, fitted.heading_degrees);
    let way = Way::new(&wanted.path, [0.0; 2], Level::Full);
    let places = world_path(axes, tunnel).into_iter().map(|place| {
        let on_plan = wanted_axes.local(DVec2::new(place.x, -place.z));
        let local = DVec3::new(on_plan.x, 0.0, on_plan.y);
        let [along, offset] = way.locate(local);
        let height = way.place(along, 0.0, 0.0).y + wanted_axes.origin.y;
        let beyond = along - along.clamp(0.0, way.length());
        offset.abs().max((height - place.y).abs()).max(beyond.abs())
    });
    places.fold(0.0, f64::max)
}

pub fn handles(structure: &Structure) -> Vec<(StructureHandle, DVec3)> {
    match structure {
        Structure::Bridge(bridge) => {
            let way = deck(bridge);
            let length = way.length();
            let sides = [bridge.left, -bridge.right];
            let mut handles = Vec::new();
            for (end, distance) in [0.0, length].into_iter().enumerate() {
                for (side, offset) in sides.into_iter().enumerate() {
                    let place = way.place(distance, offset, 0.0);
                    handles.push((StructureHandle::Corner(end, side), place));
                }
                handles.push((StructureHandle::End(end), way.place(distance, 0.0, 0.0)));
            }
            for (side, offset) in sides.into_iter().enumerate() {
                let place = way.place(length / 2.0, offset, 0.0);
                handles.push((StructureHandle::Side(side), place));
            }
            for (index, pier) in bridge.piers.iter().enumerate() {
                let place = way.place(pier.distance, 0.0, 0.0);
                handles.push((StructureHandle::Pier(index), place));
            }
            // The track gives the heading of a bridge that carries it.
            if !matches!(bridge.carries, Carried::Track) {
                let ends = [-END_HANDLE_DISTANCE, length + END_HANDLE_DISTANCE];
                for (end, distance) in ends.into_iter().enumerate() {
                    let place = way.square_place(distance, 0.0, 0.0);
                    handles.push((StructureHandle::Turn(end), place));
                }
            }
            handles
        }
        Structure::LevelCrossing(LevelCrossing {
            road_width,
            road_ends,
            ..
        }) => {
            let half = road_width / 2.0;
            vec![
                (
                    StructureHandle::End(0),
                    DVec3::new(0.0, 0.0, road_ends[0][1]),
                ),
                (
                    StructureHandle::End(1),
                    DVec3::new(0.0, 0.0, road_ends[1][1]),
                ),
                (StructureHandle::Side(0), DVec3::new(half, 0.0, 0.0)),
                (StructureHandle::Side(1), DVec3::new(-half, 0.0, 0.0)),
                (
                    StructureHandle::Turn(0),
                    DVec3::new(0.0, 0.0, road_ends[0][1] - END_HANDLE_DISTANCE),
                ),
                (
                    StructureHandle::Turn(1),
                    DVec3::new(0.0, 0.0, road_ends[1][1] + END_HANDLE_DISTANCE),
                ),
            ]
        }
        Structure::RetainingWall(wall) => (0..)
            .zip(&wall.path)
            .map(|(index, point)| (StructureHandle::Point(index), DVec3::from_array(*point)))
            .collect(),
        Structure::TunnelPortal(portal) => {
            let half = portal.width / 2.0;
            let mut handles = vec![
                (StructureHandle::Side(0), DVec3::new(half, 0.0, 0.0)),
                (StructureHandle::Side(1), DVec3::new(-half, 0.0, 0.0)),
            ];
            let way = Way::new(&portal.path, [0.0; 2], Level::Full);
            let length = way.length();
            handles.extend(size_handles(&way, 0, 0.0, portal.opening()));
            handles.extend(size_handles(&way, 1, length, portal.end_of_lining()));
            let end = way.place(length + END_HANDLE_DISTANCE, 0.0, 0.0);
            handles.push((StructureHandle::End(1), end));
            handles
        }
        Structure::Tunnel(tunnel) => {
            let way = Way::new(&tunnel.path, [0.0; 2], Level::Full);
            let mut handles = Vec::new();
            for (index, point) in tunnel.points.iter().enumerate() {
                handles.extend(size_handles(&way, index, point.distance, point.size));
            }
            let ends = [-END_HANDLE_DISTANCE, way.length() + END_HANDLE_DISTANCE];
            for (end, distance) in ends.into_iter().enumerate() {
                handles.push((StructureHandle::End(end), way.place(distance, 0.0, 0.0)));
            }
            handles
        }
    }
}

/// The structure once a handle is at `place`, as left and forward. Its limits stop the handle.
pub fn with_handle_at(structure: &Structure, handle: StructureHandle, place: DVec2) -> Structure {
    let mut changed = structure.clone();
    match (&mut changed, handle) {
        (Structure::Bridge(bridge), StructureHandle::End(end)) => {
            let way = deck(bridge);
            let [along, _] = way.locate(DVec3::new(place.x, 0.0, place.y));
            let length = way.length();
            let changes = if end == 0 {
                [(-along).max(SHORTEST_DECK - length), 0.0]
            } else {
                [0.0, (along - length).max(SHORTEST_DECK - length)]
            };
            resize(bridge, changes);
        }
        (Structure::Bridge(bridge), StructureHandle::Side(side)) => {
            let [_, offset] = deck(bridge).locate(DVec3::new(place.x, 0.0, place.y));
            if side == 0 {
                bridge.left = offset.max(NARROWEST_HALF);
            } else {
                bridge.right = (-offset).max(NARROWEST_HALF);
            }
        }
        (Structure::Bridge(bridge), StructureHandle::Corner(end, side)) => {
            let way = deck(bridge);
            let [along, _] = way.locate(DVec3::new(place.x, 0.0, place.y));
            let offset = if side == 0 {
                bridge.left
            } else {
                -bridge.right
            };
            let from_end = along - if end == 0 { 0.0 } else { way.length() };
            let degrees = (from_end / offset).atan().to_degrees();
            let has_same_ends = bridge.skew_degrees[0] == bridge.skew_degrees[1];
            let degrees = degrees.clamp(-STEEPEST_SKEW, STEEPEST_SKEW);
            if has_same_ends {
                bridge.skew_degrees = [degrees; 2];
            } else {
                bridge.skew_degrees[end] = degrees;
            }
        }
        (Structure::Bridge(bridge), StructureHandle::Pier(index)) => {
            let [along, _] = deck(bridge).locate(DVec3::new(place.x, 0.0, place.y));
            move_pier(bridge, index, along);
        }
        (Structure::LevelCrossing(crossing), StructureHandle::End(end)) => {
            let first = crossing.tracks.first().map_or(0.0, |track| track.forward);
            let last = crossing.tracks.last().map_or(0.0, |track| track.forward);
            crossing.road_ends[end][1] = if end == 0 {
                place.y.min(first - 3.0)
            } else {
                place.y.max(last + 3.0)
            };
        }
        (Structure::LevelCrossing(crossing), StructureHandle::Side(_)) => {
            crossing.road_width = (2.0 * place.x.abs()).max(2.0 * NARROWEST_HALF);
        }
        (Structure::RetainingWall(wall), StructureHandle::Point(index)) => {
            if let Some(point) = wall.path.get_mut(index) {
                (point[0], point[2]) = (place.x, place.y);
            }
        }
        (Structure::TunnelPortal(portal), StructureHandle::Side(_)) => {
            portal.width = 2.0 * place.x.abs();
            widen_face(portal);
        }
        (
            Structure::TunnelPortal(portal),
            StructureHandle::Width(index, _) | StructureHandle::Middle(index),
        ) => {
            let way = Way::new(&portal.path, [0.0; 2], Level::Full);
            let [_, offset] = way.locate(DVec3::new(place.x, 0.0, place.y));
            if index == 0 {
                let size = moved_size(portal.opening(), handle, offset);
                (portal.opening_width, portal.opening_offset) = (size.width, size.offset);
                widen_face(portal);
            } else {
                portal.lining_end = Some(moved_size(portal.end_of_lining(), handle, offset));
            }
        }
        (
            Structure::Tunnel(tunnel),
            StructureHandle::Width(index, _) | StructureHandle::Middle(index),
        ) => {
            let way = Way::new(&tunnel.path, [0.0; 2], Level::Full);
            let [_, offset] = way.locate(DVec3::new(place.x, 0.0, place.y));
            if let Some(point) = tunnel.points.get_mut(index) {
                point.size = moved_size(point.size, handle, offset);
            }
        }
        _ => {}
    }
    changed
}

/// Makes the path of a bridge longer or shorter at both ends. What stands along it keeps its share.
pub fn resize(bridge: &mut Bridge, [at_start, at_end]: [f64; 2]) {
    let way = Way::new(&bridge.path, [0.0; 2], Level::Full);
    let old_length = way.length();
    let (start, end) = (-at_start, old_length + at_end);
    let mut path = vec![way.place(start, 0.0, 0.0)];
    let mut distance = 0.0;
    for pair in bridge.path.windows(2) {
        distance += (pair[1][0] - pair[0][0]).hypot(pair[1][2] - pair[0][2]);
        if distance > start + 0.05 && distance < end - 0.05 && distance < old_length - 0.001 {
            path.push(DVec3::from_array(pair[1]));
        }
    }
    path.push(way.place(end, 0.0, 0.0));
    bridge.path = path.into_iter().map(|point| point.to_array()).collect();
    let scale = (end - start) / old_length;
    for pier in &mut bridge.piers {
        pier.distance *= scale;
    }
    if let Some(screens) = &mut bridge.screens {
        *screens = screens.map(|distance| (distance * scale).min(end - start));
    }
}

/// Spreads this many piers evenly.
pub fn set_pier_count(bridge: &mut Bridge, count: usize) {
    let usual = Pier {
        distance: 0.0,
        thickness: 0.8,
        kind: if matches!(bridge.carries, Carried::Track) {
            PierKind::Wall
        } else {
            PierKind::Columns
        },
        skew_degrees: None,
    };
    let model = bridge.piers.first().copied().unwrap_or(usual);
    let length = bridge.length();
    bridge.piers = (1..=count)
        .map(|index| Pier {
            distance: length * index as f64 / (count + 1) as f64,
            ..model
        })
        .collect();
}

/// Metres from the rails to the road of a bridge over the line, at its origin.
pub fn road_height(bridge: &Bridge) -> f64 {
    let way = Way::new(&bridge.path, [0.0; 2], Level::Full);
    let [distance, _] = way.locate(DVec3::ZERO);
    way.place(distance, 0.0, 0.0).y
}

/// Moves the middle of the road only: both ends stay where they meet the ground.
pub fn set_road_height(bridge: &mut Bridge, height: f64) {
    // More than once for tracks at the foot of a slope, which only take a share of the movement.
    for _ in 0..4 {
        raise_road(bridge, RoadPart::Middle, height - road_height(bridge));
    }
}

/// Puts a pier at another distance along the deck, between the supports on both sides of it.
pub fn move_pier(bridge: &mut Bridge, index: usize, distance: f64) {
    /// Metres of deck that are left between two supports.
    const SHORTEST_SPAN: f64 = 1.0;
    /// Of the deck on its abutments.
    const BEARING: f64 = 0.8;
    let length = bridge.length();
    let Some(pier) = bridge.piers.get(index) else {
        return;
    };
    let half = pier.thickness / 2.0;
    let face = |other: &Pier, side: f64| other.distance + side * other.thickness / 2.0;
    let before = index
        .checked_sub(1)
        .and_then(|other| bridge.piers.get(other));
    let after = bridge.piers.get(index + 1);
    let low = before.map_or(BEARING, |other| face(other, 1.0)) + SHORTEST_SPAN + half;
    let high = after.map_or(length - BEARING, |other| face(other, -1.0)) - SHORTEST_SPAN - half;
    // Nothing to do where there is no room already.
    if low <= high {
        bridge.piers[index].distance = distance.clamp(low, high);
    }
}

/// Distances along the deck between which the road over the tracks goes up and down in one piece.
fn middle_part(bridge: &Bridge, way: &Way) -> [f64; 2] {
    /// Metres on both sides of the tracks, where there is no pier.
    const LEAST_HALF: f64 = 4.0;
    /// Of the length: each end keeps a slope.
    const LEAST_SLOPE: f64 = 0.1;
    let length = way.length();
    let [tracks, _] = way.locate(DVec3::ZERO);
    let piers = || bridge.piers.iter().map(|pier| pier.distance);
    let before = piers().filter(|pier| *pier < tracks).reduce(f64::max);
    let after = piers().filter(|pier| *pier > tracks).reduce(f64::min);
    let start = before.unwrap_or(f64::MAX).min(tracks - LEAST_HALF);
    let end = after.unwrap_or(f64::MIN).max(tracks + LEAST_HALF);
    let low = LEAST_SLOPE * length;
    [start, end].map(|distance| distance.clamp(low, length - low))
}

/// How much of a movement of the middle a place of a slope takes. `share` goes from 0 at the end of the
/// bridge to 1 at the middle part, where the road becomes level again without a bump.
fn slope_share(share: f64) -> f64 {
    /// Of the slope, where it gets rounder.
    const ROUNDED: f64 = 0.4;
    let share = share.clamp(0.0, 1.0);
    let rounded = (share - (1.0 - ROUNDED)).max(0.0);
    (share - rounded * rounded / (2.0 * ROUNDED)) / (1.0 - ROUNDED / 2.0)
}

/// Moves one part of the road of a bridge over the line up or down, and leaves the two others.
pub fn raise_road(bridge: &mut Bridge, part: RoadPart, up: f64) {
    const STEP: f64 = 2.0;
    const MOST_STEPS: f64 = 100.0;
    /// Two points of the path are not closer than this.
    const CLOSEST: f64 = 0.5;
    /// Of the supports under the lowest place of the deck.
    const LEAST_DEPTH: f64 = 1.0;
    if up == 0.0 {
        return;
    }
    let way = Way::new(&bridge.path, [0.0; 2], Level::Full);
    let length = way.length();
    let [start, end] = middle_part(bridge, &way);
    let taken = |distance: f64| {
        let from_start = slope_share(distance / start);
        let from_end = slope_share((length - distance) / (length - end));
        match part {
            RoadPart::Start => 1.0 - from_start,
            RoadPart::Middle => from_start.min(from_end),
            RoadPart::End => 1.0 - from_end,
        }
    };
    // The points that are there stay, and there are more where the road bends now.
    let mut places: Vec<(f64, DVec3)> = Vec::new();
    let mut distance = 0.0;
    for (index, point) in bridge.path.iter().enumerate() {
        if let Some(before) = index.checked_sub(1) {
            distance += path_length(&bridge.path[before..=index]);
        }
        places.push((distance, DVec3::from_array(*point)));
    }
    let count = (length / STEP).ceil().clamp(1.0, MOST_STEPS);
    let steps = (1..count as usize).map(|step| length * step as f64 / count);
    for distance in steps.chain([start, end]) {
        if places
            .iter()
            .all(|(known, _)| (known - distance).abs() >= CLOSEST)
        {
            places.push((distance, way.place(distance, 0.0, 0.0)));
        }
    }
    places.sort_by(|first, second| first.0.total_cmp(&second.0));
    bridge.path = places
        .into_iter()
        .map(|(distance, place)| (place + DVec3::Y * up * taken(distance)).to_array())
        .collect();
    let lowest = bridge.path.iter().map(|point| point[1]);
    let lowest = lowest.fold(f64::MAX, f64::min);
    bridge.foot = bridge.foot.min(lowest - bridge.depth - LEAST_DEPTH);
}

/// Where the height of each part of a road is changed: both ends of a level crossing, and the three parts
/// of a bridge over the line. Nothing for the bridges that carry the track, which gives their height.
pub fn road_parts(structure: &Structure) -> Vec<(RoadPart, DVec3)> {
    match structure {
        Structure::Bridge(bridge) if !matches!(bridge.carries, Carried::Track) => {
            let way = Way::new(&bridge.path, [0.0; 2], Level::Full);
            let [start, end] = middle_part(bridge, &way);
            let places = [0.0, start.midpoint(end), way.length()];
            let places = places.map(|distance| way.place(distance, 0.0, 0.0));
            ROAD_PARTS.into_iter().zip(places).collect()
        }
        Structure::LevelCrossing(crossing) => {
            let places = crossing
                .road_ends
                .map(|[height, forward]| DVec3::new(0.0, height, forward));
            [RoadPart::Start, RoadPart::End]
                .into_iter()
                .zip(places)
                .collect()
        }
        _ => Vec::new(),
    }
}

/// The structure once one part of its road went up by some metres.
pub fn with_road_raised(structure: &Structure, part: RoadPart, up: f64) -> Structure {
    let mut changed = structure.clone();
    match (&mut changed, part) {
        (Structure::Bridge(bridge), _) => raise_road(bridge, part, up),
        (Structure::LevelCrossing(crossing), RoadPart::Start) => crossing.road_ends[0][0] += up,
        (Structure::LevelCrossing(crossing), RoadPart::End) => crossing.road_ends[1][0] += up,
        _ => {}
    }
    changed
}

/// The structure in its new place, with the look that the author gave to the old one.
pub fn refitted(old: &Structure, new: &Structure) -> Structure {
    match (old, new) {
        (Structure::Bridge(old), Structure::Bridge(new)) => {
            let mut piers = new.piers.clone();
            if let Some(model) = old.piers.first() {
                for pier in &mut piers {
                    (pier.kind, pier.thickness) = (model.kind, model.thickness);
                }
            }
            Structure::Bridge(Bridge {
                style: old.style,
                depth: old.depth,
                supports: old.supports,
                paint: old.paint,
                railing: old.railing,
                wing_walls: old.wing_walls,
                // Its own deck may be thicker.
                foot: new.foot - (old.depth - new.depth).max(0.0),
                screens: old.screens.and(new.screens),
                piers,
                ..new.clone()
            })
        }
        (Structure::LevelCrossing(old), Structure::LevelCrossing(new)) => {
            Structure::LevelCrossing(LevelCrossing {
                hut: old.hut.and(new.hut),
                ..new.clone()
            })
        }
        (Structure::TunnelPortal(old), Structure::TunnelPortal(new)) => {
            let mut portal = old.clone();
            portal.path.clone_from(&new.path);
            Structure::TunnelPortal(portal)
        }
        (Structure::Tunnel(_), Structure::Tunnel(new)) => Structure::Tunnel(new.clone()),
        _ => old.clone(),
    }
}

/// Metres between an object and the place that its road and its tracks give it.
pub fn distance_from_fit(axes: &StructureAxes, fitted: &Fitted) -> f64 {
    let local = axes.local(DVec2::from_array(fitted.position));
    let aside = match kind_of(&fitted.structure) {
        // It can stand anywhere along the track.
        FittedKind::BridgeUnder | FittedKind::TunnelPortal => local.x.abs(),
        // See `tunnel_misfit`.
        FittedKind::RetainingWall | FittedKind::Tunnel => 0.0,
        FittedKind::BridgeOver | FittedKind::LevelCrossing => local.length(),
    };
    aside.max((axes.origin.y - fitted.altitude).abs())
}

#[cfg(test)]
mod tests {
    use railer_scenery::structures::samples::samples;

    use super::*;

    #[test]
    fn every_handle_left_where_it_is_changes_nothing() {
        for (name, structure) in samples() {
            for (handle, place) in handles(&structure) {
                let same = with_handle_at(&structure, handle, DVec2::new(place.x, place.z));
                same.validate()
                    .unwrap_or_else(|error| panic!("{name}: {error:#}"));
                for ((_, before), (_, after)) in handles(&structure).iter().zip(handles(&same)) {
                    // The two ends of one deck can have their own angles.
                    assert!(
                        before.distance(after) < 0.1,
                        "{name}, {handle:?}: {before} {after}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_longer_bridge_keeps_its_piers_in_place() {
        for (_, structure) in samples() {
            let Structure::Bridge(mut bridge) = structure else {
                continue;
            };
            let (length, count) = (bridge.length(), bridge.piers.len());
            resize(&mut bridge, [3.0, 1.0]);
            assert!((bridge.length() - length - 4.0).abs() < 0.05);
            assert_eq!(bridge.piers.len(), count);
            Structure::Bridge(bridge).validate().unwrap();
        }
    }

    #[test]
    fn each_part_of_a_road_moves_alone_and_comes_back() {
        for (name, structure) in samples() {
            let Structure::Bridge(bridge) = &structure else {
                continue;
            };
            let before = road_parts(&structure);
            if before.is_empty() {
                continue;
            }
            for (moved, part) in ROAD_PARTS.into_iter().enumerate() {
                let mut changed = bridge.clone();
                raise_road(&mut changed, part, -1.5);
                let lowered = Structure::Bridge(changed.clone());
                lowered
                    .validate()
                    .unwrap_or_else(|error| panic!("{name}, {part:?}: {error:#}"));
                let after = road_parts(&lowered);
                for (index, ((_, old), (_, new))) in before.iter().zip(after).enumerate() {
                    let expected = if index == moved { -1.5 } else { 0.0 };
                    let change = new.y - old.y;
                    assert!(
                        (change - expected).abs() < 0.02,
                        "{name}, {part:?}: {change}"
                    );
                }
                assert!((changed.length() - bridge.length()).abs() < 0.01);
                raise_road(&mut changed, part, 1.5);
                let back = Way::new(&changed.path, [0.0; 2], Level::Full);
                let old = Way::new(&bridge.path, [0.0; 2], Level::Full);
                for step in 0..=20 {
                    let distance = bridge.length() * f64::from(step) / 20.0;
                    let [old, new] = [&old, &back].map(|way| way.place(distance, 0.0, 0.0));
                    assert!(old.distance(new) < 0.001, "{name}, {part:?}: {old} {new}");
                }
            }
        }
    }

    #[test]
    fn the_piers_stay_on_their_lines_when_a_bridge_turns() {
        // Two places of each pier in the world, for a bridge at this heading.
        let lines = |bridge: &Bridge, heading: f64| {
            let axes = StructureAxes::new([100.0, 50.0], 0.0, heading);
            let lines = bridge.piers.iter().map(move |pier| {
                let (way, _) = pier_way(bridge, pier, &deck(bridge));
                [-3.0, 3.0].map(|offset| axes.world(way.place(pier.distance, offset, 0.0)))
            });
            lines.collect::<Vec<_>>()
        };
        let mut turned_count = 0;
        for (name, structure) in samples() {
            let Structure::Bridge(bridge) = structure else {
                continue;
            };
            for degrees in [-25.0, -8.0, 12.0, 30.0] {
                let Some(turned) = turned_bridge(&bridge, degrees) else {
                    continue;
                };
                // Arched piers follow the ends, which a curved path does not keep in line.
                let is_exact =
                    bridge.path.len() == 2 || !matches!(bridge.style, BridgeStyle::Arches { .. });
                for (old, new) in lines(&bridge, 40.0)
                    .iter()
                    .zip(lines(&turned, 40.0 + degrees))
                    .filter(|_| is_exact)
                {
                    let along = (old[1] - old[0]).with_y(0.0);
                    for place in new {
                        let away = (place - old[0]).with_y(0.0).reject_from(along).length();
                        // A pier bends with the path of its bridge.
                        let allowed = if bridge.path.len() == 2 { 0.001 } else { 0.3 };
                        assert!(away < allowed, "{name}, {degrees}: {away}");
                    }
                    turned_count += 1;
                }
                assert_eq!(turned.path, bridge.path);
            }
        }
        assert!(turned_count > 20, "{turned_count}");
    }

    #[test]
    fn a_pier_stops_before_the_next_support() {
        for (name, structure) in samples() {
            let Structure::Bridge(bridge) = structure else {
                continue;
            };
            for index in 0..bridge.piers.len() {
                for distance in [-50.0, 500.0] {
                    let mut changed = bridge.clone();
                    move_pier(&mut changed, index, distance);
                    Structure::Bridge(changed)
                        .validate()
                        .unwrap_or_else(|error| panic!("{name}: {error:#}"));
                }
            }
        }
    }
}
