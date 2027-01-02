//! Commands for what lives around the line: the passengers and the road traffic.

use railer_game::people::LineUp;
use railer_renderer::people::Gesture;
use serde_json::json;

use crate::app::RunningGame;
use crate::control::commands::{
    Command, CommandInput, CommandOutput, CommandResult, parse_body,
};

pub static LIVING_COMMANDS: &[Command] = &[
    Command {
        method: "POST",
        path: "/people/line_up",
        query_parameters: &[],
        description: "To look at the models of the passengers: puts one person of each side by side. Fields: position of the first one ([x, y, z] in metres: X east, Y up, Z south), heading_degrees (where they look, clockwise from the north, 0 when missing), spacing (metres towards their left, 0.9 when missing) and gesture (number in the list of the reply, or nothing for a different one each). null takes them away. Replies with the state of the models and the gestures.",
        example_arguments: r#"-d '{"position":[0,0.55,-200],"heading_degrees":90}'"#,
        handler: line_up,
    },
];

fn line_up(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    game.state.people.line_up = parse_body::<Option<LineUp>>(input)?;
    game.state.update_view(std::time::Duration::ZERO);
    let gestures: Vec<String> = Gesture::ALL
        .iter()
        .map(|gesture| format!("{gesture:?}"))
        .collect();
    Ok(CommandOutput::Json(json!({
        "models": game.state.people.state(),
        "gestures": gestures,
    })))
}
