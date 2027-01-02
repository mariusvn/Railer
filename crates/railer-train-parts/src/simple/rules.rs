//! The controls of a simple vehicle, and the rules on moving them.

use std::ops::Index;

use railer_train::names::{controls, reasons, train_lines as lines};
use railer_train::{
    Activity, ControlDeclaration, ControlKind, Handling, Start, StartState, StepOutput,
};

use super::{Brake, Controls, EquipmentSettings, SimpleVehicleSettings};

/// Every control that a simple vehicle may have. Each one only declares those of its equipment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Control {
    Power,
    AirBrake,
    Direction,
    Pantograph,
    LineBreaker,
    Horn,
    Headlights,
    Wipers,
    CabLight,
    Acknowledge,
    PassClosedSignal,
    SafetyIsolation,
    DoorsLeft,
    DoorsRight,
    DirectBrake,
    BrakePosition,
    QuickFilling,
    Overcharge,
    BrakeValveNeutral,
    ElectropneumaticBrake,
    Sanding,
    SandingCancel,
    SetSpeed,
    FieldWeakening,
    SeriesStart,
    Gear,
    Battery,
    LineBreakerClose,
    Compressor,
    Vigilance,
    IsolateVigilance,
    VigilanceTest,
    EngineStart,
    EngineStop,
    FuelPump,
    TrainDataSpeed1,
    TrainDataSpeed2,
    TrainDataLength,
    TrainDataDeceleration1,
    TrainDataDeceleration2,
    TrainDataDeceleration3,
    TrainDataClass,
    /// Last: see `Positions`.
    TrainDataValidate,
}

pub(super) const TRAIN_DATA_DIGITS: [Control; 6] = [
    Control::TrainDataSpeed1,
    Control::TrainDataSpeed2,
    Control::TrainDataLength,
    Control::TrainDataDeceleration1,
    Control::TrainDataDeceleration2,
    Control::TrainDataDeceleration3,
];

const CONTROL_COUNT: usize = Control::TrainDataValidate as usize + 1;

/// Of every control, 0 for those that the vehicle does not have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Positions([f64; CONTROL_COUNT]);

impl Default for Positions {
    fn default() -> Self {
        Self([0.0; CONTROL_COUNT])
    }
}

impl Index<Control> for Positions {
    type Output = f64;

    fn index(&self, control: Control) -> &f64 {
        &self.0[control as usize]
    }
}

impl Positions {
    pub fn is_on(&self, control: Control) -> bool {
        self[control] == 1.0
    }

    pub fn set(&mut self, control: Control, position: f64) {
        self.0[control as usize] = position;
    }

    pub fn to_saved(self) -> Vec<f64> {
        self.0.to_vec()
    }

    pub fn from_saved(saved: &[f64]) -> Option<Self> {
        saved.try_into().ok().map(Self)
    }
}

pub(super) const REASONS: [&str; 16] = [
    reasons::DOORS_MOVING_TRAIN,
    reasons::DIRECTION_MOVING_TRAIN,
    reasons::GEAR_LOCKED,
    reasons::DOORS_OPEN,
    reasons::BATTERY_OFF,
    reasons::BREAKER_OPEN,
    reasons::NO_LINE_VOLTAGE,
    reasons::ENGINE_STOPPED,
    reasons::EMERGENCY_BRAKING,
    reasons::NEUTRAL,
    reasons::TOO_FAST_FOR_GEAR,
    reasons::RESISTORS_HOT,
    reasons::STARTING_BATTERY,
    reasons::STARTING_PANTOGRAPH,
    reasons::STARTING_BREAKER,
    reasons::STARTING_ENGINE,
];

fn reason_index(reason: &str) -> Option<usize> {
    REASONS.iter().position(|&other| other == reason)
}

/// The orders of the leading cab: line, control, and how far the position is above the order.
const ORDERS: [(&str, Control, f64); 7] = [
    (lines::POWER, Control::Power, 0.0),
    (lines::DIRECTION, Control::Direction, 1.0),
    (lines::PANTOGRAPH, Control::Pantograph, 0.0),
    (lines::LINE_BREAKER, Control::LineBreaker, 0.0),
    (lines::HEADLIGHTS, Control::Headlights, 0.0),
    (lines::DOORS_LEFT, Control::DoorsLeft, 0.0),
    (lines::DOORS_RIGHT, Control::DoorsRight, 0.0),
];
/// The other lines follow the orders.
pub(super) const EMERGENCY_LINE: usize = ORDERS.len();
pub(super) const DOORS_OPEN_LINE: usize = ORDERS.len() + 1;
pub(super) const ELECTROPNEUMATIC_LINE: usize = ORDERS.len() + 2;

/// Metres per second. Doors stay shut above this speed.
const FASTEST_DOOR_OPENING: f64 = 5.0 / 3.6;
/// Metres per second.
const STANDSTILL_SPEED: f64 = 0.1;

/// What the vehicle has, as far as its controls and its start depend on it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Fittings {
    pub has_doors: bool,
    pub has_pantograph: bool,
    pub has_diesel: bool,
    /// Of any kind.
    pub has_traction: bool,
    pub has_electric_brake: bool,
    pub has_air_brake: bool,
    pub has_direct_brake: bool,
    pub has_freight_position: bool,
    /// The electropneumatic brake works the brake pipe from here too.
    pub has_electropneumatic_valve: bool,
    /// Its brake valve can work the valves along the train.
    pub orders_electropneumatic_brake: bool,
    pub has_sanding: bool,
    pub fastest_set_speed: Option<f64>,
    pub field_notches: u32,
    pub has_series_start: bool,
    pub has_gears: bool,
    pub has_cold_start: bool,
    pub has_vigilance: bool,
    pub has_data_panel: bool,
    /// The handle of the brake valve stays where it is put, instead of springing back to hold.
    pub has_staying_handle: bool,
}

impl Fittings {
    pub fn of(settings: &SimpleVehicleSettings) -> Self {
        let mut fittings = Self {
            has_doors: settings.doors.is_some(),
            ..Self::default()
        };
        for equipment in settings.equipment {
            match equipment {
                EquipmentSettings::Pantograph(_) => fittings.has_pantograph = true,
                EquipmentSettings::ElectricTraction(traction) => {
                    fittings.has_traction = true;
                    fittings.has_electric_brake = traction.electric_brake.is_some();
                }
                EquipmentSettings::DieselTraction(_) => {
                    fittings.has_traction = true;
                    fittings.has_diesel = true;
                }
                EquipmentSettings::ResistorTraction(traction) => {
                    fittings.has_traction = true;
                    fittings.has_electric_brake = traction.brake.is_some();
                    fittings.field_notches = traction.field_notches;
                    fittings.has_series_start = traction.has_series_start;
                    fittings.has_gears = traction.freight_gear.is_some();
                }
                EquipmentSettings::AirBrake(brake) => {
                    fittings.has_air_brake = true;
                    fittings.has_direct_brake = brake.direct_brake.is_some();
                    fittings.has_freight_position = brake.freight_position.is_some();
                    fittings.has_electropneumatic_valve = brake.has_electropneumatic_valve;
                }
                EquipmentSettings::BrakeValve(valve) => {
                    fittings.orders_electropneumatic_brake = valve.orders_electropneumatic_brake;
                    fittings.has_staying_handle = valve.has_staying_handle;
                }
                EquipmentSettings::Sanding(_) => fittings.has_sanding = true,
                EquipmentSettings::SetSpeed(set_speed) => {
                    fittings.fastest_set_speed = Some(set_speed.maximum_kilometres_per_hour);
                }
                EquipmentSettings::ColdStart(_) => fittings.has_cold_start = true,
                EquipmentSettings::Vigilance(_) => fittings.has_vigilance = true,
                EquipmentSettings::SpeedControl(speed_control) => {
                    fittings.has_data_panel = speed_control.has_data_panel;
                }
                EquipmentSettings::TrackBrake(_)
                | EquipmentSettings::Compressor(_)
                | EquipmentSettings::SignalRepetition(_) => {}
            }
        }
        fittings
    }
}

fn switch(positions: &[&str]) -> ControlKind {
    ControlKind::Switch {
        positions: positions.iter().map(|&name| name.to_owned()).collect(),
    }
}

/// In the order of the declaration.
pub(super) fn declare_controls(
    start: &Start,
    fittings: &Fittings,
) -> Vec<(Control, ControlDeclaration)> {
    let is_ready = start.state == StartState::Ready;
    let ready = f64::from(is_ready);
    let off_on = || switch(&["off", "on"]);
    let digit = || switch(&["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]);
    let button = ControlKind::Button;
    let mut list = Vec::new();
    let mut declare = |control: Control, name: &str, title: &str, group: &str, kind, position| {
        list.push((
            control,
            ControlDeclaration {
                name: name.to_owned(),
                title: title.to_owned(),
                group: group.to_owned(),
                fed_by: String::new(),
                kind,
                start_position: position,
                is_in_cab: !matches!(
                    control,
                    Control::SafetyIsolation
                        | Control::IsolateVigilance
                        | Control::BrakePosition
                        | Control::Gear
                ),
            },
        ));
    };
    declare(
        Control::Power,
        controls::POWER,
        "Power",
        "Cab",
        ControlKind::Lever {
            lowest: -1.0,
            highest: 1.0,
        },
        0.0,
    );
    declare(
        Control::AirBrake,
        controls::AIR_BRAKE,
        "Air brake",
        "Brakes",
        if fittings.has_staying_handle {
            switch(&["running", "neutral", "service", "emergency"])
        } else {
            switch(&["release", "hold", "apply", "emergency"])
        },
        f64::from(start.is_service_brake_applied),
    );
    declare(
        Control::Direction,
        controls::DIRECTION,
        "Direction",
        "Cab",
        switch(&["reverse", "neutral", "forward"]),
        1.0 + ready,
    );
    declare(
        Control::Pantograph,
        controls::PANTOGRAPH,
        "Pantograph",
        "Electricity",
        switch(&["lowered", "raised"]),
        ready,
    );
    declare(
        Control::LineBreaker,
        controls::LINE_BREAKER,
        "Line breaker",
        "Electricity",
        switch(&["open", "closed"]),
        ready,
    );
    declare(
        Control::Horn,
        controls::HORN,
        "Horn",
        "Cab",
        switch(&["off", "low", "high"]),
        0.0,
    );
    declare(
        Control::Headlights,
        controls::HEADLIGHTS,
        "Headlights",
        "Cab",
        off_on(),
        ready,
    );
    declare(
        Control::Wipers,
        controls::WIPERS,
        "Wipers",
        "Cab",
        switch(&["off", "slow", "fast"]),
        0.0,
    );
    declare(
        Control::CabLight,
        controls::CAB_LIGHT,
        "Cab light",
        "Cab",
        off_on(),
        0.0,
    );
    declare(
        Control::Acknowledge,
        controls::ACKNOWLEDGE,
        "Acknowledge",
        "Safety",
        button.clone(),
        0.0,
    );
    declare(
        Control::PassClosedSignal,
        controls::PASS_CLOSED_SIGNAL,
        "Pass closed signal",
        "Safety",
        button.clone(),
        0.0,
    );
    declare(
        Control::SafetyIsolation,
        controls::SAFETY_ISOLATION,
        "Safety systems",
        "Safety",
        switch(&["in service", "isolated"]),
        0.0,
    );
    // A locomotive opens those of the coaches behind it.
    if fittings.has_doors || fittings.has_traction {
        for (control, name, title) in [
            (Control::DoorsLeft, controls::DOORS_LEFT, "Left doors"),
            (Control::DoorsRight, controls::DOORS_RIGHT, "Right doors"),
        ] {
            declare(
                control,
                name,
                title,
                "Doors",
                switch(&["closed", "open"]),
                0.0,
            );
        }
    }
    if fittings.has_direct_brake {
        declare(
            Control::DirectBrake,
            controls::DIRECT_BRAKE,
            "Direct brake",
            "Brakes",
            ControlKind::Lever {
                lowest: 0.0,
                highest: 1.0,
            },
            0.0,
        );
    }
    if fittings.has_freight_position {
        declare(
            Control::BrakePosition,
            controls::BRAKE_POSITION,
            "Brake position",
            "Brakes",
            switch(&["passenger", "freight"]),
            0.0,
        );
    }
    if fittings.has_traction && fittings.has_air_brake {
        for (control, name, title, kind) in [
            (
                Control::QuickFilling,
                controls::QUICK_FILLING,
                "Quick filling",
                button.clone(),
            ),
            (
                Control::Overcharge,
                controls::OVERCHARGE,
                "Overcharge",
                button.clone(),
            ),
            (
                Control::BrakeValveNeutral,
                controls::BRAKE_VALVE_NEUTRAL,
                "Brake valve",
                switch(&["in service", "neutral"]),
            ),
        ] {
            declare(control, name, title, "Brakes", kind, 0.0);
        }
    }
    if fittings.orders_electropneumatic_brake {
        declare(
            Control::ElectropneumaticBrake,
            controls::ELECTROPNEUMATIC_BRAKE,
            "Electropneumatic brake",
            "Brakes",
            switch(&["isolated", "in service"]),
            1.0,
        );
    }
    if fittings.has_sanding {
        for (control, name, title) in [
            (Control::Sanding, controls::SANDING, "Sanding"),
            (
                Control::SandingCancel,
                controls::SANDING_CANCEL,
                "Stop the automatic sand",
            ),
        ] {
            declare(control, name, title, "Brakes", button.clone(), 0.0);
        }
    }
    if let Some(fastest) = fittings.fastest_set_speed {
        declare(
            Control::SetSpeed,
            controls::SET_SPEED,
            "Set speed",
            "Cab",
            ControlKind::Lever {
                lowest: 0.0,
                highest: fastest,
            },
            0.0,
        );
    }
    if fittings.field_notches > 0 {
        let names: Vec<String> = (0..=fittings.field_notches)
            .map(|notch| notch.to_string())
            .collect();
        declare(
            Control::FieldWeakening,
            controls::FIELD_WEAKENING,
            "Field weakening",
            "Electricity",
            ControlKind::Switch { positions: names },
            0.0,
        );
    }
    if fittings.has_series_start {
        declare(
            Control::SeriesStart,
            controls::SERIES_START,
            "Series start",
            "Electricity",
            off_on(),
            0.0,
        );
    }
    if fittings.has_gears {
        declare(
            Control::Gear,
            controls::GEAR,
            "Gear",
            "Electricity",
            switch(&["passenger", "freight"]),
            0.0,
        );
    }
    if fittings.has_cold_start {
        declare(
            Control::Battery,
            controls::BATTERY,
            "Battery",
            "Electricity",
            off_on(),
            ready,
        );
        declare(
            Control::LineBreakerClose,
            controls::LINE_BREAKER_CLOSE,
            "Line breaker close button",
            "Electricity",
            button.clone(),
            0.0,
        );
        declare(
            Control::Compressor,
            controls::COMPRESSOR,
            "Compressor",
            "Air",
            switch(&["off", "automatic", "direct"]),
            ready,
        );
    }
    if fittings.has_vigilance {
        declare(
            Control::Vigilance,
            controls::VIGILANCE,
            "VACMA pedal",
            "Safety",
            button.clone(),
            0.0,
        );
        // As on the Z 27500: for the players who ask for it.
        declare(
            Control::IsolateVigilance,
            controls::ISOLATE_VIGILANCE,
            "VACMA isolating switch",
            "Safety",
            switch(&["in service", "isolated"]),
            1.0,
        );
        declare(
            Control::VigilanceTest,
            controls::VIGILANCE_TEST,
            "VACMA test",
            "Safety",
            button.clone(),
            0.0,
        );
    }
    if fittings.has_diesel {
        declare(
            Control::EngineStart,
            controls::ENGINE_START,
            "Start the engine",
            "Engine",
            button.clone(),
            0.0,
        );
        declare(
            Control::EngineStop,
            controls::ENGINE_STOP,
            "Stop the engine",
            "Engine",
            button.clone(),
            0.0,
        );
        declare(
            Control::FuelPump,
            controls::FUEL_PUMP,
            "Fuel pump",
            "Engine",
            off_on(),
            ready,
        );
    }
    if fittings.has_data_panel {
        for (index, (control, title)) in TRAIN_DATA_DIGITS
            .into_iter()
            .zip([
                "Train data, speed 1",
                "Train data, speed 2",
                "Train data, length",
                "Train data, deceleration 1",
                "Train data, deceleration 2",
                "Train data, deceleration 3",
            ])
            .enumerate()
        {
            let name = controls::TRAIN_DATA_DIGITS[index];
            declare(control, name, title, "Safety", digit(), 0.0);
        }
        declare(
            Control::TrainDataClass,
            controls::TRAIN_DATA_CLASS,
            "Train data, class",
            "Safety",
            switch(&["passengers", "express freight", "freight"]),
            0.0,
        );
        declare(
            Control::TrainDataValidate,
            controls::TRAIN_DATA_VALIDATE,
            "Validate the train data",
            "Safety",
            button,
            0.0,
        );
    }
    list
}

pub(super) fn declare_lines() -> Vec<String> {
    ORDERS
        .iter()
        .map(|&(line, ..)| line)
        .chain([
            lines::EMERGENCY,
            lines::DOORS_OPEN,
            lines::ELECTROPNEUMATIC_BAR,
        ])
        .map(str::to_owned)
        .collect()
}

/// `power` is the one that the train follows, which the set speed may choose.
pub(super) fn publish_orders(positions: &Positions, power: f64, published: &mut [f64]) {
    for (order, (_, control, offset)) in published.iter_mut().zip(ORDERS) {
        *order = match control {
            Control::Power => power,
            _ => positions[control] - offset,
        };
    }
}

/// The controls of this vehicle as they are during a step. What it moves by itself is reported.
pub(super) struct Desk<'a> {
    /// In the order of the declaration.
    pub declared: &'a [Control],
    pub positions: Positions,
    pub output: &'a mut StepOutput,
}

impl Desk<'_> {
    /// Nothing happens for a control that the vehicle does not have, or that is already there.
    pub fn move_control(&mut self, control: Control, position: f64) {
        let Some(index) = self.declared.iter().position(|&other| other == control) else {
            return;
        };
        if self.positions[control] != position {
            self.positions.set(control, position);
            self.output.moved_controls.push((index, position));
        }
    }

    /// Takes the orders of the leading cab, without its refusals: that cab gave them.
    pub fn follow(&mut self, received: &[f64]) {
        for (&order, (_, control, offset)) in received.iter().zip(ORDERS) {
            // Another kind of train may send anything.
            let position = match control {
                Control::Power => order.clamp(-1.0, 1.0),
                Control::Direction => (order + offset).round().clamp(0.0, 2.0),
                _ => order.round().clamp(0.0, 1.0),
            };
            self.move_control(control, position);
        }
        // A cold locomotive behind another one wakes up with it.
        if self.positions.is_on(Control::Pantograph) {
            for control in [Control::Battery, Control::Compressor, Control::FuelPump] {
                if self.positions[control] == 0.0 {
                    self.move_control(control, 1.0);
                }
            }
        }
    }

    /// Refuses and follows up the changes since the previous step.
    pub fn apply(&mut self, previous: &Positions, speed: f64, is_easy: bool) {
        for door in [Control::DoorsLeft, Control::DoorsRight] {
            if self.positions[door] > previous[door] && speed.abs() > FASTEST_DOOR_OPENING {
                self.refuse(door, previous, reasons::DOORS_MOVING_TRAIN);
            }
        }
        let is_moving = speed.abs() > STANDSTILL_SPEED;
        if self.positions[Control::Direction] != previous[Control::Direction] && is_moving {
            self.refuse(
                Control::Direction,
                previous,
                reasons::DIRECTION_MOVING_TRAIN,
            );
        }
        if self.positions[Control::Gear] != previous[Control::Gear]
            && (is_moving || self.positions.is_on(Control::LineBreaker))
        {
            self.refuse(Control::Gear, previous, reasons::GEAR_LOCKED);
        }
        // Otherwise the train would pull again as soon as the brake is released.
        let is_emergency = |positions: &Positions| positions[Control::AirBrake] == 3.0;
        if is_emergency(&self.positions) && !is_emergency(previous) {
            self.move_control(Control::Power, 0.0);
        }
        // The line breaker follows the pantograph, unless it was moved in the same step.
        let pantograph = self.positions[Control::Pantograph];
        if is_easy
            && pantograph != previous[Control::Pantograph]
            && self.positions[Control::LineBreaker] == previous[Control::LineBreaker]
        {
            self.move_control(Control::LineBreaker, pantograph);
        }
    }

    fn refuse(&mut self, control: Control, previous: &Positions, reason: &str) {
        self.move_control(control, previous[control]);
        self.output.refusal = reason_index(reason);
    }

    /// The easy start of a cold train. False once it is done, or given up.
    pub fn start_up(
        &mut self,
        previous: &Positions,
        fittings: &Fittings,
        pantograph_height: f64,
        is_engine_running: bool,
    ) -> bool {
        let is_on = |control| self.positions.is_on(control);
        // Control, what the player is told, and whether it is done.
        let mut steps = Vec::new();
        if fittings.has_cold_start {
            steps.push((
                Control::Battery,
                reasons::STARTING_BATTERY,
                is_on(Control::Battery),
            ));
            steps.push((
                Control::Compressor,
                reasons::STARTING_BATTERY,
                self.positions[Control::Compressor] > 0.0,
            ));
        }
        if fittings.has_pantograph {
            steps.push((
                Control::Pantograph,
                reasons::STARTING_PANTOGRAPH,
                is_on(Control::Pantograph) && pantograph_height >= 1.0,
            ));
            steps.push((
                Control::LineBreaker,
                reasons::STARTING_BREAKER,
                is_on(Control::LineBreaker),
            ));
        }
        if fittings.has_diesel {
            steps.push((
                Control::FuelPump,
                reasons::STARTING_ENGINE,
                is_on(Control::FuelPump),
            ));
            steps.push((
                Control::EngineStart,
                reasons::STARTING_ENGINE,
                is_engine_running,
            ));
        }
        let last_reason = steps
            .last()
            .map_or(reasons::STARTING_BREAKER, |step| step.1);
        steps.push((Control::Headlights, last_reason, is_on(Control::Headlights)));

        // The player took back one of the steps.
        let is_given_up = steps.iter().any(|&(control, ..)| {
            control != Control::EngineStart && self.positions[control] < previous[control]
        });
        let next = steps.iter().position(|&(.., is_done)| !is_done);
        self.output.activity = next.filter(|_| !is_given_up).and_then(|index| {
            let (control, reason, _) = steps[index];
            self.move_control(control, 1.0);
            Some(Activity {
                reason: reason_index(reason)?,
                step: index as u32 + 1,
                step_count: steps.len() as u32,
            })
        });
        if is_engine_running || is_given_up {
            self.move_control(Control::EngineStart, 0.0);
        }
        self.output.activity.is_some()
    }
}

pub(super) fn read_controls(
    positions: &Positions,
    handling: Handling,
    is_leading: bool,
) -> Controls {
    Controls {
        power: positions[Control::Power],
        brake: match positions[Control::AirBrake] as u8 {
            0 => Brake::Release,
            1 => Brake::Hold,
            2 => Brake::Apply,
            _ => Brake::Emergency,
        },
        direction: positions[Control::Direction] - 1.0,
        pantograph_raised: positions.is_on(Control::Pantograph),
        line_breaker_closed: positions.is_on(Control::LineBreaker),
        acknowledge: positions.is_on(Control::Acknowledge),
        pass_closed_signal: positions.is_on(Control::PassClosedSignal),
        is_safety_isolated: positions.is_on(Control::SafetyIsolation),
        is_easy: handling == Handling::Easy,
        is_leading,
        positions: *positions,
    }
}

/// Left, then right.
pub(super) fn asked_open_doors(positions: &Positions) -> [bool; 2] {
    [
        positions.is_on(Control::DoorsLeft),
        positions.is_on(Control::DoorsRight),
    ]
}

#[cfg(test)]
mod tests {
    use railer_train::VehicleDeclaration;

    use super::*;

    const DECLARED: [Control; 6] = [
        Control::Power,
        Control::AirBrake,
        Control::Direction,
        Control::Pantograph,
        Control::LineBreaker,
        Control::DoorsLeft,
    ];

    fn applied(
        previous: &Positions,
        positions: Positions,
        speed: f64,
    ) -> (Positions, Option<usize>) {
        let mut output = StepOutput::new(&VehicleDeclaration::default());
        let mut desk = Desk {
            declared: &DECLARED,
            positions,
            output: &mut output,
        };
        desk.apply(previous, speed, true);
        (desk.positions, output.refusal)
    }

    #[test]
    fn doors_and_direction_are_refused_while_moving() {
        let previous = Positions::default();
        for (control, reason) in [
            (Control::DoorsLeft, reasons::DOORS_MOVING_TRAIN),
            (Control::Direction, reasons::DIRECTION_MOVING_TRAIN),
        ] {
            let mut positions = previous;
            positions.set(control, 1.0);
            assert_eq!(
                applied(&previous, positions, 10.0),
                (previous, reason_index(reason))
            );
            assert_eq!(applied(&previous, positions, 0.0), (positions, None));
        }
    }

    #[test]
    fn emergency_cuts_the_power_and_the_breaker_follows_the_pantograph() {
        let mut previous = Positions::default();
        previous.set(Control::Power, 0.5);
        let mut positions = previous;
        positions.set(Control::AirBrake, 3.0);
        positions.set(Control::Pantograph, 1.0);
        let (positions, _) = applied(&previous, positions, 0.0);
        assert_eq!(
            (positions[Control::Power], positions[Control::LineBreaker]),
            (0.0, 1.0)
        );
    }
}
