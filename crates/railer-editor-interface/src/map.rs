//! The mouse over the view of the route: moving it, selecting, and the tools that work on it.

use std::sync::Arc;

use egui::{CursorIcon, PointerButton, Pos2, Response, Ui, Vec2};
use glam::{DVec2, DVec3};
use railer_import::laying::edit::TURNOUTS;
use railer_scenery::structures::fitting::{Fitted, FittedKind};
use railer_sim::format::scenery::{ObjectHeight, SceneryId};
use railer_sim::format::structure::Structure;
use railer_sim::format::track::{Platform, SegmentId, Side, SignalMount, TravelDirection};

use super::EditorRun;
use super::line_mesh::visible_share;
use super::marks::MarkPlace;
use super::missing_structures::place_commands;
use super::profile::ProfileLine;
use super::scenery_properties::owned_plants;
use super::structure_properties::{TUNNEL_SHAPES, style_at};
use super::terrain_map::{self, TerrainDrag};
use super::tool_row::{
    MASTS, MOUNTS, PLANT_MIXES, REDUCED_SPEEDS, SIDES, SIGNAL_KINDS, STRUCTURE_KINDS, ToolOptions,
    sign_kind,
};
use railer_editor::commands::EditCommand;
use railer_editor::elements::{ElementId, Hit, SIGNS_LAYER};
use railer_editor::overlay::{
    ElementShape, Outline, Overlay, TrackPlace, height_of_ground, height_of_shown_ground,
};
use railer_editor::structures::{
    StructureAxes, StructureHandle, handles, heading_towards, joints, outlines, road_parts,
    turns_over_tracks, with_end_at, with_handle_at, with_heading, with_road_raised,
};
use railer_editor::survey::{is_inside, plan, world};
use railer_editor::view::{Mode, Tool, ViewFrame};
use railer_editor::yards::{SidingUse, YardPlan};

const ZOOM_PER_STEP: f64 = 1.18;
const POINTS_PER_STEP: f32 = 50.0;
/// Around the pointer, in points.
const PICK_RADIUS: f64 = 8.0;
const GRAB_RADIUS: f32 = 12.0;
/// Between the pointer and a track that a tool works on.
pub const TRACK_RADIUS: f32 = 16.0;
/// The same for signals and signs, whose heads are beside the track.
const MARK_RADIUS: f32 = 32.0;
/// Of a cursor shared with the profile.
const POINTED_RADIUS: f64 = 60.0;
/// The ends of an element stay out of its handle, in metres.
const HANDLE_MARGIN: f64 = 1.0;
/// Of the track that leaves by a new switch, in metres.
const BRANCH_LENGTH: f64 = 100.0;
const SHORTEST_STRETCH: f64 = 1.0;
const USUAL_PLATFORM_HEIGHT: f64 = 0.55;
/// Two clicks on the same track of a source, with the rounding of the first one, in metres.
const SAME_TRACK_DISTANCE: f64 = 0.5;
const TURN_STEP_DEGREES: f64 = 15.0;

pub enum MapDrag {
    Pan,
    Orbit,
    /// The track passes where the pointer is.
    TrackPoint {
        gesture: u64,
        segment: SegmentId,
        distance: f64,
        height: f64,
    },
    Object {
        gesture: u64,
        object: SceneryId,
        /// From the pointer to the object.
        offset: DVec2,
        height: f64,
    },
    Structure {
        gesture: u64,
        object: SceneryId,
        handle: StructureHandle,
        /// As it was when the drag began.
        structure: Arc<Structure>,
        axes: StructureAxes,
        /// Of the handle, in the world.
        position: DVec3,
        /// Where it was taken on the screen.
        origin: Pos2,
    },
    /// A tunnel being drawn, as east and north.
    Tunnel {
        start: DVec2,
        end: DVec2,
    },
    /// Of a platform or of the catenary.
    Stretch {
        segment: SegmentId,
        start: f64,
        end: f64,
    },
    /// Of terrain layers, or of a handle of one.
    Terrain(TerrainDrag),
    /// A terrain rectangle or ellipse being drawn, from where it started.
    Area {
        start: DVec2,
        end: DVec2,
    },
}

/// Where the track can be taken to move it.
pub struct TrackHandle {
    pub segment: SegmentId,
    pub distance: f64,
    pub position: DVec3,
}

/// Where a signal or a sign is about to be placed.
pub struct MarkTarget {
    pub place: TrackPlace,
    pub direction: TravelDirection,
    pub mount: SignalMount,
}

pub struct MapState {
    pub options: ToolOptions,
    /// What was clicked since the start of a track or of an outline. East and north.
    pub drawing: Vec<DVec2>,
    pub drag: Option<MapDrag>,
    /// The one chosen in the list of the missing structures.
    pub missing_structure: Option<Fitted>,
    /// Command on a Mac.
    pub is_ctrl_held: bool,
}

/// In the 3D view, the deck of a generated bridge or else the ground, under the pointer.
fn pointed_surface(run: &EditorRun<'_>, frame: &ViewFrame, pointer: Pos2) -> Option<DVec3> {
    if !frame.viewpoint.is_tilted {
        return None;
    }
    let editor = run.editor;
    let objects = &editor.content().scenery.objects;
    let decks = objects.iter().filter_map(|object| {
        let structure = object.structure.as_deref()?;
        if !matches!(structure, Structure::Bridge(_)) {
            return None;
        }
        let axes = StructureAxes::of(object, |place| height_of_shown_ground(editor, place));
        let outline = outlines(structure).into_iter().next()?;
        let corners: Vec<DVec3> = outline.iter().map(|corner| axes.world(*corner)).collect();
        let height = corners.iter().map(|corner| corner.y).sum::<f64>() / corners.len() as f64;
        let place = frame.at_height(pointer, height)?;
        let corners: Vec<[f64; 2]> = corners.iter().map(|corner| [corner.x, -corner.z]).collect();
        is_inside(&corners, place).then(|| world(place, height))
    });
    let ground = terrain_map::pointed_ground(editor, frame, pointer)
        .map(|place| world(place, height_of_shown_ground(editor, place)));
    let distance = |place: &DVec3| place.distance_squared(frame.camera.position);
    decks
        .chain(ground)
        .min_by(|first, second| distance(first).total_cmp(&distance(second)))
}

impl MapState {
    pub fn new() -> Self {
        Self {
            options: ToolOptions::new(),
            drawing: Vec::new(),
            drag: None,
            missing_structure: None,
            is_ctrl_held: false,
        }
    }

    /// Where the drag of a terrain rectangle or ellipse started, and where it is.
    pub fn drawn_area(&self) -> Option<(DVec2, DVec2)> {
        match self.drag {
            Some(MapDrag::Area { start, end }) => Some((start, end)),
            _ => None,
        }
    }

    /// Returns where the pointer is along the line of the profile.
    pub fn handle_pointer(
        &mut self,
        ui: &Ui,
        response: &Response,
        run: &mut EditorRun<'_>,
        frame: &ViewFrame,
        line: Option<&ProfileLine>,
        next_gesture: &mut u64,
    ) -> Option<f64> {
        self.is_ctrl_held = ui.input(|input| input.modifiers.command);
        if let Some(pointer) = response.hover_pos() {
            let steps = ui.input(|input| input.smooth_scroll_delta().y) / POINTS_PER_STEP;
            if steps != 0.0 {
                let factor = ZOOM_PER_STEP.powf(-f64::from(steps));
                match pointed_surface(run, frame, pointer) {
                    Some(place) => run.view.viewpoint.zoom_towards(frame, factor, place),
                    None => run.view.viewpoint.zoom(frame, factor, pointer),
                }
            }
            if run.view.tool != Tool::Select {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            } else if handle_at(run, frame, pointer).is_some()
                || structure_handle_at(run, frame, pointer).is_some()
                || terrain_map::is_over(run, frame, pointer)
            {
                ui.ctx().set_cursor_icon(CursorIcon::Move);
            }
            // The options say what a click places.
            if matches!(run.view.tool, Tool::Signal | Tool::Sign)
                && let Some(target) = self.mark_target(run, frame, pointer)
                && let Some(index) = MOUNTS.iter().position(|(mount, _)| *mount == target.mount)
            {
                self.options.mount = index;
            }
        }

        if response.drag_started()
            && let Some(origin) = ui.input(|input| input.pointer.press_origin())
        {
            self.drag = Some(if response.drag_started_by(PointerButton::Primary) {
                self.begin_drag(run, frame, origin, next_gesture)
            } else if response.drag_started_by(PointerButton::Secondary)
                && run.view.viewpoint.is_tilted
            {
                MapDrag::Orbit
            } else {
                MapDrag::Pan
            });
        }
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            self.continue_drag(response, run, frame, pointer);
        }
        if response.drag_stopped() {
            match self.drag.take() {
                Some(MapDrag::Stretch {
                    segment,
                    start,
                    end,
                }) => self.finish_stretch(run, segment, (start.min(end), start.max(end))),
                Some(MapDrag::Tunnel { start, end }) => {
                    if let Some(fitted) = self.tunnel_target(run, start, end) {
                        run.apply_all(place_commands(&[&fitted]));
                    }
                }
                Some(MapDrag::Area { start, end }) => {
                    terrain_map::finish_area(run, &self.options, start, end);
                }
                _ => {}
            }
        }
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let is_added = ui.input(|input| input.modifiers.shift);
            let is_taken =
                !is_added && terrain_map::click(run, frame, pointer, response.double_clicked());
            if !is_taken {
                self.click(run, frame, pointer, is_added);
            }
        }

        let ground = frame.ground(response.hover_pos()?)?;
        let line = line?;
        let radius = POINTED_RADIUS * frame.viewpoint.metres_per_point;
        let nearest = line.segments().filter_map(|id| {
            let segment_line = run.overlay.line(id)?;
            if segment_line.bounds.distance_to(ground) > radius {
                return None;
            }
            let (distance, offset) = segment_line.nearest(ground);
            Some((id, distance, offset.abs()))
        });
        let (id, distance, _) = nearest
            .filter(|(.., offset)| *offset < radius)
            .min_by(|first, second| first.2.total_cmp(&second.2))?;
        line.along(id, distance)
    }

    fn begin_drag(
        &self,
        run: &mut EditorRun<'_>,
        frame: &ViewFrame,
        origin: Pos2,
        next_gesture: &mut u64,
    ) -> MapDrag {
        match run.view.tool {
            Tool::Select => {
                if let Some(handle) = handle_at(run, frame, origin) {
                    *next_gesture += 1;
                    return MapDrag::TrackPoint {
                        gesture: *next_gesture,
                        segment: handle.segment,
                        distance: handle.distance,
                        height: handle.position.y,
                    };
                }
                if let Some(taken) = structure_handle_at(run, frame, origin) {
                    *next_gesture += 1;
                    if let StructureHandle::Width(point, _) | StructureHandle::Middle(point) =
                        taken.handle
                        && matches!(*taken.structure, Structure::Tunnel(_))
                    {
                        run.view.tunnel_point = Some(point);
                    }
                    return MapDrag::Structure {
                        gesture: *next_gesture,
                        object: taken.object,
                        handle: taken.handle,
                        structure: taken.structure,
                        axes: taken.axes,
                        position: taken.position,
                        origin,
                    };
                }
                if let Some((object, position)) = selected_object_at(run, frame, origin)
                    && let Some(pointed) = frame.at_height(origin, position.y)
                {
                    *next_gesture += 1;
                    return MapDrag::Object {
                        gesture: *next_gesture,
                        object,
                        offset: plan(position) - pointed,
                        height: position.y,
                    };
                }
                terrain_map::begin_drag(run, frame, origin, next_gesture)
                    .map_or(MapDrag::Pan, MapDrag::Terrain)
            }
            Tool::Structure if self.is_drawing_tunnel() => frame
                .ground(origin)
                .map_or(MapDrag::Pan, |start| MapDrag::Tunnel { start, end: start }),
            Tool::TerrainRectangle | Tool::TerrainEllipse => {
                terrain_map::pointed_ground(run.editor, frame, origin)
                    .map_or(MapDrag::Pan, |start| MapDrag::Area { start, end: start })
            }
            Tool::Platform | Tool::Catenary | Tool::Siding => run
                .overlay
                .track_at(frame, origin, TRACK_RADIUS)
                .map_or(MapDrag::Pan, |place| MapDrag::Stretch {
                    segment: place.segment,
                    start: place.distance,
                    end: place.distance,
                }),
            _ => MapDrag::Pan,
        }
    }

    fn continue_drag(
        &mut self,
        response: &Response,
        run: &mut EditorRun<'_>,
        frame: &ViewFrame,
        pointer: Pos2,
    ) {
        let movement = response.drag_delta();
        if movement == Vec2::ZERO {
            return;
        }
        match &mut self.drag {
            Some(MapDrag::Pan) => {
                run.view.viewpoint.pan(frame, pointer - movement, pointer);
            }
            Some(MapDrag::Orbit) => run.view.viewpoint.orbit(movement),
            Some(MapDrag::TrackPoint {
                gesture,
                segment,
                distance,
                height,
            }) => {
                if let Some(position) = frame.at_height(pointer, *height) {
                    let command = EditCommand::MoveTrackPoint {
                        segment: *segment,
                        distance: *distance,
                        position: position.to_array(),
                    };
                    run.drag(*gesture, command);
                }
            }
            Some(MapDrag::Object {
                gesture,
                object,
                offset,
                height,
            }) => {
                if let Some(pointed) = frame.at_height(pointer, *height) {
                    let command = EditCommand::ChangeObject {
                        object: *object,
                        model: None,
                        position: Some((pointed + *offset).to_array()),
                        height: None,
                        heading_degrees: None,
                        is_always_shown: None,
                    };
                    run.drag(*gesture, command);
                }
            }
            Some(MapDrag::Structure {
                gesture,
                object,
                handle,
                structure,
                axes,
                position,
                origin,
            }) => {
                let height = position.y;
                if let StructureHandle::Height(part) = *handle {
                    // Whole centimetres or decimetres over the rails.
                    let steps = terrain_map::lift_steps(frame, *position);
                    let up = terrain_map::lifted_by(frame, *position, *origin, pointer);
                    let old = height - axes.origin.y;
                    let up = ((old + up) * steps).round() / steps - old;
                    let command = EditCommand::ChangeStructure {
                        object: *object,
                        structure: Box::new(with_road_raised(structure, part, up)),
                        position: None,
                        altitude: None,
                        heading_degrees: None,
                    };
                    run.drag(*gesture, command);
                    return;
                }
                if let StructureHandle::Turn(end) = *handle {
                    let command = frame.at_height(pointer, height).and_then(|pointed| {
                        let found = run.editor.found_structures();
                        let fitter = found.as_ref().map(|found| &found.fitter);
                        let heading = heading_towards(axes, structure, end, pointed)?;
                        with_heading(fitter, *object, (&*axes, structure), heading)
                    });
                    if let Some(command) = command {
                        run.drag(*gesture, command);
                    }
                    return;
                }
                if let (Some(pointed), StructureHandle::End(end), true) = (
                    frame.at_height(pointer, height),
                    *handle,
                    matches!(
                        **structure,
                        Structure::Tunnel(_) | Structure::TunnelPortal(_)
                    ),
                ) {
                    let scenery = &run.editor.content().scenery;
                    let shown = scenery.objects.iter().find(|known| known.id == *object);
                    let command = run.editor.found_structures().and_then(|found| {
                        let taken = (&*axes, &**structure);
                        with_end_at(&found.fitter, scenery, shown?, taken, end, pointed)
                    });
                    if let Some(command) = command {
                        run.drag(*gesture, command);
                    }
                } else if let Some(pointed) = frame.at_height(pointer, height) {
                    let changed = with_handle_at(structure, *handle, axes.local(pointed));
                    let command = EditCommand::ChangeStructure {
                        object: *object,
                        structure: Box::new(changed),
                        position: None,
                        altitude: None,
                        heading_degrees: None,
                    };
                    run.drag(*gesture, command);
                }
            }
            Some(MapDrag::Tunnel { end, .. }) => {
                if let Some(ground) = frame.ground(pointer) {
                    *end = ground;
                }
            }
            Some(MapDrag::Stretch { segment, end, .. }) => {
                if let Some(line) = run.overlay.line(*segment)
                    && let Some(position) = frame.at_height(pointer, line.at(*end).position.y)
                {
                    *end = line.nearest(position).0;
                }
            }
            Some(MapDrag::Terrain(drag)) => {
                terrain_map::continue_drag(drag, run, frame, pointer);
            }
            Some(MapDrag::Area { end, .. }) => {
                if let Some(pointed) = terrain_map::pointed_ground(run.editor, frame, pointer) {
                    *end = pointed;
                }
            }
            None => {}
        }
    }

    fn finish_stretch(
        &self,
        run: &mut EditorRun<'_>,
        segment: SegmentId,
        (start_distance, end_distance): (f64, f64),
    ) {
        if end_distance - start_distance < SHORTEST_STRETCH {
            return;
        }
        if run.view.tool == Tool::Catenary {
            return run.apply(EditCommand::AddCatenary {
                segment,
                start_distance,
                end_distance,
                masts: MASTS[self.options.masts].0,
            });
        }
        if run.view.tool == Tool::Siding {
            return run.apply(EditCommand::AddSiding {
                segment,
                start_distance,
                end_distance,
                usage: SidingUse::ALL[self.options.siding_use],
                site: None,
            });
        }
        // The next track of the nearest station: only the author knows the real names.
        let middle = f64::midpoint(start_distance, end_distance);
        let position = run
            .overlay
            .line(segment)
            .map(|line| line.at(middle).position);
        let platforms = &run.editor.content().track.platforms;
        let neighbour = position.and_then(|position| {
            let distance = |platform: &&Platform| {
                run.overlay
                    .line(platform.segment)
                    .map_or(f64::INFINITY, |line| {
                        line.at(platform.start_distance)
                            .position
                            .distance_squared(position)
                    })
            };
            platforms
                .iter()
                .min_by(|first, second| distance(first).total_cmp(&distance(second)))
        });
        let station = neighbour.map_or("Station", |platform| platform.station.as_str());
        let track_count = platforms
            .iter()
            .filter(|platform| platform.station == station)
            .count();
        run.apply(EditCommand::AddPlatform {
            segment,
            start_distance,
            end_distance,
            side: SIDES[self.options.platform_side].0,
            station: station.to_owned(),
            track: (track_count + 1).to_string(),
            height: neighbour.map_or(USUAL_PLATFORM_HEIGHT, |platform| platform.height),
        });
    }

    fn click(&mut self, run: &mut EditorRun<'_>, frame: &ViewFrame, pointer: Pos2, is_added: bool) {
        let track_place = || run.overlay.track_at(frame, pointer, TRACK_RADIUS);
        match run.view.tool {
            Tool::Select | Tool::GradientPoint | Tool::Bridge | Tool::Tunnel => {
                let mut hits = marks_at(run, frame, pointer);
                let mut others = run.editor.pick(frame.pointer(pointer, PICK_RADIUS));
                // Terrain layers are only taken in their function, where they go first.
                let layers = &run.editor.content().scenery.terrain_layers;
                let is_layer = |hit: &Hit| {
                    matches!(hit.element, ElementId::Scenery(id)
                        if layers.iter().any(|layer| layer.id == id))
                };
                if run.view.mode == Mode::Terrain {
                    others.sort_by_key(|hit| !is_layer(hit));
                } else {
                    others.retain(|hit| !is_layer(hit));
                }
                // So are the tracks of the yards.
                let is_siding = |hit: &Hit| matches!(hit.element, ElementId::Siding(_));
                if run.view.mode == Mode::Yards {
                    others.sort_by_key(|hit| !is_siding(hit));
                } else {
                    others.retain(|hit| !is_siding(hit));
                }
                // Signals and signs are taken where they are drawn.
                hits.extend(others.into_iter().filter(|hit| {
                    !matches!(hit.element, ElementId::Signal(_) | ElementId::Sign(_))
                }));
                let chosen = choose(run, hits, is_added);
                run.select_with(chosen, is_added);
            }
            Tool::Draw | Tool::Building | Tool::Vegetation => {
                if let Some(ground) = frame.ground(pointer) {
                    self.add_point(run, frame, ground);
                }
            }
            Tool::Parallel => {
                if let Some(place) = track_place() {
                    let spacing = signed(self.options.spacing, place.side);
                    run.apply(EditCommand::AddParallelTrack {
                        segment: place.segment,
                        spacing,
                    });
                }
            }
            Tool::Switch => {
                if let Some(place) = track_place() {
                    let command = self.switch_at(&place);
                    run.apply(command);
                }
            }
            Tool::Cut => {
                if let Some(place) = track_place() {
                    run.apply(EditCommand::CutSegment {
                        segment: place.segment,
                        distance: place.distance,
                    });
                }
            }
            Tool::Signal => {
                if let Some(target) = self.mark_target(run, frame, pointer) {
                    run.apply(EditCommand::AddSignal {
                        name: String::new(),
                        kind: SIGNAL_KINDS[self.options.signal_kind].0,
                        segment: target.place.segment,
                        distance: target.place.distance,
                        direction: target.direction,
                        mount: target.mount,
                        shows_reduced_speed: REDUCED_SPEEDS[self.options.reduced_speed].0,
                    });
                }
            }
            Tool::Sign => {
                if let Some(target) = self.mark_target(run, frame, pointer) {
                    let ToolOptions {
                        sign_kind: index,
                        sign_speed,
                        ..
                    } = self.options;
                    run.apply(EditCommand::AddSign {
                        kind: sign_kind(index, sign_speed, String::new()),
                        segment: target.place.segment,
                        distance: target.place.distance,
                        direction: target.direction,
                        mount: target.mount,
                    });
                }
            }
            Tool::Object => {
                let model = self.options.models.get(self.options.model).cloned();
                if let Some((model, ground)) = model.zip(frame.ground(pointer)) {
                    run.apply(EditCommand::AddObject {
                        model,
                        position: ground.to_array(),
                        height: ObjectHeight::AboveGround { metres: 0.0 },
                        heading_degrees: self.options.object_heading,
                    });
                }
            }
            Tool::Structure => {
                if let Some(fitted) = self.structure_target(run, frame, pointer) {
                    run.apply_all(place_commands(&[&fitted]));
                }
            }
            Tool::TerrainPolygon | Tool::TerrainPath => {
                if let Some(ground) = terrain_map::pointed_ground(run.editor, frame, pointer) {
                    terrain_map::add_point(&mut self.drawing, ground);
                }
            }
            Tool::Yard => {
                if let Some(place) = track_place() {
                    let command = self.yard_at(&place);
                    run.apply(command);
                }
            }
            Tool::Platform
            | Tool::Catenary
            | Tool::Siding
            | Tool::TerrainRectangle
            | Tool::TerrainEllipse => {}
        }
    }

    /// The structure tool is about to draw a tunnel, and not to place something with a click.
    pub fn is_drawing_tunnel(&self) -> bool {
        STRUCTURE_KINDS[self.options.structure_kind] == FittedKind::Tunnel
    }

    /// The tunnel along the track between two places, as east and north.
    pub fn tunnel_target(&self, run: &EditorRun<'_>, start: DVec2, end: DVec2) -> Option<Fitted> {
        let found = run.editor.found_structures()?;
        let joints = joints(&run.editor.content().scenery, None);
        let shape = TUNNEL_SHAPES[self.options.tunnel_shape].0;
        let ends = [start.to_array(), end.to_array()];
        found.fitter.tunnel(ends, shape, &joints)
    }

    /// A road bridge that needs no track, with Ctrl and one of the kinds of bridges.
    fn places_free_bridge(&self) -> bool {
        let kind = STRUCTURE_KINDS[self.options.structure_kind];
        self.is_ctrl_held && matches!(kind, FittedKind::BridgeUnder | FittedKind::BridgeOver)
    }

    /// What a click with the structure tool places.
    pub fn structure_target(
        &self,
        run: &EditorRun<'_>,
        frame: &ViewFrame,
        pointer: Pos2,
    ) -> Option<Fitted> {
        let found = run.editor.found_structures()?;
        let options = &self.options;
        let kind = STRUCTURE_KINDS[options.structure_kind];
        let fitter = &found.fitter;
        let mut fitted = if self.places_free_bridge() {
            let place = terrain_map::pointed_ground(run.editor, frame, pointer)?;
            let height = height_of_shown_ground(run.editor, place);
            fitter.bridge_anywhere(place.to_array(), height, options.free_bridge_turn)
        } else {
            let ground = frame.ground(pointer)?;
            fitter.fit(kind, ground.to_array(), options.is_structure_turned)?
        };
        if let Structure::Bridge(bridge) = &mut fitted.structure
            && let Some(style) = options.structure_style.checked_sub(1)
        {
            bridge.style = style_at(style, bridge.carries);
        }
        if let Structure::TunnelPortal(portal) = &mut fitted.structure {
            portal.shape = TUNNEL_SHAPES[options.tunnel_shape].0;
        }
        Some(fitted)
    }

    /// On the nearest track, and on the side of the pointer unless it hangs above.
    pub fn mark_target(
        &self,
        run: &EditorRun<'_>,
        frame: &ViewFrame,
        pointer: Pos2,
    ) -> Option<MarkTarget> {
        let place = run.overlay.track_at(frame, pointer, MARK_RADIUS)?;
        let line = run.overlay.line(place.segment)?;
        let is_forward = line.is_increasing_at(place.distance) == self.options.is_mark_increasing;
        let direction = if is_forward {
            TravelDirection::Forward
        } else {
            TravelDirection::Backward
        };
        let mount = match (MOUNTS[self.options.mount].0, place.side) {
            (SignalMount::Above, _) => SignalMount::Above,
            (_, Side::Left) if is_forward => SignalMount::Left,
            (_, Side::Right) if !is_forward => SignalMount::Left,
            _ => SignalMount::Right,
        };
        Some(MarkTarget {
            place,
            direction,
            mount,
        })
    }

    /// What a click with the yard tool builds.
    pub fn yard_plan(&self, place: &TrackPlace) -> YardPlan {
        let options = &self.options;
        YardPlan {
            segment: place.segment,
            distance: place.distance,
            is_forward: options.is_yard_forward,
            // Seen by the trains that enter the yard.
            side: if options.is_yard_forward {
                place.side
            } else {
                place.side.opposite()
            },
            track_count: options.yard_track_count,
            length: options.yard_length,
            is_open_at_both_ends: options.is_yard_open_at_both_ends,
        }
    }

    fn yard_at(&self, place: &TrackPlace) -> EditCommand {
        let plan = self.yard_plan(place);
        EditCommand::BuildYard {
            segment: plan.segment,
            distance: plan.distance,
            is_forward: plan.is_forward,
            side: plan.side,
            track_count: plan.track_count,
            length: plan.length,
            is_open_at_both_ends: plan.is_open_at_both_ends,
            usage: SidingUse::ALL[self.options.siding_use],
            site: None,
        }
    }

    fn switch_at(&self, place: &TrackPlace) -> EditCommand {
        let is_forward = self.options.is_switch_forward;
        // The side is that of the trains which can choose.
        let side = if is_forward {
            place.side
        } else {
            place.side.opposite()
        };
        EditCommand::InsertSwitch {
            segment: place.segment,
            distance: place.distance,
            is_forward,
            side,
            turnout_radius: TURNOUTS[self.options.turnout].radius,
            length: BRANCH_LENGTH,
        }
    }

    fn add_point(&mut self, run: &EditorRun<'_>, frame: &ViewFrame, ground: DVec2) {
        let radius = f64::from(GRAB_RADIUS) * frame.viewpoint.metres_per_point;
        let follows = run.view.tool == Tool::Draw && self.options.follows_source;
        let source = run.overlay.track_source(run.editor).filter(|_| follows);
        let snapped = source.and_then(|source| source.nearest_track(ground, radius));
        let Some(snapped) = snapped else {
            self.drawing.push(ground);
            return;
        };
        if let Some(&previous) = self.drawing.last() {
            let between = places_between(snapped.track, previous, snapped.next);
            self.drawing.extend(between);
        }
        self.drawing.push(snapped.position);
    }

    /// Enter ends a track or an outline.
    pub fn finish_drawing(&mut self, run: &mut EditorRun<'_>) {
        if terrain_map::is_drawing_tool(run.view.tool) {
            if matches!(run.view.tool, Tool::TerrainPolygon | Tool::TerrainPath) {
                terrain_map::finish_points(run, &self.options, &mut self.drawing);
            }
            return;
        }
        let points: Vec<[f64; 2]> = self
            .drawing
            .drain(..)
            .map(|point| point.to_array())
            .collect();
        if points.is_empty() {
            return;
        }
        match run.view.tool {
            Tool::Draw => run.apply(EditCommand::DrawTrack { points }),
            Tool::Building => run.apply(EditCommand::AddBuilding {
                footprint: points,
                height: self.options.building_height,
            }),
            Tool::Vegetation => {
                let mix = &PLANT_MIXES[self.options.plant_mix];
                run.apply(EditCommand::AddVegetation {
                    outline: points,
                    plants: owned_plants(mix.plants),
                    plants_per_hectare: mix.plants_per_hectare,
                });
            }
            _ => {}
        }
    }

    /// R turns the next object, the selected one, or the next switch, signal or sign.
    pub fn turn(&mut self, run: &mut EditorRun<'_>) {
        let turned = |heading: f64| (heading + TURN_STEP_DEGREES).rem_euclid(360.0);
        match run.view.tool {
            Tool::Switch => self.options.is_switch_forward = !self.options.is_switch_forward,
            Tool::Yard => self.options.is_yard_forward = !self.options.is_yard_forward,
            Tool::Signal | Tool::Sign => {
                self.options.is_mark_increasing = !self.options.is_mark_increasing;
            }
            Tool::Structure => {
                self.options.is_structure_turned = !self.options.is_structure_turned;
                self.options.free_bridge_turn = turned(self.options.free_bridge_turn);
            }
            Tool::Object | Tool::Select => {
                let objects = &run.editor.content().scenery.objects;
                let selected = match run.editor.selection() {
                    [ElementId::Scenery(id)] => objects.iter().find(|object| object.id == *id),
                    _ => None,
                };
                if run.view.tool == Tool::Object {
                    self.options.object_heading = turned(self.options.object_heading);
                }
                if let Some(object) = selected
                    && run.view.tool == Tool::Select
                    && let Some(structure) = object.structure.as_deref()
                    && turns_over_tracks(structure)
                {
                    let axes =
                        StructureAxes::of(object, |place| height_of_ground(run.editor, place));
                    let found = run.editor.found_structures();
                    let fitter = found.as_ref().map(|found| &found.fitter);
                    let heading = turned(object.heading_degrees);
                    let command = with_heading(fitter, object.id, (&axes, structure), heading);
                    if let Some(command) = command {
                        run.apply(command);
                    }
                } else if let Some(object) = selected {
                    run.apply(EditCommand::ChangeObject {
                        object: object.id,
                        model: None,
                        position: None,
                        height: None,
                        heading_degrees: Some(turned(object.heading_degrees)),
                        is_always_shown: None,
                    });
                }
            }
            _ => {}
        }
    }
}

pub fn signed(offset: f64, side: Side) -> f64 {
    match side {
        Side::Left => -offset,
        Side::Right => offset,
    }
}

/// The places of a track between a point that is on it and one of its places. Nothing when the point
/// is on another track.
fn places_between(track: &Outline, from: DVec2, next: usize) -> Vec<DVec2> {
    let places: Vec<DVec2> = track.places.iter().copied().map(plan).collect();
    let from_next = places.windows(2).position(|pair| {
        let line = pair[1] - pair[0];
        let share = ((from - pair[0]).dot(line) / line.length_squared()).clamp(0.0, 1.0);
        (pair[0] + line * share).distance(from) < SAME_TRACK_DISTANCE
    });
    let Some(from_next) = from_next.map(|index| index + 1) else {
        return Vec::new();
    };
    if from_next <= next {
        places[from_next..next].to_vec()
    } else {
        places[next..from_next].iter().rev().copied().collect()
    }
}

/// The part of a stretch of track that the view shows.
pub fn visible_part(
    overlay: &Overlay,
    frame: &ViewFrame,
    segment: SegmentId,
    (start, end): (f64, f64),
) -> Option<(f64, f64)> {
    let line = overlay.line(segment)?;
    if !line.bounds.touches(&frame.visible_ground()) {
        return None;
    }
    let samples: Vec<_> = line.part(start, end).collect();
    let mut part: Option<(f64, f64)> = None;
    for pair in samples.windows(2) {
        let places = [pair[0].position, pair[1].position];
        let Some([from, to]) = frame.project_line(places).next() else {
            continue;
        };
        if let Some((first, last)) = visible_share(frame.view, from, to - from) {
            let step = pair[1].distance - pair[0].distance;
            let first = pair[0].distance + step * f64::from(first);
            let last = pair[0].distance + step * f64::from(last);
            part = Some(part.map_or((first, last), |(low, _)| (low, last)));
        }
    }
    part
}

/// On a selected straight or curve, in the middle of what the view shows of it.
pub fn track_handle(run: &EditorRun<'_>, frame: &ViewFrame) -> Option<TrackHandle> {
    let [ElementId::LayoutElement { segment, .. }] = run.editor.selection() else {
        return None;
    };
    if run.view.mode != Mode::Track {
        return None;
    }
    let (_, start, end) = run.track_range(&run.editor.selection()[0])?;
    let (first, last) = visible_part(run.overlay, frame, *segment, (start, end))?;
    let line = run.overlay.line(*segment)?;
    let least = HANDLE_MARGIN.min(line.length() / 2.0);
    let distance = f64::midpoint(first, last).clamp(least, line.length() - least);
    Some(TrackHandle {
        segment: *segment,
        distance,
        position: line.at(distance).position,
    })
}

fn handle_at(run: &EditorRun<'_>, frame: &ViewFrame, pointer: Pos2) -> Option<TrackHandle> {
    let handle = track_handle(run, frame)?;
    let place = frame.project(handle.position)?;
    (place.distance(pointer) <= GRAB_RADIUS).then_some(handle)
}

/// A handle of the selected structure.
pub struct TakenHandle {
    pub object: SceneryId,
    pub handle: StructureHandle,
    pub structure: Arc<Structure>,
    pub axes: StructureAxes,
    pub position: DVec3,
}

/// The arrows that change the heights of the road of the only selected structure, in the 3D view.
pub fn height_handles(run: &EditorRun<'_>, frame: &ViewFrame) -> Vec<TakenHandle> {
    if !frame.viewpoint.is_tilted {
        return Vec::new();
    }
    taken_handles(run, |structure| {
        let parts = road_parts(structure).into_iter();
        parts
            .map(|(part, place)| (StructureHandle::Height(part), place))
            .collect()
    })
}

/// Those of the only selected structure.
pub fn structure_handles(run: &EditorRun<'_>) -> Vec<TakenHandle> {
    taken_handles(run, handles)
}

fn taken_handles(
    run: &EditorRun<'_>,
    handles: impl Fn(&Structure) -> Vec<(StructureHandle, DVec3)>,
) -> Vec<TakenHandle> {
    let [ElementId::Scenery(id)] = run.editor.selection() else {
        return Vec::new();
    };
    let objects = &run.editor.content().scenery.objects;
    let Some(object) = objects.iter().find(|object| object.id == *id) else {
        return Vec::new();
    };
    let Some(structure) = object.structure.as_ref() else {
        return Vec::new();
    };
    let axes = StructureAxes::of(object, |place| height_of_ground(run.editor, place));
    handles(structure)
        .into_iter()
        .map(|(handle, place)| TakenHandle {
            object: *id,
            handle,
            structure: Arc::clone(structure),
            axes,
            position: axes.world(place),
        })
        .collect()
}

fn structure_handle_at(
    run: &EditorRun<'_>,
    frame: &ViewFrame,
    pointer: Pos2,
) -> Option<TakenHandle> {
    let arrow = height_handles(run, frame).into_iter().find(|handle| {
        let foot = frame.project(handle.position);
        foot.is_some_and(|foot| terrain_map::is_on_lift(foot, pointer))
    });
    if arrow.is_some() {
        return arrow;
    }
    structure_handles(run)
        .into_iter()
        .filter_map(|handle| {
            let distance = frame.project(handle.position)?.distance(pointer);
            (distance <= GRAB_RADIUS).then_some((distance, handle))
        })
        .min_by(|first, second| first.0.total_cmp(&second.0))
        .map(|(_, handle)| handle)
}

fn selected_object_at(
    run: &EditorRun<'_>,
    frame: &ViewFrame,
    pointer: Pos2,
) -> Option<(SceneryId, DVec3)> {
    let [element @ ElementId::Scenery(id)] = run.editor.selection() else {
        return None;
    };
    let objects = &run.editor.content().scenery.objects;
    objects.iter().find(|object| object.id == *id)?;
    let Some(ElementShape::Point(position)) = run.overlay.shape(run.editor, element) else {
        return None;
    };
    let place = frame.project(position)?;
    (place.distance(pointer) <= 2.0 * GRAB_RADIUS).then_some((*id, position))
}

/// Signals and signs as they are drawn, the nearest first.
fn marks_at(run: &EditorRun<'_>, frame: &ViewFrame, pointer: Pos2) -> Vec<Hit> {
    if !run.editor.display(SIGNS_LAYER).is_visible {
        return Vec::new();
    }
    let marks = run.overlay.marks.iter();
    let mut hits: Vec<Hit> = marks
        .filter_map(|mark| {
            let distance = MarkPlace::new(frame, mark)?.distance_under(pointer)?;
            Some(Hit {
                element: mark.element.clone(),
                position: mark.place.position,
                offset: f64::from(distance),
            })
        })
        .collect();
    hits.sort_by(|first, second| first.offset.total_cmp(&second.offset));
    hits
}

/// The best element under the pointer. Clicking the same place again goes to the next one.
fn choose(run: &EditorRun<'_>, hits: Vec<Hit>, is_added: bool) -> Option<ElementId> {
    let mut elements: Vec<ElementId> = Vec::new();
    for hit in hits {
        // Handles are taken with a drag.
        let is_handle = matches!(hit.element, ElementId::Handle { .. });
        if !is_handle && !elements.contains(&hit.element) {
            elements.push(hit.element);
        }
    }
    if let Some(ElementId::Segment(id)) = elements.first() {
        let id = *id;
        // The function decides of what is worth changing on a track.
        let preferred = elements.iter().position(|element| match element {
            ElementId::LayoutElement { segment, .. } => {
                run.view.mode == Mode::Track && *segment == id
            }
            ElementId::Structure(_) => run.view.mode == Mode::Profile,
            _ => false,
        });
        if let Some(index) = preferred {
            let element = elements.remove(index);
            elements.insert(0, element);
        }
    }
    let current = match run.editor.selection() {
        [current] if !is_added => elements.iter().position(|element| element == current),
        _ => None,
    };
    let index = current.map_or(0, |index| (index + 1) % elements.len());
    (index < elements.len()).then(|| elements.swap_remove(index))
}
