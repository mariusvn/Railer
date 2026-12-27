//! The front of a signal and what it asks of the driver, shared by the panels that show one. Mockup:
//! docs/ui-mockups/signal-target.js.

use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use railer_sim::equipment::speed_control::ON_SIGHT_SPEED;
use railer_sim::format::signalling::{Aspect, Lamp, StopRule};
use railer_sim::format::track::{Signal, SignalId, SignalKind};
use railer_sim::track::Track;

use crate::simulation::Simulation;

const RIM: Color32 = Color32::from_rgb(0xc9, 0xcf, 0xcc);
const PLATE: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x0e);
const UNLIT: Color32 = Color32::from_rgb(0x2b, 0x32, 0x35);
/// Left of a flashing lamp between two flashes.
const DARK_SHARE: f32 = 0.15;
const FLASH_SECONDS: f64 = 1.0;

// In steps, the distance between two lamps, like all the places of a target.
const PLATE_REACH: f32 = 0.75;
const RIM_WIDTH: f32 = 0.09;
const LAMP_RADIUS: f32 = 0.34;
const EYELET_SIZE: f32 = 0.9;
const EYELET_REACH: f32 = 0.5;
const EYELET_RADIUS: f32 = 0.2;

struct Target {
    /// First and last lamps of the rows that the plate goes around.
    plates: &'static [(Pos2, Pos2)],
    lamps: &'static [(&'static str, Pos2)],
    eyelet: Option<Pos2>,
}

static BLOCK: Target = Target {
    plates: &[(pos2(0.0, 0.0), pos2(0.0, 2.0))],
    lamps: &[
        ("green", pos2(0.0, 0.0)),
        ("red_1", pos2(0.0, 1.0)),
        ("yellow_1", pos2(0.0, 2.0)),
    ],
    eyelet: None,
};
static PROTECTED_STOP: Target = Target {
    plates: &[(pos2(0.0, 0.0), pos2(0.0, 4.0))],
    lamps: &[
        ("red_2", pos2(0.0, 0.0)),
        ("white", pos2(0.0, 1.0)),
        ("green", pos2(0.0, 2.0)),
        ("red_1", pos2(0.0, 3.0)),
        ("yellow_1", pos2(0.0, 4.0)),
    ],
    eyelet: Some(pos2(-1.25, 4.6)),
};
static REDUCED_SPEED: Target = Target {
    plates: &[
        (pos2(0.0, 0.0), pos2(0.0, 5.0)),
        (pos2(0.0, 0.0), pos2(1.3, 0.0)),
        (pos2(1.3, -1.2), pos2(1.3, 1.2)),
    ],
    lamps: &[
        ("slow_1", pos2(0.0, 0.0)),
        ("slow_2", pos2(1.3, 0.0)),
        ("reminder_1", pos2(1.3, -1.2)),
        ("reminder_2", pos2(1.3, 1.2)),
        ("red_2", pos2(0.0, 1.0)),
        ("white", pos2(0.0, 2.0)),
        ("green", pos2(0.0, 3.0)),
        ("red_1", pos2(0.0, 4.0)),
        ("yellow_1", pos2(0.0, 5.0)),
    ],
    eyelet: Some(pos2(-1.25, 5.6)),
};
static SHUNTING: Target = Target {
    plates: &[(pos2(0.0, 0.0), pos2(0.0, 1.0))],
    lamps: &[("violet", pos2(0.0, 0.0)), ("white", pos2(0.0, 1.0))],
    eyelet: None,
};

impl Target {
    fn of(signal: &Signal) -> &'static Self {
        match signal.kind {
            SignalKind::Shunting => &SHUNTING,
            _ if signal.shows_reduced_speed.is_some() => &REDUCED_SPEED,
            SignalKind::Block => &BLOCK,
            SignalKind::ProtectedStop => &PROTECTED_STOP,
        }
    }

    fn bounds(&self) -> Rect {
        let plates = self
            .plates
            .iter()
            .map(|&(first, last)| Rect::from_min_max(first, last).expand(PLATE_REACH));
        let eyelet = self
            .eyelet
            .map(|place| Rect::from_center_size(place, Vec2::splat(2.0 * EYELET_REACH)));
        plates.chain(eyelet).fold(Rect::NOTHING, Rect::union)
    }
}

/// `step` is the distance between two lamps, in points. `seconds` gives the flashes their time.
pub fn show_signal_target(
    ui: &Ui,
    center: Pos2,
    step: f32,
    signal: &Signal,
    lamps: &[Lamp],
    seconds: f64,
) {
    let target = Target::of(signal);
    let origin = center - target.bounds().center().to_vec2() * step;
    let place = |lamp: Pos2| origin + lamp.to_vec2() * step;
    let painter = ui.painter();
    for (reach, color) in [(PLATE_REACH, RIM), (PLATE_REACH - RIM_WIDTH, PLATE)] {
        for &(first, last) in target.plates {
            let plate = Rect::from_min_max(place(first), place(last)).expand(reach * step);
            painter.rect_filled(plate, CornerRadius::from(reach * step), color);
        }
    }
    let is_dark_now = seconds / FLASH_SECONDS % 1.0 >= 0.5;
    let show_lamp = |name: &str, position: Pos2, radius: f32| {
        let color = match lamps.iter().find(|lamp| lamp.name == name) {
            Some(lamp) if lamp.is_flashing && is_dark_now => {
                lamp_color(name).gamma_multiply(DARK_SHARE)
            }
            Some(_) => lamp_color(name),
            None => UNLIT,
        };
        painter.circle_filled(place(position), radius * step, color);
    };
    for &(name, position) in target.lamps {
        show_lamp(name, position, LAMP_RADIUS);
    }
    if let Some(eyelet) = target.eyelet {
        let plate = Rect::from_center_size(place(eyelet), Vec2::splat(EYELET_SIZE * step));
        let rim = Stroke::new(1.0, RIM);
        painter.rect(plate, CornerRadius::ZERO, PLATE, rim, StrokeKind::Middle);
        show_lamp("eyelet", eyelet, EYELET_RADIUS);
    }
}

pub fn target_height(signal: &Signal, step: f32) -> f32 {
    Target::of(signal).bounds().height() * step + 2.0
}

fn lamp_color(name: &str) -> Color32 {
    let color = name.split('_').next().unwrap_or(name);
    match color {
        "green" => Color32::from_rgb(0x3d, 0xdc, 0x84),
        "red" => Color32::from_rgb(0xff, 0x4b, 0x3e),
        "yellow" | "slow" | "reminder" => Color32::from_rgb(0xff, 0xc5, 0x33),
        "violet" => Color32::from_rgb(0xa5, 0x73, 0xff),
        _ => Color32::from_rgb(0xf4, 0xf6, 0xff),
    }
}

pub fn has_signals(simulation: &Simulation) -> bool {
    !simulation.world.track.signals().is_empty()
}

pub fn find_signal(track: &Track, id: SignalId) -> Option<&Signal> {
    track.signals().iter().find(|signal| signal.id == id)
}

/// The name in the rules of the country, then its meaning in one or two words, such as `Carré (absolute
/// stop)`.
pub fn aspect_title(aspect: &Aspect) -> String {
    let meaning = match aspect {
        Aspect {
            stop: Some(StopRule::Absolute),
            ..
        } => "absolute stop",
        Aspect { stop: Some(_), .. } => "stop",
        Aspect { speed: Some(_), .. } => "slow from here",
        Aspect {
            speed_at_next: Some(_),
            ..
        } => "slow",
        Aspect {
            next_may_be_closed: true,
            ..
        } => "caution",
        Aspect {
            is_repeated: true, ..
        } => "early caution",
        _ => "clear",
    };
    format!("{} ({meaning})", aspect.name)
}

/// Such as `C771, carré (absolute stop)`.
pub fn describe_signal(track: &Track, id: SignalId, aspect: &Aspect) -> String {
    let title = aspect_title(aspect);
    match find_signal(track, id) {
        Some(signal) if !signal.name.is_empty() => {
            let mut characters = title.chars();
            let first: String = characters
                .next()
                .map(|first| first.to_lowercase().collect())
                .unwrap_or_default();
            format!("{}, {first}{}", signal.name, characters.as_str())
        }
        _ => title,
    }
}

/// From the meaning of the aspect only: the names change from one country to the next.
pub fn aspect_order(aspect: &Aspect) -> String {
    let next_order = if aspect.next_may_be_closed {
        Some("be able to stop at the next signal")
    } else if aspect.is_repeated {
        Some("short block ahead, prepare to stop")
    } else {
        None
    };
    match (aspect.stop, aspect.speed, aspect.speed_at_next, next_order) {
        (Some(StopRule::Absolute), ..) => "Stop".to_owned(),
        (Some(StopRule::ThenOnSight), ..) => {
            format!("Stop, then go on sight, {ON_SIGHT_SPEED:.0} km/h at most")
        }
        (None, Some(speed), _, Some(order)) => format!("{speed} km/h, {order}"),
        (None, Some(speed), _, None) => {
            format!("{speed} km/h until the train is past the switches")
        }
        (None, None, Some(speed), _) => format!("{speed} km/h at the next signal"),
        (None, None, None, Some(order)) => {
            let (first, others) = order.split_at(1);
            format!("{}{others}", first.to_uppercase())
        }
        (None, None, None, None) => "Line speed".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use railer_sim::format::read_file;
    use railer_sim::format::signalling::SignallingFile;

    use super::*;

    #[test]
    fn french_aspects_are_explained_and_their_lamps_have_a_place() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/signalling/france.ron"
        );
        let rules: SignallingFile = read_file(Path::new(path)).unwrap();
        let aspect = |name: &str| &rules.aspects[rules.aspect_index(name).unwrap().0];
        for (name, title, order) in [
            ("Carré", "Carré (absolute stop)", "Stop"),
            (
                "Sémaphore",
                "Sémaphore (stop)",
                "Stop, then go on sight, 30 km/h at most",
            ),
            (
                "Avertissement",
                "Avertissement (caution)",
                "Be able to stop at the next signal",
            ),
            (
                "Jaune clignotant",
                "Jaune clignotant (early caution)",
                "Short block ahead, prepare to stop",
            ),
            (
                "Ralentissement 30",
                "Ralentissement 30 (slow)",
                "30 km/h at the next signal",
            ),
            (
                "Rappel 30",
                "Rappel 30 (slow from here)",
                "30 km/h until the train is past the switches",
            ),
            (
                "Rappel 30 et avertissement",
                "Rappel 30 et avertissement (slow from here)",
                "30 km/h, be able to stop at the next signal",
            ),
            ("Voie libre", "Voie libre (clear)", "Line speed"),
        ] {
            assert_eq!(aspect_title(aspect(name)), title);
            assert_eq!(aspect_order(aspect(name)), order);
        }
        for lamp in rules.aspects.iter().flat_map(|aspect| &aspect.lamps) {
            let has_place =
                |target: &Target| target.lamps.iter().any(|(name, _)| *name == lamp.name);
            assert!(
                lamp.name == "eyelet" || has_place(&REDUCED_SPEED) || has_place(&SHUNTING),
                "{}",
                lamp.name
            );
        }
    }
}
