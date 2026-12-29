//! Several commands in one request. They run one after the other, and frames are drawn between them.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::commands::{
    Command, CommandInput, CommandOutput, CommandResult, ControlError, parse_body,
};
use super::{encode_image, find_command};
use crate::app::RunningGame;

pub const PATH: &str = "/batch";

pub static BATCH_COMMANDS: &[Command] = &[Command {
    method: "POST",
    path: PATH,
    query_parameters: &[],
    description: "Runs several commands in order, in one request. Fields: commands (a list of: path, with its ?parameters, and if needed body, an object, and save_to, the .png file where an image goes: needed for /screenshot, relative to the folder of the game), and if needed quiet (true only replies with the last result) and keep_going (true runs the rest after a command that failed). Replies with the path and the reply of each one. When one fails, the status is its own, and error says which one. Use /wait between two commands to let something load.",
    example_arguments: r#"-d '{"quiet":true,"commands":[{"path":"/camera","body":{"position":[0,3,20],"target":[0,1,0]}},{"path":"/wait","body":{}},{"path":"/screenshot?width=1280&height=720","save_to":"build/view.png"}]}'"#,
    handler: refuse_nested,
}];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BatchRequest {
    commands: Vec<BatchedCommand>,
    #[serde(default)]
    quiet: bool,
    #[serde(default)]
    keep_going: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BatchedCommand {
    path: String,
    #[serde(default)]
    body: Option<Map<String, Value>>,
    #[serde(default)]
    save_to: Option<PathBuf>,
}

/// The thread of the control API runs the batch itself: only a command inside another batch gets here.
fn refuse_nested(_input: &CommandInput, _game: &mut RunningGame) -> CommandResult {
    Err(ControlError::new(
        400,
        "a batch cannot hold another batch: put its commands in the same list",
    ))
}

/// `run` sends one command to the game and waits for its result.
pub fn run_batch(
    input: &CommandInput,
    mut run: impl FnMut(&'static Command, CommandInput) -> CommandResult,
) -> CommandResult {
    let request: BatchRequest = parse_body(input)?;
    if request.commands.is_empty() {
        return Err(ControlError::new(400, "commands: expected at least one"));
    }
    // Everything is checked before anything runs.
    let mut commands = Vec::new();
    for (index, batched) in request.commands.into_iter().enumerate() {
        let path = batched.path.clone();
        commands.push(
            batched
                .prepare(input.port)
                .map_err(|error| error.within(index, &path))?,
        );
    }

    let mut results = Vec::new();
    let mut first_error: Option<ControlError> = None;
    for (index, (path, command, input, save_to)) in commands.into_iter().enumerate() {
        let result = run(command, input).and_then(|output| describe(output, save_to.as_deref()));
        match result {
            Ok(reply) => results.push(json!({ "path": path, "reply": reply })),
            Err(error) => {
                results.push(json!({ "path": path, "error": error.message }));
                first_error.get_or_insert(error.within(index, &path));
                if !request.keep_going {
                    break;
                }
            }
        }
    }
    if request.quiet {
        results.drain(..results.len() - 1);
    }
    match first_error {
        Some(error) => Err(error.with_results(results)),
        None => Ok(CommandOutput::Json(json!({ "results": results }))),
    }
}

type PreparedCommand = (String, &'static Command, CommandInput, Option<PathBuf>);

impl BatchedCommand {
    fn prepare(self, port: u16) -> Result<PreparedCommand, ControlError> {
        let (command, query) = find_command(&self.path)?;
        if command.path == PATH {
            return Err(ControlError::new(
                400,
                "a batch cannot hold another batch: put its commands in the same list",
            ));
        }
        if command.path == "/screenshot" && self.save_to.is_none() {
            return Err(ControlError::new(
                400,
                "save_to: missing, the file where the image goes",
            ));
        }
        if let Some(path) = &self.save_to
            && path.extension() != Some(OsStr::new("png"))
        {
            return Err(ControlError::new(
                400,
                format!("save_to: expected a .png file, got {}", path.display()),
            ));
        }
        let body = match self.body {
            Some(body) => Value::Object(body).to_string().into_bytes(),
            None => Vec::new(),
        };
        let input = CommandInput { port, query, body };
        Ok((self.path, command, input, self.save_to))
    }
}

fn describe(output: CommandOutput, save_to: Option<&Path>) -> Result<Value, ControlError> {
    match (output, save_to) {
        (CommandOutput::Image(image), Some(path)) => {
            let image = encode_image(&image)?;
            let folder = path.parent().unwrap_or(Path::new(""));
            fs::create_dir_all(folder)
                .and_then(|()| fs::write(path, image))
                .map_err(|error| {
                    ControlError::new(400, format!("save_to: {}: {error}", path.display()))
                })?;
            Ok(json!({ "saved_to": path }))
        }
        (CommandOutput::Json(reply), None) => Ok(reply),
        (CommandOutput::Json(_), Some(_)) => Err(ControlError::new(
            400,
            "save_to: only for a command that replies with an image",
        )),
        (output, _) => output.into_json(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(body: &str, mut ran: impl FnMut(&str)) -> CommandResult {
        let input = CommandInput {
            port: 1,
            query: Vec::new(),
            body: body.as_bytes().to_vec(),
        };
        run_batch(&input, |command, input| {
            ran(command.path);
            if input.body.is_empty() {
                return Err(ControlError::new(409, "no body"));
            }
            Ok(CommandOutput::Json(json!(command.path)))
        })
    }

    #[test]
    fn a_batch_is_checked_whole_then_stops_at_the_first_failure() {
        let mut ran = Vec::new();
        let wrong = r#"{"commands":[{"path":"/time","body":{}},{"path":"/tme"}]}"#;
        let error = run(wrong, |path| ran.push(path.to_owned())).err().unwrap();
        assert_eq!(error.status, 404);
        assert!(error.message.contains("command 1"), "{}", error.message);
        assert!(ran.is_empty());

        let failing = r#"{"commands":[{"path":"/time","body":{}},{"path":"/view"},{"path":"/time","body":{}}]}"#;
        let error = run(failing, |path| ran.push(path.to_owned()))
            .err()
            .unwrap();
        assert_eq!(error.status, 409);
        assert_eq!(ran, ["/time", "/view"]);
        assert_eq!(error.results.unwrap().len(), 2);

        let quiet =
            r#"{"quiet":true,"commands":[{"path":"/view","body":{}},{"path":"/time","body":{}}]}"#;
        let Ok(CommandOutput::Json(reply)) = run(quiet, |_| {}) else {
            panic!("the batch is valid");
        };
        assert_eq!(
            reply,
            json!({ "results": [{ "path": "/time", "reply": "/time" }] })
        );
    }
}
