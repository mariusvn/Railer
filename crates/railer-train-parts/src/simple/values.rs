//! What a simple vehicle publishes: one table, so that declaration and publication agree.

use railer_train::names::values as names;
use railer_train::{ShortText, Value, ValueDeclaration, ValueKind};

use super::{SimpleVehicle, rules};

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

fn is_switched_on(vehicle: &SimpleVehicle, control: usize) -> bool {
    vehicle.positions[control] == 1.0
}

const TABLE: &[Row] = &[
    row(
        names::PANTOGRAPH_RAISED,
        "Pantograph",
        "Electricity",
        Kind::Flag,
        |v| flag_if(v.has_pantograph, is_switched_on(v, rules::PANTOGRAPH)),
    ),
    row(
        names::PANTOGRAPH_HEIGHT,
        "Pantograph height",
        "Electricity",
        Kind::Number(""),
        |v| number_if(v.has_pantograph, v.pantograph_height),
    ),
    row(
        names::LINE_BREAKER_CLOSED,
        "Line breaker",
        "Electricity",
        Kind::Flag,
        |v| flag_if(v.has_pantograph, is_switched_on(v, rules::LINE_BREAKER)),
    ),
    row(
        names::LINE_VOLTAGE_VOLTS,
        "Line voltage",
        "Electricity",
        Kind::Number("V"),
        |v| number_if(v.has_pantograph, v.status.line_voltage_volts),
    ),
    row(
        names::LINE_CURRENT_AMPERES,
        "Line current",
        "Electricity",
        Kind::Number("A"),
        |v| number_if(v.has_traction, v.status.line_current_amperes),
    ),
    row(
        names::TRACTION_EFFORT_NEWTONS,
        "Traction effort",
        "Electricity",
        Kind::Number("N"),
        |v| number_if(v.has_traction, v.status.traction_effort_newtons),
    ),
    row(
        names::TRACTION_SHARE,
        "Traction share",
        "Electricity",
        Kind::Number(""),
        |v| number_if(v.has_traction, v.status.traction_share),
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
        |v| number_if(v.has_air_brake, v.status.motor_cylinder_bar),
    ),
    row(
        names::TRAILER_CYLINDER_BAR,
        "Trailer bogie cylinders",
        "Brakes",
        Kind::Number("bar"),
        |v| number_if(v.has_air_brake, v.status.trailer_cylinder_bar),
    ),
    row(
        names::ELECTRIC_BRAKE_EFFORT_NEWTONS,
        "Electric brake effort",
        "Brakes",
        Kind::Number("N"),
        |v| number_if(v.has_traction, v.status.electric_brake_effort_newtons),
    ),
    row(
        names::ELECTRIC_BRAKE_EFFORT_SHARE,
        "Electric brake share",
        "Brakes",
        Kind::Number(""),
        |v| number_if(v.has_traction, v.status.electric_brake_effort_share),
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
        |v| Value::Flag(is_switched_on(v, rules::HEADLIGHTS)),
    ),
    row(
        names::SALOON_LIT,
        "Saloon lighting",
        "Cab",
        Kind::Flag,
        |v| {
            Value::Flag(
                is_switched_on(v, rules::PANTOGRAPH) && is_switched_on(v, rules::LINE_BREAKER),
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
