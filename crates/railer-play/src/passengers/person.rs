//! One passenger: how they walk, stand, sit and look around.
//!
//! No two of them are alike: each one has their own pace, walk, line on the platform and time to react.

use std::collections::VecDeque;
use std::f64::consts::PI;

use glam::{DQuat, DVec3, dvec3};
use railer_renderer::luggage::Luggage;
use railer_renderer::people::{Gesture, GestureMoment, PersonPose};
use railer_renderer::scene::USUAL_OUTFIT;
use railer_sim::track::TrackPose;
use railer_sim::train::TrainId;

use super::boarding::{DoorKey, SeatKey};
use super::{PlatformGround, TICK_SECONDS, about, heading_of, nearest_of_train, turn_between};
use crate::dice::{between, pick, roll, share};

/// Metres per second, for the slowest and the fastest walkers, and for who is late.
const PACES: [f64; 2] = [0.95, 1.7];
const RUNNING_PACE: f64 = 3.1;
/// Of those who still have to walk this many metres to the door of a train that stands there.
const HURRY: f64 = 1.4;
const HURRY_DISTANCE: f64 = 12.0;
const FASTEST_WALK: f64 = 2.1;
const SITTING_PACE: f64 = 0.8;
/// Radians per second.
const TURNING_SPEED: f64 = 4.0;
/// The same for someone who stands, with small steps, and the metres of walk for each radian.
const STEPPING_SPEED: f64 = 2.4;
const STEPPING_RADIUS: f64 = 0.3;
/// Radians that a person turns without moving the feet.
const LARGEST_STILL_TURN: f64 = 0.35;
const HEAD_SPEED: f64 = 2.2;
/// Radians that a head turns, to the side then up.
const HEAD_REACH: [f64; 2] = [1.05, 0.4];
/// Beyond, what is looked at is behind.
const SEEN_SIDE: f64 = 2.0;
const EYES: f64 = 1.6;
/// Metres to a corner of the way that count as there, and to its end.
const CORNER_REACH: f64 = 0.4;
const END_REACH: f64 = 0.03;
/// Metres ahead where someone else is walked around.
const AVOIDED_RANGE: f64 = 1.1;
/// Metres between two persons who touch.
const BODY_WIDTH: f64 = 0.45;
/// Seconds to go from a gesture to the next one, standing or walking, then to sit or get up.
const BLEND_SECONDS: f64 = 0.4;
const SITTING_BLEND_SECONDS: f64 = 1.0;
/// Of a gesture of someone who waits.
const GESTURE_SECONDS: [f64; 2] = [8.0, 30.0];
/// Metres between two persons who talk, and seconds before the other one speaks.
const TALKING_RANGE: f64 = 2.2;
const TALK_SECONDS: f64 = 5.5;
/// Metres to a companion who is waited for.
const COMPANION_RANGE: f64 = 9.0;

/// Of the persons, who wear the clothes of their model.
/// Metres down for each metre ahead, on the steps of a train.
const STEP_SLOPE: f64 = 0.9;
/// Metres from the nearest end of a train that moves at which a child greets it, and from which it greets the
/// next one.
const GREETED_TRAIN_RANGE: f64 = 45.0;
const FORGOTTEN_TRAIN_RANGE: f64 = 120.0;
pub(crate) const GREETING_SECONDS: f64 = 4.2;
const USUAL_OUTFIT_SHARE: f64 = 0.3;
/// Of the adults with a rucksack, then with a suitcase.
const LUGGAGE_SHARES: [f64; 2] = [0.24, 0.13];
const UMBRELLA_SHARE: f64 = 0.62;
/// Linear. Most are black.
const UMBRELLA_COLORS: [[f32; 3]; 8] = [
    [0.012, 0.012, 0.014],
    [0.012, 0.012, 0.014],
    [0.015, 0.015, 0.018],
    [0.01, 0.02, 0.07],
    [0.07, 0.07, 0.08],
    [0.3, 0.02, 0.02],
    [0.02, 0.12, 0.1],
    [0.42, 0.3, 0.05],
];
/// Linear: black, grey, navy, burgundy, green and sand.
const LUGGAGE_COLORS: [[f32; 3]; 6] = [
    [0.012, 0.012, 0.014],
    [0.07, 0.07, 0.075],
    [0.012, 0.025, 0.07],
    [0.11, 0.01, 0.014],
    [0.02, 0.05, 0.03],
    [0.24, 0.17, 0.09],
];

/// What a place is measured from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frame {
    World,
    Body {
        train: TrainId,
        vehicle: usize,
        body: usize,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Waypoint {
    pub frame: Frame,
    pub position: DVec3,
    /// To be passed only when this door lets people through.
    pub door: Option<DoorKey>,
    /// Seconds to stand there before going on.
    pub pause: f64,
    /// A cushion.
    pub is_seat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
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

pub struct Passenger {
    pub id: u64,
    pub model: usize,
    pub scale: f64,
    /// Who they travel with. Both know each other.
    pub companion: Option<u64>,
    /// The same number for both, and that of the person when alone: what they do together depends on it.
    pub party: u64,
    is_child: bool,
    pub frame: Frame,
    /// At the last tick but one, then at the last one.
    pub positions: [DVec3; 2],
    /// Radians around Y, in the axes of the frame: 0 looks along Z.
    pub headings: [f64; 2],
    walked: [f64; 2],
    pub way: VecDeque<Waypoint>,
    pub goal: Goal,
    /// Where to look once there.
    pub final_heading: f64,
    /// Seconds of the life of the passengers before which they do not move.
    pub start_time: f64,
    pub is_late: bool,
    gesture: Gesture,
    gesture_start: f64,
    former: Option<(Gesture, f64)>,
    next_gesture: f64,
    /// Of the train that it greeted last, until this one is far.
    greeting_end: Option<f64>,
    gesture_count: u64,
    /// To the left and up, in radians, at the last two ticks.
    looks: [[f64; 2]; 2],
}

/// What the others show of themselves.
#[derive(Clone, Copy)]
pub struct Seen {
    pub id: u64,
    pub frame: Frame,
    pub position: DVec3,
    pub is_walking: bool,
    pub is_sitting: bool,
}

/// What is around a person during a tick.
pub struct Neighbourhood<'a> {
    pub seconds: f64,
    /// Everyone who is not a passenger sitting in a train.
    pub others: &'a [Seen],
    pub ground: Option<&'a PlatformGround>,
    /// Both ends of the trains that move.
    pub moving_trains: &'a [[DVec3; 2]],
}

impl Waypoint {
    pub fn new(frame: Frame, position: DVec3) -> Self {
        Self {
            frame,
            position,
            door: None,
            pause: 0.0,
            is_seat: false,
        }
    }

    pub fn through(self, door: DoorKey) -> Self {
        Self {
            door: Some(door),
            ..self
        }
    }

    pub fn on_seat(self) -> Self {
        Self {
            is_seat: true,
            ..self
        }
    }
}

impl Goal {
    pub fn platform(&self) -> Option<usize> {
        match self {
            Self::Wait { platform, .. }
            | Self::Queue { platform, .. }
            | Self::Leave { platform } => Some(*platform),
            Self::Ride(_) | Self::Alight { .. } => None,
        }
    }
}

impl Passenger {
    pub fn new(
        id: u64,
        model: usize,
        is_child: bool,
        frame: Frame,
        position: DVec3,
        goal: Goal,
        seconds: f64,
    ) -> Self {
        Self {
            id,
            model,
            scale: between(&[about::SIZE, id], 0.96, 1.04),
            companion: None,
            party: id,
            is_child,
            frame,
            positions: [position; 2],
            headings: [0.0; 2],
            walked: [0.0; 2],
            way: VecDeque::new(),
            goal,
            final_heading: 0.0,
            start_time: seconds,
            is_late: false,
            gesture: Gesture::Stand1,
            gesture_start: seconds,
            former: None,
            next_gesture: 0.0,
            greeting_end: None,
            gesture_count: 0,
            looks: [[0.0; 2]; 2],
        }
    }

    pub fn platform(&self) -> Option<usize> {
        self.goal.platform()
    }

    pub fn is_sitting(&self) -> bool {
        self.gesture.is_seated()
    }

    pub fn seen(&self) -> Seen {
        Seen {
            id: self.id,
            frame: self.frame,
            position: self.positions[1],
            is_walking: !self.way.is_empty(),
            is_sitting: self.is_sitting(),
        }
    }

    /// Already there, without having come.
    pub fn settle(&mut self, heading: f64, is_seated: bool, seconds: f64) {
        self.headings = [heading; 2];
        self.final_heading = heading;
        if is_seated {
            self.gesture = Gesture::Sit1;
        }
        self.rest(seconds);
        self.former = None;
        // Not all at the same moment.
        self.next_gesture = seconds + between(&[about::GESTURE_LENGTH, self.id], 1.0, 25.0);
    }

    /// Metres per second. Most walk at about the same one, and two persons together at that of the slowest.
    /// The train is there, and its door is still far.
    fn is_hurried(&self) -> bool {
        let end = self.way.back().map(|last| last.position);
        matches!(self.goal, Goal::Queue { .. })
            && end.is_some_and(|end| end.distance(self.positions[1]) > HURRY_DISTANCE)
    }

    fn pace(&self) -> f64 {
        if self.is_late {
            return RUNNING_PACE * between(&[about::PACE, self.party], 0.9, 1.1);
        }
        let middle = f64::midpoint(
            share(&[about::PACE, self.party]),
            share(&[about::PACE, self.party, 1]),
        );
        let mut pace = PACES[0] + (PACES[1] - PACES[0]) * middle;
        if self.is_hurried() {
            pace = (pace * HURRY).min(FASTEST_WALK);
        }
        if self.companion.is_some() || self.is_child {
            pace * 0.88
        } else {
            pace
        }
    }

    fn walk(&self) -> Gesture {
        let pace = self.pace();
        if self.is_late {
            return Gesture::Run;
        }
        let liked = share(&[about::WALK, self.id]);
        if pace > 1.5 {
            Gesture::WalkFast
        } else if pace < 1.12 {
            if liked < 0.5 {
                Gesture::WalkStroll
            } else {
                Gesture::WalkSlow
            }
        } else if liked < 0.2 {
            Gesture::WalkCool
        } else {
            Gesture::Walk
        }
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
        let gestures: &[Gesture] = if self.is_sitting() {
            &Gesture::SEATED
        } else {
            &Gesture::STANDING
        };
        // The first ones are chosen more often, and each one has habits.
        let question = [about::GESTURE, self.id, self.gesture_count];
        let habit = pick(&[about::GESTURE, self.id], 3);
        let chance = share(&question).powf(1.4);
        let index = (chance * gestures.len() as f64) as usize + habit;
        self.change_gesture(gestures[index % gestures.len()], seconds);
        self.gesture_count += 1;
        let length = [about::GESTURE_LENGTH, self.id, self.gesture_count];
        self.next_gesture = seconds + between(&length, GESTURE_SECONDS[0], GESTURE_SECONDS[1]);
    }

    /// Speaks or listens, in turn with the other one. Both find the same turn.
    fn talk(&mut self, other: u64, seconds: f64) {
        let phase = between(&[about::GESTURE, self.party], 0.0, 30.0);
        let turn = ((seconds + phase) / TALK_SECONDS) as u64;
        let is_first = self.id < other;
        let speaks = (roll(&[about::GESTURE, self.party, turn]) % 2 == 0) == is_first;
        let gestures = if speaks {
            &Gesture::TALKING
        } else {
            &Gesture::LISTENING
        };
        let gesture = gestures[pick(&[about::GESTURE, self.id, turn], gestures.len())];
        self.change_gesture(gesture, seconds);
        self.next_gesture = seconds + 1.0;
    }

    pub fn advance(&mut self, around: &Neighbourhood<'_>) {
        self.positions[0] = self.positions[1];
        self.headings[0] = self.headings[1];
        self.walked[0] = self.walked[1];
        self.looks[0] = self.looks[1];
        let seconds = around.seconds;
        let companion = self.companion.and_then(|id| {
            let other = around.others.iter().find(|other| other.id == id)?;
            (other.frame == self.frame).then_some(*other)
        });
        if self.way.is_empty() || seconds < self.start_time {
            self.stay(companion, around);
            return;
        }
        self.look_at(None);
        let target = self.way[0];
        // The door that it waits for.
        if target.door.is_some() || target.frame != self.frame {
            self.stand(seconds);
            self.look_at(None);
            return;
        }
        if target.is_seat {
            self.sit_down(target, seconds);
            return;
        }
        let position = self.positions[1];
        let to_target = target.position - position;
        let level = dvec3(to_target.x, 0.0, to_target.z);
        let distance = level.length();
        let is_last = self.way.len() == 1;
        if distance < END_REACH {
            self.positions[1].y = target.position.y;
            self.arrive(target, seconds);
            return;
        }
        let mut direction = level / distance;
        let mut pace = self.pace() * (1.0 + 0.06 * (seconds * 0.9 + self.id as f64).sin());
        if let Some(companion) = companion.filter(|other| other.is_walking) {
            // Waits for the other one, or catches up.
            let offset = companion.position - position;
            if offset.length() < COMPANION_RANGE {
                pace *= 1.0 + (offset.dot(direction) * 0.4).clamp(-0.45, 0.3);
            }
        }
        if let Some((aside, slowdown)) = self.avoid(around.others, direction, distance) {
            let steered = (direction + aside).normalize_or(direction);
            let next = position + steered * 0.4;
            let is_free = around.ground.is_none_or(|ground| {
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
        let steady_rise = to_target.y * step / distance;
        let rise = if self.frame == Frame::World {
            // Down from a high floor: the steps are at the door, and not all along the platform.
            let steep = (step * STEP_SLOPE).min(to_target.y.abs());
            to_target.y.signum() * steep.max(steady_rise.abs())
        } else {
            steady_rise
        };
        self.positions[1] += direction * step + DVec3::Y * rise;
        self.walked[1] += step;
        self.change_gesture(self.walk(), seconds);
        self.next_gesture = seconds;
        let is_exact =
            is_last || target.pause > 0.0 || self.way.get(1).is_some_and(|next| next.is_seat);
        if distance - step < if is_exact { END_REACH } else { CORNER_REACH } {
            if is_exact {
                self.positions[1] = target.position;
            }
            self.arrive(target, seconds);
        }
    }

    fn arrive(&mut self, target: Waypoint, seconds: f64) {
        self.way.pop_front();
        if target.pause > 0.0 {
            self.start_time = seconds + target.pause;
            self.final_heading = self.headings[1]
                + between(&[about::HEADING, self.id, self.gesture_count], -1.2, 1.2);
        }
    }

    fn stay(&mut self, companion: Option<Seen>, around: &Neighbourhood<'_>) {
        if self.turns_on_the_spot(around.seconds) {
            return;
        }
        let near = companion.filter(|other| {
            !other.is_walking && other.position.distance(self.positions[1]) < TALKING_RANGE
        });
        match near {
            _ if self.waves_at_trains(around) => {}
            Some(other) if !self.is_sitting() && !other.is_sitting => {
                self.talk(other.id, around.seconds);
            }
            _ => self.rest(around.seconds),
        }
        let is_busy = matches!(self.gesture, Gesture::Phone | Gesture::Call);
        let eyes = self.positions[1] + DVec3::Y * self.eye_height();
        let train = around
            .moving_trains
            .iter()
            .flatten()
            .filter(|_| self.frame == Frame::World && !is_busy && self.watches_trains())
            .min_by(|first, second| {
                first
                    .distance_squared(eyes)
                    .total_cmp(&second.distance_squared(eyes))
            })
            .map(|place| *place + DVec3::Y * 2.0);
        let face = near.map(|other| {
            let height = if other.is_sitting { 0.75 } else { EYES };
            other.position + DVec3::Y * height
        });
        self.look_at(train.or(face).map(|target| target - eyes));
    }

    /// Small steps, as long as the direction is far from the wanted one.
    fn turns_on_the_spot(&mut self, seconds: f64) -> bool {
        let left = turn_between(self.headings[1], self.final_heading);
        let is_turning = left.abs() > LARGEST_STILL_TURN
            || (self.gesture == Gesture::WalkSlow && left.abs() > 0.05);
        if self.is_sitting() || !is_turning {
            self.turn_to(self.final_heading);
            return false;
        }
        let step = (STEPPING_SPEED * TICK_SECONDS).min(left.abs());
        self.headings[1] += step * left.signum();
        self.walked[1] += step * STEPPING_RADIUS;
        self.look_at(None);
        self.change_gesture(Gesture::WalkSlow, seconds);
        self.next_gesture = seconds;
        true
    }

    /// Children greet the trains that come and go, once each.
    fn waves_at_trains(&mut self, around: &Neighbourhood<'_>) -> bool {
        if !self.is_child || self.is_sitting() || self.frame != Frame::World {
            return false;
        }
        let here = self.positions[1];
        let nearest = around
            .moving_trains
            .iter()
            .map(|ends| nearest_of_train(here, *ends))
            .min_by(|first, second| first.distance(here).total_cmp(&second.distance(here)));
        let gap = nearest.map_or(f64::INFINITY, |place| place.distance(here));
        if gap > FORGOTTEN_TRAIN_RANGE {
            self.greeting_end = None;
        } else if gap < GREETED_TRAIN_RANGE
            && self.greeting_end.is_none()
            && let Some(place) = nearest
        {
            // Turned to the train first.
            self.final_heading = heading_of(place - here);
            let turn = turn_between(self.headings[1], self.final_heading).abs();
            self.greeting_end = Some(around.seconds + turn / STEPPING_SPEED + GREETING_SECONDS);
            self.next_gesture = around.seconds;
            return true;
        }
        let is_greeting = self.greeting_end.is_some_and(|end| around.seconds < end);
        if is_greeting {
            self.change_gesture(Gesture::Wave, around.seconds);
            self.next_gesture = around.seconds;
        }
        is_greeting
    }

    fn eye_height(&self) -> f64 {
        if self.is_sitting() { 0.75 } else { EYES }
    }

    /// A few do not care.
    fn watches_trains(&self) -> bool {
        share(&[about::HEADING, self.id, 2]) < 0.8
    }

    fn sit_down(&mut self, target: Waypoint, seconds: f64) {
        // Turns round before, as anybody does.
        let left = self.turn_to(self.final_heading);
        if left.abs() > 1.2 && !self.is_sitting() {
            self.stand(seconds);
            return;
        }
        if !self.is_sitting() {
            let chance = pick(&[about::GESTURE, self.id], 3);
            self.change_gesture(Gesture::SEATED[chance], seconds);
            self.next_gesture = seconds + GESTURE_SECONDS[0];
        }
        let step = SITTING_PACE * TICK_SECONDS;
        let to_target = target.position - self.positions[1];
        if to_target.length() <= step {
            self.positions[1] = target.position;
            self.way.pop_front();
        } else {
            self.positions[1] += to_target.normalize() * step;
        }
    }

    fn stand(&mut self, seconds: f64) {
        if self.gesture.is_walk() || self.is_sitting() {
            self.change_gesture(Gesture::Stand1, seconds);
        }
    }

    /// Returns what is left to turn.
    fn turn_to(&mut self, heading: f64) -> f64 {
        let largest = TURNING_SPEED * TICK_SECONDS;
        let turn = turn_between(self.headings[1], heading);
        let done = turn.clamp(-largest, largest);
        self.headings[1] += done;
        turn - done
    }

    /// Towards something, from the eyes, in the axes of the frame. Straight ahead without anything.
    fn look_at(&mut self, offset: Option<DVec3>) {
        let wanted = offset.map_or([0.0; 2], |offset| {
            let yaw = turn_between(self.headings[1], heading_of(offset));
            if yaw.abs() > SEEN_SIDE {
                return [0.0; 2];
            }
            let pitch = offset.y.atan2(offset.x.hypot(offset.z));
            [
                yaw.clamp(-HEAD_REACH[0], HEAD_REACH[0]),
                pitch.clamp(-HEAD_REACH[1], HEAD_REACH[1]),
            ]
        });
        let largest = HEAD_SPEED * TICK_SECONDS;
        for (look, wanted) in self.looks[1].iter_mut().zip(wanted) {
            // Gently at the end.
            *look += ((wanted - *look) * 0.35).clamp(-largest, largest);
        }
    }

    /// Where to step aside for the nearest one ahead, and how much to slow down.
    fn avoid(&self, others: &[Seen], direction: DVec3, distance: f64) -> Option<(DVec3, f64)> {
        let side = dvec3(direction.z, 0.0, -direction.x);
        others
            .iter()
            .filter(|other| other.id != self.id && other.frame == self.frame && !other.is_sitting)
            .filter_map(|other| {
                let offset = other.position - self.positions[1];
                let ahead = offset.dot(direction);
                let aside = offset.dot(side);
                let is_ahead = ahead > 0.05
                    && ahead < AVOIDED_RANGE.min(distance)
                    && aside.abs() < 0.5
                    && self.companion != Some(other.id);
                let is_touching = ahead.hypot(aside) < BODY_WIDTH;
                let is_in_the_way = (is_ahead || is_touching) && offset.y.abs() < 1.0;
                is_in_the_way.then_some((ahead, aside, other))
            })
            // Whoever is ahead first, then whoever touches from behind.
            .min_by(|(first, ..), (second, ..)| {
                let is_behind = |ahead: f64| ahead < 0.05;
                let order = is_behind(*first).cmp(&is_behind(*second));
                order.then(first.total_cmp(second))
            })
            .map(|(ahead, aside, other)| {
                let strength = 1.1 * (1.0 - ahead.max(0.0) / AVOIDED_RANGE);
                // Both must not choose the same side.
                let away = if aside.abs() > 0.05 {
                    -aside.signum()
                } else if self.id > other.id {
                    1.0
                } else {
                    -1.0
                };
                let slowdown = if ahead < 0.05 {
                    // Side by side at the same pace, they would stay one in the other.
                    if self.id > other.id { 0.6 } else { 1.0 }
                } else if other.is_walking && ahead < 0.6 {
                    0.45
                } else {
                    0.85
                };
                (side * away * strength, slowdown)
            })
    }

    /// Two persons with the same model do not wear the same colours.
    pub fn outfit(&self) -> [f32; 4] {
        let dice = |axis: u64| share(&[about::OUTFIT, self.id, axis]);
        if dice(0) < USUAL_OUTFIT_SHARE {
            return USUAL_OUTFIT;
        }
        // Trousers and skirts change less: blue, grey or brown, but rarely pink.
        let turn = |axis: u64, reach: f64| ((dice(axis) * 2.0 - 1.0) * reach) as f32;
        let brightness = |axis: u64| (0.6 * 2.6_f64.powf(dice(axis))) as f32;
        [
            turn(1, std::f64::consts::PI),
            brightness(2),
            turn(3, 0.5),
            brightness(4),
        ]
    }

    pub fn luggage(&self) -> Luggage {
        let draw = share(&[about::LUGGAGE, self.id]);
        let [rucksacks, suitcases] = if self.is_child {
            [0.45, 0.0]
        } else {
            LUGGAGE_SHARES
        };
        if draw < rucksacks {
            Luggage::Rucksack
        } else if draw < rucksacks + suitcases {
            Luggage::Suitcase
        } else {
            Luggage::None
        }
    }

    /// How open it is, from 0 to 1. Not everyone has one, nor opens it at the first drop. Those who pull a
    /// suitcase or who sit have no hand for it.
    pub fn umbrella(&self, rain: f32) -> f32 {
        if share(&[about::UMBRELLA, self.id]) > UMBRELLA_SHARE
            || self.luggage() == Luggage::Suitcase
            || self.is_sitting()
            || self.gesture == Gesture::Run
        {
            return 0.0;
        }
        let patience = between(&[about::UMBRELLA, self.id, 1], 0.03, 0.2) as f32;
        ((rain - patience) / 0.03).clamp(0.0, 1.0)
    }

    pub fn umbrella_color(&self) -> [f32; 3] {
        UMBRELLA_COLORS[pick(&[about::UMBRELLA, self.id, 2], UMBRELLA_COLORS.len())]
    }

    pub fn luggage_color(&self) -> [f32; 3] {
        LUGGAGE_COLORS[pick(&[about::LUGGAGE, self.id, 1], LUGGAGE_COLORS.len())]
    }

    /// `tick_share` goes from 0 to 1 between the last two ticks.
    pub fn heading(&self, tick_share: f64) -> DQuat {
        let [before, now] = self.headings;
        DQuat::from_rotation_y(before + turn_between(before, now) * tick_share)
    }

    pub fn pose(&self, seconds: f64, tick_share: f64) -> PersonPose {
        let phase = between(&[about::PHASE, self.id], 0.0, 60.0);
        let moment = |gesture: Gesture, start: f64| GestureMoment {
            gesture,
            progress: if gesture.is_walk() {
                self.walked[0] + (self.walked[1] - self.walked[0]) * tick_share + phase
            } else if gesture == Gesture::Wave {
                seconds - start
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
        let [old_look, new_look] = self.looks;
        PersonPose {
            now: moment(self.gesture, self.gesture_start),
            before,
            look: std::array::from_fn(|axis| {
                (old_look[axis] + (new_look[axis] - old_look[axis]) * tick_share) as f32
            }),
        }
    }

    /// Goes from the axes of the world to those of a body, or the other way. Does not move on the image.
    pub fn change_frame(&mut self, frame: Frame, pose: &TrackPose) {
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

const _: () = assert!(SEEN_SIDE < PI);
