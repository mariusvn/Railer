//! The controls of a simple vehicle, and the rules on moving them.

use railer_train::names::{controls, reasons, train_lines as lines};
use railer_train::{Activity, ControlDeclaration, ControlKind, Start, StartState, StepOutput};

use super::{Brake, Controls};

/// Indices in the declaration. The doors come last: not every vehicle has them.
const POWER: usize = 0;
const AIR_BRAKE: usize = 1;
const DIRECTION: usize = 2;
pub(super) const PANTOGRAPH: usize = 3;
pub(super) const LINE_BREAKER: usize = 4;
pub(super) const HEADLIGHTS: usize = 6;
const ACKNOWLEDGE: usize = 9;
const PASS_CLOSED_SIGNAL: usize = 10;
const SAFETY_ISOLATION: usize = 11;
const DOORS_LEFT: usize = 12;
const DOORS_RIGHT: usize = 13;
pub(super) const CONTROL_COUNT: usize = 14;

pub(super) const REASONS: [&str; 9] = [
    reasons::DOORS_MOVING_TRAIN,
    reasons::DIRECTION_MOVING_TRAIN,
    reasons::DOORS_OPEN,
    reasons::BREAKER_OPEN,
    reasons::NO_LINE_VOLTAGE,
    reasons::EMERGENCY_BRAKING,
    reasons::NEUTRAL,
    reasons::STARTING_PANTOGRAPH,
    reasons::STARTING_BREAKER,
];
const DOORS_REFUSAL: usize = 0;
const DIRECTION_REFUSAL: usize = 1;
const PANTOGRAPH_ACTIVITY: usize = 7;
const BREAKER_ACTIVITY: usize = 8;
/// Pantograph, line breaker, headlights.
const START_UP_STEPS: u32 = 3;

/// The orders of the leading cab: line, control, and how far the position is above the order.
const ORDERS: [(&str, usize, f64); 7] = [
    (lines::POWER, POWER, 0.0),
    (lines::DIRECTION, DIRECTION, 1.0),
    (lines::PANTOGRAPH, PANTOGRAPH, 0.0),
    (lines::LINE_BREAKER, LINE_BREAKER, 0.0),
    (lines::HEADLIGHTS, HEADLIGHTS, 0.0),
    (lines::DOORS_LEFT, DOORS_LEFT, 0.0),
    (lines::DOORS_RIGHT, DOORS_RIGHT, 0.0),
];
/// The other lines follow the orders.
pub(super) const EMERGENCY_LINE: usize = ORDERS.len();
pub(super) const DOORS_OPEN_LINE: usize = ORDERS.len() + 1;

/// Metres per second. Doors stay shut above this speed.
const FASTEST_DOOR_OPENING: f64 = 5.0 / 3.6;
/// Metres per second.
const STANDSTILL_SPEED: f64 = 0.1;

pub(super) fn declare_controls(start: &Start, has_doors: bool) -> Vec<ControlDeclaration> {
    let is_ready = start.state == StartState::Ready;
    let ready = |position: f64| if is_ready { position } else { 0.0 };
    let switch = |positions: &[&str]| ControlKind::Switch {
        positions: positions.iter().map(|&name| name.to_owned()).collect(),
    };
    let declare = |name: &str, title: &str, group: &str, kind, start_position| ControlDeclaration {
        name: name.to_owned(),
        title: title.to_owned(),
        group: group.to_owned(),
        fed_by: String::new(),
        kind,
        start_position,
        is_in_cab: name != controls::SAFETY_ISOLATION,
    };
    let lever = ControlKind::Lever {
        lowest: -1.0,
        highest: 1.0,
    };
    let mut list = vec![
        declare(controls::POWER, "Power", "Cab", lever, 0.0),
        declare(
            controls::AIR_BRAKE,
            "Air brake",
            "Brakes",
            switch(&["release", "hold", "apply", "emergency"]),
            f64::from(start.is_service_brake_applied),
        ),
        declare(
            controls::DIRECTION,
            "Direction",
            "Cab",
            switch(&["reverse", "neutral", "forward"]),
            if is_ready { 2.0 } else { 1.0 },
        ),
        declare(
            controls::PANTOGRAPH,
            "Pantograph",
            "Electricity",
            switch(&["lowered", "raised"]),
            ready(1.0),
        ),
        declare(
            controls::LINE_BREAKER,
            "Line breaker",
            "Electricity",
            switch(&["open", "closed"]),
            ready(1.0),
        ),
        declare(
            controls::HORN,
            "Horn",
            "Cab",
            switch(&["off", "low", "high"]),
            0.0,
        ),
        declare(
            controls::HEADLIGHTS,
            "Headlights",
            "Cab",
            switch(&["off", "on"]),
            ready(1.0),
        ),
        declare(
            controls::WIPERS,
            "Wipers",
            "Cab",
            switch(&["off", "slow", "fast"]),
            0.0,
        ),
        declare(
            controls::CAB_LIGHT,
            "Cab light",
            "Cab",
            switch(&["off", "on"]),
            0.0,
        ),
        declare(
            controls::ACKNOWLEDGE,
            "Acknowledge",
            "Safety",
            ControlKind::Button,
            0.0,
        ),
        declare(
            controls::PASS_CLOSED_SIGNAL,
            "Pass closed signal",
            "Safety",
            ControlKind::Button,
            0.0,
        ),
        declare(
            controls::SAFETY_ISOLATION,
            "Safety systems",
            "Safety",
            switch(&["in service", "isolated"]),
            0.0,
        ),
    ];
    if has_doors {
        for (name, title) in [
            (controls::DOORS_LEFT, "Left doors"),
            (controls::DOORS_RIGHT, "Right doors"),
        ] {
            list.push(declare(
                name,
                title,
                "Doors",
                switch(&["closed", "open"]),
                0.0,
            ));
        }
    }
    list
}

pub(super) fn declare_lines() -> Vec<String> {
    ORDERS
        .iter()
        .map(|&(line, ..)| line)
        .chain([lines::EMERGENCY, lines::DOORS_OPEN])
        .map(str::to_owned)
        .collect()
}

pub(super) fn publish_orders(positions: &[f64; CONTROL_COUNT], published: &mut [f64]) {
    for (order, (_, control, offset)) in published.iter_mut().zip(ORDERS) {
        *order = positions[control] - offset;
    }
}

/// Takes the orders of the leading cab, without its refusals: that cab gave them.
pub(super) fn follow(
    positions: &mut [f64; CONTROL_COUNT],
    received: &[f64],
    declared_controls: usize,
    output: &mut StepOutput,
) {
    for (&order, (_, control, offset)) in received.iter().zip(ORDERS) {
        if control >= declared_controls {
            continue;
        }
        // Another kind of train may send anything.
        let position = match control {
            POWER => order.clamp(-1.0, 1.0),
            DIRECTION => (order + offset).round().clamp(0.0, 2.0),
            _ => order.round().clamp(0.0, 1.0),
        };
        if position != positions[control] {
            positions[control] = position;
            output.moved_controls.push((control, position));
        }
    }
}

/// The easy start of a cold train. False once it is done, or given up.
pub(super) fn start_up(
    previous: &[f64; CONTROL_COUNT],
    positions: &mut [f64; CONTROL_COUNT],
    pantograph_height: f64,
    output: &mut StepOutput,
) -> bool {
    let at_step = |reason, step| {
        Some(Activity {
            reason,
            step,
            step_count: START_UP_STEPS,
        })
    };
    let (control, activity) = if positions[PANTOGRAPH] < previous[PANTOGRAPH] {
        // The player lowered the pantograph.
        (None, None)
    } else if positions[PANTOGRAPH] == 0.0 {
        (Some(PANTOGRAPH), at_step(PANTOGRAPH_ACTIVITY, 1))
    } else if pantograph_height < 1.0 {
        (None, at_step(PANTOGRAPH_ACTIVITY, 1))
    } else if positions[LINE_BREAKER] == 0.0 {
        (Some(LINE_BREAKER), at_step(BREAKER_ACTIVITY, 2))
    } else if positions[HEADLIGHTS] == 0.0 {
        (Some(HEADLIGHTS), at_step(BREAKER_ACTIVITY, 3))
    } else {
        (None, None)
    };
    if let Some(control) = control {
        positions[control] = 1.0;
        output.moved_controls.push((control, 1.0));
    }
    output.activity = activity;
    activity.is_some()
}

/// Refuses and follows up the changes since the previous step.
pub(super) fn apply(
    previous: &[f64; CONTROL_COUNT],
    positions: &mut [f64; CONTROL_COUNT],
    speed: f64,
    is_easy: bool,
    output: &mut StepOutput,
) {
    let mut move_control = |positions: &mut [f64; CONTROL_COUNT], control: usize, position| {
        positions[control] = position;
        output.moved_controls.push((control, position));
    };
    let mut refusal = None;
    for door in [DOORS_LEFT, DOORS_RIGHT] {
        if positions[door] > previous[door] && speed.abs() > FASTEST_DOOR_OPENING {
            move_control(positions, door, previous[door]);
            refusal = Some(DOORS_REFUSAL);
        }
    }
    if positions[DIRECTION] != previous[DIRECTION] && speed.abs() > STANDSTILL_SPEED {
        move_control(positions, DIRECTION, previous[DIRECTION]);
        refusal = Some(DIRECTION_REFUSAL);
    }
    // Otherwise the train would pull again as soon as the brake is released.
    let is_emergency_new = positions[AIR_BRAKE] == 3.0 && previous[AIR_BRAKE] != 3.0;
    if is_emergency_new && positions[POWER] != 0.0 {
        move_control(positions, POWER, 0.0);
    }
    // The line breaker follows the pantograph, unless it was moved in the same step.
    if is_easy
        && positions[PANTOGRAPH] != previous[PANTOGRAPH]
        && positions[LINE_BREAKER] == previous[LINE_BREAKER]
        && positions[LINE_BREAKER] != positions[PANTOGRAPH]
    {
        move_control(positions, LINE_BREAKER, positions[PANTOGRAPH]);
    }
    output.refusal = refusal;
}

pub(super) fn read_controls(positions: &[f64; CONTROL_COUNT]) -> Controls {
    let is_on = |control: usize| positions[control] == 1.0;
    Controls {
        power: positions[POWER],
        brake: match positions[AIR_BRAKE] as u8 {
            0 => Brake::Release,
            1 => Brake::Hold,
            2 => Brake::Apply,
            _ => Brake::Emergency,
        },
        direction: positions[DIRECTION] - 1.0,
        pantograph_raised: is_on(PANTOGRAPH),
        line_breaker_closed: is_on(LINE_BREAKER),
        acknowledge: is_on(ACKNOWLEDGE),
        pass_closed_signal: is_on(PASS_CLOSED_SIGNAL),
        is_safety_isolated: is_on(SAFETY_ISOLATION),
    }
}

/// Left, then right.
pub(super) fn asked_open_doors(positions: &[f64; CONTROL_COUNT]) -> [bool; 2] {
    [positions[DOORS_LEFT] == 1.0, positions[DOORS_RIGHT] == 1.0]
}

#[cfg(test)]
mod tests {
    use railer_train::VehicleDeclaration;

    use super::*;

    fn applied(
        previous: [f64; CONTROL_COUNT],
        mut positions: [f64; CONTROL_COUNT],
        speed: f64,
    ) -> ([f64; CONTROL_COUNT], Option<usize>) {
        let mut output = StepOutput::new(&VehicleDeclaration::default());
        apply(&previous, &mut positions, speed, true, &mut output);
        (positions, output.refusal)
    }

    #[test]
    fn doors_and_direction_are_refused_while_moving() {
        let previous = [0.0; CONTROL_COUNT];
        for (control, refusal) in [(DOORS_LEFT, DOORS_REFUSAL), (DIRECTION, DIRECTION_REFUSAL)] {
            let mut positions = previous;
            positions[control] = 1.0;
            assert_eq!(
                applied(previous, positions, 10.0),
                (previous, Some(refusal))
            );
            assert_eq!(applied(previous, positions, 0.0), (positions, None));
        }
    }

    #[test]
    fn emergency_cuts_the_power_and_the_breaker_follows_the_pantograph() {
        let mut previous = [0.0; CONTROL_COUNT];
        previous[POWER] = 0.5;
        let mut positions = previous;
        positions[AIR_BRAKE] = 3.0;
        positions[PANTOGRAPH] = 1.0;
        let (positions, _) = applied(previous, positions, 0.0);
        assert_eq!((positions[POWER], positions[LINE_BREAKER]), (0.0, 1.0));
    }
}
