use railer_sim::format::scenery::{ObjectHeight, SceneryId};
use railer_sim::format::track::{SegmentId, StructureKind};

use super::test_support::{TemporaryFolders, sample_content};
use super::*;

fn saved_editor(folders: &TemporaryFolders) -> Editor {
    let content = sample_content("Test");
    let texts = RouteTexts::new(&content, &Workspace::default()).unwrap();
    storage::save(folders, &texts, &mut KnownFiles::none(), false).unwrap();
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
        "{}\n{}\n{}",
        serde_json::to_string(&*content.route).unwrap(),
        serde_json::to_string(&*content.track).unwrap(),
        serde_json::to_string(&*content.scenery).unwrap()
    )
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

/// Both ends of everything attached to the track, in the world.
fn attached_ends(editor: &Editor) -> Vec<(&'static str, DVec3)> {
    let RouteContent { track, scenery, .. } = editor.content();
    let TrackFile {
        speed_limits,
        platforms,
        structures,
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
    limits
        .chain(platforms)
        .chain(structures)
        .chain(catenary)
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
