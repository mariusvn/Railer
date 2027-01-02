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
        description: "Passengers around the viewer: models (not_asked, loading, shown or missing, when content-packs/people is not there), density, platforms (platform id, station, places, wanted at this hour, waiting, queueing beside a door, leaving) and trains (id, seats, seated, boarding, alighting, open_doors) and yard_workers (the position of each one, beside the tracks of the yards).",
        example_arguments: "",
        handler: describe_people,
    },
    Command {
        method: "POST",
        path: "/people/density",
        query_parameters: &[],
        description: "Changes how many passengers there are: everyone goes, and others come at once. Field: density (0 for nobody, 1 is usual, at most 5). Replies like the GET.",
        example_arguments: r#"-d '{"density":2}'"#,
        handler: change_people,
    },
    Command {
        method: "GET",
        path: "/cars",
        query_parameters: &[],
        description: "Cars on the roads around the viewer: models (not_asked, loading, shown or missing, when content-packs/cars is not there), density, most_cars (from the quality level), count, parked (on the car parks, as many at most), and cars, the nearest to the camera first, at most 40: id, kind, position (the height is null before the ground is loaded), heading_degrees (clockwise from the north), kilometres_per_hour, is_braking, turn (left, right or null, as its lights say), crossing (id of the level crossing that it is on).",
        example_arguments: "",
        handler: describe_cars,
    },
    Command {
        method: "POST",
        path: "/cars/density",
        query_parameters: &[],
        description: "Changes how many cars there are: all go, and others come at once. Field: density (0 for none, 1 is usual, at most 5). Replies like GET /cars.",
        example_arguments: r#"-d '{"density":2}'"#,
        handler: change_cars,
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
const MOST_LISTED_CARS: usize = 40;

fn describe_people(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let simulation = &game.state.simulation;
    let passengers = &simulation.passengers;
    Ok(CommandOutput::Json(json!({
        "models": game.state.people.state(),
        "density": passengers.density,
        "platforms": passengers.platform_reports(simulation.world.clock_seconds()),
        "trains": passengers.train_reports(),
        "yard_workers": simulation.yard_staff.places(),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DensityRequest {
    density: f64,
}

fn parse_density(input: &CommandInput) -> Result<f64, ControlError> {
    let DensityRequest { density } = parse_body(input)?;
    if !(0.0..=LARGEST_DENSITY).contains(&density) {
        return Err(ControlError::new(
            400,
            format!("density: expected a number from 0 to {LARGEST_DENSITY}"),
        ));
    }
    Ok(density)
}

fn change_people(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let density = parse_density(input)?;
    let simulation = &mut game.state.simulation;
    simulation
        .passengers
        .change(|people| people.set_density(density));
    simulation.settle_surroundings();
    game.state.update_view(Duration::ZERO);
    describe_people(input, game)
}

fn describe_cars(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let road_cars = &game.state.simulation.road_cars;
    let mut cars = road_cars.reports(game.state.scene.camera.position);
    let count = cars.len();
    cars.truncate(MOST_LISTED_CARS);
    Ok(CommandOutput::Json(json!({
        "models": game.state.car_models.state(),
        "density": road_cars.density,
        "most_cars": road_cars.most_cars,
        "count": count,
        "parked": road_cars.parked_count(),
        "cars": cars,
    })))
}

fn change_cars(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let density = parse_density(input)?;
    game.state.simulation.road_cars.set_density(density);
    game.state.simulation.settle_surroundings();
    game.state.update_view(Duration::ZERO);
    describe_cars(input, game)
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
