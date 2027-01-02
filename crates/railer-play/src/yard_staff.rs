//! Workers of the yards: they walk beside the tracks, stop, look at the wagons, and raise an arm when a
//! train passes, as the French ones do to tell the driver that they have seen it.
//!
//! Each track of a yard may have one, always the same for the same hour. Nothing of it is saved.

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use glam::{DQuat, DVec2, DVec3, dvec2};
use railer_renderer::luggage::Carried;
use railer_renderer::people::{Gesture, GestureMoment, PersonDescription, PersonPose};
use railer_renderer::scene::PersonInstance;
use railer_scenery::platform_mesh::TrackChords;
use railer_scenery::track_mesh::ballast_height;
use railer_sim::format::yard::YardFile;
use railer_sim::track::Track;
use railer_sim::world::World;

use crate::dice::{between, pick, roll, share};
use crate::passengers::nearest_of_train;

const SEED: u64 = 0x7961_7264;
/// Apart from the numbers of the passengers and of those lined up.
const STAFF_INSTANCES: u64 = 0xF1 << 48;
const STEPS_PER_TICK: u32 = 10;
const TICK_SECONDS: f64 = 0.1;
/// Metres from the viewer to which there are workers, then to which they stay.
const RANGE: [f64; 2] = [400.0, 450.0];
const MOST_WORKERS: usize = 8;
/// Chance for a track to have one, by night then by day.
const PRESENCE: [f64; 2] = [0.1, 0.4];
/// Hours between which it is day for them.
const DAY: [f64; 2] = [5.5, 21.0];
/// Metres from the axis of the track, the best first: an arm away from the vehicles, and clear of the masts.
const BESIDE: [f64; 3] = [2.5, 2.3, 2.15];
/// Share of the longest way that one farther from the track must have.
const LONG_ENOUGH: f64 = 0.7;
/// Metres from the axis of any other track.
const CLEARANCE: f64 = 2.1;
/// Metres between two places along a track, and left at its ends.
const STEP: f64 = 4.0;
const END_MARGIN: f64 = 6.0;
/// Metres per second.
const PACE: f64 = 1.05;
/// Seconds between two walks.
const PAUSES: [f64; 2] = [8.0, 55.0];
const LONGEST_WALK: f64 = 70.0;
/// Metres from a train that moves at which they stop and look at it, and at which they greet it.
const WATCH_RANGE: f64 = 60.0;
const GREETING_RANGE: f64 = 38.0;
/// Metres per second. Slower, a train is only shunting.
const LEAST_GREETED_SPEED: f64 = 2.5;
const GREETING_SECONDS: f64 = 4.2;
const BLEND_SECONDS: f64 = 0.4;
/// Radians per tick.
const LARGEST_TURN: f64 = 0.3;

/// Where a worker walks: places beside a track of a yard, on the ground.
struct Beat {
    seed: u64,
    places: Vec<DVec3>,
}

struct Worker {
    model: usize,
    outfit: [f32; 4],
    /// Metres from the first place, at the last two ticks.
    along: [f64; 2],
    target: f64,
    headings: [f64; 2],
    walked: [f64; 2],
    /// Of the staff, until which they stand.
    pause_end: f64,
    walk_count: u64,
    gesture: Gesture,
    gesture_start: f64,
    former: Option<(Gesture, f64)>,
    /// Of the staff, until which they raise an arm.
    greeting_end: f64,
    has_greeted: bool,
}

#[derive(Default)]
pub struct YardStaff {
    beats: Vec<Beat>,
    /// The models that are workers, and what they wear.
    models: Vec<(usize, [f32; 4])>,
    workers: BTreeMap<usize, Worker>,
    step_count: u32,
    tick_count: u64,
}

impl Beat {
    fn length(&self) -> f64 {
        (self.places.len() - 1) as f64 * STEP
    }

    fn position(&self, along: f64) -> DVec3 {
        let place = (along / STEP).clamp(0.0, (self.places.len() - 1) as f64);
        let index = (place as usize).min(self.places.len() - 2);
        self.places[index].lerp(self.places[index + 1], place - index as f64)
    }

    fn middle(&self) -> DVec3 {
        self.places[self.places.len() / 2]
    }
}

/// Where the workers of a yard walk. Any thread can find it.
pub struct YardBeats(Vec<Beat>);

impl YardBeats {
    /// `chords` are those of the whole track.
    pub fn new(track: &Track, chords: &TrackChords, yard: Option<&YardFile>) -> Self {
        Self(yard.map_or_else(Vec::new, |yard| lay_beats(track, chords, yard)))
    }
}

/// On the side of each track with the most room, in one piece.
fn lay_beats(track: &Track, chords: &TrackChords, yard: &YardFile) -> Vec<Beat> {
    let mut beats = Vec::new();
    for siding in yard.sidings.iter().filter(|siding| !siding.is_kept_clear) {
        let Some(segment) = track.segment(siding.segment) else {
            continue;
        };
        let (start, end) = (
            siding.start_distance + END_MARGIN,
            (siding.end_distance - END_MARGIN).min(segment.length()),
        );
        let count = ((end - start) / STEP).max(0.0) as usize;
        let offsets = BESIDE.iter().flat_map(|offset| [*offset, -offset]);
        let ways = offsets.map(|offset| {
            let mut longest: Vec<DVec3> = Vec::new();
            let mut piece = Vec::new();
            for index in 0..=count {
                let pose = segment.pose_at(start + index as f64 * STEP);
                let place = pose.position + pose.orientation * DVec3::X * offset;
                let beside = chords.tracks_beside(track, place, 4.0);
                let is_clear = beside.iter().all(|one| one.offset.abs() > CLEARANCE);
                if is_clear {
                    // On the highest of the beds that meet there.
                    let height = beside
                        .iter()
                        .map(|one| one.pose.position.y + ballast_height(one.offset))
                        .fold(pose.position.y + ballast_height(offset), f64::max);
                    piece.push(DVec3::new(place.x, height, place.z));
                }
                if !is_clear || index == count {
                    if piece.len() > longest.len() {
                        longest = std::mem::take(&mut piece);
                    }
                    piece.clear();
                }
            }
            longest
        });
        let ways: Vec<Vec<DVec3>> = ways.collect();
        let longest = ways.iter().map(Vec::len).max().unwrap_or(0) as f64;
        let chosen = ways
            .into_iter()
            .find(|way| way.len() as f64 >= longest * LONG_ENOUGH);
        let places = chosen.unwrap_or_default();
        if places.len() > 3 {
            let seed = roll(&[SEED, u64::from(siding.id.0)]);
            beats.push(Beat { seed, places });
        }
    }
    beats
}

impl YardStaff {
    pub fn set_models(&mut self, descriptions: &[PersonDescription]) {
        let models = descriptions.iter().enumerate();
        self.models = models
            .filter(|(_, description)| description.is_worker)
            .map(|(index, description)| (index, description.outfit))
            .collect();
        self.workers.clear();
    }

    /// For a new trip. Nothing without a yard.
    pub fn restart(&mut self, track: &Track, yard: Option<&YardFile>) {
        let yard = yard.filter(|yard| !yard.sidings.is_empty());
        *self = Self {
            beats: yard.map_or_else(Vec::new, |yard| {
                lay_beats(track, &TrackChords::new(track), yard)
            }),
            models: std::mem::take(&mut self.models),
            ..Self::default()
        };
    }

    /// For another part of the same network: whoever walks along a track that both have goes on.
    pub fn change_beats(&mut self, YardBeats(beats): YardBeats) {
        self.workers = std::mem::take(&mut self.workers)
            .into_iter()
            .filter_map(|(number, worker)| {
                let seed = self.beats[number].seed;
                let number = beats.iter().position(|beat| beat.seed == seed)?;
                Some((number, worker))
            })
            .collect();
        self.beats = beats;
    }

    /// Where each one is.
    pub fn places(&self) -> Vec<[f64; 3]> {
        let workers = self.workers.iter();
        workers
            .map(|(index, worker)| self.beats[*index].position(worker.along[1]).to_array())
            .collect()
    }

    fn seconds(&self) -> f64 {
        self.tick_count as f64 * TICK_SECONDS
    }

    /// After each step of the world.
    pub fn step(&mut self, world: &World) {
        if self.beats.is_empty() || self.models.is_empty() {
            return;
        }
        self.step_count += 1;
        if self.step_count >= STEPS_PER_TICK {
            self.step_count = 0;
            self.tick_count += 1;
            self.tick(world);
        }
    }

    /// Before the first step of a trip, for a game that is paused.
    pub fn settle(&mut self, world: &World, is_elsewhere: bool) {
        if self.beats.is_empty() || self.models.is_empty() {
            return;
        }
        if self.tick_count == 0 {
            self.tick_count = 1;
            self.tick(world);
        } else if is_elsewhere {
            let viewer = world.traffic.viewer.unwrap_or_default();
            self.choose_workers(viewer, world.clock_seconds());
        }
    }

    fn tick(&mut self, world: &World) {
        let viewer = world.traffic.viewer.unwrap_or_default();
        let seconds = self.seconds();
        self.choose_workers(viewer, world.clock_seconds());
        let moving: Vec<(DVec3, DVec3)> = world
            .trains
            .values()
            .filter(|train| train.speed().abs() > LEAST_GREETED_SPEED)
            .map(|train| {
                let front = train.front_distance();
                let path = train.body_path();
                let end = |distance| path.pose_at(&world.track, distance).position;
                (end(front), end(front - train.length()))
            })
            .collect();
        for (index, worker) in &mut self.workers {
            let beat = &self.beats[*index];
            let here = beat.position(worker.along[1]);
            let nearest = moving
                .iter()
                .map(|(front, rear)| nearest_of_train(here, [*front, *rear]))
                .min_by(|first, second| {
                    first
                        .distance_squared(here)
                        .total_cmp(&second.distance_squared(here))
                });
            worker.advance(beat, seconds, nearest);
        }
    }

    fn choose_workers(&mut self, viewer: DVec3, clock_seconds: f64) {
        let beats = &self.beats;
        self.workers
            .retain(|index, _| beats[*index].middle().distance(viewer) < RANGE[1]);
        let hour = (clock_seconds / 3600.0).rem_euclid(24.0);
        let presence = PRESENCE[usize::from((DAY[0]..DAY[1]).contains(&hour))];
        for (index, beat) in beats.iter().enumerate() {
            if self.workers.len() >= MOST_WORKERS {
                break;
            }
            let is_near = beat.middle().distance(viewer) < RANGE[0];
            if !is_near || self.workers.contains_key(&index) || share(&[beat.seed, 1]) > presence {
                continue;
            }
            let along = share(&[beat.seed, 2]) * beat.length();
            let heading = between(&[beat.seed, 3], -PI, PI);
            let (model, outfit) = self.models[pick(&[beat.seed, 4], self.models.len())];
            self.workers.insert(
                index,
                Worker {
                    model,
                    outfit,
                    along: [along; 2],
                    target: along,
                    headings: [heading; 2],
                    walked: [0.0; 2],
                    pause_end: self.tick_count as f64 * TICK_SECONDS
                        + between(&[beat.seed, 5], 1.0, 20.0),
                    walk_count: 0,
                    gesture: Gesture::Stand1,
                    gesture_start: 0.0,
                    former: None,
                    greeting_end: 0.0,
                    has_greeted: false,
                },
            );
        }
    }

    /// Those to draw. `progress` goes from 0 to 1 between the last two steps of the simulation.
    pub fn add_instances(&self, progress: f64, people: &mut Vec<PersonInstance>) {
        let tick_share = (f64::from(self.step_count) + progress) / f64::from(STEPS_PER_TICK);
        let seconds = self.seconds() - TICK_SECONDS * (1.0 - tick_share);
        for (index, worker) in &self.workers {
            let beat = &self.beats[*index];
            let mix = |[before, now]: [f64; 2]| before + (now - before) * tick_share;
            let [before, now] = worker.headings;
            let heading = before + turn_between(before, now) * tick_share;
            people.push(PersonInstance {
                instance_id: STAFF_INSTANCES | *index as u64,
                model: worker.model,
                position: beat.position(mix(worker.along)),
                orientation: DQuat::from_rotation_y(heading).as_quat(),
                scale: between(&[beat.seed, 6], 0.97, 1.03) as f32,
                pose: worker.pose(seconds, mix(worker.walked), beat.seed),
                outfit: worker.outfit,
                carried: Carried::default(),
                carried_colors: [[0.0; 3]; 2],
                lamp_illuminance: 0.0,
                is_in_saloon: false,
            });
        }
    }
}

fn turn_between(from: f64, to: f64) -> f64 {
    (to - from + PI).rem_euclid(TAU) - PI
}

impl Worker {
    fn advance(&mut self, beat: &Beat, seconds: f64, train: Option<DVec3>) {
        self.along[0] = self.along[1];
        self.headings[0] = self.headings[1];
        self.walked[0] = self.walked[1];
        let here = beat.position(self.along[1]);
        let gap = train.map_or(f64::INFINITY, |train| train.distance(here));
        if gap > WATCH_RANGE {
            self.has_greeted = false;
        } else if let Some(train) = train {
            // Nobody walks beside a train that moves.
            self.turn_towards(train - here);
            self.pause_end = self.pause_end.max(seconds + 3.0);
            if !self.has_greeted && gap < GREETING_RANGE {
                self.has_greeted = true;
                self.greeting_end = seconds + GREETING_SECONDS;
                self.change_gesture(Gesture::Wave, seconds);
            }
        }
        if seconds < self.greeting_end {
            return;
        }
        if seconds < self.pause_end {
            if self.gesture.is_walk() || self.gesture == Gesture::Wave {
                let question = [beat.seed, 10, self.walk_count];
                let standing = [
                    Gesture::Stand1,
                    Gesture::LookAround1,
                    Gesture::Stand3,
                    Gesture::LookAround2,
                    Gesture::Wait1,
                ];
                self.change_gesture(standing[pick(&question, standing.len())], seconds);
            }
            return;
        }
        let left = self.target - self.along[1];
        if left.abs() < 0.05 {
            self.walk_count += 1;
            let question = |which: u64| [beat.seed, which, self.walk_count];
            if self.gesture.is_walk() {
                self.pause_end = seconds + between(&question(11), PAUSES[0], PAUSES[1]);
                // Towards the vehicles, or anywhere.
                self.headings[1] += between(&question(12), -1.2, 1.2);
                return;
            }
            let reach = between(&question(13), -LONGEST_WALK, LONGEST_WALK);
            self.target = (self.along[1] + reach).clamp(0.0, beat.length());
            return;
        }
        let ahead = beat.position(self.along[1] + left.signum()) - here;
        let turn = self.turn_towards(ahead);
        self.change_gesture(Gesture::Walk, seconds);
        if turn.abs() < 1.0 {
            let step = (PACE * TICK_SECONDS).min(left.abs());
            self.along[1] += step * left.signum();
            self.walked[1] += step;
        }
    }

    /// Returns what is left to turn.
    fn turn_towards(&mut self, direction: DVec3) -> f64 {
        let flat: DVec2 = dvec2(direction.x, direction.z);
        if flat.length_squared() < 1e-6 {
            return 0.0;
        }
        let turn = turn_between(self.headings[1], direction.x.atan2(direction.z));
        let step = turn.clamp(-LARGEST_TURN, LARGEST_TURN);
        self.headings[1] += step;
        turn - step
    }

    fn change_gesture(&mut self, gesture: Gesture, seconds: f64) {
        if gesture != self.gesture {
            self.former = Some((self.gesture, self.gesture_start));
            self.gesture = gesture;
            self.gesture_start = seconds;
        }
    }

    fn pose(&self, seconds: f64, walked: f64, seed: u64) -> PersonPose {
        let phase = between(&[seed, 20], 0.0, 30.0);
        let moment = |gesture: Gesture, start: f64| GestureMoment {
            gesture,
            progress: if gesture.is_walk() {
                walked + phase
            } else if gesture == Gesture::Wave {
                seconds - start
            } else {
                seconds - start + phase
            },
        };
        let left = 1.0 - (seconds - self.gesture_start) / BLEND_SECONDS;
        PersonPose {
            now: moment(self.gesture, self.gesture_start),
            before: self
                .former
                .filter(|_| left > 0.0)
                .map(|(gesture, start)| (moment(gesture, start), left.min(1.0) as f32)),
            look: [0.0; 2],
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path as FilePath;

    use railer_sim::format::read_file;
    use railer_sim::format::route_files::read_track;

    use super::*;

    fn walk(seconds: f64, train: impl Fn(f64) -> Option<DVec3>) -> Vec<(Gesture, f64)> {
        let places = (0..20).map(|index| DVec3::Z * STEP * f64::from(index));
        let beat = Beat {
            seed: 5,
            places: places.collect(),
        };
        let mut worker = Worker {
            model: 0,
            outfit: [0.0; 4],
            along: [30.0; 2],
            target: 30.0,
            headings: [0.0; 2],
            walked: [0.0; 2],
            pause_end: 0.0,
            walk_count: 0,
            gesture: Gesture::Stand1,
            gesture_start: 0.0,
            former: None,
            greeting_end: 0.0,
            has_greeted: false,
        };
        (0..(seconds / TICK_SECONDS) as u32)
            .map(|tick| {
                let seconds = f64::from(tick) * TICK_SECONDS;
                worker.advance(&beat, seconds, train(seconds));
                (worker.gesture, worker.along[1])
            })
            .collect()
    }

    #[test]
    fn a_worker_walks_and_greets_each_train_once() {
        let alone = walk(600.0, |_| None);
        let is_greeting = |(gesture, _): &(Gesture, f64)| *gesture == Gesture::Wave;
        assert!(!alone.iter().any(is_greeting));
        assert!(alone.iter().any(|(gesture, _)| gesture.is_walk()));
        assert!(alone.iter().all(|(_, along)| (0.0..=76.0).contains(along)));

        // At 20 m/s, 6 m from the beat, twice.
        let train = |seconds: f64| {
            let place = seconds.rem_euclid(60.0) * 20.0 - 400.0;
            Some(DVec3::new(6.0, 0.0, place))
        };
        let greeted = walk(120.0, train);
        let mut starts = greeted.windows(2);
        let count = starts.by_ref();
        let count = count.filter(|pair| !is_greeting(&pair[0]) && is_greeting(&pair[1]));
        assert_eq!(count.count(), 2);
        assert!(!is_greeting(greeted.last().unwrap()));
    }

    #[test]
    fn nobody_walks_on_the_tracks_of_a_yard() {
        let content = FilePath::new(env!("CARGO_MANIFEST_DIR")).join("../../content/routes");
        for route in ["test_yard", "avignon_narbonne"] {
            let track = read_track(&content.join(route)).unwrap();
            let yard: YardFile = read_file(&content.join(route).join("yard.ron")).unwrap();
            let track = Track::new(&track).unwrap();
            let chords = TrackChords::new(&track);
            let beats = lay_beats(&track, &chords, &yard);
            assert!(
                beats.len() * 2 > yard.sidings.len(),
                "{route}: {}",
                beats.len()
            );
            for beat in &beats {
                for step in 0..(beat.length() * 2.0) as u32 {
                    let place = beat.position(f64::from(step) / 2.0);
                    for beside in chords.tracks_beside(&track, place, 4.0) {
                        assert!(beside.offset.abs() > 1.9, "{route}: {place}");
                    }
                }
            }
        }
    }
}
