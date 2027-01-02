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
mod person;
mod steering;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use glam::{DVec2, DVec3, dvec2, dvec3};
use railer_renderer::luggage::{Carried, Luggage};
use railer_renderer::people::PersonDescription;
use railer_renderer::scene::PersonInstance;
use railer_sim::track::TrackPose;
use railer_sim::train::{Train, TrainId};
use railer_sim::world::World;
use serde::Serialize;

use crate::dice::{between, pick, roll, share};
use crate::simulation::PlacedVehicle;
use boarding::CarriedTrain;
pub use ground::{PlatformGround, WaitingPlace, survey_platforms};
use person::{Frame, Goal, Neighbourhood, Passenger, Seen, Waypoint};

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

/// Of those who come, how many are with someone.
const PARTY_SHARE: f64 = 0.3;
/// Of two persons together, metres between their places.
const PARTY_GAP: f64 = 1.5;
/// Of those who wait, how many would rather sit.
const SITTING_SHARE: f64 = 0.55;
/// Metres around the viewer where a moving train is watched, by those who see it.
const WATCHED_TRAIN_RANGE: f64 = 300.0;
const CHILD_SHARE: f64 = 0.05;
/// Metres from the edge of the platform that nobody crosses to make way.
const STEPPING_ASIDE_EDGE: f64 = 0.75;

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
    pub const WALK: u64 = 14;
    pub const PARTY: u64 = 15;
    pub const DELAY: u64 = 16;
    pub const WAY: u64 = 17;
    pub const PAUSE: u64 = 18;
    pub const LATE: u64 = 19;
    pub const OUTFIT: u64 = 20;
    pub const LUGGAGE: u64 = 21;
    pub const UMBRELLA: u64 = 22;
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
    /// The places in `descriptions` of those who travel.
    passenger_models: Vec<usize>,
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
            passenger_models: Vec::new(),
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
        self.passenger_models = (0..descriptions.len())
            .filter(|&model| !descriptions[model].is_worker)
            .collect();
        self.descriptions = descriptions;
    }

    pub fn has_models(&self) -> bool {
        !self.passenger_models.is_empty()
    }

    /// For another route, or a new trip. Everyone goes.
    pub fn restart(&mut self, grounds: Arc<[PlatformGround]>) {
        *self = Self {
            grounds,
            descriptions: std::mem::take(&mut self.descriptions),
            passenger_models: std::mem::take(&mut self.passenger_models),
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
    /// `is_elsewhere` when the viewer went away during a pause.
    pub fn settle(&mut self, around: &Surroundings<'_>, is_elsewhere: bool) {
        if !self.has_models() {
            return;
        }
        if self.tick_count == 0 {
            self.tick(around);
        } else if is_elsewhere && self.density > 0.0 {
            // Time stands still for those who are there.
            self.follow_platforms(around);
            self.follow_trains(around);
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
        self.move_people(around);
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
        let wanted = wanted_waiting(ground, clock_seconds, self.density);
        let mut count = 0;
        while count < wanted {
            let party = self.add_party(index, ground, wanted - count, |_| None);
            if party.is_empty() {
                break;
            }
            count += party.len();
            let seconds = self.seconds();
            for (id, place) in party {
                let heading = self.waiting_heading(ground, place, id);
                let is_seated = ground.places[place].seat.is_some();
                if let Some(person) = self.people.get_mut(&id) {
                    person.settle(heading, is_seated, seconds);
                }
            }
        }
    }

    /// One person or two together, with their waiting places. They appear there, unless `start` gives
    /// another place for the first and for the second one.
    fn add_party(
        &mut self,
        index: usize,
        ground: &PlatformGround,
        most: usize,
        start: impl Fn(usize) -> Option<DVec3>,
    ) -> Vec<(u64, usize)> {
        let Some(first_place) = self.choose_place(index, ground, self.next_id) else {
            return Vec::new();
        };
        let mut places = vec![first_place];
        let is_pair = share(&[about::PARTY, ground.seed(), self.next_id]) < PARTY_SHARE;
        if is_pair && most > 1 {
            places.extend(self.place_beside(index, ground, first_place));
        }
        let members: Vec<(u64, usize)> = places
            .into_iter()
            .enumerate()
            .map(|(rank, place)| {
                let waiting = &ground.places[place];
                let position = start(rank).unwrap_or_else(|| match waiting.seat {
                    Some(seat) => seat.position,
                    None => ground.position(waiting.stand),
                });
                let goal = Goal::Wait {
                    platform: index,
                    place,
                };
                let id = self.add_person(Frame::World, position, goal);
                self.take_place(index, place, id);
                (id, place)
            })
            .collect();
        if let [(first, _), (second, _)] = members[..] {
            self.join(first, second);
        }
        members
    }

    /// From now on they travel together.
    fn join(&mut self, first: u64, second: u64) {
        for (id, other) in [(first, second), (second, first)] {
            if let Some(person) = self.people.get_mut(&id) {
                person.companion = Some(other);
                person.party = first;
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
        // Those who stand beside a train count too: it may stay there with its doors closed.
        let queues = self.people.values().filter(
            |person| matches!(person.goal, Goal::Queue { platform, .. } if platform == index),
        );
        let present = platform.taken.iter().flatten().count() + queues.count();
        platform.arrival_count += 1;
        let pause = FILLING_SECONDS / wanted.max(1) as f64;
        let question = [ground.seed(), about::ARRIVAL, platform.arrival_count];
        // Sometimes several in a row, sometimes nobody for a while.
        platform.next_arrival = seconds + 2.0 * share(&question).powi(2) * 1.5 * pause;
        if present >= wanted {
            return;
        }
        let exit = choose_exit(ground, roll(&question), None, around.viewer);
        let party = self.add_party(index, ground, wanted - present, |rank| {
            Some(ground.position(exit + dvec2(0.0, 0.35 - 0.7 * rank as f64)))
        });
        for (id, place) in party {
            self.walk_to_place(id, ground, place);
        }
    }

    /// A free bench for those who like to sit, otherwise one of the first places.
    fn choose_place(&self, index: usize, ground: &PlatformGround, id: u64) -> Option<usize> {
        let taken = &self.platforms.get(&index)?.taken;
        let question = [ground.seed(), about::PLACE, id];
        let is_free = |place: &usize| taken[*place].is_none();
        let choose = |free: Vec<usize>, chance: u64| {
            (!free.is_empty()).then(|| free[pick(&[question[0], chance, id], free.len())])
        };
        let (seats, standing): (Vec<usize>, Vec<usize>) =
            (0..taken.len()).partition(|place| ground.places[*place].seat.is_some());
        let seats: Vec<usize> = seats.into_iter().filter(is_free).collect();
        let standing: Vec<usize> = standing.into_iter().filter(is_free).take(8).collect();
        // What is carried stays at hand.
        let has_luggage = self
            .people
            .get(&id)
            .is_some_and(|person| person.luggage() != Luggage::None);
        if !has_luggage
            && share(&question) < SITTING_SHARE
            && let Some(seat) = choose(seats, 1)
        {
            return Some(seat);
        }
        choose(standing, 2)
    }

    /// For the second one of a party: another seat of the bench, or a place to talk.
    fn place_beside(&self, index: usize, ground: &PlatformGround, first: usize) -> Option<usize> {
        let taken = &self.platforms.get(&index)?.taken;
        let first_place = &ground.places[first];
        (0..taken.len())
            .filter(|place| *place != first && taken[*place].is_none())
            .map(|place| {
                let gap = ground.places[place].stand.distance(first_place.stand);
                (gap, place)
            })
            .filter(|(gap, place)| {
                let is_alike = ground.places[*place].seat.is_some() == first_place.seat.is_some();
                *gap < PARTY_GAP && is_alike
            })
            .min_by(|(first, _), (second, _)| first.total_cmp(second))
            .map(|(_, place)| place)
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

    /// Of the bench, towards the companion, or towards the track, more or less.
    fn waiting_heading(&self, ground: &PlatformGround, place: usize, id: u64) -> f64 {
        let waiting = &ground.places[place];
        if let Some(seat) = waiting.seat {
            return seat.heading;
        }
        let question = [ground.seed(), about::HEADING, id];
        let companion = self
            .people
            .get(&id)
            .and_then(|person| self.people.get(&person.companion?));
        if let Some(companion) = companion
            && let Goal::Wait { place: other, .. } = companion.goal
        {
            let towards =
                ground.position(ground.places[other].stand) - ground.position(waiting.stand);
            return heading_of(towards) + between(&question, -0.5, 0.5);
        }
        let track = heading_of(ground.towards_track(waiting.stand.x));
        // Most look at the track, a few along the platform.
        let spread = if share(&question) < 0.75 { 0.6 } else { 1.9 };
        track + between(&[question[0], question[1], id, 1], -spread, spread)
    }

    /// From where they are on the platform.
    fn walk_to_place(&mut self, id: u64, ground: &PlatformGround, place: usize) {
        let heading = self.waiting_heading(ground, place, id);
        let waiting = &ground.places[place];
        if let Some(person) = self.people.get_mut(&id) {
            person.final_heading = heading;
            person.way = way_on(ground, person, waiting.stand);
            if let Some(seat) = waiting.seat {
                let cushion = Waypoint::new(Frame::World, seat.position);
                person.way.push_back(cushion.on_seat());
            }
        }
    }

    fn add_person(&mut self, frame: Frame, position: DVec3, goal: Goal) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let model = self.choose_model(id, goal);
        let is_child = self.descriptions[model].is_child;
        let seconds = self.seconds();
        let person = Passenger::new(id, model, is_child, frame, position, goal, seconds);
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
            let is_right_age =
                move |model: &usize| self.descriptions[*model].is_child == wants_child;
            let has_right_age = self.passenger_models.iter().any(is_right_age);
            let models = self.passenger_models.iter().copied();
            models.filter(move |model| !has_right_age || is_right_age(model))
        };
        let least = candidates().map(|model| counts[model]).min().unwrap_or(0);
        let models: Vec<usize> = candidates()
            .filter(|model| counts[*model] == least)
            .collect();
        models[pick(&[about::MODEL, id, 1], models.len())]
    }

    fn move_people(&mut self, around: &Surroundings<'_>) {
        let seconds = self.seconds();
        let (poses, trains) = (&self.poses, &self.trains);
        // Of the trains that stand: inside and outside are then one place.
        let pose_of = |frame: Frame| match frame {
            Frame::World => None,
            Frame::Body {
                train,
                vehicle,
                body,
            } => poses.get(&(train, vehicle))?.get(body),
        };
        let others: Vec<Seen> = self
            .people
            .values()
            .filter(|person| person.frame == Frame::World || !person.is_sitting())
            .map(|person| person.seen(pose_of(person.frame)))
            .collect();
        let moving_trains = moving_train_ends(around);
        let grounds = Arc::clone(&self.grounds);
        let mut gone = Vec::new();
        let mut asked = Vec::new();
        for person in self.people.values_mut() {
            let platform = person.platform().or_else(|| match person.goal {
                // Still beside the train, or already out of it.
                Goal::Ride(seat) | Goal::Alight { seat, .. } => {
                    trains.get(&seat.train).and_then(CarriedTrain::platform)
                }
                _ => None,
            });
            let ground = platform.and_then(|platform| grounds.get(platform));
            person.advance(&Neighbourhood {
                seconds,
                others: &others,
                ground,
                pose: pose_of(person.frame),
                moving_trains: &moving_trains,
            });
            asked.extend(person.asked.map(|other| (person.id, other)));
            if person.way.is_empty() && matches!(person.goal, Goal::Leave { .. }) {
                gone.push(person.id);
            }
        }
        for (walker, other) in asked {
            self.ask_to_step_aside(walker, other, &others);
        }
        for id in gone {
            self.remove_person(id);
        }
    }

    /// For someone who cannot go on. Nothing when the other one walks, sits or has no room.
    fn ask_to_step_aside(&mut self, walker: u64, other: u64, others: &[Seen]) {
        let (Some(walker), Some(person)) = (self.people.get(&walker), self.people.get(&other))
        else {
            return;
        };
        let platform = person.platform().filter(|_| {
            person.frame == Frame::World && person.way.is_empty() && !person.is_sitting()
        });
        let Some(ground) = platform.and_then(|platform| self.grounds.get(platform)) else {
            return;
        };
        let (here, from) = (person.positions[1], walker.positions[1]);
        let Some(target) = walker.way.front().filter(|_| walker.frame == Frame::World) else {
            return;
        };
        let along = (plan(target.position) - plan(from)).normalize_or_zero();
        let side = along.perp();
        // Away from the line of the walker.
        let offset = (plan(here) - plan(from)).dot(side);
        let sides = if offset < 0.0 {
            [-1.0, 1.0]
        } else {
            [1.0, -1.0]
        };
        let place = [0.6, 0.85]
            .into_iter()
            .flat_map(|reach| sides.map(|sign| side * sign * reach))
            .map(|step| here + dvec3(step.x, 0.0, step.y))
            .find(|place| {
                let on_ground = ground.locate(*place);
                let is_clear = others.iter().all(|seen| {
                    seen.id == other
                        || seen.space != Frame::World
                        || plan(seen.position).distance(plan(*place)) > steering::BODY_WIDTH + 0.05
                });
                ground.is_free(on_ground) && on_ground.y > STEPPING_ASIDE_EDGE && is_clear
            });
        let place = place.map(|place| ground.position(ground.locate(place)));
        if let (Some(place), Some(person)) = (place, self.people.get_mut(&other)) {
            person.step_aside(place);
        }
    }

    fn remove_person(&mut self, id: u64) {
        let companion = self.people.remove(&id).and_then(|person| person.companion);
        if let Some(companion) = companion.and_then(|id| self.people.get_mut(&id)) {
            companion.companion = None;
        }
    }

    /// Those to draw. `placed_vehicles` are those of this image, and `progress` goes from 0 to 1 between the
    /// last two steps of the simulation. `saloon_light` gives the lux inside a vehicle, at a place, and `rain_at` how
    /// hard it rains there, from 0 to 1.
    pub fn add_instances(
        &self,
        placed_vehicles: &[PlacedVehicle],
        progress: f64,
        saloon_light: impl Fn(TrainId, usize, DVec3) -> f32,
        rain_at: impl Fn(DVec3) -> f32,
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
            let mut orientation = person.heading(share);
            let mut lamp_illuminance = 0.0;
            if let Some((pose, train, vehicle)) = pose {
                position = pose.position + pose.orientation * position;
                orientation = pose.orientation * orientation;
                lamp_illuminance = saloon_light(train, vehicle, position);
            }
            let umbrella = if pose.is_none() {
                person.umbrella(rain_at(position))
            } else {
                0.0
            };
            let mut gestures = person.pose(seconds, share);
            if umbrella > 0.0 {
                gestures.free_right_hand();
            }
            people.push(PersonInstance {
                instance_id: person.id,
                model: person.model,
                position,
                orientation: orientation.as_quat(),
                scale: person.scale as f32,
                pose: gestures,
                outfit: person.outfit(),
                carried: Carried {
                    luggage: person.luggage(),
                    umbrella,
                },
                carried_colors: [person.luggage_color(), person.umbrella_color()],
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

/// Waypoints of this person on a platform, to a place of it.
fn way_on(ground: &PlatformGround, person: &Passenger, to: DVec2) -> VecDeque<Waypoint> {
    way_from(ground, person, ground.locate(person.positions[1]), to)
}

/// The same from another place.
fn way_from(
    ground: &PlatformGround,
    person: &Passenger,
    from: DVec2,
    to: DVec2,
) -> VecDeque<Waypoint> {
    // Two persons together walk side by side.
    let chance = roll(&[about::WAY, person.id, to.x.to_bits()]);
    let way = if person.is_late {
        ground.find_way(from, to)
    } else {
        ground.find_casual_way(from, to, chance)
    };
    way.into_iter()
        .map(|place| Waypoint::new(Frame::World, ground.position(place)))
        .collect()
}

/// Both ends, above the rails, of each train that moves near the viewer.
fn moving_train_ends(around: &Surroundings<'_>) -> Vec<[DVec3; 2]> {
    let world = around.world;
    let trains = world.trains.values();
    trains
        .filter(|train| train.speed().abs() > 0.5)
        .filter_map(|train| {
            let last = train.vehicles.last()?;
            let front = train.vehicles.first()?.front_distance;
            let rear = last.front_distance - last.shape.length;
            let path = train.body_path();
            Some([front, rear].map(|distance| path.pose_at(&world.track, distance).position))
        })
        .filter(|ends| {
            nearest_of_train(around.viewer, *ends).distance(around.viewer) < WATCHED_TRAIN_RANGE
        })
        .collect()
}

/// As if the train were straight.
pub(crate) fn nearest_of_train(here: DVec3, [front, rear]: [DVec3; 2]) -> DVec3 {
    let along = rear - front;
    let share = ((here - front).dot(along) / along.length_squared().max(1.0)).clamp(0.0, 1.0);
    front + along * share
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

/// In the axes of a body.
fn inside(along: f64, across: f64, height: f64) -> DVec3 {
    dvec3(across, height, along)
}

/// As x and z.
fn plan(position: DVec3) -> DVec2 {
    dvec2(position.x, position.z)
}
