//! Structures in the editor: where they are missing, how they fit the roads and the tracks, and what the
//! handles of the map change.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use glam::{DVec2, DVec3};
use railer_scenery::structures::Level;
use railer_scenery::structures::fitting::{Fitted, FittedKind, Fitter, natural_ground};
use railer_scenery::structures::way::Way;
use railer_scenery::terrain::{TerrainFolder, terrain_directory};
use railer_sim::format::scenery::{ObjectHeight, PlacedObject};
use railer_sim::format::structure::{Bridge, Carried, LevelCrossing, Pier, PierKind, Structure};
use railer_sim::format::track::TrackFile;

use super::Editor;

/// Metres. The least of a deck, of its half width and of a road.
const SHORTEST_DECK: f64 = 1.0;
const NARROWEST_HALF: f64 = 0.8;
const STEEPEST_SKEW: f64 = 70.0;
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
    }
}

pub fn kind_title(kind: FittedKind) -> &'static str {
    match kind {
        FittedKind::BridgeUnder => "Bridge under the line",
        FittedKind::BridgeOver => "Bridge over the line",
        FittedKind::LevelCrossing => "Level crossing",
        FittedKind::RetainingWall => "Retaining wall",
        FittedKind::TunnelPortal => "Tunnel mouth",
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
}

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
            let half = portal.opening_width / 2.0;
            let face = portal.width / 2.0;
            let stations = way.stations(0.0..way.length());
            let edge = |offset: f64| {
                let places = stations
                    .iter()
                    .map(|station| way.place(*station, offset, 0.0));
                places.collect::<Vec<_>>()
            };
            let mut lining = edge(half);
            lining.extend(edge(-half).into_iter().rev());
            vec![
                [face, -face]
                    .map(|offset| way.place(0.0, offset, 0.0))
                    .to_vec(),
                lining,
            ]
        }
    }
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
            ]
        }
        Structure::RetainingWall(wall) => (0..)
            .zip(&wall.path)
            .map(|(index, point)| (StructureHandle::Point(index), DVec3::from_array(*point)))
            .collect(),
        Structure::TunnelPortal(portal) => {
            let half = portal.width / 2.0;
            vec![
                (StructureHandle::Side(0), DVec3::new(half, 0.0, 0.0)),
                (StructureHandle::Side(1), DVec3::new(-half, 0.0, 0.0)),
            ]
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
            portal.width = (2.0 * place.x.abs()).max(portal.opening_width + 1.2);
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

pub fn set_road_height(bridge: &mut Bridge, height: f64) {
    let change = height - road_height(bridge);
    for point in &mut bridge.path {
        point[1] += change;
    }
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
        _ => old.clone(),
    }
}

/// Metres between an object and the place that its road and its tracks give it.
pub fn distance_from_fit(axes: &StructureAxes, fitted: &Fitted) -> f64 {
    let local = axes.local(DVec2::from_array(fitted.position));
    let aside = match kind_of(&fitted.structure) {
        // It can stand anywhere along the track.
        FittedKind::BridgeUnder | FittedKind::TunnelPortal => local.x.abs(),
        FittedKind::RetainingWall => 0.0,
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
}
