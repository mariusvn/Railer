use std::f32::consts::{PI, TAU};
use std::time::Duration;

use glam::Vec3;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::input::InputState;
use crate::scene::Camera;

const RADIANS_PER_MOUSE_UNIT: f32 = 0.0025;
const SPEED_FACTOR_PER_WHEEL_STEP: f32 = 1.2;
const FAST_FACTOR: f32 = 5.0;
/// Metres per second.
const DEFAULT_SPEED: f32 = 10.0;
const MINIMUM_SPEED: f32 = 0.5;
const MAXIMUM_SPEED: f32 = 500.0;

/// Holds only the speed: the control API also moves the camera, which stays the single source.
pub struct FreeCamera {
    speed: f32,
}

impl Default for FreeCamera {
    fn default() -> Self {
        Self {
            speed: DEFAULT_SPEED,
        }
    }
}

impl FreeCamera {
    pub fn update(&mut self, camera: &mut Camera, input: &InputState, elapsed: Duration) {
        if input.is_mouse_button_pressed(MouseButton::Right) {
            let rotation = input.mouse_motion() * RADIANS_PER_MOUSE_UNIT;
            camera.yaw = (camera.yaw - rotation.x + PI).rem_euclid(TAU) - PI;
            camera.set_pitch(camera.pitch - rotation.y);
        }

        self.speed = (self.speed * SPEED_FACTOR_PER_WHEEL_STEP.powf(input.wheel_steps()))
            .clamp(MINIMUM_SPEED, MAXIMUM_SPEED);

        let axis = |positive_key, negative_key| {
            f32::from(input.is_key_pressed(positive_key))
                - f32::from(input.is_key_pressed(negative_key))
        };
        let along_view = Vec3::new(
            axis(KeyCode::KeyD, KeyCode::KeyA),
            0.0,
            axis(KeyCode::KeyS, KeyCode::KeyW),
        );
        let direction =
            camera.orientation() * along_view + Vec3::Y * axis(KeyCode::KeyE, KeyCode::KeyQ);
        let is_fast =
            input.is_key_pressed(KeyCode::ShiftLeft) || input.is_key_pressed(KeyCode::ShiftRight);
        let speed = if is_fast {
            self.speed * FAST_FACTOR
        } else {
            self.speed
        };
        let movement = direction.normalize_or_zero() * speed * elapsed.as_secs_f32();
        camera.position += movement.as_dvec3();
    }
}
