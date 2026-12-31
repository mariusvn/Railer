//! Speed, controls, state of the train and line ahead, opened with F1. Mockup:
//! docs/ui-mockups/driving.html.

use std::ops::RangeInclusive;

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, Ui, pos2, vec2};
use railer_sim::format::track::Side;
use railer_sim::track::{PathPlatform, PathSection};
use railer_sim::train::{BrakeHandle, DoorState, Reverser, Train};
use railer_sim::trip::Trip;
use railer_train::names::pipes::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use railer_train::names::{controls as control_names, values};

use super::signals::{aspect_order, aspect_title, find_signal, has_signals, show_signal_target};
use railer_game::cab::{one_decimal, without_negative_zero};
use railer_play::running_ahead::RunningAhead;
use railer_play::simulation::{CHOSEN_POINT, Simulation};
use railer_widgets::style::{DARK, heading_font, text_font};
use railer_widgets::widgets::{
    show_field_frame, show_paragraph, show_paragraph_in, show_text, show_text_in, text_width,
};

/// Without the space for the line ahead beside the rest, it goes below.
const NARROW_WIDTH: f32 = 1240.0;
const NARROW_WIDTH_WITH_SIGNALS: f32 = 1650.0;
const WIDE_HEIGHT: f32 = 167.0;
const NARROW_TOP_HEIGHT: f32 = 141.0;

const SPEED_WIDTH: f32 = 176.0;
const SIGNAL_WIDTH: f32 = 300.0;
const SPEED_CONTROL_WIDTH: f32 = 210.0;
const LEVERS_WIDTH: f32 = 250.0;
const STATES_WIDTH: f32 = 370.0;
/// Narrower, its two columns would run into each other.
const SMALLEST_STATES_WIDTH: f32 = 320.0;
const PADDING_X: f32 = 14.0;
const PADDING_Y: f32 = 8.0;
const LINE_HEIGHT: f32 = 19.6;
/// On both sides together, for the labels of the line ahead.
const LABEL_PADDING: f32 = 8.0;

const SPEED_SIZE: f32 = 60.0;
const LIMIT_SIZE: f32 = 18.0;
/// Three digits: the unit after them never moves.
const SPEED_VALUE_WIDTH: f32 = 99.0;
const LEVER_HEIGHT: f32 = 59.2;
const TARGET_WIDTH: f32 = 68.0;
const TARGET_STEP: f32 = 18.0;
const SIGNAL_DISTANCE_SIZE: f32 = 26.0;
/// Share of the scale of the air brake for a full service braking. The rest is the emergency.
const FULL_SERVICE_SHARE: f64 = 0.8;

/// Kilometres. A shorter trip gets a larger scale, chosen once so that nothing jumps.
const LONGEST_VIEW: f64 = 6.0;
/// Of the curve of the speed to come.
const PREDICTION: Color32 = Color32::from_rgb(0xf0, 0x7d, 0x28);
/// Kilometres per hour, at the top of the lane of limits.
const HIGHEST_LIMIT: f64 = 160.0;
/// Metres. The same for every trip, so that equal gradients look equally steep.
const SMALLEST_HEIGHT_RANGE: f64 = 12.0;

// Lanes of the line ahead, from its top: position and height.
const POINTS_LANE: (f32, f32) = (0.0, 22.0);
const LIMITS_LANE: (f32, f32) = (22.0, 46.0);
const STOPPING_LANE: (f32, f32) = (68.0, 22.0);
const GRADIENTS_LANE: (f32, f32) = (90.0, 40.0);
const TICKS_LANE: (f32, f32) = (130.0, 20.0);

pub fn display_height(screen_width: f32, simulation: &Simulation) -> f32 {
    if is_narrow(screen_width, simulation) {
        top_height(screen_width, simulation) + WIDE_HEIGHT
    } else {
        WIDE_HEIGHT
    }
}

fn is_narrow(screen_width: f32, simulation: &Simulation) -> bool {
    let narrow_width = if has_signals(simulation) {
        NARROW_WIDTH_WITH_SIGNALS
    } else {
        NARROW_WIDTH
    };
    screen_width < narrow_width
}

/// Without the line ahead when it goes below. The highest signals need as much as the line ahead.
fn top_height(screen_width: f32, simulation: &Simulation) -> f32 {
    if is_narrow(screen_width, simulation) && !has_signals(simulation) {
        NARROW_TOP_HEIGHT
    } else {
        WIDE_HEIGHT
    }
}

pub fn show_driving_display(ui: &Ui, rect: Rect, simulation: &Simulation) {
    let Some((train, ahead)) = simulation.player_train().zip(simulation.running_ahead()) else {
        return;
    };
    let (trip, front) = (ahead.trip, ahead.front_distance);
    let border = Stroke::new(1.0, DARK.border);
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, DARK.window);
    ui.painter().hline(rect.x_range(), rect.top() + 0.5, border);

    let top_height = top_height(rect.width(), simulation);
    let top = Rect::from_min_size(rect.min, vec2(rect.width(), top_height));
    let mut left = rect.left();
    let mut add_column = |width: f32| {
        let right = left + width;
        if right < rect.right() {
            ui.painter().vline(right - 0.5, top.y_range(), border);
        }
        let column = Rect::from_min_max(
            pos2(left + PADDING_X, top.top() + 1.0 + PADDING_Y),
            pos2(right - PADDING_X, top.bottom() - PADDING_Y),
        );
        left = right;
        column
    };
    let mut free_width = rect.width() - SPEED_WIDTH - LEVERS_WIDTH;
    show_speed(ui, add_column(SPEED_WIDTH), simulation, train, &ahead);
    if has_signals(simulation) {
        show_next_signal(ui, add_column(SIGNAL_WIDTH), simulation, train, &ahead);
        show_speed_control(ui, add_column(SPEED_CONTROL_WIDTH), simulation, train);
        free_width -= SIGNAL_WIDTH + SPEED_CONTROL_WIDTH;
    }
    show_levers(ui, add_column(LEVERS_WIDTH), train);

    let is_narrow = is_narrow(rect.width(), simulation);
    let states_width = if is_narrow { free_width } else { STATES_WIDTH };
    if states_width >= SMALLEST_STATES_WIDTH {
        show_states(ui, add_column(states_width), train);
    }
    let line_ahead = if is_narrow {
        ui.painter()
            .hline(rect.x_range(), top.bottom() + 0.5, border);
        Rect::from_min_max(
            pos2(rect.left() + PADDING_X, top.bottom() + 1.0 + PADDING_Y),
            pos2(rect.right() - PADDING_X, rect.bottom() - PADDING_Y),
        )
    } else {
        add_column(free_width - STATES_WIDTH)
    };
    LineAhead::new(line_ahead, simulation, trip, front).show(ui);
}

fn show_speed(ui: &Ui, rect: Rect, simulation: &Simulation, train: &Train, running: &RunningAhead) {
    let kilometres_per_hour = train.speed().abs() * 3.6;
    let digits_centre = rect.top() + 30.0;
    show_text_in(
        ui,
        pos2(rect.left() + SPEED_VALUE_WIDTH, digits_centre),
        Align2::RIGHT_CENTER,
        &format!("{kilometres_per_hour:.0}"),
        FontId::new(SPEED_SIZE, heading_font().family),
        DARK.text,
    );
    show_text(
        ui,
        pos2(rect.left() + SPEED_VALUE_WIDTH + 4.0, digits_centre + 20.0),
        Align2::LEFT_CENTER,
        "km/h",
        DARK.text,
    );

    let limit_font = FontId::proportional(LIMIT_SIZE);
    let allowed = simulation.allowed_speed();
    let limit_text = allowed.map_or_else(
        || "No limit".to_owned(),
        |allowed| format!("Limit {}", limit_number(allowed.kilometres_per_hour)),
    );
    let slows_for = allowed.and_then(|allowed| allowed.slows_for);
    let limit_color = match allowed {
        Some(allowed) if kilometres_per_hour > allowed.kilometres_per_hour + 0.5 => DARK.danger,
        Some(_) if slows_for.is_some() => DARK.warning,
        _ => DARK.text,
    };
    show_text_in(
        ui,
        pos2(rect.left(), rect.top() + 78.6),
        Align2::LEFT_CENTER,
        &limit_text,
        limit_font.clone(),
        limit_color,
    );
    let front = running.front_distance;
    let ahead = slows_for
        .map(|ahead| (ahead.kilometres_per_hour, ahead.distance))
        .or_else(|| {
            let limit = simulation.speed_limit().unwrap_or(f64::INFINITY);
            let lower = running.trip.lower_limit_ahead(front, limit)?;
            Some((lower.kilometres_per_hour, lower.start_distance - front))
        });
    if let Some((speed, distance)) = ahead {
        let distance = format_distance(distance);
        let text = if speed == 0.0 {
            format!("Stop in {distance}")
        } else {
            format!("{speed:.0} in {distance}")
        };
        show_text_in(
            ui,
            pos2(rect.left(), rect.top() + 103.8),
            Align2::LEFT_CENTER,
            &text,
            limit_font,
            DARK.warning,
        );
    }
}

/// Never above the real one, and by steps of 5 while it falls, to be read at a glance.
pub fn limit_number(kilometres_per_hour: f64) -> String {
    let step = if kilometres_per_hour > 20.0 { 5.0 } else { 1.0 };
    format!("{:.0}", (kilometres_per_hour / step + 0.001).floor() * step)
}

fn show_next_signal(
    ui: &Ui,
    rect: Rect,
    simulation: &Simulation,
    train: &Train,
    ahead: &RunningAhead,
) {
    let text_left = rect.left() + TARGET_WIDTH + 12.0;
    let title_y = rect.top() + LINE_HEIGHT / 2.0;
    let title_place = pos2(text_left, title_y);
    show_text(
        ui,
        title_place,
        Align2::LEFT_CENTER,
        "Next signal",
        DARK.muted,
    );
    let show_distance = |distance: &str| {
        show_text_in(
            ui,
            pos2(text_left, rect.top() + LINE_HEIGHT + 16.25),
            Align2::LEFT_CENTER,
            distance,
            FontId::new(SIGNAL_DISTANCE_SIZE, heading_font().family),
            DARK.text,
        );
    };
    let world = &simulation.world;
    let next_signal = world
        .signalling
        .next_signal(&ahead.trip.path, ahead.front_distance);
    let Some((signal, distance)) =
        next_signal.and_then(|(id, distance)| Some((find_signal(&world.track, id)?, distance)))
    else {
        show_distance("-");
        return;
    };
    let aspect = world.signalling.aspect(signal.id);
    show_signal_target(
        ui,
        pos2(rect.left() + TARGET_WIDTH / 2.0, rect.center().y),
        TARGET_STEP,
        signal,
        &aspect.lamps,
        simulation.displayed_seconds(),
    );
    let name_place = pos2(rect.right(), title_y);
    show_text(
        ui,
        name_place,
        Align2::RIGHT_CENTER,
        &signal.name,
        DARK.muted,
    );
    show_distance(&format_distance(distance));
    // Without the rules of the country, the signal is dark and says nothing.
    if aspect.lamps.is_empty() {
        return;
    }
    let width = rect.right() - text_left;
    let aspect_bottom = show_paragraph_in(
        ui,
        pos2(text_left, rect.top() + 58.5),
        width,
        &aspect_title(aspect),
        heading_font(),
        DARK.text,
    );
    let order_place = pos2(text_left, aspect_bottom + 2.5);
    let is_expected_closed = train
        .speed_control()
        .filter(|_| !ahead.is_backwards)
        .and_then(|state| state.target)
        .is_some_and(|target| target.kilometres_per_hour == 0.0);
    // The train only learns at the signal that it has opened, and still brakes for it.
    if is_expected_closed && aspect.stop.is_none() {
        let order =
            "It has opened, but the speed control still expects it closed: keep slowing down";
        show_paragraph(ui, order_place, width, order, DARK.warning);
    } else {
        show_paragraph(ui, order_place, width, &aspect_order(aspect), DARK.text);
    }
}

/// What the speed control read at the last balises, not what the line has.
fn show_speed_control(ui: &Ui, rect: Rect, simulation: &Simulation, train: &Train) {
    let state = train.speed_control();
    let (title, color) = match &state {
        None if train.position(control_names::SAFETY_ISOLATION) == Some(1.0) => {
            ("Isolated", DARK.warning)
        }
        None => ("None", DARK.text),
        Some(state) if state.is_emergency_braking => ("Emergency", DARK.danger),
        Some(state) if state.is_alarm_on => ("Too fast", DARK.danger),
        Some(state) if state.permitted_kilometres_per_hour.is_none() => {
            ("No data yet", DARK.warning)
        }
        Some(_) => ("Active", DARK.text),
    };
    let nothing = || "-".to_owned();
    // The same as under the speed: one limit everywhere.
    let limit = simulation.allowed_speed().map_or_else(nothing, |allowed| {
        format!("{} km/h", limit_number(allowed.kilometres_per_hour))
    });
    let target = state.as_ref().and_then(|state| state.target);
    let (next_limit, next_limit_color) = match target {
        Some(target) if target.kilometres_per_hour == 0.0 => ("Stop".to_owned(), DARK.warning),
        Some(target) => (
            format!("{:.0} km/h", target.kilometres_per_hour),
            DARK.warning,
        ),
        None => (nothing(), DARK.text),
    };
    let distance = target.map_or_else(nothing, |target| format_distance(target.distance));
    show_rows(
        ui,
        rect,
        &[
            ("Speed control", title.to_owned(), color),
            ("Limit", limit, DARK.text),
            ("Next limit", next_limit, next_limit_color),
            ("Distance", distance, DARK.text),
        ],
    );
}

/// Names and values, spread over the height of the column.
fn show_rows(ui: &Ui, column: Rect, rows: &[(&str, String, Color32)]) {
    let row_step = (column.height() - LINE_HEIGHT) / 3.0;
    for (row_index, (name, value, color)) in rows.iter().enumerate() {
        let y = column.top() + LINE_HEIGHT / 2.0 + row_index as f32 * row_step;
        let left = pos2(column.left(), y);
        show_text(ui, left, Align2::LEFT_CENTER, name, DARK.muted);
        let right = pos2(column.right(), y);
        show_text(ui, right, Align2::RIGHT_CENTER, value, *color);
    }
}

fn show_levers(ui: &Ui, rect: Rect, train: &Train) {
    let controls = train.controls();
    let percentage = (controls.power.abs() * 100.0).round();
    let power_text = if percentage == 0.0 {
        "Off".to_owned()
    } else if controls.power > 0.0 {
        format!("Traction {percentage:.0} %")
    } else {
        format!("Electric brake {percentage:.0} %")
    };
    let zero = 0.5;
    let power = zero + controls.power as f32 / 2.0;
    let scale = show_lever(
        ui,
        rect.min,
        rect.width(),
        ["Power and brake", &power_text],
        ["Electric brake", "Traction"],
        (zero.min(power), zero.max(power)),
    );
    ui.painter().vline(
        scale.center().x,
        scale.top() - 3.0..=scale.bottom() + 3.0,
        Stroke::new(1.0, DARK.muted),
    );

    let Some(equalising_bar) = train
        .leading_vehicle()
        .number(values::EQUALISING_RESERVOIR_BAR)
    else {
        return;
    };
    let reduction = RELEASED_PIPE_BAR - equalising_bar;
    let service_share = reduction / (RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR);
    let brake_text = if controls.brake == BrakeHandle::Emergency {
        "Emergency".to_owned()
    } else if service_share < 0.01 {
        "Released".to_owned()
    } else {
        format!("Applied {:.0} %", service_share.min(1.0) * 100.0)
    };
    let emergency_share = (FULL_SERVICE_PIPE_BAR - equalising_bar) / FULL_SERVICE_PIPE_BAR;
    let share = if service_share <= 1.0 {
        service_share * FULL_SERVICE_SHARE
    } else {
        FULL_SERVICE_SHARE + emergency_share * (1.0 - FULL_SERVICE_SHARE)
    };
    // A thin mark stays when the brake is released, so that the scale does not look empty.
    let smallest_share = 3.0 / rect.width();
    show_lever(
        ui,
        pos2(rect.left(), rect.bottom() - LEVER_HEIGHT),
        rect.width(),
        ["Air brake", &brake_text],
        ["", "Emergency"],
        (0.0, (share as f32).clamp(smallest_share, 1.0)),
    );
}

/// A name and a value, a scale filled between two shares of its width, and the ends of the scale.
/// Returns the inside of the scale.
fn show_lever(
    ui: &Ui,
    top_left: Pos2,
    width: f32,
    [name, value]: [&str; 2],
    [left_end, right_end]: [&str; 2],
    (filled_from, filled_to): (f32, f32),
) -> Rect {
    let show_ends = |centre_y: f32, left: &str, right: &str, color: Color32| {
        let left_position = pos2(top_left.x, centre_y);
        let right_position = pos2(top_left.x + width, centre_y);
        show_text(ui, left_position, Align2::LEFT_CENTER, left, color);
        show_text(ui, right_position, Align2::RIGHT_CENTER, right, color);
    };
    show_ends(top_left.y + LINE_HEIGHT / 2.0, name, value, DARK.text);
    let frame = Rect::from_min_size(top_left + vec2(0.0, 23.6), vec2(width, 14.0));
    show_field_frame(ui, frame, &DARK);
    let inside = frame.shrink(1.0);
    let filled = Rect::from_x_y_ranges(
        inside.left() + filled_from * inside.width()..=inside.left() + filled_to * inside.width(),
        inside.y_range(),
    );
    ui.painter()
        .rect_filled(filled, CornerRadius::ZERO, DARK.text);
    show_ends(
        frame.bottom() + 2.0 + LINE_HEIGHT / 2.0,
        left_end,
        right_end,
        DARK.muted,
    );
    inside
}

fn show_states(ui: &Ui, rect: Rect, train: &Train) {
    let leading = train.leading_vehicle();
    let effort = train
        .vehicles
        .iter()
        .filter_map(|vehicle| {
            let traction = vehicle.number(values::TRACTION_EFFORT_NEWTONS)?;
            let brake = vehicle.number(values::ELECTRIC_BRAKE_EFFORT_NEWTONS);
            Some(traction - brake.unwrap_or(0.0))
        })
        .reduce(|total, effort| total + effort);
    let controls = train.controls();
    let direction = match controls.reverser {
        Reverser::Forward => "Forward",
        Reverser::Neutral => "Neutral",
        Reverser::Reverse => "Reverse",
    };
    let pantograph = if leading.flag(values::PANTOGRAPH_RAISED) {
        "Raised"
    } else {
        "Lowered"
    };
    let has_pantograph = leading.number(values::PANTOGRAPH_HEIGHT).is_some();
    let cylinder_bar = [values::MOTOR_CYLINDER_BAR, values::TRAILER_CYLINDER_BAR]
        .into_iter()
        .filter_map(|name| leading.number(name))
        .reduce(f64::max);
    let columns = [
        [
            ("Direction", Some(direction.to_owned())),
            ("Pantograph", has_pantograph.then(|| pantograph.to_owned())),
            (
                "Line voltage",
                leading
                    .number(values::LINE_VOLTAGE_VOLTS)
                    .map(|volts| format!("{} V", with_thousands(volts))),
            ),
            (
                "Line current",
                leading
                    .number(values::LINE_CURRENT_AMPERES)
                    .map(|amperes| format!("{} A", with_thousands(amperes))),
            ),
        ],
        [
            (
                "Brake pipe",
                Some(format!("{:.1} bar", leading.brake_pipe_bar())),
            ),
            (
                "Brake cylinder",
                cylinder_bar.map(|bar| format!("{bar:.1} bar")),
            ),
            (
                "Effort",
                effort.map(|effort| format!("{} kN", one_decimal(effort / 1000.0))),
            ),
            ("Doors", Some(describe_doors(train))),
        ],
    ];
    let column_gap = 24.0;
    let column_width = (rect.width() - column_gap) / 2.0;
    for (column_index, rows) in columns.into_iter().enumerate() {
        let left = rect.left() + column_index as f32 * (column_width + column_gap);
        let column = Rect::from_x_y_ranges(left..=left + column_width, rect.y_range());
        let rows: Vec<_> = rows
            .into_iter()
            .filter_map(|(name, value)| Some((name, value?, DARK.text)))
            .collect();
        show_rows(ui, column, &rows);
    }
}

fn describe_doors(train: &Train) -> String {
    let title = |state: DoorState| match state {
        DoorState::Closed => "closed",
        DoorState::Opening => "opening",
        DoorState::Open => "open",
        DoorState::Closing => "closing",
    };
    match train
        .door_state(Side::Left)
        .zip(train.door_state(Side::Right))
    {
        None => "None".to_owned(),
        Some((DoorState::Closed, DoorState::Closed)) => "Closed".to_owned(),
        Some((left, DoorState::Closed)) => format!("Left {}", title(left)),
        Some((DoorState::Closed, right)) => format!("Right {}", title(right)),
        Some((left, right)) if left == right => format!("Both {}", title(left)),
        Some(_) => "Both moving".to_owned(),
    }
}

/// What the train is about to meet, to scale.
struct LineAhead<'a> {
    rect: Rect,
    simulation: &'a Simulation,
    trip: &'a Trip,
    /// Along the path, in metres.
    front: f64,
    /// Metres shown.
    length: f64,
}

impl<'a> LineAhead<'a> {
    fn new(rect: Rect, simulation: &'a Simulation, trip: &'a Trip, front: f64) -> Self {
        let trip_length = match (trip.stops.first(), trip.stops.last()) {
            (Some(origin), Some(destination)) => destination.end_distance - origin.end_distance,
            _ => trip
                .shunting
                .as_ref()
                .map_or(trip.path.length(), |shunting| shunting.end_distance),
        };
        Self {
            rect,
            simulation,
            trip,
            front,
            length: (trip_length / 1000.0).ceil().clamp(1.0, LONGEST_VIEW) * 1000.0,
        }
    }

    /// Of a distance along the path.
    fn x(&self, distance: f64) -> f32 {
        let share = ((distance - self.front) / self.length).clamp(0.0, 1.0);
        self.rect.left() + self.rect.width() * share as f32
    }

    fn lane(&self, (top, height): (f32, f32)) -> Rect {
        Rect::from_min_size(
            self.rect.min + vec2(0.0, top),
            vec2(self.rect.width(), height),
        )
    }

    /// The part of each section that can be seen.
    fn visible_sections<T: Copy>(
        &self,
        sections: &[PathSection<T>],
    ) -> Vec<(RangeInclusive<f32>, T)> {
        sections
            .iter()
            .filter(|section| {
                section.end_distance > self.front
                    && section.start_distance < self.front + self.length
            })
            .map(|section| {
                let x_range = self.x(section.start_distance)..=self.x(section.end_distance);
                (x_range, section.value)
            })
            .collect()
    }

    fn show(&self, ui: &Ui) {
        self.show_points(ui);
        self.show_limits(ui);
        self.show_stopping_distance(ui);
        self.show_gradients(ui);
        self.show_ticks(ui);
        self.show_predicted_speed(ui);
    }

    fn show_points(&self, ui: &Ui) {
        let lane = self.lane(POINTS_LANE);
        let end_taken = self.show_route_end(ui, lane);
        let mut free_from = lane.left();
        for point in &self.trip.platforms {
            if !(0.0..=self.length).contains(&(point.end_distance - self.front)) {
                continue;
            }
            let x = self.x(point.end_distance);
            ui.painter()
                .vline(x + 1.0, lane.y_range(), Stroke::new(2.0, DARK.text));
            // A name that does not fit is left out: its mark stays.
            let text = self.point_name(point);
            let text_left = x + 7.0;
            let text_right = text_left + text_width(ui, &text);
            let is_clear_of_end = end_taken.as_ref().is_none_or(|taken| {
                text_right + 7.0 <= *taken.start() || text_left >= *taken.end() + 7.0
            });
            if text_left >= free_from && text_right <= lane.right() && is_clear_of_end {
                let position = pos2(text_left, lane.center().y);
                show_text(ui, position, Align2::LEFT_CENTER, &text, DARK.text);
                free_from = text_right + 7.0;
            }
        }
    }

    /// Where a trip to a point of the line ends. Returns the width it takes, which the names of the
    /// stations leave free.
    fn show_route_end(&self, ui: &Ui, lane: Rect) -> Option<RangeInclusive<f32>> {
        let end = self.trip.shunting.as_ref()?;
        if !(0.0..=self.length).contains(&(end.end_distance - self.front)) {
            return None;
        }
        let name = match self.simulation.shunting_destination() {
            _ if end.joins.is_some() => "Wagons",
            Some((CHOSEN_POINT, _)) | None => "Chosen point",
            Some((siding, _)) => siding,
        };
        let text = format!("{name}, stop");
        let x = self.x(end.end_distance).min(lane.right() - 2.0);
        let width = text_width(ui, &text);
        // Left of the mark when the view ends too close to it.
        let text_left = if x + 7.0 + width <= lane.right() {
            x + 7.0
        } else {
            x - 5.0 - width
        };
        let color = DARK.accent_hover;
        ui.painter()
            .vline(x + 1.0, lane.y_range(), Stroke::new(2.0, color));
        let position = pos2(text_left, lane.center().y);
        show_text(ui, position, Align2::LEFT_CENTER, &text, color);
        Some(text_left.min(x)..=(text_left + width).max(x + 2.0))
    }

    fn point_name(&self, point: &PathPlatform) -> String {
        let track = &self.simulation.world.track;
        let station = track
            .platform(point.platform)
            .map_or("?", |platform| platform.station.as_str());
        let is_stop = self
            .trip
            .stops
            .iter()
            .any(|stop| stop.end_distance == point.end_distance);
        if is_stop {
            format!("{station}, stop")
        } else {
            station.to_owned()
        }
    }

    fn show_limits(&self, ui: &Ui) {
        let lane = self.lane(LIMITS_LANE);
        let train_limit = self.simulation.maximum_speed_kilometres_per_hour;
        let mut previous_limit: Option<f64> = None;
        for (x_range, line_limit) in self.visible_sections(&self.trip.speed_limits) {
            // A gap between two limits, too short to mean anything.
            if line_limit.is_none() && x_range.end() - x_range.start() < 2.0 {
                continue;
            }
            let limit = [line_limit, train_limit]
                .into_iter()
                .flatten()
                .min_by(f64::total_cmp);
            let height = lane.height() * (limit.unwrap_or(HIGHEST_LIMIT) / HIGHEST_LIMIT) as f32;
            let top = (lane.bottom() - height).max(lane.top());
            let section = Rect::from_x_y_ranges(x_range, top..=lane.bottom());
            let is_lower = previous_limit
                .zip(limit)
                .is_some_and(|(previous, limit)| limit < previous);
            let color = if is_lower { DARK.warning } else { DARK.text };
            ui.painter()
                .rect_filled(section, CornerRadius::ZERO, DARK.caption);
            ui.painter()
                .hline(section.x_range(), top + 1.0, Stroke::new(2.0, color));
            let text = limit.map_or_else(|| "No limit".to_owned(), |limit| format!("{limit:.0}"));
            // Above the line when there is no room under it.
            let text_height = if height < LINE_HEIGHT {
                top - 9.0
            } else {
                top + 12.0
            };
            show_label_if_it_fits(ui, section, text_height, &text, color);
            previous_limit = limit;
        }
    }

    /// On the scale of the limits: over their line, the train will be too fast.
    fn show_predicted_speed(&self, ui: &Ui) {
        let lane = self.lane(LIMITS_LANE);
        let top = self.lane(POINTS_LANE).top();
        let points: Vec<_> = self
            .simulation
            .predicted_speeds(self.length)
            .into_iter()
            .map(|(metres, speed)| {
                let height = lane.height() * (speed / HIGHEST_LIMIT) as f32;
                pos2(
                    self.x(self.front + metres),
                    (lane.bottom() - height).max(top),
                )
            })
            .collect();
        ui.painter().line(points, Stroke::new(1.5, PREDICTION));
    }

    fn show_stopping_distance(&self, ui: &Ui) {
        let lane = self.lane(STOPPING_LANE);
        let distance = self.simulation.stopping_distance();
        let bar = Rect::from_x_y_ranges(
            lane.left()..=self.x(self.front + distance),
            lane.top() + 8.0..=lane.top() + 14.0,
        );
        ui.painter().rect_filled(bar, CornerRadius::ZERO, DARK.text);
        let text = format!("Stopping distance, {}", format_distance(distance));
        let largest_left = lane.right() - text_width(ui, &text) - 8.0;
        let text_left = (bar.right() + 8.0).min(largest_left);
        // Over the end of the bar when it is too long to leave room for the text.
        let text_rect = Rect::from_min_max(pos2(text_left - 8.0, lane.top()), lane.max);
        ui.painter()
            .rect_filled(text_rect, CornerRadius::ZERO, DARK.window);
        let position = pos2(text_left, lane.top() + LINE_HEIGHT / 2.0);
        show_text(ui, position, Align2::LEFT_CENTER, &text, DARK.text);
    }

    fn show_gradients(&self, ui: &Ui) {
        let lane = self.lane(GRADIENTS_LANE);
        let border = Stroke::new(1.0, DARK.border);
        for y in [lane.top() + 0.5, lane.bottom() - 0.5] {
            ui.painter().hline(lane.x_range(), y, border);
        }

        let mut height = 0.0_f64;
        let mut profile = vec![(lane.left(), height)];
        let metres_per_point = self.length / f64::from(lane.width());
        for (x_range, per_mille) in self.visible_sections(&self.trip.gradients) {
            let (left, right) = (*x_range.start(), *x_range.end());
            height += f64::from(right - left) * metres_per_point * per_mille / 1000.0;
            profile.push((right, height));
            ui.painter().vline(right - 0.5, lane.y_range(), border);
            let section = Rect::from_x_y_ranges(x_range, lane.y_range());
            let text = format!("{} ‰", without_negative_zero(per_mille, 0));
            show_label_if_it_fits(ui, section, lane.top() + 11.0, &text, DARK.text);
        }
        let heights = || profile.iter().map(|&(_, height)| height);
        let lowest = heights().fold(f64::INFINITY, f64::min);
        let highest = heights().fold(f64::NEG_INFINITY, f64::max);
        let height_range = (highest - lowest).max(SMALLEST_HEIGHT_RANGE);
        let points: Vec<Pos2> = profile
            .iter()
            .map(|&(x, height)| {
                let share = (height - lowest) / height_range;
                pos2(x, lane.bottom() - 3.0 - 16.0 * share as f32)
            })
            .collect();
        ui.painter().line(points, Stroke::new(1.5, DARK.text));
    }

    fn show_ticks(&self, ui: &Ui) {
        let lane = self.lane(TICKS_LANE);
        let tick_metres = if self.length <= 2000.0 { 500.0 } else { 1000.0 };
        for index in 0..(self.length / tick_metres).round() as u32 {
            let distance = f64::from(index) * tick_metres;
            let x = self.x(self.front + distance);
            ui.painter()
                .vline(x + 0.5, lane.y_range(), Stroke::new(1.0, DARK.border));
            let position = pos2(x + 5.0, lane.top() + LINE_HEIGHT / 2.0);
            let text = format!("{} km", distance / 1000.0);
            show_text(ui, position, Align2::LEFT_CENTER, &text, DARK.muted);
        }
    }
}

fn show_label_if_it_fits(ui: &Ui, section: Rect, centre_y: f32, text: &str, color: Color32) {
    // Most of the gradients of a real line: too short for any text.
    if section.width() <= LABEL_PADDING {
        return;
    }
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), text_font(), color);
    if galley.size().x + LABEL_PADDING <= section.width() {
        let position = pos2(section.left() + 6.0, centre_y - galley.size().y / 2.0);
        ui.painter().galley(position, galley, color);
    }
}

/// Rounded enough to be read at speed: `2.4 km`, `850 m`, `35 m`.
pub fn format_distance(metres: f64) -> String {
    if metres >= 995.0 {
        format!("{:.1} km", metres / 1000.0)
    } else if metres >= 100.0 {
        format!("{:.0} m", (metres / 10.0).round() * 10.0)
    } else {
        format!("{} m", without_negative_zero(metres, 0))
    }
}

/// Such as `1,480`.
fn with_thousands(value: f64) -> String {
    let number = value.round().max(0.0) as u32;
    if number >= 1000 {
        format!("{},{:03}", number / 1000, number % 1000)
    } else {
        number.to_string()
    }
}
