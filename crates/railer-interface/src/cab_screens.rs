//! Images shown by the screens of the 3D cab. Mockup: docs/ui-mockups/cab-screens.html.

use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Painter, Pos2, RawInput, Rect, Shape, Stroke,
    Vec2, pos2, vec2,
};

use super::driving_display::format_distance;
use railer_game::cab::PartFunction;
use railer_game::game::GameState;
use railer_play::cameras::View;
use railer_renderer::{InterfaceFrame, Renderer};
use railer_widgets::style::{self, DARK, heading_font};

const REDRAW_INTERVAL: Duration = Duration::from_millis(250);
/// In hundredths of the height of the screen, like every place and size below.
const MARGIN: f32 = 6.0;

const DIGITAL_SPEED_RED: Color32 = Color32::from_rgb(0xff, 0x22, 0x14);

/// Millimetres, like the sizes below.
const KVB_SCREEN_SIZE: Vec2 = vec2(79.0, 17.0);
const KVB_FRAME: Color32 = Color32::from_rgb(0x10, 0x12, 0x13);
const KVB_WINDOW_MARGIN: f32 = 1.0;
const KVB_DIGIT_COUNT: usize = 3;
/// From one digit to the next, as a share of its width.
const KVB_DIGIT_STEP: f32 = 1.32;
/// Sideways, as a share of the height.
const KVB_DIGIT_SLANT: f32 = 0.12;
const KVB_SEGMENT_GAP: f32 = 0.15;
const KVB_SEGMENT_THICKNESS_SHARE: f32 = 0.13;

/// A row of digits of the speed control, behind its glass.
struct DigitWindow {
    left: f32,
    width: f32,
    digit_size: Vec2,
    glass: Color32,
    lit: Color32,
    unlit: Color32,
}

const AUXILIARY_WINDOW: DigitWindow = DigitWindow {
    left: 1.5,
    width: 29.0,
    digit_size: vec2(6.2, 10.5),
    glass: Color32::from_rgb(0x2a, 0x24, 0x0c),
    lit: Color32::from_rgb(0xff, 0xcf, 0x33),
    unlit: Color32::from_rgb(0x39, 0x31, 0x0f),
};
const MAIN_WINDOW: DigitWindow = DigitWindow {
    left: 40.0,
    width: 37.5,
    digit_size: vec2(7.6, 13.0),
    glass: Color32::from_rgb(0x1a, 0x20, 0x1d),
    lit: Color32::from_rgb(0x45, 0xef, 0x72),
    unlit: Color32::from_rgb(0x24, 0x2c, 0x28),
};

/// Apart from the interface of the window: its texts are drawn on other textures.
pub struct CabScreens {
    context: Context,
    last_drawing: Option<Instant>,
}

impl CabScreens {
    pub fn new() -> Self {
        let context = Context::default();
        style::apply(&context);
        Self {
            context,
            last_drawing: None,
        }
    }

    /// At a low rate, like the real screens.
    pub fn refresh(&mut self, state: &GameState, renderer: &mut Renderer) {
        let is_late = self
            .last_drawing
            .is_none_or(|drawing| drawing.elapsed() >= REDRAW_INTERVAL);
        if is_late && state.cameras.view() == View::Cab {
            self.draw(state, renderer);
        }
    }

    pub fn draw(&mut self, state: &GameState, renderer: &mut Renderer) {
        self.last_drawing = Some(Instant::now());
        let Ok(cab) = &state.cab else {
            return;
        };
        for (index, part) in cab.parts().iter().enumerate() {
            let draw_image: fn(&Painter, Rect, &GameState) = match part.function.represents {
                PartFunction::InformationScreen => draw_information,
                PartFunction::KvbScreen => draw_kvb,
                PartFunction::DigitalSpeed => draw_digital_speed,
                _ => continue,
            };
            let [width, height] = part.image_size;
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(width as f32, height as f32));
            let input = RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            };
            let output = self
                .context
                .run_ui(input, |ui| draw_image(ui.painter(), rect, state));
            let frame = InterfaceFrame {
                hides_scene: false,
                textures: output.textures_delta,
                primitives: self
                    .context
                    .tessellate(output.shapes, output.pixels_per_point),
                map_lines: None,
                pixels_per_point: output.pixels_per_point,
            };
            renderer.draw_screen(index, part.image_size, frame);
        }
    }
}

/// Both windows stay dark without data, and when the speed control is isolated.
fn draw_kvb(painter: &Painter, rect: Rect, state: &GameState) {
    painter.rect_filled(rect, CornerRadius::ZERO, KVB_FRAME);
    let speed_control = state
        .simulation
        .player_train()
        .and_then(|train| train.speed_control());
    let (auxiliary, main) = speed_control
        .map(|state| (state.auxiliary_display, state.main_display))
        .unwrap_or_default();
    let unit = (rect.size() / KVB_SCREEN_SIZE).min_elem();
    let origin = rect.center() - KVB_SCREEN_SIZE * unit / 2.0;
    for (window, code) in [
        (AUXILIARY_WINDOW, auxiliary.as_str()),
        (MAIN_WINDOW, main.as_str()),
    ] {
        let glass = Rect::from_min_size(
            origin + vec2(window.left, KVB_WINDOW_MARGIN) * unit,
            vec2(window.width, KVB_SCREEN_SIZE.y - 2.0 * KVB_WINDOW_MARGIN) * unit,
        );
        painter.rect_filled(glass, CornerRadius::ZERO, window.glass);
        let digit_step = window.digit_size.x * KVB_DIGIT_STEP;
        let code_width = digit_step * (KVB_DIGIT_COUNT - 1) as f32 + window.digit_size.x;
        let first_digit = glass.center() - vec2(code_width, window.digit_size.y) * unit / 2.0;
        let characters = code.chars().chain(std::iter::repeat(' '));
        for (index, character) in characters.take(KVB_DIGIT_COUNT).enumerate() {
            let top_left = first_digit + vec2(index as f32 * digit_step * unit, 0.0);
            draw_digit(painter, top_left, unit, &window, character);
        }
    }
}

fn draw_digital_speed(painter: &Painter, rect: Rect, state: &GameState) {
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
    let Some(train) = state.simulation.player_train() else {
        return;
    };
    // Room for three digits.
    let size = (rect.height() * 0.85).min(rect.width() * 0.5);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        format!("{:.0}", train.speed().abs() * 3.6),
        FontId::new(size, heading_font().family),
        DIGITAL_SPEED_RED,
    );
}

/// Of seven segments: a at the top, then clockwise to f, and g in the middle.
fn lit_segments(character: char) -> &'static str {
    match character {
        '0' => "abcdef",
        '8' => "abcdefg",
        '-' => "g",
        'b' => "cdefg",
        'F' => "aefg",
        'L' => "def",
        'P' => "abefg",
        'U' => "bcdef",
        _ => "",
    }
}

fn draw_digit(painter: &Painter, top_left: Pos2, unit: f32, window: &DigitWindow, character: char) {
    let (width, height) = (window.digit_size.x, window.digit_size.y);
    let thickness = height * KVB_SEGMENT_THICKNESS_SHARE;
    let (half_height, half_thickness) = (height / 2.0, thickness / 2.0);
    let gap = KVB_SEGMENT_GAP;
    let across = |y: f32| {
        [
            (gap + half_thickness, y),
            (gap + thickness, y - half_thickness),
            (width - gap - thickness, y - half_thickness),
            (width - gap - half_thickness, y),
            (width - gap - thickness, y + half_thickness),
            (gap + thickness, y + half_thickness),
        ]
    };
    let down = |x: f32, top: f32| {
        let bottom = top + half_height;
        [
            (x, top + gap + half_thickness),
            (x + half_thickness, top + gap + thickness),
            (x + half_thickness, bottom - gap - half_thickness),
            (x, bottom - gap),
            (x - half_thickness, bottom - gap - half_thickness),
            (x - half_thickness, top + gap + thickness),
        ]
    };
    let right = width - half_thickness;
    let lit = lit_segments(character);
    for (name, corners) in [
        ('a', across(half_thickness)),
        ('b', down(right, 0.0)),
        ('c', down(right, half_height)),
        ('d', across(height - half_thickness)),
        ('e', down(half_thickness, half_height)),
        ('f', down(half_thickness, 0.0)),
        ('g', across(half_height)),
    ] {
        let points = corners
            .iter()
            .map(|&(x, y)| {
                let slant = (half_height - y) * KVB_DIGIT_SLANT;
                top_left + vec2(x + slant, y) * unit
            })
            .collect();
        let color = if lit.contains(name) {
            window.lit
        } else {
            window.unlit
        };
        painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }
}

fn draw_information(painter: &Painter, rect: Rect, state: &GameState) {
    painter.rect_filled(rect, CornerRadius::ZERO, DARK.field);
    let unit = rect.height() / 100.0;
    let (left, right) = (MARGIN * unit, rect.right() - MARGIN * unit);
    let font = |size: f32| FontId::proportional(size * unit);
    let write = |x: f32, y: f32, anchor: Align2, text: &str, size: f32, color: Color32| {
        painter.text(pos2(x, y * unit), anchor, text, font(size), color)
    };
    for y in [20.0, 63.0] {
        let line = Stroke::new(1.0, DARK.border);
        painter.hline(rect.x_range(), (y * unit).round() + 0.5, line);
    }

    let simulation = &state.simulation;
    let vehicle_name = simulation.vehicle_names().next().unwrap_or_default();
    write(
        left,
        10.5,
        Align2::LEFT_CENTER,
        vehicle_name,
        9.0,
        DARK.muted,
    );
    let clock = state.clock_text();
    write(right, 10.5, Align2::RIGHT_CENTER, &clock, 9.0, DARK.text);

    let Some(train) = simulation.player_train() else {
        return;
    };
    let speed = painter.text(
        pos2(left, 41.0 * unit),
        Align2::LEFT_CENTER,
        format!("{:.0}", train.speed().abs() * 3.6),
        FontId::new(30.0 * unit, heading_font().family),
        DARK.text,
    );
    let unit_left = speed.right() + 4.0 * unit;
    write(unit_left, 50.0, Align2::LEFT_CENTER, "km/h", 9.0, DARK.text);

    let next_platform = || {
        let stop = simulation.trip()?.next_stop(train.front_distance())?;
        let platform = simulation.world.track.platform(stop.platform);
        let station = platform.map_or("?", |platform| platform.station.as_str());
        Some((station, stop.end_distance - train.front_distance()))
    };
    let Some((station, distance_left)) = simulation.shunting_destination().or_else(next_platform)
    else {
        return;
    };
    let distance = format_distance(distance_left.max(0.0));
    write(
        left,
        73.0,
        Align2::LEFT_CENTER,
        "Next stop",
        7.0,
        DARK.muted,
    );
    write(left, 87.0, Align2::LEFT_CENTER, station, 11.0, DARK.text);
    write(
        right,
        87.0,
        Align2::RIGHT_CENTER,
        &distance,
        11.0,
        DARK.text,
    );
}
