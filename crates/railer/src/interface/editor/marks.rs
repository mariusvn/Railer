//! Signals and signs on the map: the same size at every scale, on the side of the track where they
//! stand, with the head pointing where their trains go.

use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2,
    vec2,
};
use glam::{DVec2, DVec3};
use railer_sim::format::track::{SignKind, SignalKind, SignalMount, TravelDirection};

use super::colours::{INK, SELECTED};
use crate::editor::overlay::{MarkLook, TrackMark};
use crate::editor::view::ViewFrame;
use crate::interface::style::heading_font;

/// Metres per point beyond which there is no room for them.
const LARGEST_SCALE: f64 = 5.0;
/// Above the rails in the 3D view, in metres.
const TILTED_HEIGHT: f64 = 5.0;
/// To know where trains go on the screen, in metres.
const DIRECTION_STEP: f64 = 2.0;
/// From the track to the head, in points.
const SIGNAL_REACH: f32 = 20.0;
const SIGN_REACH: f32 = 24.0;
/// Of the line across the track, on each side, in points.
const GANTRY_REACH: f32 = 11.0;
/// Between the line across the track and the middle of its sign.
const GANTRY_SIGN_OFFSET: f32 = 13.0;
/// Between the line of the track and the start of the target, along the track.
const TARGET_OFFSET: f32 = 4.0;
/// Without its round ends, for no lamp and for each one more.
const TARGET_LENGTHS: (f32, f32) = (3.0, 7.0);
const LAMP_RADIUS: f32 = 3.4;
/// From the start of the target.
const FIRST_LAMP: f32 = 1.5;
const LAMP_SPACING: f32 = 10.0;
/// Around the pointer, in points.
const STEM_PICK_RADIUS: f32 = 6.0;
const SIGNAL_PICK_RADIUS: f32 = 9.0;
const SIGN_PICK_RADIUS: f32 = 14.0;

const EDGE: Color32 = Color32::from_rgb(0xee, 0xf1, 0xef);
const DARK_PLATE: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x0e);
const LIGHT_PLATE: Color32 = Color32::from_rgb(0xf4, 0xf6, 0xf4);
const RED_LAMP: Color32 = Color32::from_rgb(0xff, 0x5a, 0x4d);
const VIOLET_LAMP: Color32 = Color32::from_rgb(0xb4, 0x8a, 0xff);

/// Where a mark is on the screen.
pub struct MarkPlace {
    look: MarkLook,
    stem: [Pos2; 2],
    /// The middle line of a target. For a sign, twice its middle.
    body: [Pos2; 2],
}

fn lamps_of(kind: SignalKind) -> &'static [Color32] {
    match kind {
        SignalKind::Block => &[RED_LAMP],
        SignalKind::ProtectedStop => &[RED_LAMP, RED_LAMP],
        SignalKind::Shunting => &[VIOLET_LAMP],
    }
}

/// Between a point and a line.
fn distance_to([start, end]: [Pos2; 2], point: Pos2) -> f32 {
    let line = end - start;
    let share = (point - start).dot(line) / line.length_sq();
    let share = if share.is_finite() {
        share.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (start + line * share).distance(point)
}

impl MarkPlace {
    /// Nothing outside the view, or when seen from too far.
    pub fn new(frame: &ViewFrame, mark: &TrackMark) -> Option<Self> {
        let height = if frame.viewpoint.is_tilted {
            TILTED_HEIGHT
        } else {
            0.0
        };
        let position = mark.place.position + DVec3::Y * height;
        if frame.scale_at(position) > LARGEST_SCALE {
            return None;
        }
        let foot = frame.project(position)?;
        if !frame.view.expand(2.0 * SIGN_REACH).contains(foot) {
            return None;
        }
        let right = mark.place.right;
        let step = match mark.direction {
            TravelDirection::Forward => DIRECTION_STEP,
            TravelDirection::Backward => -DIRECTION_STEP,
        };
        let ahead = DVec2::new(-right.y, right.x) * step;
        let ahead = frame.project(position + DVec3::new(ahead.x, 0.0, -ahead.y))?;
        let along = (ahead - foot).normalized();
        // The screen goes down: on the right of the trains.
        let right = vec2(-along.y, along.x);
        let outwards = match mark.mount {
            SignalMount::Left => -right,
            SignalMount::Right | SignalMount::Above => right,
        };

        let is_above = mark.mount == SignalMount::Above;
        let reach = match mark.look {
            _ if is_above => 0.0,
            MarkLook::Signal(_) => SIGNAL_REACH,
            MarkLook::Sign(_) => SIGN_REACH,
        };
        let head = foot + outwards * reach;
        let body = match &mark.look {
            MarkLook::Signal(kind) => {
                let (least, per_lamp) = TARGET_LENGTHS;
                let start = head + along * TARGET_OFFSET;
                let length = least + per_lamp * lamps_of(*kind).len() as f32;
                [start, start + along * length]
            }
            MarkLook::Sign(_) if is_above => [head + along * GANTRY_SIGN_OFFSET; 2],
            MarkLook::Sign(_) => [head; 2],
        };
        Some(Self {
            look: mark.look.clone(),
            stem: if is_above {
                [
                    foot - outwards * GANTRY_REACH,
                    foot + outwards * GANTRY_REACH,
                ]
            } else {
                [foot, head]
            },
            body,
        })
    }

    /// How far the pointer is from its middle, when it is over it.
    pub fn distance_under(&self, pointer: Pos2) -> Option<f32> {
        let radius = match self.look {
            MarkLook::Signal(_) => SIGNAL_PICK_RADIUS,
            MarkLook::Sign(_) => SIGN_PICK_RADIUS,
        };
        let is_over = distance_to(self.body, pointer) <= radius
            || distance_to(self.stem, pointer) <= STEM_PICK_RADIUS;
        is_over.then(|| self.body[0].lerp(self.body[1], 0.5).distance(pointer))
    }

    /// No label covers it.
    pub fn kept_free(&self) -> Rect {
        Rect::from_center_size(self.body[0].lerp(self.body[1], 0.5), Vec2::splat(26.0))
    }

    /// `opacity` goes from 0 to 1.
    pub fn paint(&self, painter: &Painter, is_selected: bool, opacity: f32) {
        let faded = |colour: Color32| colour.gamma_multiply(opacity);
        let edge = if is_selected { SELECTED } else { EDGE };
        let is_signal = matches!(self.look, MarkLook::Signal(_));
        let stem_colour = if is_signal { edge } else { EDGE };
        for (width, colour) in [(4.0, INK), (1.8, stem_colour)] {
            painter.line_segment(self.stem, Stroke::new(width, faded(colour)));
        }
        match &self.look {
            MarkLook::Signal(kind) => self.paint_signal(painter, *kind, edge, faded),
            MarkLook::Sign(kind) => self.paint_sign(painter, kind, is_selected, faded),
        }
    }

    fn paint_signal(
        &self,
        painter: &Painter,
        kind: SignalKind,
        edge: Color32,
        faded: impl Fn(Color32) -> Color32,
    ) {
        for (width, colour) in [(16.0, INK), (13.0, edge), (10.0, DARK_PLATE)] {
            for centre in self.body {
                painter.circle_filled(centre, width / 2.0, faded(colour));
            }
            painter.line_segment(self.body, Stroke::new(width, faded(colour)));
        }
        let along = (self.body[1] - self.body[0]).normalized();
        for (index, lamp) in lamps_of(kind).iter().enumerate() {
            let centre = self.body[0] + along * (FIRST_LAMP + index as f32 * LAMP_SPACING);
            painter.circle_filled(centre, LAMP_RADIUS, faded(*lamp));
        }
    }

    fn paint_sign(
        &self,
        painter: &Painter,
        kind: &SignKind,
        is_selected: bool,
        faded: impl Fn(Color32) -> Color32,
    ) {
        let centre = self.body[0];
        let is_dark = matches!(kind, SignKind::SpeedStarts(_));
        let (plate, ink) = if is_dark {
            (DARK_PLATE, Color32::WHITE)
        } else {
            (LIGHT_PLATE, DARK_PLATE)
        };
        let edge = match (is_selected, is_dark) {
            (true, _) => Stroke::new(3.0, faded(SELECTED)),
            (false, true) => Stroke::new(1.5, faded(EDGE)),
            (false, false) => Stroke::new(1.5, faded(INK)),
        };
        if matches!(kind, SignKind::SpeedAnnounced(_)) {
            let corners = [
                vec2(0.0, -14.0),
                vec2(14.0, 0.0),
                vec2(0.0, 14.0),
                vec2(-14.0, 0.0),
            ];
            let corners = corners.map(|corner| centre + corner).to_vec();
            painter.add(Shape::convex_polygon(corners, faded(plate), edge));
        } else {
            let rect = Rect::from_center_size(centre, vec2(20.0, 18.0));
            painter.rect(
                rect,
                CornerRadius::ZERO,
                faded(plate),
                edge,
                StrokeKind::Middle,
            );
        }
        let text = match kind {
            SignKind::SpeedAnnounced(speed) | SignKind::SpeedStarts(speed) => speed.to_string(),
            SignKind::ZoneStarts => "Z".to_owned(),
            SignKind::ZoneEnds => "R".to_owned(),
            SignKind::StopBoard => "GA".to_owned(),
            SignKind::Plate(_) => {
                let points = [vec2(-5.0, 3.0), vec2(0.0, -3.0), vec2(5.0, 3.0)];
                let points = points.map(|point| centre + point).to_vec();
                painter.add(Shape::line(points, Stroke::new(2.0, faded(ink))));
                return;
            }
        };
        let font = FontId::new(11.0, heading_font().family);
        painter.text(centre, Align2::CENTER_CENTER, text, font, faded(ink));
    }
}
