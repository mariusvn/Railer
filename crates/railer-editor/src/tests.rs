use std::collections::BTreeSet;

use glam::DVec2;
use railer_import::{
    Area, Building, ElevationGrid, ImportedFeatures, PlantedArea, Source, SourceFile,
};
use railer_sim::format::read_file;
use railer_sim::format::scenery::{GeneratedBuilding, ObjectHeight, SceneryId, VegetationArea};
use railer_sim::format::signalling::SignallingFile;
use railer_sim::format::terrain_layers::{TerrainBox, TerrainGroupId, TerrainShape};
use railer_sim::format::track::{
    NodeId, SegmentId, Side, SignKind, SignalId, SignalKind, SignalMount, StructureKind,
    TravelDirection,
};

use railer_sim::format::vehicle::VehicleFile;
use railer_sim::format::yard::{SidingId, StandingTrainEntry};
use railer_sim::yard_ways::sidings_out_of_reach;

use super::layers::{Layer, LayerData};
use super::saved_ground::SavedGround;
use super::signals::{Block, BlockEnd};
use super::test_support::{TemporaryFolders, sample_content};
use super::yards::SidingUse;
use super::*;
use railer_scenery::terrain::{NaturalTile, TileCoordinates};

fn saved_editor(folders: &TemporaryFolders) -> Editor {
    let content = sample_content("Test");
    let files = RouteFiles::new(&content, &Workspace::default()).unwrap();
    storage::save(folders, &files, &mut KnownFiles::none(), false).unwrap();
    open(folders)
}

fn open(folders: &TemporaryFolders) -> Editor {
    Editor::open_in("test", RouteFolders::clone(folders), None).unwrap()
}

fn request(commands: Vec<EditCommand>) -> ApplyRequest {
    ApplyRequest {
        commands,
        name: None,
        gesture: None,
    }
}

/// The whole content, exactly as it would be saved.
fn text(editor: &Editor) -> String {
    let content = editor.content();
    format!(
        "{}\n{}\n{}\n{}",
        serde_json::to_string(&*content.yard).unwrap(),
        serde_json::to_string(&*content.route).unwrap(),
        serde_json::to_string(&*content.track).unwrap(),
        serde_json::to_string(&*content.scenery).unwrap()
    )
}

fn content_of_game(vehicles: &[&str]) -> Vec<VehicleFile> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/vehicles");
    let read = |name: &&str| read_file(&folder.join(name).join("vehicle.ron")).unwrap();
    vehicles.iter().map(read).collect()
}

/// The same sequence at every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % limit
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.below(1_000_000) as f64 / 1e6
    }
}

/// Some of them are refused.
fn random_command(dice: &mut Dice) -> EditCommand {
    let segment = SegmentId(dice.below(6) as u32 + 1);
    let start_distance = dice.between(0.0, 250.0);
    let end_distance = start_distance + dice.between(-10.0, 100.0);
    match dice.below(8) {
        0 => EditCommand::RenameRoute {
            name: format!("Route {}", dice.below(1000)),
        },
        1 => EditCommand::CutSegment {
            segment,
            distance: start_distance,
        },
        2 => EditCommand::SetSpeedLimit {
            segment,
            start_distance,
            end_distance,
            kilometres_per_hour: (dice.below(3) > 0).then(|| dice.between(30.0, 160.0)),
        },
        3 => EditCommand::SetStructure {
            segment,
            start_distance,
            end_distance,
            kind: (dice.below(3) > 0).then_some(StructureKind::Bridge),
        },
        4 => EditCommand::AddObject {
            model: "structures/lamp_post".to_owned(),
            position: [dice.between(-100.0, 100.0), dice.between(0.0, 900.0)],
            height: ObjectHeight::AboveGround { metres: 0.0 },
            heading_degrees: dice.between(0.0, 360.0),
        },
        5 => EditCommand::ChangeBuilding {
            building: SceneryId(2),
            footprint: None,
            height: Some(dice.between(-1.0, 20.0)),
        },
        6 => EditCommand::AddParallelTrack {
            segment,
            spacing: dice.between(-5.0, 5.0),
        },
        _ => EditCommand::Delete {
            elements: vec![if dice.below(4) == 0 {
                ElementId::Segment(segment)
            } else {
                ElementId::Scenery(SceneryId(dice.below(12) as u32))
            }],
        },
    }
}

#[test]
fn undo_and_redo_give_every_state_back() {
    let folders = TemporaryFolders::new("undo");
    let mut editor = saved_editor(&folders);
    let mut dice = Dice(7);
    let mut states = vec![text(&editor)];
    let mut refused_count = 0;
    while states.len() < 60 {
        let before = text(&editor);
        match editor.apply(&request(vec![random_command(&mut dice)])) {
            Ok(_) => states.push(text(&editor)),
            Err(_) => {
                refused_count += 1;
                assert_eq!(text(&editor), before);
            }
        }
        assert!(refused_count < 1000, "nothing is accepted any more");
    }
    assert!(refused_count > 0);

    let mut place = states.len() - 1;
    for _ in 0..500 {
        // Goes back more often than not, to reach the first state.
        if dice.below(5) < 3 {
            assert_eq!(editor.undo().is_ok(), place > 0);
            place = place.saturating_sub(1);
        } else {
            assert_eq!(editor.redo().is_ok(), place + 1 < states.len());
            place = (place + 1).min(states.len() - 1);
        }
        assert_eq!(text(&editor), states[place]);
        assert_eq!(editor.is_saved(), place == 0);
    }
}

#[test]
fn a_saved_route_is_read_again_identically() {
    let folders = TemporaryFolders::new("reload");
    let mut editor = saved_editor(&folders);
    let mut dice = Dice(3);
    let mut change_count = 0;
    while change_count < 30 {
        let command = random_command(&mut dice);
        change_count += usize::from(editor.apply(&request(vec![command])).is_ok());
    }
    let display = LayerDisplay {
        is_visible: false,
        opacity_percent: 40,
    };
    editor.display_layer("terrain", display).unwrap();
    assert!(!editor.is_saved());
    editor.save(false).unwrap();
    assert!(editor.is_saved());

    let reopened = open(&folders);
    assert_eq!(text(&reopened), text(&editor));
    assert_eq!(reopened.workspace.display("terrain"), display);
    assert!(reopened.is_saved() && reopened.recovery.is_none());
}

#[test]
fn a_refused_command_undoes_the_ones_before_it() {
    let folders = TemporaryFolders::new("refused");
    let mut editor = saved_editor(&folders);
    let before = text(&editor);
    let rename = EditCommand::RenameRoute {
        name: "Other".to_owned(),
    };
    let faulty = EditCommand::CutSegment {
        segment: SegmentId(99),
        distance: 10.0,
    };
    let error = editor.apply(&request(vec![rename, faulty])).unwrap_err();
    assert!(format!("{error:#}").contains("command 2"), "{error:#}");
    assert_eq!(text(&editor), before);
    assert!(editor.is_saved() && editor.undo().is_err());
}

#[test]
fn a_drag_is_one_step() {
    let folders = TemporaryFolders::new("drag");
    let mut editor = saved_editor(&folders);
    let before = text(&editor);
    let mut drag = |east: f64, gesture: u64| {
        editor
            .apply(&ApplyRequest {
                commands: vec![EditCommand::ChangeObject {
                    object: SceneryId(1),
                    model: None,
                    position: Some([east, 0.0]),
                    height: None,
                    heading_degrees: None,
                    is_always_shown: None,
                }],
                name: Some("Object moved".to_owned()),
                gesture: Some(gesture),
            })
            .unwrap();
    };
    for east in [10.0, 11.0, 12.0] {
        drag(east, 1);
    }
    drag(50.0, 2);
    assert_eq!(editor.undo().unwrap(), "Object moved");
    assert_eq!(editor.content().scenery.objects[0].position, [12.0, 0.0]);
    editor.undo().unwrap();
    assert_eq!(text(&editor), before);
}

/// Both ends of everything attached to the track, in the world. For signals and signs: where they
/// stand, and one metre further for the trains that obey them.
fn attached_ends(editor: &Editor) -> Vec<(&'static str, DVec3)> {
    let RouteContent { track, scenery, .. } = editor.content();
    let TrackFile {
        speed_limits,
        platforms,
        structures,
        signals,
        signs,
        ..
    } = track.as_ref();
    let limits = speed_limits.iter().map(|limit| {
        (
            "speed limit",
            limit.segment,
            [limit.start_distance, limit.end_distance],
        )
    });
    let platforms = platforms.iter().map(|platform| {
        (
            "platform",
            platform.segment,
            [platform.start_distance, platform.end_distance],
        )
    });
    let structures = structures.iter().map(|structure| {
        (
            "structure",
            structure.segment,
            [structure.start_distance, structure.end_distance],
        )
    });
    let catenary = scenery.catenary.iter().map(|range| {
        (
            "catenary",
            range.segment,
            [range.start_distance, range.end_distance],
        )
    });
    let ahead = |distance: f64, direction: TravelDirection| match direction {
        TravelDirection::Forward => [distance, distance + 1.0],
        TravelDirection::Backward => [distance, distance - 1.0],
    };
    let signals = signals.iter().map(|signal| {
        (
            "signal",
            signal.segment,
            ahead(signal.distance, signal.direction),
        )
    });
    let signs = signs
        .iter()
        .map(|sign| ("sign", sign.segment, ahead(sign.distance, sign.direction)));
    limits
        .chain(platforms)
        .chain(structures)
        .chain(catenary)
        .chain(signals)
        .chain(signs)
        .flat_map(|(kind, segment, distances)| {
            distances.map(|distance| {
                (
                    kind,
                    editor.survey.pose(segment, distance).unwrap().position,
                )
            })
        })
        .collect()
}

#[test]
fn cutting_and_joining_moves_nothing_attached() {
    let folders = TemporaryFolders::new("cut");
    let mut editor = saved_editor(&folders);
    editor
        .apply(&request(vec![EditCommand::SetStructure {
            segment: SegmentId(1),
            start_distance: 100.0,
            end_distance: 200.0,
            kind: Some(StructureKind::Bridge),
        }]))
        .unwrap();
    let before = attached_ends(&editor);
    let cut = |distance: f64| EditCommand::CutSegment {
        segment: SegmentId(1),
        distance,
    };
    // Through the platform, the bridge and the catenary.
    let outcome = editor.apply(&request(vec![cut(150.0)])).unwrap();
    let after = attached_ends(&editor);
    assert_eq!(after.len(), before.len() + 6);
    for (kind, position) in &before {
        let nearest = after
            .iter()
            .filter(|(other_kind, _)| other_kind == kind)
            .map(|(_, other)| other.distance(*position))
            .fold(f64::INFINITY, f64::min);
        assert!(nearest < 0.001, "{kind} moved by {nearest} m");
    }

    let [ElementId::Segment(second)] = outcome.created[..] else {
        panic!("expected one new segment, got {:?}", outcome.created);
    };
    editor
        .apply(&request(vec![EditCommand::JoinSegments {
            first: SegmentId(1),
            second,
        }]))
        .unwrap();
    let joined = attached_ends(&editor);
    assert_eq!(joined.len(), before.len());
    for (kind, position) in &before {
        assert!(
            joined
                .iter()
                .any(|(other_kind, other)| other_kind == kind && other.distance(*position) < 0.001),
            "{kind}"
        );
    }
}

#[test]
fn signals_and_signs_are_placed_changed_and_undone() {
    let folders = TemporaryFolders::new("signals");
    let mut editor = saved_editor(&folders);
    let before = text(&editor);
    let problems = |editor: &mut Editor| -> Vec<String> {
        let found = editor.find_problems().iter();
        found
            .filter(|problem| {
                ["protects", "announced", "same place"]
                    .iter()
                    .any(|words| problem.text.contains(words))
            })
            .map(|problem| problem.text.clone())
            .collect()
    };
    let block = |editor: &Editor, id: SignalId| {
        let rules =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/signalling/france.ron");
        let rules: SignallingFile = read_file(&rules).unwrap();
        Block::new(&editor.content().track, id, rules).unwrap()
    };
    // Trains that come back from the end of the route meet a switch without any signal before it.
    assert_eq!(
        problems(&mut editor),
        [
            "No signal protects switch 3 towards the start of segment 4",
            "60 km/h announced on segment 1, but starts nowhere after it",
        ]
    );
    assert_eq!(block(&editor, SignalId(1)).end, BlockEnd::TrackEnd);

    // Segment 5 is laid backwards: its start is the end of the route.
    let place = |distance: f64, direction: TravelDirection| EditCommand::AddSignal {
        name: " C2 ".to_owned(),
        kind: SignalKind::ProtectedStop,
        segment: SegmentId(5),
        distance,
        direction,
        mount: SignalMount::Left,
        shows_reduced_speed: Some(30),
    };
    let outcome = editor
        .apply(&request(vec![
            place(400.0, TravelDirection::Forward),
            place(400.0, TravelDirection::Backward),
            EditCommand::AddSign {
                kind: SignKind::ZoneStarts,
                segment: SegmentId(1),
                distance: 20.0,
                direction: TravelDirection::Backward,
                mount: SignalMount::Left,
            },
        ]))
        .unwrap();
    let [
        ElementId::Signal(facing),
        ElementId::Signal(leaving),
        ElementId::Sign(sign),
    ] = outcome.created[..]
    else {
        panic!("expected 2 signals and a sign, got {:?}", outcome.created);
    };
    assert!(problems(&mut editor).is_empty());
    assert_eq!(editor.content().track.signals[1].name, "C2");
    let found = block(&editor, SignalId(1));
    assert_eq!(found.end, BlockEnd::Signal(leaving));
    assert_eq!(found.switches, [NodeId(2), NodeId(3)]);
    assert_eq!(found.stretches[3], (SegmentId(5), 500.0, 400.0));
    assert!((found.length - 1279.7015).abs() < 0.001, "{}", found.length);
    assert_eq!(block(&editor, facing).end, BlockEnd::TrackEnd);

    let placed = text(&editor);
    editor
        .apply(&request(vec![
            EditCommand::ChangeSignal {
                signal: facing,
                name: None,
                kind: Some(SignalKind::Block),
                distance: Some(100.0),
                direction: None,
                mount: Some(SignalMount::Above),
                shows_reduced_speed: Some(0),
            },
            EditCommand::ChangeSign {
                sign,
                kind: Some(SignKind::Plate("G".to_owned())),
                distance: None,
                direction: None,
                mount: None,
            },
        ]))
        .unwrap();
    let changed = &editor.content().track.signals[1];
    assert_eq!(changed.mount, SignalMount::Above);
    assert_eq!(changed.shows_reduced_speed, None);
    // The signal protects no switch any more, and the plate starts no speed.
    assert_eq!(problems(&mut editor).len(), 2);
    editor.undo().unwrap();
    assert_eq!(text(&editor), placed);

    let elements = vec![
        ElementId::Signal(facing),
        ElementId::Signal(leaving),
        ElementId::Sign(sign),
    ];
    editor.select(elements.clone()).unwrap();
    editor
        .apply(&request(vec![EditCommand::Delete { elements }]))
        .unwrap();
    assert!(editor.selection.is_empty());
    assert_eq!(text(&editor), before);
}

/// As if they had been downloaded. The numbers are the identifiers and the places.
fn show_buildings(editor: &mut Editor, numbers: &[u32]) {
    let buildings = numbers
        .iter()
        .map(|number| {
            let corner = DVec2::new(500.123_456, 40.0 * f64::from(*number));
            Building {
                identifier: format!("BATIMENT{number}"),
                footprint: [(0.0, 0.0), (10.0, 0.0), (10.0, 20.0), (0.0, 20.0)]
                    .map(|offset| corner + DVec2::from(offset))
                    .to_vec(),
                holes: Vec::new(),
                height: Some(6.4),
                name: None,
                usage: Some("Résidentiel".to_owned()),
            }
        })
        .collect();
    let features = ImportedFeatures {
        buildings,
        ..ImportedFeatures::default()
    };
    show_features(editor, "ign_buildings", features);
}

/// The numbers are the identifiers, and the kilometres to the east.
fn show_vegetation(editor: &mut Editor, numbers: &[u32]) {
    let source = source_of_france("ign_vegetation");
    let vegetation = numbers
        .iter()
        .map(|number| {
            let square = |size: f64| {
                [(-size, -size), (size, -size), (size, size), (-size, size)]
                    .map(|offset| {
                        DVec2::new(1_000.123_456 * f64::from(*number), 0.0) + DVec2::from(offset)
                    })
                    .to_vec()
            };
            PlantedArea {
                identifier: format!("ZONEVEGE{number}"),
                outline: square(50.0),
                holes: vec![square(10.0)],
                planting: source.vegetation["Vigne"].clone(),
            }
        })
        .collect();
    let features = ImportedFeatures {
        vegetation,
        ..ImportedFeatures::default()
    };
    show_features(editor, "ign_vegetation", features);
}

fn source_of_france(id: &str) -> Source {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/sources/france.ron");
    let sources = read_file::<SourceFile>(&path).unwrap().sources;
    sources.into_iter().find(|source| source.id == id).unwrap()
}

fn show_features(editor: &mut Editor, source: &str, features: ImportedFeatures) {
    editor.layers.area = Some(Area {
        west: -10_000.0,
        south: -10_000.0,
        east: 10_000.0,
        north: 10_000.0,
    });
    editor.layers.insert(Arc::new(Layer {
        source: source_of_france(source),
        data: LayerData::Features(Box::new(features)),
    }));
}

#[test]
fn the_most_detailed_ground_wins_and_the_other_fills_its_holes() {
    let grid = |west: f64, spacing: f64, height: f32| ElevationGrid {
        west,
        north: 500.0,
        spacing,
        columns: 11,
        rows: 11,
        heights: vec![height; 121],
    };
    let mut layers = Layers::default();
    for (source, grids) in [
        (
            "ign_lidar_ground",
            vec![grid(-1500.0, 100.0, 1.0), grid(-500.0, 100.0, f32::NAN)],
        ),
        ("ign_rge_alti", vec![grid(-2500.0, 500.0, 2.0)]),
    ] {
        layers.insert(Arc::new(Layer {
            source: source_of_france(source),
            data: LayerData::Elevation(grids),
        }));
    }
    let height = |east: f64, north: f64| layers.ground_height(DVec2::new(east, north));
    assert_eq!(height(-1200.0, 200.0), Some(1.0));
    assert_eq!(height(-700.0, -300.0), Some(1.0));
    assert_eq!(height(0.0, 0.0), Some(2.0));
    assert_eq!(height(2400.0, -4400.0), Some(2.0));
    assert_eq!(height(2600.0, 0.0), None);

    // Outside the last import, the terrain of the route answers once it is loaded.
    let saved_ground = Arc::new(SavedGround::default());
    layers.follow_saved_ground(&saved_ground);
    let height = |east: f64, north: f64| layers.ground_height(DVec2::new(east, north));
    let loaded = TileCoordinates { east: 2, south: 0 };
    saved_ground.insert(loaded, NaturalTile::flat(3.0));
    assert_eq!(height(2600.0, -100.0), Some(3.0));
    assert_eq!(height(2400.0, -400.0), Some(2.0));
    assert_eq!(height(3600.0, -100.0), None);
    assert_eq!(saved_ground.arrived_since(0), BTreeSet::from([loaded]));
    assert!(saved_ground.arrived_since(1).is_empty());
    let elsewhere = layers.without_saved_ground();
    assert_eq!(elsewhere.ground_height(DVec2::new(2600.0, -100.0)), None);
}

fn building_of(editor: &Editor, number: u32) -> Option<&GeneratedBuilding> {
    let feature = format!("BATIMENT{number}");
    let buildings = &editor.content().scenery.buildings;
    buildings
        .iter()
        .find(|building| {
            building
                .source
                .as_ref()
                .is_some_and(|source| source.feature == feature)
        })
        .map(|building| &**building)
}

#[test]
fn imported_buildings_survive_edits_saves_and_other_imports() {
    let folders = TemporaryFolders::new("imported_buildings");
    let mut editor = saved_editor(&folders);
    show_buildings(&mut editor, &[2, 3, 4, 5]);
    let import = || request(vec![EditCommand::ImportBuildings {}]);
    editor.apply(&import()).unwrap();
    let id = |editor: &Editor, number| building_of(editor, number).unwrap().id;
    let (edited, deleted, untouched) = (id(&editor, 2), id(&editor, 3), id(&editor, 4));
    let imported = text(&editor);
    editor
        .apply(&request(vec![
            EditCommand::ChangeBuilding {
                building: edited,
                footprint: None,
                height: Some(12.0),
            },
            EditCommand::Delete {
                elements: vec![ElementId::Scenery(deleted)],
            },
        ]))
        .unwrap();
    let changed = text(&editor);
    editor.undo().unwrap();
    assert_eq!(text(&editor), imported);
    editor.redo().unwrap();
    editor.save(false).unwrap();

    let mut reopened = open(&folders);
    assert_eq!(text(&reopened), changed);
    assert!(reopened.is_saved() && reopened.missing_warning().is_none());
    // The source lost a building and has a new one.
    show_buildings(&mut reopened, &[2, 3, 4, 6]);
    reopened.apply(&import()).unwrap();
    assert_eq!(building_of(&reopened, 2).unwrap().height, 12.0);
    assert!(building_of(&reopened, 3).is_none() && building_of(&reopened, 5).is_none());
    assert_eq!(id(&reopened, 4), untouched);
    assert!(building_of(&reopened, 6).is_some());
}

#[test]
fn imported_vegetation_survives_edits_saves_and_other_imports() {
    let folders = TemporaryFolders::new("imported_vegetation");
    let mut editor = saved_editor(&folders);
    let import = || request(vec![EditCommand::ImportVegetation {}]);
    let area_of = |editor: &Editor, number: u32| -> Option<Arc<VegetationArea>> {
        let feature = format!("ZONEVEGE{number}");
        let mut areas = editor.content().scenery.vegetation.iter();
        areas
            .find(|area| {
                let source = area.source.as_ref();
                source.is_some_and(|source| source.feature == feature)
            })
            .cloned()
    };
    // The last one is too far from the track to be seen.
    show_vegetation(&mut editor, &[1, 2, 3, 4, 9]);
    editor.apply(&import()).unwrap();
    assert!(area_of(&editor, 9).is_none());
    assert_eq!(area_of(&editor, 1).unwrap().holes.len(), 1);
    let untouched = area_of(&editor, 3).unwrap().id;
    let imported = text(&editor);
    editor
        .apply(&request(vec![
            EditCommand::ChangeVegetation {
                area: area_of(&editor, 1).unwrap().id,
                outline: None,
                plants: None,
                plants_per_hectare: Some(3000.0),
            },
            EditCommand::Delete {
                elements: vec![ElementId::Scenery(area_of(&editor, 2).unwrap().id)],
            },
        ]))
        .unwrap();
    let changed = text(&editor);
    editor.undo().unwrap();
    assert_eq!(text(&editor), imported);
    editor.redo().unwrap();
    editor.save(false).unwrap();
    let scenery = std::fs::read_to_string(folders.route.join("scenery.ron")).unwrap();
    assert!(scenery.contains("ZONEVEGE1") && !scenery.contains("ZONEVEGE3"));

    let mut reopened = open(&folders);
    assert_eq!(text(&reopened), changed);
    show_vegetation(&mut reopened, &[1, 2, 3, 5]);
    reopened.apply(&import()).unwrap();
    assert_eq!(area_of(&reopened, 1).unwrap().plants_per_hectare, 3000.0);
    assert!(area_of(&reopened, 2).is_none() && area_of(&reopened, 4).is_none());
    assert_eq!(area_of(&reopened, 3).unwrap().id, untouched);
    assert!(area_of(&reopened, 5).is_some());
    // The one drawn by hand.
    assert_eq!(reopened.content().scenery.vegetation.len(), 4);
}

#[test]
fn buildings_make_room_for_models_and_for_the_track() {
    let folders = TemporaryFolders::new("conflicts");
    let mut editor = saved_editor(&folders);
    show_buildings(&mut editor, &[2, 3]);
    // It is turned: the model is as long as the building once it lies along it.
    let model = "structures/sete_station";
    editor
        .problem_finder
        .set_model_box(model, [-10.0, 0.0, -5.0], [10.0, 8.0, 5.0]);
    let pose = editor.survey.pose(SegmentId(1), 60.0).unwrap();
    let forward = plan(pose.forward());
    let corner = |along: f64, across: f64| {
        (plan(pose.position) + forward * along + forward.perp() * across).to_array()
    };
    editor
        .apply(&request(vec![
            EditCommand::ImportBuildings {},
            EditCommand::AddObject {
                model: model.to_owned(),
                position: [505.0, 90.0],
                height: ObjectHeight::AboveGround { metres: 0.0 },
                heading_degrees: 90.0,
            },
            EditCommand::AddBuilding {
                footprint: vec![
                    corner(0.0, -1.0),
                    corner(20.0, -1.0),
                    corner(20.0, 14.0),
                    corner(0.0, 14.0),
                ],
                height: 5.0,
            },
        ]))
        .unwrap();
    let replaced = building_of(&editor, 2).unwrap().id;
    let conflicts = |editor: &mut Editor| -> Vec<EditCommand> {
        let problems = editor.find_problems().iter();
        problems
            .filter(|problem| {
                problem.text.contains("where this model is") || problem.text.contains("Building on")
            })
            .map(|problem| problem.fix.clone().unwrap().command)
            .collect()
    };
    let fixes = conflicts(&mut editor);
    assert_eq!(fixes.len(), 2, "{fixes:?}");
    editor.apply(&request(fixes)).unwrap();
    assert!(conflicts(&mut editor).is_empty());
    let scenery = &editor.content().scenery;
    assert!(scenery.ids().all(|id| id != replaced));
    assert!(building_of(&editor, 3).is_some());
    let trimmed = scenery.buildings.iter().find(|building| building.is_edited);
    assert!(trimmed.unwrap().source.is_none());
}

/// Names from the top, each followed by its group. The file must be valid: groups stay together.
fn terrain_list(editor: &Editor) -> Vec<(String, Option<u32>)> {
    let scenery = &editor.content().scenery;
    scenery.validate().unwrap();
    let layers = scenery.terrain_layers.iter();
    layers
        .map(|layer| (layer.name.clone(), layer.group.map(|group| group.0)))
        .collect()
}

#[test]
fn terrain_layers_are_grouped_moved_copied_and_deleted() {
    let folders = TemporaryFolders::new("terrain_layers");
    let mut editor = saved_editor(&folders);
    let before = text(&editor);
    let add = |name: &str| EditCommand::AddTerrainLayer {
        name: name.to_owned(),
        shape: TerrainShape::Rectangle(TerrainBox {
            centre: [0.0, 0.0],
            width: 10.0,
            length: 10.0,
            heading_degrees: 0.0,
        }),
        effects: Vec::new(),
        group: None,
    };
    let outcome = editor
        .apply(&request(vec![add("C"), add("B"), add("A")]))
        .unwrap();
    let [
        ElementId::Scenery(c),
        ElementId::Scenery(b),
        ElementId::Scenery(a),
    ] = outcome.created[..]
    else {
        panic!("{:?}", outcome.created);
    };
    let list = |names: &[(&str, Option<u32>)]| -> Vec<(String, Option<u32>)> {
        let names = names.iter();
        names
            .map(|&(name, group)| (name.to_owned(), group))
            .collect()
    };
    assert_eq!(
        terrain_list(&editor),
        list(&[("A", None), ("B", None), ("C", None)])
    );

    editor
        .apply(&request(vec![EditCommand::GroupTerrainLayers {
            layers: vec![c, a],
            name: "Pair".to_owned(),
        }]))
        .unwrap();
    assert_eq!(
        terrain_list(&editor),
        list(&[("A", Some(1)), ("C", Some(1)), ("B", None)])
    );

    // Into the middle of the group: it stays above it instead.
    let move_b = |before: Option<SceneryId>, group: Option<TerrainGroupId>| {
        request(vec![EditCommand::MoveTerrainLayers {
            layers: vec![b],
            before,
            group,
        }])
    };
    editor.apply(&move_b(Some(c), None)).unwrap();
    assert_eq!(
        terrain_list(&editor),
        list(&[("B", None), ("A", Some(1)), ("C", Some(1))])
    );
    editor
        .apply(&move_b(Some(c), Some(TerrainGroupId(1))))
        .unwrap();
    assert_eq!(
        terrain_list(&editor),
        list(&[("A", Some(1)), ("B", Some(1)), ("C", Some(1))])
    );
    editor.apply(&move_b(None, None)).unwrap();
    assert_eq!(
        terrain_list(&editor),
        list(&[("A", Some(1)), ("C", Some(1)), ("B", None)])
    );

    let outcome = editor
        .apply(&request(vec![EditCommand::CopyTerrainLayers {
            layers: vec![a, c],
            offset: [5.0, 0.0],
        }]))
        .unwrap();
    assert_eq!(
        outcome.created,
        [ElementId::TerrainGroup(TerrainGroupId(2))]
    );
    assert_eq!(
        terrain_list(&editor),
        list(&[
            ("A", Some(2)),
            ("C", Some(2)),
            ("A", Some(1)),
            ("C", Some(1)),
            ("B", None)
        ])
    );
    assert_eq!(editor.content().scenery.terrain_groups[1].name, "Pair 2");

    editor
        .apply(&request(vec![EditCommand::Delete {
            elements: outcome.created,
        }]))
        .unwrap();
    assert_eq!(
        terrain_list(&editor),
        list(&[("A", Some(1)), ("C", Some(1)), ("B", None)])
    );
    assert_eq!(editor.content().scenery.terrain_groups.len(), 1);

    while editor.undo().is_ok() {}
    assert_eq!(text(&editor), before);
}

/// The ends of the sidings and the middle of the trains that stand on them, in the world.
fn yard_places(editor: &Editor) -> Vec<DVec3> {
    let yard = &editor.content().yard;
    let pose = |segment, distance| editor.survey.pose(segment, distance).unwrap().position;
    let ends = yard.sidings.iter().flat_map(|siding| {
        [siding.start_distance, siding.end_distance].map(|end| pose(siding.segment, end))
    });
    let trains = yard.standing_trains.iter().map(|entry| {
        let mut sidings = yard.sidings.iter();
        let siding = sidings.find(|one| one.id == entry.siding).unwrap();
        pose(siding.segment, siding.start_distance + entry.distance)
    });
    ends.chain(trains).collect()
}

#[test]
fn a_yard_is_built_and_follows_its_track() {
    let folders = TemporaryFolders::new("yard");
    let mut editor = saved_editor(&folders);
    editor
        .apply(&request(vec![EditCommand::DrawTrack {
            points: vec![[500.0, 0.0], [500.0, 1500.0]],
        }]))
        .unwrap();
    let line = editor.content().track.segments.last().unwrap();
    let (line, line_length) = (line.id, line.length());
    let empty = text(&editor);
    let track_faults = |editor: &mut Editor| -> Vec<String> {
        let texts = editor.find_problems().iter().map(|one| one.text.clone());
        texts
            .filter(|text| text.contains("connected") || text.contains("No signal protects"))
            .collect()
    };
    // Those of the test route itself.
    let known_faults = track_faults(&mut editor);
    for (is_forward, is_open_at_both_ends) in
        [(true, true), (false, true), (true, false), (false, false)]
    {
        let outcome = editor
            .apply(&request(vec![EditCommand::BuildYard {
                segment: line,
                distance: if is_forward {
                    100.0
                } else {
                    line_length - 100.0
                },
                is_forward,
                side: Side::Right,
                track_count: 4,
                length: 150.0,
                is_open_at_both_ends,
                usage: SidingUse::Wagons,
                site: Some("Nîmes".to_owned()),
            }]))
            .unwrap();
        assert_eq!(outcome.created.len(), 4);
        let content = editor.content();
        let sidings = &content.yard.sidings;
        assert_eq!(sidings[3].name, "Nîmes A4");
        assert_eq!(sidings[0].is_kept_clear, is_open_at_both_ends);
        assert!(
            (sidings[3].length() - 150.0).abs() < 1.0,
            "{}",
            sidings[3].length()
        );
        let side = if is_forward { 1.0 } else { -1.0 };
        // The last one is the exit, on the line itself.
        assert_eq!(sidings[4].name, "Nîmes exit");
        for (index, siding) in sidings[..4].iter().enumerate() {
            for distance in [siding.start_distance, siding.end_distance] {
                let place = editor
                    .survey
                    .pose(siding.segment, distance)
                    .unwrap()
                    .position;
                let beside = (place.x - 500.0) * side;
                assert!((beside - 5.0 * (index + 1) as f64).abs() < 0.01, "{beside}");
            }
        }
        assert_eq!(track_faults(&mut editor), known_faults);
        // By turning back on the line, in the exit that comes with the yard.
        let vehicles = content_of_game(&["bb63500", "eaos_wagon", "eaos_wagon"]);
        let files: Vec<&VehicleFile> = vehicles.iter().collect();
        let track = Track::new(&editor.content().track).unwrap();
        let apart = sidings_out_of_reach(track, &editor.content().yard, &files).unwrap();
        assert!(apart.is_empty(), "{apart:?}");
        editor.undo().unwrap();
        assert_eq!(text(&editor), empty);
    }

    let siding = EditCommand::AddSiding {
        segment: line,
        start_distance: 200.0,
        end_distance: 600.0,
        usage: SidingUse::Depot,
        site: None,
    };
    editor.apply(&request(vec![siding])).unwrap();
    // Tests run outside the folder of the game, where no train can be read.
    let train = EditCommand::AddStandingTrain {
        train: "missing".to_owned(),
        siding: SidingId(1),
        distance: Some(300.0),
        is_backward: false,
    };
    assert!(editor.apply(&request(vec![train])).is_err());
    editor
        .document
        .change("Train", None, |content| {
            let yard = Arc::make_mut(&mut content.yard);
            yard.standing_trains.push(StandingTrainEntry {
                train: "missing".to_owned(),
                siding: SidingId(1),
                distance: 300.0,
                is_forward: true,
            });
            Ok(())
        })
        .unwrap();
    let before = yard_places(&editor);
    editor
        .apply(&request(vec![EditCommand::CutSegment {
            segment: line,
            distance: 450.0,
        }]))
        .unwrap();
    let yard = Arc::clone(&editor.content().yard);
    assert_eq!(yard.sidings.len(), 2);
    assert_ne!(yard.sidings[0].name, yard.sidings[1].name);
    assert_eq!(yard.standing_trains[0].siding, yard.sidings[1].id);
    let after = yard_places(&editor);
    for (old, new) in [(0, 0), (1, 3), (2, 4)] {
        assert!(before[old].distance(after[new]) < 0.02);
    }

    editor.save(false).unwrap();
    let saved = text(&editor);
    drop(editor);
    assert_eq!(text(&open(&folders)), saved);

    // The comments of the author stay while the yards do not change.
    let yard_path = folders.route.join("yard.ron");
    let commented = format!("// Mine.\n{}", std::fs::read_to_string(&yard_path).unwrap());
    std::fs::write(&yard_path, &commented).unwrap();
    let mut editor = open(&folders);
    editor
        .apply(&request(vec![EditCommand::RenameRoute {
            name: "Other".to_owned(),
        }]))
        .unwrap();
    editor.save(false).unwrap();
    assert_eq!(std::fs::read_to_string(&yard_path).unwrap(), commented);
}

#[test]
fn a_yard_is_not_laid_on_another_track() {
    let folders = TemporaryFolders::new("double_track");
    let mut editor = saved_editor(&folders);
    for east in [504.0, 500.0] {
        let points = vec![[east, 0.0], [east, 1500.0]];
        editor
            .apply(&request(vec![EditCommand::DrawTrack { points }]))
            .unwrap();
    }
    let line = editor.content().track.segments.last().unwrap().id;
    let mut build = |side: Side| {
        editor.apply(&request(vec![EditCommand::BuildYard {
            segment: line,
            distance: 100.0,
            is_forward: true,
            side,
            track_count: 2,
            length: 100.0,
            is_open_at_both_ends: false,
            usage: SidingUse::Depot,
            site: None,
        }]))
    };
    let refusal = format!("{:#}", build(Side::Right).unwrap_err());
    assert!(refusal.contains("another track"), "{refusal}");
    build(Side::Left).unwrap();
}

/// Trains turn back farther when there is a platform just before the yard.
#[test]
fn the_exit_of_a_yard_is_clear_of_platforms() {
    let folders = TemporaryFolders::new("exit");
    let mut editor = saved_editor(&folders);
    let points = vec![[500.0, 0.0], [500.0, 1500.0]];
    editor
        .apply(&request(vec![EditCommand::DrawTrack { points }]))
        .unwrap();
    let line = editor.content().track.segments.last().unwrap().id;
    let build = |editor: &mut Editor| {
        let yard = EditCommand::BuildYard {
            segment: line,
            distance: 600.0,
            is_forward: true,
            side: Side::Right,
            track_count: 2,
            length: 100.0,
            is_open_at_both_ends: false,
            usage: SidingUse::Depot,
            site: Some("Sète".to_owned()),
        };
        editor.apply(&request(vec![yard])).unwrap();
        let exit = editor.content().yard.sidings.last().unwrap().clone();
        assert_eq!(
            (exit.name.as_str(), exit.is_kept_clear),
            ("Sète exit", true)
        );
        (exit.start_distance, exit.end_distance)
    };
    assert_eq!(build(&mut editor), (450.0, 590.0));
    editor.undo().unwrap();

    let command = EditCommand::AddPlatform {
        segment: line,
        start_distance: 400.0,
        end_distance: 580.0,
        side: Side::Left,
        station: "Sète".to_owned(),
        track: "1".to_owned(),
        height: 0.55,
    };
    editor.apply(&request(vec![command])).unwrap();
    let (start, end) = build(&mut editor);
    assert!(end <= 400.0 && end - start > 130.0, "{start} {end}");
}
