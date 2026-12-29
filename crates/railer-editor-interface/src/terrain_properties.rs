//! Properties of the terrain layers: one layer with its effects, a group, or several of them.
//! Mockup: docs/ui-mockups/editor-terrain.html.

use std::sync::Arc;

use egui::{
    Align2, CornerRadius, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder,
    pos2, vec2,
};
use glam::DVec2;
use railer_sim::format::scenery::{GeneratedBuilding, SceneryFile, SceneryId};
use railer_sim::format::terrain_layers::{
    ClearedKind, EarthMoved, FadeShape, GroundMaterial, HeightChange, TerrainEffect,
    TerrainEffectKind, TerrainGroup, TerrainGroupId, TerrainLayer, TerrainShape,
};

use super::EditorRun;
use super::colours::{GROUND, SELECTED};
use super::fields::{Fields, KeyButtonLook, show_key_button};
use super::names::{GROUND_MATERIALS, material_look};
use super::path_profile;
use super::scenery_properties::centre_of;
use super::terrain_list::{
    LayerAction, act_on_layers, chosen_layers, short_number, show_glyph, signed_metres, summary,
};
use railer_editor::Editor;
use railer_editor::commands::EditCommand;
use railer_editor::elements::ElementId;
use railer_editor::overlay::RegionOutlines;
use railer_editor::view::Bounds;
use railer_scenery::terrain::{TerrainLayers, effect_outline, outline, path_curve};
use railer_widgets::style::{DARK, heading_font};
use railer_widgets::widgets::{
    ButtonKind, FIELD_HEIGHT, allocate_row, child_ui, show_button, show_checkbox, show_text,
    show_text_in, show_text_within, text_width,
};

const HEAD_HEIGHT: f32 = 26.0;
const BODY_PADDING: f32 = 8.0;
const MEMBER_HEIGHT: f32 = 22.0;
const CHART_HEIGHT: f32 = 84.0;
const SECTION_SAMPLES: u8 = 80;
const CHANGES: [&str; 3] = ["Raise or lower by", "Flatten at", "Follow the path"];
const EARTH: [(EarthMoved, &str); 3] = [
    (EarthMoved::FillAndDig, "Fill and dig"),
    (EarthMoved::OnlyFill, "Only fill"),
    (EarthMoved::OnlyDig, "Only dig"),
];
const FADE_SHAPES: [(FadeShape, &str); 2] = [
    (FadeShape::Smooth, "Smooth"),
    (FadeShape::Straight, "Straight"),
];
const CLEARED: [(ClearedKind, &str); 5] = [
    (ClearedKind::Grass, "Grass"),
    (ClearedKind::Plants, "Trees and plants"),
    (ClearedKind::Buildings, "Buildings"),
    (ClearedKind::Objects, "Objects"),
    (ClearedKind::Roads, "Imported roads"),
];

/// The title of the panel when only terrain layers or a group are selected.
pub fn panel_title(editor: &Editor) -> Option<String> {
    let (group, ids) = chosen_layers(editor);
    if group.is_some() {
        return Some("Group of terrain layers".to_owned());
    }
    if ids.is_empty() || ids.len() != editor.selection().len() {
        return None;
    }
    if ids.len() > 1 {
        return Some(format!("{} terrain layers", ids.len()));
    }
    let layer = editor.selected_terrain_layer()?;
    let shape = match layer.shape {
        TerrainShape::Rectangle(_) => "rectangle",
        TerrainShape::Ellipse(_) => "ellipse",
        TerrainShape::Polygon { .. } => "polygon",
        TerrainShape::Path { .. } => "path",
    };
    Some(format!("Terrain layer: {shape}"))
}

pub fn show_terrain_group(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, id: TerrainGroupId) {
    let editor = run.editor;
    let mut groups = editor.content().scenery.terrain_groups.iter();
    let Some(group) = groups.find(|group| group.id == id) else {
        return;
    };
    if let Some(name) = fields.show_name("Name", &group.name, true)
        && !name.trim().is_empty()
    {
        run.apply(EditCommand::ChangeTerrainGroup {
            group: id,
            name: Some(name),
            is_visible: None,
        });
    }
    show_members(fields, run, "Ungroup");
}

pub fn show_terrain_layers(fields: &mut Fields<'_>, run: &mut EditorRun<'_>) {
    show_members(fields, run, "Group");
}

/// The chosen layers as links, and the button that groups or ungroups them.
fn show_members(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, group_title: &str) {
    let editor = run.editor;
    let (_, ids) = chosen_layers(editor);
    let layers = &editor.content().scenery.terrain_layers;
    allocate_row(fields.ui, 8.0);
    for layer in layers.iter().filter(|layer| ids.contains(&layer.id)) {
        let size = vec2(fields.ui.available_width(), MEMBER_HEIGHT);
        let (row, response) = fields.ui.allocate_exact_size(size, Sense::click());
        if response.hovered() {
            fields
                .ui
                .painter()
                .rect_filled(row, CornerRadius::ZERO, DARK.hover);
        }
        let glyph = Rect::from_min_size(row.min + vec2(0.0, 2.0), vec2(22.0, 18.0));
        show_glyph(fields.ui, glyph, layer, DARK.text);
        let name = row.with_min_x(glyph.right() + 8.0);
        show_text_within(fields.ui, name, &layer.name, DARK.text);
        if response.clicked() {
            run.select(vec![ElementId::Scenery(layer.id)]);
        }
    }
    allocate_row(fields.ui, 8.0);
    fields.show_line(
        "They are moved, hidden, copied and reordered together.",
        DARK.muted,
    );
    let row = allocate_row(fields.ui, FIELD_HEIGHT + 8.0);
    let left_top = row.left_top() + vec2(0.0, 8.0);
    let look = KeyButtonLook::Normal;
    if show_key_button(fields.ui, left_top, group_title, "Ctrl+G", look).clicked() {
        act_on_layers(run, LayerAction::Group);
    }
}

pub fn show_terrain_layer(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, id: SceneryId) {
    let editor = run.editor;
    let layers = &editor.content().scenery.terrain_layers;
    let Some(layer) = layers.iter().find(|layer| layer.id == id) else {
        return;
    };
    // Everything is changed on copies, so that two fields never undo each other.
    let mut shape = layer.shape.clone();
    let mut effects = layer.effects.clone();
    let name = fields
        .show_name("Name", &layer.name, true)
        .filter(|name| !name.trim().is_empty());
    show_shape(fields, run, layer, &mut shape);
    fields.show_rule();
    show_effects(fields, run, layer, &mut effects);

    let shape = (shape != layer.shape).then_some(shape);
    let effects = (effects != layer.effects).then_some(effects);
    if name.is_some() || shape.is_some() || effects.is_some() {
        run.apply(EditCommand::ChangeTerrainLayer {
            layer: id,
            name,
            is_visible: None,
            shape,
            effects,
        });
    }
}

fn follows_path(layer: &TerrainLayer) -> bool {
    layer.effects.iter().any(|effect| {
        matches!(
            effect.kind,
            TerrainEffectKind::Height {
                change: HeightChange::FollowPath,
                ..
            }
        )
    })
}

fn show_shape(
    fields: &mut Fields<'_>,
    run: &EditorRun<'_>,
    layer: &TerrainLayer,
    shape: &mut TerrainShape,
) {
    match shape {
        TerrainShape::Rectangle(area) | TerrainShape::Ellipse(area) => {
            let width = fields.show_number("Width", &format!("{:.0}", area.width), "m", true);
            let length = fields.show_number("Length", &format!("{:.0}", area.length), "m", true);
            let heading = format!("{:.0}", area.heading_degrees);
            let heading = fields.show_number("Heading", &heading, "°", true);
            area.width = width.map_or(area.width, |width| width.clamp(1.0, 5000.0));
            area.length = length.map_or(area.length, |length| length.clamp(1.0, 5000.0));
            area.heading_degrees = heading.unwrap_or(area.heading_degrees);
        }
        TerrainShape::Polygon { is_curved, .. } => {
            let sides = ["Straight", "Curved"];
            let selected = sides[usize::from(*is_curved)];
            if let Some(index) = fields.show_choice("Sides", selected, &sides, true) {
                *is_curved = index == 1;
            }
        }
        TerrainShape::Path { points } => {
            let count = points.len();
            let chosen = run.view.terrain.chosen_point.filter(|index| *index < count);
            let hint = if chosen.is_none() { ", click one" } else { "" };
            fields.show_value("Path", &format!("{count} points{hint}"));
            let Some(index) = chosen else {
                return;
            };
            let slopes = path_profile::slopes(points);
            fields.show_rule();
            fields.show_heading(&format!("Point {} of {count}", index + 1));
            let point = &mut points[index];
            let share = format!("{:.0}", point.width_share * 100.0);
            if let Some(percent) = fields.show_number("Widths", &share, "%", true) {
                point.width_share = percent.clamp(10.0, 1000.0) / 100.0;
            }
            let height = format!("{:.1}", point.height.unwrap_or(0.0));
            if let Some(height) = fields.show_number("Height", &height, "m", true) {
                point.height = Some(height.clamp(-200.0, 3000.0));
            }
            if follows_path(layer) {
                let text = [(index.checked_sub(1), "before"), (Some(index), "after")]
                    .into_iter()
                    .filter_map(|(span, side)| {
                        let slope = *slopes.get(span?)?;
                        let sign = match slope {
                            _ if slope > 0.05 => "+",
                            _ if slope < -0.05 => "−",
                            _ => "",
                        };
                        Some(format!("{sign}{:.1} % {side}", slope.abs()))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                fields.show_value("Slope", &text);
            }
        }
    }
}

enum EffectAction {
    Up,
    Down,
    Remove,
}

fn show_effects(
    fields: &mut Fields<'_>,
    run: &mut EditorRun<'_>,
    layer: &Arc<TerrainLayer>,
    effects: &mut Vec<TerrainEffect>,
) {
    let is_path = layer.shape.is_path();
    fields.show_heading("Effects");
    let mut action = None;
    let count = effects.len();
    for (index, effect) in effects.iter_mut().enumerate() {
        let is_open = run.view.terrain.open_effect == Some(index);
        let top_left = fields.ui.cursor().min;
        let width = fields.ui.available_width();
        if show_effect_head(fields.ui, index, effect, is_path, is_open) {
            run.view.terrain.open_effect = (!is_open).then_some(index);
        }
        if is_open {
            fields.ui.add_space(BODY_PADDING);
            let area = fields.ui.available_rect_before_wrap();
            let area = area.shrink2(vec2(BODY_PADDING, 0.0));
            let edit = &mut *fields.edit;
            fields
                .ui
                .scope_builder(UiBuilder::new().max_rect(area), |ui| {
                    ui.push_id(("effect", index), |ui| {
                        let mut fields = Fields { ui, edit };
                        show_effect_fields(&mut fields, run, layer, index, effect);
                        let kind = |is_enabled| {
                            if is_enabled {
                                ButtonKind::Normal
                            } else {
                                ButtonKind::Disabled
                            }
                        };
                        let buttons = [
                            ("Up", kind(index > 0)),
                            ("Down", kind(index + 1 < count)),
                            ("Remove", ButtonKind::Normal),
                        ];
                        if let Some(button) = fields.show_buttons(&buttons) {
                            let chosen = match button {
                                0 => EffectAction::Up,
                                1 => EffectAction::Down,
                                _ => EffectAction::Remove,
                            };
                            action = Some((index, chosen));
                        }
                    });
                });
            fields.ui.add_space(BODY_PADDING);
        }
        let bottom_right = pos2(top_left.x + width, fields.ui.cursor().top());
        fields.ui.painter().rect_stroke(
            Rect::from_min_max(top_left, bottom_right),
            CornerRadius::ZERO,
            Stroke::new(1.0, DARK.border),
            StrokeKind::Inside,
        );
        allocate_row(fields.ui, 4.0);
    }
    if effects.is_empty() {
        fields.show_line("None yet.", DARK.muted);
    }

    let open = &mut run.view.terrain.open_effect;
    match action {
        Some((index, EffectAction::Up)) if index > 0 => {
            effects.swap(index, index - 1);
            *open = Some(index - 1);
        }
        Some((index, EffectAction::Down)) if index + 1 < effects.len() => {
            effects.swap(index, index + 1);
            *open = Some(index + 1);
        }
        Some((index, EffectAction::Remove)) => {
            effects.remove(index);
            *open = effects.len().checked_sub(1).map(|last| index.min(last));
        }
        _ => {}
    }
    if let Some(effect) = show_add_buttons(fields.ui, is_path) {
        effects.insert(0, effect);
        *open = Some(0);
    }
}

/// Returns true when it is clicked, to open or close it.
fn show_effect_head(
    ui: &mut Ui,
    index: usize,
    effect: &mut TerrainEffect,
    is_path: bool,
    is_open: bool,
) -> bool {
    let rect = allocate_row(ui, HEAD_HEIGHT);
    let response = ui.interact(rect, Id::unique(("terrain effect", index)), Sense::click());
    let (fill, colour) = if is_open {
        (DARK.accent, DARK.on_accent)
    } else {
        (DARK.caption, DARK.text)
    };
    ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);

    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut box_ui = child_ui(
        ui,
        rect.min + vec2(8.0, 0.0),
        vec2(20.0, HEAD_HEIGHT),
        layout,
    );
    box_ui.push_id(("effect enabled", index), |ui| {
        show_checkbox(ui, &mut effect.is_enabled, "", &DARK);
    });

    let kind = match effect.kind {
        TerrainEffectKind::Height { .. } => "Height",
        TerrainEffectKind::Paint { .. } => "Paint",
        TerrainEffectKind::Clear { .. } => "Clear",
    };
    let extent = if is_path {
        format!("{} m", short_number(effect.size))
    } else if effect.size == 0.0 {
        String::new()
    } else {
        signed_metres(effect.size)
    };
    let position = rect.right_center() - vec2(8.0, 0.0);
    let extent_rect = show_text(ui, position, Align2::RIGHT_CENTER, &extent, colour);
    let position = pos2(rect.left() + 34.0, rect.center().y);
    let kind_rect = show_text_in(
        ui,
        position,
        Align2::LEFT_CENTER,
        kind,
        heading_font(),
        colour,
    );
    let text = rect
        .with_min_x(kind_rect.right() + 8.0)
        .with_max_x(extent_rect.left() - 8.0);
    show_text_within(ui, text, &summary(effect), colour);
    response.clicked()
}

/// Returns the new effect, with the settings it starts with.
fn show_add_buttons(ui: &mut Ui, is_path: bool) -> Option<TerrainEffect> {
    let row = allocate_row(ui, FIELD_HEIGHT + 6.0);
    let centre = row.top() + 6.0 + FIELD_HEIGHT / 2.0;
    let label = show_text(
        ui,
        pos2(row.left(), centre),
        Align2::LEFT_CENTER,
        "Add",
        DARK.muted,
    );
    let width_on_path = |metres| if is_path { metres } else { 0.0 };
    let mut left = label.right() + 6.0;
    let mut added = None;
    for title in ["Height", "Paint", "Clear"] {
        let size = vec2(text_width(ui, title) + 24.0, FIELD_HEIGHT);
        let rect = Rect::from_min_size(pos2(left, row.top() + 6.0), size);
        left = rect.right() + 6.0;
        let name = format!("add {title}");
        if !show_button(ui, rect, &name, title, ButtonKind::Normal, &DARK) {
            continue;
        }
        let (size, fade, kind) = match title {
            "Height" => (
                width_on_path(4.0),
                3.0,
                TerrainEffectKind::Height {
                    change: HeightChange::RaiseBy { metres: 2.0 },
                    earth: EarthMoved::FillAndDig,
                    over_track: false,
                },
            ),
            "Paint" => (
                width_on_path(4.0),
                1.0,
                TerrainEffectKind::Paint {
                    material: GroundMaterial::Gravel,
                    covers_roads: false,
                },
            ),
            _ => (
                width_on_path(5.0),
                0.0,
                TerrainEffectKind::Clear {
                    kinds: vec![ClearedKind::Grass, ClearedKind::Plants],
                },
            ),
        };
        added = Some(TerrainEffect {
            is_enabled: true,
            size,
            fade,
            fade_shape: FadeShape::Smooth,
            unevenness_percent: 0,
            strength_percent: 100,
            kind,
        });
    }
    added
}

fn show_size(fields: &mut Fields<'_>, is_path: bool, effect: &mut TerrainEffect) {
    let (name, least) = if is_path {
        ("Width", 0.5)
    } else {
        ("Grow by", -500.0)
    };
    if let Some(size) = fields.show_number(name, &short_number(effect.size), "m", true) {
        effect.size = size.clamp(least, 500.0);
    }
}

fn show_fade(fields: &mut Fields<'_>, effect: &mut TerrainEffect) {
    if let Some(fade) = fields.show_number("Fade", &short_number(effect.fade), "m", true) {
        effect.fade = fade.clamp(0.0, 1000.0);
    }
}

fn show_softness(fields: &mut Fields<'_>, effect: &mut TerrainEffect) {
    let titles = FADE_SHAPES.map(|(_, title)| title);
    let selected = titles[usize::from(effect.fade_shape == FadeShape::Straight)];
    if let Some(index) = fields.show_choice("Fade shape", selected, &titles, true) {
        effect.fade_shape = FADE_SHAPES[index].0;
    }
    if let Some(percent) = fields.show_percent("Uneven edge", effect.unevenness_percent) {
        effect.unevenness_percent = percent;
    }
    if let Some(percent) = fields.show_percent("Strength", effect.strength_percent) {
        effect.strength_percent = percent;
    }
}

fn show_effect_fields(
    fields: &mut Fields<'_>,
    run: &EditorRun<'_>,
    layer: &Arc<TerrainLayer>,
    index: usize,
    effect: &mut TerrainEffect,
) {
    let is_path = layer.shape.is_path();
    let mut kind = effect.kind.clone();
    match &mut kind {
        TerrainEffectKind::Height {
            change,
            earth,
            over_track,
        } => {
            let options = if is_path { &CHANGES[..] } else { &CHANGES[..2] };
            let mode = match change {
                HeightChange::RaiseBy { .. } => 0,
                HeightChange::FlattenAt { .. } => 1,
                HeightChange::FollowPath => 2,
            };
            let chosen = fields.show_choice("Change", CHANGES[mode], options, true);
            if let Some(chosen) = chosen.filter(|chosen| *chosen != mode) {
                *change = match chosen {
                    0 => HeightChange::RaiseBy { metres: 2.0 },
                    1 => HeightChange::FlattenAt {
                        height: ground_in_middle(run, &layer.shape),
                    },
                    _ => HeightChange::FollowPath,
                };
            }
            match change {
                HeightChange::RaiseBy { metres } => {
                    if let Some(new) = fields.show_number("By", &short_number(*metres), "m", true) {
                        *metres = new.clamp(-200.0, 3000.0);
                    }
                }
                HeightChange::FlattenAt { height } => {
                    let value = short_number(*height);
                    if let Some(new) = fields.show_number("Altitude", &value, "m", true) {
                        *height = new.clamp(-200.0, 3000.0);
                    }
                }
                HeightChange::FollowPath => {}
            }
            let titles = EARTH.map(|(_, title)| title);
            let selected = EARTH.iter().find(|(known, _)| known == earth);
            let selected = selected.map_or("", |(_, title)| *title);
            if let Some(chosen) = fields.show_choice("Earth", selected, &titles, true) {
                *earth = EARTH[chosen].0;
            }
            show_size(fields, is_path, effect);
            show_fade(fields, effect);
            show_softness(fields, effect);
            let title = "Over the track's earthworks";
            if let Some(new) = fields.show_check(title, *over_track, "") {
                *over_track = new;
            }
            show_section(fields.ui, run, layer);
        }
        TerrainEffectKind::Paint {
            material,
            covers_roads,
        } => {
            let titles = GROUND_MATERIALS.map(|material| material_look(material).0);
            let (selected, colour) = material_look(*material);
            if let Some(chosen) = fields.show_colour_choice("Material", colour, selected, &titles) {
                *material = GROUND_MATERIALS[chosen];
            }
            show_size(fields, is_path, effect);
            show_fade(fields, effect);
            show_softness(fields, effect);
            if let Some(new) = fields.show_check("Also over imported roads", *covers_roads, "") {
                *covers_roads = new;
            }
        }
        TerrainEffectKind::Clear { kinds } => {
            show_size(fields, is_path, effect);
            let [buildings, objects] = cleared_counts(fields.ui, run, layer, index);
            allocate_row(fields.ui, 4.0);
            for (cleared, title) in CLEARED {
                // The editor does not know how many plants there are.
                let count = match cleared {
                    ClearedKind::Buildings => buildings.to_string(),
                    ClearedKind::Objects => objects.to_string(),
                    _ => String::new(),
                };
                let is_checked = kinds.contains(&cleared);
                if let Some(is_checked) = fields.show_check(title, is_checked, &count) {
                    *kinds = CLEARED
                        .iter()
                        .map(|(known, _)| *known)
                        .filter(|known| {
                            if *known == cleared {
                                is_checked
                            } else {
                                kinds.contains(known)
                            }
                        })
                        .collect();
                }
            }
        }
    }
    effect.kind = kind;
}

/// Corners of the shape, or the axis of a path, x and z in the world.
fn footprint(shape: &TerrainShape) -> Vec<DVec2> {
    match shape {
        TerrainShape::Path { points } => {
            let (curve, _) = path_curve(points);
            curve.into_iter().map(|place| place.position).collect()
        }
        _ => outline(shape),
    }
}

/// What a new flat area starts with: the ground in the middle of the shape.
fn ground_in_middle(run: &EditorRun<'_>, shape: &TerrainShape) -> f64 {
    let bounds = Bounds::around(footprint(shape));
    let middle = bounds.minimum.midpoint(bounds.maximum);
    let ground = run
        .editor
        .layers()
        .shown_ground_height(DVec2::new(middle.x, -middle.y));
    (ground.unwrap_or(0.0) * 10.0).round() / 10.0
}

/// The last result, kept in the memory of the interface until its key changes.
pub(super) fn cached<K, V>(
    ui: &Ui,
    id: Id,
    key: K,
    is_same: impl Fn(&K, &K) -> bool,
    compute: impl FnOnce(&K) -> V,
) -> V
where
    K: Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    let known = ui.data(|data| data.get_temp::<Arc<(K, V)>>(id));
    if let Some(known) = known
        && is_same(&known.0, &key)
    {
        return known.1.clone();
    }
    let value = compute(&key);
    let kept = Arc::new((key, value.clone()));
    ui.data_mut(|data| data.insert_temp(id, kept));
    value
}

/// How many buildings and objects a clear effect takes away.
fn cleared_counts(
    ui: &Ui,
    run: &EditorRun<'_>,
    layer: &Arc<TerrainLayer>,
    index: usize,
) -> [usize; 2] {
    let scenery = Arc::clone(&run.editor.content().scenery);
    cached(
        ui,
        Id::unique("terrain cleared counts"),
        (scenery, run.overlay.buildings_version, layer.id, index),
        |old, new| Arc::ptr_eq(&old.0, &new.0) && (old.1, old.2, old.3) == (new.1, new.2, new.3),
        |(scenery, ..)| count_cleared(scenery, &run.overlay.buildings, layer, index),
    )
}

fn count_cleared(
    scenery: &SceneryFile,
    buildings: &RegionOutlines<GeneratedBuilding>,
    layer: &TerrainLayer,
    index: usize,
) -> [usize; 2] {
    let Some(effect) = layer.effects.get(index) else {
        return [0; 2];
    };
    // This effect alone, as if it cleared both.
    let mut alone = layer.clone();
    alone.is_visible = true;
    alone.group = None;
    alone.effects = vec![TerrainEffect {
        is_enabled: true,
        kind: TerrainEffectKind::Clear {
            kinds: vec![ClearedKind::Buildings, ClearedKind::Objects],
        },
        ..effect.clone()
    }];
    let clearing = TerrainLayers::new(&SceneryFile {
        terrain_layers: vec![Arc::new(alone)],
        ..SceneryFile::default()
    });
    let bounds = Bounds::around(effect_outline(&layer.shape, effect.size.abs(), 1.0));
    let is_cleared = |kind, place: DVec2| bounds.contains(place) && clearing.clears(kind, place);
    // The same place with north up, as the regions have it.
    let north_up = Bounds {
        minimum: DVec2::new(bounds.minimum.x, -bounds.maximum.y),
        maximum: DVec2::new(bounds.maximum.x, -bounds.minimum.y),
    };
    let regions = buildings.regions();
    let near = regions.filter(|(_, region)| region.bounds.touches(&north_up));
    let buildings = near
        .flat_map(|(_, region)| &region.elements)
        .filter(|building| {
            let corners = building.footprint.iter().copied().map(DVec2::from_array);
            let centre = centre_of(corners);
            is_cleared(ClearedKind::Buildings, DVec2::new(centre.x, -centre.y))
        });
    let objects = scenery.objects.iter().filter(|object| {
        let [east, north] = object.position;
        !object.is_always_shown && is_cleared(ClearedKind::Objects, DVec2::new(east, -north))
    });
    [buildings.count(), objects.count()]
}

/// The ground across a shape, without the layer and with it.
#[derive(Clone)]
struct Section {
    across: f64,
    before: Vec<f64>,
    after: Vec<f64>,
}

#[derive(PartialEq)]
struct SectionKey {
    /// The layer, then those below it.
    layers: Vec<Arc<TerrainLayer>>,
    groups: Vec<TerrainGroup>,
    chosen_point: Option<usize>,
    imported_revision: u64,
    track_revision: u64,
}

fn show_section(ui: &mut Ui, run: &EditorRun<'_>, layer: &Arc<TerrainLayer>) {
    let scenery = &run.editor.content().scenery;
    let layers = &scenery.terrain_layers;
    let Some(start) = layers.iter().position(|known| known.id == layer.id) else {
        return;
    };
    let key = SectionKey {
        layers: layers[start..].to_vec(),
        groups: scenery.terrain_groups.clone(),
        chosen_point: run.view.terrain.chosen_point,
        imported_revision: run.editor.layers_revision(),
        track_revision: run.editor.layers().track_revision,
    };
    let section = cached(
        ui,
        Id::unique("terrain cross section"),
        key,
        |old, new| old == new,
        |key| cross_section(run.editor, key),
    );
    if let Some(section) = section {
        draw_section(ui, &section);
    }
}

/// Nothing without imported ground.
fn cross_section(editor: &Editor, key: &SectionKey) -> Option<Section> {
    let (layer, below) = key.layers.split_first()?;
    let largest_share = match &layer.shape {
        TerrainShape::Path { points } => points
            .iter()
            .map(|point| point.width_share)
            .fold(0.0, f64::max),
        _ => 0.0,
    };
    let reach = layer
        .effects
        .iter()
        .filter(|effect| matches!(effect.kind, TerrainEffectKind::Height { .. }))
        .map(|effect| {
            let size = if layer.shape.is_path() {
                effect.size / 2.0 * largest_share
            } else {
                effect.size
            };
            size + effect.fade
        })
        .fold(0.0, f64::max);

    let (middle, direction, half) = match &layer.shape {
        TerrainShape::Path { points } => {
            let (curve, indices) = path_curve(points);
            let last_inside = curve.len().checked_sub(2)?.max(1);
            let chosen = key
                .chosen_point
                .and_then(|point| indices.get(point).copied());
            let index = chosen.unwrap_or(curve.len() / 2).clamp(1, last_inside);
            let before = curve.get(index - 1)?.position;
            let after = curve.get(index + 1).or(curve.last())?.position;
            let along = after - before;
            let direction = DVec2::new(-along.y, along.x).normalize_or_zero();
            (curve.get(index)?.position, direction, reach * 1.5 + 1.0)
        }
        shape => {
            let (bounds, width, heading) = match shape {
                TerrainShape::Rectangle(area) | TerrainShape::Ellipse(area) => {
                    let bounds = Bounds::around(footprint(shape));
                    (bounds, area.width, area.heading_degrees.to_radians())
                }
                _ => {
                    let bounds = Bounds::around(footprint(shape));
                    (bounds, bounds.maximum.x - bounds.minimum.x, 0.0)
                }
            };
            let middle = bounds.minimum.midpoint(bounds.maximum);
            let half = width / 2.0 + reach * 1.15 + 3.0;
            (middle, DVec2::from_angle(heading), half)
        }
    };

    let terrain = |layers: Vec<Arc<TerrainLayer>>| {
        TerrainLayers::new(&SceneryFile {
            terrain_layers: layers,
            terrain_groups: key.groups.clone(),
            ..SceneryFile::default()
        })
    };
    let mut shown = TerrainLayer::clone(layer);
    shown.is_visible = true;
    shown.group = None;
    let with_it = std::iter::once(Arc::new(shown)).chain(below.iter().cloned());
    let with_it = terrain(with_it.collect());
    let without = terrain(below.to_vec());

    let mut section = Section {
        across: 2.0 * half,
        before: Vec::new(),
        after: Vec::new(),
    };
    for step in 0..=SECTION_SAMPLES {
        let share = f64::from(step) / f64::from(SECTION_SAMPLES);
        let position = middle + direction * (share * 2.0 - 1.0) * half;
        let position = DVec2::new(position.x, -position.y);
        let shown = |layers| editor.layers().shown_ground_height_with(layers, position);
        section.before.push(shown(&without)?);
        section.after.push(shown(&with_it)?);
    }
    Some(section)
}

fn draw_section(ui: &mut Ui, section: &Section) {
    let row = allocate_row(ui, 8.0 + CHART_HEIGHT + 20.0);
    let chart = Rect::from_min_size(row.min + vec2(0.0, 8.0), vec2(row.width(), CHART_HEIGHT));
    let painter = ui.painter();
    painter.rect(
        chart,
        CornerRadius::ZERO,
        DARK.field,
        Stroke::new(1.0, DARK.border),
        StrokeKind::Inside,
    );
    let heights = || section.before.iter().chain(&section.after).copied();
    let low = heights().fold(f64::INFINITY, f64::min);
    let high = heights().fold(f64::NEG_INFINITY, f64::max);
    let range = (high - low).max(1.0);
    let line = |heights: &[f64]| -> Vec<Pos2> {
        heights
            .iter()
            .zip(0..=SECTION_SAMPLES)
            .map(|(height, step)| {
                let x = chart.left() + chart.width() * f32::from(step) / f32::from(SECTION_SAMPLES);
                let y = chart.top() + 76.0 - ((height - low) / range * 64.0) as f32;
                pos2(x, y)
            })
            .collect()
    };
    let after = line(&section.after);
    let mut ground = Mesh::default();
    for pair in after.windows(2) {
        let first = ground.vertices.len() as u32;
        for corner in [
            pair[0],
            pair[1],
            pos2(pair[1].x, chart.bottom()),
            pos2(pair[0].x, chart.bottom()),
        ] {
            ground.colored_vertex(corner, GROUND);
        }
        ground.add_triangle(first, first + 1, first + 2);
        ground.add_triangle(first, first + 2, first + 3);
    }
    painter.add(ground);
    let dashed = Stroke::new(1.5, DARK.muted);
    painter.extend(Shape::dashed_line(&line(&section.before), dashed, 5.0, 4.0));
    painter.add(Shape::line(after, Stroke::new(2.0, SELECTED)));

    let y = chart.bottom() + 10.0;
    let heights = format!("{low:.1} to {high:.1} m");
    show_text(
        ui,
        pos2(chart.left(), y),
        Align2::LEFT_CENTER,
        &heights,
        DARK.muted,
    );
    let across = format!("{:.0} m across", section.across);
    show_text(
        ui,
        pos2(chart.right(), y),
        Align2::RIGHT_CENTER,
        &across,
        DARK.muted,
    );
}
