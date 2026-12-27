//! The commands of the control API. To add one, write its handler and add a line to `COMMANDS`.

use std::ops::RangeInclusive;

use glam::DVec3;
use serde_json::{Map, Value, json};

use crate::app::GameState;
use crate::renderer::{
    ActiveProfile, GPU_BUDGET_MILLISECONDS, PASSES, PROFILE_VALUES, Renderer, Screenshot, WhenOff,
    list_profiles,
};
use crate::scene::Camera;
use crate::simulation::{Simulation, TrainRequest};

const FIELD_OF_VIEW_DEGREES: RangeInclusive<f64> = 5.0..=120.0;
const MAXIMUM_STEP_COUNT: u64 = 100_000;
const MINIMISED_WINDOW_SCREENSHOT_SIZE: (u32, u32) = (1280, 720);

pub struct Command {
    pub method: &'static str,
    pub path: &'static str,
    pub query_parameters: &'static [&'static str],
    pub description: &'static str,
    /// What follows the address in the curl example.
    pub example_arguments: &'static str,
    /// Runs on the main thread, between two frames.
    pub handler: fn(&CommandInput, &mut GameState, &mut Renderer) -> CommandResult,
}

pub struct CommandInput {
    pub port: u16,
    pub query: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub enum CommandOutput {
    Json(Value),
    Image(Screenshot),
}

#[derive(Debug)]
pub struct ControlError {
    pub status: u16,
    pub message: String,
}

impl ControlError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

pub type CommandResult = Result<CommandOutput, ControlError>;

pub static COMMANDS: &[Command] = &[
    Command {
        method: "GET",
        path: "/",
        query_parameters: &[],
        description: "List of commands.",
        example_arguments: "",
        handler: list_commands,
    },
    Command {
        method: "GET",
        path: "/state",
        query_parameters: &[],
        description: "Camera, frame time, window, graphics adapter, rendering (GPU time of each pass in the window, profile, options, reload errors), loaded models and placed instances.",
        example_arguments: "",
        handler: describe_state,
    },
    Command {
        method: "GET",
        path: "/screenshot",
        query_parameters: &["width", "height", "interface"],
        description: "PNG image rendered offscreen, at the window size unless ?width=1920&height=1080 is given (quote the address in a shell). The interface is left out unless ?interface=true is given.",
        example_arguments: "-o view.png",
        handler: take_screenshot,
    },
    Command {
        method: "POST",
        path: "/camera",
        query_parameters: &[],
        description: "Moves the camera. Fields, at least one: position and target ([x, y, z] in metres: X east, Y up, Z south), vertical_field_of_view_degrees. Without a target, the direction is kept.",
        example_arguments: r#"-d '{"position":[0,3,20],"target":[0,1,0]}'"#,
        handler: move_camera,
    },
    Command {
        method: "POST",
        path: "/train",
        query_parameters: &[],
        description: "Replaces the train. Fields, all needed: vehicles (names, from the front), segments (numbers it goes through, in order), front_distance (metres from the entrance of the first segment), speed_kilometres_per_hour.",
        example_arguments: r#"-d '{"vehicles":["eaos_wagon"],"segments":[1,2,4],"front_distance":100,"speed_kilometres_per_hour":50}'"#,
        handler: place_train,
    },
    Command {
        method: "POST",
        path: "/time",
        query_parameters: &[],
        description: "Controls simulated time. Fields, at least one: paused (true or false), steps (advances at once by this many steps of 10 ms, at most 100000).",
        example_arguments: r#"-d '{"paused":true,"steps":600}'"#,
        handler: control_time,
    },
    Command {
        method: "POST",
        path: "/passes",
        query_parameters: &[],
        description: "Switches rendering passes on or off. Fields, at least one: the names listed under rendering.passes in /state, except those that cannot be switched off (true or false).",
        example_arguments: r#"-d '{"tone_mapping":false}'"#,
        handler: switch_passes,
    },
    Command {
        method: "POST",
        path: "/profile",
        query_parameters: &[],
        description: "Changes the rendering profile. Fields, at least one: name (loads this profile again from its file), then exposure_ev100, sun_illuminance_lux and sky_illuminance_lux (numbers, not saved).",
        example_arguments: r#"-d '{"name":"outside","exposure_ev100":13}'"#,
        handler: change_profile,
    },
    Command {
        method: "POST",
        path: "/display",
        query_parameters: &[],
        description: "Shows or hides debugging aids. Fields, at least one: ground_grid, debug_panel and material_test (true or false; the test is a row of white spheres that must be invisible).",
        example_arguments: r#"-d '{"ground_grid":true}'"#,
        handler: change_display,
    },
    Command {
        method: "POST",
        path: "/quit",
        query_parameters: &[],
        description: "Closes the game.",
        example_arguments: "-X POST",
        handler: quit,
    },
];

fn list_commands(
    input: &CommandInput,
    _state: &mut GameState,
    _renderer: &mut Renderer,
) -> CommandResult {
    let commands: Vec<Value> = COMMANDS
        .iter()
        .map(|command| {
            let example = format!(
                "curl localhost:{}{} {}",
                input.port, command.path, command.example_arguments
            );
            json!({
                "method": command.method,
                "path": command.path,
                "description": command.description,
                "example": example.trim_end(),
            })
        })
        .collect();
    Ok(CommandOutput::Json(json!({ "commands": commands })))
}

fn describe_state(
    _input: &CommandInput,
    state: &mut GameState,
    renderer: &mut Renderer,
) -> CommandResult {
    let (window_width, window_height) = renderer.window_size();
    Ok(CommandOutput::Json(json!({
        "camera": describe_camera(&state.scene.camera),
        "frame_time_ms": state.frame_time.as_secs_f64() * 1000.0,
        "window": { "width": window_width, "height": window_height },
        "adapter": renderer.adapter_name(),
        "rendering": describe_rendering(state, renderer),
        "simulation": describe_simulation(&state.simulation),
        "models": renderer.models().collect::<Vec<_>>(),
        "instances": state.scene.instances,
    })))
}

fn describe_simulation(simulation: &Simulation) -> Value {
    let trains: Vec<Value> = simulation
        .world
        .trains
        .iter()
        .map(|(id, train)| {
            let front = &train.vehicles[0];
            let (position, _) = train
                .path
                .locate(&simulation.world.track, front.front_distance);
            json!({
                "id": id.0,
                "speed_kilometres_per_hour": front.speed * 3.6,
                "front_distance": front.front_distance,
                "path_length": train.path.length(),
                "segment": position.segment.0,
                "segment_distance": position.distance,
            })
        })
        .collect();
    json!({ "paused": simulation.is_paused, "trains": trains })
}

fn place_train(
    input: &CommandInput,
    state: &mut GameState,
    renderer: &mut Renderer,
) -> CommandResult {
    let request: TrainRequest = serde_json::from_slice(&input.body)
        .map_err(|error| ControlError::new(400, format!("body: {error}")))?;
    state
        .simulation
        .place_train(&request, renderer)
        .map_err(|error| ControlError::new(400, format!("{error:#}")))?;
    Ok(simulation_reply(state))
}

fn control_time(
    input: &CommandInput,
    state: &mut GameState,
    _renderer: &mut Renderer,
) -> CommandResult {
    let fields = parse_fields(&input.body, &["paused", "steps"])?;
    let is_paused = fields
        .get("paused")
        .map(|value| parse_boolean("paused", value))
        .transpose()?;
    let step_count = fields
        .get("steps")
        .map(|value| {
            value
                .as_u64()
                .filter(|count| *count <= MAXIMUM_STEP_COUNT)
                .ok_or_else(|| {
                    ControlError::new(
                        400,
                        format!(
                            "steps: expected a whole number up to {MAXIMUM_STEP_COUNT}, got {value}"
                        ),
                    )
                })
        })
        .transpose()?;
    if let Some(is_paused) = is_paused {
        state.simulation.is_paused = is_paused;
    }
    state.simulation.run_steps(step_count.unwrap_or(0) as u32);
    Ok(simulation_reply(state))
}

/// The scene is updated too, so that a screenshot shows the result even without a new frame.
fn simulation_reply(state: &mut GameState) -> CommandOutput {
    state.scene.instances = state.simulation.model_instances();
    CommandOutput::Json(json!({ "simulation": describe_simulation(&state.simulation) }))
}

fn describe_rendering(state: &GameState, renderer: &Renderer) -> Value {
    json!({
        "can_measure_passes": renderer.can_measure_passes(),
        "gpu_budget_ms": GPU_BUDGET_MILLISECONDS,
        "passes": describe_passes(renderer),
        "profile": describe_profile(renderer),
        "available_profiles": list_profiles(),
        "display": describe_display(state, renderer),
        "reload_errors": renderer.reload_errors().collect::<Vec<_>>(),
    })
}

fn describe_passes(renderer: &Renderer) -> Value {
    renderer
        .passes()
        .map(|pass| {
            json!({
                "name": pass.description.name,
                "is_on": pass.is_on,
                "gpu_time_ms": pass.gpu_milliseconds,
            })
        })
        .collect()
}

fn describe_profile(renderer: &Renderer) -> Value {
    let mut description = Map::new();
    description.insert("name".to_owned(), json!(renderer.profile.name));
    for value in &PROFILE_VALUES {
        let number = value.get(renderer.profile.values);
        description.insert(value.name.to_owned(), json!(number));
    }
    Value::Object(description)
}

fn describe_display(state: &GameState, renderer: &Renderer) -> Value {
    json!({
        "ground_grid": renderer.is_ground_grid_shown,
        "debug_panel": state.interface.is_debug_panel_open,
        "material_test": renderer.is_material_test_shown,
    })
}

fn describe_camera(camera: &Camera) -> Value {
    json!({
        "position": camera.position,
        "forward": camera.forward(),
        "yaw_degrees": camera.yaw.to_degrees(),
        "pitch_degrees": camera.pitch.to_degrees(),
        "vertical_field_of_view_degrees": camera.vertical_field_of_view.to_degrees(),
    })
}

fn take_screenshot(
    input: &CommandInput,
    state: &mut GameState,
    renderer: &mut Renderer,
) -> CommandResult {
    let (default_width, default_height) = match renderer.window_size() {
        (0, _) | (_, 0) => MINIMISED_WINDOW_SCREENSHOT_SIZE,
        window_size => window_size,
    };
    let width = pixel_count(input, "width")?.unwrap_or(default_width);
    let height = pixel_count(input, "height")?.unwrap_or(default_height);
    let interface = is_interface_included(input)?.then(|| {
        state
            .interface
            .run_for_screenshot(width, height, state.frame_time, renderer)
    });
    renderer
        .take_screenshot(&state.scene, width, height, interface)
        .map(CommandOutput::Image)
        .map_err(|error| {
            // When the size is ours, the caller did nothing wrong.
            let is_size_given = input.query.iter().any(|(name, _)| name != "interface");
            let status = if is_size_given { 400 } else { 500 };
            ControlError::new(
                status,
                format!("cannot render at width {width}, height {height}: {error:#}"),
            )
        })
}

fn pixel_count(input: &CommandInput, name: &str) -> Result<Option<u32>, ControlError> {
    let Some((_, value)) = input
        .query
        .iter()
        .find(|(parameter_name, _)| parameter_name == name)
    else {
        return Ok(None);
    };
    value.parse().map(Some).map_err(|_| {
        ControlError::new(
            400,
            format!("{name}: expected a whole number of pixels, got \"{value}\""),
        )
    })
}

fn is_interface_included(input: &CommandInput) -> Result<bool, ControlError> {
    let parameter = input.query.iter().find(|(name, _)| name == "interface");
    match parameter.map(|(_, value)| value.as_str()) {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(value) => Err(ControlError::new(
            400,
            format!("interface: expected true or false, got \"{value}\""),
        )),
    }
}

fn move_camera(
    input: &CommandInput,
    state: &mut GameState,
    _renderer: &mut Renderer,
) -> CommandResult {
    state.scene.camera = changed_camera(state.scene.camera, &input.body)?;
    Ok(CommandOutput::Json(
        json!({ "camera": describe_camera(&state.scene.camera) }),
    ))
}

/// The fields of a JSON object, at least one, all among the expected names.
fn parse_fields(body: &[u8], expected_names: &[&str]) -> Result<Map<String, Value>, ControlError> {
    let expected = expected_names.join(", ");
    let fields: Map<String, Value> = serde_json::from_slice(body).map_err(|error| {
        ControlError::new(
            400,
            format!("body: expected a JSON object with at least one of {expected}: {error}"),
        )
    })?;
    if fields.is_empty() {
        return Err(ControlError::new(
            400,
            format!("body: expected at least one of {expected}"),
        ));
    }
    for name in fields.keys() {
        if !expected_names.contains(&name.as_str()) {
            return Err(ControlError::new(
                400,
                format!("unknown field {name}, expected: {expected}"),
            ));
        }
    }
    Ok(fields)
}

fn parse_boolean(name: &str, value: &Value) -> Result<bool, ControlError> {
    value.as_bool().ok_or_else(|| {
        ControlError::new(400, format!("{name}: expected true or false, got {value}"))
    })
}

fn switch_passes(
    input: &CommandInput,
    _state: &mut GameState,
    renderer: &mut Renderer,
) -> CommandResult {
    let switchable_passes: Vec<_> = PASSES
        .iter()
        .filter(|pass| pass.when_off != WhenOff::Unavailable)
        .collect();
    let names: Vec<&str> = switchable_passes.iter().map(|pass| pass.name).collect();
    let fields = parse_fields(&input.body, &names)?;
    let mut changes = Vec::new();
    for pass in switchable_passes {
        if let Some(value) = fields.get(pass.name) {
            changes.push((pass, parse_boolean(pass.name, value)?));
        }
    }
    for (pass, is_on) in changes {
        renderer.switch_pass(pass, is_on);
    }
    Ok(CommandOutput::Json(
        json!({ "passes": describe_passes(renderer) }),
    ))
}

fn change_profile(
    input: &CommandInput,
    _state: &mut GameState,
    renderer: &mut Renderer,
) -> CommandResult {
    let mut names = vec!["name"];
    names.extend(PROFILE_VALUES.iter().map(|value| value.name));
    let fields = parse_fields(&input.body, &names)?;

    let refused = |error: anyhow::Error| ControlError::new(400, format!("{error:#}"));
    let mut profile = match fields.get("name") {
        None => renderer.profile.clone(),
        Some(Value::String(name)) => ActiveProfile::load(name).map_err(refused)?,
        Some(value) => {
            return Err(ControlError::new(
                400,
                format!("name: expected the name of a profile, got {value}"),
            ));
        }
    };
    for value in &PROFILE_VALUES {
        let Some(field) = fields.get(value.name) else {
            continue;
        };
        let number = field.as_f64().ok_or_else(|| {
            ControlError::new(
                400,
                format!("{}: expected a number, got {field}", value.name),
            )
        })?;
        value.set(&mut profile.values, number).map_err(refused)?;
    }
    renderer.profile = profile;
    Ok(CommandOutput::Json(
        json!({ "profile": describe_profile(renderer) }),
    ))
}

fn change_display(
    input: &CommandInput,
    state: &mut GameState,
    renderer: &mut Renderer,
) -> CommandResult {
    let fields = parse_fields(
        &input.body,
        &["ground_grid", "debug_panel", "material_test"],
    )?;
    let read_field = |name: &str| {
        fields
            .get(name)
            .map(|value| parse_boolean(name, value))
            .transpose()
    };
    let ground_grid = read_field("ground_grid")?;
    let debug_panel = read_field("debug_panel")?;
    if let Some(is_shown) = ground_grid {
        renderer.is_ground_grid_shown = is_shown;
    }
    if let Some(is_shown) = read_field("material_test")? {
        renderer.is_material_test_shown = is_shown;
    }
    if let Some(is_open) = debug_panel {
        state.interface.is_debug_panel_open = is_open;
    }
    Ok(CommandOutput::Json(
        json!({ "display": describe_display(state, renderer) }),
    ))
}

fn changed_camera(mut camera: Camera, body: &[u8]) -> Result<Camera, ControlError> {
    let field_names = ["position", "target", "vertical_field_of_view_degrees"];
    let fields = parse_fields(body, &field_names)?;

    let mut target = None;
    for (name, value) in &fields {
        match name.as_str() {
            "position" => camera.position = parse_point(name, value)?,
            "target" => target = Some(parse_point(name, value)?),
            "vertical_field_of_view_degrees" => {
                camera.vertical_field_of_view = parse_field_of_view(name, value)?;
            }
            _ => unreachable!("parse_fields only accepts the names above"),
        }
    }

    // Applied last: the direction depends on the new position.
    if let Some(target) = target {
        if (target - camera.position).try_normalize().is_none() {
            return Err(ControlError::new(
                400,
                format!(
                    "target: expected a point different from the camera position {}",
                    camera.position
                ),
            ));
        }
        camera.look_at(target);
    }
    Ok(camera)
}

fn parse_point(name: &str, value: &Value) -> Result<DVec3, ControlError> {
    value
        .as_array()
        .and_then(|coordinates| {
            coordinates
                .iter()
                .map(Value::as_f64)
                .collect::<Option<Vec<f64>>>()
        })
        .and_then(|coordinates| <[f64; 3]>::try_from(coordinates).ok())
        .map(DVec3::from_array)
        .filter(|point| point.is_finite())
        .ok_or_else(|| {
            ControlError::new(
                400,
                format!("{name}: expected three finite numbers [x, y, z] in metres, got {value}"),
            )
        })
}

/// Returns radians.
fn parse_field_of_view(name: &str, value: &Value) -> Result<f32, ControlError> {
    value
        .as_f64()
        .filter(|degrees| FIELD_OF_VIEW_DEGREES.contains(degrees))
        .map(|degrees| degrees.to_radians() as f32)
        .ok_or_else(|| {
            ControlError::new(
                400,
                format!(
                    "{name}: expected a number from {} to {}, got {value}",
                    FIELD_OF_VIEW_DEGREES.start(),
                    FIELD_OF_VIEW_DEGREES.end()
                ),
            )
        })
}

fn quit(_input: &CommandInput, state: &mut GameState, _renderer: &mut Renderer) -> CommandResult {
    state.quit_requested = true;
    Ok(CommandOutput::Json(json!({ "quitting": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_request_is_validated() {
        let camera = Camera {
            position: DVec3::new(1.0, 2.0, 3.0),
            yaw: 0.5,
            pitch: 0.1,
            vertical_field_of_view: 1.0,
        };

        let moved = changed_camera(camera, br#"{"position":[10,0,0]}"#).unwrap();
        assert_eq!(moved.position, DVec3::new(10.0, 0.0, 0.0));
        assert_eq!((moved.yaw, moved.pitch), (camera.yaw, camera.pitch));

        let aimed = changed_camera(camera, br#"{"target":[0,0,-5],"position":[0,0,5]}"#).unwrap();
        assert!(aimed.forward().distance(glam::Vec3::NEG_Z) < 1e-5);

        for (body, expected_word) in [
            ("", "body"),
            ("[1,2,3]", "body"),
            ("{}", "at least one"),
            (r#"{"positon":[1,2,3]}"#, "positon"),
            (r#"{"position":[1,2]}"#, "position"),
            (r#"{"position":[1,2,"3"]}"#, "position"),
            (r#"{"position":[1,2,1e999]}"#, "out of range"),
            (r#"{"target":[1,2,3]}"#, "target"),
            (r#"{"vertical_field_of_view_degrees":0}"#, "vertical_field"),
            (
                r#"{"vertical_field_of_view_degrees":180}"#,
                "vertical_field",
            ),
        ] {
            let error = changed_camera(camera, body.as_bytes()).unwrap_err();
            assert_eq!(error.status, 400);
            assert!(error.message.contains(expected_word), "{}", error.message);
        }
    }
}
