//! The commands of the control API. To add one, write its handler and add a line to `COMMANDS`.

use std::ops::RangeInclusive;

use glam::DVec3;
use serde_json::{Map, Value, json};

use crate::app::GameState;
use crate::renderer::{Renderer, Screenshot};
use crate::scene::Camera;

const FIELD_OF_VIEW_DEGREES: RangeInclusive<f64> = 5.0..=120.0;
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
        description: "Camera, frame time, window, graphics adapter, loaded models and placed instances.",
        example_arguments: "",
        handler: describe_state,
    },
    Command {
        method: "GET",
        path: "/screenshot",
        query_parameters: &["width", "height"],
        description: "PNG image rendered offscreen, at the window size unless ?width=1920&height=1080 is given (quote the address in a shell).",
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
        "models": renderer.models().collect::<Vec<_>>(),
        "instances": state.scene.instances,
    })))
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
    renderer
        .take_screenshot(&state.scene, width, height)
        .map(CommandOutput::Image)
        .map_err(|error| {
            // Without parameters the size is ours, so the caller did nothing wrong.
            let status = if input.query.is_empty() { 500 } else { 400 };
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

fn changed_camera(mut camera: Camera, body: &[u8]) -> Result<Camera, ControlError> {
    let fields: Map<String, Value> = serde_json::from_slice(body).map_err(|error| {
        ControlError::new(
            400,
            format!(r#"body: expected a JSON object such as {{"position":[0,3,20]}}: {error}"#),
        )
    })?;
    if fields.is_empty() {
        return Err(ControlError::new(
            400,
            "body: expected at least one of position, target, vertical_field_of_view_degrees",
        ));
    }

    let mut target = None;
    for (name, value) in &fields {
        match name.as_str() {
            "position" => camera.position = parse_point(name, value)?,
            "target" => target = Some(parse_point(name, value)?),
            "vertical_field_of_view_degrees" => {
                camera.vertical_field_of_view = parse_field_of_view(name, value)?;
            }
            _ => {
                return Err(ControlError::new(
                    400,
                    format!(
                        "unknown field {name}, expected position, target or vertical_field_of_view_degrees"
                    ),
                ));
            }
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
