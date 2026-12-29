//! The list of the terrain layers, with their groups, and what can be done with the chosen ones.
//! Mockup: docs/ui-mockups/editor-terrain.html.

use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Pos2, Rect, Response, ScrollArea,
    Sense, Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use railer_sim::format::scenery::SceneryId;
use railer_sim::format::terrain_layers::{
    ClearedKind, HeightChange, TerrainEffect, TerrainEffectKind, TerrainGroup, TerrainGroupId,
    TerrainLayer, TerrainShape,
};

use super::EditorRun;
use super::colours::SELECTED;
use super::fields::{PANEL_HEADER_HEIGHT, show_panel_title};
use super::names::material_look;
use crate::editor::Editor;
use crate::editor::commands::EditCommand;
use crate::editor::elements::ElementId;
use crate::editor::view::Tool;
use crate::interface::style::{DARK, heading_font, text_font};
use crate::interface::widgets::{
    ButtonKind, FIELD_HEIGHT, allocate_row, child_ui, show_button, show_checkbox, show_paragraph,
    show_text, show_text_in, text_width,
};

const ACTIONS_HEIGHT: f32 = 39.0;
const LAYER_HEIGHT: f32 = 44.0;
const GROUP_HEIGHT: f32 = 30.0;
const PADDING: f32 = 10.0;
/// Of the drawing of the shape, or of the arrow of a group.
const GLYPH_LEFT: f32 = 34.0;
const NAME_LEFT: f32 = 64.0;
/// Of the layers of a group.
const INDENT: f32 = 18.0;
const EFFECT_SIZE: f32 = 13.0;
/// Metres east and north between a copy and its original.
const COPY_OFFSET: [f64; 2] = [30.0, -30.0];
const EMPTY_TEXT: &str = "No layer yet. Draw a shape with the tools above: it changes the ground, \
                          its material or what stands on it.";

#[derive(Default)]
pub struct TerrainList {
    /// The row being dragged.
    carried: Option<Carried>,
}

#[derive(Clone, Copy)]
enum Carried {
    Layer(SceneryId),
    Group(TerrainGroupId),
}

#[derive(Clone, Copy)]
pub enum LayerAction {
    Up,
    Down,
    Group,
    Copy,
    Delete,
}

/// The selected group, and the selected layers or those of that group, from the top of the list.
pub fn chosen_layers(editor: &Editor) -> (Option<TerrainGroupId>, Vec<SceneryId>) {
    let selection = editor.selection();
    let group = match selection {
        [ElementId::TerrainGroup(id)] => Some(*id),
        _ => None,
    };
    let layers = &editor.content().scenery.terrain_layers;
    let ids = layers
        .iter()
        .filter(|layer| {
            if group.is_some() {
                layer.group == group
            } else {
                selection.contains(&ElementId::Scenery(layer.id))
            }
        })
        .map(|layer| layer.id)
        .collect();
    (group, ids)
}

fn can_move(layers: &[Arc<TerrainLayer>], ids: &[SceneryId], is_group: bool, is_up: bool) -> bool {
    let end = if is_up { layers.first() } else { layers.last() };
    let is_at_end = end.is_some_and(|layer| ids.contains(&layer.id));
    let first = layers.iter().find(|layer| ids.contains(&layer.id));
    // The first and the last layers can still leave their group.
    first.is_some_and(|first| !is_at_end || (!is_group && first.group.is_some()))
}

/// The first layer from `target` that does not move: the moved ones go just above it.
fn layer_from(layers: &[Arc<TerrainLayer>], ids: &[SceneryId], target: usize) -> Option<SceneryId> {
    let mut rest = layers.iter().skip(target);
    let found = rest.find(|layer| !ids.contains(&layer.id));
    found.map(|layer| layer.id)
}

/// Where the chosen layers go for one step, and their group there.
fn one_step(
    layers: &[Arc<TerrainLayer>],
    ids: &[SceneryId],
    is_group: bool,
    is_up: bool,
) -> Option<(Option<SceneryId>, Option<TerrainGroupId>)> {
    if !can_move(layers, ids, is_group, is_up) {
        return None;
    }
    let first = layers.iter().position(|layer| ids.contains(&layer.id))?;
    let last = layers.iter().rposition(|layer| ids.contains(&layer.id))?;
    let group = layers[first].group;
    let neighbour = if is_up {
        first.checked_sub(1).and_then(|index| layers.get(index))
    } else {
        layers.get(last + 1)
    };
    let beyond = neighbour.and_then(|layer| layer.group);
    // Where they are, to only change their group.
    let here = if is_up { first } else { last + 1 };
    let (target, new_group) = if !is_group && group.is_some() && beyond != group {
        (here, None)
    } else if !is_group && group.is_none() && beyond.is_some() {
        (here, beyond)
    } else {
        // A group jumps over the whole of another one.
        let jumped = beyond.filter(|_| is_group);
        let is_jumped = |layer: &Arc<TerrainLayer>| layer.group == jumped;
        let target = match (jumped, is_up) {
            (Some(_), true) => layers.iter().position(is_jumped)?,
            (Some(_), false) => layers.iter().rposition(is_jumped)? + 1,
            (None, true) => first.checked_sub(1)?,
            (None, false) => last + 2,
        };
        (target, group)
    };
    Some((layer_from(layers, ids, target), new_group))
}

/// Nothing when it is not possible. Grouping a selected group removes it.
pub fn act_on_layers(run: &mut EditorRun<'_>, action: LayerAction) {
    let editor = run.editor;
    let layers = &editor.content().scenery.terrain_layers;
    let (group, ids) = chosen_layers(editor);
    if ids.is_empty() {
        return;
    }
    let elements = || -> Vec<ElementId> { ids.iter().copied().map(ElementId::Scenery).collect() };
    match action {
        LayerAction::Up | LayerAction::Down => {
            let is_up = matches!(action, LayerAction::Up);
            if let Some((before, group)) = one_step(layers, &ids, group.is_some(), is_up) {
                run.apply(EditCommand::MoveTerrainLayers {
                    layers: ids,
                    before,
                    group,
                });
            }
        }
        LayerAction::Group => {
            if let Some(group) = group {
                let selection = elements();
                run.apply(EditCommand::UngroupTerrainLayers { group });
                run.select(selection);
            } else {
                run.apply(EditCommand::GroupTerrainLayers {
                    layers: ids,
                    name: "New group".to_owned(),
                });
            }
        }
        LayerAction::Copy => run.apply(EditCommand::CopyTerrainLayers {
            layers: ids,
            offset: COPY_OFFSET,
        }),
        LayerAction::Delete => {
            let first = layers.iter().position(|layer| ids.contains(&layer.id));
            let mut kept = layers.iter().filter(|layer| !ids.contains(&layer.id));
            let count = kept.clone().count();
            let next = kept.nth(first.unwrap_or(0).min(count.saturating_sub(1)));
            let elements = match group {
                Some(group) => vec![ElementId::TerrainGroup(group)],
                None => elements(),
            };
            run.apply(EditCommand::Delete { elements });
            if let Some(next) = next {
                run.select(vec![ElementId::Scenery(next.id)]);
            }
        }
    }
}

impl TerrainList {
    pub fn show(&mut self, ui: &mut Ui, panel: Rect, run: &mut EditorRun<'_>) {
        ui.painter()
            .rect_filled(panel, CornerRadius::ZERO, DARK.window);
        show_panel_title(ui, panel, "Terrain layers");
        let actions = panel.with_min_y(panel.bottom() - ACTIONS_HEIGHT);
        let body = panel
            .with_min_y(panel.top() + PANEL_HEADER_HEIGHT)
            .with_max_y(actions.top());
        let mut body_ui = child_ui(ui, body.min, body.size(), Layout::top_down(Align::Min));
        body_ui.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical()
            .id_salt("terrain layers")
            .auto_shrink(false)
            .show(&mut body_ui, |ui| self.show_rows(ui, run));
        show_actions(ui, actions, run);
    }

    fn show_rows(&mut self, ui: &mut Ui, run: &mut EditorRun<'_>) {
        let editor = run.editor;
        let scenery = &editor.content().scenery;
        let layers = &scenery.terrain_layers;
        let (chosen_group, chosen) = chosen_layers(editor);
        show_fixed_row(ui, "Track earthworks", false);
        // The rows where something can be dropped.
        let mut places = Vec::with_capacity(layers.len());
        let mut open = None;
        for layer in layers {
            let group = layer
                .group
                .and_then(|id| scenery.terrain_groups.iter().find(|group| group.id == id));
            if let Some(group) = group
                && open != Some(group.id)
            {
                let count = layers
                    .iter()
                    .filter(|known| known.group == Some(group.id))
                    .count();
                let is_chosen = chosen_group == Some(group.id);
                let (rect, response) = show_group_row(ui, run, group, count, is_chosen);
                places.push((rect, Carried::Group(group.id)));
                if response.drag_started() {
                    self.carried = Some(Carried::Group(group.id));
                }
            }
            open = group.map(|group| group.id);
            if group.is_some_and(|group| run.view.terrain.closed_groups.contains(&group.id)) {
                continue;
            }
            let is_chosen = chosen_group.is_none() && chosen.contains(&layer.id);
            let (rect, response) = show_layer_row(ui, run, layer, group, is_chosen);
            places.push((rect, Carried::Layer(layer.id)));
            if response.drag_started() {
                self.carried = Some(Carried::Layer(layer.id));
            }
        }
        if layers.is_empty() {
            let top_left = ui.cursor().min + Vec2::splat(PADDING);
            let width = ui.available_width() - 2.0 * PADDING;
            let bottom = show_paragraph(ui, top_left, width, EMPTY_TEXT, DARK.muted);
            allocate_row(ui, bottom - top_left.y + 2.0 * PADDING);
        }
        show_fixed_row(ui, "Imported ground, never changed", true);
        self.follow_drag(ui, run, &places);
    }

    fn follow_drag(&mut self, ui: &Ui, run: &mut EditorRun<'_>, places: &[(Rect, Carried)]) {
        let Some(carried) = self.carried else {
            return;
        };
        let (pointer, is_down) =
            ui.input(|input| (input.pointer.latest_pos(), input.pointer.primary_down()));
        let is_inside = |pointer: &Pos2| ui.clip_rect().x_range().contains(pointer.x);
        let Some(pointer) = pointer.filter(is_inside) else {
            if !is_down {
                self.carried = None;
            }
            return;
        };
        let below = places
            .iter()
            .position(|(rect, _)| pointer.y < rect.center().y);
        if is_down {
            let line = match below {
                Some(index) => places.get(index).map(|(rect, _)| (rect, rect.top())),
                None => places.last().map(|(rect, _)| (rect, rect.bottom())),
            };
            if let Some((rect, y)) = line {
                ui.painter()
                    .hline(rect.x_range(), y, Stroke::new(2.0, SELECTED));
            }
        } else {
            self.carried = None;
            let target = below.and_then(|index| places.get(index));
            drop_row(run, carried, target.map(|&(_, target)| target));
        }
    }
}

/// Without a target, to the bottom. Between two layers of a group, a layer enters it.
fn drop_row(run: &mut EditorRun<'_>, carried: Carried, target: Option<Carried>) {
    let editor = run.editor;
    let layers = &editor.content().scenery.terrain_layers;
    let (element, ids, own_group) = match carried {
        Carried::Layer(id) => (ElementId::Scenery(id), vec![id], None),
        Carried::Group(id) => {
            let members = layers.iter().filter(|layer| layer.group == Some(id));
            let ids = members.map(|layer| layer.id).collect();
            (ElementId::TerrainGroup(id), ids, Some(id))
        }
    };
    let first_of = |group| layers.iter().position(|layer| layer.group == Some(group));
    let (place, group) = match target {
        None => (None, None),
        Some(Carried::Group(id)) => (first_of(id), None),
        Some(Carried::Layer(id)) => {
            let index = layers.iter().position(|layer| layer.id == id);
            let group = index.and_then(|index| layers[index].group);
            match group {
                // A group never goes inside another one.
                Some(other) if own_group.is_some() => (first_of(other), None),
                _ => (index, group),
            }
        }
    };
    let before = layer_from(layers, &ids, place.unwrap_or(layers.len()));
    run.apply(EditCommand::MoveTerrainLayers {
        layers: ids,
        before,
        group: own_group.or(group),
    });
    run.select(vec![element]);
}

fn show_fixed_row(ui: &mut Ui, text: &str, is_last: bool) {
    let rect = allocate_row(ui, GROUP_HEIGHT);
    let y = if is_last {
        rect.top() + 0.5
    } else {
        rect.bottom() - 0.5
    };
    ui.painter()
        .hline(rect.x_range(), y, Stroke::new(1.0, DARK.border));
    let position = pos2(rect.left() + NAME_LEFT, rect.center().y);
    show_text(ui, position, Align2::LEFT_CENTER, text, DARK.muted);
}

fn show_row_checkbox(
    ui: &mut Ui,
    row: Rect,
    left: f32,
    key: (&str, u32),
    is_checked: bool,
) -> Option<bool> {
    let mut box_ui = child_ui(
        ui,
        pos2(left, row.top()),
        vec2(20.0, row.height()),
        Layout::left_to_right(Align::Center),
    );
    let mut new_checked = is_checked;
    let is_changed = box_ui
        .push_id(key, |ui| {
            show_checkbox(ui, &mut new_checked, "", &DARK).changed()
        })
        .inner;
    is_changed.then_some(new_checked)
}

fn show_group_row(
    ui: &mut Ui,
    run: &mut EditorRun<'_>,
    group: &TerrainGroup,
    count: usize,
    is_chosen: bool,
) -> (Rect, Response) {
    let rect = allocate_row(ui, GROUP_HEIGHT);
    let id = Id::unique(("terrain group row", group.id));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let fill = match (is_chosen, response.hovered()) {
        (true, _) => DARK.accent,
        (false, true) => DARK.hover,
        (false, false) => DARK.caption,
    };
    ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
    let colour = match (is_chosen, group.is_visible) {
        (true, _) => DARK.on_accent,
        (false, true) => DARK.text,
        (false, false) => DARK.muted,
    };

    let key = ("terrain group shown", group.id.0);
    if let Some(is_visible) =
        show_row_checkbox(ui, rect, rect.left() + PADDING, key, group.is_visible)
    {
        run.apply(EditCommand::ChangeTerrainGroup {
            group: group.id,
            name: None,
            is_visible: Some(is_visible),
        });
    }

    let is_closed = run.view.terrain.closed_groups.contains(&group.id);
    let fold = Rect::from_min_size(
        pos2(rect.left() + GLYPH_LEFT, rect.top() + 3.0),
        vec2(22.0, 24.0),
    );
    let fold_id = Id::unique(("terrain group fold", group.id));
    if ui.interact(fold, fold_id, Sense::click()).clicked() {
        if is_closed {
            run.view.terrain.closed_groups.remove(&group.id);
        } else {
            run.view.terrain.closed_groups.insert(group.id);
        }
    }
    let corner = fold.center() - Vec2::splat(5.0);
    let arrow = if is_closed {
        [(3.0, 1.0), (7.0, 5.0), (3.0, 9.0)]
    } else {
        [(1.0, 3.0), (5.0, 7.0), (9.0, 3.0)]
    };
    let arrow = arrow.map(|(x, y)| corner + vec2(x, y)).to_vec();
    ui.painter()
        .add(Shape::line(arrow, Stroke::new(1.5, colour)));

    let position = pos2(rect.right() - PADDING, rect.center().y);
    let count_colour = if is_chosen { colour } else { DARK.muted };
    let count_rect = show_text_in(
        ui,
        position,
        Align2::RIGHT_CENTER,
        &count.to_string(),
        FontId::proportional(EFFECT_SIZE),
        count_colour,
    );
    let left = rect.left() + NAME_LEFT;
    show_elided(
        ui,
        pos2(left, rect.center().y),
        count_rect.left() - 8.0 - left,
        &group.name,
        heading_font(),
        colour,
    );

    if response.clicked() {
        choose(run, ElementId::TerrainGroup(group.id), false);
    }
    (rect, response)
}

fn show_layer_row(
    ui: &mut Ui,
    run: &mut EditorRun<'_>,
    layer: &TerrainLayer,
    group: Option<&TerrainGroup>,
    is_chosen: bool,
) -> (Rect, Response) {
    let rect = allocate_row(ui, LAYER_HEIGHT);
    let id = Id::unique(("terrain layer row", layer.id));
    let response = ui.interact(rect, id, Sense::click_and_drag());
    if ui.is_rect_visible(rect) {
        if is_chosen || response.hovered() {
            let fill = if is_chosen { DARK.accent } else { DARK.hover };
            ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
        }
        let is_shown = layer.is_visible && group.is_none_or(|group| group.is_visible);
        let colour = match (is_chosen, is_shown) {
            (true, _) => DARK.on_accent,
            (false, true) => DARK.text,
            (false, false) => DARK.muted,
        };
        let indent = if group.is_some() { INDENT } else { 0.0 };
        let glyph = Rect::from_min_size(
            pos2(rect.left() + indent + GLYPH_LEFT, rect.center().y - 9.0),
            vec2(22.0, 18.0),
        );
        let outline = if is_chosen { DARK.on_accent } else { DARK.text };
        show_glyph(ui, glyph, layer, outline);

        let left = rect.left() + indent + NAME_LEFT;
        let width = rect.right() - PADDING - left;
        let name_place = pos2(left, rect.center().y - 9.0);
        show_elided(ui, name_place, width, &layer.name, text_font(), colour);
        let effect_colour = if is_chosen { colour } else { DARK.muted };
        show_elided(
            ui,
            pos2(left, rect.center().y + 9.0),
            width,
            &effect_text(layer),
            FontId::proportional(EFFECT_SIZE),
            effect_colour,
        );

        let left = rect.left() + indent + PADDING;
        let key = ("terrain layer shown", layer.id.0);
        if let Some(is_visible) = show_row_checkbox(ui, rect, left, key, layer.is_visible) {
            run.apply(EditCommand::ChangeTerrainLayer {
                layer: layer.id,
                name: None,
                is_visible: Some(is_visible),
                shape: None,
                effects: None,
            });
        }
    }
    if response.clicked() {
        let is_added = ui.input(|input| input.modifiers.command);
        choose(run, ElementId::Scenery(layer.id), is_added);
    }
    (rect, response)
}

fn choose(run: &mut EditorRun<'_>, element: ElementId, is_added: bool) {
    let (group, ids) = chosen_layers(run.editor);
    // Only layers add up: not with a group, nor with other elements.
    let is_added = is_added && group.is_none() && ids.len() == run.editor.selection().len();
    run.select_with(Some(element), is_added);
    if run.view.tool != Tool::Select {
        run.view.choose_tool(Tool::Select);
    }
}

fn show_actions(ui: &Ui, bar: Rect, run: &mut EditorRun<'_>) {
    ui.painter().hline(
        bar.x_range(),
        bar.top() + 0.5,
        Stroke::new(1.0, DARK.border),
    );
    let (group, ids) = chosen_layers(run.editor);
    let layers = &run.editor.content().scenery.terrain_layers;
    let is_chosen = !ids.is_empty();
    let group_title = if group.is_some() { "Ungroup" } else { "Group" };
    let buttons = [
        (
            "Up",
            LayerAction::Up,
            can_move(layers, &ids, group.is_some(), true),
        ),
        (
            "Down",
            LayerAction::Down,
            can_move(layers, &ids, group.is_some(), false),
        ),
        (group_title, LayerAction::Group, is_chosen),
        ("Copy", LayerAction::Copy, is_chosen),
        ("Delete", LayerAction::Delete, is_chosen),
    ];
    let mut left = bar.left() + PADDING;
    for (title, action, is_enabled) in buttons {
        let size = vec2(text_width(ui, title) + 14.0, FIELD_HEIGHT);
        let rect = Rect::from_min_size(pos2(left, bar.top() + 6.0), size);
        let kind = if is_enabled {
            ButtonKind::Normal
        } else {
            ButtonKind::Disabled
        };
        let name = format!("terrain layers {title}");
        if show_button(ui, rect, &name, title, kind, &DARK) {
            act_on_layers(run, action);
        }
        left = rect.right() + 4.0;
    }
}

fn show_elided(ui: &Ui, left_centre: Pos2, width: f32, text: &str, font: FontId, colour: Color32) {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap = TextWrapping::truncate_at_width(width);
    let galley = ui.painter().layout_job(job);
    let top_left = left_centre - vec2(0.0, galley.size().y / 2.0);
    ui.painter().galley(top_left, galley, colour);
}

/// The shape of a layer in 22 x 18 points, filled with the material that it paints.
pub fn show_glyph(ui: &Ui, rect: Rect, layer: &TerrainLayer, outline: Color32) {
    let painted = layer.effects.iter().find_map(|effect| match effect.kind {
        TerrainEffectKind::Paint { material, .. } if effect.is_enabled => Some(material),
        _ => None,
    });
    let material = painted.map(|material| material_look(material).1);
    let fill = material.unwrap_or(Color32::TRANSPARENT);
    let at = |x: f32, y: f32| rect.min + vec2(x, y);
    let stroke = Stroke::new(1.5, outline);
    let painter = ui.painter();
    let corners = match layer.shape {
        TerrainShape::Rectangle(_) => {
            vec![at(3.0, 4.0), at(19.0, 4.0), at(19.0, 14.0), at(3.0, 14.0)]
        }
        TerrainShape::Ellipse(_) => (0..24_u8)
            .map(|part| {
                let angle = f32::from(part) / 24.0 * std::f32::consts::TAU;
                at(11.0 + 8.5 * angle.cos(), 9.0 + 6.0 * angle.sin())
            })
            .collect(),
        TerrainShape::Polygon { .. } => vec![
            at(3.0, 6.0),
            at(12.0, 2.5),
            at(19.0, 8.0),
            at(15.0, 15.5),
            at(5.0, 14.0),
        ],
        TerrainShape::Path { .. } => {
            let spans = [
                [at(2.0, 14.0), at(8.0, 14.0), at(7.0, 4.0), at(13.0, 5.0)],
                [at(13.0, 5.0), at(19.0, 6.0), at(17.0, 8.0), at(20.0, 3.0)],
            ];
            let points: Vec<Pos2> = spans
                .iter()
                .flat_map(|span| (0..=8_u8).map(|step| bezier(span, f32::from(step) / 8.0)))
                .collect();
            if let Some(colour) = material {
                painter.add(Shape::line(points.clone(), Stroke::new(5.0, colour)));
            }
            painter.add(Shape::line(points, stroke));
            return;
        }
    };
    painter.add(Shape::convex_polygon(corners, fill, stroke));
}

fn bezier([start, first, second, end]: &[Pos2; 4], share: f32) -> Pos2 {
    let rest = 1.0 - share;
    let weights = [
        rest * rest * rest,
        3.0 * rest * rest * share,
        3.0 * rest * share * share,
        share * share * share,
    ];
    let sum = start.to_vec2() * weights[0]
        + first.to_vec2() * weights[1]
        + second.to_vec2() * weights[2]
        + end.to_vec2() * weights[3];
    sum.to_pos2()
}

/// At most two decimals, without useless zeros.
pub fn short_number(value: f64) -> String {
    format!("{}", (value * 100.0).round() / 100.0)
}

pub fn signed_metres(value: f64) -> String {
    let sign = if value > 0.0 { "+" } else { "−" };
    format!("{sign}{} m", short_number(value.abs()))
}

/// What an effect does, in a few words.
pub fn summary(effect: &TerrainEffect) -> String {
    match &effect.kind {
        TerrainEffectKind::Paint { material, .. } => material_look(*material).0.to_lowercase(),
        TerrainEffectKind::Clear { kinds } => match kinds.as_slice() {
            [] => "nothing yet".to_owned(),
            [_, _, _, ..] => format!("clears {} kinds", kinds.len()),
            few => {
                let words: Vec<String> = few
                    .iter()
                    .map(|kind| {
                        let word = match kind {
                            ClearedKind::Grass => "grass",
                            ClearedKind::Plants => "plants",
                            ClearedKind::Buildings => "buildings",
                            ClearedKind::Objects => "objects",
                            ClearedKind::Roads => "roads",
                        };
                        format!("no {word}")
                    })
                    .collect();
                words.join(", ")
            }
        },
        TerrainEffectKind::Height { change, .. } => match *change {
            HeightChange::RaiseBy { metres } => signed_metres(metres),
            HeightChange::FlattenAt { height } => format!("flat at {height:.1} m"),
            HeightChange::FollowPath => "follows the path".to_owned(),
        },
    }
}

fn effect_text(layer: &TerrainLayer) -> String {
    let enabled = layer.effects.iter().filter(|effect| effect.is_enabled);
    let text = enabled.map(summary).collect::<Vec<_>>().join(", ");
    if text.is_empty() {
        return "No effect".to_owned();
    }
    let mut characters = text.chars();
    let first = characters.next().map(|first| first.to_ascii_uppercase());
    first.into_iter().chain(characters).collect()
}

#[cfg(test)]
mod tests {
    use railer_sim::format::terrain_layers::TerrainBox;

    use super::*;

    #[test]
    fn a_step_enters_leaves_and_jumps_over_groups() {
        let area = TerrainBox {
            centre: [0.0; 2],
            width: 1.0,
            length: 1.0,
            heading_degrees: 0.0,
        };
        let group = Some(TerrainGroupId(1));
        let layers: Vec<Arc<TerrainLayer>> = [(1, group), (2, group), (3, None)]
            .into_iter()
            .map(|(id, group)| {
                Arc::new(TerrainLayer {
                    id: SceneryId(id),
                    name: String::new(),
                    is_visible: true,
                    group,
                    shape: TerrainShape::Rectangle(area),
                    effects: Vec::new(),
                })
            })
            .collect();
        let step = |ids: &[u32], is_group, is_up| {
            let ids: Vec<SceneryId> = ids.iter().copied().map(SceneryId).collect();
            one_step(&layers, &ids, is_group, is_up)
        };
        // Out of its group from the top of the list, then into it from below.
        assert!(step(&[1], false, true) == Some((Some(SceneryId(2)), None)));
        assert!(step(&[3], false, true) == Some((None, group)));
        // The group goes below the layer, and the layer above the whole group.
        assert!(step(&[1, 2], true, false) == Some((None, group)));
        assert!(step(&[1, 2], true, true).is_none());
        assert!(step(&[3], false, false).is_none());
    }
}
