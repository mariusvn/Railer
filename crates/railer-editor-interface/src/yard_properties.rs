//! The list of the yards, and the panel of one of their tracks. Mockup: docs/ui-mockups/editor-yards.html.

use egui::Color32;
use railer_sim::format::yard::{Siding, SidingId};

use super::EditorRun;
use super::colours::siding_colour;
use super::fields::Fields;
use super::names::find_siding;
use super::properties::show_delete;
use super::track_properties::{length_text, show_ends};
use railer_editor::commands::EditCommand;
use railer_editor::elements::ElementId;
use railer_editor::yards::{SidingUse, sites, train_length};
use railer_widgets::style::DARK;
use railer_widgets::widgets::ButtonKind;

const DIRECTIONS: [&str; 2] = ["Towards the end", "Towards the start"];

pub fn count_text(count: usize, name: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {name}{plural}")
}

/// When nothing is selected.
pub fn show_yards(fields: &mut Fields<'_>, run: &mut EditorRun<'_>) {
    let yard = &run.editor.content().yard;
    for (site, sidings) in sites(yard) {
        fields.show_heading(&format!("{site}, {}", count_text(sidings.len(), "track")));
        for siding in sidings {
            let trains = yard.standing_trains.iter();
            let train_count = trains.filter(|entry| entry.siding == siding.id).count();
            let note = match train_count {
                0 => String::new(),
                count => count_text(count, "train"),
            };
            let colour = siding_colour(SidingUse::of(siding));
            let length = length_text(siding.length());
            if fields.show_coloured_row(colour, &siding.name, &note, &length) {
                run.select(vec![ElementId::Siding(siding.id)]);
                run.view.must_frame = true;
            }
        }
        fields.show_rule();
    }
    let note = if yard.sidings.is_empty() {
        "This route has no yard yet. Drag along an existing track with Yard track, or build a whole yard with Yard."
    } else {
        "The name of a track starts with its yard: Nîmes A1 is in the yard of Nîmes."
    };
    fields.show_line(note, DARK.muted);
}

pub fn show_siding(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, id: SidingId) {
    let (editor, overlay) = (run.editor, run.overlay);
    let Some(siding) = find_siding(editor, id) else {
        return;
    };
    let Some(line) = overlay.line(siding.segment) else {
        return;
    };
    // An empty name would be refused by the format, with a longer explanation.
    let name = fields.show_name("Name", &siding.name, true);
    let name = name.filter(|name| !name.trim().is_empty());
    let usage = SidingUse::of(siding);
    let titles = SidingUse::ALL.map(SidingUse::title);
    let new_usage = fields
        .show_choice("Used for", usage.title(), &titles, true)
        .map(|index| SidingUse::ALL[index]);
    let range = (siding.start_distance, siding.end_distance);
    let ends = show_ends(fields, line, range, true);
    fields.show_value("Length", &length_text(siding.length()));
    fields.show_value("Track", &format!("Segment {}", siding.segment.0));
    let note = match usage {
        SidingUse::Wagons => "Contracts bring wagons here and take them away.",
        SidingUse::Depot => "The trains of the player are bought and left here.",
        SidingUse::KeptClear => "Nothing is left here: to run round a train, or to turn back.",
    };
    fields.show_note(note, DARK.muted);
    if name.is_some() || new_usage.is_some() || ends.is_some() {
        run.apply(EditCommand::ChangeSiding {
            siding: id,
            start_distance: ends.map(|(start, _)| start),
            end_distance: ends.map(|(_, end)| end),
            usage: new_usage,
            name,
        });
    }

    fields.show_rule();
    show_standing_trains(fields, run, siding);
    fields.show_rule();
    show_delete(fields, run);
}

/// When every selected element is a track of a yard.
pub fn show_use_of_all(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, elements: &[ElementId]) {
    let sidings: Vec<&Siding> = elements
        .iter()
        .filter_map(|element| match element {
            ElementId::Siding(id) => find_siding(run.editor, *id),
            _ => None,
        })
        .collect();
    let Some(first) = sidings.first().filter(|_| sidings.len() == elements.len()) else {
        return;
    };
    let usage = SidingUse::of(first);
    let is_mixed = sidings.iter().any(|one| SidingUse::of(one) != usage);
    let shown = if is_mixed { "Mixed" } else { usage.title() };
    let titles = SidingUse::ALL.map(SidingUse::title);
    if let Some(index) = fields.show_choice("Used for", shown, &titles, true) {
        let commands = sidings.iter().map(|siding| EditCommand::ChangeSiding {
            siding: siding.id,
            start_distance: None,
            end_distance: None,
            usage: Some(SidingUse::ALL[index]),
            name: None,
        });
        run.apply_all(commands.collect());
    }
}

/// Those that are there when a session starts.
fn show_standing_trains(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, siding: &Siding) {
    fields.show_heading("Trains that stand here");
    let (editor, catalogue) = (run.editor, run.catalogue);
    let titles: Vec<&str> = catalogue
        .trains
        .iter()
        .map(|train| train.name.as_str())
        .collect();
    let trains = editor.content().yard.standing_trains.iter().enumerate();
    for (index, entry) in trains.filter(|(_, entry)| entry.siding == siding.id) {
        let mut known = catalogue.trains.iter();
        let found = known.find(|train| train.file_name == entry.train);
        let name = found.map_or(entry.train.as_str(), |train| train.name.as_str());
        let change = |train, distance, is_forward| EditCommand::ChangeStandingTrain {
            index,
            train,
            distance,
            is_forward,
        };
        let inner = fields.ui.push_id(index, |ui| {
            let fields = &mut Fields {
                ui,
                edit: fields.edit,
            };
            if let Some(chosen) = fields.show_choice("Train", name, &titles, true) {
                let train = catalogue.trains[chosen].file_name.clone();
                return Some(change(Some(train), None, None));
            }
            let value = format!("{:.1}", entry.distance);
            if let Some(distance) = fields.show_number("From start", &value, "m", true) {
                let distance = distance.clamp(0.0, siding.length());
                return Some(change(None, Some(distance), None));
            }
            let direction = DIRECTIONS[usize::from(!entry.is_forward)];
            if let Some(chosen) = fields.show_choice("Front", direction, &DIRECTIONS, true) {
                return Some(change(None, None, Some(chosen == 0)));
            }
            let (text, colour) = room_taken(siding, entry.distance, train_length(&entry.train));
            fields.show_coloured_value("Takes", &text, colour);
            let remove = [("Remove this train", ButtonKind::Normal)];
            let is_removed = fields.show_buttons(&remove).is_some();
            is_removed.then_some(EditCommand::DeleteStandingTrain { index })
        });
        if let Some(command) = inner.inner {
            run.apply(command);
        }
        fields.show_rule();
    }
    let usual = catalogue.trains.iter().find(|train| {
        let content = train.content.as_ref();
        content.is_ok_and(|content| !content.is_powered && content.length < siding.length())
    });
    let is_possible = usual.is_some() && SidingUse::of(siding) != SidingUse::KeptClear;
    let kind = if is_possible {
        ButtonKind::Normal
    } else {
        ButtonKind::Disabled
    };
    if fields.show_buttons(&[("Add a train", kind)]).is_some()
        && let Some(train) = usual.filter(|_| is_possible)
    {
        run.apply(EditCommand::AddStandingTrain {
            train: train.file_name.clone(),
            siding: siding.id,
            distance: None,
            is_backward: false,
        });
    }
}

fn room_taken(siding: &Siding, distance: f64, length: Option<f64>) -> (String, Color32) {
    let Some(length) = length else {
        return ("its files cannot be read".to_owned(), DARK.danger);
    };
    let end = distance + length;
    let colour = if end > siding.length() {
        DARK.danger
    } else {
        DARK.text
    };
    (format!("{length:.0} m, up to {end:.0} m"), colour)
}
