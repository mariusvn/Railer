//! The editor in the control API. A whole route can be laid out and tested by script.

use glam::DVec2;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::RunningGame;
use crate::control::commands::{
    Command, CommandInput, CommandOutput, CommandResult, ControlError, parse_body, refused,
};
use railer_editor::elements::{ElementId, Pointer};
use railer_editor::import::{ImportJob, ImportPlan};
use railer_editor::layers::{ROUTE_LAYERS, found_text};
use railer_editor::problems::{Problem, Severity};
use railer_editor::survey::plan;
use railer_editor::test_drive::TestDriveRequest;
use railer_editor::workspace::{ImportRequest, LayerDisplay};
use railer_editor::{ApplyRequest, Editor, NewRoute};

pub static EDITOR_COMMANDS: &[Command] = &[
    Command {
        method: "POST",
        path: "/editor/open",
        query_parameters: &[],
        description: "Opens a route in the editor. Imported data is read again from this computer. Fields: route (folder of content/routes), and to create it, new: name, and if needed central_position ([latitude, longitude], set by the first import otherwise), utc_offset_hours, has_summer_time. Nothing is written before /editor/save.",
        example_arguments: r#"-d '{"route":"frontignan_sete","new":{"name":"Frontignan - Sète","utc_offset_hours":1,"has_summer_time":true}}'"#,
        handler: open,
    },
    Command {
        method: "GET",
        path: "/editor",
        query_parameters: &[],
        description: "State of the editor: route, unsaved changes, names of the next undo and redo, selection, layers, import, number of problems, work to recover, files changed by another program.",
        example_arguments: "",
        handler: describe,
    },
    Command {
        method: "GET",
        path: "/editor/content",
        query_parameters: &["part"],
        description: "The content being edited, with the fields of the files: ?part=route, track, scenery or yard.",
        example_arguments: "-G -d part=track",
        handler: describe_content,
    },
    Command {
        method: "POST",
        path: "/editor/apply",
        query_parameters: &["wait"],
        description: "Changes the route, and waits for the track to be drawn again, unless ?wait=false, which feels like the mouse. Fields: commands (applied together: all or none, in one undo step), and if needed name (of that step) and gesture (the same number during a whole drag: each request then replaces the previous one). Distances are in metres from the start of the segment, positions are [east, north]. Commands: rename_route (name), lay_from_sources (line), draw_track (points), add_parallel_track (segment, spacing), insert_switch (segment, distance, is_forward, side: Left or Right, turnout_radius, length), swap_switch_branches (node), cut_segment (segment, distance), join_segments (first, second), move_track_point (segment, distance, position), set_arc_radius (segment, element, radius), set_transition_length (segment, element, length), set_gradient (segment, start_distance, end_distance, per_mille), set_cant (segment, points: distance and millimetres), set_speed_limit (segment, start_distance, end_distance, kilometres_per_hour or null), set_structure (segment, start_distance, end_distance, kind: Bridge, Tunnel or null), add_platform (segment, start_distance, end_distance, side, station, track, height), change_platform (platform, and the fields to change: is_furnished false removes the lamp posts, benches and signs), add_signal (kind: Block, ProtectedStop or Shunting, segment, distance, direction: Forward or Backward along the segment, mount: Left, Right or Above as its driver sees it, and if needed name and shows_reduced_speed), change_signal (signal, and the fields to change: shows_reduced_speed 0 removes its lamps), add_sign (kind: {\"SpeedAnnounced\":90}, {\"SpeedStarts\":90}, ZoneStarts, ZoneEnds, StopBoard or {\"Plate\":\"G\"}, segment, distance, direction, mount), change_sign (sign, and the fields to change), set_earthworks (earthworks: slope_degrees, shoulder, ballast), add_object (model, position, height: {\"AboveGround\":{\"metres\":0}} or Absolute, heading_degrees), change_object (object, and the fields to change), move_object_to_footprint (object), import_buildings, import_vegetation, import_signals (adds those that are not there yet), add_building (footprint, height), change_building (building, footprint, height), add_vegetation (outline, plants, plants_per_hectare), change_vegetation (area, and the fields to change), add_catenary (segment, start_distance, end_distance, masts: concrete or steel_portal), change_catenary (catenary, start_distance, end_distance, masts), add_terrain_layer (name, shape, effects, and if needed group), change_terrain_layer (layer, and the fields to change: name, is_visible, shape, effects, the last two replaced whole), move_terrain_layers (layers, before: layer they go just above, at the bottom without it, group: their group afterwards, none when null), group_terrain_layers (layers, name), ungroup_terrain_layers (group), change_terrain_group (group, name, is_visible), copy_terrain_layers (layers, offset: [east, north] in metres), add_siding (segment, start_distance, end_distance, usage: wagons, depot or kept_clear, site: name of the yard, that of the nearest yard or station when missing), change_siding (siding, and the fields to change: start_distance, end_distance, usage, name), build_yard (segment, distance of the first switch, is_forward: whether it goes towards the end of the segment, side seen from the first switch, track_count, length of the shortest track, is_open_at_both_ends, usage, site), add_standing_train (train of content/consists, siding, distance from its start or the first free place when missing, is_backward), change_standing_train (index in the file, and the fields to change: train, distance, is_forward), delete_standing_train (index), delete (elements, as in the selection: terrain_group takes its layers with it). Terrain layers are listed from the top, which wins. shape: {\"rectangle\":{\"centre\":[0,0],\"width\":20,\"length\":30,\"heading_degrees\":0}}, ellipse with the same fields, {\"polygon\":{\"points\":[[0,0],[9,0],[9,9]],\"is_curved\":false}} or {\"path\":{\"points\":[{\"position\":[0,0],\"height\":12,\"width_share\":1}]}} (height: the ground when missing). effects: a list of {kind, size, fade, fade_shape: smooth or straight, unevenness_percent, strength_percent, is_enabled}. size is the whole width along a path, and the metres added around any other shape (negative to stay inside); fade is in metres beyond it. kind: {\"height\":{\"change\":{\"raise_by\":{\"metres\":2}}, {\"flatten_at\":{\"height\":50}} or \"follow_path\" (paths only), \"earth\":fill_and_dig, only_fill or only_dig, \"over_track\":false (true: applied after the earthworks of the track, except under the ballast)}}, {\"paint\":{\"material\":dry_grass, garrigue_soil, limestone, sand, salt_marsh, field_soil, gravel, asphalt, old_asphalt, concrete_slabs or paving_stones,\"covers_roads\":false}} or {\"clear\":{\"kinds\":[grass, plants, buildings, objects, roads]}}. A path levelled over 4 m and cleared over 5 m: {\"command\":\"add_terrain_layer\",\"name\":\"Lane\",\"shape\":{\"path\":{\"points\":[{\"position\":[0,0]},{\"position\":[40,10]}]}},\"effects\":[{\"size\":4,\"fade\":2,\"kind\":{\"height\":{\"change\":\"follow_path\"}}},{\"size\":5,\"kind\":{\"clear\":{\"kinds\":[\"grass\",\"plants\"]}}}]}.",
        example_arguments: r#"-d '{"commands":[{"command":"cut_segment","segment":1,"distance":120}]}'"#,
        handler: apply,
    },
    Command {
        method: "POST",
        path: "/editor/undo",
        query_parameters: &["wait"],
        description: "Undoes the last change.",
        example_arguments: "-X POST",
        handler: undo,
    },
    Command {
        method: "POST",
        path: "/editor/redo",
        query_parameters: &["wait"],
        description: "Does again what was undone.",
        example_arguments: "-X POST",
        handler: redo,
    },
    Command {
        method: "POST",
        path: "/editor/save",
        query_parameters: &[],
        description: "Saves the route. Refused when another program changed its files, unless overwrite is true.",
        example_arguments: r#"-d '{"overwrite":false}'"#,
        handler: save,
    },
    Command {
        method: "POST",
        path: "/editor/recover",
        query_parameters: &[],
        description: "Answers the offer to recover the unsaved work of an earlier session. Fields: accept (true or false, which deletes it).",
        example_arguments: r#"-d '{"accept":true}'"#,
        handler: recover,
    },
    Command {
        method: "POST",
        path: "/editor/close",
        query_parameters: &[],
        description: "Goes back to the launcher. Refused with unsaved changes, unless discard is true.",
        example_arguments: r#"-d '{"discard":false}'"#,
        handler: close,
    },
    Command {
        method: "POST",
        path: "/editor/select",
        query_parameters: &[],
        description: "Changes the selection. One field: elements (a list of {\"segment\":1}, {\"layout_element\":{\"segment\":1,\"index\":0}}, profile_element and handle in the same way, {\"node\":1}, {\"platform\":1}, {\"siding\":1}, {\"signal\":1}, {\"sign\":1}, {\"structure\":0}, {\"scenery\":1} (terrain layers included), {\"terrain_group\":1}, {\"source_feature\":{\"source\":\"osm_railway\",\"feature\":\"way/1\"}}), or inside (corners [[east, north], ...] of a shape: what is entirely in it).",
        example_arguments: r#"-d '{"elements":[{"segment":1}]}'"#,
        handler: select,
    },
    Command {
        method: "POST",
        path: "/editor/pick",
        query_parameters: &[],
        description: "What is under the pointer, the best choice first, without selecting it. One field: plan (position [east, north], radius_metres) or ray (origin and direction in world axes, radius_degrees).",
        example_arguments: r#"-d '{"plan":{"position":[0,150],"radius_metres":5}}'"#,
        handler: pick,
    },
    Command {
        method: "POST",
        path: "/editor/layer",
        query_parameters: &[],
        description: "Shows, hides or fades a layer: track, terrain, scenery, signs (with the signals), kilometre_points, terrain_layers, or the id of an imported source. Hidden layers cannot be picked. Fields, all needed: layer, is_visible, opacity_percent.",
        example_arguments: r#"-d '{"layer":"osm_railway","is_visible":true,"opacity_percent":80}'"#,
        handler: display_layer,
    },
    Command {
        method: "POST",
        path: "/editor/import/plan",
        query_parameters: &[],
        description: "Prepares an import and lists the servers it would contact, with the size expected from each. Nothing is sent. Fields: source_file (of content/sources), first_point and second_point ([latitude, longitude]), and if needed margin_metres (features around the two points, 1000), corridor_metres (ground and photos of medium detail on each side of the track, 1000: the finest ones stop at 300), horizon_metres (distant terrain and water, 15000) and sources (ids, all of them otherwise). To replace the terrain, ask for the ground, the distant ground and the water together.",
        example_arguments: r#"-d '{"source_file":"france","first_point":[43.44488,3.75896],"second_point":[43.4128,3.69661],"margin_metres":1000}'"#,
        handler: plan_import,
    },
    Command {
        method: "POST",
        path: "/editor/import/confirm",
        query_parameters: &[],
        description: "Starts the last planned import: the servers of the plan are now contacted. Field: plan (its number).",
        example_arguments: r#"-d '{"plan":1}'"#,
        handler: confirm_import,
    },
    Command {
        method: "GET",
        path: "/editor/import",
        query_parameters: &[],
        description: "Progress and result of the import, source by source, with the features that were skipped.",
        example_arguments: "",
        handler: describe_import,
    },
    Command {
        method: "POST",
        path: "/editor/import/cancel",
        query_parameters: &[],
        description: "Stops the import. Finished sources are kept.",
        example_arguments: "-X POST",
        handler: cancel_import,
    },
    Command {
        method: "GET",
        path: "/editor/problems",
        query_parameters: &[],
        description: "What is probably wrong in the route as it is now, errors first. A fix is a command for /editor/apply.",
        example_arguments: "",
        handler: describe_problems,
    },
    Command {
        method: "POST",
        path: "/editor/test",
        query_parameters: &[],
        description: "Drives on the route as it is now, saved or not. Fields: train (file of content/consists), start ({\"platform\":1} or {\"track\":{\"segment\":1,\"distance\":200}}, the place of the front of the train), and if needed is_forward (towards the end of the segment, true by default) and destination (platform).",
        example_arguments: r#"-d '{"train":"z27500_4_cars","start":{"platform":1},"destination":4}'"#,
        handler: start_test,
    },
    Command {
        method: "POST",
        path: "/editor/test/stop",
        query_parameters: &[],
        description: "Back to the editor, with the same camera and the same selection.",
        example_arguments: "-X POST",
        handler: stop_test,
    },
];

pub fn edited(game: &mut RunningGame) -> Result<&mut Editor, ControlError> {
    let editor = game.state.editor.as_mut();
    let editor = editor.ok_or_else(|| {
        ControlError::new(400, "no route is being edited: open one with /editor/open")
    })?;
    editor.update();
    Ok(editor)
}

/// The scene is updated too, so that a screenshot shows the result even without a new frame.
fn editor_reply(game: &mut RunningGame) -> CommandResult {
    editor_reply_after(game, true)
}

/// `is_waiting` for the track near the view to be drawn again.
fn editor_reply_after(game: &mut RunningGame, is_waiting: bool) -> CommandResult {
    game.state.draw_editor(is_waiting, &mut game.renderer);
    game.state.update_view(std::time::Duration::ZERO);
    let description = describe_editor(edited(game)?);
    Ok(CommandOutput::Json(json!({ "editor": description })))
}

fn describe_editor(editor: &Editor) -> Value {
    let content = editor.content();
    let error_count = editor
        .problems()
        .iter()
        .filter(|problem| problem.severity == Severity::Error)
        .count();
    let changed_files = editor.changed_files().unwrap_or_else(|error| {
        log::warn!("{error:#}");
        Vec::new()
    });
    json!({
        "route": editor.folder,
        "name": content.route.name,
        "is_saved": editor.is_saved(),
        "undo": editor.undo_name(),
        "redo": editor.redo_name(),
        "selection": editor.selection(),
        "segments": content.track.segments.len(),
        "track_length": content.track.segments.iter().map(|segment| segment.length()).sum::<f64>(),
        "platforms": content.track.platforms.len(),
        "sidings": content.yard.sidings.len(),
        "standing_trains": content.yard.standing_trains.len(),
        "signals": content.track.signals.len(),
        "signs": content.track.signs.len(),
        "objects": content.scenery.objects.len(),
        "buildings": content.scenery.buildings.len(),
        "vegetation": content.scenery.vegetation.len(),
        "terrain_layers": content.scenery.terrain_layers.len(),
        "terrain_groups": content.scenery.terrain_groups.len(),
        "missing_warning": editor.missing_warning(),
        "problems": { "errors": error_count, "warnings": editor.problems().len() - error_count },
        "layers": describe_layers(editor),
        "is_importing": editor.is_importing(),
        "is_loading_terrain": editor.is_loading_terrain(),
        "is_loading_buildings": editor.is_busy(),
        "is_testing": editor.is_testing(),
        "work_to_recover_age_seconds": editor.recovery_age().map(|age| age.as_secs()),
        "files_changed_on_disk": changed_files,
    })
}

fn describe_layers(editor: &Editor) -> Value {
    let route_layers = ROUTE_LAYERS
        .iter()
        .map(|id| json!({ "id": id, "display": editor.display(id) }));
    let sources = editor.layers().iter().map(|(id, layer)| {
        json!({
            "id": id,
            "display": editor.display(id),
            "name": layer.source.name,
            "found": found_text(&layer.data),
            "licence": layer.source.licence,
            "attribution": layer.source.attribution,
        })
    });
    route_layers.chain(sources).collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenRequest {
    route: String,
    #[serde(default)]
    new: Option<NewRoute>,
}

fn open(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let OpenRequest { route, new } = parse_body(input)?;
    game.state
        .open_editor(&route, new, &mut game.renderer)
        .map_err(refused)?;
    editor_reply(game)
}

fn describe(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    // Reading the state must not hold back the next image.
    editor_reply_after(game, false)
}

fn describe_content(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let content = edited(game)?.content();
    let part = input.query.first().map(|(_, value)| value.as_str());
    Ok(CommandOutput::Json(match part {
        Some("route") => json!(*content.route),
        Some("track") => json!(*content.track),
        Some("scenery") => json!(*content.scenery),
        Some("yard") => json!(*content.yard),
        _ => {
            return Err(ControlError::new(
                400,
                "part: expected route, track, scenery or yard",
            ));
        }
    }))
}

fn is_waiting(input: &CommandInput) -> Result<bool, ControlError> {
    match input.query.first().map(|(_, value)| value.as_str()) {
        None | Some("true") => Ok(true),
        Some("false") => Ok(false),
        Some(_) => Err(ControlError::new(400, "wait: expected true or false")),
    }
}

fn apply(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ApplyRequest = parse_body(input)?;
    let outcome = edited(game)?.apply(&request).map_err(refused)?;
    let CommandOutput::Json(mut reply) = editor_reply_after(game, is_waiting(input)?)? else {
        unreachable!("the state of the editor is always JSON");
    };
    reply["outcome"] = json!(outcome);
    Ok(CommandOutput::Json(reply))
}

fn undo(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    edited(game)?.undo().map_err(refused)?;
    editor_reply_after(game, is_waiting(input)?)
}

fn redo(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    edited(game)?.redo().map_err(refused)?;
    editor_reply_after(game, is_waiting(input)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveRequest {
    #[serde(default)]
    overwrite: bool,
}

fn save(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: SaveRequest = parse_body(input)?;
    edited(game)?.save(request.overwrite).map_err(refused)?;
    editor_reply(game)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoverRequest {
    accept: bool,
}

fn recover(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: RecoverRequest = parse_body(input)?;
    edited(game)?.recover(request.accept).map_err(refused)?;
    editor_reply(game)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CloseRequest {
    #[serde(default)]
    discard: bool,
}

fn close(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: CloseRequest = parse_body(input)?;
    game.state
        .close_editor(request.discard, &mut game.renderer)
        .map_err(refused)?;
    Ok(CommandOutput::Json(json!({ "editor": null })))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum SelectRequest {
    Elements(Vec<ElementId>),
    Inside(Vec<[f64; 2]>),
}

fn select(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: SelectRequest = parse_body(input)?;
    let editor = edited(game)?;
    let elements = match request {
        SelectRequest::Elements(elements) => elements,
        SelectRequest::Inside(corners) => editor.elements_inside(&corners),
    };
    editor.select(elements).map_err(refused)?;
    editor_reply(game)
}

fn pick(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let pointer: Pointer = parse_body(input)?;
    let hits = edited(game)?.pick(pointer);
    Ok(CommandOutput::Json(json!({ "hits": hits })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerRequest {
    layer: String,
    is_visible: bool,
    opacity_percent: u8,
}

fn display_layer(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: LayerRequest = parse_body(input)?;
    let display = LayerDisplay {
        is_visible: request.is_visible,
        opacity_percent: request.opacity_percent,
    };
    edited(game)?
        .display_layer(&request.layer, display)
        .map_err(refused)?;
    editor_reply(game)
}

fn plan_import(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ImportRequest = parse_body(input)?;
    let plan = edited(game)?.plan_import(request).map_err(refused)?;
    Ok(CommandOutput::Json(json!({ "plan": describe_plan(plan) })))
}

fn describe_plan(plan: &ImportPlan) -> Value {
    let (terrain_size, detailed_size) = plan.terrain_size();
    let hosts: Vec<Value> = plan
        .hosts()
        .into_iter()
        .map(|(host, megabytes)| json!({ "host": host, "estimated_megabytes": megabytes }))
        .collect();
    let sources: Vec<Value> = plan
        .sources
        .iter()
        .map(|planned| {
            json!({
                "id": planned.source.id,
                "name": planned.source.name,
                "host": planned.host,
                "licence": planned.source.licence,
                "attribution": planned.source.attribution,
                "estimated_megabytes": planned.estimated_megabytes,
                "is_on_disk": planned.is_on_disk,
            })
        })
        .collect();
    json!({
        "number": plan.number,
        "area": {
            "width": plan.area.width(),
            "height": plan.area.height(),
        },
        "terrain_square_kilometres": terrain_size,
        "detailed_square_kilometres": detailed_size,
        "hosts_to_contact": hosts,
        "sources": sources,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfirmRequest {
    plan: u32,
}

fn confirm_import(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ConfirmRequest = parse_body(input)?;
    edited(game)?
        .confirm_import(request.plan)
        .map_err(refused)?;
    describe_import(input, game)
}

fn cancel_import(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    edited(game)?.cancel_import().map_err(refused)?;
    describe_import(input, game)
}

fn describe_import(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let editor = edited(game)?;
    let describe_job = |job: &ImportJob| {
        json!({
            "is_finished": job.is_finished,
            "is_cancelled": job.is_cancelled(),
            "is_offline": job.is_offline,
            "sources": job.sources,
            "errors": job.errors,
        })
    };
    let import = editor.import_job().map(describe_job);
    Ok(CommandOutput::Json(json!({ "import": import })))
}

fn describe_problems(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let problems: Vec<Value> = edited(game)?
        .find_problems()
        .iter()
        .map(describe_problem)
        .collect();
    Ok(CommandOutput::Json(json!({ "problems": problems })))
}

fn describe_problem(problem: &Problem) -> Value {
    let position: DVec2 = plan(problem.position);
    json!({
        "severity": problem.severity,
        "text": problem.text,
        "position": position,
        "height": problem.position.y,
        "kilometre_point": problem.kilometre_point,
        "element": problem.element,
        "fix": problem.fix,
    })
}

fn start_test(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: TestDriveRequest = parse_body(input)?;
    edited(game)?;
    game.state
        .start_test_drive(&request, &mut game.renderer)
        .map_err(refused)?;
    editor_reply(game)
}

fn stop_test(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    game.state.stop_test_drive().map_err(refused)?;
    editor_reply(game)
}
