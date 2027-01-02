//! One bar for each thing that pulls or brakes, in the driving display. A train only shows those that
//! it has. Mockup: docs/ui-mockups/driving.html.

use egui::{Align2, CornerRadius, Rect, Shape, Stroke, Ui, pos2, vec2};
use railer_sim::train::{BrakeHandle, Train};
use railer_train::names::pipes::{FULL_SERVICE_PIPE_BAR, RELEASED_PIPE_BAR};
use railer_train::names::{controls as control_names, values};
use railer_widgets::style::DARK;
use railer_widgets::widgets::{show_field_frame, show_text};

const NAME_HEIGHT: f32 = 18.0;
const SCALE_TOP: f32 = 20.0;
const BAR_HEIGHT: f32 = 32.0;
/// A mark goes this far out of the scale.
const MARK_LENGTH: f32 = 3.0;
const ASKED_SIZE: f32 = 4.0;
/// The rest of the air brake scale is for the emergency braking.
const FULL_SERVICE_SHARE: f64 = 0.8;

#[derive(Default)]
struct Bar {
    name: &'static str,
    value: String,
    /// From 0 to 1, like the next ones.
    share: f64,
    /// One cell each. 0 without notches.
    notches: u32,
    /// Where the coupling changes, or where the emergency braking begins.
    mark: Option<f64>,
    /// What the lever asks for, while the train is not there.
    asked: Option<f64>,
}

pub fn show_power_bars(ui: &Ui, rect: Rect, train: &Train) {
    let bars: Vec<Bar> = [
        traction_bar(train),
        electric_brake_bar(train),
        air_brake_bar(train),
        direct_brake_bar(train),
    ]
    .into_iter()
    .flatten()
    .collect();
    let step = (rect.height() - BAR_HEIGHT) / (bars.len().max(2) - 1) as f32;
    for (index, bar) in bars.iter().enumerate() {
        show_bar(ui, rect, rect.top() + index as f32 * step, bar);
    }
}

fn percentage(share: f64) -> String {
    format!("{:.0} %", share * 100.0)
}

fn number(train: &Train, name: &str) -> Option<f64> {
    train.leading_vehicle().number(name)
}

fn has_electric_brake(train: &Train) -> bool {
    number(train, values::ELECTRIC_BRAKE_EFFORT_NEWTONS).is_some()
}

/// Missing when no speed is chosen.
fn chosen_speed(train: &Train) -> Option<f64> {
    number(train, values::SET_SPEED_KILOMETRES_PER_HOUR).filter(|&speed| speed > 0.0)
}

fn traction_bar(train: &Train) -> Option<Bar> {
    let share = number(train, values::TRACTION_SHARE)?;
    let asked = train.controls().power.max(0.0);
    let bar = Bar {
        name: "Traction",
        ..Bar::default()
    };
    if let Some(count) = number(train, values::TRACTION_NOTCH_COUNT).filter(|&count| count > 0.0) {
        let notch = number(train, values::TRACTION_NOTCH).unwrap_or(0.0);
        let change = number(train, values::FIRST_COUPLING_NOTCH_COUNT)
            .filter(|&change| change < count)
            .map(|change| change / count);
        let field = number(train, values::FIELD_NOTCH).unwrap_or(0.0);
        let value = if notch == 0.0 && asked == 0.0 {
            "Off".to_owned()
        } else if field > 0.0 {
            let field_count = number(train, values::FIELD_NOTCH_COUNT).unwrap_or(0.0);
            format!("Notch {notch:.0}, field {field:.0} of {field_count:.0}")
        } else if notch == 0.0 {
            format!("Notch 0 of {count:.0}")
        } else if change.is_some_and(|change| notch / count > change) {
            format!("Notch {notch:.0} of {count:.0}, parallel")
        } else {
            format!("Notch {notch:.0} of {count:.0}, series")
        };
        return Some(Bar {
            value,
            share: notch / count,
            notches: count as u32,
            mark: change,
            asked: other_notch(asked, notch, count),
            ..bar
        });
    }
    Some(match chosen_speed(train) {
        Some(speed) if asked > 0.0 => Bar {
            value: format!("Holding {speed:.0} km/h"),
            share,
            asked: Some(asked),
            ..bar
        },
        Some(speed) => Bar {
            value: format!("Off, {speed:.0} km/h set"),
            ..bar
        },
        None => Bar {
            value: if asked > 0.0 {
                percentage(asked)
            } else {
                "Off".to_owned()
            },
            share: asked,
            ..bar
        },
    })
}

/// What is asked, when the camshaft is at another notch.
fn other_notch(asked: f64, notch: f64, count: f64) -> Option<f64> {
    ((asked * count).round() != notch).then_some(asked)
}

fn electric_brake_bar(train: &Train) -> Option<Bar> {
    if !has_electric_brake(train) {
        return None;
    }
    let asked = (-train.controls().power).max(0.0);
    let bar = Bar {
        name: "Electric brake",
        value: "Off".to_owned(),
        ..Bar::default()
    };
    if let Some(count) = number(train, values::BRAKE_NOTCH_COUNT).filter(|&count| count > 0.0) {
        let notch = number(train, values::BRAKE_NOTCH).unwrap_or(0.0);
        let is_used = notch > 0.0 || asked > 0.0;
        return Some(Bar {
            value: if is_used {
                format!("Notch {notch:.0} of {count:.0}")
            } else {
                bar.value
            },
            share: notch / count,
            notches: count as u32,
            // The air brake works it too, without the lever.
            asked: (asked > 0.0)
                .then(|| other_notch(asked, notch, count))
                .flatten(),
            ..bar
        });
    }
    // Worked by the lever, or by the chosen speed.
    let is_holding = chosen_speed(train).is_some() && train.controls().power > 0.0;
    let share = if is_holding {
        number(train, values::ELECTRIC_BRAKE_EFFORT_SHARE).unwrap_or(0.0)
    } else {
        asked
    };
    Some(if share >= 0.005 {
        Bar {
            value: percentage(share),
            share,
            ..bar
        }
    } else {
        bar
    })
}

fn air_brake_bar(train: &Train) -> Option<Bar> {
    let equalising_bar = number(train, values::EQUALISING_RESERVOIR_BAR)?;
    let reduction = RELEASED_PIPE_BAR - equalising_bar;
    let service_share = reduction / (RELEASED_PIPE_BAR - FULL_SERVICE_PIPE_BAR);
    let emergency_share = (FULL_SERVICE_PIPE_BAR - equalising_bar) / FULL_SERVICE_PIPE_BAR;
    let (value, share) = if train.controls().brake == BrakeHandle::Emergency {
        ("Emergency".to_owned(), None)
    } else if service_share < 0.01 {
        ("Released".to_owned(), Some(0.0))
    } else {
        let applied = percentage(service_share.min(1.0));
        (format!("Applied {applied}"), None)
    };
    Some(Bar {
        name: "Air brake",
        value,
        share: share.unwrap_or(if service_share <= 1.0 {
            service_share.max(0.0) * FULL_SERVICE_SHARE
        } else {
            FULL_SERVICE_SHARE + emergency_share * (1.0 - FULL_SERVICE_SHARE)
        }),
        mark: Some(FULL_SERVICE_SHARE),
        ..Bar::default()
    })
}

fn direct_brake_bar(train: &Train) -> Option<Bar> {
    let own_lever = train.position(control_names::DIRECT_BRAKE)?;
    // Without an electric brake, the braking side of the power lever works it.
    let power_lever = if has_electric_brake(train) {
        0.0
    } else {
        -train.controls().power
    };
    let share = own_lever.max(power_lever).clamp(0.0, 1.0);
    Some(Bar {
        name: "Direct brake",
        value: if share < 0.005 {
            "Released".to_owned()
        } else {
            percentage(share)
        },
        share,
        ..Bar::default()
    })
}

fn show_bar(ui: &Ui, column: Rect, top: f32, bar: &Bar) {
    let painter = ui.painter();
    let text_y = top + NAME_HEIGHT / 2.0;
    let name_color = if bar.share > 0.0 {
        DARK.text
    } else {
        DARK.muted
    };
    show_text(
        ui,
        pos2(column.left(), text_y),
        Align2::LEFT_CENTER,
        bar.name,
        name_color,
    );
    show_text(
        ui,
        pos2(column.right(), text_y),
        Align2::RIGHT_CENTER,
        &bar.value,
        DARK.text,
    );

    let frame = Rect::from_min_size(
        pos2(column.left(), top + SCALE_TOP),
        vec2(column.width(), BAR_HEIGHT - SCALE_TOP),
    );
    show_field_frame(ui, frame, &DARK);
    let inside = frame.shrink(1.0);
    let place = |share: f64| inside.left() + share.clamp(0.0, 1.0) as f32 * inside.width();
    painter.rect_filled(
        Rect::from_x_y_ranges(inside.left()..=place(bar.share), inside.y_range()),
        CornerRadius::ZERO,
        DARK.text,
    );
    for notch in 1..bar.notches {
        painter.vline(
            place(f64::from(notch) / f64::from(bar.notches)),
            inside.y_range(),
            Stroke::new(1.0, DARK.window),
        );
    }
    if let Some(mark) = bar.mark {
        painter.vline(
            place(mark),
            frame.top() - MARK_LENGTH..=frame.bottom() + MARK_LENGTH,
            Stroke::new(1.0, DARK.muted),
        );
    }
    if let Some(asked) = bar.asked {
        let tip = pos2(place(asked), frame.bottom());
        painter.add(Shape::convex_polygon(
            vec![
                tip,
                tip + vec2(ASKED_SIZE, ASKED_SIZE),
                tip + vec2(-ASKED_SIZE, ASKED_SIZE),
            ],
            DARK.warning,
            Stroke::NONE,
        ));
    }
}
