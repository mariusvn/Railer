//! The terrain layers on the map and in the 3D view: their outlines and paint, and the drawing and
//! handles that change them. Mockup: docs/ui-mockups/editor-terrain.html. Places are east and north,
//! unless said to be in world axes.

use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::Instant;

use egui::epaint::EllipseShape;
use egui::{Color32, Mesh, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2, vec2};
use glam::{DVec2, DVec3};
use railer_sim::format::scenery::SceneryId;
use railer_sim::format::terrain_layers::{
    ClearedKind, EarthMoved, FadeShape, GroundMaterial, HeightChange, PathPoint, TerrainBox,
    TerrainEffect, TerrainEffectKind, TerrainLayer, TerrainShape,
};

use super::EditorRun;
use super::colours::{BUILDING, GIZMO, INK, RAIL, SELECTED, material_colour};
use super::layers_panel::layer_colour;
use super::line_mesh::{Dashes, LineMesh};
use super::map::MapState;
use super::tool_row::{AREA_STARTS, PATH_STARTS, ToolOptions};
use railer_editor::commands::EditCommand;
use railer_editor::elements::{ElementId, SCENERY_LAYER, TERRAIN_LAYERS_LAYER, place_on_ground};
use railer_editor::overlay::{Label, LabelKind, Outline, height_of_ground, height_of_shown_ground};
use railer_editor::survey::{is_inside, plan, world};
use railer_editor::terrain_layers::{follows_path, footprint, layers_below, main_size};
use railer_editor::view::{Bounds, EditorAction, Mode, Tool, ViewFrame};
use railer_editor::workspace::LayerDisplay;
use railer_editor::{ApplyRequest, Editor};
use railer_scenery::terrain::{CurvePlace, TerrainLayers, effect_outline, path_curve};
use railer_scenery::vegetation::{distance_to_line, edges};
use railer_widgets::widgets::text_width;

/// Around the pointer, in points.
const GRAB_RADIUS: f32 = 10.0;
const AXIS_RADIUS: f64 = 8.0;
/// From the place that is lifted to the head of the arrow, in points.
const LIFT: f32 = 64.0;
/// Of the arrow, around the place itself: a point is taken there to move it on the ground.
const LIFT_START: f32 = 14.0;
/// Seen from higher, the arrow would move the ground too fast.
const LEAST_TILT_COSINE: f64 = 0.2;
/// Metres per point up to which the arrow gives centimetres.
const PRECISE_SCALE: f64 = 0.05;
/// In metres, like the fields of the properties.
const LIFTED_HEIGHTS: RangeInclusive<f64> = -200.0..=3000.0;
/// Closer, the real materials show, in metres per point.
const LEAST_PAINT_SCALE: f64 = 0.25;
const PAINT_OPACITY: f32 = 0.8;
/// Closer, the axis of a path and the widths of its effects are shown.
const DETAIL_SCALE: f64 = 1.0 / 3.0;
/// Farther, the 3D view only shows the open effect.
const TILTED_DETAIL_SCALE: f64 = 0.2;
/// Metres between two places of an outline that follows the ground, and the most along one side.
const GROUND_STEP: f64 = 8.0;
const LARGEST_STEPS: usize = 200;
/// Beyond the points of a shape, for what its curves and effects add, in metres.
const BOUNDS_MARGIN: f64 = 20.0;
/// Of a new rectangle or ellipse, in metres.
const SMALLEST_SIDE: f64 = 4.0;
/// Between two clicked points, so that a double click does not add the same one twice.
const SMALLEST_STEP: f64 = 0.1;
/// Of the path being drawn, in metres.
const PREVIEW_WIDTH: f64 = 5.0;
const FADE_DASHES: Dashes = Dashes {
    length: 6.0,
    gap: 4.0,
};
const AXIS_DASHES: Dashes = Dashes {
    length: 2.0,
    gap: 5.0,
};
const CLEARED_DASHES: Dashes = Dashes {
    length: 4.0,
    gap: 3.0,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Handle {
    /// Of a rectangle or an ellipse, which is resized around its middle.
    Corner,
    /// Of the open effect.
    Fade,
    Turn,
    /// Of a polygon or a path.
    Point(usize),
    /// The arrow that goes up and down, in the 3D view.
    Lift(Lifted),
}

/// What the arrow changes.
#[derive(Clone, Copy, PartialEq)]
pub enum Lifted {
    Point(usize),
    WholePath,
    /// The height in this effect.
    Effect(usize),
}

pub struct TerrainDrag {
    gesture: u64,
    /// Without it, the layers move.
    handle: Option<Handle>,
    /// As they were before the drag.
    layers: Vec<Arc<TerrainLayer>>,
    /// Under each one of them.
    below: Vec<TerrainLayers>,
    origin: Pos2,
    /// Under the pointer at the start.
    start: DVec2,
    /// Of what was grabbed, in world axes.
    position: DVec3,
}

/// Of the overlay, and of the track whose earthworks shape the ground.
type GroundVersion = ((Instant, u64), u64);

fn ground_version(run: &EditorRun<'_>) -> GroundVersion {
    (run.overlay.version(), run.editor.layers().track_revision)
}

/// Made again when the layer changes.
struct LayerShapes {
    layer: Arc<TerrainLayer>,
    is_tilted: bool,
    version: GroundVersion,
    /// Closed, in world axes.
    outline: Vec<DVec3>,
    /// From the bottom to the top.
    fills: Vec<(Color32, Vec<[DVec3; 3]>)>,
}

/// Of the only selected layer. Made again when it or its open effect changes.
struct SelectedShapes {
    layer: Arc<TerrainLayer>,
    open_effect: Option<usize>,
    is_tilted: bool,
    version: GroundVersion,
    open: Option<Vec<DVec3>>,
    fade: Option<Vec<DVec3>>,
    others: Vec<Vec<DVec3>>,
    main: Vec<DVec3>,
    axis: Axis,
}

/// Of a path, empty for other shapes.
#[derive(Default)]
struct Axis {
    curve: Vec<CurvePlace>,
    point_places: Vec<usize>,
    /// In world axes, at the heights of the path where a height effect follows it.
    places: Vec<DVec3>,
}

#[derive(PartialEq)]
struct GroundKey {
    version: GroundVersion,
    frame: ViewFrame,
    pixels_per_point: f32,
    selection: Vec<ElementId>,
    display: LayerDisplay,
    shows_paint: bool,
    is_drawing: bool,
}

/// The chosen layers, and the version of the buildings.
type ClearedKey = (Vec<Arc<TerrainLayer>>, (Instant, u64));

/// What is kept from one image to the next.
#[derive(Default)]
pub struct TerrainPainting {
    shapes: HashMap<SceneryId, LayerShapes>,
    selected: Option<SelectedShapes>,
    /// Outlines of the buildings that the chosen layers clear.
    cleared: Option<(ClearedKey, Vec<Outline>)>,
    ground: Option<(GroundKey, Arc<Mesh>)>,
}

impl TerrainPainting {
    /// The paint and the thin outlines, under everything else.
    pub fn ground(
        &mut self,
        run: &EditorRun<'_>,
        frame: &ViewFrame,
        pixels_per_point: f32,
    ) -> Option<Arc<Mesh>> {
        if run.view.mode != Mode::Terrain {
            return None;
        }
        let outline_colour = layer_colour(run, TERRAIN_LAYERS_LAYER, RAIL)?;
        let key = GroundKey {
            version: ground_version(run),
            frame: *frame,
            pixels_per_point,
            selection: run.editor.selection().to_vec(),
            display: run.editor.display(TERRAIN_LAYERS_LAYER),
            shows_paint: run.view.terrain.shows_paint,
            is_drawing: run.view.tool != Tool::Select,
        };
        if let Some((known, mesh)) = &self.ground
            && *known == key
        {
            return Some(Arc::clone(mesh));
        }
        let opacity = f32::from(key.display.opacity_percent) / 100.0;
        let visible = frame.visible_ground();
        let scenery = &run.editor.content().scenery;
        if self.shapes.len() > 2 * scenery.terrain_layers.len() {
            self.shapes.clear();
        }
        // The first layer of the list is on top.
        let shown: Vec<&Arc<TerrainLayer>> = scenery
            .terrain_layers
            .iter()
            .rev()
            .filter(|layer| is_shown(run.editor, layer) && shape_bounds(layer).touches(&visible))
            .collect();
        let mut mesh = LineMesh::new(frame.view, pixels_per_point);
        let shows_paint = key.shows_paint && frame.viewpoint.metres_per_point > LEAST_PAINT_SCALE;
        if shows_paint {
            for layer in &shown {
                for (colour, triangles) in &self.shapes_of(run, frame, layer).fills {
                    let colour = colour.gamma_multiply(opacity);
                    for triangle in triangles {
                        fill(&mut mesh, frame, triangle, colour);
                    }
                }
            }
        }
        if !key.is_drawing {
            let chosen = chosen_layers(run.editor);
            for layer in &shown {
                if !chosen.iter().any(|known| known.id == layer.id) {
                    let outline = &self.shapes_of(run, frame, layer).outline;
                    stroke(&mut mesh, frame, outline, 1.0, outline_colour);
                }
            }
        }
        let mesh = Arc::new(mesh.finish());
        self.ground = Some((key, Arc::clone(&mesh)));
        Some(mesh)
    }

    fn shapes_of(
        &mut self,
        run: &EditorRun<'_>,
        frame: &ViewFrame,
        layer: &Arc<TerrainLayer>,
    ) -> &LayerShapes {
        let is_tilted = frame.viewpoint.is_tilted;
        let version = ground_version(run);
        let is_known = self
            .shapes
            .get(&layer.id)
            .is_some_and(|known| Arc::ptr_eq(&known.layer, layer) && known.is_tilted == is_tilted);
        if !is_known {
            self.shapes.remove(&layer.id);
        }
        let shapes = self
            .shapes
            .entry(layer.id)
            .or_insert_with(|| LayerShapes::new(run.editor, layer, is_tilted, version));
        // Another layer may have moved the ground under it.
        if is_tilted && shapes.version != version {
            shapes.version = version;
            let fills = shapes.fills.iter_mut();
            let places = fills.flat_map(|(_, triangles)| triangles.iter_mut().flatten());
            for place in places.chain(&mut shapes.outline) {
                place.y = height_of_shown_ground(run.editor, plan(*place));
            }
        }
        shapes
    }

    /// The selection, over the track. Returns the handles, to be drawn over the lines.
    pub fn selection(
        &mut self,
        ui: &Ui,
        run: &EditorRun<'_>,
        frame: &ViewFrame,
        mesh: &mut LineMesh,
        labels: &mut Vec<Label>,
    ) -> Vec<Shape> {
        if run.view.mode != Mode::Terrain || run.view.tool != Tool::Select {
            return Vec::new();
        }
        let Some(colour) = layer_colour(run, TERRAIN_LAYERS_LAYER, SELECTED) else {
            return Vec::new();
        };
        let chosen = chosen_layers(run.editor);
        if chosen.is_empty() {
            return Vec::new();
        }
        self.add_cleared(run, frame, mesh, &chosen);
        Self::add_name(ui, run, frame, labels, &chosen);
        let Some(layer) = run.editor.selected_terrain_layer() else {
            for layer in chosen {
                let outline = &self.shapes_of(run, frame, layer).outline;
                stroke(mesh, frame, outline, 2.0, colour);
            }
            return Vec::new();
        };
        let shapes = self.selected_shapes(run, frame, layer);
        let viewpoint = frame.viewpoint;
        if !viewpoint.is_tilted || viewpoint.metres_per_point < TILTED_DETAIL_SCALE {
            for outline in &shapes.others {
                stroke(mesh, frame, outline, 1.0, colour.gamma_multiply(0.75));
            }
        }
        if let Some(open) = &shapes.open {
            if let Some(fade) = &shapes.fade {
                let dark = INK.gamma_multiply(0.55);
                mesh.dashed_path(frame, fade.iter().copied(), 3.0, dark, FADE_DASHES);
                mesh.dashed_path(frame, fade.iter().copied(), 1.0, colour, FADE_DASHES);
            }
            let width = if viewpoint.is_tilted { 1.5 } else { 2.5 };
            stroke(mesh, frame, open, width, colour);
        } else {
            stroke(mesh, frame, &shapes.main, 2.0, colour);
        }
        let is_followed = follows_path(layer);
        let axis = shapes.axis.places.iter().copied();
        if viewpoint.is_tilted && is_followed {
            stroke(mesh, frame, &shapes.axis.places, 2.0, colour);
        } else if !viewpoint.is_tilted && viewpoint.metres_per_point < DETAIL_SCALE {
            mesh.dashed_path(frame, axis, 1.0, colour, AXIS_DASHES);
        }
        if !viewpoint.is_tilted && viewpoint.metres_per_point < DETAIL_SCALE {
            add_widths(ui, frame, labels, layer, &shapes.axis);
        }
        if let TerrainShape::Path { points } = &layer.shape
            && is_followed
        {
            let lifted = run
                .view
                .terrain
                .chosen_point
                .filter(|_| viewpoint.is_tilted);
            for (index, point) in points.iter().enumerate() {
                // The arrow says it.
                if Some(index) == lifted {
                    continue;
                }
                let position = DVec2::from_array(point.position);
                let height = point
                    .height
                    .unwrap_or_else(|| height_of_shown_ground(run.editor, position));
                if let Some(place) = frame.project(world(position, height)) {
                    let text = format!("{height:.1} m");
                    add_label(ui, frame, labels, place + vec2(0.0, 26.0), text);
                }
            }
        }
        let pointer = ui.input(|input| input.pointer.hover_pos());
        let handles = handle_shapes(run, frame, layer, colour, pointer);
        if let Some(lift) = lift_of(run, frame, layer)
            && let Some(foot) = frame.project(lift.position)
        {
            let place = foot + vec2(14.0 + text_width(ui, &lift.text) / 2.0, -LIFT);
            add_label(ui, frame, labels, place, lift.text);
        }
        handles
    }

    fn selected_shapes(
        &mut self,
        run: &EditorRun<'_>,
        frame: &ViewFrame,
        layer: &Arc<TerrainLayer>,
    ) -> &SelectedShapes {
        let is_tilted = frame.viewpoint.is_tilted;
        let open_effect = run.view.terrain.open_effect;
        let version = ground_version(run);
        let known = self.selected.take().filter(|known| {
            Arc::ptr_eq(&known.layer, layer)
                && known.open_effect == open_effect
                && known.is_tilted == is_tilted
                && (!is_tilted || known.version == version)
        });
        self.selected.insert(known.unwrap_or_else(|| {
            let outline_of = |size: f64, extra: f64| {
                let places = effect_outline(&layer.shape, size, extra);
                closed_on_ground(run.editor, is_tilted, places)
            };
            let open = open_effect.and_then(|index| layer.effects.get(index));
            SelectedShapes {
                layer: Arc::clone(layer),
                open_effect,
                is_tilted,
                version,
                open: open.map(|effect| outline_of(effect.size, 0.0)),
                fade: open
                    .filter(|effect| effect.fade > 0.0)
                    .map(|effect| outline_of(effect.size, effect.fade)),
                others: layer
                    .effects
                    .iter()
                    .enumerate()
                    .filter(|(index, effect)| effect.is_enabled && Some(*index) != open_effect)
                    .map(|(_, effect)| outline_of(effect.size, 0.0))
                    .collect(),
                main: outline_of(main_size(layer), 0.0),
                axis: Axis::new(run.editor, is_tilted, layer),
            }
        }))
    }

    /// Dashes around the buildings that the chosen layers clear.
    fn add_cleared(
        &mut self,
        run: &EditorRun<'_>,
        frame: &ViewFrame,
        mesh: &mut LineMesh,
        chosen: &[&Arc<TerrainLayer>],
    ) {
        if layer_colour(run, SCENERY_LAYER, BUILDING).is_none() {
            return;
        }
        let version = run.overlay.buildings_version;
        let is_known = self.cleared.as_ref().is_some_and(|((layers, known), _)| {
            *known == version
                && layers.len() == chosen.len()
                && layers
                    .iter()
                    .zip(chosen)
                    .all(|(first, second)| Arc::ptr_eq(first, second))
        });
        if !is_known {
            let layers = chosen.iter().map(|&layer| Arc::clone(layer)).collect();
            self.cleared = Some(((layers, version), cleared_buildings(run, chosen)));
        }
        let Some((_, buildings)) = &self.cleared else {
            return;
        };
        let visible = frame.visible_ground();
        for outline in buildings {
            if outline.bounds.touches(&visible) {
                let places = outline.places.iter().copied();
                mesh.dashed_path(frame, places, 1.5, INK, CLEARED_DASHES);
            }
        }
    }

    /// From afar, what is chosen says its name.
    fn add_name(
        ui: &Ui,
        run: &EditorRun<'_>,
        frame: &ViewFrame,
        labels: &mut Vec<Label>,
        chosen: &[&Arc<TerrainLayer>],
    ) {
        if frame.viewpoint.metres_per_point <= DETAIL_SCALE {
            return;
        }
        let places = chosen.iter().flat_map(|layer| raw_places(&layer.shape));
        let bounds = Bounds::around(places);
        let top = DVec2::new(
            f64::midpoint(bounds.minimum.x, bounds.maximum.x),
            bounds.maximum.y,
        );
        let text = match (run.editor.selection(), chosen) {
            ([ElementId::TerrainGroup(id)], _) => {
                let groups = &run.editor.content().scenery.terrain_groups;
                let Some(group) = groups.iter().find(|group| group.id == *id) else {
                    return;
                };
                group.name.clone()
            }
            (_, [layer]) => layer.name.clone(),
            _ => format!("{} layers", chosen.len()),
        };
        if let Some(place) = frame.project(world(top, height_of_shown_ground(run.editor, top))) {
            add_label(ui, frame, labels, place - vec2(0.0, 24.0), text);
        }
    }
}

impl LayerShapes {
    fn new(
        editor: &Editor,
        layer: &Arc<TerrainLayer>,
        is_tilted: bool,
        version: GroundVersion,
    ) -> Self {
        let outline = effect_outline(&layer.shape, main_size(layer), 0.0);
        let height = raw_places(&layer.shape)
            .next()
            .map_or(0.0, |place| height_of_shown_ground(editor, place));
        let lift = |place: DVec2| {
            let place = DVec2::new(place.x, -place.y);
            if is_tilted {
                world(place, height_of_shown_ground(editor, place))
            } else {
                world(place, height)
            }
        };
        let fills = layer
            .effects
            .iter()
            .rev()
            .filter(|effect| effect.is_enabled && effect.strength_percent > 0)
            .filter_map(|effect| {
                let TerrainEffectKind::Paint { material, .. } = effect.kind else {
                    return None;
                };
                let [red, green, blue] = material_colour(material);
                let strength = f32::from(effect.strength_percent) / 100.0;
                let colour =
                    Color32::from_rgb(red, green, blue).gamma_multiply(PAINT_OPACITY * strength);
                let corners = effect_outline(&layer.shape, effect.size, 0.0);
                let triangles = triangles_of(&corners, layer.shape.is_path())
                    .into_iter()
                    .map(|triangle| triangle.map(|index| lift(corners[index])))
                    .collect();
                Some((colour, triangles))
            })
            .collect();
        Self {
            layer: Arc::clone(layer),
            is_tilted,
            version,
            outline: closed_on_ground(editor, is_tilted, outline),
            fills,
        }
    }
}

impl Axis {
    fn new(editor: &Editor, is_tilted: bool, layer: &TerrainLayer) -> Self {
        let TerrainShape::Path { points } = &layer.shape else {
            return Self::default();
        };
        let (curve, point_places) = path_curve(points);
        let is_followed = follows_path(layer) && points.iter().all(|point| point.height.is_some());
        let flat = curve.first().map_or(0.0, |place| {
            height_of_shown_ground(editor, DVec2::new(place.position.x, -place.position.y))
        });
        let places = curve
            .iter()
            .map(|place| {
                let position = DVec2::new(place.position.x, -place.position.y);
                let height = match (is_tilted, is_followed) {
                    (true, true) => place.height,
                    (true, false) => height_of_shown_ground(editor, position),
                    (false, _) => flat,
                };
                world(position, height)
            })
            .collect();
        Self {
            curve,
            point_places,
            places,
        }
    }
}

/// Places of a shape in world x and z, closed, and in the 3D view on the ground all along.
fn closed_on_ground(editor: &Editor, is_tilted: bool, outline: Vec<DVec2>) -> Vec<DVec3> {
    let mut places: Vec<DVec2> = outline
        .into_iter()
        .map(|place| DVec2::new(place.x, -place.y))
        .collect();
    places.extend(places.first().copied());
    if !is_tilted {
        let height = places
            .first()
            .map_or(0.0, |&place| height_of_shown_ground(editor, place));
        return places
            .into_iter()
            .map(|place| world(place, height))
            .collect();
    }
    let on_ground = |place: DVec2| world(place, height_of_shown_ground(editor, place));
    let mut lifted: Vec<DVec3> = places
        .first()
        .map(|&place| on_ground(place))
        .into_iter()
        .collect();
    for pair in places.windows(2) {
        let steps = (pair[0].distance(pair[1]) / GROUND_STEP).ceil() as usize;
        let steps = steps.clamp(1, LARGEST_STEPS);
        lifted.extend(
            (1..=steps).map(|step| on_ground(pair[0].lerp(pair[1], step as f64 / steps as f64))),
        );
    }
    lifted
}

/// The inside of an outline. That of a path is its two sides, one after the other.
fn triangles_of(corners: &[DVec2], is_path: bool) -> Vec<[usize; 3]> {
    let count = corners.len();
    if is_path {
        return (0..(count / 2).saturating_sub(1))
            .flat_map(|index| {
                let other = count - 1 - index;
                [[index, index + 1, other - 1], [index, other - 1, other]]
            })
            .collect();
    }
    ear_clipping(corners)
}

/// A polygon that crosses itself is only partly filled.
fn ear_clipping(corners: &[DVec2]) -> Vec<[usize; 3]> {
    let area: f64 = edges(corners).map(|(start, end)| start.perp_dot(end)).sum();
    let turn = area.signum();
    let mut left: Vec<usize> = (0..corners.len()).collect();
    let mut triangles = Vec::new();
    let (mut index, mut refused) = (0, 0);
    while left.len() >= 3 && refused < left.len() {
        let count = left.len();
        index %= count;
        let ear = [(index + count - 1) % count, index, (index + 1) % count].map(|at| left[at]);
        let [first, second, third] = ear.map(|corner| corners[corner]);
        let bend = (second - first).perp_dot(third - second) * turn;
        let holds = |place: DVec2| {
            [(first, second), (second, third), (third, first)]
                .iter()
                .all(|&(start, end)| (end - start).perp_dot(place - start) * turn > 0.0)
        };
        let is_ear = bend >= 0.0
            && !left
                .iter()
                .any(|corner| !ear.contains(corner) && holds(corners[*corner]));
        if is_ear {
            if bend > 0.0 {
                triangles.push(ear);
            }
            left.remove(index);
            refused = 0;
        } else {
            index += 1;
            refused += 1;
        }
    }
    triangles
}

fn fill(mesh: &mut LineMesh, frame: &ViewFrame, triangle: &[DVec3; 3], colour: Color32) {
    if let [Some(first), Some(second), Some(third)] = triangle.map(|place| frame.project(place)) {
        mesh.quad([first, second, third, third], colour);
    }
}

fn stroke(mesh: &mut LineMesh, frame: &ViewFrame, places: &[DVec3], width: f32, colour: Color32) {
    let dark = INK.gamma_multiply(0.55);
    let places = places.iter().copied();
    mesh.outlined_path(frame, places, (width, width + 2.0), (colour, dark));
}

fn add_label(ui: &Ui, frame: &ViewFrame, labels: &mut Vec<Label>, centre: Pos2, text: String) {
    if !frame.view.contains(centre) {
        return;
    }
    let size = vec2(text_width(ui, &text) + 10.0, 19.0);
    labels.push(Label {
        text,
        kind: LabelKind::Selected,
        centre,
        size,
    });
}

/// Close by, each effect of a path says its width at its edge.
fn add_widths(
    ui: &Ui,
    frame: &ViewFrame,
    labels: &mut Vec<Label>,
    layer: &TerrainLayer,
    axis: &Axis,
) {
    let view = frame.view;
    let wanted = view.min + vec2(view.width() * 0.74, view.height() * 0.6);
    let nearest = axis
        .places
        .iter()
        .enumerate()
        .filter_map(|(index, &place)| Some((index, frame.project(place)?.distance(wanted))))
        .min_by(|first, second| first.1.total_cmp(&second.1));
    let Some((index, _)) = nearest else {
        return;
    };
    let last = axis.curve.len().saturating_sub(1);
    let index = index.clamp(1, last.saturating_sub(1).max(1)).min(last);
    let along =
        axis.curve[(index + 1).min(last)].position - axis.curve[index.saturating_sub(1)].position;
    let along = along.normalize_or_zero();
    let beside = -along.perp();
    let at = axis.curve[index];
    let mut effects: Vec<&TerrainEffect> = layer.effects.iter().collect();
    effects.sort_by(|first, second| first.size.total_cmp(&second.size));
    let middle = (effects.len() as f64 - 1.0) / 2.0;
    for (number, effect) in effects.into_iter().enumerate() {
        let travelled = (number as f64 - middle) * 130.0 * frame.viewpoint.metres_per_point;
        let place = at.position + beside * (effect.size / 2.0 * at.width_share) + along * travelled;
        let kind = match effect.kind {
            TerrainEffectKind::Height { .. } => "Height",
            TerrainEffectKind::Paint { .. } => "Paint",
            TerrainEffectKind::Clear { .. } => "Clear",
        };
        let position = DVec3::new(place.x, axis.places[index].y, place.y);
        if let Some(place) = frame.project(position) {
            let text = format!("{kind} {} m", effect.size);
            add_label(ui, frame, labels, place + vec2(10.0, -18.0), text);
        }
    }
}

fn cleared_buildings(run: &EditorRun<'_>, chosen: &[&Arc<TerrainLayer>]) -> Vec<Outline> {
    let areas: Vec<(Bounds, Vec<[f64; 2]>)> = chosen
        .iter()
        .flat_map(|layer| {
            let clears_buildings = |effect: &&TerrainEffect| {
                effect.is_enabled
                    && matches!(&effect.kind, TerrainEffectKind::Clear { kinds }
                        if kinds.contains(&ClearedKind::Buildings))
            };
            layer
                .effects
                .iter()
                .filter(clears_buildings)
                .map(move |effect| {
                    let outline: Vec<[f64; 2]> = effect_outline(&layer.shape, effect.size, 0.0)
                        .into_iter()
                        .map(|place| [place.x, -place.y])
                        .collect();
                    let places = outline.iter().copied().map(DVec2::from_array);
                    (Bounds::around(places), outline)
                })
        })
        .collect();
    if areas.is_empty() {
        return Vec::new();
    }
    let regions = run.overlay.buildings.regions().filter(|(_, region)| {
        areas
            .iter()
            .any(|(bounds, _)| bounds.touches(&region.bounds))
    });
    regions
        .flat_map(|(_, region)| &region.elements)
        .filter(|building| {
            let corners = building.footprint.iter().copied().map(DVec2::from_array);
            let middle = corners.sum::<DVec2>() / building.footprint.len().max(1) as f64;
            areas
                .iter()
                .any(|(bounds, area)| bounds.contains(middle) && is_inside(area, middle))
        })
        .map(|building| {
            Outline::of(&**building, |position| {
                height_of_ground(run.editor, position)
            })
        })
        .collect()
}

/// The points that define a shape.
fn raw_places(shape: &TerrainShape) -> impl Iterator<Item = DVec2> {
    let places: Vec<DVec2> = match shape {
        TerrainShape::Rectangle(area) | TerrainShape::Ellipse(area) => {
            let centre = DVec2::from_array(area.centre);
            let reach = area.width.hypot(area.length) / 2.0;
            vec![centre - reach, centre + reach]
        }
        TerrainShape::Polygon { points, .. } => {
            points.iter().copied().map(DVec2::from_array).collect()
        }
        TerrainShape::Path { points } => points
            .iter()
            .map(|point| DVec2::from_array(point.position))
            .collect(),
    };
    places.into_iter()
}

/// Around everything that a layer can draw.
fn shape_bounds(layer: &TerrainLayer) -> Bounds {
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
        .map(|effect| {
            let size = if layer.shape.is_path() {
                effect.size / 2.0 * largest_share
            } else {
                effect.size.max(0.0)
            };
            size + effect.fade
        })
        .fold(0.0, f64::max);
    Bounds::around(raw_places(&layer.shape)).expanded(reach + BOUNDS_MARGIN)
}

fn is_shown(editor: &Editor, layer: &TerrainLayer) -> bool {
    let groups = &editor.content().scenery.terrain_groups;
    let is_group_shown = |id| {
        groups
            .iter()
            .any(|group| group.id == id && group.is_visible)
    };
    layer.is_visible && layer.group.is_none_or(is_group_shown)
}

/// Those of the selected group, or the selected ones.
fn chosen_layers(editor: &Editor) -> Vec<&Arc<TerrainLayer>> {
    let selection = editor.selection();
    let layers = &editor.content().scenery.terrain_layers;
    layers
        .iter()
        .filter(|layer| {
            selection.iter().any(|element| match element {
                ElementId::Scenery(id) => *id == layer.id,
                ElementId::TerrainGroup(id) => layer.group == Some(*id),
                _ => false,
            })
        })
        .collect()
}

/// Whether the layers can be taken with the mouse.
fn is_editing(run: &EditorRun<'_>) -> bool {
    run.view.mode == Mode::Terrain
        && run.view.tool == Tool::Select
        && run.editor.display(TERRAIN_LAYERS_LAYER).is_visible
}

/// The ground under a point of the screen.
pub fn pointed_ground(editor: &Editor, frame: &ViewFrame, pointer: Pos2) -> Option<DVec2> {
    place_on_ground(
        frame.viewpoint.centre.y,
        |height| frame.at_height(pointer, height),
        |place| height_of_shown_ground(editor, place),
    )
}

// ---- Handles

/// Of a box: along its width and along its length.
fn box_axes(area: &TerrainBox) -> (DVec2, DVec2) {
    let (sine, cosine) = area.heading_degrees.to_radians().sin_cos();
    (DVec2::new(cosine, -sine), DVec2::new(sine, cosine))
}

/// The arrow of the selected layer.
struct Lift {
    target: Lifted,
    /// Of what it moves, in world axes.
    position: DVec3,
    text: String,
}

fn lift_of(run: &EditorRun<'_>, frame: &ViewFrame, layer: &TerrainLayer) -> Option<Lift> {
    if !frame.viewpoint.is_tilted {
        return None;
    }
    let on_ground = |place: DVec2| world(place, height_of_shown_ground(run.editor, place));
    let at_height = |target: Lifted, place: DVec2, height: f64| Lift {
        target,
        position: world(place, height),
        text: format!("{height:.1} m"),
    };
    let points = match &layer.shape {
        TerrainShape::Path { points } if follows_path(layer) => points.as_slice(),
        _ => &[],
    };
    let chosen = run.view.terrain.chosen_point;
    if let Some((index, point)) = chosen.and_then(|index| Some((index, points.get(index)?))) {
        let place = DVec2::from_array(point.position);
        let height = point.height.unwrap_or_else(|| on_ground(place).y);
        return Some(at_height(Lifted::Point(index), place, height));
    }
    let open = run.view.terrain.open_effect;
    if let Some((index, effect)) = open.and_then(|index| Some((index, layer.effects.get(index)?)))
        && let TerrainEffectKind::Height { change, .. } = effect.kind
    {
        let target = Lifted::Effect(index);
        let place = middle_of(&layer.shape).0;
        match change {
            HeightChange::RaiseBy { metres } => {
                return Some(Lift {
                    target,
                    position: on_ground(place),
                    text: format!("{metres:+.1} m").replace('-', "−"),
                });
            }
            HeightChange::FlattenAt { height } => return Some(at_height(target, place, height)),
            HeightChange::FollowPath => {}
        }
    }
    if points.is_empty() {
        return None;
    }
    let (place, height) = middle_of(&layer.shape);
    Some(at_height(Lifted::WholePath, place, height))
}

/// East and north, and for a path its height there.
fn middle_of(shape: &TerrainShape) -> (DVec2, f64) {
    if let TerrainShape::Path { points } = shape {
        let (curve, _) = path_curve(points);
        return curve
            .get(curve.len() / 2)
            .map_or_else(Default::default, |place| {
                (
                    DVec2::new(place.position.x, -place.position.y),
                    place.height,
                )
            });
    }
    let places: Vec<DVec2> = raw_places(shape).collect();
    let sum: DVec2 = places.iter().sum();
    (sum / places.len().max(1) as f64, 0.0)
}

/// Where each handle is on the screen and in the world. The first ones are taken first.
fn handles(
    run: &EditorRun<'_>,
    frame: &ViewFrame,
    layer: &TerrainLayer,
) -> Vec<(Handle, Pos2, DVec3)> {
    let editor = run.editor;
    let on_ground = |place: DVec2| world(place, height_of_shown_ground(editor, place));
    let shown = |handle: Handle, position: DVec3| {
        frame
            .project(position)
            .map(|place| (handle, place, position))
    };
    match &layer.shape {
        TerrainShape::Rectangle(area) | TerrainShape::Ellipse(area) => {
            let centre = DVec2::from_array(area.centre);
            let (right, forward) = box_axes(area);
            let (half_width, half_length) = (area.width / 2.0, area.length / 2.0);
            let mut found: Vec<_> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .into_iter()
                .filter_map(|(across, along)| {
                    let place =
                        centre + right * (across * half_width) + forward * (along * half_length);
                    shown(Handle::Corner, on_ground(place))
                })
                .collect();
            let open = run.view.terrain.open_effect;
            let open = open.and_then(|index| layer.effects.get(index));
            let mut reach = 0.0;
            if let Some(effect) = open {
                reach = effect.size + effect.fade;
                let place = centre + right * (half_width + reach);
                found.extend(shown(Handle::Fade, on_ground(place)));
            }
            let beyond = half_length + reach + 18.0 * frame.viewpoint.metres_per_point;
            found.extend(shown(Handle::Turn, on_ground(centre + forward * beyond)));
            found
        }
        TerrainShape::Polygon { points, .. } => points
            .iter()
            .enumerate()
            .filter_map(|(index, &point)| {
                shown(Handle::Point(index), on_ground(DVec2::from_array(point)))
            })
            .collect(),
        TerrainShape::Path { points } => {
            let is_followed = follows_path(layer);
            let position = |point: &PathPoint| {
                let place = DVec2::from_array(point.position);
                match point.height.filter(|_| is_followed) {
                    Some(height) => world(place, height),
                    None => on_ground(place),
                }
            };
            points
                .iter()
                .enumerate()
                .filter_map(|(index, point)| shown(Handle::Point(index), position(point)))
                .collect()
        }
    }
}

fn handle_at(run: &EditorRun<'_>, frame: &ViewFrame, pointer: Pos2) -> Option<(Handle, DVec3)> {
    let layer = run.editor.selected_terrain_layer()?;
    if let Some(lift) = lift_of(run, frame, layer)
        && let Some(foot) = frame.project(lift.position)
        && is_on_lift(foot, pointer)
    {
        return Some((Handle::Lift(lift.target), lift.position));
    }
    handles(run, frame, layer)
        .into_iter()
        .find(|(_, place, _)| place.distance(pointer) <= GRAB_RADIUS)
        .map(|(handle, _, position)| (handle, position))
}

pub fn is_on_lift(foot: Pos2, pointer: Pos2) -> bool {
    let offset = pointer - foot;
    offset.x.abs() <= GRAB_RADIUS && (-LIFT - GRAB_RADIUS..=-LIFT_START).contains(&offset.y)
}

/// An arrow with a round head, standing on a ring that lies on the ground.
pub fn lift_shapes(foot: Pos2, tilt: f64, is_pointed: bool) -> Vec<Shape> {
    let colour = if is_pointed { Color32::WHITE } else { GIZMO };
    let shade = colour.lerp_to_gamma(INK, 0.4);
    let flat = (tilt.sin() as f32).max(0.2);
    let ellipse = |centre: Pos2, radius: f32, fill: Color32, stroke: Stroke| {
        Shape::Ellipse(EllipseShape {
            center: centre,
            radius: vec2(radius, radius * flat),
            fill,
            stroke,
            angle: 0.0,
        })
    };
    let neck = foot - vec2(0.0, LIFT - 12.0);
    let tip = foot - vec2(0.0, LIFT + 8.0);
    let stem = [foot, neck];
    let head = [neck - vec2(8.0, 0.0), tip, neck + vec2(8.0, 0.0)];
    let none = Color32::TRANSPARENT;
    vec![
        ellipse(foot, 13.0, none, Stroke::new(4.5, INK)),
        ellipse(foot, 13.0, none, Stroke::new(2.0, colour)),
        Shape::line_segment(stem, Stroke::new(6.0, INK)),
        Shape::line_segment(stem, Stroke::new(3.0, colour)),
        Shape::convex_polygon(head.to_vec(), colour, Stroke::new(3.0, INK)),
        ellipse(neck, 8.0, shade, Stroke::new(1.5, INK)),
        Shape::convex_polygon(head.to_vec(), colour, Stroke::NONE),
    ]
}

fn handle_shapes(
    run: &EditorRun<'_>,
    frame: &ViewFrame,
    layer: &TerrainLayer,
    colour: Color32,
    pointer: Option<Pos2>,
) -> Vec<Shape> {
    let chosen = run.view.terrain.chosen_point;
    let is_followed = layer.shape.is_path() && follows_path(layer);
    let dark = Stroke::new(1.5, INK);
    let mut shapes = Vec::new();
    for (handle, place, position) in handles(run, frame, layer).into_iter().rev() {
        match handle {
            Handle::Fade => {
                shapes.push(Shape::circle_filled(place, 5.0, INK));
                shapes.push(Shape::circle_stroke(place, 5.0, Stroke::new(1.5, colour)));
            }
            Handle::Turn => {
                shapes.push(Shape::circle_filled(place, 5.0, colour));
                shapes.push(Shape::circle_stroke(place, 5.0, dark));
            }
            // Below, over the others.
            Handle::Lift(_) => {}
            Handle::Corner | Handle::Point(_) => {
                // How far from the imported ground.
                if frame.viewpoint.is_tilted && is_followed {
                    let imported = run.editor.layers().imported_ground_height(plan(position));
                    let foot =
                        imported.and_then(|height| frame.project(world(plan(position), height)));
                    if let Some(foot) = foot {
                        let line = Stroke::new(1.0, colour);
                        shapes.extend(Shape::dashed_line(&[place, foot], line, 3.0, 3.0));
                        let tick = [foot - vec2(5.0, 0.0), foot + vec2(5.0, 0.0)];
                        shapes.push(Shape::line_segment(tick, Stroke::new(2.0, colour)));
                    }
                }
                let is_chosen = matches!(handle, Handle::Point(index) if Some(index) == chosen)
                    && layer.shape.is_path();
                let square = Rect::from_center_size(place, Vec2::splat(9.0));
                let inside = if is_chosen { Color32::WHITE } else { colour };
                shapes.push(Shape::rect_filled(square, 0.0, inside));
                shapes.push(Shape::rect_stroke(square, 0.0, dark, StrokeKind::Middle));
                if is_chosen {
                    let around = Rect::from_center_size(place, Vec2::splat(16.0));
                    let white = Stroke::new(1.0, Color32::WHITE);
                    shapes.push(Shape::rect_stroke(around, 0.0, white, StrokeKind::Middle));
                }
            }
        }
    }
    if let Some(lift) = lift_of(run, frame, layer)
        && let Some(foot) = frame.project(lift.position)
    {
        let is_pointed = pointer.is_some_and(|pointer| is_on_lift(foot, pointer));
        shapes.extend(lift_shapes(foot, frame.viewpoint.tilt, is_pointed));
    }
    shapes
}

// ---- Selecting and changing

fn screen_point(place: Pos2) -> DVec2 {
    DVec2::new(f64::from(place.x), f64::from(place.y))
}

/// The place of the curve of a path under the pointer.
fn axis_at(frame: &ViewFrame, layer: &TerrainLayer, axis: &Axis, pointer: Pos2) -> Option<usize> {
    let pointer = screen_point(pointer);
    let on_screen: Vec<Option<Pos2>> = axis
        .places
        .iter()
        .map(|&place| frame.project(place))
        .collect();
    let half_width = main_size(layer) / 2.0;
    let touched = on_screen
        .windows(2)
        .enumerate()
        .filter_map(|(index, pair)| {
            let (start, end) = (screen_point(pair[0]?), screen_point(pair[1]?));
            let distance = distance_to_line(pointer, start, end);
            let metres = half_width * axis.curve[index].width_share;
            let radius = AXIS_RADIUS.max(metres / frame.scale_at(axis.places[index]));
            let nearest_end = if pointer.distance_squared(start) <= pointer.distance_squared(end) {
                index
            } else {
                index + 1
            };
            (distance <= radius).then_some((distance, nearest_end))
        })
        .min_by(|first, second| first.0.total_cmp(&second.0));
    touched.map(|(_, index)| index)
}

/// Whether the pointer is on the shape of a layer.
fn is_on(editor: &Editor, frame: &ViewFrame, layer: &TerrainLayer, pointer: Pos2) -> bool {
    if layer.shape.is_path() {
        let axis = Axis::new(editor, frame.viewpoint.is_tilted, layer);
        return axis_at(frame, layer, &axis, pointer).is_some();
    }
    pointed_ground(editor, frame, pointer)
        .is_some_and(|place| is_inside(&footprint(&layer.shape), place))
}

/// Whether a drag from there changes a layer.
pub fn is_over(run: &EditorRun<'_>, frame: &ViewFrame, pointer: Pos2) -> bool {
    is_editing(run)
        && (handle_at(run, frame, pointer).is_some()
            || chosen_layers(run.editor)
                .into_iter()
                .any(|layer| is_on(run.editor, frame, layer, pointer)))
}

pub fn begin_drag(
    run: &mut EditorRun<'_>,
    frame: &ViewFrame,
    origin: Pos2,
    next_gesture: &mut u64,
) -> Option<TerrainDrag> {
    if !is_editing(run) {
        return None;
    }
    let editor = run.editor;
    let (handle, layers, position) = if let Some((handle, position)) = handle_at(run, frame, origin)
    {
        let layer = editor.selected_terrain_layer()?;
        if let Handle::Point(index) | Handle::Lift(Lifted::Point(index)) = handle
            && layer.shape.is_path()
        {
            run.view.terrain.chosen_point = Some(index);
        }
        (Some(handle), vec![Arc::clone(layer)], position)
    } else {
        let chosen = chosen_layers(editor);
        if !chosen
            .iter()
            .any(|layer| is_on(editor, frame, layer, origin))
        {
            return None;
        }
        let place = pointed_ground(editor, frame, origin)?;
        let position = world(place, height_of_shown_ground(editor, place));
        (None, chosen.into_iter().map(Arc::clone).collect(), position)
    };
    let start = frame.at_height(origin, position.y)?;
    let scenery = &editor.content().scenery;
    let below = layers.iter().map(|layer| layers_below(scenery, layer.id));
    let below = below.collect();
    *next_gesture += 1;
    Some(TerrainDrag {
        gesture: *next_gesture,
        handle,
        layers,
        below,
        origin,
        start,
        position,
    })
}

fn change_of(
    layer: SceneryId,
    shape: Option<TerrainShape>,
    effects: Option<Vec<TerrainEffect>>,
) -> EditCommand {
    EditCommand::ChangeTerrainLayer {
        layer,
        name: None,
        is_visible: None,
        shape,
        effects,
    }
}

pub fn continue_drag(
    drag: &TerrainDrag,
    run: &mut EditorRun<'_>,
    frame: &ViewFrame,
    pointer: Pos2,
) {
    let pointed = frame.at_height(pointer, drag.position.y);
    let commands: Vec<EditCommand> = match drag.handle {
        None => {
            let Some(movement) = pointed.map(|place| place - drag.start) else {
                return;
            };
            let moved = |(layer, below): (&Arc<TerrainLayer>, &TerrainLayers)| {
                let mut shape = shifted(&layer.shape, movement);
                keep_above_ground(run.editor, below, &layer.shape, &mut shape);
                change_of(layer.id, Some(shape), None)
            };
            drag.layers.iter().zip(&drag.below).map(moved).collect()
        }
        Some(handle) => {
            let Some(layer) = drag.layers.first() else {
                return;
            };
            // The arrow only goes up and down: it does not need the ground.
            let command = if let Handle::Lift(target) = handle {
                let up = lifted_by(frame, drag.position, drag.origin, pointer);
                lifted(layer, target, up, lift_steps(frame, drag.position))
            } else {
                let Some(pointed) = pointed else {
                    return;
                };
                let open = run.view.terrain.open_effect;
                let mut command = reshaped(layer, handle, pointed, open);
                if let EditCommand::ChangeTerrainLayer {
                    shape: Some(shape), ..
                } = &mut command
                    && let Some(below) = drag.below.first()
                {
                    keep_above_ground(run.editor, below, &layer.shape, shape);
                }
                command
            };
            vec![command]
        }
    };
    run.actions.push(EditorAction::Apply(ApplyRequest {
        commands,
        name: None,
        gesture: Some(drag.gesture),
    }));
}

/// Metres that an arrow went up, when it was taken at `origin`. `position` is what it moves.
pub fn lifted_by(frame: &ViewFrame, position: DVec3, origin: Pos2, pointer: Pos2) -> f64 {
    let up = f64::from(origin.y - pointer.y) * frame.scale_at(position);
    up / frame.viewpoint.tilt.cos().max(LEAST_TILT_COSINE)
}

/// Of a height changed with an arrow, per metre.
pub fn lift_steps(frame: &ViewFrame, position: DVec3) -> f64 {
    if frame.scale_at(position) < PRECISE_SCALE {
        100.0
    } else {
        10.0
    }
}

/// The change of a layer when its arrow went up by some metres. `steps` is the precision of the
/// result, per metre.
fn lifted(layer: &TerrainLayer, target: Lifted, up: f64, steps: f64) -> EditCommand {
    let raise = |height: &mut f64| {
        *height = ((*height + up) * steps).round() / steps;
        *height = height.clamp(*LIFTED_HEIGHTS.start(), *LIFTED_HEIGHTS.end());
    };
    if let Lifted::Effect(index) = target {
        let mut effects = layer.effects.clone();
        if let Some(effect) = effects.get_mut(index)
            && let TerrainEffectKind::Height { change, .. } = &mut effect.kind
        {
            match change {
                HeightChange::RaiseBy { metres: height } | HeightChange::FlattenAt { height } => {
                    raise(height);
                }
                HeightChange::FollowPath => {}
            }
        }
        return change_of(layer.id, None, Some(effects));
    }
    let mut shape = layer.shape.clone();
    if let TerrainShape::Path { points } = &mut shape {
        for (index, point) in points.iter_mut().enumerate() {
            if target == Lifted::WholePath || target == Lifted::Point(index) {
                point.height.as_mut().map(raise);
            }
        }
    }
    change_of(layer.id, Some(shape), None)
}

/// The points of a path that moved follow the ground under it: those that are on it stay there.
fn keep_above_ground(
    editor: &Editor,
    below: &TerrainLayers,
    old: &TerrainShape,
    new: &mut TerrainShape,
) {
    let (TerrainShape::Path { points: old }, TerrainShape::Path { points: new }) = (old, new)
    else {
        return;
    };
    let ground = |point: &PathPoint| {
        let position = DVec2::from_array(point.position);
        editor.layers().shown_ground_height_with(below, position)
    };
    for (old, new) in old.iter().zip(new) {
        if old.position != new.position
            && let Some(height) = old.height
            && let Some((before, after)) = ground(old).zip(ground(new))
        {
            new.height = Some(((height + after - before) * 100.0).round() / 100.0);
        }
    }
}

/// The change of a layer when one of its handles is at `pointed`.
fn reshaped(
    layer: &TerrainLayer,
    handle: Handle,
    pointed: DVec2,
    open_effect: Option<usize>,
) -> EditCommand {
    let mut shape = layer.shape.clone();
    let mut effects = None;
    match &mut shape {
        TerrainShape::Rectangle(area) | TerrainShape::Ellipse(area) => {
            let offset = pointed - DVec2::from_array(area.centre);
            let (right, forward) = box_axes(area);
            match handle {
                Handle::Corner => {
                    area.width = (offset.dot(right).abs() * 2.0).max(SMALLEST_SIDE);
                    area.length = (offset.dot(forward).abs() * 2.0).max(SMALLEST_SIDE);
                }
                Handle::Turn => {
                    area.heading_degrees = offset.x.atan2(offset.y).to_degrees().rem_euclid(360.0);
                }
                Handle::Fade => {
                    let mut changed = layer.effects.clone();
                    if let Some(effect) = open_effect.and_then(|index| changed.get_mut(index)) {
                        let beyond = offset.dot(right) - area.width / 2.0 - effect.size;
                        effect.fade = beyond.round().max(0.0);
                    }
                    effects = Some(changed);
                }
                Handle::Point(_) | Handle::Lift(_) => {}
            }
        }
        TerrainShape::Polygon { points, .. } => {
            if let Handle::Point(index) = handle
                && let Some(point) = points.get_mut(index)
            {
                *point = pointed.to_array();
            }
        }
        TerrainShape::Path { points } => {
            if let Handle::Point(index) = handle
                && let Some(point) = points.get_mut(index)
            {
                point.position = pointed.to_array();
            }
        }
    }
    let shape = effects.is_none().then_some(shape);
    change_of(layer.id, shape, effects)
}

fn shifted(shape: &TerrainShape, movement: DVec2) -> TerrainShape {
    let moved = |position: &mut [f64; 2]| {
        *position = (DVec2::from_array(*position) + movement).to_array();
    };
    let mut shape = shape.clone();
    match &mut shape {
        TerrainShape::Rectangle(area) | TerrainShape::Ellipse(area) => moved(&mut area.centre),
        TerrainShape::Polygon { points, .. } => points.iter_mut().for_each(moved),
        TerrainShape::Path { points } => {
            points
                .iter_mut()
                .for_each(|point| moved(&mut point.position));
        }
    }
    shape
}

/// A click on a handle or on the axis of the selected path, which keeps it selected. A double click on
/// the axis adds a point there. Returns false when the click is for something else.
pub fn click(run: &mut EditorRun<'_>, frame: &ViewFrame, pointer: Pos2, is_double: bool) -> bool {
    if !is_editing(run) {
        return false;
    }
    let editor = run.editor;
    let Some(layer) = editor.selected_terrain_layer() else {
        return false;
    };
    if let Some((handle, _)) = handle_at(run, frame, pointer) {
        if let Handle::Point(index) | Handle::Lift(Lifted::Point(index)) = handle
            && layer.shape.is_path()
        {
            run.view.terrain.chosen_point = Some(index);
        }
        return true;
    }
    let TerrainShape::Path { points } = &layer.shape else {
        return false;
    };
    let axis = Axis::new(editor, frame.viewpoint.is_tilted, layer);
    let Some(index) = axis_at(frame, layer, &axis, pointer) else {
        return false;
    };
    run.view.terrain.chosen_point = None;
    if !is_double || axis.point_places.contains(&index) {
        return true;
    }
    let Some(place) = axis.curve.get(index) else {
        return true;
    };
    let after = axis.point_places.partition_point(|&at| at < index);
    let mut points = points.clone();
    let has_heights = points.iter().all(|point| point.height.is_some());
    points.insert(
        after,
        PathPoint {
            position: [place.position.x, -place.position.y],
            height: has_heights.then_some(place.height),
            width_share: place.width_share,
        },
    );
    run.view.terrain.chosen_point = Some(after);
    run.apply(change_of(
        layer.id,
        Some(TerrainShape::Path { points }),
        None,
    ));
    true
}

/// True when a point of a path was removed.
pub fn delete_chosen_point(run: &mut EditorRun<'_>) -> bool {
    if run.view.mode != Mode::Terrain {
        return false;
    }
    let editor = run.editor;
    let Some((layer, index)) = editor
        .selected_terrain_layer()
        .zip(run.view.terrain.chosen_point)
    else {
        return false;
    };
    let TerrainShape::Path { points } = &layer.shape else {
        return false;
    };
    if points.len() <= 2 || index >= points.len() {
        return false;
    }
    let mut points = points.clone();
    points.remove(index);
    run.view.terrain.chosen_point = None;
    run.apply(change_of(
        layer.id,
        Some(TerrainShape::Path { points }),
        None,
    ));
    true
}

// ---- Drawing

pub fn is_drawing_tool(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::TerrainRectangle | Tool::TerrainEllipse | Tool::TerrainPolygon | Tool::TerrainPath
    )
}

/// The rectangle from corner to corner, or the ellipse from its middle.
fn area_shape(tool: Tool, start: DVec2, end: DVec2) -> TerrainShape {
    let movement = end - start;
    let size = movement.abs().max(DVec2::splat(SMALLEST_SIDE));
    let area = |centre: DVec2, size: DVec2| TerrainBox {
        centre: centre.to_array(),
        width: size.x,
        length: size.y,
        heading_degrees: 0.0,
    };
    if tool == Tool::TerrainEllipse {
        let size = (movement.abs() * 2.0).max(DVec2::splat(SMALLEST_SIDE));
        TerrainShape::Ellipse(area(start, size))
    } else {
        TerrainShape::Rectangle(area(start + movement / 2.0, size))
    }
}

fn points_shape(tool: Tool, places: impl Iterator<Item = DVec2>) -> TerrainShape {
    if tool == Tool::TerrainPath {
        let point = |place: DVec2| PathPoint {
            position: place.to_array(),
            height: None,
            width_share: 1.0,
        };
        TerrainShape::Path {
            points: places.map(point).collect(),
        }
    } else {
        TerrainShape::Polygon {
            points: places.map(|place| place.to_array()).collect(),
            is_curved: false,
        }
    }
}

/// A click of the polygon or of the path.
pub fn add_point(drawing: &mut Vec<DVec2>, place: DVec2) {
    if drawing
        .last()
        .is_none_or(|last| last.distance(place) > SMALLEST_STEP)
    {
        drawing.push(place);
    }
}

/// The end of a drag of the rectangle or of the ellipse.
pub fn finish_area(run: &mut EditorRun<'_>, options: &ToolOptions, start: DVec2, end: DVec2) {
    let tool = run.view.tool;
    if matches!(tool, Tool::TerrainRectangle | Tool::TerrainEllipse) {
        add_layer(run, options, area_shape(tool, start, end), start);
    }
}

/// Enter ends a polygon or a path. Too few points are kept.
pub fn finish_points(run: &mut EditorRun<'_>, options: &ToolOptions, drawing: &mut Vec<DVec2>) {
    let tool = run.view.tool;
    let least = if tool == Tool::TerrainPath { 2 } else { 3 };
    if drawing.len() < least {
        return;
    }
    let Some(&first) = drawing.first() else {
        return;
    };
    let shape = points_shape(tool, drawing.drain(..));
    add_layer(run, options, shape, first);
}

fn add_layer(run: &mut EditorRun<'_>, options: &ToolOptions, shape: TerrainShape, first: DVec2) {
    let (tool_name, start) = match run.view.tool {
        Tool::TerrainRectangle => ("rectangle", AREA_STARTS[options.area_start]),
        Tool::TerrainEllipse => ("ellipse", AREA_STARTS[options.area_start]),
        Tool::TerrainPolygon => ("polygon", AREA_STARTS[options.area_start]),
        _ => ("path", PATH_STARTS[options.path_start]),
    };
    let name = if matches!(start, "Paint" | "Clear") {
        format!("{start} {tool_name}")
    } else {
        start.to_owned()
    };
    let ground = (height_of_shown_ground(run.editor, first) * 10.0).round() / 10.0;
    let effects = start_effects(start, shape.is_path(), ground);
    run.view.choose_tool(Tool::Select);
    run.view.terrain.open_effect = Some(0);
    run.view.terrain.chosen_point = None;
    run.apply(EditCommand::AddTerrainLayer {
        name,
        shape,
        effects,
        group: None,
    });
}

/// The first settings of a new layer. `ground` is the height at its first point.
fn start_effects(start: &str, is_path: bool, ground: f64) -> Vec<TerrainEffect> {
    let effect = |size: f64, fade: f64, kind: TerrainEffectKind| TerrainEffect {
        is_enabled: true,
        size,
        fade,
        fade_shape: FadeShape::Smooth,
        unevenness_percent: 0,
        strength_percent: 100,
        kind,
    };
    let height = |size, fade, change, earth| {
        effect(
            size,
            fade,
            TerrainEffectKind::Height {
                change,
                earth,
                over_track: false,
            },
        )
    };
    let raise =
        |size, fade, metres, earth| height(size, fade, HeightChange::RaiseBy { metres }, earth);
    let paint = |size, fade, material| {
        let kind = TerrainEffectKind::Paint {
            material,
            covers_roads: false,
        };
        effect(size, fade, kind)
    };
    let clear = |size, kinds: &[ClearedKind]| {
        let kinds = kinds.to_vec();
        effect(size, 0.0, TerrainEffectKind::Clear { kinds })
    };
    let plants = [ClearedKind::Grass, ClearedKind::Plants];
    let size = if is_path { 4.0 } else { 0.0 };
    match start {
        "Raise" => vec![raise(0.0, 15.0, 5.0, EarthMoved::FillAndDig)],
        "Dig" => vec![raise(0.0, 10.0, -3.0, EarthMoved::FillAndDig)],
        "Flatten" => {
            let change = HeightChange::FlattenAt { height: ground };
            vec![height(0.0, 10.0, change, EarthMoved::FillAndDig)]
        }
        "Paint" => vec![paint(size, 1.0, GroundMaterial::Gravel)],
        "Clear" => vec![clear(size, &plants)],
        "Dirt track" => {
            let mut track = paint(3.0, 1.0, GroundMaterial::FieldSoil);
            track.unevenness_percent = 40;
            vec![track, clear(5.0, &plants)]
        }
        "Dyke" => vec![
            paint(4.0, 1.0, GroundMaterial::Gravel),
            paint(16.0, 2.0, GroundMaterial::DryGrass),
            raise(4.0, 6.0, 2.5, EarthMoved::OnlyFill),
            clear(16.0, &[ClearedKind::Plants]),
        ],
        "Ditch" => vec![
            raise(1.5, 2.0, -1.2, EarthMoved::OnlyDig),
            clear(4.0, &[ClearedKind::Plants]),
        ],
        // Level path.
        _ => vec![
            height(4.0, 3.0, HeightChange::FollowPath, EarthMoved::FillAndDig),
            clear(5.0, &plants),
        ],
    }
}

/// What the tool draws, up to the pointer.
pub fn paint_preview(
    run: &EditorRun<'_>,
    frame: &ViewFrame,
    map: &MapState,
    pointer: Option<Pos2>,
    mesh: &mut LineMesh,
    dots: &mut Vec<(Pos2, f32, Color32)>,
) {
    let tool = run.view.tool;
    if !is_drawing_tool(tool) {
        return;
    }
    let editor = run.editor;
    let shape = if let Some((start, end)) = map.drawn_area() {
        area_shape(tool, start, end)
    } else if map.drawing.is_empty() {
        return;
    } else {
        let pointed = pointer.and_then(|pointer| pointed_ground(editor, frame, pointer));
        points_shape(tool, map.drawing.iter().copied().chain(pointed))
    };
    let size = if shape.is_path() { PREVIEW_WIDTH } else { 0.0 };
    let corners = effect_outline(&shape, size, 0.0);
    let lift = |place: DVec2| {
        let place = DVec2::new(place.x, -place.y);
        world(place, height_of_shown_ground(editor, place))
    };
    for triangle in triangles_of(&corners, shape.is_path()) {
        let triangle = triangle.map(|index| lift(corners[index]));
        fill(mesh, frame, &triangle, SELECTED.gamma_multiply(0.15));
    }
    let outline = closed_on_ground(editor, frame.viewpoint.is_tilted, corners);
    stroke(mesh, frame, &outline, 2.0, SELECTED);
    for &place in &map.drawing {
        if let Some(place) = frame.project(world(place, height_of_shown_ground(editor, place))) {
            dots.push((place, 4.0, SELECTED));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_concave_polygon_is_filled_without_its_hollow() {
        // An L, in both directions.
        let mut corners = [
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 1.0],
            [1.0, 1.0],
            [1.0, 3.0],
            [0.0, 3.0],
        ]
        .map(DVec2::from_array);
        for _ in 0..2 {
            let area: f64 = ear_clipping(&corners)
                .into_iter()
                .map(|[first, second, third]| {
                    let side = corners[second] - corners[first];
                    side.perp_dot(corners[third] - corners[first]).abs() / 2.0
                })
                .sum();
            assert!((area - 6.0).abs() < 1e-9, "{area}");
            corners.reverse();
        }
    }
}
