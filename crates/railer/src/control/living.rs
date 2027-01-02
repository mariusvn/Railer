//! Commands for what lives around the line: the passengers and the road traffic.

use std::time::Duration;

use railer_game::people::LineUp;
use railer_renderer::people::Gesture;
use serde::Deserialize;
use serde_json::json;

use crate::app::RunningGame;
use crate::control::commands::{
    Command, CommandInput, CommandOutput, CommandResult, ControlError, parse_body,
};

pub static LIVING_COMMANDS: &[Command] = &[
    Command {
        method: "GET",
        path: "/people",
        query_parameters: &[],
        description: "Passengers around the viewer: models (not_asked, loading, shown or missing, when content-packs/people is not there), density, platforms (platform id, station, places, wanted at this hour, waiting, queueing beside a door, leaving) and trains (id, seats, seated, boarding, alighting, open_doors).",
        example_arguments: "",
        handler: describe_people,
    },
    Command {
        method: "POST",
        path: "/people",
        query_parameters: &[],
        description: "Changes how many passengers there are: everyone goes, and others come at once. Field: density (0 for nobody, 1 is usual, at most 5). Replies like the GET.",
        example_arguments: r#"-d '{"density":2}'"#,
        handler: change_people,
    },
    Command {
        method: "POST",
        path: "/people/line_up",
        query_parameters: &[],
        description: "To look at the models of the passengers: puts one person of each side by side. Fields: position of the first one ([x, y, z] in metres: X east, Y up, Z south), heading_degrees (where they look, clockwise from the north, 0 when missing), spacing (metres towards their left, 0.9 when missing) and gesture (number in the list of the reply, or nothing for a different one each). null takes them away. Replies with the state of the models and the gestures.",
        example_arguments: r#"-d '{"position":[0,0.55,-200],"heading_degrees":90}'"#,
        handler: line_up,
    },
];

const LARGEST_DENSITY: f64 = 5.0;

fn describe_people(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let simulation = &game.state.simulation;
    let passengers = &simulation.passengers;
    Ok(CommandOutput::Json(json!({
        "models": game.state.people.state(),
        "density": passengers.density,
        "platforms": passengers.platform_reports(simulation.world.clock_seconds()),
        "trains": passengers.train_reports(),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PeopleRequest {
    density: f64,
}

fn change_people(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let PeopleRequest { density } = parse_body(input)?;
    if !(0.0..=LARGEST_DENSITY).contains(&density) {
        return Err(ControlError::new(
            400,
            format!("density: expected a number from 0 to {LARGEST_DENSITY}"),
        ));
    }
    let simulation = &mut game.state.simulation;
    simulation.passengers.set_density(density);
    simulation.settle_passengers();
    game.state.update_view(Duration::ZERO);
    describe_people(input, game)
}

fn line_up(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    game.state.people.line_up = parse_body::<Option<LineUp>>(input)?;
    game.state.update_view(Duration::ZERO);
    let gestures: Vec<String> = Gesture::ALL
        .iter()
        .map(|gesture| format!("{gesture:?}"))
        .collect();
    Ok(CommandOutput::Json(json!({
        "models": game.state.people.state(),
        "gestures": gestures,
    })))
}
