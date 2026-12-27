//! Keyboard, mouse and gamepad, and the actions they hold or trigger.

use std::collections::HashSet;
use std::time::Duration;

use gilrs::{Axis, Button, GamepadId, Gilrs, MappingSource};
use glam::Vec2;
use winit::event::{DeviceEvent, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use crate::actions::{ACTIONS, Action, GamepadInput};
use crate::settings::UserSettings;

const PIXELS_PER_WHEEL_STEP: f32 = 40.0;
const RADIANS_PER_MOUSE_UNIT: f32 = 0.0025;
/// With the right stick pushed all the way.
const LOOK_RADIANS_PER_SECOND: f32 = 1.8;
/// Share of the travel of a trigger or a stick that counts as pressed.
const PRESSED_SHARE: f32 = 0.5;
/// Below this share, a trigger or a stick is at rest.
const RESTING_SHARE: f32 = 0.08;

const GAMEPAD_INPUTS: [GamepadInput; 16] = [
    GamepadInput::LeftTrigger,
    GamepadInput::RightTrigger,
    GamepadInput::LeftStickUp,
    GamepadInput::LeftStickDown,
    GamepadInput::PadUp,
    GamepadInput::PadDown,
    GamepadInput::PadLeft,
    GamepadInput::PadRight,
    GamepadInput::South,
    GamepadInput::East,
    GamepadInput::West,
    GamepadInput::North,
    GamepadInput::LeftShoulder,
    GamepadInput::RightShoulder,
    GamepadInput::View,
    GamepadInput::Menu,
];

/// Keys are physical positions, named after the US layout, so AZERTY and QWERTY both work.
pub struct InputState {
    pressed_keys: HashSet<KeyCode>,
    /// Pressed since the last frame, without the repetitions of a held key.
    new_keys: HashSet<KeyCode>,
    pressed_mouse_buttons: HashSet<MouseButton>,
    /// Pixels from the top left corner of the window. Missing outside it and over the interface.
    pointer_position: Option<Vec2>,
    is_left_button_new: bool,
    mouse_motion: Vec2,
    wheel_steps: f32,
    /// Missing when the system cannot read gamepads.
    gamepads: Option<Gilrs>,
    /// The last one touched.
    active_gamepad: Option<GamepadId>,
    pressed_gamepad_inputs: HashSet<GamepadInput>,
    new_gamepad_inputs: HashSet<GamepadInput>,
    stick_rotation: Vec2,
    /// Through the control API.
    held_by_script: HashSet<Action>,
}

impl InputState {
    /// Has to come after the window: both initialise COM on Windows, and the window needs its own
    /// way of doing it.
    pub fn new() -> Self {
        let gamepads = Gilrs::new()
            .inspect_err(|error| log::warn!("gamepads disabled: {error}"))
            .ok();
        Self {
            pressed_keys: HashSet::new(),
            new_keys: HashSet::new(),
            pressed_mouse_buttons: HashSet::new(),
            pointer_position: None,
            is_left_button_new: false,
            mouse_motion: Vec2::ZERO,
            wheel_steps: 0.0,
            gamepads,
            active_gamepad: None,
            pressed_gamepad_inputs: HashSet::new(),
            new_gamepad_inputs: HashSet::new(),
            stick_rotation: Vec2::ZERO,
            held_by_script: HashSet::new(),
        }
    }

    /// Releases always count, otherwise a key released over the interface would stay pressed.
    pub fn handle_window_event(&mut self, event: &WindowEvent, is_for_interface: bool) {
        match event {
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(key),
                        state,
                        ..
                    },
                ..
            } => {
                if !state.is_pressed() {
                    self.pressed_keys.remove(key);
                } else if !is_for_interface && self.pressed_keys.insert(*key) {
                    self.new_keys.insert(*key);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if !state.is_pressed() {
                    self.pressed_mouse_buttons.remove(button);
                } else if !is_for_interface {
                    self.pressed_mouse_buttons.insert(*button);
                    self.is_left_button_new |= *button == MouseButton::Left;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer_position =
                    (!is_for_interface).then(|| Vec2::new(position.x as f32, position.y as f32));
            }
            WindowEvent::CursorLeft { .. } => self.pointer_position = None,
            WindowEvent::MouseWheel { delta, .. } if !is_for_interface => {
                self.wheel_steps += match delta {
                    MouseScrollDelta::LineDelta(_, vertical) => *vertical,
                    MouseScrollDelta::PixelDelta(pixels) => pixels.y as f32 / PIXELS_PER_WHEEL_STEP,
                };
            }
            // The releases that happen in another window are never reported.
            WindowEvent::Focused(false) => {
                self.pressed_keys.clear();
                self.new_keys.clear();
                self.pressed_mouse_buttons.clear();
            }
            _ => {}
        }
    }

    pub fn handle_device_event(&mut self, event: &DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (x, y) } = event {
            self.mouse_motion += Vec2::new(*x as f32, *y as f32);
        }
    }

    pub fn read_gamepads(&mut self, elapsed: Duration) {
        let Some(gamepads) = &mut self.gamepads else {
            return;
        };
        while let Some(event) = gamepads.next_event() {
            // Other devices, such as throttles and joysticks, also get here, with a guessed layout:
            // an axis at rest would then read as a stick pushed all the way.
            if gamepads.gamepad(event.id).mapping_source() == MappingSource::SdlMappings {
                self.active_gamepad = Some(event.id);
            }
        }
        let pressed_inputs: HashSet<GamepadInput> = GAMEPAD_INPUTS
            .into_iter()
            .filter(|input| self.gamepad_amount(*input) >= PRESSED_SHARE)
            .collect();
        self.new_gamepad_inputs = &pressed_inputs - &self.pressed_gamepad_inputs;
        self.pressed_gamepad_inputs = pressed_inputs;

        let stick = Vec2::new(self.axis(Axis::RightStickX), -self.axis(Axis::RightStickY));
        self.stick_rotation = stick * LOOK_RADIANS_PER_SECOND * elapsed.as_secs_f32();
    }

    /// Forgets the presses and movements, which only count for one frame.
    pub fn end_frame(&mut self) {
        self.new_keys.clear();
        self.is_left_button_new = false;
        self.mouse_motion = Vec2::ZERO;
        self.wheel_steps = 0.0;
    }

    pub fn is_key_pressed(&self, key: KeyCode) -> bool {
        self.pressed_keys.contains(&key)
    }

    pub fn is_key_just_pressed(&self, key: KeyCode) -> bool {
        self.new_keys.contains(&key)
    }

    pub fn pointer_position(&self) -> Option<Vec2> {
        self.pointer_position
    }

    pub fn is_left_button_pressed(&self) -> bool {
        self.pressed_mouse_buttons.contains(&MouseButton::Left)
    }

    /// Since the last frame.
    pub fn is_left_button_just_pressed(&self) -> bool {
        self.is_left_button_new
    }

    /// The mouse turns the camera, and points at nothing.
    pub fn is_looking_around(&self) -> bool {
        self.pressed_mouse_buttons.contains(&MouseButton::Right)
    }

    /// Rotation asked of the camera since the last frame, in radians: X to the right, Y down. With
    /// the mouse, only while its right button is held.
    pub fn look_motion(&self) -> Vec2 {
        if self.is_looking_around() {
            self.stick_rotation + self.mouse_motion * RADIANS_PER_MOUSE_UNIT
        } else {
            self.stick_rotation
        }
    }

    /// Wheel steps since the last frame, positive away from the user.
    pub fn wheel_steps(&self) -> f32 {
        self.wheel_steps
    }

    /// The actions that work once per press, pressed since the last frame.
    pub fn triggered_actions(&self, settings: &UserSettings) -> Vec<Action> {
        ACTIONS
            .iter()
            .map(|description| description.action)
            .filter(|action| !action.is_held())
            .filter(|action| {
                settings
                    .key(*action)
                    .is_some_and(|key| self.new_keys.contains(&key))
                    || settings
                        .gamepad_input(*action)
                        .is_some_and(|input| self.new_gamepad_inputs.contains(&input))
            })
            .collect()
    }

    /// How much an action is held, from 0 to 1. Keys give 0 or 1, triggers and sticks the rest.
    pub fn held_amount(&self, action: Action, settings: &UserSettings) -> f32 {
        let is_key_held = settings
            .key(action)
            .is_some_and(|key| self.pressed_keys.contains(&key));
        if is_key_held || self.held_by_script.contains(&action) {
            return 1.0;
        }
        let amount = settings
            .gamepad_input(action)
            .map_or(0.0, |input| self.gamepad_amount(input));
        if amount < RESTING_SHARE { 0.0 } else { amount }
    }

    pub fn hold_by_script(&mut self, action: Action, is_held: bool) {
        if is_held {
            self.held_by_script.insert(action);
        } else {
            self.held_by_script.remove(&action);
        }
    }

    pub fn release_scripts(&mut self) {
        self.held_by_script.clear();
    }

    fn gamepad(&self) -> Option<gilrs::Gamepad<'_>> {
        self.gamepads
            .as_ref()?
            .connected_gamepad(self.active_gamepad?)
    }

    fn axis(&self, axis: Axis) -> f32 {
        self.gamepad().map_or(0.0, |gamepad| gamepad.value(axis))
    }

    fn gamepad_amount(&self, input: GamepadInput) -> f32 {
        let Some(gamepad) = self.gamepad() else {
            return 0.0;
        };
        let trigger = |button| {
            gamepad
                .button_data(button)
                .map_or(0.0, |button_data| button_data.value())
        };
        let button = |button| f32::from(gamepad.is_pressed(button));
        match input {
            GamepadInput::LeftTrigger => trigger(Button::LeftTrigger2),
            GamepadInput::RightTrigger => trigger(Button::RightTrigger2),
            GamepadInput::LeftStickUp => gamepad.value(Axis::LeftStickY).max(0.0),
            GamepadInput::LeftStickDown => (-gamepad.value(Axis::LeftStickY)).max(0.0),
            GamepadInput::PadUp => button(Button::DPadUp),
            GamepadInput::PadDown => button(Button::DPadDown),
            GamepadInput::PadLeft => button(Button::DPadLeft),
            GamepadInput::PadRight => button(Button::DPadRight),
            GamepadInput::South => button(Button::South),
            GamepadInput::East => button(Button::East),
            GamepadInput::West => button(Button::West),
            GamepadInput::North => button(Button::North),
            GamepadInput::LeftShoulder => button(Button::LeftTrigger),
            GamepadInput::RightShoulder => button(Button::RightTrigger),
            GamepadInput::View => button(Button::Select),
            GamepadInput::Menu => button(Button::Start),
        }
    }
}
