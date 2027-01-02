//! What a simple vehicle publishes: one table, so that declaration and publication agree.

use railer_train::names::values as names;
use railer_train::{ShortText, Value, ValueDeclaration, ValueKind};

use super::rules::Control;
use super::{APPLIED_BAR, OVERCHARGED_BAR, SimpleVehicle};

enum Kind {
    Number(&'static str),
    Flag,
    Lamp,
    Text,
}

struct Row {
    name: &'static str,
    title: &'static str,
    group: &'static str,
    kind: Kind,
    read: fn(&SimpleVehicle) -> Value,
}

const fn row(
    name: &'static str,
    title: &'static str,
    group: &'static str,
    kind: Kind,
    read: fn(&SimpleVehicle) -> Value,
) -> Row {
    Row {
        name,
        title,
        group,
        kind,
        read,
    }
}

fn number(value: Option<f64>) -> Value {
    value.map_or(Value::Missing, Value::Number)
}

fn number_if(is_present: bool, value: f64) -> Value {
    number(is_present.then_some(value))
}

fn flag_if(is_present: bool, value: bool) -> Value {
    if is_present {
        Value::Flag(value)
    } else {
        Value::Missing
    }
}

fn text_of(value: Option<&str>) -> Value {
    value.map_or(Value::Missing, |text| Value::Text(ShortText::new(text)))
}

fn is_switched_on(vehicle: &SimpleVehicle, control: Control) -> bool {
    vehicle.positions.is_on(control)
}

/// As the breaker really is, which may differ from its switch.
fn is_line_breaker_closed(vehicle: &SimpleVehicle) -> bool {
    vehicle
        .status
        .battery
        .map_or(is_switched_on(vehicle, Control::LineBreaker), |battery| {
            battery.is_breaker_closed
        })
}

/// Lit until the pump of this number runs.
fn oil_pump_lamp(vehicle: &SimpleVehicle, pump: u32) -> Value {
    match vehicle.status.battery {
        Some(battery) if pump < battery.oil_pump_count => {
            Value::Flag(battery.volts > 0.0 && pump >= battery.running_oil_pumps)
        }
        _ => Value::Missing,
    }
}

const TABLE: &[Row] = &[
    row(
        names::PANTOGRAPH_RAISED,
        "Pantograph",
        "Electricity",
        Kind::Flag,
        |v| {
            flag_if(
                v.fittings.has_pantograph,
                is_switched_on(v, Control::Pantograph),
            )
        },
    ),
    row(
        names::PANTOGRAPH_HEIGHT,
        "Pantograph height",
        "Electricity",
        Kind::Number(""),
        |v| number_if(v.fittings.has_pantograph, v.pantograph_height),
    ),
    row(
        names::LINE_BREAKER_CLOSED,
        "Line breaker",
        "Electricity",
        Kind::Flag,
        |v| flag_if(v.fittings.has_pantograph, is_line_breaker_closed(v)),
    ),
    row(
        names::LINE_VOLTAGE_VOLTS,
        "Line voltage",
        "Electricity",
        Kind::Number("V"),
        |v| number_if(v.fittings.has_pantograph, v.status.line_voltage_volts),
    ),
    row(
        names::LINE_CURRENT_AMPERES,
        "Line current",
        "Electricity",
        Kind::Number("A"),
        |v| number_if(v.fittings.has_traction, v.status.line_current_amperes),
    ),
    row(
        names::TRACTION_EFFORT_NEWTONS,
        "Traction effort",
        "Electricity",
        Kind::Number("N"),
        |v| number_if(v.fittings.has_traction, v.status.traction_effort_newtons),
    ),
    row(
        names::TRACTION_SHARE,
        "Traction share",
        "Electricity",
        Kind::Number(""),
        |v| number_if(v.fittings.has_traction, v.status.traction_share),
    ),
    row(
        names::MAIN_RESERVOIR_BAR,
        "Main reservoir",
        "Air",
        Kind::Number("bar"),
        |v| number(v.status.main_reservoir_bar),
    ),
    row(
        names::COMPRESSOR_RUNNING,
        "Compressor",
        "Air",
        Kind::Flag,
        |v| {
            flag_if(
                v.status.main_reservoir_bar.is_some(),
                v.status.is_compressor_running,
            )
        },
    ),
    row(
        names::EQUALISING_RESERVOIR_BAR,
        "Equalising reservoir",
        "Air",
        Kind::Number("bar"),
        |v| number_if(v.shows_equalising_reservoir, v.equalising_reservoir_bar),
    ),
    row(
        names::BRAKE_PIPE_BAR,
        "Brake pipe",
        "Air",
        Kind::Number("bar"),
        |v| Value::Number(v.brake_pipe_bar),
    ),
    row(
        names::BRAKE_DEMAND,
        "Brake demand",
        "Brakes",
        Kind::Number(""),
        |v| Value::Number(v.status.brake_demand),
    ),
    row(
        names::MOTOR_CYLINDER_BAR,
        "Motor bogie cylinders",
        "Brakes",
        Kind::Number("bar"),
        |v| number_if(v.fittings.has_air_brake, v.status.motor_cylinder_bar),
    ),
    row(
        names::TRAILER_CYLINDER_BAR,
        "Trailer bogie cylinders",
        "Brakes",
        Kind::Number("bar"),
        |v| number_if(v.fittings.has_air_brake, v.status.trailer_cylinder_bar),
    ),
    row(
        names::ELECTRIC_BRAKE_EFFORT_NEWTONS,
        "Electric brake effort",
        "Brakes",
        Kind::Number("N"),
        |v| {
            number_if(
                v.fittings.has_electric_brake,
                v.status.electric_brake_effort_newtons,
            )
        },
    ),
    row(
        names::ELECTRIC_BRAKE_EFFORT_SHARE,
        "Electric brake share",
        "Brakes",
        Kind::Number(""),
        |v| {
            number_if(
                v.fittings.has_electric_brake,
                v.status.electric_brake_effort_share,
            )
        },
    ),
    row(
        names::WHEEL_SLIP,
        "Wheel slip",
        "Brakes",
        Kind::Number("m/s"),
        |v| Value::Number(v.wheel_slip),
    ),
    row(
        names::LEFT_DOORS,
        "Left doors",
        "Doors",
        Kind::Number(""),
        |v| number(v.doors.as_ref().map(|doors| doors.openness[0])),
    ),
    row(
        names::RIGHT_DOORS,
        "Right doors",
        "Doors",
        Kind::Number(""),
        |v| number(v.doors.as_ref().map(|doors| doors.openness[1])),
    ),
    row(
        names::HEADLIGHTS_LIT,
        "Headlights",
        "Cab",
        Kind::Flag,
        |v| Value::Flag(is_switched_on(v, Control::Headlights)),
    ),
    row(
        names::SALOON_LIT,
        "Saloon lighting",
        "Cab",
        Kind::Flag,
        |v| {
            Value::Flag(
                is_switched_on(v, Control::Pantograph) && is_switched_on(v, Control::LineBreaker),
            )
        },
    ),
    row(
        names::SIGNAL_REPETITION_LAMP,
        "Signal repetition lamp",
        "Safety",
        Kind::Lamp,
        |v| {
            v.status
                .signal_repetition
                .map_or(Value::Missing, |state| Value::Lamp(state.lamp))
        },
    ),
    row(
        names::SIGNAL_REPETITION_BRAKING,
        "Signal repetition braking",
        "Safety",
        Kind::Flag,
        |v| {
            v.status.signal_repetition.map_or(Value::Missing, |state| {
                Value::Flag(state.is_emergency_braking)
            })
        },
    ),
    row(
        names::SECONDS_TO_ACKNOWLEDGE,
        "Time to acknowledge",
        "Safety",
        Kind::Number("s"),
        |v| {
            number(
                v.status
                    .signal_repetition
                    .and_then(|state| state.seconds_to_acknowledge),
            )
        },
    ),
    row(
        names::ACKNOWLEDGE_LIMIT_SECONDS,
        "Time given to acknowledge",
        "Safety",
        Kind::Number("s"),
        |v| number(v.status.acknowledge_limit_seconds),
    ),
    row(
        names::SPEED_PERMITTED_KILOMETRES_PER_HOUR,
        "Permitted speed",
        "Safety",
        Kind::Number("km/h"),
        |v| {
            number(
                v.status
                    .speed_control
                    .and_then(|state| state.permitted_kilometres_per_hour),
            )
        },
    ),
    row(
        names::SPEED_LIMIT_KILOMETRES_PER_HOUR,
        "Speed limit",
        "Safety",
        Kind::Number("km/h"),
        |v| {
            number(
                v.status
                    .speed_control
                    .and_then(|state| state.limit_kilometres_per_hour),
            )
        },
    ),
    row(
        names::SPEED_TARGET_KILOMETRES_PER_HOUR,
        "Target speed",
        "Safety",
        Kind::Number("km/h"),
        |v| {
            number(
                v.status
                    .speed_control
                    .and_then(|state| state.target)
                    .map(|target| target.kilometres_per_hour),
            )
        },
    ),
    row(
        names::SPEED_TARGET_DISTANCE,
        "Distance to target",
        "Safety",
        Kind::Number("m"),
        |v| {
            number(
                v.status
                    .speed_control
                    .and_then(|state| state.target)
                    .map(|target| target.distance),
            )
        },
    ),
    row(
        names::SPEED_CONTROL_AUXILIARY,
        "Auxiliary display",
        "Safety",
        Kind::Text,
        |v| text_of(v.status.speed_control.map(|state| state.auxiliary_display)),
    ),
    row(
        names::SPEED_CONTROL_MAIN,
        "Main display",
        "Safety",
        Kind::Text,
        |v| text_of(v.status.speed_control.map(|state| state.main_display)),
    ),
    row(
        names::SPEED_CONTROL_ALARM,
        "Speed alarm",
        "Safety",
        Kind::Flag,
        |v| {
            v.status
                .speed_control
                .map_or(Value::Missing, |state| Value::Flag(state.is_alarm_on))
        },
    ),
    row(
        names::SPEED_CONTROL_BRAKING,
        "Speed control braking",
        "Safety",
        Kind::Flag,
        |v| {
            v.status.speed_control.map_or(Value::Missing, |state| {
                Value::Flag(state.emergency_cause.is_some())
            })
        },
    ),
    row(
        names::PASS_BUTTON_LAMP,
        "Pass button lamp",
        "Safety",
        Kind::Lamp,
        |v| {
            v.status
                .speed_control
                .map_or(Value::Missing, |state| Value::Lamp(state.pass_button_lamp))
        },
    ),
    row(
        names::BRAKES_APPLIED,
        "Brakes applied",
        "Brakes",
        Kind::Flag,
        |v| {
            let status = &v.status;
            let cylinder_bar = status.motor_cylinder_bar.max(status.trailer_cylinder_bar);
            flag_if(v.fittings.has_air_brake, cylinder_bar >= APPLIED_BAR)
        },
    ),
    row(
        names::DIRECT_BRAKE_BAR,
        "Direct brake",
        "Brakes",
        Kind::Number("bar"),
        |v| number(v.status.direct_brake_bar),
    ),
    row(
        names::SANDING_ACTIVE,
        "Sanding",
        "Brakes",
        Kind::Flag,
        |v| v.status.is_sanding.map_or(Value::Missing, Value::Flag),
    ),
    row(
        names::OVERCHARGE_LAMP,
        "Overcharge",
        "Brakes",
        Kind::Flag,
        |v| {
            flag_if(
                v.fittings.has_traction && v.fittings.has_air_brake,
                v.equalising_reservoir_bar > OVERCHARGED_BAR,
            )
        },
    ),
    row(
        names::NEUTRAL_LAMP,
        "Brake valve in neutral",
        "Brakes",
        Kind::Flag,
        |v| {
            flag_if(
                v.fittings.has_traction && v.fittings.has_air_brake,
                is_switched_on(v, Control::BrakeValveNeutral),
            )
        },
    ),
    row(
        names::ELECTROPNEUMATIC_LAMP,
        "Electropneumatic brake",
        "Brakes",
        Kind::Flag,
        |v| {
            flag_if(
                v.fittings.orders_electropneumatic_brake,
                is_switched_on(v, Control::ElectropneumaticBrake),
            )
        },
    ),
    row(
        names::SET_SPEED_KILOMETRES_PER_HOUR,
        "Set speed",
        "Cab",
        Kind::Number("km/h"),
        |v| number(v.status.set_speed_kilometres_per_hour),
    ),
    row(
        names::TRACTION_CURRENT_AMPERES,
        "Current of the first motor",
        "Electricity",
        Kind::Number("A"),
        |v| {
            number(
                v.status
                    .traction_current_amperes
                    .map(|currents| currents[0]),
            )
        },
    ),
    row(
        names::SECOND_TRACTION_CURRENT_AMPERES,
        "Current of the second motor",
        "Electricity",
        Kind::Number("A"),
        |v| {
            number(
                v.status
                    .traction_current_amperes
                    .map(|currents| currents[1]),
            )
        },
    ),
    row(
        names::BRAKE_CURRENT_AMPERES,
        "Current of the electric brake",
        "Electricity",
        Kind::Number("A"),
        |v| number(v.status.brake_current_amperes),
    ),
    row(
        names::TRACTION_CUT,
        "Traction cut",
        "Electricity",
        Kind::Flag,
        |v| flag_if(v.fittings.has_traction, v.is_traction_cut),
    ),
    row(
        names::FIELD_WEAKENED,
        "Field weakened",
        "Electricity",
        Kind::Flag,
        |v| {
            v.status
                .is_field_weakened
                .map_or(Value::Missing, Value::Flag)
        },
    ),
    row(
        names::TRACTION_NOTCH,
        "Traction notch",
        "Electricity",
        Kind::Number(""),
        |v| number(v.status.notches.map(|notches| f64::from(notches.traction))),
    ),
    row(
        names::TRACTION_NOTCH_COUNT,
        "Traction notches",
        "Electricity",
        Kind::Number(""),
        |v| {
            number(
                v.status
                    .notches
                    .map(|notches| f64::from(notches.traction_count)),
            )
        },
    ),
    row(
        names::FIRST_COUPLING_NOTCH_COUNT,
        "Notches of the first coupling",
        "Electricity",
        Kind::Number(""),
        |v| {
            number(
                v.status
                    .notches
                    .map(|notches| f64::from(notches.first_coupling_count)),
            )
        },
    ),
    row(
        names::FIELD_NOTCH,
        "Field weakening notch",
        "Electricity",
        Kind::Number(""),
        |v| number(v.status.notches.map(|notches| f64::from(notches.field))),
    ),
    row(
        names::FIELD_NOTCH_COUNT,
        "Field weakening notches",
        "Electricity",
        Kind::Number(""),
        |v| {
            number(
                v.status
                    .notches
                    .map(|notches| f64::from(notches.field_count)),
            )
        },
    ),
    row(
        names::BRAKE_NOTCH,
        "Electric brake notch",
        "Electricity",
        Kind::Number(""),
        |v| number(v.status.notches.map(|notches| f64::from(notches.brake))),
    ),
    row(
        names::BRAKE_NOTCH_COUNT,
        "Electric brake notches",
        "Electricity",
        Kind::Number(""),
        |v| {
            number(
                v.status
                    .notches
                    .map(|notches| f64::from(notches.brake_count)),
            )
        },
    ),
    row(
        names::RESISTORS_IN_CIRCUIT,
        "Resistors in circuit",
        "Electricity",
        Kind::Flag,
        |v| {
            v.status
                .notches
                .map(|notches| notches.are_resistors_in)
                .map_or(Value::Missing, Value::Flag)
        },
    ),
    row(
        names::SERIES_COUPLING,
        "Motors in series",
        "Electricity",
        Kind::Flag,
        |v| {
            v.status
                .notches
                .map(|notches| notches.is_in_series)
                .map_or(Value::Missing, Value::Flag)
        },
    ),
    row(
        names::PARALLEL_COUPLING,
        "Motors in parallel",
        "Electricity",
        Kind::Flag,
        |v| {
            v.status
                .notches
                .map(|notches| notches.is_in_parallel)
                .map_or(Value::Missing, Value::Flag)
        },
    ),
    row(
        names::RESISTOR_HEAT,
        "Heat of the resistors",
        "Electricity",
        Kind::Number(""),
        |v| number(v.status.notches.map(|notches| notches.resistor_heat)),
    ),
    row(
        names::BATTERY_VOLTS,
        "Battery",
        "Electricity",
        Kind::Number("V"),
        |v| number(v.status.battery.map(|battery| battery.volts)),
    ),
    row(
        names::BATTERY_CHARGE_AMPERES,
        "Battery charge",
        "Electricity",
        Kind::Number("A"),
        |v| number(v.status.engine.map(|engine| engine.battery_charge_amperes)),
    ),
    row(
        names::OIL_PUMP_LAMPS[0],
        "Oil pump 1",
        "Electricity",
        Kind::Flag,
        |v| oil_pump_lamp(v, 0),
    ),
    row(
        names::OIL_PUMP_LAMPS[1],
        "Oil pump 2",
        "Electricity",
        Kind::Flag,
        |v| oil_pump_lamp(v, 1),
    ),
    row(
        names::OIL_PUMP_LAMPS[2],
        "Oil pump 3",
        "Electricity",
        Kind::Flag,
        |v| oil_pump_lamp(v, 2),
    ),
    row(
        names::OIL_PUMP_LAMPS[3],
        "Oil pump 4",
        "Electricity",
        Kind::Flag,
        |v| oil_pump_lamp(v, 3),
    ),
    row(
        names::OIL_PUMP_LAMPS[4],
        "Oil pump 5",
        "Electricity",
        Kind::Flag,
        |v| oil_pump_lamp(v, 4),
    ),
    row(
        names::OIL_PUMP_LAMPS[5],
        "Oil pump 6",
        "Electricity",
        Kind::Flag,
        |v| oil_pump_lamp(v, 5),
    ),
    row(
        names::ENGINE_SPEED_RPM,
        "Engine speed",
        "Engine",
        Kind::Number("rpm"),
        |v| number(v.status.engine.map(|engine| engine.revolutions_per_minute)),
    ),
    row(
        names::ENGINE_RUNNING,
        "Engine running",
        "Engine",
        Kind::Flag,
        |v| {
            v.status
                .engine
                .map(|engine| engine.is_running)
                .map_or(Value::Missing, Value::Flag)
        },
    ),
    row(names::VIGILANCE_LAMP, "VACMA", "Safety", Kind::Lamp, |v| {
        v.status
            .vigilance
            .map_or(Value::Missing, |state| Value::Lamp(state.lamp))
    }),
];

pub(super) fn declare() -> Vec<ValueDeclaration> {
    TABLE
        .iter()
        .map(|row| ValueDeclaration {
            name: row.name.to_owned(),
            title: row.title.to_owned(),
            group: row.group.to_owned(),
            fed_by: String::new(),
            kind: match row.kind {
                Kind::Number(unit) => ValueKind::Number {
                    unit: unit.to_owned(),
                },
                Kind::Flag => ValueKind::Flag,
                Kind::Lamp => ValueKind::Lamp,
                Kind::Text => ValueKind::Text,
            },
        })
        .collect()
}

pub(super) fn publish(vehicle: &SimpleVehicle, values: &mut [Value]) {
    for (value, row) in values.iter_mut().zip(TABLE) {
        *value = (row.read)(vehicle);
    }
}
