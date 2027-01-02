//! Passengers: they wait on the platforms, get on and off the trains that stop there, and sit in them.
//!
//! They only watch the world. Nothing waits for them, and nothing of them is saved: they are made again
//! from a seed around the viewer. In the same situation, they always do the same.
//!
//! They live in steps of a tenth of a second, whatever the number of images. The axes of a person are X to
//! their left, Y up and Z forward. Someone in a train has their place in the axes of its body, and moves
//! with it.

mod boarding;
mod ground;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use glam::{DQuat, DVec2, DVec3, dvec2, dvec3};
use railer_renderer::people::{Gesture, GestureMoment, PersonDescription, PersonPose};
use railer_renderer::scene::PersonInstance;
use railer_sim::track::TrackPose;
use railer_sim::train::{Train, TrainId};
use railer_sim::world::World;
use serde::Serialize;

use crate::dice::{between, pick, roll, share};
use crate::simulation::PlacedVehicle;
use boarding::{CarriedTrain, DoorKey, SeatKey};
pub use ground::{PlatformGround, survey_platforms};

pub const TICK_SECONDS: f64 = 0.1;
/// Steps of the simulation in one tick.
const STEPS_PER_TICK: u32 = 10;

/// Metres from the viewer to the middle of a platform, beyond half of its length, where it fills and
/// where it empties.
const PLATFORM_RANGE: [f64; 2] = [450.0, 650.0];
/// The same for a train.
const TRAIN_RANGE: [f64; 2] = [800.0, 1100.0];
/// Nobody appears nearer to the viewer than this, when there is a choice.
const NEAREST_ARRIVAL: f64 = 35.0;
/// Seconds that an empty platform takes to fill.
const FILLING_SECONDS: f64 = 420.0;
const MOST_WAITING: f64 = 60.0;

/// Metres per second.
const PACES: [f64; 2] = [1.15, 1.5];
const SITTING_PACE: f64 = 0.9;
/// Radians per second.
const TURNING_SPEED: f64 = 4.0;
/// Metres to a corner of the way that count as there, and to its end.
const CORNER_REACH: f64 = 0.35;
const END_REACH: f64 = 0.03;
/// Metres ahead where someone else is walked around.
const AVOIDED_RANGE: f64 = 1.1;
/// Seconds to go from a gesture to the next one, standing or walking, then to sit or get up.
const BLEND_SECONDS: f64 = 0.35;
const SITTING_BLEND_SECONDS: f64 = 0.9;
/// Of a gesture of someone who waits.
const GESTURE_SECONDS: [f64; 2] = [9.0, 28.0];
const CHILD_SHARE: f64 = 0.05;

/// What a question to the dice is about.
mod about {
    pub const MODEL: u64 = 1;
    pub const SIZE: u64 = 2;
    pub const PACE: u64 = 3;
    pub const GESTURE: u64 = 4;
    pub const GESTURE_LENGTH: u64 = 5;
    pub const HEADING: u64 = 6;
    pub const PLACE: u64 = 7;
    pub const ARRIVAL: u64 = 8;
    pub const SEAT: u64 = 9;
    pub const ALIGHTING: u64 = 10;
    pub const LINE: u64 = 11;
    pub const PHASE: u64 = 12;
    pub const EXIT: u64 = 13;
}

/// What a place is measured from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Frame {
    World,
    Body {
        train: TrainId,
        vehicle: usize,
        body: usize,
    },
}

#[derive(Clone, Copy, Debug)]
struct Waypoint {
    frame: Frame,
    position: DVec3,
    /// To be passed only when this door lets people through.
    door: Option<DoorKey>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    /// At a waiting place of a platform, both by their numbers.
    Wait { platform: usize, place: usize },
    /// Beside a door of a train, before getting on.
    Queue { platform: usize, door: DoorKey },
    /// On a seat.
    Ride(SeatKey),
    /// Off the train. The seat is kept until then, in case the door closes.
    Alight { seat: SeatKey, door: DoorKey },
    /// Out of the platform, and out of sight.
    Leave { platform: usize },
}

struct Passenger {
    id: u64,
    model: usize,
    scale: f64,
    pace: f64,
    frame: Frame,
    /// At the last tick but one, then at the last one.
    positions: [DVec3; 2],
    /// Radians around Y, in the axes of the frame: 0 looks along Z.
    headings: [f64; 2],
    walked: [f64; 2],
    way: VecDeque<Waypoint>,
    goal: Goal,
    /// Where to look once there.
    final_heading: f64,
    gesture: Gesture,
    /// Seconds of the life of the passengers.
    gesture_start: f64,
    former: Option<(Gesture, f64)>,
    next_gesture: f64,
    gesture_count: u64,
}

/// Around the viewer.
struct ActivePlatform {
    /// Who has each place of the ground.
    taken: Vec<Option<u64>>,
    next_arrival: f64,
    arrival_count: u64,
}

pub struct Passengers {
    grounds: Arc<[PlatformGround]>,
    descriptions: Vec<PersonDescription>,
    /// 1 is usual, 0 nobody.
    pub density: f64,
    step_count: u32,
    tick_count: u64,
    next_id: u64,
    people: BTreeMap<u64, Passenger>,
    platforms: BTreeMap<usize, ActivePlatform>,
    trains: BTreeMap<TrainId, CarriedTrain>,
    /// Bodies of the trains that stand at a platform, at this tick.
    poses: BTreeMap<(TrainId, usize), Vec<TrackPose>>,
}

/// What they see of the world.
pub struct Surroundings<'a> {
    pub world: &'a World,
    pub viewer: DVec3,
    /// Whether people ride in this train: not in one that only goes back to its depot.
    pub carries_passengers: &'a dyn Fn(TrainId, &Train) -> bool,
}

#[derive(Serialize)]
pub struct PlatformReport {
    pub platform: u32,
    pub station: String,
    pub places: usize,
    /// How many there should be at this hour.
    pub wanted: usize,
    pub waiting: usize,
    pub queueing: usize,
    pub leaving: usize,
}

#[derive(Serialize)]
pub struct TrainReport {
    pub train: TrainId,
    pub seats: usize,
    pub seated: usize,
    pub boarding: usize,
    pub alighting: usize,
    /// At the platform where it stands, if any.
    pub open_doors: usize,
}

impl Default for Passengers {
    fn default() -> Self {
        Self {
            grounds: Arc::new([]),
            descriptions: Vec::new(),
            density: 1.0,
            step_count: 0,
            tick_count: 0,
            next_id: 0,
            people: BTreeMap::new(),
            platforms: BTreeMap::new(),
            trains: BTreeMap::new(),
            poses: BTreeMap::new(),
        }
    }
}

/// How busy the line is, from 0 to 1.
pub fn rush(clock_seconds: f64) -> f64 {
    const HOURS: [(f64, f64); 12] = [
        (0.0, 0.06),
        (1.0, 0.0),
        (4.5, 0.0),
        (6.0, 0.35),
        (7.5, 1.0),
        (8.8, 0.9),
        (10.0, 0.45),
        (12.5, 0.55),
        (15.5, 0.55),
        (17.5, 1.0),
        (19.5, 0.5),
        (24.0, 0.06),
    ];
    let hour = (clock_seconds / 3600.0).rem_euclid(24.0);
    HOURS
        .windows(2)
        .find(|pair| hour <= pair[1].0)
        .map_or(0.0, |pair| {
            let share = (hour - pair[0].0) / (pair[1].0 - pair[0].0);
            pair[0].1 + (pair[1].1 - pair[0].1) * share
        })
}

/// On the platform at this hour, between two trains.
fn wanted_waiting(ground: &PlatformGround, clock_seconds: f64, density: f64) -> usize {
    let length = (ground.length() / 100.0).clamp(0.4, 3.5);
    let station = 1.0 + (ground.station_platform_count as f64 / 3.0).min(3.0);
    let here = between(&[ground.seed(), about::ARRIVAL], 0.7, 1.4);
    let count = 3.0 * length * station * here * rush(clock_seconds) * density;
    (count.min(MOST_WAITING).round() as usize).min(ground.places.len())
}

fn heading_of(direction: DVec3) -> f64 {
    direction.x.atan2(direction.z)
}

/// The shortest turn from one heading to another.
fn turn_between(from: f64, to: f64) -> f64 {
    (to - from + PI).rem_euclid(TAU) - PI
}

impl Passengers {
    /// Nobody comes before there are models for them.
    pub fn set_models(&mut self, descriptions: Vec<PersonDescription>) {
        self.descriptions = descriptions;
    }

    pub fn has_models(&self) -> bool {
        !self.descriptions.is_empty()
    }

    /// For another route, or a new trip. Everyone goes.
    pub fn restart(&mut self, grounds: Arc<[PlatformGround]>) {
        *self = Self {
            grounds,
            descriptions: std::mem::take(&mut self.descriptions),
            density: self.density,
            ..Self::default()
        };
    }

    /// Everyone goes, and others come.
    pub fn set_density(&mut self, density: f64) {
        self.density = density;
        let grounds = Arc::clone(&self.grounds);
        self.restart(grounds);
    }

    /// After each step of the world.
    pub fn step(&mut self, around: &Surroundings<'_>) {
        self.step_count += 1;
        if self.step_count < STEPS_PER_TICK {
            return;
        }
        self.step_count = 0;
        self.tick(around);
    }

    /// Also at once, when there is nobody yet: a paused game must not start empty.
    pub fn settle(&mut self, around: &Surroundings<'_>) {
        if self.tick_count == 0 && self.has_models() {
            self.tick(around);
        }
    }

    fn seconds(&self) -> f64 {
        self.tick_count as f64 * TICK_SECONDS
    }

    fn tick(&mut self, around: &Surroundings<'_>) {
        if !self.has_models() || self.density <= 0.0 && self.people.is_empty() {
            return;
        }
        self.tick_count += 1;
        self.follow_platforms(around);
        self.follow_trains(around);
        self.choose_moves(around);
        self.move_people();
    }

    fn follow_platforms(&mut self, around: &Surroundings<'_>) {
        let grounds = Arc::clone(&self.grounds);
        let clock_seconds = around.world.clock_seconds();
        for (index, ground) in grounds.iter().enumerate() {
            let distance = ground.middle_position().distance(around.viewer) - ground.length() / 2.0;
            let is_active = self.platforms.contains_key(&index);
            if !is_active && distance < PLATFORM_RANGE[0] {
                self.fill_platform(index, ground, clock_seconds);
            } else if is_active && distance > PLATFORM_RANGE[1] {
                self.platforms.remove(&index);
                self.people
                    .retain(|_, person| person.platform() != Some(index));
            } else if is_active {
                self.welcome(index, ground, around);
            }
        }
    }

    fn fill_platform(&mut self, index: usize, ground: &PlatformGround, clock_seconds: f64) {
        self.platforms.insert(
            index,
            ActivePlatform {
                taken: vec![None; ground.places.len()],
                next_arrival: self.seconds() + 5.0,
                arrival_count: 0,
            },
        );
        for _ in 0..wanted_waiting(ground, clock_seconds, self.density) {
            let Some(place) = self.choose_place(index, ground) else {
                break;
            };
            let position = ground.position(ground.places[place]);
            let goal = Goal::Wait {
                platform: index,
                place,
            };
            let id = self.add_person(Frame::World, position, goal);
            self.take_place(index, place, id);
            let heading = self.waiting_heading(ground, place, id);
            if let Some(person) = self.people.get_mut(&id) {
                person.headings = [heading; 2];
                person.final_heading = heading;
            }
        }
    }

    /// Someone comes from a ramp, when there is room for them.
    fn welcome(&mut self, index: usize, ground: &PlatformGround, around: &Surroundings<'_>) {
        let seconds = self.seconds();
        let Some(platform) = self.platforms.get_mut(&index) else {
            return;
        };
        if seconds < platform.next_arrival {
            return;
        }
        let wanted = wanted_waiting(ground, around.world.clock_seconds(), self.density);
        let present = platform.taken.iter().flatten().count();
        platform.arrival_count += 1;
        let pause = FILLING_SECONDS / wanted.max(1) as f64;
        let question = [ground.seed(), about::ARRIVAL, platform.arrival_count];
        platform.next_arrival = seconds + between(&question, 0.4, 1.6) * pause;
        if present >= wanted {
            return;
        }
        let Some(place) = self.choose_place(index, ground) else {
            return;
        };
        let exit = choose_exit(ground, roll(&question), None, around.viewer);
        let goal = Goal::Wait {
            platform: index,
            place,
        };
        let id = self.add_person(Frame::World, ground.position(exit), goal);
        self.take_place(index, place, id);
        self.walk_to_place(id, ground, place);
    }

    /// Among the first free ones of the platform.
    fn choose_place(&self, index: usize, ground: &PlatformGround) -> Option<usize> {
        let taken = &self.platforms.get(&index)?.taken;
        let free: Vec<usize> = (0..taken.len())
            .filter(|place| taken[*place].is_none())
            .take(6)
            .collect();
        if free.is_empty() {
            return None;
        }
        let question = [ground.seed(), about::PLACE, self.next_id];
        Some(free[pick(&question, free.len())])
    }

    fn take_place(&mut self, platform: usize, place: usize, id: u64) {
        if let Some(platform) = self.platforms.get_mut(&platform) {
            platform.taken[place] = Some(id);
        }
    }

    fn free_place(&mut self, goal: Goal) {
        if let Goal::Wait { platform, place } = goal
            && let Some(platform) = self.platforms.get_mut(&platform)
        {
            platform.taken[place] = None;
        }
    }

    /// Towards the track, more or less.
    fn waiting_heading(&self, ground: &PlatformGround, place: usize, id: u64) -> f64 {
        let track = heading_of(ground.towards_track(ground.places[place].x));
        let question = [ground.seed(), about::HEADING, id];
        // Most look at the track, a few along the platform.
        let spread = if share(&question) < 0.75 { 0.6 } else { 1.7 };
        track + between(&[question[0], question[1], id, 1], -spread, spread)
    }

    /// From where they are on the platform.
    fn walk_to_place(&mut self, id: u64, ground: &PlatformGround, place: usize) {
        let heading = self.waiting_heading(ground, place, id);
        if let Some(person) = self.people.get_mut(&id) {
            person.final_heading = heading;
            person.way = way_on(ground, person.positions[1], ground.places[place]);
        }
    }

    fn add_person(&mut self, frame: Frame, position: DVec3, goal: Goal) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let model = self.choose_model(id, goal);
        let is_child = self.descriptions[model].is_child;
        let pace = between(&[about::PACE, id], PACES[0], PACES[1]);
        let seconds = self.seconds();
        let person = Passenger {
            id,
            model,
            scale: between(&[about::SIZE, id], 0.96, 1.04),
            pace: if is_child { pace * 0.9 } else { pace },
            frame,
            positions: [position; 2],
            headings: [0.0; 2],
            walked: [0.0; 2],
            way: VecDeque::new(),
            goal,
            final_heading: 0.0,
            gesture: Gesture::Stand1,
            gesture_start: seconds,
            former: None,
            next_gesture: 0.0,
            gesture_count: 0,
        };
        self.people.insert(id, person);
        id
    }

    /// The least seen one among those around, so that nobody stands beside their double.
    fn choose_model(&self, id: u64, goal: Goal) -> usize {
        let wants_child = share(&[about::MODEL, id, 0]) < CHILD_SHARE;
        let mut counts = vec![0; self.descriptions.len()];
        for person in self.people.values() {
            if is_same_group(person.goal, goal) {
                counts[person.model] += 1;
            }
        }
        let candidates = || {
            let right_age = self
                .descriptions
                .iter()
                .any(|one| one.is_child == wants_child);
            (0..self.descriptions.len()).filter(move |model| {
                !right_age || self.descriptions[*model].is_child == wants_child
            })
        };
        let least = candidates().map(|model| counts[model]).min().unwrap_or(0);
        let models: Vec<usize> = candidates()
            .filter(|model| counts[*model] == least)
            .collect();
        models[pick(&[about::MODEL, id, 1], models.len())]
    }

    fn move_people(&mut self) {
        let seconds = self.seconds();
        let others: Vec<(u64, Frame, DVec3, bool)> = self
            .people
            .values()
            .filter(|person| !person.is_sitting())
            .map(|person| {
                let is_walking = !person.way.is_empty();
                (person.id, person.frame, person.positions[1], is_walking)
            })
            .collect();
        let mut gone = Vec::new();
        for person in self.people.values_mut() {
            let ground = person
                .platform()
                .and_then(|platform| self.grounds.get(platform));
            person.advance(&others, ground, seconds);
            if person.way.is_empty() && matches!(person.goal, Goal::Leave { .. }) {
                gone.push(person.id);
            }
        }
        for id in gone {
            self.people.remove(&id);
        }
    }

    /// Those to draw. `placed_vehicles` are those of this image, and `progress` goes from 0 to 1 between the
    /// last two steps of the simulation. `saloon_light` gives the lux inside a vehicle, at a place.
    pub fn add_instances(
        &self,
        placed_vehicles: &[PlacedVehicle],
        progress: f64,
        saloon_light: impl Fn(TrainId, usize, DVec3) -> f32,
        people: &mut Vec<PersonInstance>,
    ) {
        let share = (f64::from(self.step_count) + progress) / f64::from(STEPS_PER_TICK);
        let seconds = self.seconds() - TICK_SECONDS * (1.0 - share);
        let bodies: BTreeMap<(TrainId, usize), &[TrackPose]> = placed_vehicles
            .iter()
            .map(|placed| {
                let key = (placed.train, placed.vehicle_index);
                (key, placed.placement.bodies.as_slice())
            })
            .collect();
        for person in self.people.values() {
            let pose = match person.frame {
                Frame::World => None,
                Frame::Body {
                    train,
                    vehicle,
                    body,
                } => match bodies.get(&(train, vehicle)).and_then(|all| all.get(body)) {
                    Some(pose) => Some((*pose, train, vehicle)),
                    None => continue,
                },
            };
            let [before, now] = person.positions;
            let mut position = before.lerp(now, share);
            let heading =
                person.headings[0] + turn_between(person.headings[0], person.headings[1]) * share;
            let mut orientation = DQuat::from_rotation_y(heading);
            let mut lamp_illuminance = 0.0;
            if let Some((pose, train, vehicle)) = pose {
                position = pose.position + pose.orientation * position;
                orientation = pose.orientation * orientation;
                lamp_illuminance = saloon_light(train, vehicle, position);
            }
            people.push(PersonInstance {
                instance_id: person.id,
                model: person.model,
                position,
                orientation: orientation.as_quat(),
                scale: person.scale as f32,
                pose: person.pose(seconds, share),
                lamp_illuminance,
                is_in_saloon: pose.is_some(),
            });
        }
    }

    pub fn platform_reports(&self, clock_seconds: f64) -> Vec<PlatformReport> {
        self.platforms
            .keys()
            .map(|&index| {
                let ground = &self.grounds[index];
                let count = |is_counted: fn(&Goal) -> bool| {
                    self.people
                        .values()
                        .filter(|person| {
                            person.goal.platform() == Some(index) && is_counted(&person.goal)
                        })
                        .count()
                };
                PlatformReport {
                    platform: ground.platform.0,
                    station: ground.station.clone(),
                    places: ground.places.len(),
                    wanted: wanted_waiting(ground, clock_seconds, self.density),
                    waiting: count(|goal| matches!(goal, Goal::Wait { .. })),
                    queueing: count(|goal| matches!(goal, Goal::Queue { .. })),
                    leaving: count(|goal| matches!(goal, Goal::Leave { .. })),
                }
            })
            .collect()
    }

    pub fn train_reports(&self) -> Vec<TrainReport> {
        self.trains
            .iter()
            .map(|(id, train)| {
                let riding = |is_sitting: bool| {
                    self.people
                        .values()
                        .filter(|person| {
                            matches!(person.goal, Goal::Ride(seat) if seat.train == *id)
                                && person.is_sitting() == is_sitting
                        })
                        .count()
                };
                TrainReport {
                    train: *id,
                    seats: train.seat_count(),
                    seated: riding(true),
                    boarding: riding(false),
                    alighting: self
                        .people
                        .values()
                        .filter(|person| {
                            matches!(person.goal, Goal::Alight { seat, .. } if seat.train == *id)
                        })
                        .count(),
                    open_doors: train.open_door_count(),
                }
            })
            .collect()
    }
}

/// The nearest to `from`, or any. Not in front of the viewer if the other one is better.
fn choose_exit(ground: &PlatformGround, chance: u64, from: Option<DVec2>, viewer: DVec3) -> DVec2 {
    let exits = ground.exits();
    let is_second = from.map_or(chance % 2 == 1, |from| {
        let is_nearer = from.distance(exits[1]) < from.distance(exits[0]);
        // One out of four goes the other way.
        is_nearer != chance.is_multiple_of(4)
    });
    let chosen = exits[usize::from(is_second)];
    let other = exits[usize::from(!is_second)];
    let distance = |exit: DVec2| ground.position(exit).distance(viewer);
    if distance(chosen) < NEAREST_ARRIVAL && distance(other) > distance(chosen) {
        other
    } else {
        chosen
    }
}

/// Waypoints on a platform, from a place in the world.
fn way_on(ground: &PlatformGround, from: DVec3, to: DVec2) -> VecDeque<Waypoint> {
    ground
        .find_way(ground.locate(from), to)
        .into_iter()
        .map(|place| Waypoint {
            frame: Frame::World,
            position: ground.position(place),
            door: None,
        })
        .collect()
}

fn is_same_group(first: Goal, second: Goal) -> bool {
    let saloon = |goal: Goal| match goal {
        Goal::Ride(seat) | Goal::Alight { seat, .. } => {
            Some((seat.train, seat.vehicle, seat.saloon))
        }
        _ => None,
    };
    first.platform() == second.platform() && saloon(first) == saloon(second)
}

impl Goal {
    fn platform(&self) -> Option<usize> {
        match self {
            Self::Wait { platform, .. }
            | Self::Queue { platform, .. }
            | Self::Leave { platform } => Some(*platform),
            Self::Ride(_) | Self::Alight { .. } => None,
        }
    }
}

impl Passenger {
    fn platform(&self) -> Option<usize> {
        self.goal.platform()
    }

    fn is_sitting(&self) -> bool {
        self.gesture.is_seated()
    }

    fn change_gesture(&mut self, gesture: Gesture, seconds: f64) {
        if gesture != self.gesture {
            self.former = Some((self.gesture, self.gesture_start));
            self.gesture = gesture;
            self.gesture_start = seconds;
        }
    }

    /// Another way to stand or to sit, from time to time.
    fn rest(&mut self, seconds: f64) {
        if seconds < self.next_gesture {
            return;
        }
        let question = [about::GESTURE, self.id, self.gesture_count];
        let is_seated = matches!(self.goal, Goal::Ride(_));
        let gestures: &[Gesture] = if is_seated {
            &Gesture::SEATED
        } else {
            &Gesture::STANDING
        };
        // The first ones are chosen more often.
        let chance = share(&question).powf(1.5);
        let gesture = gestures[(chance * gestures.len() as f64) as usize];
        self.change_gesture(gesture, seconds);
        self.gesture_count += 1;
        let length = [about::GESTURE_LENGTH, self.id, self.gesture_count];
        self.next_gesture = seconds + between(&length, GESTURE_SECONDS[0], GESTURE_SECONDS[1]);
    }

    fn advance(
        &mut self,
        others: &[(u64, Frame, DVec3, bool)],
        ground: Option<&PlatformGround>,
        seconds: f64,
    ) {
        self.positions[0] = self.positions[1];
        self.headings[0] = self.headings[1];
        self.walked[0] = self.walked[1];
        let Some(target) = self.way.front().copied() else {
            self.turn_to(self.final_heading);
            self.rest(seconds);
            return;
        };
        // The door that it waits for.
        if target.door.is_some() || target.frame != self.frame {
            self.stand(seconds);
            return;
        }
        let position = self.positions[1];
        let to_target = target.position - position;
        let level = dvec3(to_target.x, 0.0, to_target.z);
        let distance = level.length();
        let is_last = self.way.len() == 1;
        let is_sitting_down = is_last && matches!(self.goal, Goal::Ride(_));
        if is_sitting_down {
            if !self.is_sitting() {
                let chance = pick(&[about::GESTURE, self.id], 3);
                self.change_gesture(Gesture::SEATED[chance], seconds);
                self.next_gesture = seconds + GESTURE_SECONDS[0];
            }
            self.turn_to(self.final_heading);
            let step = SITTING_PACE * TICK_SECONDS;
            if to_target.length() <= step {
                self.positions[1] = target.position;
                self.way.pop_front();
            } else {
                self.positions[1] += to_target.normalize() * step;
            }
            return;
        }
        if distance < END_REACH {
            self.positions[1].y = target.position.y;
            self.way.pop_front();
            return;
        }
        let mut direction = level / distance;
        let mut pace = self.pace;
        if let Some((around, slowdown)) = self.avoid(others, direction, distance) {
            let steered = (direction + around).normalize_or(direction);
            let next = position + steered * 0.4;
            let is_free = ground.is_none_or(|ground| {
                let place = ground.locate(next);
                ground.is_free(place) && place.y > 0.5
            });
            if is_free {
                direction = steered;
            }
            pace *= slowdown;
        }
        let turn = self.turn_to(heading_of(direction));
        // Nobody walks sideways.
        pace *= (1.0 - turn.abs() / 1.6).clamp(0.15, 1.0);
        let step = (pace * TICK_SECONDS).min(distance);
        let rise = to_target.y * step / distance;
        self.positions[1] += direction * step + DVec3::Y * rise;
        self.walked[1] += step;
        self.change_gesture(Gesture::Walk, seconds);
        self.next_gesture = seconds;
        if distance - step < if is_last { END_REACH } else { CORNER_REACH } {
            if is_last {
                self.positions[1] = target.position;
            }
            self.way.pop_front();
        }
    }

    fn stand(&mut self, seconds: f64) {
        if self.gesture == Gesture::Walk || self.is_sitting() {
            self.change_gesture(Gesture::Stand1, seconds);
        }
    }

    /// Returns what is left to turn.
    fn turn_to(&mut self, heading: f64) -> f64 {
        let largest = TURNING_SPEED * TICK_SECONDS;
        let turn = turn_between(self.headings[1], heading);
        self.headings[1] += turn.clamp(-largest, largest);
        turn - turn.clamp(-largest, largest)
    }

    /// Where to step aside for the nearest one ahead, and how much to slow down.
    fn avoid(
        &self,
        others: &[(u64, Frame, DVec3, bool)],
        direction: DVec3,
        distance: f64,
    ) -> Option<(DVec3, f64)> {
        let side = dvec3(direction.z, 0.0, -direction.x);
        others
            .iter()
            .filter(|(id, frame, _, _)| *id != self.id && *frame == self.frame)
            .filter_map(|(id, _, position, is_walking)| {
                let offset = *position - self.positions[1];
                let ahead = offset.dot(direction);
                let aside = offset.dot(side);
                let is_in_the_way = ahead > 0.05
                    && ahead < AVOIDED_RANGE.min(distance)
                    && aside.abs() < 0.5
                    && offset.y.abs() < 1.0;
                is_in_the_way.then_some((ahead, aside, *id, *is_walking))
            })
            .min_by(|(first, ..), (second, ..)| first.total_cmp(second))
            .map(|(ahead, aside, id, is_walking)| {
                let strength = 1.1 * (1.0 - ahead / AVOIDED_RANGE);
                // Both must not choose the same side.
                let away = if aside.abs() > 0.05 {
                    -aside.signum()
                } else if self.id > id {
                    1.0
                } else {
                    -1.0
                };
                let slowdown = if is_walking && ahead < 0.6 {
                    0.45
                } else {
                    0.85
                };
                (side * away * strength, slowdown)
            })
    }

    fn pose(&self, seconds: f64, share: f64) -> PersonPose {
        let phase = between(&[about::PHASE, self.id], 0.0, 60.0);
        let moment = |gesture: Gesture, start: f64| GestureMoment {
            gesture,
            progress: if gesture == Gesture::Walk {
                self.walked[0] + (self.walked[1] - self.walked[0]) * share + phase
            } else {
                seconds - start + phase
            },
        };
        let before = self.former.and_then(|(gesture, start)| {
            let length = if gesture.is_seated() != self.gesture.is_seated() {
                SITTING_BLEND_SECONDS
            } else {
                BLEND_SECONDS
            };
            let left = 1.0 - (seconds - self.gesture_start) / length;
            (left > 0.0).then(|| (moment(gesture, start), left.min(1.0) as f32))
        });
        PersonPose {
            now: moment(self.gesture, self.gesture_start),
            before,
        }
    }

    /// Goes from the axes of the world to those of a body, or the other way. Does not move on the image.
    fn change_frame(&mut self, frame: Frame, pose: &TrackPose) {
        let turn = heading_of(pose.forward());
        for (position, heading) in self.positions.iter_mut().zip(&mut self.headings) {
            if frame == Frame::World {
                *position = pose.position + pose.orientation * *position;
                *heading += turn;
            } else {
                *position = pose.orientation.inverse() * (*position - pose.position);
                *heading -= turn;
            }
        }
        self.frame = frame;
    }
}

/// In the axes of a body.
fn inside(along: f64, across: f64, height: f64) -> DVec3 {
    dvec3(across, height, along)
}

/// As x and z.
fn plan(position: DVec3) -> DVec2 {
    dvec2(position.x, position.z)
}
