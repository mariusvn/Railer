//! The panel and the bar of photo mode, over the 3D view. Mockup: docs/ui-mockups/photo-mode.html.

use egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, Id, LayerId, Order, Rect, Slider, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

use super::status_bar::{
    GROUP_SPACING, KEY_SPACING, PADDING_X, STATUS_BAR_HEIGHT, key_text, show_bar_background,
    show_key_button,
};
use super::tool_panel::{PANEL_WIDTH, show_section, show_tool_panel};
use super::{VIEW_MARGIN, show_fixed_area};
use railer_game::game::{GameState, PlayerCommand, Screen};
use railer_game::photo::{
    APERTURES, EXPOSURE_COMPENSATIONS, FIELDS_OF_VIEW, FOCUS_DISTANCES, IMAGE_SIZES, PhotoMode,
    PhotoValues,
};
use railer_play::actions::Action;
use railer_renderer::weather::Weather;
use railer_widgets::style::{DARK, LIGHT, text_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, PRIMARY_BUTTON_WIDTH, allocate_row, child_ui, show_button,
    show_checkbox, show_choice, show_slider, show_text, text_width,
};

const ROW_SPACING: f32 = 4.0;
// Columns, from the left of the section.
const FIELD_LEFT: f32 = 130.0;
const SLIDER_WIDTH: f32 = 158.0;
const BUTTON_SPACING: f32 = 8.0;
const BUTTON_PADDING: f32 = 15.0;
const FOCUS_FRAME_SIZE: egui::Vec2 = vec2(36.0, 24.0);
/// Steps of the focus distance, each farther than the previous one by the same factor.
const FOCUS_STEP_COUNT: i32 = 100;
const STEPS_PER_STOP: f64 = 10.0;
const MINUTES_PER_DAY: i32 = 1440;

pub fn show_photo_mode(
    context: &Context,
    state: &GameState,
    window_size: (u32, u32),
    commands: &mut Vec<PlayerCommand>,
) {
    let Some(photo) = &state.photo else {
        return;
    };
    if !context.is_pointer_over_egui() {
        context.set_cursor_icon(CursorIcon::Crosshair);
    }
    if photo.is_interface_hidden {
        return;
    }
    let screen = context.content_rect();
    if photo.values.depth_of_field {
        show_focus_frame(context, screen, photo);
    }
    let bar = screen.with_min_y(screen.bottom() - STATUS_BAR_HEIGHT);
    show_fixed_area(context, "photo bar", bar, |ui| {
        show_bar(ui, bar, state, commands);
    });

    let mut values = photo.values;
    let top_right = pos2(screen.right() - VIEW_MARGIN, screen.top() + VIEW_MARGIN);
    let largest_height = bar.top() - screen.top() - 2.0 * VIEW_MARGIN;
    let show_all_values = |ui: &mut Ui| {
        show_values(ui, |ui| show_view_values(ui, &mut values));
        show_values(ui, |ui| show_lens_values(ui, &mut values));
        show_values(ui, |ui| {
            show_weather_values(ui, &mut values, state.current_trip.is_some());
        });
        show_values(ui, |ui| show_image_size(ui, &mut values, window_size));
        show_values(ui, |ui| show_actions(ui, photo, commands));
    };
    let is_open = show_tool_panel(
        context,
        "Photo mode",
        PANEL_WIDTH,
        top_right,
        largest_height,
        |_, _| {},
        show_all_values,
    );
    if values != photo.values {
        commands.push(PlayerCommand::ChangePhoto(values));
    }
    if !is_open {
        commands.push(PlayerCommand::ShowScreen(Screen::Driving));
    }
}

fn show_focus_frame(context: &Context, screen: Rect, photo: &PhotoMode) {
    // Behind the panel and the bar.
    let painter = context.layer_painter(LayerId::new(Order::Background, Id::unique("focus frame")));
    let place = vec2(photo.focus_place.x, photo.focus_place.y);
    let center = screen.min + place * screen.size();
    let frame = Rect::from_min_size((center - FOCUS_FRAME_SIZE / 2.0).round(), FOCUS_FRAME_SIZE);
    for (color, side) in [
        (LIGHT.text, StrokeKind::Outside),
        (DARK.on_accent, StrokeKind::Inside),
    ] {
        painter.rect_stroke(frame, CornerRadius::ZERO, Stroke::new(1.0, color), side);
    }
}

fn show_values(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    show_section(ui, |ui| {
        ui.spacing_mut().item_spacing.y = ROW_SPACING;
        add_contents(ui);
    });
}

fn show_view_values(ui: &mut Ui, values: &mut PhotoValues) {
    let mut degrees = values.field_of_view.round() as i32;
    let text = format!("{degrees}°");
    let range = *FIELDS_OF_VIEW.start() as i32..=*FIELDS_OF_VIEW.end() as i32;
    let slider = Slider::new(&mut degrees, range);
    if show_value(ui, "Field of view", slider, &text, true) {
        values.field_of_view = f64::from(degrees);
    }

    let mut steps = (values.exposure * STEPS_PER_STOP).round() as i32;
    let stops = f64::from(steps) / STEPS_PER_STOP;
    let sign = if steps > 0 { "+" } else { "" };
    let text = format!("{sign}{stops:.1} EV");
    let limit = |stops: f64| (stops * STEPS_PER_STOP) as i32;
    let range = limit(*EXPOSURE_COMPENSATIONS.start())..=limit(*EXPOSURE_COMPENSATIONS.end());
    if show_value(ui, "Exposure", Slider::new(&mut steps, range), &text, true) {
        values.exposure = f64::from(steps) / STEPS_PER_STOP;
    }
}

fn show_lens_values(ui: &mut Ui, values: &mut PhotoValues) {
    let field = show_label(ui, "Depth of field");
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut field_ui = child_ui(ui, field.min, field.size(), layout);
    let title = "Blur what is out of focus";
    show_checkbox(&mut field_ui, &mut values.depth_of_field, title, &DARK);

    let is_enabled = values.depth_of_field;
    let (nearest, farthest) = (*FOCUS_DISTANCES.start(), *FOCUS_DISTANCES.end());
    let range_ratio = farthest / nearest;
    let share = (values.focus_distance / nearest).ln() / range_ratio.ln();
    let mut step = (share * f64::from(FOCUS_STEP_COUNT)).round() as i32;
    let text = if values.focus_distance < 10.0 {
        format!("{:.1} m", values.focus_distance)
    } else {
        format!("{:.0} m", values.focus_distance)
    };
    let slider = Slider::new(&mut step, 0..=FOCUS_STEP_COUNT);
    if show_value(ui, "Focus distance", slider, &text, is_enabled) {
        let distance = nearest * range_ratio.powf(f64::from(step) / f64::from(FOCUS_STEP_COUNT));
        values.focus_distance = distance.clamp(nearest, farthest);
    }

    let mut index = APERTURES
        .iter()
        .position(|aperture| *aperture == values.aperture)
        .unwrap_or(0);
    let text = format!("f/{}", values.aperture);
    let slider = Slider::new(&mut index, 0..=APERTURES.len() - 1);
    if show_value(ui, "Aperture", slider, &text, is_enabled) {
        values.aperture = APERTURES[index];
    }
}

fn show_weather_values(ui: &mut Ui, values: &mut PhotoValues, is_time_known: bool) {
    let mut minutes = ((values.time / 60.0).floor() as i32).rem_euclid(MINUTES_PER_DAY);
    let text = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    let slider = Slider::new(&mut minutes, 0..=MINUTES_PER_DAY - 1);
    if show_value(ui, "Time of day", slider, &text, is_time_known) {
        values.time = f64::from(minutes) * 60.0;
    }

    let field = show_label(ui, "Weather");
    let titles = Weather::ALL.map(Weather::title);
    let selected = values.weather.title();
    if let Some(index) = show_choice(ui, field, "weather", selected, &titles, |_| true) {
        values.weather = Weather::ALL[index];
    }
}

fn show_image_size(ui: &mut Ui, values: &mut PhotoValues, (width, height): (u32, u32)) {
    let field = show_label(ui, "Saved image");
    let title = |[width, height]: [u32; 2]| format!("{width} x {height}");
    let window_title = format!("{width} x {height}, as the window");
    let titles = [window_title]
        .into_iter()
        .chain(IMAGE_SIZES.map(title))
        .collect::<Vec<String>>();
    let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
    let selected = values.image_size.map(title);
    let selected = selected.as_deref().unwrap_or(titles[0]);
    if let Some(index) = show_choice(ui, field, "saved image", selected, &titles, |_| true) {
        values.image_size = index.checked_sub(1).map(|index| IMAGE_SIZES[index]);
    }
}

fn show_actions(ui: &mut Ui, photo: &PhotoMode, commands: &mut Vec<PlayerCommand>) {
    let (text, color) = match &photo.save_result {
        None => (String::new(), DARK.text),
        Some(Ok(_)) => ("Saved in Pictures/Railer".to_owned(), DARK.text),
        Some(Err(problem)) => (format!("Not saved: {problem}"), DARK.danger),
    };
    let reset_width = text_width(ui, "Reset") + 2.0 * BUTTON_PADDING;
    let buttons_width = reset_width + BUTTON_SPACING + PRIMARY_BUTTON_WIDTH;
    let message_width = ui.available_width() - buttons_width - BUTTON_SPACING;
    let message = ui
        .painter()
        .layout(text, text_font(), color, message_width.max(0.0));
    let row = allocate_row(ui, message.size().y.max(FIELD_HEIGHT));
    let message_top = row.center().y - message.size().y / 2.0;
    ui.painter()
        .galley(pos2(row.left(), message_top), message, color);

    let button = |right: f32, width: f32| {
        Rect::from_min_size(
            pos2(right - width, row.center().y - FIELD_HEIGHT / 2.0),
            vec2(width, FIELD_HEIGHT),
        )
    };
    let save = button(row.right(), PRIMARY_BUTTON_WIDTH);
    let reset = button(save.left() - BUTTON_SPACING, reset_width);
    if show_button(ui, reset, "reset", "Reset", ButtonKind::Normal, &DARK) {
        commands.push(PlayerCommand::ResetPhoto);
    }
    if show_button(ui, save, "save", "Save image", ButtonKind::Primary, &DARK) {
        commands.push(PlayerCommand::SavePhoto);
    }
}

/// Returns the place of the field, up to the right edge.
fn show_label(ui: &mut Ui, label: &str) -> Rect {
    let row = allocate_row(ui, FIELD_HEIGHT);
    show_text(ui, row.left_center(), Align2::LEFT_CENTER, label, DARK.text);
    row.with_min_x(row.left() + FIELD_LEFT)
}

/// Returns true when the slider moved.
fn show_value(ui: &mut Ui, label: &str, slider: Slider, text: &str, is_enabled: bool) -> bool {
    let field = show_label(ui, label);
    show_text(
        ui,
        field.right_center(),
        Align2::RIGHT_CENTER,
        text,
        DARK.text,
    );
    let slider_rect = Rect::from_min_size(field.min, vec2(SLIDER_WIDTH, field.height()));
    show_slider(ui, slider_rect, slider, is_enabled, &DARK)
}

fn show_bar(ui: &Ui, bar: Rect, state: &GameState, commands: &mut Vec<PlayerCommand>) {
    show_bar_background(ui, bar);
    let mut place = bar.left_center() + vec2(PADDING_X, 0.5);
    let mut show = |spacing: f32, text: &str, color: Color32| {
        place.x += spacing;
        place.x = show_text(ui, place, Align2::LEFT_CENTER, text, color).right();
    };
    let clock = format!("Paused at {}", state.clock_text());
    show(0.0, &clock, DARK.text);
    for (key, use_of_key) in [
        ("Arrows, PgUp, PgDn", "Move"),
        ("Right button", "Look around"),
        ("Wheel", "Speed"),
        ("Click", "Focus"),
    ] {
        show(GROUP_SPACING, key, DARK.text);
        show(KEY_SPACING, use_of_key, DARK.muted);
    }

    let right = bar.right() - PADDING_X;
    let leave_key = key_text(state, Action::PauseMenu);
    let leave = show_key_button(ui, bar, right, "Back to the train", &leave_key, false);
    if leave.is_clicked {
        commands.push(PlayerCommand::ShowScreen(Screen::Driving));
    }
    if show_key_button(ui, bar, leave.next_right, "Hide interface", "H", false).is_clicked {
        commands.push(PlayerCommand::HidePhotoInterface);
    }
}
