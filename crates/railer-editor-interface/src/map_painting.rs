//! What is drawn over the view of the route: sources, track, selection, handles and labels.

use std::sync::Arc;
use std::time::Instant;

use egui::{
    Align2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use glam::{DVec2, DVec3};
use railer_import::laying::edit::TURNOUTS;
use railer_scenery::structures::fitting::{Fitted, is_taken};
use railer_sim::format::scenery::ObjectHeight;
use railer_sim::format::structure::Structure;
use railer_sim::format::track::{
    NodeKind, SegmentId, Side, SignId, SignalId, SignalMount, StructureKind, TravelDirection,
};

use super::EditorRun;
use super::colours::{
    BLANK_LAND, BRIDGE, BUILDING, INK, LOWERED, PLATFORM, PLATFORM_EDGE, RAIL, RAISED, SELECTED,
    STANDING_TRAIN, VEGETATION, siding_colour, source_colour,
};
use super::layers_panel::{attribution_text, layer_colour};
use super::line_mesh::{Dashes, LineMesh};
use super::map::{
    MapDrag, MapState, TRACK_RADIUS, height_handles, signed, structure_handles, track_handle,
    visible_part,
};
use super::marks::MarkPlace;
use super::names::label;
use super::outline_grid::{LEAST_OUTLINE_SIZE, OutlineGrids, OutlineGroup};
use super::profile::MARK_STEP;
use super::profile_view::ProfileState;
use super::terrain_map::{self, TerrainPainting};
use super::tool_row::{MOUNTS, SIGNAL_KINDS, sign_kind};
use super::yard_properties::count_text;
use railer_editor::commands::EditCommand;
use railer_editor::elements::{ElementId, SCENERY_LAYER, SIGNS_LAYER, TRACK_LAYER};
use railer_editor::layers::LayerData;
use railer_editor::layers::ROUTE_LAYERS;
use railer_editor::overlay::{
    ElementShape, Label, LabelKind, MarkLook, Outline, OutlinedScenery, RegionOutlines,
    SegmentLine, SourceLook, TrackMark, TrackPlace, height_of_ground, place_labels, source_look,
    thousands,
};
use railer_editor::problems::{Problem, Severity};
use railer_editor::signals::BlockEnd;
use railer_editor::structures::{StructureAxes, StructureHandle, joints, outlines};
use railer_editor::survey::{plan, world};
use railer_editor::view::{Bounds, Mode, Tool, ViewFrame, sentence};
use railer_editor::workspace::LayerDisplay;
use railer_editor::yards::{SidingUse, YardShape, train_length};
use railer_renderer::{ContourLines, MapLineLayer, MapLines};
use railer_widgets::style::{DARK, text_font};
use railer_widgets::widgets::{show_text, text_width};

const KILOMETRE_LAYER: &str = "kilometre_points";
const LABEL_HEIGHT: f32 = 19.0;
const LABEL_PADDING: f32 = 5.0;
/// From a place to the edge of its label, in points.
const LABEL_DISTANCE: f32 = 18.0;
/// The same for a signal or a sign, which is drawn there.
const MARK_LABEL_DISTANCE: f32 = 44.0;
/// Metres per point beyond which signals have no name.
const LARGEST_NAME_SCALE: f64 = 2.5;
/// Of the one that is about to be placed.
const PREVIEW_OPACITY: f32 = 0.8;
/// Metres per point beyond which switches, then the names of the stations, are out of place.
const LARGEST_SWITCH_SCALE: f64 = 4.0;
/// Up to there, the platforms of the image are large enough.
const LARGEST_PLATFORM_SCALE: f64 = 0.5;
const LEAST_STATION_SCALE: f64 = 1.5;
/// Between two kilometre points, in metres and in points. Multiples of `MARK_STEP`.
const KILOMETRE_STEPS: [f64; 4] = [100.0, 200.0, 500.0, 1000.0];
const LEAST_KILOMETRE_STEP: f64 = 95.0;
/// Metres from the middle of the track to where the marks of a line start.
const MARK_OFFSET: f64 = 3.0;
const MARK_LENGTH: f64 = 10.0;
/// Metres from the middle of the track to the frame around a bridge, and to its edges.
const STRUCTURE_FRAME: f64 = 4.0;
const STRUCTURE_EDGE: f64 = 2.6;
const BALLAST_HALF_WIDTH: f64 = 2.55;
const CATENARY_HEIGHT: f64 = 5.5;
/// Of the colour of a yard track, around its rails, in points.
const SIDING_WIDTH: f32 = 11.0;
const SIDING_OPACITY: f32 = 0.8;
const SOURCE_DASHES: Dashes = Dashes {
    length: 7.0,
    gap: 5.0,
};
const SCALE_LENGTHS: [f64; 10] = [
    10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0,
];
/// Up to how many metres per point, and the metres between two contour lines.
const CONTOUR_STEPS: [(f64, f32); 6] = [
    (0.15, 0.5),
    (0.6, 1.0),
    (1.5, 2.0),
    (4.0, 5.0),
    (12.0, 10.0),
    (30.0, 20.0),
];
const LEAST_SCALE_WIDTH: f64 = 48.0;

/// The lines of the route and of its sources, which are only drawn again when something changes.
#[derive(Default)]
pub struct KeptLines {
    key: Option<LinesKey>,
    mesh: Arc<Mesh>,
    /// Drawn by the graphics card, under the mesh.
    map_line_layers: Vec<MapLineLayer>,
    outline_grids: OutlineGrids,
    terrain: TerrainPainting,
}

/// Everything these lines depend on.
#[derive(PartialEq)]
struct LinesKey {
    overlay: (Instant, u64),
    frame: ViewFrame,
    pixels_per_point: f32,
    mode: Mode,
    shows_earth_moved: bool,
    /// Of the layers of the route, then of the sources.
    displays: Vec<LayerDisplay>,
}

impl LinesKey {
    fn new(run: &EditorRun<'_>, frame: &ViewFrame, pixels_per_point: f32) -> Self {
        let sources = run.editor.layers().iter().map(|(id, _)| id);
        Self {
            overlay: run.overlay.version(),
            frame: *frame,
            pixels_per_point,
            mode: run.view.mode,
            shows_earth_moved: run.view.shows_earth_moved,
            displays: ROUTE_LAYERS
                .into_iter()
                .chain(sources)
                .map(|id| run.editor.display(id))
                .collect(),
        }
    }
}

struct Map<'a> {
    run: &'a EditorRun<'a>,
    frame: &'a ViewFrame,
    visible: Bounds,
    mesh: LineMesh,
    /// Signals and signs, whether they are selected, and their opacity. Drawn over the lines.
    marks: Vec<(MarkPlace, bool, f32)>,
    /// Centre, radius and colour. Drawn over the rest.
    dots: Vec<(Pos2, f32, Color32)>,
    labels: Vec<Label>,
}

/// Of the ground shown, while a source of the bare ground is visible.
fn contour_lines(run: &EditorRun<'_>, frame: &ViewFrame) -> Option<ContourLines> {
    let mut grounds = run.editor.layers().iter().filter(|(_, layer)| {
        source_look(&layer.source) == Some(SourceLook::Contours)
            && matches!(layer.data, LayerData::Elevation(_))
    });
    let display = grounds.find_map(|(id, _)| {
        let display = run.editor.display(id);
        display.is_visible.then_some(display)
    })?;
    let scale = frame.viewpoint.metres_per_point;
    let step = CONTOUR_STEPS
        .into_iter()
        .find(|(largest_scale, _)| scale <= *largest_scale)
        .map_or(50.0, |(_, step)| step);
    Some(ContourLines {
        step,
        opacity: f32::from(display.opacity_percent) / 100.0,
    })
}

/// Returns what the renderer has to draw under the interface.
pub fn paint_map(
    ui: &Ui,
    run: &EditorRun<'_>,
    frame: &ViewFrame,
    map: &MapState,
    profile: &ProfileState,
    pointer: Option<Pos2>,
    kept: &mut KeptLines,
) -> Option<MapLines> {
    let painter = ui.painter_at(frame.view);
    if run.editor.is_blank() {
        painter.rect_filled(frame.view, CornerRadius::ZERO, BLANK_LAND);
        return None;
    }
    let pixels_per_point = ui.pixels_per_point();
    let new_mesh = || LineMesh::new(frame.view, pixels_per_point);
    let mut painting = Map {
        run,
        frame,
        visible: frame.visible_ground(),
        mesh: new_mesh(),
        marks: Vec::new(),
        dots: Vec::new(),
        labels: Vec::new(),
    };
    let key = LinesKey::new(run, frame, pixels_per_point);
    if kept.key.as_ref() != Some(&key) {
        kept.map_line_layers = painting.map_line_layers(&mut kept.outline_grids);
        painting.add_scenery();
        painting.add_track();
        painting.add_source_tracks();
        kept.mesh = Arc::new(std::mem::replace(&mut painting.mesh, new_mesh()).finish());
        kept.key = Some(key);
    }
    painting.add_sidings(ui);
    painting.add_switches();
    painting.add_source_labels(ui);
    painting.add_marks(ui);
    painting.add_selection(ui);
    painting.add_standing_trains();
    let terrain_ground = kept.terrain.ground(run, frame, pixels_per_point);
    let handles = kept
        .terrain
        .selection(ui, run, frame, &mut painting.mesh, &mut painting.labels);
    painting.add_problems(ui);
    painting.add_stations(ui);
    painting.add_kilometre_points(ui, profile);
    painting.add_preview(ui, map, pointer);
    if let Some(fitted) = &map.missing_structure {
        painting.add_fitted(ui, fitted, false);
    }
    painting.add_pointed_place(profile);
    let Map {
        mesh,
        marks,
        dots,
        labels,
        ..
    } = painting;
    if let Some(ground) = terrain_ground.filter(|mesh| !mesh.is_empty()) {
        painter.add(Shape::mesh(ground));
    }
    if !kept.mesh.is_empty() {
        painter.add(Shape::mesh(Arc::clone(&kept.mesh)));
    }
    mesh.show(&painter);
    let kept_free: Vec<Rect> = marks.iter().map(|(place, ..)| place.kept_free()).collect();
    for (place, is_selected, opacity) in marks {
        place.paint(&painter, is_selected, opacity);
    }
    for (centre, radius, colour) in dots {
        painter.circle(centre, radius, colour, Stroke::new(1.5, INK));
    }
    painter.extend(handles);
    let taken = match map.drag {
        Some(MapDrag::Structure { handle, .. }) => Some(handle),
        _ => None,
    };
    for handle in height_handles(run, frame) {
        if let Some(foot) = frame.project(handle.position) {
            let is_pointed = taken.map_or_else(
                || pointer.is_some_and(|pointer| terrain_map::is_on_lift(foot, pointer)),
                |taken| taken == handle.handle,
            );
            painter.extend(terrain_map::lift_shapes(
                foot,
                frame.viewpoint.tilt,
                is_pointed,
            ));
        }
    }
    paint_labels(ui, &painter, labels, &kept_free, frame.view);
    paint_scale(ui, frame);
    paint_attribution(ui, run, frame.view);
    Some(MapLines {
        contours: contour_lines(run, frame),
        view: frame.map_view(),
        least_outline_size: LEAST_OUTLINE_SIZE as f32,
        layers: kept.map_line_layers.clone(),
    })
}

impl Map<'_> {
    /// Two parallel lines, closed at both ends.
    fn add_frame(&mut self, line: &SegmentLine, (start, end): (f64, f64)) {
        let edge = |offset: f64| {
            line.part(start, end)
                .map(move |sample| sample.beside(offset))
        };
        let mut places: Vec<DVec3> = edge(-STRUCTURE_FRAME).collect();
        let far_edge: Vec<DVec3> = edge(STRUCTURE_FRAME).collect();
        places.extend(far_edge.into_iter().rev());
        places.push(places[0]);
        let places = places.iter().copied();
        self.mesh
            .outlined_path(self.frame, places, (3.0, 6.0), (SELECTED, INK));
    }

    /// A line across the track, `length` points long on the screen.
    fn add_mark(
        &mut self,
        line: &SegmentLine,
        distance: f64,
        (from, to): (f64, f64),
        width: f32,
        colour: Color32,
    ) {
        let sample = line.at(distance);
        self.mesh.path(
            self.frame,
            [sample.beside(from), sample.beside(to)],
            width,
            colour,
        );
    }

    /// A label beside a place. `right` gives the direction, on the plan.
    fn add_label(
        &mut self,
        ui: &Ui,
        position: DVec3,
        right: DVec2,
        text: String,
        kind: LabelKind,
        distance: f32,
    ) {
        let offset = right * self.frame.scale_at(position) * 10.0;
        let beside = position + DVec3::new(offset.x, 0.0, -offset.y);
        let (Some(place), Some(beside)) =
            (self.frame.project(position), self.frame.project(beside))
        else {
            return;
        };
        // The text is only measured for what the view shows.
        if !self.frame.view.contains(place) {
            return;
        }
        let size = vec2(text_width(ui, &text) + 2.0 * LABEL_PADDING, LABEL_HEIGHT);
        let direction = (beside - place).normalized();
        let half_size = size.x / 2.0 * direction.x.abs() + size.y / 2.0 * direction.y.abs();
        self.labels.push(Label {
            text,
            kind,
            centre: place + direction * (distance + half_size),
            size,
        });
    }

    /// Too many lines for the mesh. The first ones are under the others.
    fn map_line_layers(&self, grids: &mut OutlineGrids) -> Vec<MapLineLayer> {
        let (run, frame, visible) = (self.run, self.frame, &self.visible);
        let overlay = run.overlay;
        let sources: Vec<_> = overlay
            .sources
            .iter()
            .enumerate()
            .filter_map(|(index, source)| {
                let colour = layer_colour(run, &source.id, source_colour(source.look))?;
                Some((index, source, colour))
            })
            .collect();
        let mut layers = Vec::new();
        for &(index, source, colour) in &sources {
            let group = OutlineGroup::SourceBuildings(index);
            let outlines = source.buildings.iter().map(|(_, building)| building);
            let grid = grids.get(group, [0, 0], overlay.sources_version, outlines);
            layers.push(grid.layer(frame, visible, 1.2, colour));
        }
        if let Some(colour) = layer_colour(run, SCENERY_LAYER, VEGETATION) {
            let group = OutlineGroup::Vegetation;
            self.add_region_layers(
                &mut layers,
                grids,
                group,
                &overlay.vegetation,
                (2.0, colour),
            );
        }
        if let Some(colour) = layer_colour(run, SCENERY_LAYER, BUILDING) {
            let group = OutlineGroup::Buildings;
            self.add_region_layers(&mut layers, grids, group, &overlay.buildings, (1.5, colour));
        }
        for &(index, source, colour) in &sources {
            let group = OutlineGroup::Shores(index);
            let shores = source.shores.iter();
            let grid = grids.get(group, [0, 0], overlay.sources_version, shores);
            layers.push(grid.layer(frame, visible, 1.6, colour));
        }
        layers
    }

    /// One layer for each region that was shown: those out of view have nothing to draw, but keep
    /// their lines on the graphics card.
    fn add_region_layers<T: OutlinedScenery>(
        &self,
        layers: &mut Vec<MapLineLayer>,
        grids: &mut OutlineGrids,
        group: OutlineGroup,
        outlines: &RegionOutlines<T>,
        (width, colour): (f32, Color32),
    ) {
        let viewpoint = self.frame.viewpoint;
        let ground = |position| height_of_ground(self.run.editor, position);
        for (key, region) in outlines.regions() {
            // A region whose outlines are all too small to be seen is not even measured.
            let is_large_enough = viewpoint.is_tilted
                || region.largest_size >= LEAST_OUTLINE_SIZE * viewpoint.metres_per_point;
            if grids.has(group, key, region.version)
                || is_large_enough && region.bounds.touches(&self.visible)
            {
                let outlines = region.outlines(ground).iter();
                let outlines = outlines.map(|(_, outline)| outline);
                let grid = grids.get(group, key, region.version, outlines);
                layers.push(grid.layer(self.frame, &self.visible, width, colour));
            }
        }
    }

    fn add_scenery(&mut self) {
        let run = self.run;
        let overlay = run.overlay;
        let layer = |colour: Color32| layer_colour(run, SCENERY_LAYER, colour);
        let (Some(object_colour), Some(platform_colour), Some(edge)) =
            (layer(BUILDING), layer(PLATFORM), layer(PLATFORM_EDGE))
        else {
            return;
        };
        // Closer, the real ones are better.
        let viewpoint = self.frame.viewpoint;
        let fills_platforms =
            !viewpoint.is_tilted && viewpoint.metres_per_point > LARGEST_PLATFORM_SCALE;
        for (_, platform) in &overlay.platforms {
            if !platform.bounds.touches(&self.visible) {
                continue;
            }
            // Its two edges, the second one backwards, then the first place again.
            let count = platform.places.len() - 1;
            let last_index = if fills_platforms { count / 2 - 1 } else { 0 };
            for index in 0..last_index {
                let corners = [index, index + 1, count - 2 - index, count - 1 - index]
                    .map(|index| self.frame.project(platform.places[index]));
                if let [Some(first), Some(second), Some(third), Some(fourth)] = corners {
                    self.mesh
                        .quad([first, second, third, fourth], platform_colour);
                }
            }
            let places = platform.places.iter().copied();
            self.mesh.path(self.frame, places, 1.0, edge);
        }
        for object in &run.editor.content().scenery.objects {
            let position = DVec2::from_array(object.position);
            if !self.visible.contains(position) {
                continue;
            }
            let height = match object.height {
                ObjectHeight::AboveGround { metres } => {
                    height_of_ground(run.editor, position) + metres
                }
                ObjectHeight::Absolute { metres } => metres,
            };
            if let Some(place) = self.frame.project(world(position, height)) {
                self.mesh.square(place, 7.0, object_colour, INK);
            }
        }
        if run.view.mode == Mode::Scenery {
            for range in &run.editor.content().scenery.catenary {
                if let Some(line) = overlay.line(range.segment) {
                    let wire = line
                        .part(range.start_distance, range.end_distance)
                        .map(|sample| sample.position + DVec3::Y * CATENARY_HEIGHT);
                    self.mesh
                        .dashed_path(self.frame, wire, 1.5, edge, SOURCE_DASHES);
                }
            }
        }
    }

    fn add_track(&mut self) {
        let run = self.run;
        let layer = |colour: Color32| layer_colour(run, TRACK_LAYER, colour);
        let (Some(rail), Some(ink), Some(bridge)) = (layer(RAIL), layer(INK), layer(BRIDGE)) else {
            return;
        };
        let lines: Vec<&SegmentLine> = run
            .overlay
            .lines
            .iter()
            .filter(|line| line.bounds.touches(&self.visible))
            .collect();
        if run.view.mode == Mode::Terrain && run.view.shows_earth_moved {
            for line in &lines {
                self.add_earth_moved(line);
            }
        }
        for structure in &run.editor.content().track.structures {
            let Some(line) = lines.iter().find(|line| line.id == structure.segment) else {
                continue;
            };
            for side in [-STRUCTURE_EDGE, STRUCTURE_EDGE] {
                let edge = line
                    .part(structure.start_distance, structure.end_distance)
                    .map(|sample| sample.beside(side));
                match structure.kind {
                    StructureKind::Bridge => {
                        self.mesh.outlined_path(
                            self.frame,
                            edge.collect::<Vec<_>>(),
                            (2.0, 4.0),
                            (bridge, ink),
                        );
                    }
                    StructureKind::Tunnel | StructureKind::Covered => {
                        self.mesh
                            .dashed_path(self.frame, edge, 2.0, bridge, SOURCE_DASHES);
                    }
                }
            }
        }
        for line in &lines {
            let places = line.samples.iter().map(|sample| sample.position);
            self.mesh
                .outlined_path(self.frame, places, (1.8, 4.0), (rail, ink));
        }
    }

    /// The tracks of the yards in the colour of their use, and what stands on them.
    fn add_sidings(&mut self, ui: &Ui) {
        let run = self.run;
        if run.view.mode != Mode::Yards {
            return;
        }
        let yard = &run.editor.content().yard;
        let selection = run.editor.selection();
        for siding in &yard.sidings {
            let Some(line) = run.overlay.line(siding.segment) else {
                continue;
            };
            if !line.bounds.touches(&self.visible) {
                continue;
            }
            let places = |start: f64, end: f64| -> Vec<DVec3> {
                line.part(start, end).map(|one| one.position).collect()
            };
            let (start, end) = (siding.start_distance, siding.end_distance);
            let is_selected = selection.contains(&ElementId::Siding(siding.id));
            if !is_selected {
                let colour = siding_colour(SidingUse::of(siding)).gamma_multiply(SIDING_OPACITY);
                self.mesh
                    .path(self.frame, places(start, end), SIDING_WIDTH, colour);
                self.mesh
                    .outlined_path(self.frame, places(start, end), (1.8, 4.0), (RAIL, INK));
                let middle = line.at(f64::midpoint(start, end));
                let (kind, name) = (LabelKind::Station, siding.name.clone());
                self.add_label(ui, middle.position, middle.right, name, kind, 4.0);
            }
        }
    }

    /// Over the selection, which covers the track.
    fn add_standing_trains(&mut self) {
        let run = self.run;
        if run.view.mode != Mode::Yards {
            return;
        }
        let yard = &run.editor.content().yard;
        for entry in &yard.standing_trains {
            let mut sidings = yard.sidings.iter();
            let Some(siding) = sidings.find(|siding| siding.id == entry.siding) else {
                continue;
            };
            let start = siding.start_distance + entry.distance;
            let end = start + train_length(&entry.train).unwrap_or(0.0);
            if let Some(line) = run.overlay.line(siding.segment)
                && line.bounds.touches(&self.visible)
            {
                let part = line.part(start, end.min(line.length()));
                let places: Vec<DVec3> = part.map(|one| one.position).collect();
                self.mesh
                    .outlined_path(self.frame, places, (5.0, 7.5), (STANDING_TRAIN, INK));
            }
        }
    }

    fn add_switches(&mut self) {
        let run = self.run;
        if self.frame.viewpoint.metres_per_point > LARGEST_SWITCH_SCALE {
            return;
        }
        let Some(rail) = layer_colour(run, TRACK_LAYER, RAIL) else {
            return;
        };
        for node in &run.editor.content().track.nodes {
            if let NodeKind::Switch { stem, .. } = node.kind
                && let Some(pose) = run.editor.survey().end_pose(stem)
                && let Some(place) = self.frame.project(pose.position)
                && self.frame.view.contains(place)
            {
                self.dots.push((place, 5.0, rail));
            }
        }
    }

    /// The stronger the colour, the more the ground moves.
    fn add_earth_moved(&mut self, line: &SegmentLine) {
        let survey = self.run.editor.survey();
        let half_width = BALLAST_HALF_WIDTH + self.run.editor.content().scenery.earthworks.shoulder;
        for pair in line.samples.windows(2) {
            let Some(height) = pair[0].earth_moved() else {
                continue;
            };
            if survey.structure_at(line.id, pair[0].distance).is_some() {
                continue;
            }
            let colour = if height > 0.0 { RAISED } else { LOWERED };
            let strength = (height.abs() * 1.6).clamp(0.05, 0.95) as f32;
            let corners = [
                pair[0].beside(-half_width),
                pair[1].beside(-half_width),
                pair[1].beside(half_width),
                pair[0].beside(half_width),
            ]
            .map(|corner| self.frame.project(corner));
            if let [Some(first), Some(second), Some(third), Some(fourth)] = corners {
                self.mesh.quad(
                    [first, second, third, fourth],
                    colour.gamma_multiply(strength),
                );
            }
        }
    }

    fn add_source_tracks(&mut self) {
        let overlay = self.run.overlay;
        for source in &overlay.sources {
            let Some(colour) = layer_colour(self.run, &source.id, source_colour(source.look))
            else {
                continue;
            };
            for (_, track) in &source.tracks {
                if !track.bounds.touches(&self.visible) {
                    continue;
                }
                let places = track.places.iter().copied();
                if track.is_drawn && source.look == SourceLook::RealTracks {
                    self.mesh
                        .dashed_path(self.frame, places, 1.6, colour, SOURCE_DASHES);
                } else if track.is_drawn {
                    self.mesh.path(self.frame, places, 1.6, colour);
                }
            }
            for &(_, position) in &source.points {
                if let Some(place) = self.frame.project(position) {
                    self.mesh.square(place, 8.0, colour, INK);
                }
            }
        }
    }

    fn add_source_labels(&mut self, ui: &Ui) {
        for source in &self.run.overlay.sources {
            if !self.run.editor.display(&source.id).is_visible {
                continue;
            }
            for (_, track) in &source.tracks {
                if let Some(text) = &track.label
                    && track.bounds.touches(&self.visible)
                {
                    self.add_source_label(ui, track, text.clone());
                }
            }
        }
    }

    /// Beside the place nearest to the middle of the view.
    fn add_source_label(&mut self, ui: &Ui, track: &Outline, text: String) {
        let middle = self.frame.view.center();
        let nearest = track
            .places
            .windows(2)
            .filter_map(|pair| {
                let distance = self.frame.project(pair[0])?.distance(middle);
                Some((pair, distance))
            })
            .min_by(|first, second| first.1.total_cmp(&second.1));
        if let Some((pair, _)) = nearest {
            let along = plan(pair[1] - pair[0]).normalize_or_zero();
            let right = DVec2::new(along.y, -along.x);
            self.add_label(ui, pair[0], right, text, LabelKind::Source, LABEL_DISTANCE);
        }
    }

    fn add_marks(&mut self, ui: &Ui) {
        let run = self.run;
        let display = run.editor.display(SIGNS_LAYER);
        if !display.is_visible {
            return;
        }
        let opacity = f32::from(display.opacity_percent) / 100.0;
        let block_end = run.overlay.block().map(|block| block.end);
        for mark in &run.overlay.marks {
            let position = mark.place.position;
            if !self.visible.contains(plan(position)) {
                continue;
            }
            let Some(place) = MarkPlace::new(self.frame, mark) else {
                continue;
            };
            let is_selected = run.editor.selection().contains(&mark.element);
            self.marks.push((place, is_selected, opacity));
            let has_name = !is_selected
                && !mark.name.is_empty()
                && self.frame.scale_at(position) < LARGEST_NAME_SCALE;
            if has_name {
                let ends_block = matches!(
                    (&mark.element, block_end),
                    (ElementId::Signal(id), Some(BlockEnd::Signal(end))) if *id == end
                );
                let kind = if ends_block {
                    LabelKind::Selected
                } else {
                    LabelKind::Signal
                };
                let (side, name) = (mark.towards_free_side(), mark.name.clone());
                self.add_label(ui, position, side, name, kind, MARK_LABEL_DISTANCE);
            }
        }
    }

    /// Of the selected signal, up to the next one.
    fn add_block(&mut self, ui: &Ui) {
        let overlay = self.run.overlay;
        let Some(block) = overlay.block() else {
            return;
        };
        let colour = SELECTED.gamma_multiply(0.75);
        for &(segment, from, to) in &block.stretches {
            if let Some(line) = overlay.line(segment) {
                let places = line
                    .part(from.min(to), from.max(to))
                    .map(|sample| sample.position);
                self.mesh.path(self.frame, places, 9.0, colour);
            }
        }
        let first = block
            .stretches
            .first()
            .map(|&(segment, from, _)| (segment, from));
        let last = block
            .stretches
            .last()
            .map(|&(segment, _, to)| (segment, to));
        for (segment, distance) in first.into_iter().chain(last) {
            if let Some(line) = overlay.line(segment) {
                let reach = 9.0 * self.frame.scale_at(line.at(distance).position);
                self.add_mark(line, distance, (-reach, reach), 3.0, SELECTED);
            }
        }
        if let Some((segment, distance)) = block.middle()
            && let Some(line) = overlay.line(segment)
        {
            let sample = line.at(distance);
            let text = format!("Block, {} m", thousands(block.length, 0));
            self.add_label(
                ui,
                sample.position,
                sample.right,
                text,
                LabelKind::Selected,
                MARK_LABEL_DISTANCE,
            );
        }
    }

    fn add_structure(&mut self, structure: &Structure, axes: &StructureAxes, colour: Color32) {
        for line in outlines(structure) {
            let places: Vec<DVec3> = line.into_iter().map(|point| axes.world(point)).collect();
            self.mesh
                .outlined_path(self.frame, places, (2.0, 4.0), (colour, INK));
        }
    }

    /// Lines of the structures close enough to be seen, then the handles of the selected one.
    fn add_structures(&mut self) {
        const SMALLEST_SCALE: f64 = 0.8;
        let run = self.run;
        let is_close = self.frame.viewpoint.metres_per_point < SMALLEST_SCALE;
        let selection = run.editor.selection();
        for object in &run.editor.content().scenery.objects {
            let Some(structure) = &object.structure else {
                continue;
            };
            let is_selected = selection.contains(&ElementId::Scenery(object.id));
            let position = DVec2::from_array(object.position);
            if !is_selected && !(is_close && self.visible.contains(position)) {
                continue;
            }
            let colour = if is_selected {
                SELECTED
            } else if let Some(colour) = layer_colour(run, SCENERY_LAYER, BUILDING) {
                colour
            } else {
                continue;
            };
            let axes = StructureAxes::of(object, |place| height_of_ground(run.editor, place));
            self.add_structure(structure, &axes, colour);
        }
        for handle in structure_handles(run) {
            if let Some(place) = self.frame.project(handle.position) {
                let is_chosen = matches!(
                    handle.handle,
                    StructureHandle::Width(point, _) | StructureHandle::Middle(point)
                        if run.view.tunnel_point == Some(point)
                );
                if matches!(
                    handle.handle,
                    StructureHandle::Corner(..)
                        | StructureHandle::Middle(_)
                        | StructureHandle::Turn(_)
                ) {
                    let radius = if is_chosen { 7.0 } else { 5.0 };
                    self.dots.push((place, radius, SELECTED));
                } else if is_chosen {
                    self.mesh.square(place, 14.0, SELECTED, INK);
                } else {
                    self.mesh.square(place, 10.0, SELECTED, INK);
                }
            }
        }
    }

    /// Over the rails, beside the arrows that change them.
    fn add_road_heights(&mut self, ui: &Ui) {
        for handle in height_handles(self.run, self.frame) {
            let height = handle.position.y - handle.axes.origin.y;
            let right = self.track_right(handle.position);
            let text = format!("{height:.2} m");
            self.add_label(ui, handle.position, right, text, LabelKind::Selected, 18.0);
        }
    }

    /// Where the pointer would place a structure, or the missing one chosen in the list.
    fn add_fitted(&mut self, ui: &Ui, fitted: &Fitted, is_new: bool) {
        let run = self.run;
        let axes = StructureAxes::new(fitted.position, fitted.altitude, fitted.heading_degrees);
        self.add_structure(&fitted.structure, &axes, SELECTED);
        let is_occupied = is_taken(&run.editor.content().scenery, fitted.position);
        let tracks = match fitted.track_count {
            0 => "away from the line".to_owned(),
            1 => "the track".to_owned(),
            count => format!("{count} tracks"),
        };
        let (text, kind) = if is_occupied {
            (
                "Something already stands there".to_owned(),
                LabelKind::Warning,
            )
        } else if !is_new {
            ("Not placed yet".to_owned(), LabelKind::Warning)
        } else if let Structure::Tunnel(tunnel) = &fitted.structure {
            (
                format!("{:.0} m, around {tracks}", tunnel.length()),
                LabelKind::Selected,
            )
        } else if let Some(width) = fitted.road_width {
            (
                format!("Road {width:.1} m wide, {tracks}"),
                LabelKind::Selected,
            )
        } else {
            (
                if fitted.track_count == 0 {
                    "No road near it, away from the line".to_owned()
                } else {
                    format!("Square to {tracks}, without a road")
                },
                LabelKind::Selected,
            )
        };
        let right = self.track_right(axes.origin);
        // Beside the outline.
        let reach = outlines(&fitted.structure)
            .iter()
            .flatten()
            .map(|point| point.x.hypot(point.z))
            .fold(0.0, f64::max)
            .min(12.0);
        let distance = LABEL_DISTANCE + (reach / self.frame.scale_at(axes.origin)) as f32;
        self.add_label(ui, axes.origin, right, text, kind, distance);
    }

    fn add_selection(&mut self, ui: &Ui) {
        let run = self.run;
        self.add_structures();
        self.add_road_heights(ui);
        let selection = run.editor.selection();
        self.add_block(ui);
        for element in selection {
            self.add_selected(element);
        }
        if let Some((segment, range)) = proposed_structure(run)
            && let Some(line) = run.overlay.line(segment)
        {
            self.add_frame(line, range);
        }
        if let Some(handle) = track_handle(run, self.frame)
            && let Some(place) = self.frame.project(handle.position)
        {
            self.dots.push((place, 8.0, SELECTED));
        }
        // The panel names the others.
        if let [element] = selection
            && run.view.shown_problem.is_none()
        {
            self.add_selected_label(ui, element);
        }
    }

    fn add_selected(&mut self, element: &ElementId) {
        let run = self.run;
        // Their own drawing shows it.
        if matches!(element, ElementId::Signal(_) | ElementId::Sign(_)) {
            return;
        }
        match run.overlay.shape(run.editor, element) {
            Some(ElementShape::Track {
                segment,
                start,
                end,
            }) => {
                let Some(line) = run.overlay.line(segment) else {
                    return;
                };
                if matches!(element, ElementId::Structure(_)) {
                    self.add_frame(line, (start, end));
                    return;
                }
                let places: Vec<DVec3> = line
                    .part(start, end)
                    .map(|sample| sample.position)
                    .collect();
                self.mesh
                    .outlined_path(self.frame, places, (4.5, 8.0), (SELECTED, INK));
                if !matches!(element, ElementId::Segment(_)) {
                    for distance in [start, end] {
                        let reach = 14.0 * self.frame.scale_at(line.at(distance).position);
                        self.add_mark(line, distance, (-reach, reach), 2.5, SELECTED);
                    }
                }
            }
            Some(ElementShape::Outline(places)) => {
                let outline = places.iter().copied();
                self.mesh
                    .outlined_path(self.frame, outline, (3.5, 6.0), (SELECTED, INK));
            }
            Some(ElementShape::Point(position)) => {
                if let Some(place) = self.frame.project(position) {
                    self.dots.push((place, 7.0, SELECTED));
                }
            }
            None => {}
        }
    }

    fn add_selected_label(&mut self, ui: &Ui, element: &ElementId) {
        let run = self.run;
        let text = label(run.editor, element);
        if let Some(mark) = run.overlay.mark(element) {
            let (position, side) = (mark.place.position, mark.towards_free_side());
            let kind = LabelKind::Selected;
            self.add_label(ui, position, side, text, kind, MARK_LABEL_DISTANCE);
            return;
        }
        let (position, right) = match run.overlay.shape(run.editor, element) {
            Some(ElementShape::Track {
                segment,
                start,
                end,
            }) => {
                let part = visible_part(run.overlay, self.frame, segment, (start, end));
                let Some((line, (first, last))) = run.overlay.line(segment).zip(part) else {
                    return;
                };
                let sample = line.at(f64::midpoint(first, last));
                (sample.position, sample.right)
            }
            Some(ElementShape::Point(position)) => (position, DVec2::X),
            Some(ElementShape::Outline(places)) => {
                let bounds = Bounds::around(places.iter().copied().map(plan));
                let height = places.first().map_or(0.0, |place| place.y);
                let middle = bounds.minimum.midpoint(bounds.maximum);
                (world(middle, height), DVec2::X)
            }
            None => return,
        };
        self.add_label(
            ui,
            position,
            right,
            text,
            LabelKind::Selected,
            LABEL_DISTANCE,
        );
    }

    fn add_problems(&mut self, ui: &Ui) {
        let run = self.run;
        for problem in run.editor.problems() {
            if !self.visible.contains(plan(problem.position)) {
                continue;
            }
            let shown = run.view.shown_problem.as_ref();
            let is_shown = shown.is_some_and(|shown| shown.position == problem.position);
            let kind = match problem.severity {
                _ if is_shown => LabelKind::Selected,
                Severity::Error => LabelKind::Error,
                Severity::Warning => LabelKind::Warning,
            };
            let text = short_text(problem);
            let (side, distance) = match run.overlay.mark(&problem.element) {
                Some(mark) => (mark.towards_free_side(), MARK_LABEL_DISTANCE),
                None => (self.track_right(problem.position), LABEL_DISTANCE),
            };
            self.add_label(ui, problem.position, side, text, kind, distance);
            if problem.severity == Severity::Error
                && let Some(place) = self.frame.project(problem.position)
            {
                self.dots.push((place, 5.0, DARK.danger));
            }
        }
    }

    /// The right of the nearest track.
    fn track_right(&self, position: DVec3) -> DVec2 {
        self.run
            .overlay
            .nearest_line(plan(position))
            .map_or(DVec2::X, |(line, distance, _)| line.at(distance).right)
    }

    fn add_stations(&mut self, ui: &Ui) {
        if self.frame.viewpoint.metres_per_point < LEAST_STATION_SCALE {
            return;
        }
        let run = self.run;
        let mut names: Vec<&str> = Vec::new();
        for platform in &run.editor.content().track.platforms {
            if names.contains(&platform.station.as_str()) {
                continue;
            }
            names.push(&platform.station);
            if let Some(line) = run.overlay.line(platform.segment) {
                let middle = f64::midpoint(platform.start_distance, platform.end_distance);
                let sample = line.at(middle);
                let name = platform.station.clone();
                let (position, left) = (sample.position, -sample.right);
                self.add_label(ui, position, left, name, LabelKind::Station, 30.0);
            }
        }
    }

    /// Along the line of the profile.
    fn add_kilometre_points(&mut self, ui: &Ui, profile: &ProfileState) {
        let run = self.run;
        let Some(line) = profile
            .line
            .as_ref()
            .filter(|line| line.has_kilometre_points)
        else {
            return;
        };
        let Some(ink) = layer_colour(run, KILOMETRE_LAYER, INK) else {
            return;
        };
        let step = KILOMETRE_STEPS
            .into_iter()
            .find(|step| step / self.frame.viewpoint.metres_per_point > LEAST_KILOMETRE_STEP)
            .unwrap_or(2000.0);
        let first = (line.place(0.0) / step).ceil() as i64;
        let last = (line.place(line.length) / step).floor() as i64;
        for index in first..=last {
            let place = index as f64 * step;
            let Some((id, distance)) = line
                .marks
                .get(&((place / MARK_STEP) as i64))
                .and_then(|along| line.track_place(*along))
            else {
                continue;
            };
            let Some(segment_line) = run.overlay.line(id) else {
                continue;
            };
            let sample = segment_line.at(distance);
            if !self.visible.contains(plan(sample.position)) {
                continue;
            }
            let reach = MARK_OFFSET + MARK_LENGTH * self.frame.scale_at(sample.position);
            // On the left of the line, whatever the direction of its segments.
            let ahead =
                segment_line.at(distance + 1.0).place - segment_line.at(distance - 1.0).place;
            let side = if ahead < 0.0 { 1.0 } else { -1.0 };
            let marks = (side * MARK_OFFSET, side * reach);
            self.add_mark(segment_line, distance, marks, 1.5, ink);
            let text = format!("{:.1}", place / 1000.0);
            self.add_label(
                ui,
                sample.beside(side * reach),
                sample.right * side,
                text,
                LabelKind::Kilometre,
                2.0,
            );
        }
    }

    /// What the tool is about to do.
    fn add_preview(&mut self, ui: &Ui, map: &MapState, pointer: Option<Pos2>) {
        let run = self.run;
        if let Some(MapDrag::Stretch {
            segment,
            start,
            end,
        }) = map.drag
            && let Some(line) = run.overlay.line(segment)
        {
            let places: Vec<DVec3> = line
                .part(start.min(end), start.max(end))
                .map(|sample| sample.position)
                .collect();
            self.mesh
                .outlined_path(self.frame, places, (4.5, 8.0), (SELECTED, INK));
        }
        terrain_map::paint_preview(
            run,
            self.frame,
            map,
            pointer,
            &mut self.mesh,
            &mut self.dots,
        );
        if !map.drawing.is_empty() && !terrain_map::is_drawing_tool(run.view.tool) {
            let height = self.frame.viewpoint.centre.y;
            let pointed = pointer.and_then(|pointer| self.frame.ground(pointer));
            let mut places: Vec<DVec3> = map
                .drawing
                .iter()
                .chain(&pointed)
                .map(|&place| world(place, height))
                .collect();
            if run.view.tool != Tool::Draw {
                places.push(places[0]);
            }
            self.mesh
                .outlined_path(self.frame, places, (2.0, 4.0), (SELECTED, INK));
            for &place in &map.drawing {
                if let Some(place) = self.frame.project(world(place, height)) {
                    self.dots.push((place, 4.0, SELECTED));
                }
            }
        }
        let works_on_track = matches!(run.view.tool, Tool::Parallel | Tool::Switch | Tool::Cut);
        if let Some(pointer) = pointer.filter(|_| works_on_track)
            && let Some(place) = run.overlay.track_at(self.frame, pointer, TRACK_RADIUS)
        {
            self.add_track_preview(map, &place);
        }
        if let Some(pointer) = pointer.filter(|_| run.view.tool == Tool::Yard)
            && let Some(place) = run.overlay.track_at(self.frame, pointer, TRACK_RADIUS)
        {
            self.add_yard_preview(ui, map, &place);
        }
        if matches!(run.view.tool, Tool::Signal | Tool::Sign) {
            self.add_mark_preview(ui, map, pointer);
        }
        if run.view.tool == Tool::Structure && map.is_drawing_tunnel() {
            for joint in joints(&run.editor.content().scenery, None) {
                if let Some(place) = self.frame.project(joint.place) {
                    self.dots.push((place, 6.0, SELECTED));
                }
            }
            if let Some(MapDrag::Tunnel { start, end }) = map.drag
                && let Some(fitted) = map.tunnel_target(run, start, end)
            {
                self.add_fitted(ui, &fitted, true);
            }
        } else if run.view.tool == Tool::Structure
            && let Some(pointer) = pointer
            && let Some(fitted) = map.structure_target(run, self.frame, pointer)
        {
            self.add_fitted(ui, &fitted, true);
        }
    }

    /// In the middle of the view while the pointer is on the options.
    fn add_mark_preview(&mut self, ui: &Ui, map: &MapState, pointer: Option<Pos2>) {
        let run = self.run;
        let pointed = pointer.unwrap_or(self.frame.view.center());
        let Some(target) = map.mark_target(run, self.frame, pointed) else {
            return;
        };
        let Some(line) = run.overlay.line(target.place.segment) else {
            return;
        };
        let options = &map.options;
        // Its identifier does not exist yet, and nothing reads it.
        let (element, look) = if run.view.tool == Tool::Signal {
            let (kind, _) = SIGNAL_KINDS[options.signal_kind];
            (ElementId::Signal(SignalId(0)), MarkLook::Signal(kind))
        } else {
            let kind = sign_kind(options.sign_kind, options.sign_speed, String::new());
            (ElementId::Sign(SignId(0)), MarkLook::Sign(kind))
        };
        let mount = if pointer.is_some() {
            target.mount
        } else {
            MOUNTS[options.mount].0
        };
        let free_side = match (mount, target.direction) {
            (SignalMount::Above, _) => target.place.side,
            (SignalMount::Left, TravelDirection::Forward)
            | (SignalMount::Right, TravelDirection::Backward) => Side::Left,
            _ => Side::Right,
        };
        let distance = target.place.distance;
        let mark = TrackMark {
            element,
            look,
            name: String::new(),
            place: line.at(distance),
            direction: target.direction,
            mount,
            free_side,
        };
        if let Some(place) = MarkPlace::new(self.frame, &mark) {
            self.marks.push((place, true, PREVIEW_OPACITY));
        }
        let text = format!("{} {}", line.place_name(), line.place_text(distance));
        let (position, side) = (mark.place.position, mark.towards_free_side());
        let kind = LabelKind::Selected;
        self.add_label(ui, position, side, text, kind, MARK_LABEL_DISTANCE);
    }

    fn add_yard_preview(&mut self, ui: &Ui, map: &MapState, place: &TrackPlace) {
        let run = self.run;
        let plan = map.yard_plan(place);
        let shape = YardShape::new(plan.track_count, plan.length, plan.is_open_at_both_ends);
        let (Ok(shape), Some(line)) = (shape, run.overlay.line(place.segment)) else {
            return;
        };
        let sample = line.at(place.distance);
        let direction = if plan.is_forward { 1.0 } else { -1.0 };
        let side = if place.side == Side::Right { 1.0 } else { -1.0 };
        let forward = DVec2::new(-sample.right.y, sample.right.x) * direction;
        let right = sample.right * side;
        for line in shape.lines() {
            let places = line.into_iter().map(|[along, beside]| {
                let offset = forward * along + right * beside;
                sample.position + DVec3::new(offset.x, 0.0, -offset.y)
            });
            self.mesh
                .outlined_path(self.frame, places, (2.0, 4.0), (SELECTED, INK));
        }
        if let Some(place) = self.frame.project(place.position) {
            self.dots.push((place, 5.0, SELECTED));
        }
        let (text, kind) = match plan.check(&run.editor.content().track) {
            Ok(()) => {
                let lengths = shape.stretches().map(|(start, end)| end - start);
                let longest = lengths.fold(0.0, f64::max);
                let tracks = count_text(plan.track_count, "track");
                let text = format!("{tracks}, {:.0} to {longest:.0} m", plan.length);
                (text, LabelKind::Selected)
            }
            Err(error) => (sentence(&error.to_string()), LabelKind::Warning),
        };
        self.add_label(ui, sample.position, -right, text, kind, LABEL_DISTANCE);
    }

    fn add_track_preview(&mut self, map: &MapState, place: &TrackPlace) {
        let Some(line) = self.run.overlay.line(place.segment) else {
            return;
        };
        match self.run.view.tool {
            Tool::Parallel => {
                let offset = signed(map.options.spacing, place.side);
                let places = line.samples.iter().map(|sample| sample.beside(offset));
                self.mesh
                    .dashed_path(self.frame, places, 2.0, SELECTED, SOURCE_DASHES);
            }
            Tool::Switch => {
                let radius = TURNOUTS[map.options.turnout].radius;
                let direction = if map.options.is_switch_forward {
                    1.0
                } else {
                    -1.0
                };
                let side = if place.side == Side::Right { 1.0 } else { -1.0 };
                let branch: Vec<DVec3> = (0..=10)
                    .map(|step| {
                        let travelled = f64::from(step) * 6.0;
                        let offset = travelled.powi(2) / (2.0 * radius);
                        line.at(place.distance + direction * travelled)
                            .beside(side * offset)
                    })
                    .collect();
                self.mesh
                    .outlined_path(self.frame, branch, (3.0, 6.0), (SELECTED, INK));
            }
            Tool::Cut => {
                let reach = 14.0 * self.frame.scale_at(place.position);
                self.add_mark(line, place.distance, (-reach, reach), 3.0, SELECTED);
            }
            _ => return,
        }
        if let Some(place) = self.frame.project(place.position) {
            self.dots.push((place, 5.0, SELECTED));
        }
    }

    /// The cursor shared with the profile.
    fn add_pointed_place(&mut self, profile: &ProfileState) {
        let place = profile
            .pointed
            .zip(profile.line.as_ref())
            .and_then(|(along, line)| line.track_place(along));
        if let Some((segment, distance)) = place
            && let Some(line) = self.run.overlay.line(segment)
        {
            let reach = 12.0 * self.frame.scale_at(line.at(distance).position) + MARK_OFFSET;
            self.add_mark(line, distance, (-reach, reach), 2.0, Color32::WHITE);
        }
    }
}

/// The bridge or the tunnel that would solve the problem being shown.
fn proposed_structure(run: &EditorRun<'_>) -> Option<(SegmentId, (f64, f64))> {
    let fix = run.view.shown_problem.as_ref()?.fix.as_ref()?;
    match fix.command {
        EditCommand::SetStructure {
            segment,
            start_distance,
            end_distance,
            ..
        } => Some((segment, (start_distance, end_distance))),
        _ => None,
    }
}

/// A few words for the map, where the list has a sentence.
fn short_text(problem: &Problem) -> String {
    if matches!(problem.element, ElementId::Siding(_)) {
        let names = [
            ("overlap", "Overlap"),
            ("too long", "Train too long"),
            ("same place", "Same place"),
            ("cannot be read", "Train missing"),
            ("none kept clear", "No track kept clear"),
            ("No track leads", "Not connected"),
            ("no track is long enough", "Cannot be reached"),
        ];
        let found = names.iter().find(|(part, _)| problem.text.contains(part));
        return found.map_or("No depot", |(_, name)| name).to_owned();
    }
    if let Some((speed, _)) = problem.text.split_once(" km/h announced") {
        return format!("{speed} starts nowhere");
    }
    short_name(problem).to_owned()
}

fn short_name(problem: &Problem) -> &'static str {
    if let Some(fix) = &problem.fix {
        match fix.command {
            EditCommand::SetStructure {
                kind: Some(StructureKind::Tunnel),
                ..
            } => return "Tunnel missing?",
            EditCommand::SetStructure { .. } => return "Bridge missing?",
            EditCommand::MoveTrackPoint { .. } => return "Off its source",
            EditCommand::SetSpeedLimit { .. } => return "Too fast",
            EditCommand::ChangeBuilding { .. } => return "On the track",
            EditCommand::ChangeStructure { .. } => return "Too low for the wires",
            _ => {}
        }
    }
    if problem.text.ends_with("where this model is") {
        return "Building twice";
    }
    if problem.text.ends_with("at the same place") {
        return "Same place";
    }
    [
        ("Gap", "Gap"),
        ("No signal protects", "No signal"),
        ("No official gradient", "No gradient"),
        ("Rail", "Wrong height?"),
        ("Curve", "Too tight"),
        ("Segment", "Off its source"),
        ("Two connected", "Bent joint"),
        ("Building", "On the track"),
        ("Object", "On the track"),
    ]
    .into_iter()
    .find(|(start, _)| problem.text.starts_with(start))
    .map_or("Problem", |(_, short)| short)
}

fn paint_labels(ui: &Ui, painter: &Painter, labels: Vec<Label>, kept_free: &[Rect], view: Rect) {
    // The scale and the credits keep their place.
    let area = view.with_max_y(view.bottom() - 26.0);
    for label in place_labels(labels, kept_free, area) {
        painter.rect_filled(label.rect(), CornerRadius::ZERO, DARK.window);
        let colour = match label.kind {
            LabelKind::Selected => SELECTED,
            LabelKind::Error => DARK.danger,
            LabelKind::Warning => DARK.warning,
            LabelKind::Station | LabelKind::Signal | LabelKind::Source | LabelKind::Kilometre => {
                DARK.text
            }
        };
        show_text(ui, label.centre, Align2::CENTER_CENTER, &label.text, colour);
    }
}

fn paint_scale(ui: &Ui, frame: &ViewFrame) {
    if frame.viewpoint.is_tilted {
        return;
    }
    let scale = frame.viewpoint.metres_per_point;
    let length = SCALE_LENGTHS
        .into_iter()
        .find(|length| length / scale > LEAST_SCALE_WIDTH)
        .unwrap_or(20_000.0);
    let text = if length >= 1000.0 {
        format!("{} km", length / 1000.0)
    } else {
        format!("{length} m")
    };
    let width = (length / scale) as f32;
    let size = vec2(width.max(text_width(ui, &text)) + 10.0, 28.0);
    let bottom_left = frame.view.left_bottom() + vec2(10.0, -28.0);
    let rect = Rect::from_min_size(bottom_left - vec2(0.0, size.y), size);
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, DARK.window);
    let position = pos2(rect.center().x, rect.top() + 9.0);
    show_text(ui, position, Align2::CENTER_CENTER, &text, DARK.text);
    let bar = Rect::from_min_size(
        pos2(rect.center().x - width / 2.0, rect.bottom() - 10.0),
        vec2(width, 5.0),
    );
    let stroke = Stroke::new(1.5, DARK.text);
    painter.hline(bar.x_range(), bar.bottom(), stroke);
    for x in [bar.left(), bar.right()] {
        painter.vline(x, bar.y_range(), stroke);
    }
}

fn paint_attribution(ui: &Ui, run: &EditorRun<'_>, view: Rect) {
    let text = attribution_text(run);
    if text.is_empty() {
        return;
    }
    let size = Vec2::new((text_width(ui, &text) + 16.0).min(view.width()), 22.0);
    let rect = Rect::from_min_size(view.max - size, size);
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, DARK.window);
    let position = rect.left_center() + vec2(8.0, 0.0);
    ui.painter_at(rect)
        .text(position, Align2::LEFT_CENTER, text, text_font(), DARK.text);
}
