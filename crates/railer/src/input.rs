use std::collections::HashSet;
use std::hash::Hash;

use glam::Vec2;
use winit::event::{
    DeviceEvent, ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::keyboard::{KeyCode, PhysicalKey};

const PIXELS_PER_WHEEL_STEP: f32 = 40.0;

/// Keys are physical positions, named after the US layout, so AZERTY and QWERTY both work.
#[derive(Default)]
pub struct InputState {
    pressed_keys: HashSet<KeyCode>,
    pressed_mouse_buttons: HashSet<MouseButton>,
    mouse_motion: Vec2,
    wheel_steps: f32,
}

impl InputState {
    /// Releases always count, otherwise a key released over the interface would stay pressed.
    pub fn handle_window_event(&mut self, event: &WindowEvent, is_for_interface: bool) {
        let is_press = match event {
            WindowEvent::KeyboardInput { event, .. } => event.state.is_pressed(),
            WindowEvent::MouseInput { state, .. } => state.is_pressed(),
            WindowEvent::MouseWheel { .. } => true,
            _ => false,
        };
        if is_press && is_for_interface {
            return;
        }
        match event {
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(key),
                        state,
                        ..
                    },
                ..
            } => set_pressed(&mut self.pressed_keys, *key, *state),
            WindowEvent::MouseInput { state, button, .. } => {
                set_pressed(&mut self.pressed_mouse_buttons, *button, *state);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.wheel_steps += match delta {
                    MouseScrollDelta::LineDelta(_, vertical) => *vertical,
                    MouseScrollDelta::PixelDelta(pixels) => pixels.y as f32 / PIXELS_PER_WHEEL_STEP,
                };
            }
            // The releases that happen in another window are never reported.
            WindowEvent::Focused(false) => *self = Self::default(),
            _ => {}
        }
    }

    pub fn handle_device_event(&mut self, event: &DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (x, y) } = event {
            self.mouse_motion += Vec2::new(*x as f32, *y as f32);
        }
    }

    /// Forgets the movements of the mouse and wheel, which only count for one frame.
    pub fn end_frame(&mut self) {
        self.mouse_motion = Vec2::ZERO;
        self.wheel_steps = 0.0;
    }

    pub fn is_key_pressed(&self, key: KeyCode) -> bool {
        self.pressed_keys.contains(&key)
    }

    pub fn is_mouse_button_pressed(&self, button: MouseButton) -> bool {
        self.pressed_mouse_buttons.contains(&button)
    }

    /// Raw motion since the last frame, X to the right and Y down.
    pub fn mouse_motion(&self) -> Vec2 {
        self.mouse_motion
    }

    /// Wheel steps since the last frame, positive away from the user.
    pub fn wheel_steps(&self) -> f32 {
        self.wheel_steps
    }
}

fn set_pressed<T: Eq + Hash>(pressed: &mut HashSet<T>, item: T, state: ElementState) {
    if state.is_pressed() {
        pressed.insert(item);
    } else {
        pressed.remove(&item);
    }
}
