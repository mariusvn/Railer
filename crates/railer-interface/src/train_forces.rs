//! Forces on each vehicle, opened with F2. Mockup: docs/ui-mockups/driving.html.

use egui::{Align2, Color32, Context, Pos2, Rect, Stroke, Ui, vec2};
use railer_sim::format::vehicle::VehicleEnd;
use railer_sim::train::Reverser;
use railer_train::names::values;

use super::tool_panel::{PANEL_WIDTH, show_tool_panel};
use railer_game::cab::{one_decimal, without_negative_zero};
use railer_play::simulation::Simulation;
use railer_widgets::style::DARK;
use railer_widgets::widgets::{allocate_row, show_text, show_text_within};

const ROW_HEIGHT: f32 = 25.6;
const PADDING: f32 = 8.0;

// Columns, from the left of the panel.
const NAME_RIGHT: f32 = 122.0;
const EFFORT_RIGHT: f32 = 181.0;
const CYLINDER_RIGHT: f32 = 288.0;
const COUPLER_RIGHT: f32 = 390.0;

/// Returns false when the player closed the panel.
pub fn show_train_forces(
    context: &Context,
    top_right: Pos2,
    largest_height: f32,
    simulation: &Simulation,
) -> bool {
    show_tool_panel(
        context,
        "Train forces",
        PANEL_WIDTH,
        top_right,
        largest_height,
        |_, _| {},
        |ui| show_forces(ui, simulation),
    )
}

fn show_forces(ui: &mut Ui, simulation: &Simulation) {
    let Some(train) = simulation.player_train() else {
        return;
    };
    ui.add_space(4.0);
    let header = allocate_row(ui, ROW_HEIGHT);
    let titles = ["Effort, kN", "Cylinder, bar", "Coupler, kN"];
    show_row(ui, header, "Car", titles, DARK.muted);

    let vehicle_count = train.vehicles.len();
    let mut resistance = 0.0;
    let mut gradient = 0.0;
    let mut net_force = 0.0;
    let mut moving_mass = 0.0;
    // Vehicle forces are along the body, the totals along the travel.
    let travel_sign = match train.leading_end() {
        VehicleEnd::Front => 1.0,
        VehicleEnd::Rear => -1.0,
    };
    for (index, (vehicle, name)) in train
        .vehicles
        .iter()
        .zip(simulation.vehicle_names())
        .enumerate()
    {
        let number = |name: &str| vehicle.number(name).unwrap_or(0.0);
        let traction_effort = number(values::TRACTION_EFFORT_NEWTONS);
        let effort =
            one_decimal((traction_effort - number(values::ELECTRIC_BRAKE_EFFORT_NEWTONS)) / 1000.0);
        let cylinder = one_decimal(
            number(values::MOTOR_CYLINDER_BAR).max(number(values::TRAILER_CYLINDER_BAR)),
        );
        // Nothing hangs behind the last one.
        let coupler = if index + 1 < vehicle_count {
            one_decimal(vehicle.rear_coupler_force / 1000.0)
        } else {
            String::new()
        };
        let row = allocate_row(ui, ROW_HEIGHT);
        let name = format!("{}, {name}", index + 1);
        show_row(ui, row, &name, [&effort, &cylinder, &coupler], DARK.text);

        let kilometres_per_hour = vehicle.speed.abs() * 3.6;
        let running = &vehicle.running_resistance;
        if vehicle.speed != 0.0 {
            resistance += vehicle.mass_kilograms / 1000.0
                * (running.constant_per_tonne + running.linear_per_tonne * kilometres_per_hour)
                + running.quadratic * kilometres_per_hour.powi(2);
            net_force -= vehicle.braking_force * vehicle.speed.signum();
        }
        let traction = match train.controls().reverser {
            Reverser::Forward => traction_effort,
            Reverser::Neutral => 0.0,
            Reverser::Reverse => -traction_effort,
        };
        gradient += travel_sign * vehicle.driving_force - traction;
        net_force += vehicle.driving_force;
        moving_mass += vehicle.moving_mass();
    }
    // Brakes hold a train that stands still.
    let acceleration = if train.speed() == 0.0 {
        0.0
    } else {
        travel_sign * net_force / moving_mass
    };

    let line = allocate_row(ui, 17.0);
    ui.painter().hline(
        line.x_range(),
        line.top() + 8.0,
        Stroke::new(1.0, DARK.border),
    );
    for (title, value) in [
        ("Running resistance, kN", one_decimal(-resistance / 1000.0)),
        ("Gradient, kN", one_decimal(gradient / 1000.0)),
        ("Acceleration, m/s²", without_negative_zero(acceleration, 2)),
    ] {
        let row = allocate_row(ui, ROW_HEIGHT);
        let left = row.left_center() + vec2(PADDING, 0.0);
        show_text(ui, left, Align2::LEFT_CENTER, title, DARK.text);
        let right = row.left_center() + vec2(COUPLER_RIGHT, 0.0);
        show_text(ui, right, Align2::RIGHT_CENTER, &value, DARK.text);
    }
    ui.add_space(4.0);
}

fn show_row(ui: &Ui, row: Rect, name: &str, values: [&str; 3], color: Color32) {
    let name_rect = row
        .with_min_x(row.left() + PADDING)
        .with_max_x(row.left() + NAME_RIGHT);
    show_text_within(ui, name_rect, name, color);
    for (value, right) in values
        .into_iter()
        .zip([EFFORT_RIGHT, CYLINDER_RIGHT, COUPLER_RIGHT])
    {
        let position = row.left_center() + vec2(right, 0.0);
        show_text(ui, position, Align2::RIGHT_CENTER, value, color);
    }
}
