//! The field of the map of a company that finds a station or a track by its name.

use egui::{
    Align2, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui,
};
use egui::{pos2, vec2};
use glam::DVec2;
use railer_play::simulation::Simulation;
use railer_widgets::style::STUDIO;

use super::line_map::{LineMap, flat};
use super::traffic_map::{CELL_PADDING, SELECTED_ROW, TEXT_SIZE};

const FIELD_WIDTH: f32 = 220.0;
const FIELD_HEIGHT: f32 = 24.0;
const LIST_WIDTH: f32 = 300.0;
const ROW_HEIGHT: f32 = 25.0;
const MOST_RESULTS: usize = 8;

#[derive(Default)]
pub(super) struct MapSearch {
    text: String,
}

struct Found {
    name: String,
    kind: String,
    place: DVec2,
}

impl MapSearch {
    /// Beside the buttons of the map. Returns the place that was chosen.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        viewer: Rect,
        beside: Pos2,
        map: &LineMap,
        simulation: &Simulation,
    ) -> Option<DVec2> {
        let size = vec2(FIELD_WIDTH, FIELD_HEIGHT);
        let field = Rect::from_min_size(pos2(beside.x + 8.0, viewer.top() + 8.0), size);
        let text_edit = TextEdit::singleline(&mut self.text)
            .hint_text("Find a station or a track")
            .font(FontId::proportional(TEXT_SIZE))
            .text_color(STUDIO.text)
            .background_color(STUDIO.field);
        let response = ui.place(field, text_edit);
        let found = find(&self.text, map, simulation);
        if found.is_empty() {
            return None;
        }
        // Enter takes the first one.
        let is_entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));

        let list = Rect::from_min_size(
            field.left_bottom() + vec2(0.0, 2.0),
            vec2(LIST_WIDTH, found.len() as f32 * ROW_HEIGHT + 2.0),
        );
        let painter = ui.painter().clone();
        painter.rect(
            list,
            CornerRadius::ZERO,
            STUDIO.window,
            Stroke::new(1.0, STUDIO.border),
            StrokeKind::Inside,
        );
        let mut chosen = is_entered.then_some(0);
        for (index, one) in found.iter().enumerate() {
            let row = Rect::from_min_size(
                list.min + vec2(1.0, 1.0 + index as f32 * ROW_HEIGHT),
                vec2(LIST_WIDTH - 2.0, ROW_HEIGHT),
            );
            let id = ui.make_persistent_id(("found", index));
            let response = ui.interact(row, id, Sense::click());
            if index == 0 || response.hovered() {
                painter.rect_filled(row, CornerRadius::ZERO, SELECTED_ROW);
            }
            if response.clicked() {
                chosen = Some(index);
            }
            let font = FontId::proportional(TEXT_SIZE);
            let left = pos2(row.left() + CELL_PADDING, row.center().y);
            painter.text(
                left,
                Align2::LEFT_CENTER,
                &one.name,
                font.clone(),
                STUDIO.text,
            );
            let right = pos2(row.right() - CELL_PADDING, row.center().y);
            painter.text(right, Align2::RIGHT_CENTER, &one.kind, font, STUDIO.muted);
        }
        let place = found.get(chosen?)?.place;
        self.text.clear();
        Some(place)
    }
}

/// Those that start with the text come first. Nothing without a text.
fn find(text: &str, map: &LineMap, simulation: &Simulation) -> Vec<Found> {
    let wanted = simple(text.trim());
    if wanted.is_empty() {
        return Vec::new();
    }
    let is_match = |name: &str| simple(name).contains(&wanted);
    let stations = map.stations().into_iter();
    let stations = stations
        .filter(|(station, _)| is_match(station))
        .filter_map(|(station, count)| {
            let plural = if count == 1 { "" } else { "s" };
            Some(Found {
                name: station.to_owned(),
                kind: format!("{count} track{plural}"),
                place: map.station_position(station)?,
            })
        });
    let sidings = simulation.yard().map_or(&[][..], |yard| &yard.sidings[..]);
    let network = &simulation.world.network;
    let sidings = sidings
        .iter()
        .filter(|siding| is_match(&siding.name))
        .filter_map(|siding| {
            let middle = f64::midpoint(siding.start_distance, siding.end_distance);
            let geometry = network.segment(siding.segment)?;
            Some(Found {
                name: siding.name.clone(),
                kind: "Yard track".to_owned(),
                place: flat(geometry.pose_at(middle).position),
            })
        });
    let mut found: Vec<Found> = stations.chain(sidings).collect();
    found.sort_by_key(|one| !simple(&one.name).starts_with(&wanted));
    found.truncate(MOST_RESULTS);
    found
}

/// Without capitals nor accents, so that `nimes` finds Nîmes.
fn simple(name: &str) -> String {
    let plain = |letter: char| match letter {
        'à' | 'â' | 'ä' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        '-' | '\'' => ' ',
        other => other,
    };
    name.chars()
        .flat_map(char::to_lowercase)
        .map(plain)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::simple;

    #[test]
    fn names_are_found_without_their_accents() {
        assert_eq!(simple("Nîmes A1"), "nimes a1");
        assert_eq!(simple("Prés-d'Arènes"), "pres d arenes");
    }
}
