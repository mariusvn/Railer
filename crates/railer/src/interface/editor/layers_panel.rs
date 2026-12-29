//! The layers of the route and those of the imported sources, with their licence.

use egui::{
    Align, Align2, Color32, CornerRadius, Id, Layout, Pos2, Rect, ScrollArea, Sense, Slider,
    Stroke, Ui, Vec2, pos2, vec2,
};

use super::EditorRun;
use super::colours::source_colour;
use super::fields::{PANEL_HEADER_HEIGHT, show_panel_header};
use crate::editor::control::ROUTE_LAYERS;
use crate::editor::layers::{Layer, LayerData, found_text};
use crate::editor::overlay::{SourceLook, source_look};
use crate::editor::view::EditorAction;
use crate::editor::workspace::LayerDisplay;
use crate::interface::style::{DARK, text_font};
use crate::interface::widgets::{
    allocate_row, child_ui, show_checkbox, show_slider, show_text, show_text_within,
};

/// In the order of `ROUTE_LAYERS`.
const ROUTE_LAYER_TITLES: [&str; 6] = [
    "Track",
    "Terrain",
    "Scenery",
    "Signals and signs",
    "Kilometre points",
    "Terrain layers",
];
/// Drawn by the renderer, which only knows how to show them entirely.
const TERRAIN_LAYER: usize = 1;
const ROW_HEIGHT: f32 = 24.0;
const HEADING_HEIGHT: f32 = 26.0;
const SWATCH_LEFT: f32 = 33.0;
const NAME_LEFT: f32 = 60.0;
const PADDING: f32 = 10.0;
const VALUE_WIDTH: f32 = 51.0;
const DETAILS_LEFT: f32 = 53.0;
const DETAILS_VALUE_LEFT: f32 = 110.0;
const OPACITIES: std::ops::RangeInclusive<u8> = 10..=100;

struct Row<'a> {
    id: &'a str,
    title: &'a str,
    source: Option<&'a Layer>,
    /// False for what the renderer always shows.
    can_be_hidden: bool,
}

pub fn show_layers(ui: &mut Ui, panel: Rect, run: &mut EditorRun<'_>) {
    ui.painter()
        .rect_filled(panel, CornerRadius::ZERO, DARK.window);
    if show_panel_header(ui, panel, "Layers") {
        run.view.panels.layers = false;
    }
    let body = panel.with_min_y(panel.top() + PANEL_HEADER_HEIGHT);
    if run.editor.is_blank() {
        let position = body.min + vec2(PADDING, 18.0);
        show_text(
            ui,
            position,
            Align2::LEFT_CENTER,
            "No data yet.",
            DARK.muted,
        );
        return;
    }
    let mut body_ui = child_ui(ui, body.min, body.size(), Layout::top_down(Align::Min));
    body_ui.spacing_mut().item_spacing = Vec2::ZERO;
    ScrollArea::vertical()
        .id_salt("layers")
        .auto_shrink(false)
        .show(&mut body_ui, |ui| {
            show_heading(ui, "Route");
            for (index, (id, title)) in ROUTE_LAYERS.into_iter().zip(ROUTE_LAYER_TITLES).enumerate()
            {
                let row = Row {
                    id,
                    title,
                    source: None,
                    can_be_hidden: index != TERRAIN_LAYER,
                };
                show_layer(ui, &row, run);
            }
            show_heading(ui, "Sources");
            let editor = run.editor;
            for (id, layer) in editor.layers().iter() {
                let row = Row {
                    id,
                    title: &layer.source.name,
                    source: Some(layer),
                    can_be_hidden: is_overlay(layer),
                };
                show_layer(ui, &row, run);
            }
        });
}

/// Drawn over the image or in the profile. The others are part of the terrain.
fn is_overlay(layer: &Layer) -> bool {
    matches!(layer.data, LayerData::Features(_))
        || source_look(&layer.source) == Some(SourceLook::Contours)
}

fn show_heading(ui: &mut Ui, title: &str) {
    let row = allocate_row(ui, HEADING_HEIGHT);
    let position = pos2(row.left() + PADDING, row.top() + 15.0);
    show_text(ui, position, Align2::LEFT_CENTER, title, DARK.muted);
}

fn show_layer(ui: &mut Ui, row: &Row<'_>, run: &mut EditorRun<'_>) {
    let rect = allocate_row(ui, ROW_HEIGHT);
    let response = ui.interact(rect, Id::unique(("layer", row.id)), Sense::click());
    let is_current = run.view.current_layer.as_deref() == Some(row.id);
    let mut display = run.editor.display(row.id);
    let found = row.source.map(|layer| found_text(&layer.data));
    let is_empty = found.as_deref() == Some("Nothing in this area");
    let is_shown = display.is_visible && !is_empty;

    if is_current || response.hovered() {
        let fill = if is_current { DARK.accent } else { DARK.hover };
        ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
    }
    let text_colour = match (is_current, is_shown) {
        (true, _) => DARK.on_accent,
        (false, true) => DARK.text,
        (false, false) => DARK.muted,
    };

    let box_place = rect.left_top() + vec2(PADDING, 0.0);
    let mut box_ui = child_ui(
        ui,
        box_place,
        vec2(20.0, ROW_HEIGHT),
        Layout::left_to_right(Align::Center),
    );
    if is_empty || !row.can_be_hidden {
        box_ui.disable();
    }
    let mut is_visible = is_shown;
    let is_changed = box_ui
        .push_id(row.id, |ui| {
            show_checkbox(ui, &mut is_visible, "", &DARK).changed()
        })
        .inner;
    if is_changed {
        display.is_visible = is_visible;
        run.actions
            .push(EditorAction::DisplayLayer(row.id.to_owned(), display));
    }
    if let Some(look) = row.source.and_then(|layer| source_look(&layer.source)) {
        let left_centre = pos2(rect.left() + SWATCH_LEFT, rect.center().y);
        show_swatch(ui, left_centre, look);
    }

    let name_rect = Rect::from_min_max(
        pos2(rect.left() + NAME_LEFT, rect.top()),
        pos2(rect.right() - VALUE_WIDTH - PADDING, rect.bottom()),
    );
    show_text_within(ui, name_rect, row.title, text_colour);
    let value = if is_empty {
        "none".to_owned()
    } else if is_shown {
        format!("{} %", display.opacity_percent)
    } else {
        String::new()
    };
    let position = rect.right_center() - vec2(PADDING, 0.0);
    show_text(ui, position, Align2::RIGHT_CENTER, &value, text_colour);

    let is_clicked = response.clicked();
    response.on_hover_text(row.title);
    if is_clicked || is_changed {
        run.view.current_layer = Some(row.id.to_owned());
    }
    if is_current {
        show_details(ui, row, display, found, run);
    }
}

fn show_swatch(ui: &Ui, left_centre: Pos2, look: SourceLook) {
    let colour = source_colour(look);
    let painter = ui.painter();
    let line = |from: f32, to: f32| {
        painter.hline(
            left_centre.x + from..=left_centre.x + to,
            left_centre.y,
            Stroke::new(2.0, colour),
        );
    };
    match look {
        SourceLook::RealTracks => {
            for start in [0.0, 7.0, 14.0] {
                line(start, start + 4.0);
            }
        }
        SourceLook::LinePoints => {
            let square = Rect::from_center_size(left_centre + vec2(10.0, 0.0), Vec2::splat(8.0));
            painter.rect_filled(square, CornerRadius::ZERO, colour);
        }
        SourceLook::LineData | SourceLook::Buildings | SourceLook::Water | SourceLook::Contours => {
            line(0.0, 20.0)
        }
    }
}

fn show_details(
    ui: &mut Ui,
    row: &Row<'_>,
    display: LayerDisplay,
    found: Option<String>,
    run: &mut EditorRun<'_>,
) {
    let mut lines: Vec<(&str, String)> = Vec::new();
    if let Some(layer) = row.source {
        let mut found = found.unwrap_or_default();
        if let LayerData::Features(features) = &layer.data
            && !features.skipped.is_empty()
        {
            found = format!("{found}, {} skipped", features.skipped.len());
        }
        let origin = server_of(&layer.source.address).unwrap_or("This computer");
        lines.extend([
            ("Found", found),
            ("From", origin.to_owned()),
            ("Licence", layer.source.licence.clone()),
            ("Credit", layer.source.attribution.clone()),
        ]);
    }

    let width = ui.available_width() - DETAILS_VALUE_LEFT - PADDING;
    let galleys: Vec<_> = lines
        .into_iter()
        .map(|(name, value)| {
            let galley = ui.painter().layout(value, text_font(), DARK.text, width);
            (name, galley)
        })
        .collect();
    let height = galleys
        .iter()
        .map(|(_, galley)| galley.size().y + 3.0)
        .sum::<f32>()
        + 14.0
        + 20.0;
    let area = allocate_row(ui, height);
    ui.painter()
        .rect_filled(area, CornerRadius::ZERO, DARK.field);

    let mut top = area.top() + 6.0;
    let value_left = area.left() + DETAILS_VALUE_LEFT;
    show_detail_name(ui, area, top, 20.0, "Opacity");
    let mut opacity = display.opacity_percent.max(*OPACITIES.start());
    let slider_rect = Rect::from_min_size(pos2(value_left, top), vec2(width, 20.0));
    let slider = Slider::new(&mut opacity, OPACITIES).step_by(5.0);
    if show_slider(ui, slider_rect, slider, row.can_be_hidden, &DARK) {
        let display = LayerDisplay {
            opacity_percent: opacity,
            ..display
        };
        run.actions
            .push(EditorAction::DisplayLayer(row.id.to_owned(), display));
    }
    top += 23.0;
    for (name, galley) in galleys {
        let height = galley.size().y;
        show_detail_name(ui, area, top, height, name);
        ui.painter()
            .galley(pos2(value_left, top), galley, DARK.text);
        top += height + 3.0;
    }
}

fn show_detail_name(ui: &Ui, area: Rect, top: f32, height: f32, name: &str) {
    let position = pos2(area.left() + DETAILS_LEFT, top + height / 2.0);
    show_text(ui, position, Align2::LEFT_CENTER, name, DARK.muted);
}

/// Of a network address.
pub fn server_of(address: &str) -> Option<&str> {
    let (_, after_scheme) = address.split_once("://")?;
    after_scheme.split(['/', '?']).next()
}

/// The credits of what is shown, those of the same owner put together.
pub fn attribution_text(run: &EditorRun<'_>) -> String {
    let mut owners: Vec<(&str, Vec<&str>)> = Vec::new();
    for (id, layer) in run.editor.layers().iter() {
        if !run.editor.display(id).is_visible {
            continue;
        }
        let mut parts = layer.source.attribution.split(", ");
        let owner = parts.next().unwrap_or_default();
        let known = match owners.iter().position(|(known, _)| *known == owner) {
            Some(index) => index,
            None => {
                owners.push((owner, Vec::new()));
                owners.len() - 1
            }
        };
        for part in parts {
            if !owners[known].1.contains(&part) {
                owners[known].1.push(part);
            }
        }
    }
    owners
        .into_iter()
        .filter(|(owner, _)| !owner.is_empty())
        .map(|(owner, parts)| {
            std::iter::once(owner)
                .chain(parts)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .collect::<Vec<_>>()
        .join(". ")
}

/// Faded by the opacity of its layer. Nothing when the layer is hidden.
pub fn layer_colour(run: &EditorRun<'_>, layer: &str, colour: Color32) -> Option<Color32> {
    let display = run.editor.display(layer);
    let opacity = f32::from(display.opacity_percent) / 100.0;
    display.is_visible.then(|| colour.gamma_multiply(opacity))
}
