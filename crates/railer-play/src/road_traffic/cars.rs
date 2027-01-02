//! The cars: where they are, how fast they go, and what makes them stop.
//!
//! Each car has its own path, a chain of lanes and curves, and counts the metres it has travelled
//! along it. Everything ahead of it is placed on this same scale.

use std::collections::VecDeque;
use std::sync::Arc;

use glam::DVec2;
use serde::Serialize;

use super::density_at;
use super::network::{CHUNK_CELL, RoadNetwork, cell};
use crate::dice::{roll, share};

/// Of one step of the traffic.
pub const CAR_STEP_SECONDS: f64 = 0.1;
/// Metres from the viewer within which cars exist.
pub const ACTIVE_RANGE: f64 = 600.0;
/// Metres from the viewer within which no car appears or disappears.
const KEEP_RANGE: f64 = 120.0;
/// Metres from the viewer within which no car enters at the start of a lane.
const ENTRY_RANGE: f64 = 250.0;
/// Metres of the viewer in one step beyond which it has jumped.
const JUMP_DISTANCE: f64 = 100.0;
/// Between two updates of what is in range.
const REFRESH_STEPS: u64 = 10;

/// Of the Intelligent Driver Model (Treiber, 2000), in seconds, metres and metres per second squared.
const HEADWAY: f64 = 1.5;
const COMFORTABLE_BRAKING: f64 = 2.0;
const ACCELERATION: f64 = 1.5;
const STANDSTILL_GAP: f64 = 2.0;
const HARDEST_BRAKING: f64 = 9.0;
/// Deceleration above which the brake lights are on.
const BRAKE_LIGHT_BRAKING: f64 = 0.4;
/// Braking along the lane before a slower one.
const ANTICIPATION_BRAKING: f64 = 1.5;
/// Metres before a line at which cars stop.
const LINE_GAP: f64 = 0.5;

/// Metres per second squared. A car that would need more does not stop for the lights.
const HARDEST_CROSSING_STOP: f64 = 5.0;
/// Metres beyond the braking distance at which a car asks for its way.
const CLAIM_MARGIN: f64 = 10.0;
const JUNCTION_MARGIN: f64 = 15.0;
/// Metres added to the room needed beyond a zone, for a car that stops a little early.
const ROOM_SLACK: f64 = 1.0;
/// Metres. Closer crossings are one zone: a car cannot stand between them.
const MERGED_ZONE_GAP: f64 = 16.0;
/// Steps after which a car that waits at a junction goes through any way.
const PATIENCE_STEPS: u64 = 200;
/// The same when there is no room beyond the junction.
const DESPERATE_STEPS: u64 = 700;
/// The same before it gives up, and metres from the viewer where it can.
const HOPELESS: [(u64, f64); 2] = [(450, 150.0), (1500, 60.0)];
/// Lanes that a driver does not take again so soon.
const REMEMBERED_LANES: usize = 24;
/// Lanes and curves that follow one another without any choice.
const LONGEST_LANE_CHAIN: usize = 100;
/// Metres between the middles of two cars that pass beside each other in a junction.
const PASSING_DISTANCE: f64 = 2.4;
/// Cars around the viewer, as a share of the usual number, above which no other one enters.
const MOST_CROWDED: f64 = 1.3;
/// Metres before a junction at which a car tells its turn, and radians of the smallest one.
const SIGNAL_RANGE: f64 = 45.0;
const LEAST_TURN: f64 = 0.5;
/// Metres of path known ahead of each car.
const PATH_AHEAD: f64 = 200.0;

/// A model of car. Lengths are in metres.
#[derive(Clone, Copy, Debug)]
pub struct CarKind {
    pub length: f64,
    pub wheelbase: f64,
    /// From the front bumper to the front axle.
    pub front_axle: f64,
    /// How common it is, against the others.
    pub weight: u32,
    pub paint_count: usize,
}

/// What surrounds the traffic during a step.
pub struct Conditions<'a> {
    /// x and z in the world.
    pub viewer: DVec2,
    /// From any midnight.
    pub clock_seconds: f64,
    /// 1 is usual.
    pub density: f64,
    pub most_cars: usize,
    /// Of a level crossing, from its id.
    pub are_lights_on: &'a dyn Fn(u32) -> bool,
}

/// On a lane of the network, or on a curve between two lanes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadPlace {
    pub segment: usize,
    /// Metres from its start.
    pub distance: f64,
}

/// The way a car is about to turn, as its lights say.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Turn {
    Left,
    Right,
}

/// A car as it is drawn. Positions are x and z in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarView {
    pub id: u64,
    pub kind: usize,
    pub paint: usize,
    pub front_axle: DVec2,
    pub rear_axle: DVec2,
    /// Of both axles, the front one first.
    pub places: [RoadPlace; 2],
    /// Metres, for the turn of the wheels.
    pub travelled: f64,
    /// Of the front wheels, in radians. Positive to the left.
    pub steering: f64,
    /// Metres per second.
    pub speed: f64,
    pub is_braking: bool,
    /// At the next junction, when it is near.
    pub turn: Option<Turn>,
    /// The level crossing that the car is on.
    pub crossing: Option<u32>,
}

/// A lane or a curve of a path.
#[derive(Clone, Copy)]
struct Piece {
    segment: usize,
    /// Of the travel of the car, where the segment starts.
    start: f64,
}

/// A junction that a car has for itself, between two places of its travel.
#[derive(Clone, Copy)]
struct Hold {
    junction: usize,
    entry: f64,
    exit: f64,
}

#[derive(Clone)]
struct Car {
    id: u64,
    kind: usize,
    paint: usize,
    /// Of the speed that the driver likes, to that of the road.
    temper: f64,
    /// Of the front axle along the path.
    travelled: f64,
    previous_travelled: f64,
    speed: f64,
    path: VecDeque<Piece>,
    /// How many times the car chose its way.
    choices: u64,
    /// The last lanes of its way.
    recent: VecDeque<usize>,
    /// The end of the zone where the car has its room.
    claimed_end: Option<f64>,
    holds: Vec<Hold>,
    /// The step since which the car asks for a junction.
    waiting_since: Option<u64>,
    is_braking: bool,
    crossing: Option<u32>,
}

/// A car on a segment, in metres from the start of the segment. It can reach before and after it.
#[derive(Clone, Copy)]
struct Occupant {
    car: usize,
    rear: f64,
    front: f64,
}

/// A car ahead on the path of another one.
#[derive(Clone, Copy)]
struct Ahead {
    car: usize,
    rear: f64,
    speed: f64,
    length: f64,
}

/// Where a path crosses rails.
struct Zone {
    stop: f64,
    end: f64,
    crossings: Vec<u32>,
}

/// What a car sees along its path.
struct Sight {
    ahead: Vec<Ahead>,
    zones: Vec<Zone>,
}

/// What a car does during a step.
struct Motion {
    travelled: f64,
    speed: f64,
    is_braking: bool,
    claimed_end: Option<f64>,
    crossing: Option<u32>,
    /// Beyond which the car gives its junctions back, because it stops before them.
    stops_at: Option<f64>,
}

struct JunctionRequest {
    junction: usize,
    is_minor: bool,
    since: u64,
    id: u64,
    car: usize,
    entry: f64,
    exit: f64,
    has_room: bool,
}

pub struct RoadTraffic {
    network: Arc<RoadNetwork>,
    kinds: Vec<CarKind>,
    seed: u64,
    cars: Vec<Car>,
    next_id: u64,
    step_count: u64,
    /// At the last step.
    viewer: Option<DVec2>,
    is_chunk_active: Vec<bool>,
    active_chunks: Vec<usize>,
    /// Where new cars come from: the chunks at the edge of the range, and those where a road starts.
    entry_chunks: Vec<usize>,
    /// Of each chunk: a car enters when it reaches 1.
    entry_credit: Vec<f64>,
    /// The cars that have each junction: their ways do not cross.
    holders: Vec<Vec<u64>>,
    /// Cars that should be in range.
    usual_count: f64,
    /// Of each segment.
    occupancy: Vec<Vec<Occupant>>,
    occupied: Vec<usize>,
}

/// Whether a curve that starts there is between both ends of a junction.
fn is_within(start: f64, (entry, exit): (f64, f64)) -> bool {
    (entry - 0.01..exit - 0.01).contains(&start)
}

impl Car {
    /// Whether the car has this junction, for the curve that starts there.
    fn holds_at(&self, junction: usize, start: f64) -> bool {
        self.holds
            .iter()
            .any(|hold| hold.junction == junction && is_within(start, (hold.entry, hold.exit)))
    }
}

/// Once: a car may have a junction twice, when its way comes back there.
fn give_back(holders: &mut Vec<u64>, car: u64) {
    if let Some(place) = holders.iter().position(|holder| *holder == car) {
        holders.remove(place);
    }
}

fn can_stop(speed: f64, distance: f64) -> bool {
    distance >= 0.0 && speed * speed <= 2.0 * HARDEST_CROSSING_STOP * distance + 0.01
}

/// Metres at which a car asks for what is ahead.
fn claim_distance(speed: f64, margin: f64) -> f64 {
    speed * speed / (2.0 * COMFORTABLE_BRAKING) + margin
}

impl RoadTraffic {
    pub fn new(network: Arc<RoadNetwork>, kinds: Vec<CarKind>, seed: u64) -> Self {
        let entry_credit = (0..network.chunks.len())
            .map(|chunk| share(&[seed, 1, chunk as u64]))
            .collect();
        Self {
            is_chunk_active: vec![false; network.chunks.len()],
            holders: vec![Vec::new(); network.junctions.len()],
            usual_count: 0.0,
            occupancy: vec![Vec::new(); network.segments.len()],
            network,
            kinds,
            seed,
            cars: Vec::new(),
            next_id: 0,
            step_count: 0,
            viewer: None,
            active_chunks: Vec::new(),
            entry_chunks: Vec::new(),
            entry_credit,
            occupied: Vec::new(),
        }
    }

    /// The same cars, which can only be looked at.
    pub fn shown(&self) -> Self {
        Self {
            network: Arc::clone(&self.network),
            kinds: self.kinds.clone(),
            seed: self.seed,
            cars: self.cars.clone(),
            next_id: self.next_id,
            step_count: self.step_count,
            viewer: self.viewer,
            is_chunk_active: Vec::new(),
            active_chunks: Vec::new(),
            entry_chunks: Vec::new(),
            entry_credit: Vec::new(),
            holders: Vec::new(),
            usual_count: self.usual_count,
            occupancy: Vec::new(),
            occupied: Vec::new(),
        }
    }

    pub fn network(&self) -> &RoadNetwork {
        &self.network
    }

    /// Everyone goes, and others come at the next step.
    pub fn restart(&mut self) {
        self.viewer = None;
    }

    /// Without any car near the viewer, as if they had all gone: others come from afar.
    pub fn start_empty(&mut self, conditions: &Conditions<'_>) {
        self.viewer = Some(conditions.viewer);
        let nobody = Conditions {
            density: 0.0,
            ..*conditions
        };
        self.refresh(&nobody, false);
    }

    pub fn is_empty(&self) -> bool {
        self.cars.is_empty()
    }

    /// Advances by `CAR_STEP_SECONDS`.
    pub fn step(&mut self, conditions: &Conditions<'_>) {
        let has_jumped = self
            .viewer
            .is_none_or(|last| last.distance(conditions.viewer) > JUMP_DISTANCE);
        self.viewer = Some(conditions.viewer);
        if has_jumped {
            self.cars.clear();
            self.holders.iter_mut().for_each(Vec::clear);
            self.is_chunk_active.fill(false);
            self.active_chunks.clear();
        }
        self.register_cars();
        if has_jumped || self.step_count.is_multiple_of(REFRESH_STEPS) {
            self.refresh(conditions, has_jumped);
        }
        self.let_cars_enter(conditions);
        self.extend_paths(conditions.viewer);
        self.grant_junctions(conditions);
        self.move_cars(conditions);
        self.remove_cars(conditions.viewer);
        self.step_count += 1;
    }

    /// Between the last two steps, from 0 to 1.
    pub fn cars(&self, progress: f64) -> impl Iterator<Item = CarView> {
        self.cars.iter().map(move |car| {
            let kind = &self.kinds[car.kind];
            let travelled =
                car.previous_travelled + (car.travelled - car.previous_travelled) * progress;
            let (front_place, front_axle, tangent) = self.place(car, travelled);
            let (rear_place, rear_axle, _) = self.place(car, travelled - kind.wheelbase);
            let axis = (front_axle - rear_axle).normalize_or(tangent);
            let left = -axis.perp();
            CarView {
                id: car.id,
                kind: car.kind,
                paint: car.paint,
                front_axle,
                rear_axle,
                places: [front_place, rear_place],
                travelled,
                steering: tangent.dot(left).atan2(tangent.dot(axis)),
                speed: car.speed,
                is_braking: car.is_braking,
                turn: self.turn_ahead(car),
                crossing: car.crossing,
            }
        })
    }

    /// From some way before a junction until the car is through it.
    fn turn_ahead(&self, car: &Car) -> Option<Turn> {
        let rear_axle = car.travelled - self.kinds[car.kind].wheelbase;
        let pieces = car.path.iter();
        let curves = pieces
            .take_while(|piece| piece.start - car.travelled < SIGNAL_RANGE)
            .map(|piece| (piece.start, &self.network.segments[piece.segment]))
            .filter(|(start, curve)| {
                curve.junction.is_some() && start + curve.length() > rear_axle
            });
        // Of the next junction only: nobody flashes before the one where they go straight on.
        let mut curves = curves.peekable();
        let next = curves.peek()?.1.junction;
        let angles = curves
            .take_while(|(_, curve)| curve.junction == next)
            .map(|(_, curve)| {
                let (first, last) = (curve.direction_at(0.0), curve.direction_at(curve.length()));
                last.dot(-first.perp()).atan2(last.dot(first))
            });
        let mut angles = angles;
        let angle = angles.find(|angle| angle.abs() > LEAST_TURN)?;
        Some(if angle > 0.0 { Turn::Left } else { Turn::Right })
    }

    /// Position and direction at a place of the travel of a car.
    fn place(&self, car: &Car, travelled: f64) -> (RoadPlace, DVec2, DVec2) {
        let piece = car
            .path
            .iter()
            .rev()
            .find(|piece| piece.start <= travelled)
            .unwrap_or(&car.path[0]);
        let segment = &self.network.segments[piece.segment];
        let distance = (travelled - piece.start).clamp(0.0, segment.length());
        let place = RoadPlace {
            segment: piece.segment,
            distance,
        };
        (
            place,
            segment.position_at(distance),
            segment.direction_at(distance),
        )
    }

    /// The end of the road where the path of a car stops, if it does.
    fn dead_end(&self, car: &Car) -> Option<(f64, DVec2)> {
        let piece = car.path.back()?;
        let segment = &self.network.segments[piece.segment];
        segment.next.is_empty().then(|| {
            let end = segment.position_at(segment.length());
            (piece.start + segment.length(), end)
        })
    }

    /// The only way from there ends in sight of the viewer: a car would stop at the end and stay there,
    /// then others behind it.
    fn leads_to_near_end(&self, mut segment: usize, viewer: DVec2) -> bool {
        // Bounded: a ring road has no end.
        for _ in 0..LONGEST_LANE_CHAIN {
            let current = &self.network.segments[segment];
            match current.next[..] {
                [] => {
                    let end = current.position_at(current.length());
                    return end.distance(viewer) <= KEEP_RANGE + 10.0;
                }
                [only] => segment = only,
                _ => return false,
            }
        }
        false
    }

    /// Bumpers of a car, rear then front, along its path.
    fn extent(&self, car: &Car) -> (f64, f64) {
        let kind = &self.kinds[car.kind];
        let front = car.travelled + kind.front_axle;
        (front - kind.length, front)
    }

    /// Writes on each segment the cars that are on it.
    fn register_cars(&mut self) {
        for segment in self.occupied.drain(..) {
            self.occupancy[segment].clear();
        }
        for index in 0..self.cars.len() {
            self.register(index);
        }
    }

    fn register(&mut self, index: usize) {
        let car = &self.cars[index];
        let (rear, front) = self.extent(car);
        for piece in &car.path {
            let length = self.network.segments[piece.segment].length();
            if piece.start <= front && piece.start + length >= rear {
                let occupants = &mut self.occupancy[piece.segment];
                if occupants.is_empty() {
                    self.occupied.push(piece.segment);
                }
                occupants.push(Occupant {
                    car: index,
                    rear: rear - piece.start,
                    front: front - piece.start,
                });
            }
        }
    }

    /// Finds what has come within range of the viewer, and fills it with cars.
    fn refresh(&mut self, conditions: &Conditions<'_>, has_jumped: bool) {
        let viewer = conditions.viewer;
        let low = cell(viewer - ACTIVE_RANGE, CHUNK_CELL);
        let high = cell(viewer + ACTIVE_RANGE, CHUNK_CELL);
        let mut active = Vec::new();
        for east in low.0..=high.0 {
            for south in low.1..=high.1 {
                let chunks = self.network.chunk_cells.get(&(east, south));
                active.extend(chunks.into_iter().flatten().copied().filter(|chunk| {
                    self.network.chunks[*chunk].middle.distance(viewer) <= ACTIVE_RANGE
                }));
            }
        }
        active.sort_unstable();
        let entered: Vec<usize> = active
            .iter()
            .copied()
            .filter(|chunk| !self.is_chunk_active[*chunk])
            .collect();
        for chunk in self.active_chunks.drain(..) {
            self.is_chunk_active[chunk] = false;
        }
        for chunk in &active {
            self.is_chunk_active[*chunk] = true;
        }
        self.active_chunks = active;
        self.fill(&entered, conditions, has_jumped);

        let network = &self.network;
        let is_active = &self.is_chunk_active;
        let is_entry = |chunk: &usize| {
            let segment = &network.segments[network.chunks[*chunk].lane];
            if segment.chunks.start != *chunk {
                return !is_active[*chunk - 1];
            }
            let mut feeders = segment.feeders.iter();
            !feeders.any(|feeder| is_active[network.segments[*feeder].chunks.end - 1])
        };
        let chunks = self.active_chunks.iter().copied();
        self.entry_chunks = chunks.filter(is_entry).collect();
        let usual = self.active_chunks.iter().map(|&number| {
            let chunk = self.network.chunks[number];
            self.cars_per_kilometre(chunk.lane, conditions) * (chunk.end - chunk.start) / 1000.0
        });
        self.usual_count = usual.sum();
    }

    fn cars_per_kilometre(&self, lane: usize, conditions: &Conditions<'_>) -> f64 {
        self.network.segments[lane].busiest
            * density_at(conditions.clock_seconds)
            * conditions.density
    }

    fn fill(&mut self, chunks: &[usize], conditions: &Conditions<'_>, has_jumped: bool) {
        // Distance to the viewer, lane and place of the front axle.
        let mut places: Vec<(f64, usize, f64)> = Vec::new();
        for &number in chunks {
            let chunk = self.network.chunks[number];
            if self.leads_to_near_end(chunk.lane, conditions.viewer) {
                continue;
            }
            let length = chunk.end - chunk.start;
            let expected = self.cars_per_kilometre(chunk.lane, conditions) * length / 1000.0;
            let key = [self.seed, 2, number as u64, self.step_count];
            let extra = usize::from(share(&key) < expected.fract());
            let count = expected as usize + extra;
            for index in 0..count {
                let jitter = 0.25 + 0.5 * share(&[roll(&key), index as u64]);
                let distance = chunk.start + length * (index as f64 + jitter) / count as f64;
                let segment = &self.network.segments[chunk.lane];
                let away = segment.position_at(distance).distance(conditions.viewer);
                if away <= ACTIVE_RANGE && (has_jumped || away > KEEP_RANGE) {
                    places.push((away, chunk.lane, distance));
                }
            }
        }
        places.sort_by(|first, second| first.0.total_cmp(&second.0));
        places.truncate(conditions.most_cars.saturating_sub(self.cars.len()));
        // From the front of each lane, so that each car sees the one it follows.
        places.sort_by(|first, second| first.1.cmp(&second.1).then(second.2.total_cmp(&first.2)));
        let margin = STANDSTILL_GAP + 1.0;
        for (_, lane, distance) in places {
            self.try_spawn(lane, Some(distance), margin);
        }
    }

    fn let_cars_enter(&mut self, conditions: &Conditions<'_>) {
        let most_cars = (self.usual_count * MOST_CROWDED).ceil() as usize;
        let most_cars = most_cars.min(conditions.most_cars);
        let entry_chunks = std::mem::take(&mut self.entry_chunks);
        for &number in &entry_chunks {
            let chunk = self.network.chunks[number];
            let segment = &self.network.segments[chunk.lane];
            let rate = self.cars_per_kilometre(chunk.lane, conditions) * segment.limit / 1000.0;
            let position = segment.position_at(chunk.start);
            let is_far = position.distance(conditions.viewer) > ENTRY_RANGE;
            self.entry_credit[number] += rate * CAR_STEP_SECONDS;
            if self.entry_credit[number] >= 1.0 {
                self.entry_credit[number] -= 1.0;
                let is_useless = self.leads_to_near_end(chunk.lane, conditions.viewer);
                if is_far && !is_useless && self.cars.len() < most_cars {
                    // The middle of a chunk at the edge is within range, unlike its start.
                    let place = (chunk.start > 0.0).then_some((chunk.start + chunk.end) / 2.0);
                    self.try_spawn(chunk.lane, place, 15.0);
                }
            }
        }
        self.entry_chunks = entry_chunks;
    }

    fn pick_kind(&self, id: u64) -> Option<usize> {
        let total: u64 = self.kinds.iter().map(|kind| u64::from(kind.weight)).sum();
        let mut pick = roll(&[self.seed, 3, id]).checked_rem(total)?;
        self.kinds.iter().position(|kind| {
            let weight = u64::from(kind.weight);
            let is_this_one = pick < weight;
            pick = pick.saturating_sub(weight);
            is_this_one
        })
    }

    /// Puts a car on a lane, with its front axle at `distance`, or just inside the start of the lane.
    /// Not where it would be too close to another one, or on a level crossing.
    fn try_spawn(&mut self, lane: usize, distance: Option<f64>, margin: f64) {
        let id = self.next_id;
        let Some(kind_number) = self.pick_kind(id) else {
            return;
        };
        let kind = self.kinds[kind_number];
        let travelled = distance.unwrap_or(kind.length - kind.front_axle);
        let front = travelled + kind.front_axle;
        let rear = front - kind.length;
        let segment = &self.network.segments[lane];
        if rear < 0.0 || front > segment.length() {
            return;
        }
        let is_on_crossing = segment
            .zones
            .iter()
            .any(|zone| front > zone.stop - 5.0 && rear < zone.end);
        let is_taken = self.occupancy[lane]
            .iter()
            .any(|other| other.front > rear - margin && other.rear < front + margin);
        if is_on_crossing || is_taken {
            return;
        }
        // The nearest thing that the car may have to stop for.
        let leads_to_a_stop = segment.next.iter().any(|next| {
            let next = &self.network.segments[*next];
            next.junction.is_some()
                || next
                    .next
                    .iter()
                    .any(|after| !self.network.segments[*after].zones.is_empty())
        });
        let obstacle = self.occupancy[lane]
            .iter()
            .map(|other| other.rear)
            .chain(segment.zones.iter().map(|zone| zone.stop))
            .chain(leads_to_a_stop.then(|| segment.length()))
            .filter(|place| *place >= front)
            .fold(f64::INFINITY, f64::min);
        let temper = 0.9 + 0.18 * share(&[self.seed, 4, id]);
        let stopping = (2.0 * COMFORTABLE_BRAKING * (obstacle - front - 5.0).max(0.0)).sqrt();
        let speed = (temper * segment.speed_at(travelled)).min(stopping);
        let paint = roll(&[self.seed, 5, id]) % kind.paint_count.max(1) as u64;
        self.cars.push(Car {
            id,
            kind: kind_number,
            paint: paint as usize,
            temper,
            travelled,
            previous_travelled: travelled,
            speed,
            path: VecDeque::from([Piece {
                segment: lane,
                start: 0.0,
            }]),
            choices: 0,
            recent: VecDeque::new(),
            claimed_end: None,
            holds: Vec::new(),
            waiting_since: None,
            is_braking: false,
            crossing: None,
        });
        self.next_id += 1;
        self.register(self.cars.len() - 1);
    }

    /// Chooses the way of each car, far enough ahead. The cars are registered again, on their new
    /// segments too.
    fn extend_paths(&mut self, viewer: DVec2) {
        let mut cars = std::mem::take(&mut self.cars);
        let network = &self.network;
        for car in &mut cars {
            while let Some(last) = car.path.back().copied() {
                let segment = &network.segments[last.segment];
                let end = last.start + segment.length();
                if end - car.travelled > PATH_AHEAD || segment.next.is_empty() {
                    break;
                }
                let ways = segment.next.iter().copied();
                let mut ways: Vec<usize> = ways
                    .filter(|&way| !self.leads_to_near_end(way, viewer))
                    .collect();
                if ways.is_empty() {
                    ways.clone_from(&segment.next);
                }
                // Drivers go somewhere: not round the same block, and rather by the larger roads.
                let lane_after = |way: usize| network.segments[way].next.first().copied();
                let known =
                    |way: &usize| lane_after(*way).is_some_and(|to| car.recent.contains(&to));
                if !ways.iter().all(known) {
                    ways.retain(|way| !known(way));
                }
                let weight = |way: usize| {
                    let to = lane_after(way).unwrap_or(way);
                    network.segments[to].busiest.max(0.1)
                };
                let total: f64 = ways.iter().map(|&way| weight(way)).sum();
                let mut pick = share(&[self.seed, 6, car.id, car.choices]) * total;
                let chosen = ways.iter().position(|&way| {
                    pick -= weight(way);
                    pick < 0.0
                });
                let chosen = ways[chosen.unwrap_or(ways.len() - 1)];
                car.choices += 1;
                if network.segments[chosen].busiest > 0.0 {
                    car.recent.push_back(chosen);
                    if car.recent.len() > REMEMBERED_LANES {
                        car.recent.pop_front();
                    }
                }
                car.path.push_back(Piece {
                    segment: chosen,
                    start: end,
                });
            }
        }
        self.cars = cars;
        self.register_cars();
    }

    fn sight(&self, index: usize) -> Sight {
        let car = &self.cars[index];
        let (rear, front) = self.extent(car);
        let mut ahead: Vec<Ahead> = Vec::new();
        let mut places: Vec<(f64, f64, u32)> = Vec::new();
        for piece in &car.path {
            for occupant in &self.occupancy[piece.segment] {
                let other = &self.cars[occupant.car];
                let other_front = piece.start + occupant.front;
                let is_ahead = other_front > front || (other_front == front && other.id < car.id);
                if occupant.car == index || !is_ahead {
                    continue;
                }
                let other_rear = piece.start + occupant.rear;
                match ahead.iter_mut().find(|known| known.car == occupant.car) {
                    Some(known) => known.rear = known.rear.min(other_rear),
                    None => ahead.push(Ahead {
                        car: occupant.car,
                        rear: other_rear,
                        speed: other.speed,
                        length: self.kinds[other.kind].length,
                    }),
                }
            }
            places.extend(
                self.network.segments[piece.segment]
                    .zones
                    .iter()
                    .map(|zone| (piece.start + zone.stop, piece.start + zone.end, zone.id))
                    .filter(|(_, end, _)| *end > rear),
            );
        }
        ahead.sort_by(|first, second| first.rear.total_cmp(&second.rear));
        places.sort_by(|first, second| first.0.total_cmp(&second.0));
        let mut zones: Vec<Zone> = Vec::new();
        for (stop, end, crossing) in places {
            match zones.last_mut() {
                Some(zone) if stop <= zone.end + MERGED_ZONE_GAP => {
                    zone.end = zone.end.max(end);
                    zone.crossings.push(crossing);
                }
                _ => zones.push(Zone {
                    stop,
                    end,
                    crossings: vec![crossing],
                }),
            }
        }
        Sight { ahead, zones }
    }

    /// The first junction ahead on the path that the car does not have: where it enters and leaves it.
    fn next_junction(&self, car: &Car) -> Option<(usize, f64, f64)> {
        let (_, front) = self.extent(car);
        let segment = |piece: &Piece| &self.network.segments[piece.segment];
        let (index, piece, junction) = car.path.iter().enumerate().find_map(|(index, piece)| {
            let junction = segment(piece).junction?;
            (!car.holds_at(junction, piece.start) && piece.start >= front - 0.01)
                .then_some((index, piece, junction))
        })?;
        let mut exit = piece.start + segment(piece).length();
        for piece in car.path.iter().skip(index + 1) {
            let segment = segment(piece);
            if segment.junction == Some(junction) {
                exit = piece.start + segment.length();
            } else if segment.link != Some(junction) {
                break;
            }
        }
        Some((junction, piece.start, exit))
    }

    /// Whether the car can leave what ends at `end` and stand beyond it, behind those that will have
    /// to stand there too. `granted` is where the car enters and leaves a junction that it would have.
    fn has_room(&self, index: usize, sight: &Sight, end: f64, granted: Option<(f64, f64)>) -> bool {
        let car = &self.cars[index];
        let (_, front) = self.extent(car);
        let mut needed = self.kinds[car.kind].length + STANDSTILL_GAP + ROOM_SLACK;
        let mut limit = f64::INFINITY;
        for other in &sight.ahead {
            if other.rear > end {
                limit = other.rear;
                break;
            }
            needed += other.length + STANDSTILL_GAP;
        }
        if let Some(zone) = sight.zones.iter().find(|zone| zone.stop > end) {
            limit = limit.min(zone.stop);
        }
        for piece in &car.path {
            let Some(junction) = self.network.segments[piece.segment].junction else {
                continue;
            };
            let is_open = granted.is_some_and(|ends| is_within(piece.start, ends))
                || car.holds_at(junction, piece.start);
            if !is_open && piece.start >= front - 0.01 {
                limit = limit.min(piece.start);
            }
        }
        if let Some((dead_end, _)) = self.dead_end(car) {
            limit = limit.min(dead_end);
        }
        limit - end >= needed
    }

    fn junction_request(
        &self,
        index: usize,
        conditions: &Conditions<'_>,
    ) -> Option<JunctionRequest> {
        let car = &self.cars[index];
        let (junction, entry, exit) = self.next_junction(car)?;
        let (_, front) = self.extent(car);
        let length = self.kinds[car.kind].length;
        let sight = self.sight(index);
        let room_length = length + STANDSTILL_GAP + ROOM_SLACK;
        let is_near = entry - front <= claim_distance(car.speed, JUNCTION_MARGIN)
            || sight.zones.iter().any(|zone| {
                (front..entry).contains(&zone.stop)
                    && entry - zone.end < room_length
                    && zone.stop - front <= claim_distance(car.speed, CLAIM_MARGIN)
            });
        let is_first = sight.ahead.iter().all(|other| other.rear >= entry);
        let is_lit = |zone: &Zone| {
            zone.crossings
                .iter()
                .any(|id| (conditions.are_lights_on)(*id))
        };
        let stops_before = sight.zones.iter().any(|zone| {
            (front..entry).contains(&zone.stop)
                && is_lit(zone)
                && can_stop(car.speed, zone.stop - front)
        });
        if !is_near || !is_first || stops_before {
            return None;
        }
        // A crossing just after the junction must be crossed in the same go.
        let after = sight
            .zones
            .iter()
            .find(|zone| zone.stop >= entry && zone.stop - exit < room_length);
        let has_room = match after {
            Some(zone) => {
                let end = zone.end.max(exit);
                !is_lit(zone) && self.has_room(index, &sight, end, Some((entry, exit)))
            }
            None => self.has_room(index, &sight, exit, Some((entry, exit))),
        };
        let approach = car
            .path
            .iter()
            .take_while(|piece| piece.start < entry)
            .last()?;
        Some(JunctionRequest {
            junction,
            is_minor: !self.network.segments[approach.segment].is_main,
            since: car.waiting_since.unwrap_or(self.step_count),
            id: car.id,
            car: index,
            entry,
            exit,
            has_room,
        })
    }

    /// Every metre of the travel of a car between two places of it.
    fn way_between(&self, car: &Car, entry: f64, exit: f64) -> Vec<DVec2> {
        let count = (exit - entry).ceil().max(1.0) as usize;
        (0..=count)
            .map(|index| {
                let travelled = entry + (exit - entry) * index as f64 / count as f64;
                self.place(car, travelled).1
            })
            .collect()
    }

    fn first_curve(car: &Car, entry: f64) -> Option<usize> {
        let mut pieces = car.path.iter();
        let piece = pieces.find(|piece| (piece.start - entry).abs() < 0.01)?;
        Some(piece.segment)
    }

    /// Whether the way of a car is clear of what the cars that have the junction still have to go along,
    /// with their rear. One that follows another one on the same curve looks at it.
    fn is_way_free(&self, request: &JunctionRequest) -> bool {
        let car = &self.cars[request.car];
        let way = self.way_between(car, request.entry, request.exit);
        let first_curve = Self::first_curve(car, request.entry);
        let holders = self.holders[request.junction].iter();
        holders
            .filter_map(|id| self.cars.iter().find(|car| car.id == *id))
            .all(|holder| {
                let (rear, _) = self.extent(holder);
                let holds = holder.holds.iter();
                holds
                    .filter(|hold| hold.junction == request.junction && hold.exit > rear)
                    .all(|hold| {
                        let is_same = hold.exit - hold.entry == request.exit - request.entry
                            && first_curve.is_some()
                            && first_curve == Self::first_curve(holder, hold.entry);
                        is_same
                            || self
                                .way_between(holder, rear.max(hold.entry), hold.exit)
                                .iter()
                                .all(|place| {
                                    way.iter().all(|other| {
                                        place.distance_squared(*other) >= PASSING_DISTANCE.powi(2)
                                    })
                                })
                    })
            })
    }

    fn grant_junctions(&mut self, conditions: &Conditions<'_>) {
        let mut requests: Vec<JunctionRequest> = (0..self.cars.len())
            .filter_map(|index| self.junction_request(index, conditions))
            .collect();
        for car in &mut self.cars {
            car.waiting_since = None;
        }
        for request in &requests {
            self.cars[request.car].waiting_since = Some(request.since);
        }
        requests.sort_by_key(|request| {
            (
                request.junction,
                request.is_minor,
                request.since,
                request.id,
            )
        });
        for group in requests.chunk_by(|first, second| first.junction == second.junction) {
            let junction = group[0].junction;
            let is_empty = self.network.junctions[junction]
                .iter()
                .all(|curve| self.occupancy[*curve].is_empty());
            let holders = &self.holders[junction];
            let is_blocked = (self.cars.iter())
                .filter(|car| holders.contains(&car.id))
                .all(|car| {
                    // One that goes over rails counts on its room beyond them.
                    let (rear, _) = self.extent(car);
                    car.speed < 0.5 && car.claimed_end.is_none_or(|end| end <= rear)
                });
            let is_impatient =
                |request: &&JunctionRequest| self.step_count - request.since > PATIENCE_STEPS;
            // Without room it would stop in the junction: only when a whole ring of streets is full.
            let is_desperate = |request: &&JunctionRequest| {
                request.has_room && is_impatient(request)
                    || self.step_count - request.since > DESPERATE_STEPS
            };
            let forced = group
                .iter()
                .find(is_desperate)
                .filter(|_| is_empty && is_blocked);
            // Nobody else goes before the one that has waited too long, or it would wait for ever beside
            // a busy road.
            let next = || {
                let mut ready = group.iter().filter(|request| request.has_room);
                match ready.clone().find(is_impatient) {
                    Some(first) => self.is_way_free(first).then_some(first),
                    None => ready.find(|request| self.is_way_free(request)),
                }
            };
            let Some(winner) = forced.or_else(next) else {
                continue;
            };
            if forced.is_some() {
                let former = std::mem::take(&mut self.holders[junction]);
                for car in self.cars.iter_mut().filter(|car| former.contains(&car.id)) {
                    car.holds.retain(|hold| hold.junction != junction);
                }
            }
            self.holders[junction].push(winner.id);
            let car = &mut self.cars[winner.car];
            car.waiting_since = None;
            car.holds.push(Hold {
                junction,
                entry: winner.entry,
                exit: winner.exit,
            });
        }
    }

    /// The speed that the driver would take with a free road, slower before what is slower.
    fn desired_speed(&self, car: &Car) -> f64 {
        let mut desired = f64::INFINITY;
        for piece in &car.path {
            let segment = &self.network.segments[piece.segment];
            let ahead = piece.start - car.travelled;
            if ahead > 0.0 {
                let entry = car.temper * segment.speed_at(0.0);
                desired = desired.min((entry * entry + 2.0 * ANTICIPATION_BRAKING * ahead).sqrt());
            } else if -ahead <= segment.length() {
                desired = desired.min(car.temper * segment.speed_at(-ahead));
            }
        }
        desired.max(1.0)
    }

    fn drive(&self, index: usize, conditions: &Conditions<'_>) -> Motion {
        let car = &self.cars[index];
        let (rear, front) = self.extent(car);
        let speed = car.speed;
        let sight = self.sight(index);

        let mut claimed_end = car.claimed_end;
        let mut zone_line = None;
        if let Some(zone) = sight.zones.iter().find(|zone| zone.stop >= front - 1e-6) {
            let distance = zone.stop - front;
            let is_lit = zone
                .crossings
                .iter()
                .any(|id| (conditions.are_lights_on)(*id));
            let is_claimed = claimed_end.is_some_and(|end| (end - zone.end).abs() < 1.0);
            if is_lit {
                if can_stop(speed, distance.max(0.0)) {
                    claimed_end = None;
                    zone_line = Some(zone.stop);
                }
            } else if !is_claimed && distance <= claim_distance(speed, CLAIM_MARGIN) {
                if self.has_room(index, &sight, zone.end, None) {
                    claimed_end = Some(zone.end);
                } else if can_stop(speed, distance.max(0.0)) {
                    zone_line = Some(zone.stop);
                }
            }
        }

        // The next ones may be lit already, too close to stop once the first one is behind.
        for zone in sight.zones.iter().filter(|zone| zone.stop > front).skip(1) {
            let mut crossings = zone.crossings.iter();
            let is_lit = crossings.any(|id| (conditions.are_lights_on)(*id));
            if zone_line.is_none() && is_lit && can_stop(speed, zone.stop - front) {
                zone_line = Some(zone.stop);
            }
        }

        let junction_line = self.next_junction(car).map(|(_, entry, _)| entry);
        let dead_end_line = self.dead_end(car).and_then(|(place, position)| {
            let is_in_sight = position.distance(conditions.viewer) <= KEEP_RANGE + 10.0;
            is_in_sight.then_some(place)
        });

        // At the end of a road, for as long as the viewer looks at it.
        let is_parked = dead_end_line.is_some_and(|line| line - front < 2.0);

        let desired = self.desired_speed(car);
        let free = (ACCELERATION * (1.0 - (speed / desired).powi(4))).max(-COMFORTABLE_BRAKING);
        let follow = |gap: f64, leader_speed: f64| {
            let closing = speed * (speed - leader_speed)
                / (2.0 * (ACCELERATION * COMFORTABLE_BRAKING).sqrt());
            let wanted = STANDSTILL_GAP + (speed * HEADWAY + closing).max(0.0);
            free - ACCELERATION * (wanted / gap.max(0.1)).powi(2)
        };
        let mut acceleration = free;
        // Metres that the car may advance.
        let mut room = f64::INFINITY;
        if let Some(leader) = sight.ahead.first() {
            acceleration = acceleration.min(follow(leader.rear - front, leader.speed));
            room = room.min(leader.rear - front - 0.1);
        }
        for line in [zone_line, junction_line, dead_end_line]
            .into_iter()
            .flatten()
        {
            let needed = speed * speed / (2.0 * (line - front).max(0.3));
            let braking = follow(line + STANDSTILL_GAP - LINE_GAP - front, 0.0)
                .max(-(1.3 * needed).max(COMFORTABLE_BRAKING));
            acceleration = acceleration.min(braking);
            room = room.min(line - front);
        }
        acceleration = acceleration.max(-HARDEST_BRAKING);

        let mut new_speed = (speed + acceleration * CAR_STEP_SECONDS).max(0.0);
        let mut advance = (speed + new_speed) / 2.0 * CAR_STEP_SECONDS;
        if advance > room {
            advance = room.max(0.0);
            new_speed = new_speed.min(advance / CAR_STEP_SECONDS);
        }
        let crossing = sight
            .zones
            .iter()
            .find(|zone| front + advance > zone.stop && rear + advance < zone.end)
            .map(|zone| zone.crossings[0]);
        Motion {
            travelled: car.travelled + advance,
            speed: new_speed,
            is_braking: (new_speed < 0.1 && !is_parked)
                || speed - new_speed > BRAKE_LIGHT_BRAKING * CAR_STEP_SECONDS,
            claimed_end,
            crossing,
            stops_at: zone_line,
        }
    }

    fn move_cars(&mut self, conditions: &Conditions<'_>) {
        // All decide from the same state: those ahead can only have gone farther.
        let motions: Vec<Motion> = (0..self.cars.len())
            .map(|index| self.drive(index, conditions))
            .collect();
        for (car, motion) in self.cars.iter_mut().zip(motions) {
            let kind = &self.kinds[car.kind];
            car.previous_travelled = car.travelled;
            car.travelled = motion.travelled;
            car.speed = motion.speed;
            car.is_braking = motion.is_braking;
            car.claimed_end = motion.claimed_end;
            car.crossing = motion.crossing;
            let front = car.travelled + kind.front_axle;
            let rear = front - kind.length;
            let holders = &mut self.holders;
            car.holds.retain(|hold| {
                let is_left = rear > hold.exit;
                let is_given_back = motion
                    .stops_at
                    .is_some_and(|line| line < hold.entry && front <= hold.entry);
                if is_left || is_given_back {
                    give_back(&mut holders[hold.junction], car.id);
                }
                !is_left && !is_given_back
            });
            let passed = car.previous_travelled + kind.front_axle - kind.length - 1.0;
            while car.path.len() > 1 && car.path[1].start <= passed {
                car.path.pop_front();
            }
        }
    }

    /// Also those that wait for ever in a ring of full streets, when nobody looks at them closely.
    fn remove_cars(&mut self, viewer: DVec2) {
        let removed: Vec<bool> = self
            .cars
            .iter()
            .map(|car| {
                let (_, position, _) = self.place(car, car.travelled);
                let is_gone = self.dead_end(car).is_some_and(|(end, place)| {
                    self.extent(car).1 >= end - 1.5 && place.distance(viewer) > KEEP_RANGE + 10.0
                });
                let waited = car.waiting_since.map_or(0, |since| self.step_count - since);
                let is_hopeless = HOPELESS
                    .iter()
                    .any(|(steps, range)| waited > *steps && position.distance(viewer) > *range);
                is_gone || is_hopeless || position.distance(viewer) > ACTIVE_RANGE
            })
            .collect();
        let mut removed = removed.into_iter();
        let holders = &mut self.holders;
        self.cars.retain(|car| {
            let is_removed = removed.next().unwrap_or(false);
            if is_removed {
                for hold in &car.holds {
                    give_back(&mut holders[hold.junction], car.id);
                }
            }
            !is_removed
        });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use railer_scenery::terrain::{GroundSurface, Road};

    use super::super::network::CrossingPlace;
    use super::*;

    const KIND: CarKind = CarKind {
        length: 4.5,
        wheelbase: 2.7,
        front_axle: 0.9,
        weight: 1,
        paint_count: 3,
    };
    /// Metres from the middle of the crossing to each stop line.
    const HALF_ZONE: f64 = 6.0;

    /// A road from west to east with a level crossing in its middle.
    fn traffic() -> RoadTraffic {
        let road = Road {
            shape: vec![DVec2::new(-500.0, 0.0), DVec2::new(500.0, 0.0)],
            surface: GroundSurface::Asphalt,
            width: 6.0,
            lane_count: 2,
            is_main: true,
        };
        let crossing = CrossingPlace {
            id: 7,
            position: DVec2::ZERO,
            direction: DVec2::X,
            half_length: HALF_ZONE,
            half_width: 3.0,
        };
        let network = RoadNetwork::new(&[road], &[crossing], &[DVec2::ZERO], ACTIVE_RANGE);
        RoadTraffic::new(Arc::new(network), vec![KIND], 42)
    }

    fn step(traffic: &mut RoadTraffic, are_lights_on: bool) {
        let lights = move |_: u32| are_lights_on;
        traffic.step(&Conditions {
            viewer: DVec2::new(0.0, 300.0),
            clock_seconds: 8.0 * 3600.0,
            density: 4.0,
            most_cars: 200,
            are_lights_on: &lights,
        });
    }

    /// Where the front bumper is, counted in the direction of the car from the middle of the crossing,
    /// and whether the car goes east.
    fn along(car: &CarView) -> (f64, bool) {
        let direction = (car.front_axle - car.rear_axle).normalize();
        let bumper = car.front_axle + direction * KIND.front_axle;
        (bumper.dot(direction), direction.x > 0.0)
    }

    fn is_in_zone(car: &CarView) -> bool {
        let (front, _) = along(car);
        front > -HALF_ZONE + 0.01 && front - KIND.length < HALF_ZONE - 0.01
    }

    #[test]
    fn cars_wait_before_the_line_and_start_again_after() {
        let mut traffic = traffic();
        for _ in 0..600 {
            step(&mut traffic, true);
            assert!(!traffic.cars(1.0).any(|car| is_in_zone(&car)));
        }
        let waiting: Vec<u64> = traffic
            .cars(1.0)
            .filter(|car| car.speed < 0.1 && along(car).0 > -HALF_ZONE - 3.0 && along(car).0 < 0.0)
            .map(|car| car.id)
            .collect();
        assert!(!waiting.is_empty());
        for _ in 0..150 {
            step(&mut traffic, false);
        }
        assert!(
            traffic
                .cars(1.0)
                .any(|car| waiting.contains(&car.id) && along(&car).0 > HALF_ZONE)
        );
    }

    #[test]
    fn no_car_stands_on_the_crossing_and_none_overlap() {
        let mut traffic = traffic();
        for number in 0..6000 {
            step(&mut traffic, number % 300 < 150);
            let cars: Vec<CarView> = traffic.cars(1.0).collect();
            for (index, car) in cars.iter().enumerate() {
                assert!(
                    car.speed > 0.05 || !is_in_zone(car),
                    "step {number}: {car:?}"
                );
                let (front, is_eastwards) = along(car);
                for other in &cars[index + 1..] {
                    let (other_front, is_other_eastwards) = along(other);
                    if is_eastwards == is_other_eastwards {
                        let gap = (front - other_front).abs();
                        assert!(gap >= KIND.length, "step {number}: {gap}");
                    }
                }
            }
        }
    }

    #[test]
    fn nobody_waits_forever_between_two_close_junctions() {
        let road = |points: [[f64; 2]; 2]| Road {
            shape: points.map(DVec2::from).to_vec(),
            surface: GroundSurface::Asphalt,
            width: 6.0,
            lane_count: 2,
            is_main: false,
        };
        let roads = [
            road([[-400.0, 0.0], [0.0, 0.0]]),
            road([[0.0, 0.0], [15.0, 0.0]]),
            road([[15.0, 0.0], [400.0, 0.0]]),
            road([[0.0, 0.0], [0.0, -400.0]]),
            road([[15.0, 0.0], [15.0, 400.0]]),
        ];
        let network = RoadNetwork::new(&roads, &[], &[DVec2::ZERO], ACTIVE_RANGE);
        assert!(network.junctions.iter().any(Vec::is_empty), "both are one");
        let mut traffic = RoadTraffic::new(Arc::new(network), vec![KIND], 7);
        let mut standing: BTreeMap<u64, u32> = BTreeMap::new();
        for number in 0..6000 {
            step(&mut traffic, false);
            // Those at the dead ends, which the viewer sees, stay there.
            let near = |car: &CarView| car.front_axle.length() < 100.0;
            for car in traffic.cars(1.0).filter(near) {
                let steps = standing.entry(car.id).or_default();
                *steps = if car.speed < 0.1 { *steps + 1 } else { 0 };
                assert!(*steps < 1200, "step {number}: {car:?}");
            }
        }
        assert!(standing.len() > 20);
    }

    #[test]
    fn the_same_seed_gives_the_same_cars() {
        let mut both = [traffic(), traffic()];
        for number in 0..300 {
            for traffic in &mut both {
                step(traffic, number > 200);
            }
        }
        let [first, second] = both.map(|traffic| traffic.cars(0.5).collect::<Vec<_>>());
        assert!(!first.is_empty());
        assert_eq!(first, second);
    }

    #[test]
    fn cars_come_from_afar_on_roads_that_start_empty() {
        let mut traffic = traffic();
        let viewer = DVec2::new(0.0, 20.0);
        let conditions = Conditions {
            viewer,
            clock_seconds: 8.0 * 3600.0,
            density: 4.0,
            most_cars: 200,
            are_lights_on: &|_| false,
        };
        traffic.start_empty(&conditions);
        let mut known = std::collections::BTreeSet::new();
        for _ in 0..1200 {
            traffic.step(&conditions);
            for car in traffic.cars(1.0) {
                let is_new = known.insert(car.id);
                assert!(!is_new || car.front_axle.distance(viewer) > 200.0);
            }
        }
        assert!(known.len() > 3, "{}", known.len());
    }

    #[test]
    fn cars_drive_on_the_right() {
        let mut traffic = traffic();
        step(&mut traffic, false);
        let cars: Vec<CarView> = traffic.cars(1.0).collect();
        assert!(!cars.is_empty());
        for car in cars {
            // Eastwards, the right is to the south: towards +z.
            let (_, is_eastwards) = along(&car);
            assert_eq!(car.front_axle.y > 0.0, is_eastwards);
        }
    }

    /// Roads along both sides of the rails, too close for a car to wait between them and a junction, and a
    /// dead end in front of the viewer.
    #[test]
    fn traffic_never_jams_beside_the_track() {
        let road = |points: [[f64; 2]; 2]| Road {
            shape: points.map(DVec2::from).to_vec(),
            surface: GroundSurface::Asphalt,
            width: 6.0,
            lane_count: 2,
            is_main: false,
        };
        let roads = [
            road([[-17.0, -500.0], [-17.0, 0.0]]),
            road([[-17.0, 0.0], [-17.0, 500.0]]),
            road([[17.0, -500.0], [17.0, 0.0]]),
            road([[17.0, 0.0], [17.0, 100.0]]),
            road([[17.0, 100.0], [17.0, 500.0]]),
            road([[-17.0, 0.0], [17.0, 0.0]]),
            road([[17.0, 100.0], [70.0, 100.0]]),
        ];
        let crossing = CrossingPlace {
            id: 7,
            position: DVec2::ZERO,
            direction: DVec2::X,
            half_length: HALF_ZONE,
            half_width: 3.0,
        };
        let network = RoadNetwork::new(&roads, &[crossing], &[DVec2::ZERO], ACTIVE_RANGE);
        let mut traffic = RoadTraffic::new(Arc::new(network), vec![KIND], 42);
        // Where each car stands, and since which step.
        let mut stops: BTreeMap<u64, (DVec2, u32)> = BTreeMap::new();
        for number in 0..12_000 {
            let lights = move |_: u32| number % 1800 < 500;
            traffic.step(&Conditions {
                viewer: DVec2::ZERO,
                clock_seconds: 8.0 * 3600.0,
                density: 5.0,
                most_cars: 80,
                are_lights_on: &lights,
            });
            for car in traffic.cars(1.0) {
                let stop = stops.entry(car.id).or_insert((car.front_axle, number));
                if stop.0.distance(car.front_axle) > 0.5 {
                    *stop = (car.front_axle, number);
                }
                assert!(number - stop.1 < 4000, "step {number}: {car:?}");
            }
        }
        assert!(stops.len() > 50, "only {} cars", stops.len());
    }

    /// Before the junction, and for the side where the wheels turn then.
    #[test]
    fn cars_tell_where_they_turn() {
        let road = |points: [[f64; 2]; 2]| Road {
            shape: points.map(DVec2::from).to_vec(),
            surface: GroundSurface::Asphalt,
            width: 6.0,
            lane_count: 2,
            is_main: false,
        };
        let roads = [
            road([[-500.0, 0.0], [0.0, 0.0]]),
            road([[0.0, 0.0], [500.0, 0.0]]),
            road([[0.0, 0.0], [0.0, 500.0]]),
        ];
        let network = RoadNetwork::new(&roads, &[], &[DVec2::ZERO], ACTIVE_RANGE);
        let mut traffic = RoadTraffic::new(Arc::new(network), vec![KIND], 42);
        let mut told: BTreeMap<u64, Turn> = BTreeMap::new();
        let mut counts = [0, 0];
        for _ in 0..3000 {
            step(&mut traffic, false);
            for car in traffic.cars(1.0) {
                if car.steering.abs() > 0.1 {
                    let side = if car.steering > 0.0 {
                        Turn::Left
                    } else {
                        Turn::Right
                    };
                    assert_eq!(told.get(&car.id), Some(&side), "{car:?}");
                    counts[usize::from(side == Turn::Right)] += 1;
                }
                match car.turn {
                    Some(turn) => told.insert(car.id, turn),
                    None => told.remove(&car.id),
                };
            }
        }
        assert!(counts.iter().all(|count| *count > 20), "{counts:?}");
    }

    /// A road longer than the range still brings cars to someone who stays there.
    #[test]
    fn a_long_road_never_runs_dry() {
        let road = Road {
            shape: vec![DVec2::new(-3000.0, 0.0), DVec2::new(3000.0, 0.0)],
            surface: GroundSurface::Asphalt,
            width: 6.0,
            lane_count: 2,
            is_main: false,
        };
        let track = [DVec2::new(0.0, 50.0)];
        let network = RoadNetwork::new(&[road], &[], &track, 3000.0);
        let mut traffic = RoadTraffic::new(Arc::new(network), vec![KIND], 42);
        let mut counts = Vec::new();
        for _ in 0..9000 {
            step(&mut traffic, false);
            counts.push(traffic.cars.len());
        }
        let usual = counts[0] as f64;
        let later = counts[3000..].iter().sum::<usize>() as f64 / 6000.0;
        assert!(
            (0.6..1.5).contains(&(later / usual)),
            "{usual} then {later}"
        );
    }
}
