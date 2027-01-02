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
    /// Held down, no sand falls by itself.
    pub const SANDING_CANCEL: &str = "sanding_cancel";
    /// Brakes the locomotive alone, from 0 to 1.
    pub const DIRECT_BRAKE: &str = "direct_brake";
    /// Passenger or freight: how fast the cylinders fill and empty.
    pub const BRAKE_POSITION: &str = "brake_position";
    pub const QUICK_FILLING: &str = "quick_filling";
    pub const OVERCHARGE: &str = "overcharge";
    /// The brake valve no longer feeds the brake pipe.
    pub const BRAKE_VALVE_NEUTRAL: &str = "brake_valve_neutral";
    pub const ELECTROPNEUMATIC_BRAKE: &str = "electropneumatic_brake";
    /// Kilometres per hour, 0 when the speed is left to the driver.
    pub const SET_SPEED: &str = "set_speed";
    pub const FIELD_WEAKENING: &str = "field_weakening";
    /// All motors in a row, for a very gentle start.
    pub const SERIES_START: &str = "series_start";
    /// Passenger or freight.
    pub const GEAR: &str = "gear";
    pub const BATTERY: &str = "battery";
    /// Held until the breaker is closed.
    pub const LINE_BREAKER_CLOSE: &str = "line_breaker_close";
    /// Off, automatic, or running without a stop.
    pub const COMPRESSOR: &str = "compressor";
    pub const ISOLATE_VIGILANCE: &str = "isolate_vigilance";
    pub const VIGILANCE_TEST: &str = "vigilance_test";
    pub const ENGINE_START: &str = "engine_start";
    pub const ENGINE_STOP: &str = "engine_stop";
    pub const FUEL_PUMP: &str = "fuel_pump";
    /// The data of the train given to the speed control, one wheel for each digit: top speed in tens
    /// of km/h, length in hundreds of metres, deceleration in cm/s2.
    pub const TRAIN_DATA_DIGITS: [&str; 6] = [
        "train_data_speed_1",
        "train_data_speed_2",
        "train_data_length",
        "train_data_deceleration_1",
        "train_data_deceleration_2",
        "train_data_deceleration_3",
    ];
    /// Passengers, express freight or freight.
    pub const TRAIN_DATA_CLASS: &str = "train_data_class";
    /// The speed control only reads the wheels when it is pressed.
    pub const TRAIN_DATA_VALIDATE: &str = "train_data_validate";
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
    pub const SANDING_ACTIVE: &str = "sanding_active";
    pub const SET_SPEED_KILOMETRES_PER_HOUR: &str = "set_speed_kilometres_per_hour";
    /// Of the first motor, then of the other one: lower when its wheels slip.
    pub const TRACTION_CURRENT_AMPERES: &str = "traction_current_amperes";
    pub const SECOND_TRACTION_CURRENT_AMPERES: &str = "second_traction_current_amperes";
    pub const BRAKE_CURRENT_AMPERES: &str = "brake_current_amperes";
    pub const DIRECT_BRAKE_BAR: &str = "direct_brake_bar";
    pub const ENGINE_SPEED_RPM: &str = "engine_speed_rpm";
    pub const ENGINE_RUNNING: &str = "engine_running";
    pub const BATTERY_VOLTS: &str = "battery_volts";
    pub const BATTERY_CHARGE_AMPERES: &str = "battery_charge_amperes";
    pub const FIELD_WEAKENED: &str = "field_weakened";
    /// Where the camshaft is, and how many notches it has. Missing on a train without notches.
    pub const TRACTION_NOTCH: &str = "traction_notch";
    pub const TRACTION_NOTCH_COUNT: &str = "traction_notch_count";
    /// Of the first coupling: after it, the motors are in parallel.
    pub const FIRST_COUPLING_NOTCH_COUNT: &str = "first_coupling_notch_count";
    pub const FIELD_NOTCH: &str = "field_notch";
    pub const FIELD_NOTCH_COUNT: &str = "field_notch_count";
    pub const BRAKE_NOTCH: &str = "brake_notch";
    pub const BRAKE_NOTCH_COUNT: &str = "brake_notch_count";
    pub const RESISTORS_IN_CIRCUIT: &str = "resistors_in_circuit";
    pub const SERIES_COUPLING: &str = "series_coupling";
    pub const PARALLEL_COUPLING: &str = "parallel_coupling";
    /// From 0 to 1, where the traction is cut.
    pub const RESISTOR_HEAT: &str = "resistor_heat";
    pub const VIGILANCE_LAMP: &str = "vigilance_lamp";
    pub const OVERCHARGE_LAMP: &str = "overcharge_lamp";
    pub const NEUTRAL_LAMP: &str = "neutral_lamp";
    pub const ELECTROPNEUMATIC_LAMP: &str = "electropneumatic_lamp";
    pub const BRAKES_APPLIED: &str = "brakes_applied";
    pub const TRACTION_CUT: &str = "traction_cut";
    /// Lit until the pump runs.
    pub const OIL_PUMP_LAMPS: [&str; 6] = [
        "oil_pump_lamp_1",
        "oil_pump_lamp_2",
        "oil_pump_lamp_3",
        "oil_pump_lamp_4",
        "oil_pump_lamp_5",
        "oil_pump_lamp_6",
    ];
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
    /// The pressure asked of every valve along the train at once. 0 without the electropneumatic
    /// brake.
    pub const ELECTROPNEUMATIC_BAR: &str = "electropneumatic_bar";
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
    pub const STARTING_BATTERY: &str = "Starting up: switching the battery on";
    pub const STARTING_ENGINE: &str = "Starting up: starting the diesel engine";
    pub const ENGINE_STOPPED: &str = "Diesel engine stopped";
    pub const BATTERY_OFF: &str = "Battery off";
    pub const GEAR_LOCKED: &str = "The gear only changes at a standstill, with the breaker open";
    pub const TOO_FAST_FOR_GEAR: &str = "Traction cut: too fast for this gear";
    pub const RESISTORS_HOT: &str = "Traction cut: the resistors are too hot";
}
