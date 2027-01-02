//! The views of a trip. They follow the interpolated position of the train, like the image.

use std::time::Duration;

use anyhow::ensure;
use glam::{DQuat, DVec3, EulerRot, Vec2};
use railer_sim::format::vehicle::VehicleEnd;
use railer_sim::track::{Path, Track, TrackPose};
use railer_sim::train::Train;
use serde::{Deserialize, Serialize};
use winit::keyboard::KeyCode;

use crate::free_camera::FreeCamera;
use crate::input::InputState;
use crate::platform_furniture::PlatformFurniture;
use crate::simulation::{PlacedVehicle, Simulation};
use crate::streaming::Streaming;
use crate::walking::Walker;
use railer_renderer::MeteringArea;
use railer_renderer::scene::{Camera, ModelInstance};
use railer_scenery::terrain::Terrain;

// For a vehicle without a cab model: just behind the windscreen and in the middle. Its leading body is
// hidden.
const EYE_BEHIND_FRONT: f64 = 2.2;
/// High floor of the Z 27500, 1.26 m, and the eyes of a seated driver.
const EYE_HEIGHT: f64 = 2.5;
/// How far the driver can turn the head.
const LARGEST_CAB_YAW: f32 = 140_f32.to_radians();
const LARGEST_CAB_PITCH: f32 = 60_f32.to_radians();
/// Metres, from the neck to the eyes, straight ahead: turning the head moves the eyes a little.
const NECK_TO_EYES: DVec3 = DVec3::new(0.0, 0.1, 0.12);

/// The windscreen, as a share of the image, when the driver looks ahead.
const WINDSCREEN_HALF_SIZE: Vec2 = Vec2::new(0.2, 0.15);
const DESK_WEIGHT: f32 = 0.03;
// shortcut: the metering area is a little off to one side in a window of other proportions, when the
// head is turned.
const USUAL_ASPECT_RATIO: f32 = 16.0 / 9.0;

const USUAL_FIELD_OF_VIEW: f32 = 60_f32.to_radians();
/// Enough to read the smallest label of a desk.
const LARGEST_CAB_ZOOM: f32 = 5.0;
const ZOOM_FACTOR_PER_WHEEL_STEP: f32 = 1.2;
/// Seconds to cover about two thirds of a change of zoom.
const ZOOM_INERTIA: f32 = 0.07;

const BODY_CENTRE_HEIGHT: f64 = 2.0;
const DEFAULT_ORBIT_DISTANCE: f32 = 35.0;
const ORBIT_DISTANCES: std::ops::RangeInclusive<f32> = 6.0..=400.0;
const DISTANCE_FACTOR_PER_WHEEL_STEP: f32 = 1.15;
/// The lowest one keeps the camera above the ballast.
const ORBIT_PITCHES: std::ops::RangeInclusive<f32> = -0.02..=1.5;

/// Metres.
const CLEARANCE_ABOVE_GROUND: f64 = 1.0;

const TRACKSIDE_HEIGHT: f64 = 2.3;
/// Beside the track, tried in this order on both sides. The masts stand at 3.1 m.
const TRACKSIDE_OFFSETS: [f64; 5] = [5.0, 7.0, 10.0, 15.0, 25.0];
/// From the middle of any track to the camera.
const TRACKSIDE_CLEARANCE: f64 = 4.0;
/// Between two placements, the train comes for this long, but never from closer than this.
const TRACKSIDE_SECONDS_AHEAD: f64 = 7.0;
const TRACKSIDE_SHORTEST_LEAD: f64 = 70.0;
/// The camera watches the rear of the train go away up to there.
const TRACKSIDE_DISTANCE_BEHIND: f64 = 60.0;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    #[default]
    Cab,
    External,
    Trackside,
    Free,
    OnFoot,
}

#[derive(Default)]
pub struct Cameras {
    view: View,
    cab: CabCamera,
    external: ExternalCamera,
    trackside: Option<TracksideCamera>,
    free: FreeCamera,
    walker: Walker,
    is_cut_pending: bool,
    /// Metres to what the view is about. Missing in the cab and for the free camera.
    watched_distance: Option<f64>,
}

struct CabCamera {
    /// Turned from the axis of the car, in radians.
    yaw: f32,
    pitch: f32,
    /// How many times larger things look. The second one is late on the first.
    asked_zoom: f32,
    shown_zoom: f32,
}

impl Default for CabCamera {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            asked_zoom: 1.0,
            shown_zoom: 1.0,
        }
    }
}

struct ExternalCamera {
    /// Around the car, in radians. Zero looks at it from behind.
    yaw: f32,
    pitch: f32,
    distance: f32,
    /// Counted in bodies from the front of the train.
    car_index: usize,
}

struct TracksideCamera {
    position: DVec3,
    /// Along the path of the train.
    path_distance: f64,
}

/// What the cameras look at.
pub struct CameraTargets<'a> {
    pub simulation: &'a Simulation,
    pub placed_vehicles: &'a [PlacedVehicle],
    /// Of the driver, in the axes of the body of the active cab, looking ahead. Missing without a cab
    /// model.
    pub eye_point: Option<DVec3>,
    /// The wheel turns a lever of the cab: it does not zoom.
    pub is_wheel_on_lever: bool,
    /// Points of every track of the route, a few metres apart.
    pub track_points: &'a [DVec3],
    pub terrain: Option<&'a Terrain>,
    /// What stops the player on foot. Missing during a test drive of the editor.
    pub streaming: Option<&'a Streaming>,
    pub objects: &'a [ModelInstance],
    pub furniture: Option<&'a PlatformFurniture>,
}

impl CameraTargets<'_> {
    /// Unless the train itself is under the ground, in a tunnel.
    fn keep_above_ground(&self, position: &mut DVec3, train_position: DVec3) {
        let ground_height = |place: DVec3| {
            self.terrain
                .and_then(|terrain| terrain.ground_height(place.x, -place.z))
        };
        if ground_height(train_position).is_some_and(|height| height > train_position.y) {
            return;
        }
        if let Some(height) = ground_height(*position) {
            position.y = position.y.max(height + CLEARANCE_ABOVE_GROUND);
        }
    }
}

impl Default for ExternalCamera {
    fn default() -> Self {
        Self {
            yaw: 2.6,
            pitch: 0.2,
            distance: DEFAULT_ORBIT_DISTANCE,
            car_index: 0,
        }
    }
}

impl Cameras {
    pub fn view(&self) -> View {
        self.view
    }

    pub fn select(&mut self, view: View) {
        if self.view != view {
            self.is_cut_pending = true;
        }
        self.view = view;
        self.trackside = None;
    }

    /// The player gets down, and sees through the eyes of the walker.
    pub fn walk(&mut self, walker: Walker) {
        self.walker = walker;
        self.select(View::OnFoot);
    }

    pub fn walker_mut(&mut self) -> &mut Walker {
        &mut self.walker
    }

    pub fn walker(&self) -> &Walker {
        &self.walker
    }

    /// The train or the camera jumped somewhere else.
    pub fn cut(&mut self) {
        self.trackside = None;
        self.is_cut_pending = true;
    }

    /// The image comes from elsewhere, such as photo mode, but no camera moved.
    pub fn restart_image(&mut self) {
        self.is_cut_pending = true;
    }

    /// In degrees: to the left, then up. Zero is the axis of the car.
    pub fn head_degrees(&self) -> [f32; 2] {
        [self.cab.yaw, self.cab.pitch].map(f32::to_degrees)
    }

    /// The same angles. Those left out do not change.
    pub fn turn_head(&mut self, yaw: Option<f32>, pitch: Option<f32>) -> anyhow::Result<()> {
        let (largest_yaw, largest_pitch) = (
            LARGEST_CAB_YAW.to_degrees().round(),
            LARGEST_CAB_PITCH.to_degrees().round(),
        );
        for (name, angle, largest) in [
            ("yaw_degrees", yaw, largest_yaw),
            ("pitch_degrees", pitch, largest_pitch),
        ] {
            ensure!(
                angle.is_none_or(|angle| angle.abs() <= largest),
                "{name}: expected a number from -{largest} to {largest}"
            );
        }
        self.cab.yaw = yaw.map_or(self.cab.yaw, f32::to_radians);
        self.cab.pitch = pitch.map_or(self.cab.pitch, f32::to_radians);
        self.is_cut_pending = true;
        Ok(())
    }

    /// Of the cab view, from 1, at once.
    pub fn zoom_cab(&mut self, zoom: f32) -> anyhow::Result<()> {
        ensure!(
            (1.0..=LARGEST_CAB_ZOOM).contains(&zoom),
            "zoom: expected a number from 1 to {LARGEST_CAB_ZOOM}"
        );
        self.cab.asked_zoom = zoom;
        self.cab.shown_zoom = zoom;
        Ok(())
    }

    pub fn watched_distance(&self) -> Option<f64> {
        self.watched_distance
    }

    pub fn car_index(&self) -> usize {
        self.external.car_index
    }

    pub fn choose_car(&mut self, car_index: usize) {
        if self.external.car_index != car_index {
            self.external.car_index = car_index;
            self.is_cut_pending = true;
        }
    }

    /// Returns true when the image does not follow the previous one.
    pub fn update(
        &mut self,
        camera: &mut Camera,
        input: &InputState,
        targets: &CameraTargets,
        elapsed: Duration,
    ) -> bool {
        self.watched_distance = None;
        camera.vertical_field_of_view = USUAL_FIELD_OF_VIEW;
        match self.view {
            View::Cab => self.update_cab(camera, input, targets, elapsed),
            View::External => self.update_external(camera, input, targets),
            View::Trackside => self.update_trackside(camera, targets),
            View::Free => self.free.update(camera, input, elapsed),
            View::OnFoot => self.walker.update(camera, input, targets, elapsed),
        }
        std::mem::take(&mut self.is_cut_pending)
    }

    fn update_cab(
        &mut self,
        camera: &mut Camera,
        input: &InputState,
        targets: &CameraTargets,
        elapsed: Duration,
    ) {
        if !targets.is_wheel_on_lever {
            self.cab.asked_zoom = (self.cab.asked_zoom
                * ZOOM_FACTOR_PER_WHEEL_STEP.powf(input.wheel_steps()))
            .clamp(1.0, LARGEST_CAB_ZOOM);
        }
        let share = -(-elapsed.as_secs_f32() / ZOOM_INERTIA).exp_m1();
        self.cab.shown_zoom += (self.cab.asked_zoom - self.cab.shown_zoom) * share;
        camera.vertical_field_of_view =
            2.0 * ((USUAL_FIELD_OF_VIEW / 2.0).tan() / self.cab.shown_zoom).atan();

        // What is seen moves as fast under the pointer, however close it looks.
        let motion = input.look_motion() / self.cab.shown_zoom;
        self.cab.yaw = (self.cab.yaw - motion.x).clamp(-LARGEST_CAB_YAW, LARGEST_CAB_YAW);
        self.cab.pitch = (self.cab.pitch - motion.y).clamp(-LARGEST_CAB_PITCH, LARGEST_CAB_PITCH);

        let Some(train) = targets.simulation.player_train() else {
            return;
        };
        let Some(body) = targets.simulation.active_cab_body(targets.placed_vehicles) else {
            return;
        };
        // Track axes: X left, Y up, Z forward.
        let eye = match targets.eye_point {
            Some(eye_point) => {
                let yaw = f64::from(self.cab.yaw);
                let pitch = f64::from(self.cab.pitch);
                let head_turn = DQuat::from_euler(EulerRot::YXZ, yaw, -pitch, 0.0);
                eye_point + head_turn * NECK_TO_EYES - NECK_TO_EYES
            }
            None => DVec3::new(
                0.0,
                EYE_HEIGHT,
                cab_end_to_body_centre(train) - EYE_BEHIND_FRONT,
            ),
        };
        camera.position = body.position + body.orientation * eye;
        look_along(camera, body.forward(), self.cab.yaw, self.cab.pitch);
    }

    fn update_external(
        &mut self,
        camera: &mut Camera,
        input: &InputState,
        targets: &CameraTargets,
    ) {
        let cars: Vec<TrackPose> = targets
            .placed_vehicles
            .iter()
            .filter(|placed| Some(placed.train) == targets.simulation.player_train_id())
            .flat_map(|placed| placed.placement.bodies.iter().copied())
            .collect();
        let Some(last_car) = cars.len().checked_sub(1) else {
            return;
        };
        let car_index = self.external.car_index.min(last_car);
        if input.is_key_just_pressed(KeyCode::ArrowRight) {
            self.choose_car((car_index + 1).min(last_car));
        } else if input.is_key_just_pressed(KeyCode::ArrowLeft) {
            self.choose_car(car_index.saturating_sub(1));
        } else {
            self.external.car_index = car_index;
        }

        let orbit = &mut self.external;
        let motion = input.look_motion();
        orbit.yaw -= motion.x;
        orbit.pitch = (orbit.pitch + motion.y).clamp(*ORBIT_PITCHES.start(), *ORBIT_PITCHES.end());
        orbit.distance = (orbit.distance
            * DISTANCE_FACTOR_PER_WHEEL_STEP.powf(-input.wheel_steps()))
        .clamp(*ORBIT_DISTANCES.start(), *ORBIT_DISTANCES.end());

        let car = cars[orbit.car_index];
        let centre = car.position + DVec3::Y * BODY_CENTRE_HEIGHT;
        let heading = heading_of(car.forward()) + f64::from(orbit.yaw);
        // Zero looks towards -Z, so the camera stands on the +Z side of the car.
        let direction =
            DQuat::from_euler(EulerRot::YXZ, heading, -f64::from(orbit.pitch), 0.0) * DVec3::Z;
        camera.position = centre + direction * f64::from(orbit.distance);
        targets.keep_above_ground(&mut camera.position, centre);
        camera.look_at(centre);
        self.watched_distance = Some(camera.position.distance(centre));
    }

    fn update_trackside(&mut self, camera: &mut Camera, targets: &CameraTargets) {
        let Some(train) = targets.simulation.player_train() else {
            return;
        };
        let Some(leading) = targets.placed_vehicles.iter().find(|placed| {
            Some(placed.train) == targets.simulation.player_train_id()
                && placed.vehicle_index == train.leading_vehicle_index()
        }) else {
            return;
        };
        let track = &targets.simulation.world.track;
        let path = train.travel_path();
        let front = match train.leading_end() {
            VehicleEnd::Front => leading.front_distance,
            VehicleEnd::Rear => {
                path.length() - (leading.front_distance - train.leading_vehicle().shape.length)
            }
        };
        let rear = front - train.length();
        let lead = (train.speed().abs() * TRACKSIDE_SECONDS_AHEAD).max(TRACKSIDE_SHORTEST_LEAD);

        let has_passed = |trackside: &TracksideCamera| {
            rear > trackside.path_distance + TRACKSIDE_DISTANCE_BEHIND
                || front < trackside.path_distance - 3.0 * lead
        };
        let trackside = match self.trackside.take().filter(|camera| !has_passed(camera)) {
            Some(trackside) => trackside,
            None => {
                self.is_cut_pending = true;
                place_trackside(track, path, front, lead, targets.track_points)
            }
        };
        camera.position = trackside.position;
        let nearest_point = trackside.path_distance.clamp(rear, front);
        let watched = path.pose_at(track, nearest_point).position + DVec3::Y * BODY_CENTRE_HEIGHT;
        camera.look_at(watched);
        self.watched_distance = Some(camera.position.distance(watched));
        self.trackside = Some(trackside);
    }
}

/// Along the vehicle, from the end of the active cab to the middle of its body.
fn cab_end_to_body_centre(train: &Train) -> f64 {
    let shape = &train.leading_vehicle().shape;
    // The rear cab stands as far from its end as the front one: see `Simulation::active_cab_body`.
    let Some(body) = shape.bodies.first() else {
        return 0.0;
    };
    (shape.bogies[body.front_bogie].pivot_distance + shape.bogies[body.rear_bogie].pivot_distance)
        / 2.0
}

/// Beside the path, away from every track. Closer to the train when there is no better place.
fn place_trackside(
    track: &Track,
    path: &Path,
    front: f64,
    lead: f64,
    track_points: &[DVec3],
) -> TracksideCamera {
    let clearance = |position: DVec3| {
        track_points
            .iter()
            .map(|point| (point.x - position.x).hypot(point.z - position.z))
            .fold(f64::INFINITY, f64::min)
    };
    let path_distance = (front + lead).min(path.length());
    let pose = path.pose_at(track, path_distance);
    let left = pose.orientation * DVec3::X;
    let level_left = DVec3::new(left.x, 0.0, left.z).normalize();
    let candidates = TRACKSIDE_OFFSETS
        .into_iter()
        .flat_map(|offset| [-offset, offset])
        .map(|offset| pose.position + level_left * offset + DVec3::Y * TRACKSIDE_HEIGHT);
    let position = candidates
        .clone()
        .find(|&position| clearance(position) >= TRACKSIDE_CLEARANCE)
        .or_else(|| candidates.max_by(|a, b| clearance(*a).total_cmp(&clearance(*b))))
        .unwrap_or(pose.position + DVec3::Y * TRACKSIDE_HEIGHT);
    TracksideCamera {
        position,
        path_distance,
    }
}

/// Angle of `Camera::yaw` for a direction.
pub(crate) fn heading_of(direction: DVec3) -> f64 {
    (-direction.x).atan2(-direction.z)
}

fn look_along(camera: &mut Camera, forward: DVec3, yaw: f32, pitch: f32) {
    camera.yaw = heading_of(forward) as f32 + yaw;
    camera.set_pitch(forward.y.clamp(-1.0, 1.0).asin() as f32 + pitch);
}

/// In the cab, the eyes get used to the line ahead, and not to the dark desk around it.
pub fn windscreen_area(camera: &Camera, forward: DVec3) -> MeteringArea {
    camera
        .project(forward.as_vec3(), USUAL_ASPECT_RATIO)
        .filter(|center| center.cmpge(Vec2::ZERO).all() && center.cmple(Vec2::ONE).all())
        .map_or_else(MeteringArea::default, |center| MeteringArea {
            center,
            half_size: WINDSCREEN_HALF_SIZE,
            outside_weight: DESK_WEIGHT,
        })
}

/// The external view looks at one of them.
pub fn car_count(train: &Train) -> usize {
    train
        .vehicles
        .iter()
        .map(|vehicle| vehicle.shape.bodies.len())
        .sum()
}
