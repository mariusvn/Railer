//! The player on foot, beside the trains: gravity, the ground, the platforms and the vehicles.

use std::f32::consts::{PI, TAU};
use std::time::Duration;

use glam::{DVec2, DVec3, Quat, Vec3};
use railer_renderer::scene::Camera;
use railer_scenery::platform_mesh::{TrackChords, extent_with_ramps, section_at};
use railer_scenery::terrain::Terrain;
use railer_scenery::track_mesh::walked_height;
use railer_sim::track::Track;
use winit::keyboard::KeyCode;

use crate::cameras::{CameraTargets, heading_of};
use crate::input::InputState;
use crate::simulation::Simulation;

const WALK_SPEED: f64 = 1.9;
const RUN_SPEED: f64 = 5.5;
const EYE_HEIGHT: f64 = 1.7;
const LARGEST_PITCH: f32 = 1.45;
const GRAVITY: f64 = 9.81;
/// Seconds in which the speed, the height of the eyes and the sway of the head go most of the way.
const SPEED_EASING: f64 = 0.09;
const EYE_EASING: f64 = 0.1;
const SWAY_EASING: f64 = 0.2;
/// Metres above which the eyes jump instead of following the feet.
const LONGEST_EYE_DELAY: f64 = 2.0;
/// Metres of a step, walking and running.
const STEP_LENGTHS: [f64; 2] = [0.75, 1.4];
/// Metres that the head goes up and sideways while walking. Twice as much while running.
const SWAY_UP: f64 = 0.014;
const SWAY_SIDEWAYS: f64 = 0.009;
/// Metres per second, while stepping up or down.
const CLIMB_SPEED: f64 = 3.0;
/// Enough for the highest platform from the foot of the ballast. Anything higher is a wall.
const HIGHEST_STEP: f64 = 1.5;
/// The same for buildings and objects.
const HIGHEST_OBJECT_STEP: f64 = 0.5;
/// Metres from which a step slows down, and the share of the speed left.
const TALL_STEP: f64 = 0.3;
const TALL_STEP_SPEED: f64 = 0.35;
/// Metres from the track axis to where the player gets down from a cab.
const BESIDE_TRACK: f64 = 2.2;
/// From the axis of a track, within which it makes the ground.
const TRACK_REACH: f64 = 4.0;
/// Metres above the rails within which the player is on a track, and not on a bridge or a hill over it.
const TRACK_HEADROOM: f64 = 2.0;
const FOOT_HALF_WIDTH: f64 = 0.09;
const VEHICLE_HALF_WIDTH: f64 = 1.5;
const VEHICLE_HEIGHT: f64 = 4.3;
const BODY_RADIUS: f64 = 0.25;
/// Shorter than the body, so that it cannot go through a wall between two steps.
const LONGEST_MOVE: f64 = 0.1;
/// Of the straight pieces that follow a vehicle or a platform.
const PIECE_LENGTH: f64 = 5.0;
/// Metres around the player within which the solids are kept, and that he walks before a new search.
const SOLIDS_REACH: f64 = 8.0;
const SOLIDS_MARGIN: f64 = 3.0;
/// Upwards part of the normal of a triangle that is a floor or a ceiling, and not a wall.
const FLOOR_NORMAL: f64 = 0.7;

#[derive(Default)]
pub struct Walker {
    /// Of the feet.
    pub position: DVec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Along the ground.
    velocity: DVec3,
    vertical_speed: f64,
    is_climbing: bool,
    /// Follows the height of the feet, more gently.
    eye_foot_height: f64,
    /// In steps, the left and the right ones.
    stride: f64,
    /// One while walking, two while running.
    sway: f64,
    platforms: Vec<PlatformStrip>,
    chords: Option<TrackChords>,
    solids: Solids,
    script: Option<ScriptedWalk>,
}

#[derive(Clone, Copy)]
struct ScriptedWalk {
    remaining: Duration,
    is_running: bool,
}

/// The triangles of the buildings and objects around a place.
#[derive(Default)]
struct Solids {
    center: Option<DVec3>,
    triangles: Vec<[DVec3; 3]>,
}

/// A straight piece of a platform, along its edge.
struct PlatformStrip {
    start: DVec3,
    end: DVec3,
    outward: DVec3,
    width: f64,
}

/// A straight piece of a vehicle: its ends, at the top of the rails.
struct Obstacle {
    start: DVec3,
    end: DVec3,
    /// Whether nothing follows on that side: the player can stand there.
    is_start_free: bool,
    is_end_free: bool,
}

/// What the ground is made of.
struct Ground<'a> {
    track: &'a Track,
    terrain: Option<&'a Terrain>,
    platforms: &'a [PlatformStrip],
    chords: Option<&'a TrackChords>,
    solids: &'a [[DVec3; 3]],
}

impl Walker {
    /// Down from a cab, `rail` being on the track axis beside it: on the side of the platform if
    /// there is one, else away from the other tracks, else on the left.
    pub fn beside(track: &Track, rail: DVec3, left: DVec3, terrain: Option<&Terrain>) -> Self {
        let chords = TrackChords::new(track);
        let platforms = platform_strips(track, &chords);
        let left = DVec3::new(left.x, 0.0, left.z).normalize_or(DVec3::X);
        let [on_left, on_right] = [left, -left].map(|side| rail + side * BESIDE_TRACK);
        let clearance = |place: DVec3| {
            chords
                .tracks_beside(track, place, BESIDE_TRACK)
                .iter()
                .map(|beside| beside.offset.abs())
                .fold(BESIDE_TRACK, f64::min)
        };
        let is_on_platform = |place| platform_height(&platforms, place).is_some();
        let is_right = !is_on_platform(on_left)
            && (is_on_platform(on_right) || clearance(on_right) > clearance(on_left) + 0.1);
        let mut position = if is_right { on_right } else { on_left };
        let ground = Ground {
            track,
            terrain,
            platforms: &platforms,
            chords: Some(&chords),
            solids: &[],
        };
        position.y = ground.height(position).unwrap_or(position.y);
        Self {
            position,
            eye_foot_height: position.y,
            // Along the train, towards what it pulls.
            yaw: heading_of(DVec3::Y.cross(left)) as f32,
            platforms,
            chords: Some(chords),
            ..Self::default()
        }
    }

    /// Straight ahead, instead of the keys.
    pub fn walk_by_script(&mut self, heading_degrees: f32, remaining: Duration, is_running: bool) {
        self.yaw = -heading_degrees.to_radians();
        self.script = Some(ScriptedWalk {
            remaining,
            is_running,
        });
    }

    /// The arrows of the free camera, or the four driving keys, which do nothing on foot.
    pub(crate) fn update(
        &mut self,
        camera: &mut Camera,
        input: &InputState,
        targets: &CameraTargets,
        elapsed: Duration,
    ) {
        let rotation = input.look_motion();
        self.yaw = (self.yaw - rotation.x + PI).rem_euclid(TAU) - PI;
        self.pitch = (self.pitch - rotation.y).clamp(-LARGEST_PITCH, LARGEST_PITCH);

        let axis = |positive: [KeyCode; 2], negative: [KeyCode; 2]| {
            let is_pressed = |keys: [KeyCode; 2]| keys.iter().any(|&key| input.is_key_pressed(key));
            f32::from(is_pressed(positive)) - f32::from(is_pressed(negative))
        };
        let mut direction = Vec3::new(
            axis(
                [KeyCode::ArrowRight, KeyCode::KeyD],
                [KeyCode::ArrowLeft, KeyCode::KeyA],
            ),
            0.0,
            axis(
                [KeyCode::ArrowDown, KeyCode::KeyS],
                [KeyCode::ArrowUp, KeyCode::KeyW],
            ),
        );
        let mut is_running =
            input.is_key_pressed(KeyCode::ShiftLeft) || input.is_key_pressed(KeyCode::ShiftRight);
        if let Some(script) = &mut self.script {
            direction = Vec3::NEG_Z;
            is_running = script.is_running;
            script.remaining = script.remaining.saturating_sub(elapsed);
        }
        self.script.take_if(|script| script.remaining.is_zero());
        let speed = if is_running { RUN_SPEED } else { WALK_SPEED };
        let turn = Quat::from_rotation_y(self.yaw);
        let wanted = (turn * direction.normalize_or_zero()).as_dvec3() * speed;
        self.walk(wanted, targets, elapsed.as_secs_f64());

        let turns = self.stride * std::f64::consts::PI;
        let up = (2.0 * turns).sin() * SWAY_UP * self.sway;
        let sideways = turns.sin() * SWAY_SIDEWAYS * self.sway;
        camera.position = self.position.with_y(self.eye_foot_height + EYE_HEIGHT + up)
            + (turn * Vec3::X).as_dvec3() * sideways;
        camera.yaw = self.yaw;
        camera.set_pitch(self.pitch);
    }

    fn walk(&mut self, wanted: DVec3, targets: &CameraTargets, seconds: f64) {
        if seconds <= 0.0 {
            return;
        }
        self.solids.follow(self.position, targets);
        let easing = |duration: f64| 1.0 - (-seconds / duration).exp();
        let slowing = if self.is_climbing {
            TALL_STEP_SPEED
        } else {
            1.0
        };
        self.velocity += (wanted * slowing - self.velocity) * easing(SPEED_EASING);

        let obstacles = obstacles_near(targets.simulation, self.position);
        let platforms = std::mem::take(&mut self.platforms);
        let chords = self.chords.take();
        let solids = std::mem::take(&mut self.solids);
        let ground = Ground {
            track: &targets.simulation.world.track,
            terrain: targets.terrain,
            platforms: &platforms,
            chords: chords.as_ref(),
            solids: &solids.triangles,
        };
        let start = self.position;
        let movement = self.velocity * seconds;
        let step_count = (movement.length() / LONGEST_MOVE).ceil().max(1.0);
        for _ in 0..step_count as usize {
            self.step(
                movement / step_count,
                seconds / step_count,
                &obstacles,
                &solids.triangles,
                |place| ground.height(place),
            );
        }
        self.platforms = platforms;
        self.chords = chords;
        self.solids = solids;

        let travelled = (self.position - start).with_y(0.0).length();
        // Against a wall, the legs stop too.
        self.velocity = self.velocity.clamp_length_max(travelled / seconds);
        let speed = self.velocity.length();
        let run_share = ((speed - WALK_SPEED) / (RUN_SPEED - WALK_SPEED)).clamp(0.0, 1.0);
        let [walk_step, run_step] = STEP_LENGTHS;
        let step_length = walk_step + (run_step - walk_step) * run_share;
        self.stride = (self.stride + speed * seconds / step_length).rem_euclid(2.0);
        let is_on_ground = self.vertical_speed == 0.0;
        let sway = if is_on_ground {
            (speed / WALK_SPEED).min(1.0) + run_share
        } else {
            0.0
        };
        self.sway += (sway - self.sway) * easing(SWAY_EASING);
        let delay = self.position.y - self.eye_foot_height;
        self.eye_foot_height += if delay.abs() > LONGEST_EYE_DELAY {
            delay
        } else {
            delay * easing(EYE_EASING)
        };
    }

    fn step(
        &mut self,
        movement: DVec3,
        seconds: f64,
        obstacles: &[Obstacle],
        solids: &[[DVec3; 3]],
        ground: impl Fn(DVec3) -> Option<f64>,
    ) {
        let mut place = self.position + movement;
        push_out(&mut place, obstacles);
        push_out_of_walls(&mut place, solids);
        let mut height = ground(place);
        if height.is_some_and(|height| height > self.position.y + HIGHEST_STEP) {
            place = self.position;
            push_out(&mut place, obstacles);
            height = ground(place);
        }
        self.position = place;
        // Without loaded ground, the player stays at the same height.
        let Some(height) = height else {
            return;
        };
        let rise = height - self.position.y;
        self.is_climbing = rise > TALL_STEP;
        if rise >= 0.0 || (rise > -TALL_STEP && self.vertical_speed == 0.0) {
            let largest = CLIMB_SPEED * seconds;
            self.position.y += rise.clamp(-largest, largest);
            self.vertical_speed = 0.0;
        } else {
            self.vertical_speed -= GRAVITY * seconds;
            self.position.y = height.max(self.position.y + self.vertical_speed * seconds);
            if self.position.y == height {
                self.vertical_speed = 0.0;
            }
        }
    }
}

impl Solids {
    fn follow(&mut self, place: DVec3, targets: &CameraTargets) {
        if self
            .center
            .is_some_and(|center| center.distance(place) < SOLIDS_MARGIN)
        {
            return;
        }
        self.center = Some(place);
        self.triangles.clear();
        if let (Some(streaming), Some(terrain)) = (targets.streaming, targets.terrain) {
            streaming.add_solids_near(
                targets.objects,
                terrain,
                place,
                SOLIDS_REACH,
                &mut self.triangles,
            );
        }
        if let Some(furniture) = targets.furniture {
            furniture.add_solids_near(place, SOLIDS_REACH, &mut self.triangles);
        }
    }
}

impl Ground<'_> {
    /// Beside a track, the terrain only counts below the rails: it can be the hill above a tunnel.
    fn height(&self, place: DVec3) -> Option<f64> {
        let rails = self
            .chords
            .map(|chords| chords.tracks_beside(self.track, place, TRACK_REACH))
            .unwrap_or_default();
        let mut track_height: Option<f64> = None;
        let mut rail_height: Option<f64> = None;
        for beside in &rails {
            let rail = beside.pose.position.y;
            if rail > place.y + HIGHEST_STEP || rail < place.y - TRACK_HEADROOM {
                continue;
            }
            let surface = walked_height(beside.offset, FOOT_HALF_WIDTH);
            let point = DVec3::new(beside.offset, surface, 0.0);
            let height = rail + (beside.pose.orientation * point).y;
            track_height = Some(track_height.map_or(height, |other| other.max(height)));
            rail_height = Some(rail_height.map_or(rail, |other| other.max(rail)));
        }
        let terrain = self
            .terrain
            .and_then(|terrain| terrain.ground_height(place.x, -place.z))
            .filter(|&height| rail_height.is_none_or(|rail| height < rail));
        let platform = platform_height(self.platforms, place)
            .filter(|&height| height <= place.y + HIGHEST_STEP);
        let floors = self
            .solids
            .iter()
            .filter_map(|triangle| floor_height(triangle, place))
            .filter(|&height| height <= place.y + HIGHEST_OBJECT_STEP);
        track_height
            .into_iter()
            .chain(terrain)
            .chain(platform)
            .chain(floors)
            .reduce(f64::max)
    }
}

fn plan(place: DVec3) -> DVec2 {
    DVec2::new(place.x, place.z)
}

fn is_level(&[first, second, third]: &[DVec3; 3]) -> bool {
    let normal = (second - first).cross(third - first);
    normal.y.abs() > FLOOR_NORMAL * normal.length()
}

/// Of a level triangle, right above or below a place.
pub(crate) fn floor_height(triangle: &[DVec3; 3], place: DVec3) -> Option<f64> {
    let [first, second, third] = *triangle;
    let [to_second, to_third] = [second, third].map(|corner| plan(corner - first));
    let area = to_second.perp_dot(to_third);
    let offset = plan(place - first);
    let second_share = offset.perp_dot(to_third) / area;
    let third_share = to_second.perp_dot(offset) / area;
    let is_inside = second_share >= 0.0 && third_share >= 0.0 && second_share + third_share <= 1.0;
    (is_inside && is_level(triangle)).then_some(
        first.y + (second.y - first.y) * second_share + (third.y - first.y) * third_share,
    )
}

/// Sideways, out of what stands between the knees and the head.
fn push_out_of_walls(place: &mut DVec3, solids: &[[DVec3; 3]]) {
    let (low, high) = (place.y + HIGHEST_OBJECT_STEP, place.y + EYE_HEIGHT);
    for triangle in solids {
        let [first, second, third] = *triangle;
        let (lowest, highest) = (first.min(second).min(third), first.max(second).max(third));
        let is_far = lowest.y > high
            || highest.y < low
            || lowest.x > place.x + BODY_RADIUS
            || highest.x < place.x - BODY_RADIUS
            || lowest.z > place.z + BODY_RADIUS
            || highest.z < place.z - BODY_RADIUS;
        if is_far || is_level(triangle) {
            continue;
        }
        let slice = clip(&clip(triangle, |point| point.y - low), |point| {
            high - point.y
        });
        let point = plan(*place);
        let nearest = slice
            .iter()
            .zip(slice.iter().cycle().skip(1))
            .map(|(&start, &end)| {
                let (start, along) = (plan(start), plan(end - start));
                let share = (point - start).dot(along) / along.length_squared().max(1e-12);
                start + along * share.clamp(0.0, 1.0)
            })
            .min_by(|first, second| {
                let distance = |other: &DVec2| other.distance_squared(point);
                distance(first).total_cmp(&distance(second))
            });
        if let Some(nearest) = nearest {
            let away = point - nearest;
            let gap = away.length();
            if gap > 1e-9 && gap < BODY_RADIUS {
                let push = away * ((BODY_RADIUS - gap) / gap);
                *place += DVec3::new(push.x, 0.0, push.y);
            }
        }
    }
}

/// The part of a polygon where `inside` is positive.
fn clip(polygon: &[DVec3], inside: impl Fn(DVec3) -> f64) -> Vec<DVec3> {
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    for (&start, &end) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let (at_start, at_end) = (inside(start), inside(end));
        if at_start >= 0.0 {
            kept.push(start);
        }
        if (at_start >= 0.0) != (at_end >= 0.0) {
            kept.push(start.lerp(end, at_start / (at_start - at_end)));
        }
    }
    kept
}

/// Out of the vehicles, by the shortest way: sideways, or past a free end.
fn push_out(place: &mut DVec3, obstacles: &[Obstacle]) {
    for obstacle in obstacles {
        let along = (obstacle.end - obstacle.start).with_y(0.0);
        let length = along.length();
        let direction = along.normalize_or_zero();
        let offset = *place - obstacle.start;
        let distance = offset.dot(direction);
        let reach = |is_free: bool| if is_free { BODY_RADIUS } else { 0.0 };
        let past_start = distance + reach(obstacle.is_start_free);
        let past_end = length + reach(obstacle.is_end_free) - distance;
        if past_start < 0.0 || past_end < 0.0 {
            continue;
        }
        let share = (distance / length).clamp(0.0, 1.0);
        let rail_height = obstacle.start.y + (obstacle.end.y - obstacle.start.y) * share;
        if place.y > rail_height + VEHICLE_HEIGHT || place.y + EYE_HEIGHT < rail_height {
            continue;
        }
        let sideways = DVec3::new(direction.z, 0.0, -direction.x);
        let across = offset.dot(sideways);
        let depth = VEHICLE_HALF_WIDTH + BODY_RADIUS - across.abs();
        if depth <= 0.0 {
            continue;
        }
        *place += if obstacle.is_start_free && past_start < depth {
            -direction * past_start
        } else if obstacle.is_end_free && past_end < depth {
            direction * past_end
        } else {
            sideways * depth.copysign(across)
        };
    }
}

fn obstacles_near(simulation: &Simulation, place: DVec3) -> Vec<Obstacle> {
    let track = &simulation.world.track;
    let progress = simulation.step_progress();
    let mut obstacles = Vec::new();
    for train in simulation.world.trains.values() {
        if simulation.distance_to_train(train, place) > train.length() + PIECE_LENGTH {
            continue;
        }
        for (vehicle_index, vehicle) in train.vehicles.iter().enumerate() {
            let is_last = vehicle_index + 1 == train.vehicles.len();
            let front = vehicle.interpolated_front_distance(progress);
            let length = vehicle.shape.length;
            let count = (length / PIECE_LENGTH).ceil().max(1.0) as usize;
            let point = |index: usize| {
                let distance = front - length * index as f64 / count as f64;
                train.body_path().pose_at(track, distance).position
            };
            obstacles.extend((0..count).map(|index| Obstacle {
                start: point(index),
                end: point(index + 1),
                is_start_free: vehicle_index == 0 && index == 0,
                is_end_free: is_last && index + 1 == count,
            }));
        }
    }
    obstacles
}

fn platform_strips(track: &Track, chords: &TrackChords) -> Vec<PlatformStrip> {
    let mut strips = Vec::new();
    for platform in track.platforms() {
        let Some(segment) = track.segment(platform.segment) else {
            continue;
        };
        let [start, end] = extent_with_ramps(platform, segment);
        let length = end - start;
        let count = (length / PIECE_LENGTH).ceil().max(1.0) as usize;
        let sections: Vec<_> = (0..=count)
            .map(|index| {
                let distance = start + length * index as f64 / count as f64;
                section_at(track, chords, platform, segment, distance)
            })
            .collect();
        strips.extend(sections.windows(2).map(|pair| PlatformStrip {
            start: pair[0].edge,
            end: pair[1].edge,
            outward: pair[0].outward,
            width: pair[0].width,
        }));
    }
    strips
}

fn platform_height(platforms: &[PlatformStrip], place: DVec3) -> Option<f64> {
    platforms.iter().find_map(|strip| {
        let along = DVec3::new(
            strip.end.x - strip.start.x,
            0.0,
            strip.end.z - strip.start.z,
        );
        let offset = place - strip.start;
        let share = offset.dot(along) / along.length_squared();
        let across = offset.dot(strip.outward);
        ((0.0..=1.0).contains(&share) && (0.0..=strip.width).contains(&across))
            .then_some(strip.start.y + (strip.end.y - strip.start.y) * share)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(walker: &mut Walker, movement: DVec3, obstacles: &[Obstacle], solids: &[[DVec3; 3]]) {
        for _ in 0..200 {
            walker.step(movement, 0.05, obstacles, solids, |_| Some(0.0));
        }
    }

    #[test]
    fn a_walker_stays_out_of_vehicles_and_walls() {
        let vehicle = Obstacle {
            start: DVec3::ZERO,
            end: DVec3::new(0.0, 0.0, 20.0),
            is_start_free: true,
            is_end_free: true,
        };
        let mut walker = Walker {
            position: DVec3::new(4.0, 2.0, 10.0),
            ..Walker::default()
        };
        let sideways = DVec3::new(-0.08, 0.0, 0.0);
        walk(&mut walker, sideways, &[vehicle], &[]);
        assert!((walker.position.x - 1.75).abs() < 1e-9);
        assert!(walker.position.y.abs() < 1e-9);

        let vehicle = Obstacle {
            start: DVec3::ZERO,
            end: DVec3::new(0.0, 0.0, 20.0),
            is_start_free: true,
            is_end_free: true,
        };
        walker.position = DVec3::new(0.1, 0.0, -3.0);
        walk(&mut walker, DVec3::new(0.0, 0.0, 0.08), &[vehicle], &[]);
        assert!((walker.position - DVec3::new(0.1, 0.0, -0.25)).length() < 1e-9);

        let wall = |top: f64| {
            [
                DVec3::new(0.0, -1.0, -50.0),
                DVec3::new(0.0, -1.0, 50.0),
                DVec3::new(0.0, top, 0.0),
            ]
        };
        walker.position = DVec3::new(2.0, 0.0, 0.0);
        walk(&mut walker, sideways, &[], &[wall(5.0)]);
        assert!((walker.position.x - BODY_RADIUS).abs() < 1e-9);
        walk(&mut walker, sideways, &[], &[wall(0.3)]);
        assert!(walker.position.x < -10.0);
    }
}
