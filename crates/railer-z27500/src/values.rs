//! What the train publishes: one table, so that declaration and publication agree.

use railer_train::names::values as names;
use railer_train::{ShortText, Value, ValueDeclaration, ValueKind};

use crate::controls::{Control, Positions};
use crate::vehicle::Links;

enum Kind {
    Number(&'static str),
    Flag,
    Lamp,
    Text,
}

type Read = fn(&Links, &Positions) -> Value;

struct Row {
    name: &'static str,
    title: &'static str,
    group: &'static str,
    fed_by: &'static str,
    kind: Kind,
    read: Read,
}

const fn row(
    name: &'static str,
    title: &'static str,
    group: &'static str,
    fed_by: &'static str,
    kind: Kind,
    read: Read,
) -> Row {
    Row {
        name,
        title,
        group,
        fed_by,
        kind,
        read,
    }
}

fn number(value: Option<f64>) -> Value {
    value.map_or(Value::Missing, Value::Number)
}

fn text(shown: &str) -> Value {
    Value::Text(ShortText::new(shown))
}

const LOW_VOLTAGE: &str = "Electricity 72 V";
const HIGH_VOLTAGE: &str = "High voltage";
const AIR: &str = "Air";
const BRAKES: &str = "Brakes";
const SAFETY: &str = "Safety";
const DOORS: &str = "Doors";
const CAB: &str = "Cab";

const TABLE: &[Row] = &[
    row(
        "battery_volts",
        "Battery",
        LOW_VOLTAGE,
        "",
        Kind::Number("V"),
        |l, _| Value::Number(l.battery_volts),
    ),
    row(
        "permanent_voltage",
        "Permanent 72 V",
        LOW_VOLTAGE,
        "Battery",
        Kind::Flag,
        |l, _| Value::Flag(l.battery_volts > 0.0),
    ),
    row(
        "prepared_voltage",
        "Prepared 72 V",
        LOW_VOLTAGE,
        "Contactors",
        Kind::Flag,
        |l, _| Value::Flag(l.is_prepared),
    ),
    row(
        names::PANTOGRAPH_RAISED,
        "Pantograph",
        HIGH_VOLTAGE,
        "Air, 72 V",
        Kind::Flag,
        |_, p| Value::Flag(p.is_on(Control::Pantograph)),
    ),
    row(
        names::PANTOGRAPH_HEIGHT,
        "Pantograph height",
        HIGH_VOLTAGE,
        "Air, 72 V",
        Kind::Number(""),
        |l, _| Value::Number(l.pantograph_height),
    ),
    row(
        names::LINE_VOLTAGE_VOLTS,
        "Line voltage",
        HIGH_VOLTAGE,
        "Pantograph",
        Kind::Number("V"),
        |l, _| Value::Number(l.line_voltage_volts),
    ),
    row(
        names::LINE_BREAKER_CLOSED,
        "Line breaker",
        HIGH_VOLTAGE,
        "72 V",
        Kind::Flag,
        |l, _| Value::Flag(l.is_line_breaker_closed),
    ),
    row(
        "line_breaker_order",
        "Line breaker order",
        HIGH_VOLTAGE,
        "72 V",
        Kind::Flag,
        |_, p| Value::Flag(p.is_on(Control::LineBreaker)),
    ),
    row(
        names::LINE_CURRENT_AMPERES,
        "Line current",
        HIGH_VOLTAGE,
        "Line breaker",
        Kind::Number("A"),
        |l, _| Value::Number(l.line_current_amperes),
    ),
    row(
        "bus_voltage_volts",
        "DC bus",
        HIGH_VOLTAGE,
        "Line breaker",
        Kind::Number("V"),
        |l, _| Value::Number(l.bus_voltage_volts),
    ),
    row(
        "converter_running",
        "Auxiliary converter",
        HIGH_VOLTAGE,
        "Line breaker",
        Kind::Flag,
        |l, _| Value::Flag(l.is_converter_running),
    ),
    row(
        "inverter_1_available",
        "Traction inverter 1",
        HIGH_VOLTAGE,
        "Line breaker",
        Kind::Flag,
        |l, _| Value::Flag(l.is_inverter_available[0]),
    ),
    row(
        "inverter_2_available",
        "Traction inverter 2",
        HIGH_VOLTAGE,
        "Line breaker",
        Kind::Flag,
        |l, _| Value::Flag(l.is_inverter_available[1]),
    ),
    row(
        names::TRACTION_EFFORT_NEWTONS,
        "Traction effort",
        HIGH_VOLTAGE,
        "",
        Kind::Number("N"),
        |l, _| Value::Number(l.traction_effort_newtons),
    ),
    row(
        names::TRACTION_SHARE,
        "Traction share",
        HIGH_VOLTAGE,
        "",
        Kind::Number(""),
        |l, _| Value::Number(l.traction_share),
    ),
    row(
        "traction_cut",
        "Traction cut",
        HIGH_VOLTAGE,
        "",
        Kind::Flag,
        |l, _| Value::Flag(!l.is_traction_allowed),
    ),
    row(
        names::COMPRESSOR_RUNNING,
        "Compressor",
        AIR,
        "Aux. converter",
        Kind::Flag,
        |l, _| Value::Flag(l.is_compressor_running),
    ),
    row(
        "auxiliary_compressor_running",
        "Auxiliary compressor",
        AIR,
        "Permanent 72 V",
        Kind::Flag,
        |l, _| Value::Flag(l.is_auxiliary_compressor_running),
    ),
    row(
        names::MAIN_RESERVOIR_BAR,
        "Main reservoir",
        AIR,
        "Compressor",
        Kind::Number("bar"),
        |l, _| Value::Number(l.main_reservoir_bar),
    ),
    row(
        "main_reservoir_pipe_bar",
        "Main reservoir pipe",
        AIR,
        "Compressor",
        Kind::Number("bar"),
        |l, _| Value::Number(l.main_pipe_bar),
    ),
    row(
        names::EQUALISING_RESERVOIR_BAR,
        "Equalising reservoir",
        AIR,
        "Main reservoir",
        Kind::Number("bar"),
        |l, _| number(l.equalising_reservoir_bar),
    ),
    row(
        names::BRAKE_PIPE_BAR,
        "Brake pipe",
        AIR,
        "Main reservoir",
        Kind::Number("bar"),
        |l, _| Value::Number(l.brake_pipe_bar),
    ),
    row(
        "pantograph_tank_bar",
        "Pantograph tank",
        AIR,
        "Main reservoir",
        Kind::Number("bar"),
        |l, _| Value::Number(l.pantograph_tank_bar),
    ),
    row(
        names::BRAKE_DEMAND,
        "Brake demand",
        BRAKES,
        "Brake pipe",
        Kind::Number(""),
        |l, _| Value::Number(l.brake_demand),
    ),
    row(
        "brake_cylinder_1_bar",
        "Brake panel, bogie 1",
        BRAKES,
        "Brake pipe",
        Kind::Number("bar"),
        |l, _| Value::Number(l.cylinders_bar[0]),
    ),
    row(
        "brake_cylinder_2_bar",
        "Brake panel, bogie 2",
        BRAKES,
        "Brake pipe",
        Kind::Number("bar"),
        |l, _| Value::Number(l.cylinders_bar[1]),
    ),
    row(
        "brake_cylinder_3_bar",
        "Brake panel, bogie 3",
        BRAKES,
        "Brake pipe",
        Kind::Number("bar"),
        |l, _| Value::Number(l.cylinders_bar[2]),
    ),
    row(
        "brake_cylinder_4_bar",
        "Brake panel, bogie 4",
        BRAKES,
        "Brake pipe",
        Kind::Number("bar"),
        |l, _| Value::Number(l.cylinders_bar[3]),
    ),
    row(
        "brake_cylinder_5_bar",
        "Brake panel, bogie 5",
        BRAKES,
        "Brake pipe",
        Kind::Number("bar"),
        |l, _| Value::Number(l.cylinders_bar[4]),
    ),
    row(
        "brake_tank_1_bar",
        "Brake tank, bogie 1",
        BRAKES,
        "Main reservoir",
        Kind::Number("bar"),
        |l, _| Value::Number(l.brake_tanks_bar[0]),
    ),
    row(
        "brake_tank_2_bar",
        "Brake tank, bogie 2",
        BRAKES,
        "Main reservoir",
        Kind::Number("bar"),
        |l, _| Value::Number(l.brake_tanks_bar[1]),
    ),
    row(
        "brake_tank_3_bar",
        "Brake tank, bogie 3",
        BRAKES,
        "Main reservoir",
        Kind::Number("bar"),
        |l, _| Value::Number(l.brake_tanks_bar[2]),
    ),
    row(
        "brake_tank_4_bar",
        "Brake tank, bogie 4",
        BRAKES,
        "Main reservoir",
        Kind::Number("bar"),
        |l, _| Value::Number(l.brake_tanks_bar[3]),
    ),
    row(
        "brake_tank_5_bar",
        "Brake tank, bogie 5",
        BRAKES,
        "Main reservoir",
        Kind::Number("bar"),
        |l, _| Value::Number(l.brake_tanks_bar[4]),
    ),
    row(
        names::MOTOR_CYLINDER_BAR,
        "Motor bogie cylinders",
        BRAKES,
        "",
        Kind::Number("bar"),
        |l, _| Value::Number(l.cylinders_bar[0].max(l.cylinders_bar[4])),
    ),
    row(
        names::TRAILER_CYLINDER_BAR,
        "Trailer bogie cylinders",
        BRAKES,
        "",
        Kind::Number("bar"),
        |l, _| {
            Value::Number(
                l.cylinders_bar[1]
                    .max(l.cylinders_bar[2])
                    .max(l.cylinders_bar[3]),
            )
        },
    ),
    row(
        names::ELECTRIC_BRAKE_EFFORT_NEWTONS,
        "Electric brake effort",
        BRAKES,
        "",
        Kind::Number("N"),
        |l, _| Value::Number(l.electric_brake_effort_newtons),
    ),
    row(
        names::ELECTRIC_BRAKE_EFFORT_SHARE,
        "Electric brake share",
        BRAKES,
        "",
        Kind::Number(""),
        |l, _| Value::Number(l.electric_brake_effort_share),
    ),
    row(
        names::WHEEL_SLIP,
        "Wheel slip",
        BRAKES,
        "",
        Kind::Number("m/s"),
        |l, _| Value::Number(l.wheel_slip),
    ),
    row(
        "brake_applied",
        "Brakes applied",
        BRAKES,
        "",
        Kind::Flag,
        |l, _| Value::Flag(l.is_brake_applied || l.is_parking_brake_applied),
    ),
    row(
        "brake_released",
        "Brakes released",
        BRAKES,
        "",
        Kind::Flag,
        |l, _| Value::Flag(!l.is_brake_applied && !l.is_parking_brake_applied),
    ),
    row(
        "parking_brake_applied",
        "Parking brake",
        BRAKES,
        "Main reservoir",
        Kind::Flag,
        |l, _| Value::Flag(l.is_parking_brake_applied),
    ),
    row(
        "track_brake_down",
        "Track brakes",
        BRAKES,
        "Prepared 72 V",
        Kind::Flag,
        |l, _| Value::Flag(l.is_track_brake_down),
    ),
    row(
        "track_brake_tank_bar",
        "Track brake tank",
        BRAKES,
        "Main reservoir",
        Kind::Number("bar"),
        |l, _| Value::Number(l.track_brake_tank_bar),
    ),
    row(
        "sanding",
        "Sanding",
        BRAKES,
        "72 V, air",
        Kind::Flag,
        |l, _| Value::Flag(l.is_sanding),
    ),
    row(
        "sand_litres",
        "Sand",
        BRAKES,
        "",
        Kind::Number("l"),
        |l, _| Value::Number(l.sand_litres),
    ),
    row(
        "emergency_loop_closed",
        "Emergency loop",
        SAFETY,
        "Prepared 72 V",
        Kind::Flag,
        |l, _| Value::Flag(l.is_emergency_loop_closed),
    ),
    row(
        "door_loop_closed",
        "Door loop",
        SAFETY,
        "Prepared 72 V",
        Kind::Flag,
        |l, _| Value::Flag(l.is_door_loop_closed),
    ),
    row(
        "vigilance_alarm",
        "VACMA",
        SAFETY,
        "Prepared 72 V",
        Kind::Lamp,
        |l, _| Value::Lamp(l.vigilance_lamp),
    ),
    row(
        names::SIGNAL_REPETITION_LAMP,
        "Signal repetition lamp",
        SAFETY,
        "Prepared 72 V",
        Kind::Lamp,
        |l, _| {
            l.signal_repetition
                .map_or(Value::Missing, |state| Value::Lamp(state.lamp))
        },
    ),
    row(
        names::SIGNAL_REPETITION_BRAKING,
        "Signal repetition braking",
        SAFETY,
        "Prepared 72 V",
        Kind::Flag,
        |l, _| {
            l.signal_repetition.map_or(Value::Missing, |state| {
                Value::Flag(state.is_emergency_braking)
            })
        },
    ),
    row(
        names::SECONDS_TO_ACKNOWLEDGE,
        "Time to acknowledge",
        SAFETY,
        "Prepared 72 V",
        Kind::Number("s"),
        |l, _| {
            number(
                l.signal_repetition
                    .and_then(|state| state.seconds_to_acknowledge),
            )
        },
    ),
    row(
        names::ACKNOWLEDGE_LIMIT_SECONDS,
        "Time given to acknowledge",
        SAFETY,
        "Prepared 72 V",
        Kind::Number("s"),
        |l, _| number(l.acknowledge_limit_seconds),
    ),
    row(
        names::SPEED_PERMITTED_KILOMETRES_PER_HOUR,
        "Permitted speed",
        SAFETY,
        "Prepared 72 V",
        Kind::Number("km/h"),
        |l, _| {
            number(
                l.speed_control
                    .and_then(|state| state.permitted_kilometres_per_hour),
            )
        },
    ),
    row(
        names::SPEED_LIMIT_KILOMETRES_PER_HOUR,
        "Speed limit",
        SAFETY,
        "Prepared 72 V",
        Kind::Number("km/h"),
        |l, _| {
            number(
                l.speed_control
                    .and_then(|state| state.limit_kilometres_per_hour),
            )
        },
    ),
    row(
        names::SPEED_TARGET_KILOMETRES_PER_HOUR,
        "Target speed",
        SAFETY,
        "Prepared 72 V",
        Kind::Number("km/h"),
        |l, _| {
            number(
                l.speed_control
                    .and_then(|state| state.target)
                    .map(|target| target.kilometres_per_hour),
            )
        },
    ),
    row(
        names::SPEED_TARGET_DISTANCE,
        "Distance to target",
        SAFETY,
        "Prepared 72 V",
        Kind::Number("m"),
        |l, _| {
            number(
                l.speed_control
                    .and_then(|state| state.target)
                    .map(|target| target.distance),
            )
        },
    ),
    row(
        names::SPEED_CONTROL_AUXILIARY,
        "Auxiliary display",
        SAFETY,
        "Prepared 72 V",
        Kind::Text,
        |l, _| {
            l.speed_control
                .map_or(Value::Missing, |state| text(state.auxiliary_display))
        },
    ),
    row(
        names::SPEED_CONTROL_MAIN,
        "Main display",
        SAFETY,
        "Prepared 72 V",
        Kind::Text,
        |l, _| {
            l.speed_control
                .map_or(Value::Missing, |state| text(state.main_display))
        },
    ),
    row(
        names::SPEED_CONTROL_ALARM,
        "Speed alarm",
        SAFETY,
        "Prepared 72 V",
        Kind::Flag,
        |l, _| {
            l.speed_control
                .map_or(Value::Missing, |state| Value::Flag(state.is_alarm_on))
        },
    ),
    row(
        names::SPEED_CONTROL_BRAKING,
        "Speed control braking",
        SAFETY,
        "Prepared 72 V",
        Kind::Flag,
        |l, _| {
            l.speed_control.map_or(Value::Missing, |state| {
                Value::Flag(state.emergency_cause.is_some())
            })
        },
    ),
    row(
        names::PASS_BUTTON_LAMP,
        "Pass button lamp",
        SAFETY,
        "Prepared 72 V",
        Kind::Lamp,
        |l, _| {
            l.speed_control
                .map_or(Value::Missing, |state| Value::Lamp(state.pass_button_lamp))
        },
    ),
    row(
        names::LEFT_DOORS,
        "Left doors",
        DOORS,
        "Prepared 72 V",
        Kind::Number(""),
        |l, _| Value::Number(l.door_openness[0]),
    ),
    row(
        names::RIGHT_DOORS,
        "Right doors",
        DOORS,
        "Prepared 72 V",
        Kind::Number(""),
        |l, _| Value::Number(l.door_openness[1]),
    ),
    row(
        names::SET_SPEED_KILOMETRES_PER_HOUR,
        "Set speed",
        CAB,
        "",
        Kind::Number("km/h"),
        |l, _| number(l.set_speed_kilometres_per_hour),
    ),
    row(
        names::HEADLIGHTS_LIT,
        "Headlights",
        CAB,
        "Prepared 72 V",
        Kind::Flag,
        |l, p| Value::Flag(l.is_prepared && p.is_on(Control::Headlights)),
    ),
    row(
        names::SALOON_LIT,
        "Saloon lighting",
        CAB,
        "Prepared 72 V",
        Kind::Flag,
        |l, p| Value::Flag(l.is_prepared && p.is_on(Control::BreakerCabLighting)),
    ),
];

pub(crate) fn declare() -> Vec<ValueDeclaration> {
    TABLE
        .iter()
        .map(|row| ValueDeclaration {
            name: row.name.to_owned(),
            title: row.title.to_owned(),
            group: row.group.to_owned(),
            fed_by: row.fed_by.to_owned(),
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

pub(crate) fn publish(links: &Links, positions: &Positions, values: &mut [Value]) {
    for (value, row) in values.iter_mut().zip(TABLE) {
        *value = (row.read)(links, positions);
    }
}
