//! The player on foot, beside the trains: gravity, the ground, the platforms and the vehicles.

use std::f32::consts::{PI, TAU};
use std::time::Duration;

use glam::{DVec3, Quat, Vec3};
use railer_renderer::scene::Camera;
use railer_scenery::platform_mesh::{TrackChords, section_at};
use railer_scenery::terrain::Terrain;
use railer_sim::track::Track;
use winit::keyboard::KeyCode;

use crate::cameras::{CameraTargets, heading_of};
use crate::input::InputState;
use crate::simulation::Simulation;

const WALK_SPEED: f32 = 1.6;
const RUN_SPEED: f32 = 5.0;
const EYE_HEIGHT: f64 = 1.7;
const LARGEST_PITCH: f32 = 1.45;
const GRAVITY: f64 = 9.81;
/// Metres per second, while stepping up.
const CLIMB_SPEED: f64 = 3.0;
/// Enough for the highest platform from the ballast. Anything higher is a wall.
const HIGHEST_STEP: f64 = 1.5;
/// Metres from the track axis to where the player gets down from a cab.
const BESIDE_TRACK: f64 = 2.2;
/// From a point of the track, within which the ground is the ballast.
const BALLAST_REACH: f64 = 4.0;
/// Of the ballast, from the top of the rails.
const BALLAST_DEPTH: f64 = 0.2;
const VEHICLE_HALF_WIDTH: f64 = 1.5;
const VEHICLE_HEIGHT: f64 = 4.3;
const BODY_RADIUS: f64 = 0.25;
/// Of the straight pieces that follow a vehicle or a platform.
const PIECE_LENGTH: f64 = 5.0;

#[derive(Default)]
pub struct Walker {
    /// Of the feet.
    pub position: DVec3,
    pub yaw: f32,
    pub pitch: f32,
    vertical_speed: f64,
    platforms: Vec<PlatformStrip>,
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
}

impl Walker {
    /// Down from a cab, `rail` being on the track axis beside it: on the side of the platform if
    /// there is one, else away from the other tracks, else on the left.
    pub fn beside(
        track: &Track,
        rail: DVec3,
        left: DVec3,
        track_points: &[DVec3],
        terrain: Option<&Terrain>,
    ) -> Self {
        let platforms = platform_strips(track);
        let left = DVec3::new(left.x, 0.0, left.z).normalize_or(DVec3::X);
        let [on_left, on_right] = [left, -left].map(|side| rail + side * BESIDE_TRACK);
        let clearance = |place: DVec3| {
            track_points
                .iter()
                .map(|point| (point.x - place.x).hypot(point.z - place.z))
                .fold(BESIDE_TRACK, f64::min)
        };
        let is_on_platform = |place| platform_height(&platforms, place).is_some();
        let is_right = !is_on_platform(on_left)
            && (is_on_platform(on_right) || clearance(on_right) > clearance(on_left) + 0.1);
        let mut position = if is_right { on_right } else { on_left };
        position.y = rail.y - BALLAST_DEPTH;
        if let Some(height) = ground_height(&platforms, track_points, terrain, position) {
            position.y = height;
        }
        Self {
            position,
            // Along the train, towards what it pulls.
            yaw: heading_of(DVec3::Y.cross(left)) as f32,
            platforms,
            ..Self::default()
        }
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
        let direction = Vec3::new(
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
        let is_running =
            input.is_key_pressed(KeyCode::ShiftLeft) || input.is_key_pressed(KeyCode::ShiftRight);
        let speed = if is_running { RUN_SPEED } else { WALK_SPEED };
        let movement = Quat::from_rotation_y(self.yaw)
            * direction.normalize_or_zero()
            * speed
            * elapsed.as_secs_f32();

        let obstacles = obstacles_near(targets.simulation, self.position);
        let platforms = std::mem::take(&mut self.platforms);
        self.step(movement.as_dvec3(), elapsed, &obstacles, |place| {
            ground_height(&platforms, targets.track_points, targets.terrain, place)
        });
        self.platforms = platforms;

        camera.position = self.position + DVec3::Y * EYE_HEIGHT;
        camera.yaw = self.yaw;
        camera.set_pitch(self.pitch);
    }

    fn step(
        &mut self,
        movement: DVec3,
        elapsed: Duration,
        obstacles: &[Obstacle],
        ground: impl Fn(DVec3) -> Option<f64>,
    ) {
        let seconds = elapsed.as_secs_f64();
        let mut place = self.position + movement;
        push_out(&mut place, obstacles);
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
        if height >= self.position.y {
            self.position.y = height.min(self.position.y + CLIMB_SPEED * seconds);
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

/// Sideways, out of the vehicles.
fn push_out(place: &mut DVec3, obstacles: &[Obstacle]) {
    for obstacle in obstacles {
        let along = DVec3::new(
            obstacle.end.x - obstacle.start.x,
            0.0,
            obstacle.end.z - obstacle.start.z,
        );
        let offset = *place - obstacle.start;
        let share = offset.dot(along) / along.length_squared();
        if !(0.0..=1.0).contains(&share) {
            continue;
        }
        let rail_height = obstacle.start.y + (obstacle.end.y - obstacle.start.y) * share;
        if place.y > rail_height + VEHICLE_HEIGHT || place.y + EYE_HEIGHT < rail_height {
            continue;
        }
        let sideways = DVec3::new(along.z, 0.0, -along.x).normalize_or_zero();
        let across = offset.dot(sideways);
        let clearance = VEHICLE_HALF_WIDTH + BODY_RADIUS;
        if across.abs() < clearance {
            *place += sideways * (clearance.copysign(across) - across);
        }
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
        for vehicle in &train.vehicles {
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
            }));
        }
    }
    obstacles
}

fn platform_strips(track: &Track) -> Vec<PlatformStrip> {
    let chords = TrackChords::new(track);
    let mut strips = Vec::new();
    for platform in track.platforms() {
        let Some(segment) = track.segment(platform.segment) else {
            continue;
        };
        let length = platform.end_distance - platform.start_distance;
        let count = (length / PIECE_LENGTH).ceil().max(1.0) as usize;
        let sections: Vec<_> = (0..=count)
            .map(|index| {
                let distance = platform.start_distance + length * index as f64 / count as f64;
                section_at(track, &chords, platform, segment, distance)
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

/// Beside a track, the ballast counts and not the terrain, which is the hill above in a tunnel and
/// the valley under a bridge.
fn ground_height(
    platforms: &[PlatformStrip],
    track_points: &[DVec3],
    terrain: Option<&Terrain>,
    place: DVec3,
) -> Option<f64> {
    let distance = |point: &DVec3| (point.x - place.x).hypot(point.z - place.z);
    let ballast = track_points
        .iter()
        .filter(|point| point.y <= place.y + HIGHEST_STEP && distance(point) < BALLAST_REACH)
        .min_by(|first, second| distance(first).total_cmp(&distance(second)))
        .map(|point| point.y - BALLAST_DEPTH);
    let below = ballast.or_else(|| terrain?.ground_height(place.x, -place.z));
    let platform =
        platform_height(platforms, place).filter(|&height| height <= place.y + HIGHEST_STEP);
    platform.into_iter().chain(below).reduce(f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walker_stays_out_of_vehicles_and_on_the_ground() {
        let vehicle = Obstacle {
            start: DVec3::ZERO,
            end: DVec3::new(0.0, 0.0, 20.0),
        };
        let mut walker = Walker {
            position: DVec3::new(4.0, 2.0, 10.0),
            ..Walker::default()
        };
        let obstacles = [vehicle];
        for _ in 0..200 {
            let movement = DVec3::new(-0.08, 0.0, 0.0);
            walker.step(movement, Duration::from_millis(50), &obstacles, |_| {
                Some(0.0)
            });
        }
        assert!((walker.position.x - 1.75).abs() < 1e-9);
        assert!(walker.position.y.abs() < 1e-9);
    }
}
