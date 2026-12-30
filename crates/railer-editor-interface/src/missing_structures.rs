//! The panel of the bridges and the level crossings that the route does not have yet, in place of the
//! layers. Mockup: docs/ui-mockups/editor-structures.html, state "missing".

use std::collections::HashSet;
use std::sync::Arc;

use egui::{
    Align, Align2, CornerRadius, Id, Layout, Rect, ScrollArea, Sense, Ui, Vec2, pos2, vec2,
};
use glam::DVec3;
use railer_editor::commands::{EditCommand, NewStructure};
use railer_editor::structures::{StructureAxes, kind_of, outlines};
use railer_scenery::structures::fitting::{Fitted, FittedKind, is_taken};
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::structure::Structure;
use railer_widgets::style::DARK;
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, child_ui, show_button, show_checkbox, show_text, show_text_within,
};

use super::EditorRun;
use super::fields::{PANEL_HEADER_HEIGHT, show_panel_header};
use super::structure_properties::{STYLES, style_index};

const PADDING: f32 = 10.0;
const ROW_HEIGHT: f32 = 44.0;
const KINDS_HEIGHT: f32 = 36.0;
const FOOT_HEIGHT: f32 = 44.0;
const PLACE_LEFT: f32 = 34.0;
const NAME_LEFT: f32 = 96.0;
const KINDS: [(FittedKind, &str, &str); 3] = [
    (FittedKind::BridgeUnder, "Under", "Under the line"),
    (FittedKind::BridgeOver, "Over", "Over the line"),
    (FittedKind::LevelCrossing, "Crossings", "Level crossing"),
];

/// East and north, in centimetres: it stays the same after a new search.
type PlaceKey = [i64; 2];

struct Row {
    fitted: Fitted,
    /// Along the line, then its text.
    kilometre_point: String,
}

#[derive(Default)]
pub struct MissingStructures {
    rows: Vec<Row>,
    /// What the rows come from, to list them again.
    source: Option<(Arc<SceneryFile>, usize)>,
    hidden_kinds: HashSet<usize>,
    left_out: HashSet<PlaceKey>,
    current: Option<PlaceKey>,
}

fn key_of(fitted: &Fitted) -> PlaceKey {
    fitted.position.map(|value| (value * 100.0).round() as i64)
}

fn kind_index(fitted: &Fitted) -> usize {
    let kind = kind_of(&fitted.structure);
    KINDS
        .iter()
        .position(|(known, ..)| *known == kind)
        .unwrap_or(0)
}

fn size_text(structure: &Structure) -> String {
    match structure {
        Structure::Bridge(bridge) => {
            let style = STYLES[style_index(bridge.style)].to_lowercase();
            let piers = match bridge.piers.len() {
                0 => String::new(),
                1 => ", 1 pier".to_owned(),
                count => format!(", {count} piers"),
            };
            let length = bridge.length();
            let decimals = usize::from(length < 20.0);
            format!("{length:.decimals$} m, {style}{piers}")
        }
        Structure::LevelCrossing(crossing) => {
            let tracks = match crossing.tracks.len() {
                1 => "1 track".to_owned(),
                count => format!("{count} tracks"),
            };
            format!("{:.1} m wide, {tracks}", crossing.road_width)
        }
        Structure::RetainingWall(_) | Structure::TunnelPortal(_) | Structure::Tunnel(_) => {
            String::new()
        }
    }
}

impl MissingStructures {
    fn refresh(&mut self, run: &EditorRun<'_>) {
        let Some(found) = run.editor.found_structures() else {
            return;
        };
        let scenery = &run.editor.content().scenery;
        let search = Arc::as_ptr(&found) as usize;
        let is_known = self
            .source
            .as_ref()
            .is_some_and(|(known, number)| Arc::ptr_eq(known, scenery) && *number == search);
        if is_known {
            return;
        }
        self.source = Some((Arc::clone(scenery), search));
        let missing = found
            .proposals
            .iter()
            .filter(|fitted| !is_taken(scenery, fitted.position));
        let mut rows: Vec<(String, f64, Fitted)> = missing
            .map(|fitted| {
                let line = run.overlay.nearest_line(fitted.position.into());
                let (text, place) = line.map_or_else(Default::default, |(line, distance, _)| {
                    let text = line.place_text(distance);
                    let place = text.replace(',', "").parse().unwrap_or(0.0);
                    (text, place)
                });
                (text, place, fitted.clone())
            })
            .collect();
        rows.sort_by(|first, second| first.1.total_cmp(&second.1));
        self.rows = rows
            .into_iter()
            .map(|(kilometre_point, _, fitted)| Row {
                fitted,
                kilometre_point,
            })
            .collect();
    }

    /// The one chosen in the list, for the map.
    pub fn current(&self) -> Option<&Fitted> {
        let current = self.current?;
        let mut rows = self.rows.iter().map(|row| &row.fitted);
        rows.find(|fitted| key_of(fitted) == current)
    }

    pub fn show(&mut self, ui: &mut Ui, panel: Rect, run: &mut EditorRun<'_>) {
        ui.painter()
            .rect_filled(panel, CornerRadius::ZERO, DARK.window);
        if show_panel_header(ui, panel, "Missing structures") {
            run.view.shows_missing_structures = false;
            self.current = None;
        }
        self.refresh(run);
        let body = panel.with_min_y(panel.top() + PANEL_HEADER_HEIGHT);
        if self.rows.is_empty() {
            let text = if self.source.is_none() || run.editor.is_searching_structures() {
                "Looking along the line."
            } else {
                "Every road that meets the track has one."
            };
            let position = body.min + vec2(PADDING, 18.0);
            show_text(ui, position, Align2::LEFT_CENTER, text, DARK.muted);
            return;
        }
        self.show_kinds(ui, body.with_max_y(body.top() + KINDS_HEIGHT));
        let list = Rect::from_min_max(
            body.min + vec2(0.0, KINDS_HEIGHT),
            body.max - vec2(0.0, FOOT_HEIGHT),
        );
        self.show_rows(ui, list, run);
        self.show_foot(ui, body.with_min_y(list.bottom()), run);
    }

    fn show_kinds(&mut self, ui: &mut Ui, area: Rect) {
        let mut left = area.left() + PADDING;
        for (index, (_, title, _)) in KINDS.iter().enumerate() {
            let count = self
                .rows
                .iter()
                .filter(|row| kind_index(&row.fitted) == index);
            let title = format!("{title}, {}", count.count());
            let width = [94.0, 88.0, 110.0][index];
            let place = pos2(left, area.top() + 5.0);
            let layout = Layout::left_to_right(Align::Center);
            let mut box_ui = child_ui(ui, place, vec2(width, FIELD_HEIGHT), layout);
            let mut is_shown = !self.hidden_kinds.contains(&index);
            if show_checkbox(&mut box_ui, &mut is_shown, &title, &DARK).changed() {
                if is_shown {
                    self.hidden_kinds.remove(&index);
                } else {
                    self.hidden_kinds.insert(index);
                }
            }
            left += width;
        }
    }

    fn show_rows(&mut self, ui: &mut Ui, area: Rect, run: &mut EditorRun<'_>) {
        let shown: Vec<usize> = (0..self.rows.len())
            .filter(|&index| {
                let kind = kind_index(&self.rows[index].fitted);
                !self.hidden_kinds.contains(&kind)
            })
            .collect();
        let mut body = child_ui(ui, area.min, area.size(), Layout::top_down(Align::Min));
        body.spacing_mut().item_spacing = Vec2::ZERO;
        let scroll = ScrollArea::vertical()
            .id_salt("missing structures")
            .auto_shrink(false);
        scroll.show_rows(&mut body, ROW_HEIGHT, shown.len(), |ui, range| {
            for &index in &shown[range] {
                self.show_row(ui, index, run);
            }
        });
    }

    fn show_row(&mut self, ui: &mut Ui, index: usize, run: &mut EditorRun<'_>) {
        let row = &self.rows[index];
        let key = key_of(&row.fitted);
        let size = vec2(ui.available_width(), ROW_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let response = ui.interact(rect, Id::unique(("missing", key)), Sense::click());
        let is_current = self.current == Some(key);
        if is_current || response.hovered() {
            let fill = if is_current { DARK.accent } else { DARK.hover };
            ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
        }
        let (text, muted) = if is_current {
            (DARK.on_accent, DARK.on_accent)
        } else {
            (DARK.text, DARK.muted)
        };
        let first_line = rect.with_max_y(rect.center().y + 2.0);
        let place = first_line.with_min_x(rect.left() + PLACE_LEFT);
        show_text_within(ui, place, &row.kilometre_point, text);
        let name = first_line.with_min_x(rect.left() + NAME_LEFT);
        let (.., title) = KINDS[kind_index(&row.fitted)];
        show_text_within(ui, name, title, text);
        let second_line = rect
            .with_min_y(rect.center().y - 2.0)
            .with_min_x(rect.left() + NAME_LEFT);
        show_text_within(ui, second_line, &size_text(&row.fitted.structure), muted);

        let box_place = pos2(rect.left() + PADDING, first_line.center().y - 14.0);
        let layout = Layout::left_to_right(Align::Center);
        let mut box_ui = child_ui(ui, box_place, vec2(20.0, FIELD_HEIGHT), layout);
        let mut is_chosen = !self.left_out.contains(&key);
        let is_changed = box_ui
            .push_id(key, |ui| {
                show_checkbox(ui, &mut is_chosen, "", &DARK).changed()
            })
            .inner;
        if is_changed {
            if is_chosen {
                self.left_out.remove(&key);
            } else {
                self.left_out.insert(key);
            }
        } else if response.clicked() {
            let axes = StructureAxes::new(
                row.fitted.position,
                row.fitted.altitude,
                row.fitted.heading_degrees,
            );
            let places: Vec<DVec3> = outlines(&row.fitted.structure)
                .into_iter()
                .flatten()
                .map(|point| axes.world(point))
                .collect();
            run.view.frame_places = places;
            run.select(Vec::new());
            self.current = Some(key);
        }
    }

    fn show_foot(&mut self, ui: &mut Ui, area: Rect, run: &mut EditorRun<'_>) {
        let chosen: Vec<&Fitted> = self
            .rows
            .iter()
            .map(|row| &row.fitted)
            .filter(|fitted| {
                !self.hidden_kinds.contains(&kind_index(fitted))
                    && !self.left_out.contains(&key_of(fitted))
            })
            .collect();
        let one = self.current();
        let top = area.top() + 8.0;
        let all_rect =
            Rect::from_min_size(pos2(area.left() + PADDING, top), vec2(110.0, FIELD_HEIGHT));
        let one_rect = Rect::from_min_size(
            all_rect.right_top() + vec2(6.0, 0.0),
            vec2(130.0, FIELD_HEIGHT),
        );
        let kind = if chosen.is_empty() {
            ButtonKind::Disabled
        } else {
            ButtonKind::Primary
        };
        let title = format!("Place {}", chosen.len());
        let places_all = show_button(ui, all_rect, "place all", &title, kind, &DARK);
        let kind = if one.is_some() {
            ButtonKind::Normal
        } else {
            ButtonKind::Disabled
        };
        let places_one = show_button(ui, one_rect, "place one", "Place only this", kind, &DARK);
        let placed: Vec<&Fitted> = if places_all {
            chosen
        } else if places_one {
            one.into_iter().collect()
        } else {
            return;
        };
        run.apply_all(place_commands(&placed));
        self.current = None;
    }
}

/// What the tracks need to be marked as, where they are not yet.
pub fn opening_commands(fitted: &Fitted) -> Vec<EditCommand> {
    let openings = fitted.openings.iter();
    openings
        .map(|opening| EditCommand::SetStructure {
            segment: opening.segment,
            start_distance: opening.start_distance,
            end_distance: opening.end_distance,
            kind: Some(opening.kind),
        })
        .collect()
}

/// The bridges and the tunnels that the tracks need come first: the last command names the change.
pub fn place_commands(placed: &[&Fitted]) -> Vec<EditCommand> {
    let mut commands: Vec<EditCommand> = placed
        .iter()
        .flat_map(|fitted| opening_commands(fitted))
        .collect();
    commands.push(EditCommand::AddStructures {
        structures: placed
            .iter()
            .map(|fitted| NewStructure::from(*fitted))
            .collect(),
    });
    commands
}
