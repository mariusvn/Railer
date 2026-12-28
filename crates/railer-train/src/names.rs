//! The common names, which keep keyboard, gamepad, gauges and models working on every train.

pub mod controls {
    pub const POWER: &str = "power";
    pub const AIR_BRAKE: &str = "air_brake";
    pub const DIRECTION: &str = "direction";
    pub const PANTOGRAPH: &str = "pantograph";
    pub const LINE_BREAKER: &str = "line_breaker";
    pub const HORN: &str = "horn";
    pub const HEADLIGHTS: &str = "headlights";
    pub const WIPERS: &str = "wipers";
    pub const CAB_LIGHT: &str = "cab_light";
    pub const ACKNOWLEDGE: &str = "acknowledge";
    pub const PASS_CLOSED_SIGNAL: &str = "pass_closed_signal";
    pub const DOORS_LEFT: &str = "doors_left";
    pub const DOORS_RIGHT: &str = "doors_right";
    pub const SAFETY_ISOLATION: &str = "safety_isolation";
    pub const VIGILANCE: &str = "vigilance";
    pub const SANDING: &str = "sanding";
}

pub mod values {
    pub const MAIN_RESERVOIR_BAR: &str = "main_reservoir_bar";
    pub const EQUALISING_RESERVOIR_BAR: &str = "equalising_reservoir_bar";
    pub const BRAKE_PIPE_BAR: &str = "brake_pipe_bar";
    pub const MOTOR_CYLINDER_BAR: &str = "motor_cylinder_bar";
    pub const TRAILER_CYLINDER_BAR: &str = "trailer_cylinder_bar";
    pub const LINE_VOLTAGE_VOLTS: &str = "line_voltage_volts";
    pub const LINE_CURRENT_AMPERES: &str = "line_current_amperes";
    pub const TRACTION_EFFORT_NEWTONS: &str = "traction_effort_newtons";
    pub const ELECTRIC_BRAKE_EFFORT_NEWTONS: &str = "electric_brake_effort_newtons";
    /// From 0 to 1.
    pub const PANTOGRAPH_HEIGHT: &str = "pantograph_height";
    /// From 0 to 1.
    pub const LEFT_DOORS: &str = "left_doors";
    /// From 0 to 1.
    pub const RIGHT_DOORS: &str = "right_doors";
    pub const COMPRESSOR_RUNNING: &str = "compressor_running";
    pub const WHEEL_SLIP: &str = "wheel_slip";
    pub const PANTOGRAPH_RAISED: &str = "pantograph_raised";
    pub const LINE_BREAKER_CLOSED: &str = "line_breaker_closed";
    pub const SALOON_LIT: &str = "saloon_lit";
    pub const HEADLIGHTS_LIT: &str = "headlights_lit";
    pub const BRAKE_DEMAND: &str = "brake_demand";
    pub const TRACTION_SHARE: &str = "traction_share";
    pub const ELECTRIC_BRAKE_EFFORT_SHARE: &str = "electric_brake_effort_share";
    pub const SIGNAL_REPETITION_LAMP: &str = "signal_repetition_lamp";
    pub const SIGNAL_REPETITION_BRAKING: &str = "signal_repetition_braking";
    pub const SECONDS_TO_ACKNOWLEDGE: &str = "seconds_to_acknowledge";
    pub const ACKNOWLEDGE_LIMIT_SECONDS: &str = "acknowledge_limit_seconds";
    pub const SPEED_PERMITTED_KILOMETRES_PER_HOUR: &str = "speed_permitted_kilometres_per_hour";
    pub const SPEED_LIMIT_KILOMETRES_PER_HOUR: &str = "speed_limit_kilometres_per_hour";
    pub const SPEED_TARGET_KILOMETRES_PER_HOUR: &str = "speed_target_kilometres_per_hour";
    pub const SPEED_TARGET_DISTANCE: &str = "speed_target_distance";
    pub const SPEED_CONTROL_AUXILIARY: &str = "speed_control_auxiliary";
    pub const SPEED_CONTROL_MAIN: &str = "speed_control_main";
    pub const SPEED_CONTROL_ALARM: &str = "speed_control_alarm";
    pub const SPEED_CONTROL_BRAKING: &str = "speed_control_braking";
    pub const PASS_BUTTON_LAMP: &str = "pass_button_lamp";
}

/// Wires from vehicle to vehicle.
pub mod train_lines {
    /// From here to the doors: the orders of the leading cab.
    pub const POWER: &str = "power";
    /// -1, 0 in neutral, or 1.
    pub const DIRECTION: &str = "direction";
    pub const PANTOGRAPH: &str = "pantograph";
    pub const LINE_BREAKER: &str = "line_breaker";
    pub const HEADLIGHTS: &str = "headlights";
    pub const DOORS_LEFT: &str = "doors_left";
    pub const DOORS_RIGHT: &str = "doors_right";
    pub const EMERGENCY: &str = "emergency";
    /// 1 when true.
    pub const DOORS_OPEN: &str = "doors_open";
}

pub mod pipes {
    pub const BRAKE_PIPE: &str = "brake_pipe";
    /// UIC brake pipe pressures.
    pub const RELEASED_PIPE_BAR: f64 = 5.0;
    pub const FULL_SERVICE_PIPE_BAR: f64 = 3.5;
}

/// Why the train does not pull, or refuses a control.
pub mod reasons {
    pub const DOORS_MOVING_TRAIN: &str = "Doors only open below 5 km/h";
    pub const DIRECTION_MOVING_TRAIN: &str = "The direction only changes at a standstill";
    pub const DOORS_OPEN: &str = "Traction cut: doors open";
    pub const BREAKER_OPEN: &str = "Breaker open";
    pub const NO_LINE_VOLTAGE: &str = "No line voltage: pantograph lowered";
    pub const EMERGENCY_BRAKING: &str = "Traction cut: emergency braking";
    pub const NEUTRAL: &str = "Direction in neutral";
    pub const STARTING_PANTOGRAPH: &str = "Starting up: raising the pantograph";
    pub const STARTING_BREAKER: &str = "Starting up: closing the line breaker";
}
