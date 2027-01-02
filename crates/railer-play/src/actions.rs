//! Everything the player can do with a key or a gamepad. The mockup of the controls page of the
//! options, docs/ui-mockups/options.html, lists them in the same order.

use serde::{Deserialize, Serialize};
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    IncreaseTraction,
    IncreaseElectricBrake,
    ApplyAirBrake,
    ReleaseAirBrake,
    EmergencyBrake,
    DirectionForward,
    DirectionReverse,
    ChangeCab,
    NextTrip,
    Shunting,
    Couple,
    Interact,
    TrafficMap,
    Pantograph,
    LineBreaker,
    Sanding,
    DirectBrakeApply,
    DirectBrakeRelease,
    SetSpeedUp,
    SetSpeedDown,
    QuickFilling,
    BrakePosition,
    ElectropneumaticBrake,
    BrakeValveNeutral,
    Overcharge,
    SandingCancel,
    FieldWeakeningUp,
    FieldWeakeningDown,
    SeriesStart,
    Gear,
    Battery,
    Compressor,
    FuelPump,
    EngineStart,
    EngineStop,
    CabLight,
    LeftDoors,
    RightDoors,
    HighHorn,
    LowHorn,
    Headlights,
    Wipers,
    Acknowledge,
    PassClosedSignal,
    Vigilance,
    CabView,
    ExternalView,
    TracksideView,
    DrivingDisplay,
    TrainForces,
    RenderingTime,
    TrainSystems,
    FastForward,
    PauseMenu,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GamepadInput {
    LeftTrigger,
    RightTrigger,
    LeftStickUp,
    LeftStickDown,
    PadUp,
    PadDown,
    PadLeft,
    PadRight,
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    View,
    Menu,
}

pub struct ActionDescription {
    pub action: Action,
    pub title: &'static str,
    pub default_key: KeyCode,
    pub default_gamepad_input: Option<GamepadInput>,
}

const fn describe(
    action: Action,
    title: &'static str,
    default_key: KeyCode,
    default_gamepad_input: Option<GamepadInput>,
) -> ActionDescription {
    ActionDescription {
        action,
        title,
        default_key,
        default_gamepad_input,
    }
}

pub const ACTIONS: [ActionDescription; 54] = [
    describe(
        Action::IncreaseTraction,
        "Increase traction",
        KeyCode::KeyD,
        Some(GamepadInput::RightTrigger),
    ),
    describe(
        Action::IncreaseElectricBrake,
        "Increase electric brake",
        KeyCode::KeyA,
        Some(GamepadInput::LeftTrigger),
    ),
    describe(
        Action::ApplyAirBrake,
        "Apply air brake",
        KeyCode::KeyS,
        Some(GamepadInput::LeftStickDown),
    ),
    describe(
        Action::ReleaseAirBrake,
        "Release air brake",
        KeyCode::KeyW,
        Some(GamepadInput::LeftStickUp),
    ),
    describe(
        Action::EmergencyBrake,
        "Emergency brake",
        KeyCode::Backspace,
        Some(GamepadInput::East),
    ),
    describe(
        Action::Acknowledge,
        "Acknowledge signal",
        KeyCode::Enter,
        Some(GamepadInput::RightShoulder),
    ),
    describe(
        Action::PassClosedSignal,
        "Pass closed signal",
        KeyCode::KeyC,
        None,
    ),
    describe(Action::Vigilance, "Vigilance", KeyCode::KeyZ, None),
    describe(
        Action::DirectionForward,
        "Direction forward",
        KeyCode::KeyR,
        None,
    ),
    describe(
        Action::DirectionReverse,
        "Direction reverse",
        KeyCode::KeyF,
        None,
    ),
    describe(Action::ChangeCab, "Change cab", KeyCode::KeyK, None),
    describe(Action::NextTrip, "Contracts", KeyCode::KeyN, None),
    describe(Action::Shunting, "Your train", KeyCode::KeyG, None),
    describe(Action::Couple, "Couple", KeyCode::KeyJ, None),
    describe(Action::Interact, "Interact", KeyCode::KeyH, None),
    describe(
        Action::TrafficMap,
        "Trains on the line",
        KeyCode::KeyM,
        None,
    ),
    describe(Action::Pantograph, "Pantograph", KeyCode::KeyP, None),
    describe(Action::LineBreaker, "Line breaker", KeyCode::KeyO, None),
    describe(Action::Sanding, "Sanding", KeyCode::KeyX, None),
    describe(
        Action::DirectBrakeApply,
        "Apply direct brake",
        KeyCode::BracketRight,
        None,
    ),
    describe(
        Action::DirectBrakeRelease,
        "Release direct brake",
        KeyCode::BracketLeft,
        None,
    ),
    describe(Action::SetSpeedUp, "Raise set speed", KeyCode::Equal, None),
    describe(
        Action::SetSpeedDown,
        "Lower set speed",
        KeyCode::Minus,
        None,
    ),
    describe(Action::QuickFilling, "Quick filling", KeyCode::KeyU, None),
    describe(
        Action::BrakePosition,
        "Brake position, passenger or freight",
        KeyCode::Period,
        None,
    ),
    describe(
        Action::ElectropneumaticBrake,
        "Electropneumatic brake",
        KeyCode::Comma,
        None,
    ),
    describe(
        Action::BrakeValveNeutral,
        "Brake valve, neutral",
        KeyCode::Slash,
        None,
    ),
    describe(
        Action::Overcharge,
        "Overcharge the brake pipe",
        KeyCode::Backslash,
        None,
    ),
    describe(
        Action::SandingCancel,
        "Stop the automatic sand",
        KeyCode::KeyY,
        None,
    ),
    describe(
        Action::FieldWeakeningUp,
        "More field weakening",
        KeyCode::Quote,
        None,
    ),
    describe(
        Action::FieldWeakeningDown,
        "Less field weakening",
        KeyCode::Semicolon,
        None,
    ),
    describe(Action::SeriesStart, "Series start", KeyCode::Digit0, None),
    describe(
        Action::Gear,
        "Gear, passenger or freight",
        KeyCode::Backquote,
        None,
    ),
    describe(Action::Battery, "Battery", KeyCode::Digit5, None),
    describe(Action::Compressor, "Compressor", KeyCode::Digit6, None),
    describe(Action::FuelPump, "Fuel pump", KeyCode::Digit7, None),
    describe(
        Action::EngineStart,
        "Start the engine",
        KeyCode::Digit8,
        None,
    ),
    describe(Action::EngineStop, "Stop the engine", KeyCode::Digit9, None),
    describe(Action::CabLight, "Cab light", KeyCode::KeyI, None),
    describe(
        Action::LeftDoors,
        "Doors, left side",
        KeyCode::KeyQ,
        Some(GamepadInput::PadLeft),
    ),
    describe(
        Action::RightDoors,
        "Doors, right side",
        KeyCode::KeyE,
        Some(GamepadInput::PadRight),
    ),
    describe(
        Action::HighHorn,
        "Horn, high tone",
        KeyCode::Space,
        Some(GamepadInput::South),
    ),
    describe(Action::LowHorn, "Horn, low tone", KeyCode::KeyB, None),
    describe(
        Action::Headlights,
        "Headlights",
        KeyCode::KeyL,
        Some(GamepadInput::North),
    ),
    describe(
        Action::Wipers,
        "Wipers",
        KeyCode::KeyV,
        Some(GamepadInput::West),
    ),
    describe(
        Action::CabView,
        "Cab view",
        KeyCode::Digit1,
        Some(GamepadInput::PadUp),
    ),
    describe(
        Action::ExternalView,
        "External view",
        KeyCode::Digit2,
        Some(GamepadInput::PadDown),
    ),
    describe(
        Action::TracksideView,
        "Trackside view",
        KeyCode::Digit3,
        None,
    ),
    describe(Action::DrivingDisplay, "Driving display", KeyCode::F1, None),
    describe(Action::TrainForces, "Train forces", KeyCode::F2, None),
    describe(Action::RenderingTime, "Debug panel", KeyCode::F3, None),
    describe(Action::TrainSystems, "Train systems", KeyCode::F5, None),
    describe(Action::FastForward, "Fast forward", KeyCode::KeyT, None),
    describe(
        Action::PauseMenu,
        "Pause menu",
        KeyCode::Escape,
        Some(GamepadInput::Menu),
    ),
];

/// Not in the table of the options, so that the free camera never takes a driving key.
pub const FREE_CAMERA_KEY: KeyCode = KeyCode::Digit4;
/// Not in this table either. The pause menu also opens it.
pub const PHOTO_MODE_KEY: KeyCode = KeyCode::F4;
/// Move the free camera. Left and right also choose the car of the external view.
pub const CAMERA_KEYS: [KeyCode; 8] = [
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
];

impl Action {
    /// Works for as long as its key is held, instead of once per press.
    pub fn is_held(self) -> bool {
        matches!(
            self,
            Self::IncreaseTraction
                | Self::IncreaseElectricBrake
                | Self::ApplyAirBrake
                | Self::ReleaseAirBrake
                | Self::HighHorn
                | Self::LowHorn
                | Self::Acknowledge
                | Self::PassClosedSignal
                | Self::Vigilance
                | Self::Sanding
                | Self::DirectBrakeApply
                | Self::DirectBrakeRelease
                | Self::QuickFilling
                | Self::Overcharge
                | Self::SandingCancel
                | Self::EngineStart
                | Self::EngineStop
        )
    }
}

impl GamepadInput {
    pub fn title(self) -> &'static str {
        match self {
            Self::LeftTrigger => "Left trigger",
            Self::RightTrigger => "Right trigger",
            Self::LeftStickUp => "Left stick up",
            Self::LeftStickDown => "Left stick down",
            Self::PadUp => "D-pad up",
            Self::PadDown => "D-pad down",
            Self::PadLeft => "D-pad left",
            Self::PadRight => "D-pad right",
            Self::South => "A",
            Self::East => "B",
            Self::West => "X",
            Self::North => "Y",
            Self::LeftShoulder => "Left shoulder",
            Self::RightShoulder => "Right shoulder",
            Self::View => "View",
            Self::Menu => "Menu",
        }
    }
}

/// What is written on the key in the keyboard layout of the player.
pub fn key_label(key: KeyCode) -> String {
    let name = format!("{key:?}");
    if let Some(digit) = name.strip_prefix("Digit") {
        return digit.to_owned();
    }
    if let Some(character) = character_in_layout(key) {
        return character.to_uppercase().to_string();
    }
    match name.strip_prefix("Key") {
        Some(letter) => letter.to_owned(),
        None => separate_words(&name),
    }
}

/// `ShiftLeft` becomes `Shift left`.
fn separate_words(name: &str) -> String {
    let mut words = String::new();
    for (index, character) in name.char_indices() {
        if index > 0 && character.is_ascii_uppercase() {
            words.push(' ');
            words.push(character.to_ascii_lowercase());
        } else {
            words.push(character);
        }
    }
    words
}

#[cfg(windows)]
fn character_in_layout(key: KeyCode) -> Option<char> {
    use winit::platform::scancode::PhysicalKeyExtScancode;

    const SCANCODE_TO_VIRTUAL_KEY: u32 = 1;
    const VIRTUAL_KEY_TO_CHARACTER: u32 = 2;
    /// Set on dead keys, such as the circumflex of the French layout.
    const DEAD_KEY_BIT: u32 = 1 << 31;

    #[link(name = "user32")]
    unsafe extern "system" {
        safe fn MapVirtualKeyW(code: u32, conversion: u32) -> u32;
    }

    // Extended scancodes are keys without a character, which share the number of another key.
    let scancode = key.to_scancode().filter(|scancode| *scancode < 0x100)?;
    let virtual_key = MapVirtualKeyW(scancode, SCANCODE_TO_VIRTUAL_KEY);
    let character = MapVirtualKeyW(virtual_key, VIRTUAL_KEY_TO_CHARACTER) & !DEAD_KEY_BIT;
    char::from_u32(character).filter(|character| !character.is_control() && *character != ' ')
}

// shortcut: other systems show the names of the US layout, until winit can translate a physical key
// everywhere.
#[cfg(not(windows))]
fn character_in_layout(_key: KeyCode) -> Option<char> {
    None
}
