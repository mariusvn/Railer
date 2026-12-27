//! Properties of the signals and of the signs.

use railer_import::RailwayPoint;
use railer_sim::format::track::{
    SegmentId, SignId, SignKind, SignalId, SignalKind, SignalMount, TravelDirection,
};

use super::EditorRun;
use super::comparison::official_signal;
use super::fields::{Fields, SourceRow};
use super::names::{find_sign, find_signal};
use super::properties::show_delete;
use super::tool_row::{
    MOUNTS, REDUCED_SPEEDS, SIGN_KIND_TITLES, SIGNAL_KINDS, USUAL_SIGN_SPEED, sign_kind,
    sign_kind_title, sign_speed,
};
use crate::editor::commands::EditCommand;
use crate::editor::elements::ElementId;
use crate::editor::overlay::{LineSample, SegmentLine, kilometre_text, thousands};
use crate::editor::signals::{BlockEnd, destination_name, is_increasing, signal_name};
use crate::editor::survey::plan;
use crate::interface::style::DARK;
use crate::interface::widgets::ButtonKind;

/// Beyond, a signal is probably at a wrong place, in metres.
const LARGEST_DEVIATION: f64 = 20.0;

/// Where a signal or a sign is.
#[derive(Clone, Copy)]
struct Place {
    segment: SegmentId,
    distance: f64,
    direction: TravelDirection,
    mount: SignalMount,
}

/// What was just changed in it.
#[derive(Default)]
struct PlaceChange {
    distance: Option<f64>,
    direction: Option<TravelDirection>,
    mount: Option<SignalMount>,
}

impl PlaceChange {
    fn is_empty(&self) -> bool {
        self.distance.is_none() && self.direction.is_none() && self.mount.is_none()
    }
}

/// "Direction" and "Stands".
fn show_direction(fields: &mut Fields<'_>, run: &EditorRun<'_>, place: Place) -> PlaceChange {
    let (survey, layers) = (run.editor.survey(), run.editor.layers());
    let Place {
        segment, distance, ..
    } = place;
    let mut directions = [TravelDirection::Forward, TravelDirection::Backward];
    // Towards the increasing kilometre points first.
    if is_increasing(survey, layers, segment, distance, directions[0]) == Some(false) {
        directions.reverse();
    }
    let titles = directions.map(|direction| {
        let destination = destination_name(survey, layers, segment, distance, direction);
        format!("Towards {destination}")
    });
    let options = titles.each_ref().map(String::as_str);
    let selected = options[usize::from(place.direction != directions[0])];
    let direction = fields
        .show_choice("Direction", selected, &options, true)
        .map(|index| directions[index]);

    let titles = MOUNTS.map(|(_, title)| title);
    let selected = MOUNTS.iter().find(|(mount, _)| *mount == place.mount);
    let mount = fields
        .show_choice(
            "Stands",
            selected.map_or("", |(_, title)| *title),
            &titles,
            true,
        )
        .map(|index| MOUNTS[index].0);
    PlaceChange {
        distance: None,
        direction,
        mount,
    }
}

/// "Track" and the kilometre point. Returns the new distance.
fn show_track_place(fields: &mut Fields<'_>, line: &SegmentLine, place: Place) -> Option<f64> {
    fields.show_value("Track", &format!("Segment {}", place.segment.0));
    let value = line.place_text(place.distance);
    fields
        .show_number(line.place_name(), &value, "", true)
        .map(|kilometres| line.distance_at(kilometres * 1000.0))
}

fn show_deviation(
    fields: &mut Fields<'_>,
    run: &EditorRun<'_>,
    sample: &LineSample,
    kilometre_point: Option<f64>,
) {
    let place = run.editor.layers().kilometre_place(plan(sample.position));
    let Some((official, place)) = kilometre_point.zip(place) else {
        fields.show_heading("Deviation from the sources");
        fields.show_line("No imported source has it here.", DARK.text);
        return;
    };
    let deviation = (official - place.kilometre_point).abs();
    fields.show_sources(&[SourceRow {
        source: "SNCF 2018, position".to_owned(),
        value: format!("KP {}", kilometre_text(official)),
        deviation: format!("{deviation:.0} m"),
        is_too_far: deviation > LARGEST_DEVIATION,
    }]);
}

pub fn show_signal(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, id: SignalId) {
    let (editor, overlay) = (run.editor, run.overlay);
    let Some(signal) = find_signal(editor, id) else {
        return;
    };
    let Some(line) = overlay.line(signal.segment) else {
        return;
    };
    let place = Place {
        segment: signal.segment,
        distance: signal.distance,
        direction: signal.direction,
        mount: signal.mount,
    };
    let titles = SIGNAL_KINDS.map(|(_, title)| title);
    let selected = SIGNAL_KINDS.iter().find(|(kind, _)| *kind == signal.kind);
    let kind = fields
        .show_choice(
            "Kind",
            selected.map_or("", |(_, title)| *title),
            &titles,
            true,
        )
        .map(|index| SIGNAL_KINDS[index].0);
    let name = fields.show_name("Name", &signal.name, true);
    let mut change = show_direction(fields, run, place);
    let titles = REDUCED_SPEEDS.map(|(_, title)| title);
    let selected = signal
        .shows_reduced_speed
        .map_or_else(|| titles[0].to_owned(), |speed| speed.to_string());
    let shows_reduced_speed = fields
        .show_choice("Reduced speed", &selected, &titles, true)
        .map(|index| REDUCED_SPEEDS[index].0.unwrap_or(0));
    change.distance = show_track_place(fields, line, place);
    if kind.is_some() || name.is_some() || shows_reduced_speed.is_some() || !change.is_empty() {
        run.apply(EditCommand::ChangeSignal {
            signal: id,
            name,
            kind,
            distance: change.distance,
            direction: change.direction,
            mount: change.mount,
            shows_reduced_speed,
        });
    }

    fields.show_rule();
    let next_signal = show_block(fields, run);

    fields.show_rule();
    let sample = line.at(signal.distance);
    let is_increasing = is_increasing(
        editor.survey(),
        editor.layers(),
        place.segment,
        place.distance,
        place.direction,
    );
    let code = match signal.kind {
        SignalKind::Block => "S",
        SignalKind::ProtectedStop => "CARRE",
        SignalKind::Shunting => "CV",
    };
    let has_code = |point: &RailwayPoint| point.category.as_deref() == Some(code);
    let official = is_increasing.and_then(|is_increasing| {
        let same_name = official_signal(run, &sample, is_increasing, |point| {
            has_code(point) && plate_text(point) == signal.name
        });
        same_name.or_else(|| official_signal(run, &sample, is_increasing, has_code))
    });
    show_deviation(fields, run, &sample, official);
    match next_signal {
        Some(next) => match fields.show_buttons(&[
            ("Next signal", ButtonKind::Normal),
            ("Delete", ButtonKind::Normal),
        ]) {
            Some(0) => run.select(vec![ElementId::Signal(next)]),
            Some(_) => run.delete_selection(),
            None => {}
        },
        None => show_delete(fields, run),
    }
}

/// Returns the signal at its end.
fn show_block(fields: &mut Fields<'_>, run: &EditorRun<'_>) -> Option<SignalId> {
    fields.show_heading("Block");
    let Some(block) = run.overlay.block() else {
        let text = "Unknown: two connected tracks do not meet.";
        fields.show_line(text, DARK.warning);
        return None;
    };
    let mut next_signal = None;
    let end = match block.end {
        BlockEnd::Signal(id) => {
            next_signal = Some(id);
            find_signal(run.editor, id).map_or_else(String::new, |signal| {
                let name = signal_name(signal);
                run.overlay.line(signal.segment).map_or_else(
                    || name.clone(),
                    |line| {
                        let place = line.place_text(signal.distance);
                        format!("{name}, {} {place}", line.place_name())
                    },
                )
            })
        }
        BlockEnd::Switch(id) => format!("Switch {}", id.0),
        BlockEnd::TrackEnd => "End of the route".to_owned(),
    };
    fields.show_value("Ends at", &end);
    fields.show_value("Length", &format!("{} m", thousands(block.length, 0)));
    let switches: Vec<String> = block.switches.iter().map(|id| id.0.to_string()).collect();
    let switches = if switches.is_empty() {
        "None".to_owned()
    } else {
        switches.join(", ")
    };
    fields.show_value("Switches", &switches);
    next_signal
}

pub fn show_sign(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, id: SignId) {
    let (editor, overlay) = (run.editor, run.overlay);
    let Some(sign) = find_sign(editor, id) else {
        return;
    };
    let Some(line) = overlay.line(sign.segment) else {
        return;
    };
    let place = Place {
        segment: sign.segment,
        distance: sign.distance,
        direction: sign.direction,
        mount: sign.mount,
    };
    let title = sign_kind_title(&sign.kind);
    let mut kind = fields
        .show_choice("Kind", title, &SIGN_KIND_TITLES, true)
        .map(|index| {
            let speed = match sign.kind {
                SignKind::SpeedAnnounced(speed) | SignKind::SpeedStarts(speed) => speed,
                _ => USUAL_SIGN_SPEED,
            };
            sign_kind(index, speed, String::new())
        });
    match &sign.kind {
        SignKind::SpeedAnnounced(speed) | SignKind::SpeedStarts(speed) => {
            let typed = fields.show_number("Speed", &speed.to_string(), "km/h", true);
            if let Some(speed) = typed.map(sign_speed) {
                kind = Some(match sign.kind {
                    SignKind::SpeedStarts(_) => SignKind::SpeedStarts(speed),
                    _ => SignKind::SpeedAnnounced(speed),
                });
            }
        }
        SignKind::Plate(text) => {
            let typed = fields.show_name("Text", text, true);
            kind = typed.map(SignKind::Plate).or(kind);
        }
        SignKind::ZoneStarts | SignKind::ZoneEnds | SignKind::StopBoard => {}
    }
    let mut change = show_direction(fields, run, place);
    change.distance = show_track_place(fields, line, place);
    if kind.is_some() || !change.is_empty() {
        run.apply(EditCommand::ChangeSign {
            sign: id,
            kind,
            distance: change.distance,
            direction: change.direction,
            mount: change.mount,
        });
    }

    fields.show_rule();
    let sample = line.at(sign.distance);
    let is_increasing = is_increasing(
        editor.survey(),
        editor.layers(),
        place.segment,
        place.distance,
        place.direction,
    );
    let official = is_increasing.and_then(|is_increasing| {
        official_signal(run, &sample, is_increasing, |point| {
            is_same_sign(&sign.kind, point)
        })
    });
    show_deviation(fields, run, &sample, official);
    show_delete(fields, run);
}

/// The spaces differ from one record to the next: the import takes them out.
fn plate_text(point: &RailwayPoint) -> String {
    let name = point.name.as_deref().unwrap_or_default();
    name.split_whitespace().collect()
}

/// Codes of the SNCF, as in the import.
fn is_same_sign(kind: &SignKind, point: &RailwayPoint) -> bool {
    let code = point.category.as_deref().unwrap_or_default();
    match kind {
        SignKind::SpeedAnnounced(_) => code.starts_with("TIV D"),
        SignKind::SpeedStarts(_) => code.starts_with("TIV R"),
        SignKind::ZoneStarts => code == "Z",
        SignKind::ZoneEnds => code == "R",
        SignKind::StopBoard => code == "GA",
        SignKind::Plate(text) => code == text || plate_text(point) == *text,
    }
}
