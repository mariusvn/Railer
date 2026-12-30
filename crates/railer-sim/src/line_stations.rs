//! The stations a train can reach along the track, going on or going back.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};

use crate::format::track::PlatformId;
use crate::format::vehicle::VehicleEnd;
use crate::track::{DirectedSegment, Direction, Track, TrackPosition};
use crate::train::{Train, TrainId};
use crate::world::World;

pub struct LineStation {
    pub station: String,
    /// All those of the station.
    pub platforms: Vec<PlatformId>,
    /// Metres from the train to the middle of the nearest platform, negative behind the driver. Zero
    /// at the station where the train stands.
    pub distance: f64,
    /// Where the train stands, at its own station only.
    pub standing_platform: Option<PlatformId>,
}

impl Train {
    /// A cab at the end that does not lead.
    pub fn has_other_cab(&self) -> bool {
        let (vehicle, end) = match self.leading_end() {
            VehicleEnd::Front => (self.vehicles.last(), VehicleEnd::Rear),
            VehicleEnd::Rear => (self.vehicles.first(), VehicleEnd::Front),
        };
        vehicle.is_some_and(|vehicle| vehicle.cabs.contains(&end))
    }
}

impl World {
    /// In no particular order. Empty without such a train.
    pub fn stations_along_line(&self, id: TrainId) -> Vec<LineStation> {
        let Some(train) = self.trains.get(&id) else {
            return Vec::new();
        };
        let path = train.travel_path();
        let (rear_distance, front_distance) = (train.rear_distance(), train.front_distance());
        let standing = path
            .platforms(&self.track)
            .into_iter()
            .rfind(|platform| {
                platform.start_distance < front_distance && rear_distance < platform.end_distance
            })
            .map(|platform| platform.platform);
        let standing_station = standing
            .and_then(|id| self.track.platform(id))
            .map(|platform| platform.station.as_str());

        let (front, direction) = path.locate(&self.track, front_distance);
        let ahead = platform_distances(&self.track, front, direction);
        let (rear, direction) = path.locate(&self.track, rear_distance);
        let behind = platform_distances(&self.track, rear, direction.opposite());

        let mut stations: BTreeMap<&str, Vec<PlatformId>> = BTreeMap::new();
        for platform in self.track.platforms() {
            stations
                .entry(platform.station.as_str())
                .or_default()
                .push(platform.id);
        }
        stations
            .into_iter()
            .filter_map(|(station, platforms)| {
                let is_standing = standing_station == Some(station);
                let nearest = |distances: &HashMap<PlatformId, f64>| {
                    platforms
                        .iter()
                        .filter_map(|id| distances.get(id).copied())
                        .min_by(f64::total_cmp)
                };
                let distance = match (nearest(&ahead), nearest(&behind)) {
                    _ if is_standing => 0.0,
                    (Some(ahead), Some(behind)) if ahead <= behind => ahead,
                    (_, Some(behind)) => -behind,
                    (Some(ahead), None) => ahead,
                    (None, None) => return None,
                };
                Some(LineStation {
                    station: station.to_owned(),
                    platforms,
                    distance,
                    standing_platform: standing.filter(|_| is_standing),
                })
            })
            .collect()
    }
}

/// Metres along the track to the middle of each platform that can be reached without reversing.
/// Dijkstra's algorithm.
fn platform_distances(
    track: &Track,
    origin: TrackPosition,
    direction: Direction,
) -> HashMap<PlatformId, f64> {
    let length_of = |run: DirectedSegment| {
        track
            .segment(run.segment)
            .map_or(0.0, |segment| segment.length())
    };
    let start = DirectedSegment {
        segment: origin.segment,
        direction,
    };
    let travelled = match direction {
        Direction::Forward => origin.distance,
        Direction::Backward => length_of(start) - origin.distance,
    };
    let millimetres = |metres: f64| (metres * 1000.0).round() as i64;
    // Each segment with the distance of its entrance, behind the origin for the first one.
    let mut queue = BinaryHeap::from([Reverse((millimetres(-travelled), start))]);
    let mut entrances = HashMap::from([(start, millimetres(-travelled))]);
    let mut distances: HashMap<PlatformId, f64> = HashMap::new();
    while let Some(Reverse((entrance, run))) = queue.pop() {
        if entrance > entrances[&run] {
            continue;
        }
        let length = length_of(run);
        for platform in track.platforms() {
            if platform.segment != run.segment {
                continue;
            }
            let middle = (platform.start_distance + platform.end_distance) / 2.0;
            let along = match run.direction {
                Direction::Forward => middle,
                Direction::Backward => length - middle,
            };
            let distance = entrance as f64 / 1000.0 + along;
            if distance >= 0.0 {
                let known = distances.entry(platform.id).or_insert(distance);
                *known = known.min(distance);
            }
        }
        let next_entrance = entrance + millimetres(length);
        for &end in track.connected_ends(run.exit()) {
            let next = DirectedSegment::entering_by(end);
            if entrances
                .get(&next)
                .is_none_or(|&known| next_entrance < known)
            {
                entrances.insert(next, next_entrance);
                queue.push(Reverse((next_entrance, next)));
            }
        }
    }
    distances
}

#[cfg(test)]
mod tests {
    use std::path::Path as FilePath;

    use super::*;
    use crate::format::read_file;
    use crate::format::vehicle::VehicleFile;
    use crate::train::{DrivenBy, Handling, StartState, TrainStart};
    use crate::trip::{PlatformCall, Trip};

    #[test]
    fn a_station_is_on_the_side_where_it_is_nearer() {
        let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let track_file = read_file(&content.join("routes/vic_mireval_sete/track.ron")).unwrap();
        let mut world = World::new(Track::new(&track_file).unwrap());
        let vehicle: VehicleFile = read_file(&content.join("vehicles/z27500/vehicle.ron")).unwrap();
        // From Vic-Mireval to Frontignan, to stand there.
        let trip = [3, 4]
            .into_iter()
            .find_map(|frontignan| {
                let calls = [2, frontignan].map(|platform| PlatformCall {
                    platform: PlatformId(platform),
                    is_stop: true,
                });
                Trip::find(&world.track, &calls, vehicle.shape.length).ok()
            })
            .unwrap();
        let start = TrainStart {
            driven_by: DrivenBy::Player,
            state: StartState::Ready,
            handling: Handling::Easy,
            speed: 0.0,
            is_service_brake_applied: true,
        };
        let front_distance = trip.stops.last().unwrap().end_distance - 2.0;
        let train = Train::new(trip.path.clone(), front_distance, &[&vehicle], &start).unwrap();
        world.trains.insert(TrainId(1), train);

        let stations = world.stations_along_line(TrainId(1));
        assert_eq!(stations.len(), 3);
        for (name, kilometres) in [("Vic-Mireval", -6.8), ("Frontignan", 0.0), ("Sète", 6.9)] {
            let station = stations.iter().find(|station| station.station == name);
            let distance = station.unwrap().distance / 1000.0;
            assert!((distance - kilometres).abs() < 0.3, "{name}: {distance}");
        }
    }
}
