//! Images shown by the screens of the 3D cab. Mockup: docs/ui-mockups/cab-screens.html.

use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Painter, Pos2, RawInput, Rect, Stroke, pos2,
    vec2,
};

use super::driving_display::format_distance;
use super::style::{self, DARK, heading_font};
use crate::cab::PartFunction;
use crate::cameras::View;
use crate::game::GameState;
use crate::renderer::{InterfaceFrame, Renderer};

const REDRAW_INTERVAL: Duration = Duration::from_millis(250);
/// Lit but blank, until signals exist.
const KVB_BACKLIGHT: Color32 = Color32::from_rgb(0x26, 0x31, 0x2c);
/// In hundredths of the height of the screen, like every place and size below.
const MARGIN: f32 = 6.0;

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
            let draw_image: fn(&Painter, Rect, &GameState) = match part.function {
                PartFunction::InformationScreen => draw_information,
                PartFunction::KvbScreen => draw_kvb,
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
                textures: output.textures_delta,
                primitives: self
                    .context
                    .tessellate(output.shapes, output.pixels_per_point),
                pixels_per_point: output.pixels_per_point,
            };
            renderer.draw_screen(index, part.image_size, frame);
        }
    }
}

fn draw_kvb(painter: &Painter, rect: Rect, _state: &GameState) {
    painter.rect_filled(rect, CornerRadius::ZERO, KVB_BACKLIGHT);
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

    let next_stop = simulation
        .trip
        .as_ref()
        .and_then(|trip| trip.next_stop(train.front_distance()));
    let Some(stop) = next_stop else {
        return;
    };
    let platform = simulation.world.track.platform(stop.platform);
    let station = platform.map_or("?", |platform| platform.station.as_str());
    let distance = format_distance(stop.end_distance - train.front_distance());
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
