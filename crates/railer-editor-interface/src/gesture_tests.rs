//! Terrain layers and structures made and moved with the mouse and the keyboard, through the whole interface of the
//! editor but without a window.

use std::sync::Arc;

use egui::{
    Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Theme, pos2, vec2,
};
use railer_scenery::structures::fitting::FittedKind;
use railer_scenery::structures::fitting::tunnel::joints_of;
use railer_sim::format::scenery::{PlacedObject, SceneryId};
use railer_sim::format::structure::{Structure, TunnelShape, TunnelSize};
use railer_sim::format::terrain_layers::{
    HeightChange, TerrainEffectKind, TerrainLayer, TerrainShape,
};
use railer_sim::format::track::StructureKind;

use glam::{DVec2, DVec3};
use railer_editor::commands::EditCommand;
use railer_editor::elements::ElementId;
use railer_editor::structures::{StructureAxes, StructureHandle, handles, road_parts};
use railer_editor::test_support::{TemporaryFolders, open_sample_editor};
use railer_editor::view::{self, EditorAction, Mode};
use railer_editor::{ApplyRequest, Editor, survey};

use super::tool_row::STRUCTURE_KINDS;
use super::*;

const SIZE: egui::Vec2 = vec2(1600.0, 900.0);
/// Of the view, between the list and the properties, above the profile.
const MIDDLE: Pos2 = pos2(790.0, 364.0);
const CENTRE: [f64; 2] = [1000.0, 2000.0];
const METRES_PER_POINT: f64 = 0.5;

struct Desk {
    context: Context,
    interface: EditorInterface,
    editor: Editor,
    time: f64,
    modifiers: Modifiers,
}

impl Desk {
    fn new(folders: &TemporaryFolders) -> Self {
        let mut editor = open_sample_editor(folders);
        editor.view.choose_mode(Mode::Terrain);
        editor.view.must_frame = false;
        editor.view.viewpoint.centre = survey::world(DVec2::from_array(CENTRE), 0.0);
        editor.view.viewpoint.set_scale(METRES_PER_POINT);
        let context = Context::default();
        railer_widgets::style::apply(&context);
        context.set_theme(Theme::Dark);
        let mut desk = Self {
            context,
            interface: EditorInterface::new(),
            editor,
            time: 0.0,
            modifiers: Modifiers::NONE,
        };
        desk.frame(Vec::new());
        desk.frame(Vec::new());
        desk
    }

    fn frame(&mut self, mut events: Vec<Event>) {
        self.time += 0.1;
        events.insert(0, Event::ModifiersChanged(self.modifiers));
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut actions = Vec::new();
        let (interface, editor) = (&mut self.interface, &self.editor);
        let mut output = self
            .context
            .run_ui(input, |ui| interface.show(ui, editor, &mut actions));
        output.textures_delta.clear();
        for action in actions {
            match action {
                EditorAction::Show(view, _) => self.editor.view = *view,
                EditorAction::Apply(request) => {
                    self.editor.apply_and_select(&request).unwrap();
                }
                EditorAction::Select(elements) => {
                    self.editor.select_from_interface(elements).unwrap()
                }
                EditorAction::Undo => drop(self.editor.undo().unwrap()),
                _ => panic!("nothing else is asked for"),
            }
        }
    }

    fn button(&mut self, position: Pos2, pressed: bool) {
        self.frame(vec![
            Event::PointerMoved(position),
            Event::PointerButton {
                pos: position,
                button: PointerButton::Primary,
                pressed,
                modifiers: self.modifiers,
            },
        ]);
    }

    fn click(&mut self, position: Pos2) {
        self.frame(vec![Event::PointerMoved(position)]);
        self.button(position, true);
        self.button(position, false);
        // Two clicks in a row must not be a double click.
        self.time += 1.0;
        self.frame(Vec::new());
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.button(from, true);
        for step in 1..=8 {
            self.frame(vec![Event::PointerMoved(from.lerp(to, step as f32 / 8.0))]);
        }
        self.button(to, false);
        self.time += 1.0;
        self.frame(Vec::new());
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.modifiers = modifiers;
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
        self.modifiers = Modifiers::NONE;
        self.frame(Vec::new());
    }

    fn view_frame(&self) -> view::ViewFrame {
        let screen = Rect::from_min_size(Pos2::ZERO, SIZE);
        let view = Rect::from_min_max(pos2(300.0, 74.0), pos2(1279.0, 654.0));
        view::ViewFrame::new(self.editor.view.viewpoint, screen, view)
    }

    fn layers(&self) -> &[Arc<TerrainLayer>] {
        &self.editor.content().scenery.terrain_layers
    }

    fn names(&self) -> Vec<&str> {
        self.layers()
            .iter()
            .map(|layer| layer.name.as_str())
            .collect()
    }
}

/// East and north, in metres from the centre of the view.
fn at(east: f64, north: f64) -> Pos2 {
    MIDDLE + vec2(east as f32, -north as f32) / METRES_PER_POINT as f32
}

fn is_near(first: [f64; 2], second: [f64; 2]) -> bool {
    DVec2::from_array(first).distance(DVec2::from_array(second)) < 1.5
}

fn path_points(layer: &TerrainLayer) -> Vec<[f64; 2]> {
    let TerrainShape::Path { points } = &layer.shape else {
        panic!("expected a path");
    };
    points.iter().map(|point| point.position).collect()
}

#[test]
fn terrain_layers_are_drawn_moved_and_grouped_with_the_mouse() {
    let folders = TemporaryFolders::new("gestures");
    let mut desk = Desk::new(&folders);
    let place = |east: f64, north: f64| [CENTRE[0] + east, CENTRE[1] + north];

    desk.key(Key::E, Modifiers::NONE);
    desk.drag(at(-100.0, 50.0), at(-70.0, 30.0));
    let TerrainShape::Ellipse(ellipse) = desk.layers()[0].shape else {
        panic!("expected an ellipse");
    };
    assert!(is_near(ellipse.centre, place(-100.0, 50.0)), "{ellipse:?}");
    assert!((ellipse.width - 60.0).abs() < 2.0 && (ellipse.length - 40.0).abs() < 2.0);

    desk.key(Key::G, Modifiers::NONE);
    for (east, north) in [(50.0, 0.0), (90.0, 0.0), (90.0, 40.0), (50.0, 40.0)] {
        desk.click(at(east, north));
    }
    desk.key(Key::Enter, Modifiers::NONE);
    let TerrainShape::Polygon { points, .. } = &desk.layers()[0].shape else {
        panic!("expected a polygon");
    };
    assert_eq!(points.len(), 4);
    assert!(is_near(points[2], place(90.0, 40.0)));

    desk.key(Key::P, Modifiers::NONE);
    for (east, north) in [(-60.0, -60.0), (0.0, -40.0), (60.0, -60.0)] {
        desk.click(at(east, north));
    }
    desk.key(Key::Enter, Modifiers::NONE);
    assert_eq!(path_points(&desk.layers()[0]).len(), 3);
    assert_eq!(desk.editor.view.tool, view::Tool::Select);
    assert!(desk.layers()[0].effects.iter().any(|effect| {
        matches!(effect.kind, TerrainEffectKind::Clear { .. }) && effect.size == 5.0
    }));

    desk.drag(at(0.0, -40.0), at(10.0, -20.0));
    let moved = path_points(&desk.layers()[0]);
    assert!(is_near(moved[1], place(10.0, -20.0)), "{moved:?}");
    assert_eq!(desk.editor.view.terrain.chosen_point, Some(1));
    desk.key(Key::Delete, Modifiers::NONE);
    assert_eq!(path_points(&desk.layers()[0]).len(), 2);
    desk.key(Key::Z, Modifiers::COMMAND);
    desk.key(Key::Z, Modifiers::COMMAND);
    assert!(is_near(
        path_points(&desk.layers()[0])[1],
        place(0.0, -40.0)
    ));

    // The polygon, by a click on the map, then by a drag of its inside.
    desk.click(at(70.0, 20.0));
    let polygon = desk.layers()[1].id;
    assert_eq!(desk.editor.selection(), [ElementId::Scenery(polygon)]);
    desk.drag(at(70.0, 20.0), at(80.0, 25.0));
    let TerrainShape::Polygon { points, .. } = &desk.layers()[1].shape else {
        panic!("expected a polygon");
    };
    assert!(is_near(points[0], place(60.0, 5.0)), "{points:?}");

    // In the list: rows of 44 points from the top of the panel, below its header and the fixed row.
    let row = |index: usize| pos2(150.0, 74.0 + 28.0 + 30.0 + 44.0 * (index as f32 + 0.5));
    let before: Vec<String> = desk.names().iter().map(ToString::to_string).collect();
    desk.drag(row(2), row(0) - vec2(0.0, 12.0));
    assert_eq!(desk.names(), [&before[2], &before[0], &before[1]]);
    desk.click(row(0));
    desk.modifiers = Modifiers::COMMAND;
    desk.click(row(1));
    desk.modifiers = Modifiers::NONE;
    assert_eq!(desk.editor.selection().len(), 2);
    desk.key(Key::G, Modifiers::COMMAND);
    let [group] = desk.editor.content().scenery.terrain_groups.as_slice() else {
        panic!("expected one group");
    };
    assert_eq!(desk.editor.selection(), [ElementId::TerrainGroup(group.id)]);
    // The third layer, below the row of the group and its two layers, goes into it.
    let below = pos2(150.0, 132.0 + 30.0 + 44.0 * 2.5);
    desk.drag(below, pos2(150.0, 132.0 + 30.0 + 44.0 + 5.0));
    assert!(
        desk.layers().iter().all(|layer| layer.group.is_some()),
        "{:?}",
        desk.layers()
    );

    // A drag of one of the layers of the chosen group moves them all.
    desk.click(pos2(150.0, 132.0 + 15.0));
    assert!(matches!(
        desk.editor.selection(),
        [ElementId::TerrainGroup(_)]
    ));
    let old: Vec<_> = desk
        .layers()
        .iter()
        .map(|layer| layer.shape.clone())
        .collect();
    desk.drag(at(-100.0, 50.0), at(-100.0, 60.0));
    assert!(
        desk.layers()
            .iter()
            .zip(&old)
            .all(|(layer, old)| layer.shape != *old)
    );
    desk.editor.content().validate().unwrap();
}

#[test]
fn a_path_gets_its_slopes_from_the_mouse() {
    let folders = TemporaryFolders::new("path_gestures");
    let mut desk = Desk::new(&folders);
    let shape = railer_sim::format::parse::<railer_sim::format::scenery::SceneryFile>(
        r#"(version: 1, terrain_layers: [(id: 1, name: "Ramp", shape: path(points: [
            (position: (940, 2000), height: 5), (position: (1000, 2000), height: 5),
            (position: (1060, 2000), height: 5),
        ]), effects: [(size: 4, fade: 3, kind: height(change: follow_path))])])"#,
    )
    .unwrap();
    let ramp = &shape.terrain_layers[0];
    let request = ApplyRequest {
        commands: vec![EditCommand::AddTerrainLayer {
            name: ramp.name.clone(),
            shape: ramp.shape.clone(),
            effects: ramp.effects.clone(),
            group: None,
        }],
        name: None,
        gesture: None,
    };
    desk.editor.apply_and_select(&request).unwrap();
    desk.frame(Vec::new());
    let heights = |desk: &Desk| -> Vec<f64> {
        let TerrainShape::Path { points } = &desk.layers()[0].shape else {
            panic!("expected a path");
        };
        points.iter().map(|point| point.height.unwrap()).collect()
    };

    // A double click on the axis.
    let place = at(-30.0, 0.0);
    desk.frame(vec![Event::PointerMoved(place)]);
    for pressed in [true, false, true, false] {
        desk.button(place, pressed);
    }
    desk.time += 1.0;
    desk.frame(Vec::new());
    assert_eq!(path_points(&desk.layers()[0]).len(), 4);
    assert_eq!(desk.editor.view.terrain.chosen_point, Some(1));

    // The arrow above the chosen point, in the 3D view.
    desk.editor.view.viewpoint.set_tilted(true, None);
    desk.editor.view.viewpoint.centre = survey::world(DVec2::from_array(CENTRE), 0.0);
    desk.frame(Vec::new());
    let frame = desk.view_frame();
    let [east, north] = path_points(&desk.layers()[0])[1];
    let point = frame
        .project(survey::world(DVec2::new(east, north), 5.0))
        .unwrap();
    let arrow = point - vec2(0.0, 40.0);
    desk.drag(arrow, arrow - vec2(0.0, 60.0));
    let raised = heights(&desk);
    assert!(raised[1] > 6.0, "{raised:?}");
    assert_eq!([raised[0], raised[2], raised[3]], [5.0; 3]);
    let [new_east, new_north] = path_points(&desk.layers()[0])[1];
    assert_eq!([new_east, new_north], [east, north]);

    // The first point, on the left of the profile, wherever its height puts it.
    let mut y = 690.0;
    while desk.editor.view.terrain.chosen_point != Some(0) && y < 840.0 {
        desk.click(pos2(58.0, y));
        y += 6.0;
    }
    assert_eq!(desk.editor.view.terrain.chosen_point, Some(0));
    let square = pos2(58.0, y - 6.0);
    desk.drag(square, square - vec2(0.0, 30.0));
    let profiled = heights(&desk);
    assert!(profiled[0] > 5.1, "{profiled:?}");
    assert_eq!(profiled[1..], raised[1..]);
}

#[test]
fn heights_change_with_the_arrow_and_with_dragged_numbers() {
    let folders = TemporaryFolders::new("height_gestures");
    let mut desk = Desk::new(&folders);
    desk.key(Key::B, Modifiers::NONE);
    desk.drag(at(-20.0, 20.0), at(20.0, -20.0));
    let metres = |desk: &Desk| match desk.layers()[0].effects[0].kind {
        TerrainEffectKind::Height {
            change: HeightChange::RaiseBy { metres },
            ..
        } => metres,
        _ => panic!("expected a raised rectangle"),
    };
    assert_eq!(metres(&desk), 5.0);

    desk.editor.view.viewpoint.set_tilted(true, None);
    desk.editor.view.viewpoint.centre = survey::world(DVec2::from_array(CENTRE), 0.0);
    desk.frame(Vec::new());
    let frame = desk.view_frame();
    let ground = railer_editor::elements::shown_ground_height(
        desk.editor.content(),
        desk.editor.layers(),
        DVec2::from_array(CENTRE),
    );
    let middle = survey::world(DVec2::from_array(CENTRE), ground);
    let arrow = frame.project(middle).unwrap() - vec2(0.0, 50.0);
    desk.drag(arrow, arrow - vec2(0.0, 30.0));
    let raised = metres(&desk);
    assert!(raised > 6.0, "{raised}");
    desk.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(metres(&desk), 5.0);

    // Any field of the panel: one step to undo for the whole drag, and a click still types.
    let start = desk.layers()[0].clone();
    let field = (100..700)
        .step_by(8)
        .map(|y| pos2(1280.0 + 10.0 + 114.0 + 40.0, y as f32))
        .find(|&place| {
            desk.drag(place, place + vec2(20.0, 0.0));
            !Arc::ptr_eq(&desk.layers()[0], &start)
        });
    let field = field.expect("a number changes");
    assert_ne!(*desk.layers()[0], *start);
    desk.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(*desk.layers()[0], *start);
    desk.click(field);
    desk.frame(vec![Event::Text("77".to_owned())]);
    desk.key(Key::Enter, Modifiers::NONE);
    let TerrainShape::Rectangle(area) = &desk.layers()[0].shape else {
        panic!("expected a rectangle");
    };
    assert_eq!(area.width, 77.0);
}

#[test]
fn a_path_is_selected_by_a_click_on_its_width_in_the_3d_view() {
    let folders = TemporaryFolders::new("path_click");
    let mut desk = Desk::new(&folders);
    desk.key(Key::P, Modifiers::NONE);
    for east in [-60.0, 0.0, 60.0] {
        desk.click(at(east, -10.0));
    }
    desk.key(Key::Enter, Modifiers::NONE);
    let path = ElementId::Scenery(desk.layers()[0].id);
    desk.editor.select(Vec::new()).unwrap();
    desk.editor.view.viewpoint.set_tilted(true, None);
    desk.editor.view.viewpoint.set_scale(0.05);
    let beside = DVec2::from_array(CENTRE) + DVec2::new(3.0, -11.2);
    let ground = railer_editor::elements::shown_ground_height(
        desk.editor.content(),
        desk.editor.layers(),
        beside,
    );
    desk.editor.view.viewpoint.centre = survey::world(beside, ground);
    desk.frame(Vec::new());
    let place = desk.view_frame().project(survey::world(beside, ground));
    desk.click(place.unwrap());
    assert_eq!(desk.editor.selection(), [path]);
}

#[test]
fn a_bridge_is_placed_resized_and_deleted_with_the_mouse() {
    let folders = TemporaryFolders::new("structure gestures");
    let mut desk = Desk::new(&folders);
    let survey = desk.editor.survey();
    let (_, segment) = survey
        .track
        .segments()
        .max_by(|first, second| first.1.length().total_cmp(&second.1.length()))
        .unwrap();
    let pose = segment.pose_at(segment.length() / 2.0);
    desk.editor.view.choose_mode(Mode::Scenery);
    desk.editor.view.viewpoint.centre = pose.position;
    desk.editor.view.viewpoint.set_scale(0.1);
    while desk.editor.found_structures().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let structure_count = desk.editor.content().track.structures.len();

    desk.key(Key::S, Modifiers::NONE);
    desk.click(MIDDLE);
    let bridge = |desk: &Desk| {
        let objects = &desk.editor.content().scenery.objects;
        let mut generated = objects.iter().filter_map(|object| object.structure.clone());
        match generated.next().as_deref() {
            Some(Structure::Bridge(bridge)) => bridge.clone(),
            other => panic!("expected a bridge, got {other:?}"),
        }
    };
    let length = bridge(&desk).length();
    // The track is on a bridge there too, or the ground would stay in the opening.
    assert!(desk.editor.content().track.structures.len() > structure_count);

    desk.key(Key::V, Modifiers::NONE);
    let frame = desk.view_frame();
    let forward = pose.forward();
    let end = frame
        .project(pose.position + forward * length / 2.0)
        .unwrap();
    let farther = frame
        .project(pose.position + forward * (length / 2.0 + 4.0))
        .unwrap();
    desk.drag(end, farther);
    assert!((bridge(&desk).length() - length - 4.0).abs() < 0.5);

    desk.key(Key::Delete, Modifiers::NONE);
    let objects = &desk.editor.content().scenery.objects;
    assert!(objects.iter().all(|object| object.structure.is_none()));
}

#[test]
fn a_tunnel_drawn_along_the_track_joins_its_mouth_and_follows_it() {
    let folders = TemporaryFolders::new("tunnel gestures");
    let mut desk = Desk::new(&folders);
    let survey = Arc::clone(desk.editor.survey());
    let (_, segment) = survey
        .track
        .segments()
        .max_by(|first, second| first.1.length().total_cmp(&second.1.length()))
        .unwrap();
    let pose = segment.pose_at(segment.length() / 2.0);
    let along = |metres: f64| segment.pose_at(segment.length() / 2.0 + metres).position;
    desk.editor.view.choose_mode(Mode::Scenery);
    desk.editor.view.viewpoint.centre = pose.position;
    desk.editor.view.viewpoint.set_scale(0.25);
    while desk.editor.found_structures().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let structures = |desk: &Desk| -> Vec<Arc<PlacedObject>> {
        let objects = desk.editor.content().scenery.objects.iter();
        objects
            .filter(|object| object.structure.is_some())
            .cloned()
            .collect()
    };
    let choose = |desk: &mut Desk, kind: FittedKind| {
        let index = STRUCTURE_KINDS.iter().position(|known| *known == kind);
        desk.interface.map.options.structure_kind = index.unwrap();
    };

    desk.key(Key::S, Modifiers::NONE);
    choose(&mut desk, FittedKind::TunnelPortal);
    let frame = desk.view_frame();
    desk.click(frame.project(along(-60.0)).unwrap());
    let mouth = structures(&desk)[0].clone();
    let joint = joints_of(&mouth)[0].place;

    desk.key(Key::S, Modifiers::NONE);
    choose(&mut desk, FittedKind::Tunnel);
    let from = joint + (along(1.0) - along(0.0)) * 4.0;
    let ends = [from, along(60.0)].map(|place| frame.project(place).unwrap());
    desk.drag(ends[0], ends[1]);
    let tunnel_of = |object: &PlacedObject| match object.structure.as_deref() {
        Some(Structure::Tunnel(tunnel)) => tunnel.clone(),
        other => panic!("expected a tunnel, got {other:?}"),
    };
    let object = structures(&desk)[1].clone();
    assert!(tunnel_of(&object).length() > 80.0);
    let near = |object: &PlacedObject, place: DVec3| {
        let joints = joints_of(object);
        joints
            .iter()
            .position(|joint| joint.place.distance(place) < 0.01)
    };
    let end = near(&object, joint).expect("the tunnel starts at the end of the lining");
    let inside = |desk: &Desk| {
        let sections = desk.editor.content().track.structures.clone();
        let tunnels = sections
            .into_iter()
            .filter(|section| section.kind == StructureKind::Tunnel);
        tunnels
            .map(|section| section.end_distance - section.start_distance)
            .sum::<f64>()
    };
    // With the lining of the mouth.
    assert!(inside(&desk) > 100.0, "{}", inside(&desk));

    // A wider mouth widens the end that touches it, and not the other one.
    let Some(Structure::TunnelPortal(portal)) = mouth.structure.as_deref() else {
        panic!("expected a mouth");
    };
    let mut wider = portal.clone();
    (wider.shape, wider.width) = (TunnelShape::Square, 20.0);
    wider.lining_end = Some(TunnelSize {
        width: 12.0,
        height: 8.0,
        offset: 0.5,
    });
    let command = EditCommand::ChangeStructure {
        object: mouth.id,
        structure: Box::new(Structure::TunnelPortal(wider)),
        position: None,
        altitude: None,
        heading_degrees: None,
    };
    let request = ApplyRequest {
        commands: vec![command],
        name: None,
        gesture: None,
    };
    desk.editor.apply(&request).unwrap();
    let tunnel = tunnel_of(&structures(&desk)[1]);
    let widths = [
        tunnel.points[0].size.width,
        tunnel.points[tunnel.points.len() - 1].size.width,
    ];
    assert_eq!(widths[end], 12.0);
    assert!(widths[1 - end] < 10.0);
    assert_eq!(tunnel.shape, TunnelShape::Square);

    // The free end goes farther along the track, and the joint does not move.
    desk.editor
        .select(vec![ElementId::Scenery(object.id)])
        .unwrap();
    desk.key(Key::V, Modifiers::NONE);
    let handle = structure_handles_of(&desk, object.id, StructureHandle::End(1 - end));
    let farther = handle + (along(1.0) - along(0.0)) * 20.0;
    let places = [handle, farther].map(|place| frame.project(place).unwrap());
    let old_length = tunnel.length();
    desk.drag(places[0], places[1]);
    let object = &structures(&desk)[1];
    let length = tunnel_of(object).length();
    assert!((length - old_length - 20.0).abs() < 1.0, "{length}");
    assert!(near(object, joint).is_some());
}

#[test]
fn the_heights_and_the_piers_of_a_road_bridge_move_one_by_one() {
    let folders = TemporaryFolders::new("bridge heights");
    let mut desk = Desk::new(&folders);
    let survey = Arc::clone(desk.editor.survey());
    let (_, segment) = survey
        .track
        .segments()
        .max_by(|first, second| first.1.length().total_cmp(&second.1.length()))
        .unwrap();
    desk.editor.view.choose_mode(Mode::Scenery);
    desk.editor.view.viewpoint.centre = segment.pose_at(segment.length() / 2.0).position;
    desk.editor.view.viewpoint.set_scale(0.1);
    while desk.editor.found_structures().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    desk.key(Key::S, Modifiers::NONE);
    let over = STRUCTURE_KINDS
        .iter()
        .position(|kind| *kind == FittedKind::BridgeOver);
    desk.interface.map.options.structure_kind = over.unwrap();
    desk.click(MIDDLE);
    desk.key(Key::V, Modifiers::NONE);
    let placed = |desk: &Desk| {
        let mut objects = desk.editor.content().scenery.objects.iter();
        let object = objects.find(|object| object.structure.is_some()).unwrap();
        (object.id, object.structure.clone().unwrap())
    };
    let heights = |desk: &Desk| {
        let parts = road_parts(&placed(desk).1).into_iter();
        parts.map(|(_, place)| place.y).collect::<Vec<f64>>()
    };
    let piers = |desk: &Desk| match &*placed(desk).1 {
        Structure::Bridge(bridge) => bridge.piers.clone(),
        other => panic!("expected a bridge, got {other:?}"),
    };
    let (id, structure) = placed(&desk);
    let before = piers(&desk);
    assert!(!before.is_empty());

    // Seen from above, the first pier goes towards the end of the bridge.
    let pier = structure_handles_of(&desk, id, StructureHandle::Pier(0));
    let end = structure_handles_of(&desk, id, StructureHandle::End(0));
    let nearer = pier + (end - pier).normalize() * 2.0;
    let frame = desk.view_frame();
    let places = [pier, nearer].map(|place| frame.project(place).unwrap());
    desk.drag(places[0], places[1]);
    let after = piers(&desk);
    assert!((before[0].distance - after[0].distance - 2.0).abs() < 0.3);
    assert_eq!(before[1..], after[1..]);

    // In the 3D view, each arrow moves its own part.
    desk.editor.view.viewpoint.set_tilted(true, None);
    desk.frame(Vec::new());
    let objects = &desk.editor.content().scenery.objects;
    let object = objects.iter().find(|object| object.id == id).unwrap();
    let axes = StructureAxes::of(object, |_| 0.0);
    for moved in 0..3 {
        let old = heights(&desk);
        let place = road_parts(&placed(&desk).1)[moved].1;
        let foot = desk.view_frame().project(axes.world(place)).unwrap();
        let arrow = foot - vec2(0.0, 40.0);
        desk.drag(arrow, arrow - vec2(0.0, 25.0));
        for (index, (old, new)) in old.into_iter().zip(heights(&desk)).enumerate() {
            let change = new - old;
            if index == moved {
                assert!(change > 0.8, "part {moved}: {change}");
            } else {
                assert!(change.abs() < 0.05, "part {index} with {moved}: {change}");
            }
        }
    }
    desk.key(Key::Z, Modifiers::COMMAND);
    desk.key(Key::Z, Modifiers::COMMAND);
    desk.key(Key::Z, Modifiers::COMMAND);
    desk.key(Key::Z, Modifiers::COMMAND);
    assert_eq!(placed(&desk).1, structure);
}

#[test]
fn a_level_crossing_turns_and_its_panels_stay_on_the_rails() {
    let folders = TemporaryFolders::new("turned crossing");
    let mut desk = Desk::new(&folders);
    let survey = Arc::clone(desk.editor.survey());
    let (_, segment) = survey
        .track
        .segments()
        .max_by(|first, second| first.1.length().total_cmp(&second.1.length()))
        .unwrap();
    desk.editor.view.choose_mode(Mode::Scenery);
    desk.editor.view.viewpoint.centre = segment.pose_at(segment.length() / 2.0).position;
    desk.editor.view.viewpoint.set_scale(0.1);
    while desk.editor.found_structures().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    desk.key(Key::S, Modifiers::NONE);
    let kind = STRUCTURE_KINDS
        .iter()
        .position(|kind| *kind == FittedKind::LevelCrossing);
    desk.interface.map.options.structure_kind = kind.unwrap();
    desk.click(MIDDLE);
    desk.key(Key::V, Modifiers::NONE);
    let placed = |desk: &Desk| {
        let mut objects = desk.editor.content().scenery.objects.iter();
        let object = objects.find(|object| object.structure.is_some()).unwrap();
        let Some(Structure::LevelCrossing(crossing)) = object.structure.as_deref() else {
            panic!("expected a level crossing");
        };
        (Arc::clone(object), crossing.clone())
    };
    // From the line of each track in the crossing to the real one, on both sides of the road.
    let farthest = |desk: &Desk| {
        let (object, crossing) = placed(desk);
        let axes = StructureAxes::of(&object, |_| 0.0);
        let sides = crossing.tracks.iter().flat_map(|track| {
            let rise = track.skew_degrees.to_radians().tan();
            [-3.0, 0.0, 3.0]
                .map(|left| axes.world(DVec3::new(left, track.height, track.forward + left * rise)))
        });
        let from_track = |place: DVec3| {
            let along = (0..=(segment.length() * 20.0) as usize).map(|step| step as f64 / 20.0);
            let distances = along.map(|along| segment.pose_at(along).position.distance(place));
            distances.fold(f64::INFINITY, f64::min)
        };
        sides.map(from_track).fold(0.0, f64::max)
    };
    let (object, crossing) = placed(&desk);
    assert!(farthest(&desk) < 0.06);

    for degrees in [25.0_f64, -50.0] {
        let (now, _) = placed(&desk);
        let handle = structure_handles_of(&desk, now.id, StructureHandle::Turn(1));
        let axes = StructureAxes::of(&now, |_| 0.0);
        let away = handle - axes.origin;
        let (sine, cosine) = degrees.to_radians().sin_cos();
        // Clockwise seen from above.
        let turned = DVec3::new(
            away.x * cosine - away.z * sine,
            away.y,
            away.x * sine + away.z * cosine,
        );
        let frame = desk.view_frame();
        let places = [handle, axes.origin + turned].map(|place| frame.project(place).unwrap());
        desk.drag(places[0], places[1]);
        let (after, changed) = placed(&desk);
        let change = (after.heading_degrees - now.heading_degrees + 180.0).rem_euclid(360.0);
        assert!((change - 180.0 - degrees).abs() < 0.3, "{change}");
        assert_eq!(changed.tracks.len(), crossing.tracks.len());
        assert!(farthest(&desk) < 0.06, "{}", farthest(&desk));
    }
    let (turned, _) = placed(&desk);
    desk.key(Key::R, Modifiers::NONE);
    let (after, _) = placed(&desk);
    let change = (after.heading_degrees - turned.heading_degrees).rem_euclid(360.0);
    assert!((change - 15.0).abs() < 0.01, "{change}");
    assert!(farthest(&desk) < 0.06);
    for _ in 0..3 {
        desk.key(Key::Z, Modifiers::COMMAND);
    }
    assert_eq!(placed(&desk).1, crossing);

    // In the 3D view, an arrow raises one end of the road, which stays raised when the road turns.
    desk.editor.view.viewpoint.set_tilted(true, None);
    desk.frame(Vec::new());
    let axes = StructureAxes::of(&object, |_| 0.0);
    let (_, place) = road_parts(object.structure.as_ref().unwrap())[1];
    let foot = desk.view_frame().project(axes.world(place)).unwrap();
    let arrow = foot - vec2(0.0, 40.0);
    desk.drag(arrow, arrow - vec2(0.0, 25.0));
    let (_, raised) = placed(&desk);
    let up = raised.road_ends[1][0] - crossing.road_ends[1][0];
    assert!(up > 0.8, "{up}");
    assert_eq!(raised.road_ends[0], crossing.road_ends[0]);
    desk.key(Key::R, Modifiers::NONE);
    let (_, turned) = placed(&desk);
    let kept = turned.road_ends[1][0] - turned.road_ends[0][0];
    assert!(kept > 0.5 * up, "{kept}");
}

#[test]
fn ctrl_places_a_road_bridge_away_from_the_line() {
    let folders = TemporaryFolders::new("free bridge");
    let mut desk = Desk::new(&folders);
    let survey = Arc::clone(desk.editor.survey());
    let (_, segment) = survey
        .track
        .segments()
        .max_by(|first, second| first.1.length().total_cmp(&second.1.length()))
        .unwrap();
    let pose = segment.pose_at(segment.length() / 2.0);
    desk.editor.view.choose_mode(Mode::Scenery);
    // Farther than any track is looked for.
    let side = DVec3::Y.cross(pose.forward()).normalize();
    desk.editor.view.viewpoint.centre = pose.position + side * 150.0;
    desk.editor.view.viewpoint.set_scale(0.1);
    while desk.editor.found_structures().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let bridges = |desk: &Desk| {
        let objects = desk.editor.content().scenery.objects.iter();
        let bridges = objects.filter_map(|object| match object.structure.as_deref() {
            Some(Structure::Bridge(bridge)) => Some((object.model.clone(), bridge.clone())),
            _ => None,
        });
        bridges.collect::<Vec<_>>()
    };
    desk.key(Key::S, Modifiers::NONE);
    desk.click(MIDDLE);
    assert!(bridges(&desk).is_empty());

    desk.modifiers = Modifiers::COMMAND;
    desk.click(MIDDLE);
    desk.modifiers = Modifiers::NONE;
    let placed = bridges(&desk);
    let [(model, bridge)] = &placed[..] else {
        panic!("expected one bridge, got {}", placed.len());
    };
    assert!(bridge.is_away_from_line);
    // The wires of the line go down under the models that end with road_bridge.
    assert!(model.ends_with("_other_bridge"), "{model}");
    let problems = desk.editor.find_problems();
    assert!(
        problems
            .iter()
            .all(|problem| !problem.text.contains("wires"))
    );
}

fn structure_handles_of(desk: &Desk, id: SceneryId, handle: StructureHandle) -> DVec3 {
    let objects = &desk.editor.content().scenery.objects;
    let object = objects.iter().find(|object| object.id == id).unwrap();
    let axes = StructureAxes::of(object, |_| 0.0);
    let all = handles(object.structure.as_ref().unwrap());
    let place = all.iter().find(|(known, _)| *known == handle).unwrap().1;
    axes.world(place)
}
