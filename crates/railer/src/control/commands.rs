//! The commands of the control API. To add one, write its handler and add a line to `COMMANDS`.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, UNIX_EPOCH};

use glam::{DVec3, Vec2};
use railer_sim::contracts::{ContractId, ContractKind};
use railer_sim::day_traffic::DayTraffic;
use railer_sim::format::track::{
    NodeId, NodeKind, PlatformId, SegmentEnd, SegmentId, Side, SignalId, TravelDirection,
};
use railer_sim::format::vehicle::VehicleEnd;
use railer_sim::mission::{Mission, PresentTask};
use railer_sim::next_trip::PlannedTrip;
use railer_sim::route_choice::RouteAnswer;
use railer_sim::signals::SwitchPosition;
use railer_sim::track::{DirectedSegment, Direction, PathPlatform, Track, TrackPosition};
use railer_sim::train::{SafetyStop, Train, TrainId, Vehicle, VehicleId};
use railer_sim::world::World;
use railer_train::names::{controls as control_names, values};
use railer_train::{ControlDeclaration, ControlKind, Value as ValueReading, ValueKind};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::app::RunningGame;
use crate::control::batch::BATCH_COMMANDS;
use crate::control::editor::EDITOR_COMMANDS;
use crate::control::editor_view::EDITOR_VIEW_COMMANDS;
use crate::control::living::LIVING_COMMANDS;
use railer_game::cab::PartKind;
use railer_game::debug::DebugCommand;
use railer_game::driving::ControlChange;
use railer_game::game::{GameState, OptionsPage, PlayerCommand, Screen};
use railer_game::photo::{FIELDS_OF_VIEW, PhotoValues};
use railer_play::actions::Action;
use railer_play::cameras::{View, car_count};
use railer_play::fast_run::FastRunRequest;
use railer_play::saves;
use railer_play::simulation::{Simulation, TrainRequest};
use railer_play::streaming::Streaming;
use railer_play::trip_request::{HandlingChoice, TripRequest, format_clock_time, parse_clock_time};
use railer_renderer::photo_file::SaveResult;
use railer_renderer::scene::Camera;
use railer_renderer::weather::WeatherConditions;
use railer_renderer::{
    ActiveProfile, GPU_BUDGET_MILLISECONDS, PASSES, PROFILE_VALUES, Quality, Renderer, Screenshot,
    Upscaling, WhenOff, list_profiles,
};
use railer_scenery::signal_placement::driver_eye;

const FIELD_OF_VIEW_DEGREES: RangeInclusive<f64> = 5.0..=120.0;
const MAXIMUM_STEP_COUNT: u64 = 100_000;
const LONGEST_WAIT_SECONDS: u64 = 1000;

pub struct Command {
    pub method: &'static str,
    pub path: &'static str,
    pub query_parameters: &'static [&'static str],
    pub description: &'static str,
    /// What follows the address in the curl example.
    pub example_arguments: &'static str,
    /// Runs on the main thread, between two frames.
    pub handler: fn(&CommandInput, &mut RunningGame) -> CommandResult,
}

/// The parameters of an address, by name.
pub type Query = Vec<(String, String)>;

pub struct CommandInput {
    pub port: u16,
    pub query: Query,
    pub body: Vec<u8>,
}

pub enum CommandOutput {
    Json(Value),
    Image(Screenshot),
    /// Waits for the result, on the thread of the control API, and replies with the path of the image.
    SavedPhoto(mpsc::Receiver<SaveResult>),
    /// Asks the game again until it is over, and frames are drawn meanwhile.
    Waiting(Waiting),
}

pub struct Waiting {
    /// Runs on the main thread. Gives the reply once there is nothing left to wait for.
    pub is_over: fn(&mut RunningGame) -> Option<CommandResult>,
    pub longest: Duration,
}

impl CommandOutput {
    /// On the thread of the control API: a photo may still have to be written.
    pub fn into_json(self) -> Result<Value, ControlError> {
        match self {
            Self::Json(value) => Ok(value),
            Self::Image(_) | Self::Waiting(_) => {
                Err(ControlError::new(500, "this reply is not a description"))
            }
            Self::SavedPhoto(result_receiver) => match result_receiver.recv() {
                Ok(Ok(path)) => Ok(json!({ "path": path.display().to_string() })),
                Ok(Err(problem)) => Err(ControlError::new(500, problem)),
                Err(_) => Err(ControlError::new(500, "the image was not written")),
            },
        }
    }
}

#[derive(Debug)]
pub struct ControlError {
    pub status: u16,
    pub message: String,
    /// Of a batch, up to the command that failed.
    pub results: Option<Vec<Value>>,
}

impl ControlError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            results: None,
        }
    }

    /// Says which command of a batch failed, counted from 0.
    pub fn within(mut self, index: usize, path: &str) -> Self {
        self.message = format!("command {index}, {path}: {}", self.message);
        self
    }

    pub fn with_results(mut self, results: Vec<Value>) -> Self {
        self.results = Some(results);
        self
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
        description: "Screen, trip (stops, limits, next stop), controls, view, camera, status of each vehicle, frame time, window, graphics adapter, streaming (tiles of the surroundings: loaded, waiting, late; megabytes sent and kept; longest time taken from a frame since the last call), graphics_memory_megabytes, rendering (GPU time of each pass in the window, quality, profile, options, reload errors), simulation (every vehicle of the player's train, from the front, with its folder and length, and coupling_candidate, the id of the train that /couple would take; only name, position, speed and driver state of the other trains), traffic (level of the trip, count of the other trains, departures given up, trains removed), loaded models and placed instances. trip.shunting, of a shunting trip or of a route to a point: siding (its name, or the chosen point outside any), distance_to_end, joins (id of the standing train it ends against, or null). simulation.sidings lists the sidings of the route: name, what_stands_there, straight_distance_metres from the front of the player's train. controls also gives, null on a train without them: traction_notch, traction_notch_count, brake_notch and brake_notch_count (camshaft), set_speed_kilometres_per_hour (0 when none is chosen), direct_brake (lever, 0 to 1) and direct_brake_bar, engine_speed_rpm (diesel) and is_sanding. contracts is the number of accepted contracts, is_on_foot tells whether the player walks.",
        example_arguments: "",
        handler: describe_state,
    },
    Command {
        method: "GET",
        path: "/screenshot",
        query_parameters: &["width", "height", "interface", "anti_aliasing"],
        description: "PNG image rendered offscreen, at the window size unless ?width=1920&height=1080 is given (quote the address in a shell). The interface is left out unless ?interface=true is given. Drawn once, without anti-aliasing: ?anti_aliasing=true averages 16 images, much slower, only to judge the final look.",
        example_arguments: "-o view.png",
        handler: take_screenshot,
    },
    Command {
        method: "POST",
        path: "/wait",
        query_parameters: &[],
        description: "Replies once everything around the camera is loaded: the trip, the surroundings of the train, or the ground, the track and the buildings of the editor. Fields, all optional: seconds (then gives up, 120 unless given, at most 1000).",
        example_arguments: "-d '{}'",
        handler: wait_for_loading,
    },
    Command {
        method: "POST",
        path: "/camera",
        query_parameters: &[],
        description: "Switches to the free view and moves the camera, or only moves it in photo mode. Fields, at least one: position and target ([x, y, z] in metres: X east, Y up, Z south), vertical_field_of_view_degrees. Without a target, the direction is kept.",
        example_arguments: r#"-d '{"position":[0,3,20],"target":[0,1,0]}'"#,
        handler: move_camera,
    },
    Command {
        method: "GET",
        path: "/traffic",
        query_parameters: &[],
        description: "Every train on the line: id, name (of its service, or player), east and north of its front in metres (for POST /camera: X is east, Z is minus north), speed_kilometres_per_hour, driver_state (null for the player), next_stop (station, track, planned and expected arrival as clock times, seconds_late; the times are null without a plan) and waits_for (the train that holds it, and the station and track when it waits for a platform). Also level, departures_given_up, removed_trains.",
        example_arguments: "",
        handler: describe_traffic,
    },
    Command {
        method: "GET",
        path: "/sound",
        query_parameters: &[],
        description: "What can be heard: listener, state of each vehicle, and the events of the last frame.",
        example_arguments: "",
        handler: describe_sound,
    },
    Command {
        method: "POST",
        path: "/trip",
        query_parameters: &[],
        description: "Loads a trip and starts it, whatever the screen. Fields: route (folder of content/routes), train (file of content/consists, or <folder of trains>/<index of the consist>), origin and destination (platform ids of the route), and if needed between (platforms on the way, in order, which choose the branches; stop is true unless given), start_time (HH:MM), season (spring, summer, autumn, winter), weather (clear, cloudy, rain, fog), weather_conditions (replaces those of weather: cloud_coverage, fog_density and wind, all needed, then rain and wetness, 0 unless given, see /weather), safety_systems_isolated (true turns off the signal repetition and the speed control), train_state (ready unless given, cold: everything is off), handling (easy unless given: the train does its start-up and resets by itself, manual), traffic (none unless given, light, normal, heavy: the other trains of the services of the route, see GET /traffic).",
        example_arguments: r#"-d '{"route":"test_route","train":"z27500_4_cars","origin":1,"destination":4,"between":[{"platform":3,"stop":true}],"start_time":"08:30"}'"#,
        handler: start_trip,
    },
    Command {
        method: "POST",
        path: "/save",
        query_parameters: &[],
        description: "Saves the trip as it stands, as the player does from the pause menu, and replies with the file of the save. No field.",
        example_arguments: "-d '{}'",
        handler: save_trip,
    },
    Command {
        method: "GET",
        path: "/saves",
        query_parameters: &[],
        description: "The saved trips, the most recent first: file, saved_at (seconds since 1970), line, train, place, clock, automatic, and fault (why it cannot be resumed, or null).",
        example_arguments: "",
        handler: describe_saves,
    },
    Command {
        method: "POST",
        path: "/resume",
        query_parameters: &[],
        description: "Loads a saved trip, whatever the screen, and replies once it stands on the pause menu, where it was left. Refused, with the reason. Fields: file (a name of GET /saves).",
        example_arguments: r#"-d '{"file":"automatic_1.save"}'"#,
        handler: resume_trip,
    },
    Command {
        method: "GET",
        path: "/missions",
        query_parameters: &[],
        description: "What the player does in free driving: offers (the missions that can be taken now, in the order that /missions/take counts them), next_departure_seconds (of a service from this station, seconds since midnight, however far it is), current (the passenger service or free trip, or null), present_task (the one of the status bar), done (those that are over, the latest last, with their points and report). Each offer also has price (of the client).",
        example_arguments: "",
        handler: describe_missions,
    },
    Command {
        method: "POST",
        path: "/missions/take",
        query_parameters: &[],
        description: "Takes a mission of the offers of GET /missions, which replaces the current mission. Refused, with the reason. Fields: index (in offers, from 0).",
        example_arguments: r#"-d '{"index":0}'"#,
        handler: take_mission,
    },
    Command {
        method: "POST",
        path: "/missions/give_up",
        query_parameters: &[],
        description: "Gives an accepted mission up. One that was under way is kept in done, and its report opens. Fields: id (the current one when missing).",
        example_arguments: "-d '{}'",
        handler: give_up_mission,
    },
    Command {
        method: "GET",
        path: "/contracts",
        query_parameters: &[],
        description: "Career contracts: accepted (id, title, kind, wagons as labels, from, to, metres, condition with its losses, missing: what stops it being handed in, instruction: what to do now), offers (index, title, from, to, metres, pay, supply, wagons), and done (id, title, total, condition, losses, is_given_up).",
        example_arguments: "",
        handler: describe_contracts,
    },
    Command {
        method: "POST",
        path: "/contracts/take",
        query_parameters: &[],
        description: "Takes an offer of GET /contracts. Refused, with the reason. Fields: offer (its index). Replies with GET /contracts.",
        example_arguments: r#"-d '{"offer":0}'"#,
        handler: take_contract,
    },
    Command {
        method: "POST",
        path: "/contracts/hand_in",
        query_parameters: &[],
        description: "Hands an accepted contract in, once it is ready. Refused, with the reason. Fields: id. Replies with GET /contracts.",
        example_arguments: r#"-d '{"id":1}'"#,
        handler: hand_in_contract,
    },
    Command {
        method: "POST",
        path: "/contracts/give_up",
        query_parameters: &[],
        description: "Gives an accepted contract up: its wagons go back where they were, when they are not in a moving train. Pays nothing. Refused, with the reason. Fields: id. Replies with GET /contracts.",
        example_arguments: r#"-d '{"id":1}'"#,
        handler: give_up_contract,
    },
    Command {
        method: "GET",
        path: "/company",
        query_parameters: &[],
        description: "The company of the career being played (null in free driving), the companies that are saved, what the shop sells (refusal: why an item cannot be bought now), the trains that the company owns (refusal: why the player cannot board one) transition, while the screen is black for a jump, and area, the part of the network that is loaded around the player: its squares, next_squares while another one is being read, length_kilometres of its track, and sleeping_trains, those that stand out of it.",
        example_arguments: "",
        handler: describe_company,
    },
    Command {
        method: "POST",
        path: "/company/new",
        query_parameters: &[],
        description: "Makes a company and opens its map, without a train. Replies once everything is loaded. Fields: name, handling (easy, the default, or manual).",
        example_arguments: r#"-d '{"name":"Test"}'"#,
        handler: new_company,
    },
    Command {
        method: "POST",
        path: "/company/continue",
        query_parameters: &[],
        description: "Goes on with a saved company. Replies once everything is loaded. Fields: name (see companies in GET /company).",
        example_arguments: r#"-d '{"name":"Test"}'"#,
        handler: continue_company,
    },
    Command {
        method: "POST",
        path: "/company/buy",
        query_parameters: &[],
        description: "Buys an item of the shop, whose train is put on a free track of the depot. Refused, with the reason. Fields: item (its id).",
        example_arguments: r#"-d '{"item":"locomotive"}'"#,
        handler: buy,
    },
    Command {
        method: "POST",
        path: "/company/board",
        query_parameters: &[],
        description: "The player goes into the cab of one of their trains. Replies once the ground there is loaded. Refused, with the reason. Fields: train (its number, see owned_trains).",
        example_arguments: r#"-d '{"train":500}'"#,
        handler: board_train,
    },
    Command {
        method: "POST",
        path: "/company/unstuck",
        query_parameters: &[],
        description: "An own train goes back to the depot, a lent one gives its service up. Only with a company.",
        example_arguments: "-d '{}'",
        handler: unstuck,
    },
    Command {
        method: "POST",
        path: "/debug",
        query_parameters: &[],
        description: "A shortcut of the debug panel, to test the game. The body is \"finish_contract\" (the current contract ends with a mark of 100 and is paid), or an object with one of: add_money (euros, negative to take some away), skip_seconds (up to 21600, with the train at a stand; the screen is black meanwhile, see transition in GET /company), time_speed (1, 2, 5 or 10), weather (clear, cloudy, rain, fog), safety_systems_isolated (true or false).",
        example_arguments: r#"-d '{"add_money":10000}'"#,
        handler: run_debug_command,
    },
    Command {
        method: "POST",
        path: "/change_cab",
        query_parameters: &[],
        description: "The driver goes to the cab at the other end, at once and without the fade of the key. Refused, with the reason, unless the train stands still, has a cab there and, in manual handling, has the power at zero, the reverser in neutral and the brake applied. No field.",
        example_arguments: "-d '{}'",
        handler: change_cab,
    },
    Command {
        method: "POST",
        path: "/couple",
        query_parameters: &[],
        description: "Couples the player's train to the standing train that touches it (coupling_candidate in /state), at once. The trip ends, and the driver stays in their cab. Refused, with the reason. No field.",
        example_arguments: "-d '{}'",
        handler: couple,
    },
    Command {
        method: "POST",
        path: "/uncouple",
        query_parameters: &[],
        description: "Cuts the player's train, which stands still, between the vehicle after_vehicle (from the front, 0 is the first) and the next one. The trip ends, and the part without the active cab stays. Refused, with the reason.",
        example_arguments: r#"-d '{"after_vehicle":0}'"#,
        handler: uncouple,
    },
    Command {
        method: "POST",
        path: "/foot",
        query_parameters: &[],
        description: "The player on foot in the world: leave_cab (climbs out of the cab), enter_cab (climbs back into it), couple and uncouple (by hand, at the hint of GameState::foot_hint), walk (straight ahead in real time, as with the keys: the reply comes at once). Refused, with the reason. Fields: action, and for walk: heading_degrees (clockwise from north), seconds, is_running.",
        example_arguments: r#"-d '{"action":"leave_cab"}'"#,
        handler: act_on_foot,
    },
    Command {
        method: "POST",
        path: "/next_trip",
        query_parameters: &[],
        description: "Starts a trip from the platform where the train stands, at once and without fade: the clock, the weather and the world go on, and the driver changes cab when the way needs it. Fields: destination (platform id) or destination_station (station name, any of its tracks), stops (names of the stations to stop at on the way, none unless given), plan_only (true: only replies with needs_cab_change, the stops and the times, in seconds after the departure).",
        example_arguments: r#"-d '{"destination":5,"stops":["Frontignan"],"plan_only":true}'"#,
        handler: start_next_trip,
    },
    Command {
        method: "POST",
        path: "/shunting",
        query_parameters: &[],
        description: "Starts a shunting trip from where the train stands to a siding, at once and without fade: it ends at the end of the siding, or at the buffers of what stands there, and the driver changes cab when the way needs it. Refused, with the reason. Fields: siding (its name, see simulation.sidings in /state).",
        example_arguments: r#"-d '{"siding":"Depot 1"}'"#,
        handler: start_shunting,
    },
    Command {
        method: "POST",
        path: "/route",
        query_parameters: &[],
        description: "Starts a trip from where the train stands to a point of a track, at once and without fade. Fields: segment (id), distance (metres from the start of the segment), waypoints (tracks to go through first, in order, each as [segment, distance]), check_only (true: only replies). Replies with answer (free, held, impossible), metres, needs_cab_change, joins (id of the standing train it ends against), is_rear_on_switch, arrival_seconds (of the clock) and wait_seconds (lost behind other trains), and for a held way held_by (train id) and free_at_seconds, both null when unknown, or reason for an impossible one. What does not apply is null. Without check_only, refused with the reason unless the way is free.",
        example_arguments: r#"-d '{"segment":12,"distance":150,"check_only":true}'"#,
        handler: start_route,
    },
    Command {
        method: "POST",
        path: "/controls",
        query_parameters: &[],
        description: "Sets controls of the train, which stay there. Fields: power (-1 full electric brake, to 1 full traction), air_brake (release, hold, apply, emergency), direction (forward, neutral, reverse), horn (off, low, high), wipers (off, slow, fast), and true or false for pantograph_raised, line_breaker_closed, headlights_on, cab_light_on, left_doors_open, right_doors_open, acknowledge and pass_closed_signal (buttons, held until false), and safety_systems_isolated (true: the signal repetition and the speed control leave the train alone).",
        example_arguments: r#"-d '{"air_brake":"release","power":0.6}'"#,
        handler: change_controls,
    },
    Command {
        method: "POST",
        path: "/action",
        query_parameters: &[],
        description: "Does what a key does. Fields: action (increase_traction, increase_electric_brake, apply_air_brake, release_air_brake, emergency_brake, direction_forward, direction_reverse, change_cab, pantograph, line_breaker, left_doors, right_doors, high_horn, low_horn, headlights, wipers, acknowledge, pass_closed_signal, vigilance, sanding, direct_brake_apply, direct_brake_release, quick_filling, overcharge, sanding_cancel, engine_start, engine_stop, brake_position, electropneumatic_brake, brake_valve_neutral, field_weakening_up, field_weakening_down, series_start, gear, battery, compressor, fuel_pump, cab_light, set_speed_up, set_speed_down, cab_view, external_view, trackside_view, driving_display, train_forces, rendering_time, train_systems, shunting, couple, traffic_map, pause_menu), and held (true, then false) for the first four, the two horns, acknowledge, pass_closed_signal, vigilance, sanding, sanding_cancel, quick_filling, overcharge, engine_start, engine_stop and both of the direct brake.",
        example_arguments: r#"-d '{"action":"left_doors"}'"#,
        handler: perform_action,
    },
    Command {
        method: "GET",
        path: "/signals",
        query_parameters: &[],
        description: "Signals of the route: id, name, kind, place, aspect with its lamps, and distance (metres along the path of the player's train from its front, negative once passed, null when it does not face this path). Then the switches of the route with their position (0 for the main track, 1 for the diverging one, null without signalling) and whether they are locked, and the routes set or being set.",
        example_arguments: "",
        handler: describe_signals,
    },
    Command {
        method: "POST",
        path: "/signals/look",
        query_parameters: &[],
        description: "Moves the free camera to where a driver sees a signal. Fields: name or id of the signal, and distance (metres left before it, 100 unless given).",
        example_arguments: r#"-d '{"name":"C721","distance":300}'"#,
        handler: look_at_signal,
    },
    Command {
        method: "GET",
        path: "/switches",
        query_parameters: &["within"],
        description: "Switches of the route: node, position (through or diverging, where it stands or is going), is_moving (not yet in place), east and north of the node in metres, and distance_metres in a straight line from the front of the player's train (null without one). Only the switches within `within` metres of that train are listed, 3000 unless given, all of them without a train. The field within may also be in the body.",
        example_arguments: "",
        handler: describe_switches,
    },
    Command {
        method: "POST",
        path: "/switches/throw",
        query_parameters: &[],
        description: "Sets a switch to its other position. Refused, with the reason, under a vehicle. Fields: node (its id, see GET /switches). Replies with node and the new position.",
        example_arguments: r#"-d '{"node":12}'"#,
        handler: throw_switch,
    },
    Command {
        method: "GET",
        path: "/way",
        query_parameters: &[],
        description: "The way of the player's train by the switches as they stand: ahead and behind, each with length_metres, ends_at_track_end, and switches met, with the position each needs (through or diverging).",
        example_arguments: "",
        handler: describe_way,
    },
    Command {
        method: "GET",
        path: "/level_crossings",
        query_parameters: &[],
        description: "Level crossings of the route: id of the object, state (open, closing, closed, opening), lowered_share of the arms (0 up, 1 down), whether the lights are on and the bell rings, segments that pass through it, and position in the middle of the road.",
        example_arguments: "",
        handler: describe_level_crossings,
    },
    Command {
        method: "GET",
        path: "/cab",
        query_parameters: &[],
        description: "Parts of the cab of the leading vehicle: node, what it represents, kind (lever, button, gauge, lamp, screen), title, state as written in its label, and position (of a lever, a button or a gauge, from 0, the start of its movement, to 1). An error says why there is no cab.",
        example_arguments: "",
        handler: describe_cab,
    },
    Command {
        method: "POST",
        path: "/cab/click",
        query_parameters: &[],
        description: "Uses a part of the cab, as the mouse does. Fields: node (one of the buttons or levers listed by /cab), and for a lever notches (whole number, negative towards the start of its movement).",
        example_arguments: r#"-d '{"node":"lever_power","notches":2}'"#,
        handler: click_cab_part,
    },
    Command {
        method: "POST",
        path: "/cab/hover",
        query_parameters: &[],
        description: "Highlights a part of the cab and shows its label, as the pointer does, until another call. Field: node, or null to stop. Seen in the cab view, with ?interface=true for the screenshot.",
        example_arguments: r#"-d '{"node":"lever_power"}'"#,
        handler: hover_cab_part,
    },
    Command {
        method: "POST",
        path: "/view",
        query_parameters: &[],
        description: "Chooses the view of the train. Fields: view (cab, external, trackside, free), car (for the external view, counted from 1 at the front), and yaw_degrees and pitch_degrees (for the cab view, turn the head of the driver to the left up to 140 and up to 60, negative to the right and down; the head stays where it is without them), and zoom (for the cab view, from 1, the usual one, to 5).",
        example_arguments: r#"-d '{"view":"external","car":1}'"#,
        handler: choose_view,
    },
    Command {
        method: "POST",
        path: "/screen",
        query_parameters: &[],
        description: "Chooses the screen. Fields: screen (launcher, which ends the trip, driving, pause_menu, safety_stop, which also opens by itself once an emergency braking of the safety systems has stopped the train, report (of the oldest mission not shown yet, or else of the last one that is over; it also opens by itself, and going to driving shows the next one first), photo, options, saves) and options_page (graphics, sound, controls). The simulation only runs on the driving screen.",
        example_arguments: r#"-d '{"screen":"pause_menu"}'"#,
        handler: choose_screen,
    },
    Command {
        method: "POST",
        path: "/train",
        query_parameters: &[],
        description: "For tests: replaces the train by one placed anywhere on the loaded route, without a trip. Fields, all needed: vehicles (names, from the front), segments (numbers it goes through, in order), front_distance (metres from the entrance of the first segment), speed_kilometres_per_hour.",
        example_arguments: r#"-d '{"vehicles":["eaos_wagon"],"segments":[1,2,4],"front_distance":100,"speed_kilometres_per_hour":50}'"#,
        handler: place_train,
    },
    Command {
        method: "GET",
        path: "/train/systems",
        query_parameters: &[],
        description: "Systems of each vehicle of the player's train, from the front: model, failure (why its simulation was stopped, or null), controls (name, title, group, fed_by, kind with its bounds or position names, position, is_in_cab), values (name, title, group, fed_by, unit for a number, and value: a number, true or false, Off, Steady or Flashing, text, or null when missing), pipes (name, bar), and train_lines (name, value). Then activity (what the train does by itself) and blocked_by (why it does not pull).",
        example_arguments: "",
        handler: describe_train_systems,
    },
    Command {
        method: "POST",
        path: "/train/systems/change",
        query_parameters: &[],
        description: "Moves controls of one vehicle of the player's train, then replies like the GET. Fields: vehicle (counted from 0 at the front, 0 unless given), and controls: an object from the name of each control to its position, a number, or the name of a position for a switch. Everything is checked before anything moves.",
        example_arguments: r#"-d '{"vehicle":0,"controls":{"line_breaker":"closed","power":0.5}}'"#,
        handler: change_train_systems,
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
        path: "/fast_forward",
        query_parameters: &[],
        description: "Fast forward: the same simulation, up to 60 times faster, while the train stands with its brakes applied. Field: on (true or false); without it, only replies. Refused, with the reason. It stops by itself: signal open, 2 minutes before a departure, mission ended, controls touched, safety stop, pause or menu. Replies is_on, clock and stop_reason (why it last stopped by itself, or null).",
        example_arguments: r#"-d '{"on":true}'"#,
        handler: control_fast_forward,
    },
    Command {
        method: "POST",
        path: "/weather",
        query_parameters: &[],
        description: "Changes the weather at once, until the next trip. Fields, at least one: cloud_coverage (0 to 1), fog_density (0 to 100, how much the fog dims the light per kilometre: one can see 4 km away with 1 and 400 m away with 10), wind (metres per second to the east and to the south), rain (0 to 1), wetness (0 to 1, how wet the ground is now: it then follows the rain, in minutes of simulated time).",
        example_arguments: r#"-d '{"cloud_coverage":1,"fog_density":0.5,"wind":[3.5,3.5],"rain":0.6,"wetness":1}'"#,
        handler: change_weather,
    },
    Command {
        method: "POST",
        path: "/photo",
        query_parameters: &[],
        description: "Opens photo mode if it is closed, then changes what is given. The trip stands still, and gets its view, time and weather back at the end. The body can be left out. Fields: field_of_view (vertical, 5 to 100 degrees), exposure (-3 to 3 stops), depth_of_field (true or false), focus_distance (0.5 to 2000 m), aperture (1.4, 2, 2.8, 4, 5.6, 8, 11, 16 or 22), time (HH:MM, only seen during a trip), weather (clear, cloudy, rain, fog), image_size ([width, height] of the saved image, or null for that of the window), focus_at ([x, y], focuses on what is seen there, from 0, 0 at the top left corner of the view to 1, 1), interface_hidden (true or false), reset (true: first goes back to the values that photo mode opened with). Move the camera with /camera.",
        example_arguments: r#"-d '{"field_of_view":30,"aperture":1.4,"focus_at":[0.5,0.6],"time":"19:45"}'"#,
        handler: change_photo,
    },
    Command {
        method: "POST",
        path: "/photo/save",
        query_parameters: &[],
        description: "Saves the image of photo mode in Pictures/Railer, like its button, and replies with its path once it is written.",
        example_arguments: "-X POST",
        handler: save_photo,
    },
    Command {
        method: "POST",
        path: "/photo/close",
        query_parameters: &[],
        description: "Leaves photo mode, back to the train.",
        example_arguments: "-X POST",
        handler: close_photo,
    },
    Command {
        method: "POST",
        path: "/fast_run",
        query_parameters: &[],
        description: "For tests: drives the camera along the whole path of the trip, whatever the train does, and measures every frame. Replies at once. Fields: speed_kilometres_per_hour (1 to 1000), and if needed target_frames_per_second (60 unless given).",
        example_arguments: r#"-d '{"speed_kilometres_per_hour":400}'"#,
        handler: start_fast_run,
    },
    Command {
        method: "GET",
        path: "/fast_run/result",
        query_parameters: &[],
        description: "Of the last fast run, also before its end (is_over): median, 99th percentile and worst frame times, frames of more than twice the target with their places, late tiles, and memory.",
        example_arguments: "",
        handler: describe_fast_run,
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
        path: "/quality",
        query_parameters: &[],
        description: "Changes the rendering quality at once, like the options screen, but without saving it. Fields, at least one: level (low, medium, high, ultra), which also sets the upscaling that suits it, and upscaling (off, quality, balanced, performance). Screenshots are never upscaled. The reply gives the size of the images drawn for the window.",
        example_arguments: r#"-d '{"level":"low","upscaling":"balanced"}'"#,
        handler: change_quality,
    },
    Command {
        method: "POST",
        path: "/profile",
        query_parameters: &[],
        description: "Changes the rendering profile. Fields, at least one: name (loads this profile again from its file), then {profile_values} (numbers, not saved).",
        example_arguments: r#"-d '{"name":"outside","exposure_ev100":13}'"#,
        handler: change_profile,
    },
    Command {
        method: "POST",
        path: "/display",
        query_parameters: &[],
        description: "Shows or hides debugging aids. Fields, at least one: ground_grid, debug_panel (on the driving screen only) and material_test (true or false; the test is a row of white spheres that must be invisible).",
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

pub fn all_commands() -> impl Iterator<Item = &'static Command> {
    COMMANDS
        .iter()
        .chain(BATCH_COMMANDS)
        .chain(EDITOR_COMMANDS)
        .chain(EDITOR_VIEW_COMMANDS)
        .chain(LIVING_COMMANDS)
}

fn list_commands(input: &CommandInput, _game: &mut RunningGame) -> CommandResult {
    let profile_values: Vec<&str> = PROFILE_VALUES.iter().map(|value| value.name).collect();
    let profile_values = profile_values.join(", ");
    let commands: Vec<Value> = all_commands()
        .map(|command| {
            let example = format!(
                "curl localhost:{}{} {}",
                input.port, command.path, command.example_arguments
            );
            json!({
                "method": command.method,
                "path": command.path,
                "description": command.description.replace("{profile_values}", &profile_values),
                "example": example.trim_end(),
            })
        })
        .collect();
    Ok(CommandOutput::Json(json!({ "commands": commands })))
}

fn describe_state(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let RunningGame {
        state, renderer, ..
    } = game;
    let (window_width, window_height) = renderer.window_size();
    Ok(CommandOutput::Json(json!({
        "screen": state.screen,
        "trip": describe_trip(state),
        "controls": describe_controls(state),
        "view": describe_view(state),
        "panels": state.panels,
        "camera": describe_camera(&state.scene.camera),
        "photo": describe_photo(state),
        "frame_time_ms": state.frame_time.as_secs_f64() * 1000.0,
        "cpu_times_ms": describe_cpu_times(renderer),
        "window": { "width": window_width, "height": window_height },
        "adapter": renderer.adapter_name(),
        "streaming": state
            .loaded_route
            .as_ref()
            .and_then(|route| route.streaming.as_ref())
            .map(Streaming::figures),
        "graphics_memory_megabytes": renderer
            .graphics_memory()
            .map(|bytes| bytes as f64 / f64::from(1 << 20)),
        "rendering": describe_rendering(state, renderer),
        "simulation": describe_simulation(&state.simulation),
        "contracts": state.simulation.contracts.accepted.len(),
        "is_on_foot": state.is_on_foot(),
        "traffic": describe_traffic_summary(state),
        "weather": state.scene.weather,
        "models": renderer.models().collect::<Vec<_>>(),
        "instances": describe_instances(state, renderer),
    })))
}

/// In milliseconds, by step of the frame.
fn describe_cpu_times(renderer: &Renderer) -> Value {
    renderer
        .cpu_timings
        .steps()
        .map(|(step, milliseconds)| (step.name.to_owned(), json!(milliseconds)))
        .collect()
}

fn describe_instances(state: &GameState, renderer: &Renderer) -> Vec<Value> {
    state
        .scene
        .instances
        .iter()
        .map(|instance| {
            let model = renderer.model(instance.model);
            let node = instance.node.and_then(|drawn_node| {
                model?
                    .nodes
                    .iter()
                    .find(|node| node.drawn_node == Some(drawn_node))
            });
            json!({
                "instance_id": instance.instance_id,
                "model": model.map(|model| &model.identifier),
                "node": node.map(|node| &node.name),
                "position": instance.position,
                "orientation": instance.orientation,
                "scale": instance.scale,
            })
        })
        .collect()
}

fn describe_view(state: &GameState) -> Value {
    let [yaw_degrees, pitch_degrees] = state.cameras.head_degrees();
    json!({
        "view": state.cameras.view(),
        "car": state.cameras.car_index() + 1,
        "yaw_degrees": yaw_degrees,
        "pitch_degrees": pitch_degrees,
        "camera_cut_count": state.scene.camera_cut_count,
    })
}

fn describe_controls(state: &GameState) -> Value {
    let Some(train) = state.simulation.player_train() else {
        return Value::Null;
    };
    let controls = train.controls();
    let leading = train.leading_vehicle();
    json!({
        "power": controls.power,
        "air_brake": controls.brake,
        "direction": controls.reverser,
        "pantograph_raised": controls.pantograph_raised,
        "line_breaker_closed": controls.line_breaker_closed,
        "horn": controls.horn,
        "headlights_on": controls.headlights_on,
        "wipers": controls.wipers,
        "cab_light_on": controls.cab_light_on,
        "left_doors": train.door_state(Side::Left),
        "right_doors": train.door_state(Side::Right),
        "acknowledge": controls.acknowledge,
        "pass_closed_signal": controls.pass_closed_signal,
        "safety_systems": describe_safety_systems(train),
        "last_refusal": state.simulation.last_refusal,
        "blocked_by": train.blocked_by().collect::<Vec<_>>(),
        "activity": train.activity().map(|(text, activity)| json!({"text": text, "step": activity.step, "step_count": activity.step_count})),
        "traction_notch": leading.number(values::TRACTION_NOTCH),
        "traction_notch_count": leading.number(values::TRACTION_NOTCH_COUNT),
        "brake_notch": leading.number(values::BRAKE_NOTCH),
        "brake_notch_count": leading.number(values::BRAKE_NOTCH_COUNT),
        "set_speed_kilometres_per_hour": leading.number(values::SET_SPEED_KILOMETRES_PER_HOUR),
        "direct_brake": train.position(control_names::DIRECT_BRAKE),
        "direct_brake_bar": leading.number(values::DIRECT_BRAKE_BAR),
        "engine_speed_rpm": leading.number(values::ENGINE_SPEED_RPM),
        "is_sanding": train
            .position(control_names::SANDING)
            .map(|_| leading.flag(values::SANDING_ACTIVE)),
    })
}

fn describe_safety_systems(train: &Train) -> Value {
    let repetition = train.signal_repetition().map(|state| {
        json!({
            "lamp": format!("{:?}", state.lamp),
            "seconds_to_acknowledge": state.seconds_to_acknowledge,
            "is_emergency_braking": state.is_emergency_braking,
        })
    });
    let speed_cause = train.safety_stop().filter(|cause| {
        matches!(
            cause,
            SafetyStop::ClosedSignalPassed | SafetyStop::TooFast | SafetyStop::BrakingTooWeak
        )
    });
    let speed_control = train.speed_control().map(|state| {
        json!({
            "permitted_kilometres_per_hour": state.permitted_kilometres_per_hour,
            "limit_kilometres_per_hour": state.limit_kilometres_per_hour,
            "target": state.target.map(|target| json!({
                "kilometres_per_hour": target.kilometres_per_hour,
                "distance": target.distance,
            })),
            "display": [state.auxiliary_display.as_str(), state.main_display.as_str()],
            "is_alarm_on": state.is_alarm_on,
            "emergency_cause": speed_cause
                .filter(|_| state.is_emergency_braking)
                .map(|cause| format!("{cause:?}")),
            "pass_button_lamp": format!("{:?}", state.pass_button_lamp),
        })
    });
    json!({
        "are_isolated": train.position(control_names::SAFETY_ISOLATION) == Some(1.0),
        "signal_repetition": repetition,
        "speed_control": speed_control,
    })
}

/// Distances are in metres, from the front of the train.
fn describe_trip(state: &GameState) -> Value {
    let simulation = &state.simulation;
    let Some((trip, train)) = simulation.trip().zip(simulation.player_train()) else {
        return Value::Null;
    };
    let front = train.front_distance();
    let describe_stop = |stop: &PathPlatform| {
        let platform = simulation.world.track.platform(stop.platform);
        json!({
            "platform": stop.platform,
            "station": platform.map(|platform| &platform.station),
            "track": platform.map(|platform| &platform.track),
            "side": stop.side,
            "distance_to_end": stop.end_distance - front,
        })
    };
    let assessment = simulation.assess_stop().map(|assessment| {
        json!({
            "stop_index": assessment.stop_index,
            "distance_to_end": assessment.distance_to_end,
            "is_whole_train_at_platform": assessment.is_whole_train_at_platform,
        })
    });
    let speed_limit = simulation.speed_limit();
    let lower_limit = trip
        .lower_limit_ahead(front, speed_limit.unwrap_or(f64::INFINITY))
        .map(|limit| {
            json!({
                "kilometres_per_hour": limit.kilometres_per_hour,
                "distance": limit.start_distance - front,
            })
        });
    let current_trip = state.current_trip.as_ref();
    let shunting = trip.shunting.as_ref().map(|end| {
        json!({
            "siding": simulation.shunting_destination().map(|(siding, _)| siding),
            "distance_to_end": end.end_distance - front,
            "joins": end.joins,
        })
    });
    json!({
        "clock": state.clock_text(),
        "route": state.loaded_route.as_ref().map(|route| &route.folder),
        "train": current_trip.map(|trip| &trip.train_name),
        "conditions": current_trip.map(|trip| trip.request.conditions()),
        "train_length": train.length(),
        "may_depart": simulation.may_depart(),
        "stops": trip.stops.iter().map(describe_stop).collect::<Vec<_>>(),
        "next_stop": trip.next_stop(front).map(describe_stop),
        "standing_at_stop": assessment,
        "speed_limit_kilometres_per_hour": speed_limit,
        "allowed_kilometres_per_hour": simulation.allowed_speed().map(|allowed| allowed.kilometres_per_hour),
        "next_lower_limit": lower_limit,
        "stopping_distance": simulation.stopping_distance(),
        "shunting": shunting,
    })
}

fn describe_simulation(simulation: &Simulation) -> Value {
    let trains: Vec<Value> = simulation
        .world
        .trains
        .iter()
        .map(|(&id, train)| {
            if Some(id) != simulation.player_train_id() {
                return describe_other_train(simulation, id, train);
            }
            let (position, _) = train
                .travel_path()
                .locate(&simulation.world.track, train.front_distance());
            json!({
                "id": id.0,
                "leading_end": match train.leading_end() {
                    VehicleEnd::Front => "front",
                    VehicleEnd::Rear => "rear",
                },
                "speed_kilometres_per_hour": train.speed() * 3.6,
                "front_distance": train.front_distance(),
                "path_length": train.travel_path().length(),
                "segment": position.segment.0,
                "segment_distance": position.distance,
                "coupling_candidate": simulation.coupling_candidate().map(|id| id.0),
                "vehicles": train
                    .vehicles
                    .iter()
                    .zip(simulation.vehicle_folders())
                    .map(|(vehicle, folder)| {
                        let mut described = describe_vehicle(vehicle);
                        described["folder"] = json!(folder);
                        described["length"] = json!(vehicle.shape.length);
                        described
                    })
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    let sidings: Vec<Value> = simulation
        .sidings()
        .into_iter()
        .map(|siding| {
            json!({
                "name": siding.name,
                "what_stands_there": siding.what_stands_there,
                "straight_distance_metres": siding.straight_distance,
            })
        })
        .collect();
    json!({
        "sidings": sidings,
        "paused": simulation.is_paused,
        "fast_forwarding": simulation.is_fast_forwarding(),
        "fast_forward_stop_reason": simulation.fast_forward_stop_reason(),
        "rail_adhesion": simulation.world.rail_adhesion,
        "trains": trains,
    })
}

fn train_name(simulation: &Simulation, id: TrainId) -> Option<&str> {
    if Some(id) == simulation.player_train_id() {
        return Some("player");
    }
    let train = simulation.day_traffic()?.trains.get(&id)?;
    Some(&train.name)
}

/// Without the detail of its vehicles.
fn describe_other_train(simulation: &Simulation, id: TrainId, train: &Train) -> Value {
    let pose = train
        .travel_path()
        .pose_at(&simulation.world.track, train.front_distance());
    let driver_state = simulation
        .world
        .ai_drivers
        .get(&id)
        .map(|driver| format!("{:?}", driver.state()));
    json!({
        "id": id.0,
        "name": train_name(simulation, id),
        "east": pose.position.x,
        "north": -pose.position.z,
        "speed_kilometres_per_hour": train.speed() * 3.6,
        "driver_state": driver_state,
    })
}

fn describe_traffic_summary(state: &GameState) -> Value {
    let simulation = &state.simulation;
    let day = simulation.day_traffic();
    json!({
        "level": state.current_trip.as_ref().map(|trip| trip.request.traffic),
        "train_count": day.map_or(0, |day| day.trains.len()),
        "departures_given_up": day.map_or(0, DayTraffic::given_up_count),
        "removed_trains": simulation.world.traffic.removed_trains.len(),
    })
}

fn describe_traffic(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let simulation = &game.state.simulation;
    let trains: Vec<Value> = simulation
        .world
        .trains
        .iter()
        .map(|(&id, train)| {
            let mut described = describe_other_train(simulation, id, train);
            described["next_stop"] = describe_next_stop(simulation, id, train);
            described["waits_for"] = simulation.world.train_wait(id).map_or(Value::Null, |wait| {
                json!({
                    "id": wait.waits_for.0,
                    "name": train_name(simulation, wait.waits_for),
                    "station": wait.platform.as_ref().map(|(station, _)| station),
                    "track": wait.platform.as_ref().map(|(_, track)| track),
                })
            });
            described
        })
        .collect();
    let mut reply = describe_traffic_summary(&game.state);
    reply["trains"] = trains.into();
    Ok(CommandOutput::Json(reply))
}

fn describe_next_stop(simulation: &Simulation, id: TrainId, train: &Train) -> Value {
    let world = &simulation.world;
    let Some(trip) = world.trips.get(&id) else {
        return Value::Null;
    };
    let Some(next) = trip.next_stop(train.front_distance()) else {
        return Value::Null;
    };
    let index = trip
        .stops
        .iter()
        .position(|stop| stop.end_distance == next.end_distance);
    // The times are those of the last stops of the trip.
    let place_in = |count: usize| index?.checked_sub(trip.stops.len().checked_sub(count)?);
    let planned = world.traffic.timetables.get(&id).and_then(|times| {
        let time = times.get(place_in(times.len())?)?;
        Some(time.arrival_seconds)
    });
    let expected = world
        .traffic
        .expected_arrivals
        .get(&id)
        .and_then(|times| times.get(place_in(times.len())?).copied())
        .filter(|seconds| seconds.is_finite());
    let platform = world.track.platform(next.platform);
    json!({
        "station": platform.map(|platform| &platform.station),
        "track": platform.map(|platform| &platform.track),
        "planned": planned.filter(|seconds| seconds.is_finite()).map(format_clock_time),
        "expected": expected.map(format_clock_time),
        "seconds_late": planned.zip(expected).map(|(planned, expected)| expected - planned),
    })
}

fn describe_vehicle(vehicle: &Vehicle) -> Value {
    let number = |name: &str| vehicle.number(name).unwrap_or(0.0);
    json!({
        "model": vehicle.shape.model,
        "goods": vehicle.goods(),
        "mass_kilograms": vehicle.mass_kilograms,
        "line_voltage_volts": number(values::LINE_VOLTAGE_VOLTS),
        "line_current_amperes": number(values::LINE_CURRENT_AMPERES),
        "traction_effort_newtons": number(values::TRACTION_EFFORT_NEWTONS),
        "electric_brake_effort_newtons": number(values::ELECTRIC_BRAKE_EFFORT_NEWTONS),
        "brake_pipe_bar": vehicle.brake_pipe_bar(),
        "motor_cylinder_bar": number(values::MOTOR_CYLINDER_BAR),
        "trailer_cylinder_bar": number(values::TRAILER_CYLINDER_BAR),
        "wheel_slip_metres_per_second": number(values::WHEEL_SLIP),
        "main_reservoir_bar": number(values::MAIN_RESERVOIR_BAR),
        "is_compressor_running": vehicle.flag(values::COMPRESSOR_RUNNING),
        "rear_coupler_force_newtons": vehicle.rear_coupler_force,
    })
}

fn no_train() -> ControlError {
    ControlError::new(400, "there is no train to drive: start a trip first")
}

fn describe_systems(train: &Train) -> Value {
    json!({
        "activity": train.activity().map(|(text, activity)| json!({ "text": text, "step": activity.step, "step_count": activity.step_count })),
        "blocked_by": train.blocked_by().collect::<Vec<_>>(),
        "vehicles": train
            .vehicles
            .iter()
            .enumerate()
            .map(|(index, vehicle)| describe_vehicle_systems(index, vehicle))
            .collect::<Vec<_>>(),
    })
}

fn describe_vehicle_systems(index: usize, vehicle: &Vehicle) -> Value {
    let systems = &vehicle.systems;
    let declaration = systems.declaration();
    json!({
        "index": index,
        "model": vehicle.shape.model,
        "failure": systems.failure(),
        "step_microseconds": systems.step_microseconds(),
        "controls": declaration
            .controls
            .iter()
            .enumerate()
            .map(|(control, declared)| json!({
                "name": declared.name,
                "title": declared.title,
                "group": declared.group,
                "fed_by": declared.fed_by,
                "kind": describe_control_kind(&declared.kind),
                "position": systems.position(control),
                "is_in_cab": declared.is_in_cab,
            }))
            .collect::<Vec<_>>(),
        "values": declaration
            .values
            .iter()
            .enumerate()
            .map(|(value, declared)| json!({
                "name": declared.name,
                "title": declared.title,
                "group": declared.group,
                "fed_by": declared.fed_by,
                "unit": match &declared.kind {
                    ValueKind::Number { unit } => Some(unit),
                    _ => None,
                },
                "value": describe_reading(systems.read(value)),
            }))
            .collect::<Vec<_>>(),
        "pipes": declaration
            .pipes
            .iter()
            .map(|pipe| json!({ "name": pipe.name, "bar": vehicle.pipe_bar(&pipe.name) }))
            .collect::<Vec<_>>(),
        "train_lines": declaration
            .train_lines
            .iter()
            .zip(&systems.output().train_lines)
            .map(|(name, number)| json!({ "name": name, "value": number }))
            .collect::<Vec<_>>(),
    })
}

fn describe_control_kind(kind: &ControlKind) -> Value {
    match kind {
        ControlKind::Lever { lowest, highest } => {
            json!({ "type": "lever", "lowest": lowest, "highest": highest })
        }
        ControlKind::Switch { positions } => json!({ "type": "switch", "positions": positions }),
        ControlKind::Button => json!({ "type": "button" }),
    }
}

fn describe_reading(reading: ValueReading) -> Value {
    match reading {
        ValueReading::Missing => Value::Null,
        ValueReading::Number(number) => json!(number),
        ValueReading::Flag(is_on) => json!(is_on),
        ValueReading::Lamp(lamp) => json!(format!("{lamp:?}")),
        ValueReading::Text(text) => json!(text.as_str()),
    }
}

fn describe_train_systems(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let train = game.state.simulation.player_train().ok_or_else(no_train)?;
    Ok(CommandOutput::Json(describe_systems(train)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemsRequest {
    #[serde(default)]
    vehicle: usize,
    #[serde(default)]
    controls: BTreeMap<String, Value>,
}

fn change_train_systems(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: SystemsRequest = parse_body(input)?;
    let state = &mut game.state;
    let train = state.simulation.player_train_mut().ok_or_else(no_train)?;
    let moves = checked_moves(train, &request)?;
    for (control, position) in moves {
        train.vehicles[request.vehicle]
            .systems
            .move_control(control, position)
            .map_err(refused)?;
    }
    state.update_view(Duration::ZERO);
    let train = state.simulation.player_train().ok_or_else(no_train)?;
    Ok(CommandOutput::Json(describe_systems(train)))
}

/// Finds every control and position of the request before one of them moves.
fn checked_moves(
    train: &Train,
    request: &SystemsRequest,
) -> Result<Vec<(usize, f64)>, ControlError> {
    let Some(vehicle) = train.vehicles.get(request.vehicle) else {
        return Err(ControlError::new(
            400,
            format!(
                "vehicle: expected a number below {}, got {}",
                train.vehicles.len(),
                request.vehicle
            ),
        ));
    };
    let systems = &vehicle.systems;
    let declaration = systems.declaration();
    request
        .controls
        .iter()
        .map(|(name, value)| -> Result<(usize, f64), ControlError> {
            let control = systems.control(name).ok_or_else(|| {
                let known: Vec<&str> = declaration
                    .controls
                    .iter()
                    .map(|control| control.name.as_str())
                    .collect();
                ControlError::new(
                    400,
                    format!(
                        "controls: no control named {name}, expected one of: {}",
                        known.join(", ")
                    ),
                )
            })?;
            let position = position_of(&declaration.controls[control], value)?;
            Ok((control, position))
        })
        .collect()
}

fn position_of(control: &ControlDeclaration, value: &Value) -> Result<f64, ControlError> {
    let position = match (&control.kind, value) {
        (ControlKind::Switch { positions }, Value::String(name)) => positions
            .iter()
            .position(|known| known == name)
            .map(|index| index as f64),
        (_, Value::Number(number)) => number.as_f64(),
        _ => None,
    };
    let is_valid = |position: &f64| match &control.kind {
        ControlKind::Lever { lowest, highest } => (*lowest..=*highest).contains(position),
        ControlKind::Switch { positions } => {
            position.fract() == 0.0 && (0.0..positions.len() as f64).contains(position)
        }
        ControlKind::Button => *position == 0.0 || *position == 1.0,
    };
    position.filter(is_valid).ok_or_else(|| {
        let expected = match &control.kind {
            ControlKind::Lever { lowest, highest } => {
                format!("a number from {lowest} to {highest}")
            }
            ControlKind::Switch { positions } => format!(
                "the name of a position ({}) or its number",
                positions.join(", ")
            ),
            ControlKind::Button => "0 or 1".to_owned(),
        };
        ControlError::new(
            400,
            format!(
                "controls.{}: expected {expected}, got {value}",
                control.name
            ),
        )
    })
}

fn describe_sound(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    Ok(CommandOutput::Json(json!({ "sound": game.state.sound })))
}

pub fn parse_body<T: DeserializeOwned>(input: &CommandInput) -> Result<T, ControlError> {
    serde_json::from_slice(&input.body)
        .map_err(|error| ControlError::new(400, format!("body: {error}")))
}

pub fn refused(error: anyhow::Error) -> ControlError {
    ControlError::new(400, format!("{error:#}"))
}

/// Replies once the train stands at its platform. The frames go on meanwhile.
fn start_trip(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    if game.state.editor.is_some() {
        return Err(ControlError::new(
            400,
            "a route is being edited: close it first, or use /editor/test",
        ));
    }
    let request: TripRequest = parse_body(input)?;
    request.weather_conditions().check().map_err(refused)?;
    game.state.begin_trip(request, &mut game.renderer);
    Ok(wait_for_trip())
}

fn save_trip(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let file = game.state.save_trip(false).map_err(refused)?;
    Ok(CommandOutput::Json(json!({ "file": file_name(&file) })))
}

fn file_name(file: &Path) -> String {
    file.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

fn describe_saves(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    game.state.read_saves();
    let saves: Vec<Value> = game
        .state
        .saves
        .iter()
        .map(|save| {
            json!({
                "file": file_name(&save.file),
                "saved_at": save
                    .saved_at
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |duration| duration.as_secs()),
                "line": save.line,
                "train": save.train,
                "place": save.place,
                "clock": format_clock_time(save.clock_seconds),
                "automatic": save.is_automatic,
                "fault": save.fault,
            })
        })
        .collect();
    Ok(CommandOutput::Json(json!({ "saves": saves })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResumeRequest {
    file: String,
}

fn resume_trip(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ResumeRequest = parse_body(input)?;
    let file = saves::save_named(&request.file).map_err(refused)?;
    game.state
        .resume_trip(&file, &mut game.renderer)
        .map_err(refused)?;
    Ok(wait_for_trip())
}

/// Until the loading screen is over.
fn wait_for_trip() -> CommandOutput {
    CommandOutput::Waiting(Waiting {
        is_over: |game| {
            if let Some(error) = loading_problem(&game.state) {
                let result = game.state.show_screen(Screen::Launcher).map_err(refused);
                return Some(result.and(Err(ControlError::new(400, error))));
            }
            let is_loading = game.state.screen == Screen::Loading;
            (!is_loading).then(|| Ok(driving_reply(&mut game.state)))
        },
        longest: Duration::from_secs(LONGEST_WAIT_SECONDS),
    })
}

fn change_controls(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let change: ControlChange = parse_body(input)?;
    game.state.change_controls(change).map_err(refused)?;
    Ok(driving_reply(&mut game.state))
}

fn change_cab(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    game.state.change_cab(&mut game.renderer).map_err(refused)?;
    Ok(driving_reply(&mut game.state))
}

fn couple(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    game.state.couple().map_err(refused)?;
    Ok(driving_reply(&mut game.state))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UncoupleRequest {
    after_vehicle: usize,
}

fn uncouple(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: UncoupleRequest = parse_body(input)?;
    game.state
        .uncouple(request.after_vehicle)
        .map_err(refused)?;
    Ok(driving_reply(&mut game.state))
}

fn describe_missions(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let simulation = &game.state.simulation;
    let offers: Vec<Value> = simulation
        .mission_offers()
        .into_iter()
        .map(|offer| {
            json!({
                "kind": offer.kind,
                "title": offer.title,
                "departure_seconds": offer.departure_seconds,
                "arrival_seconds": offer.arrival_seconds,
                "metres": offer.metres,
                "stop_count": offer.stop_count,
                "comes_from": offer.comes_from,
                "takes_over": offer.takes_over,
                "place": offer.place,
                "empty_metres": offer.empty_metres,
            })
        })
        .collect();
    let describe_mission = |mission: &Mission| {
        json!({
            "id": mission.id,
            "kind": mission.kind,
            "title": mission.title,
            "departure_seconds": mission.departure_seconds,
            "tasks": mission.tasks,
            "task_index": mission.task_index,
            "task": simulation
                .missions
                .task_of(&simulation.world, mission.id)
                .map(describe_task),
        })
    };
    Ok(CommandOutput::Json(json!({
        "offers": offers,
        "next_departure_seconds": simulation.next_departure_seconds(),
        "current": simulation.missions.current.as_ref().map(describe_mission),
        "present_task": simulation
            .missions
            .present_task(&simulation.world)
            .map(describe_task),
        "done": simulation.missions.done,
    })))
}

fn describe_task(task: PresentTask) -> Value {
    json!({
        "instruction": task.instruction,
        "planned_seconds": task.planned_seconds,
        "late_seconds": task.late_seconds,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TakeMissionRequest {
    index: usize,
}

fn take_mission(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: TakeMissionRequest = parse_body(input)?;
    let offer = game
        .state
        .simulation
        .mission_offers()
        .into_iter()
        .nth(request.index)
        .ok_or_else(|| ControlError::new(400, "index: there is no such offer"))?;
    game.state.take_mission(&offer).map_err(refused)?;
    // A lent train is only there once the world has run up to its departure.
    Ok(wait_for_transition())
}

/// Until the screen is no longer black for a jump.
fn wait_for_transition() -> CommandOutput {
    CommandOutput::Waiting(Waiting {
        is_over: |game| {
            let is_jumping = game.state.transition().is_some();
            (!is_jumping).then(|| Ok(driving_reply(&mut game.state)))
        },
        longest: Duration::from_secs(LONGEST_WAIT_SECONDS),
    })
}

fn describe_company(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    Ok(company_reply(&mut game.state))
}

fn company_reply(state: &mut GameState) -> CommandOutput {
    state.read_companies();
    let companies: Vec<Value> = state
        .companies
        .iter()
        .map(|company| {
            json!({
                "name": company.name,
                "money": company.money,
                "contract_count": company.contract_count,
                "place": company.place,
                "clock": format_clock_time(company.clock_seconds),
            })
        })
        .collect();
    let shop: Vec<Value> = state
        .shop_offers()
        .into_iter()
        .map(|offer| {
            json!({
                "id": offer.item.id,
                "name": offer.item.name,
                "consist": offer.item.consist,
                "price": offer.item.price,
                "description": offer.item.description,
                "refusal": offer.refusal,
            })
        })
        .collect();
    let owned_trains: Vec<Value> = state
        .owned_trains()
        .into_iter()
        .map(|owned| {
            json!({
                "train": owned.train.0,
                "description": owned.description,
                "place": owned.place,
                "metres": owned.metres,
                "refusal": owned.refusal,
                "is_driven": owned.is_driven,
            })
        })
        .collect();
    let transition = state.transition().map(|transition| {
        json!({ "title": transition.title, "clock": format_clock_time(transition.clock_seconds) })
    });
    CommandOutput::Json(json!({
        "company": state.company,
        "companies": companies,
        "shop": shop,
        "owned_trains": owned_trains,
        "area": state.area_figures(),
        "transition": transition,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewCompanyRequest {
    name: String,
    #[serde(default)]
    handling: HandlingChoice,
}

fn new_company(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: NewCompanyRequest = parse_body(input)?;
    game.state
        .new_company(&request.name, request.handling, &mut game.renderer)
        .map_err(refused)?;
    Ok(wait_for_trip())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContinueCompanyRequest {
    name: String,
}

fn continue_company(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ContinueCompanyRequest = parse_body(input)?;
    game.state.read_companies();
    let file = game
        .state
        .companies
        .iter()
        .find(|company| company.name == request.name)
        .map(|company| company.file.clone())
        .ok_or_else(|| ControlError::new(400, "name: there is no such company"))?;
    game.state
        .continue_company(&file, &mut game.renderer)
        .map_err(refused)?;
    Ok(wait_for_trip())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuyRequest {
    item: String,
}

fn buy(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: BuyRequest = parse_body(input)?;
    game.state.buy(&request.item).map_err(refused)?;
    Ok(company_reply(&mut game.state))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoardRequest {
    train: u32,
}

fn board_train(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: BoardRequest = parse_body(input)?;
    game.state
        .board_train(TrainId(request.train), &mut game.renderer)
        .map_err(refused)?;
    Ok(wait_for_transition())
}

fn run_debug_command(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let command: DebugCommand = parse_body(input)?;
    game.state.debug(command).map_err(refused)?;
    Ok(company_reply(&mut game.state))
}

fn unstuck(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    game.state.unstuck(&mut game.renderer).map_err(refused)?;
    Ok(wait_for_transition())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GiveUpMissionRequest {
    #[serde(default)]
    id: Option<u32>,
}

fn give_up_mission(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: GiveUpMissionRequest = parse_body(input)?;
    let missions = &game.state.simulation.missions;
    let id = match request.id {
        Some(number) => missions
            .accepted()
            .map(|mission| mission.id)
            .find(|&id| id.0 == number),
        None => missions.current.as_ref().map(|mission| mission.id),
    }
    .ok_or_else(|| ControlError::new(400, "id: there is no such mission"))?;
    game.state.give_up_mission(id);
    Ok(driving_reply(&mut game.state))
}

fn describe_contracts(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    Ok(contracts_reply(&game.state))
}

fn contracts_reply(state: &GameState) -> CommandOutput {
    let simulation = &state.simulation;
    let world = &simulation.world;
    let accepted: Vec<Value> = simulation
        .contracts
        .accepted
        .iter()
        .map(|contract| {
            json!({
                "id": contract.id.0,
                "title": contract.title,
                "kind": contract.kind,
                "wagons": wagon_labels(world, &contract.kind),
                "from": contract.from,
                "to": contract.to,
                "metres": contract.metres,
                "condition": contract.condition,
                "missing": simulation.contract_missing(contract.id),
                "instruction": simulation.contract_instruction(contract.id),
            })
        })
        .collect();
    let offers: Vec<Value> = simulation
        .contract_offers()
        .iter()
        .enumerate()
        .map(|(index, offer)| {
            json!({
                "index": index,
                "title": offer.title,
                "from": offer.from,
                "to": offer.to,
                "metres": offer.metres,
                "pay": offer.pay,
                "supply": format!("{:?}", offer.supply),
                "wagons": wagon_labels(world, &offer.kind),
            })
        })
        .collect();
    let done: Vec<Value> = simulation
        .contracts
        .done
        .iter()
        .map(|finished| {
            json!({
                "id": finished.id.0,
                "title": finished.title,
                "total": finished.total,
                "condition": finished.condition.share,
                "losses": finished.condition.losses,
                "is_given_up": finished.is_given_up,
            })
        })
        .collect();
    CommandOutput::Json(json!({ "accepted": accepted, "offers": offers, "done": done }))
}

fn wagon_labels(world: &World, kind: &ContractKind) -> Vec<String> {
    let ContractKind::Freight { wagons, .. } = kind else {
        return Vec::new();
    };
    wagons
        .iter()
        .filter_map(|&wagon| vehicle_label(world, wagon))
        .collect()
}

fn vehicle_label(world: &World, wagon: VehicleId) -> Option<String> {
    world
        .trains
        .values()
        .flat_map(|train| train.vehicles.iter())
        .find(|vehicle| vehicle.id == Some(wagon))?
        .label()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TakeContractRequest {
    offer: usize,
}

fn take_contract(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: TakeContractRequest = parse_body(input)?;
    let offer = game
        .state
        .simulation
        .contract_offers()
        .into_iter()
        .nth(request.offer)
        .ok_or_else(|| ControlError::new(400, "offer: there is no such offer"))?;
    game.state
        .execute(PlayerCommand::TakeContract(offer), &mut game.renderer)
        .map_err(refused)?;
    Ok(contracts_reply(&game.state))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContractRequest {
    id: u32,
}

fn hand_in_contract(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ContractRequest = parse_body(input)?;
    game.state
        .execute(
            PlayerCommand::HandInContract(ContractId(request.id)),
            &mut game.renderer,
        )
        .map_err(refused)?;
    Ok(contracts_reply(&game.state))
}

fn give_up_contract(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ContractRequest = parse_body(input)?;
    game.state
        .execute(
            PlayerCommand::GiveUpContract(ContractId(request.id)),
            &mut game.renderer,
        )
        .map_err(refused)?;
    Ok(contracts_reply(&game.state))
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum FootAction {
    LeaveCab,
    EnterCab,
    Couple,
    Uncouple,
    Walk,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FootRequest {
    action: FootAction,
    #[serde(default)]
    heading_degrees: f32,
    #[serde(default)]
    seconds: f32,
    #[serde(default)]
    is_running: bool,
}

fn act_on_foot(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: FootRequest = parse_body(input)?;
    let command = match request.action {
        FootAction::LeaveCab => PlayerCommand::LeaveCab,
        FootAction::EnterCab => PlayerCommand::EnterCab,
        FootAction::Couple => PlayerCommand::CoupleByHand,
        FootAction::Uncouple => PlayerCommand::UncoupleByHand,
        FootAction::Walk => {
            let duration = Duration::try_from_secs_f32(request.seconds)
                .map_err(|error| refused(error.into()))?;
            game.state
                .walk_by_script(request.heading_degrees, duration, request.is_running)
                .map_err(refused)?;
            return Ok(driving_reply(&mut game.state));
        }
    };
    game.state
        .execute(command, &mut game.renderer)
        .map_err(refused)?;
    Ok(driving_reply(&mut game.state))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NextTripRequest {
    #[serde(default)]
    destination: Option<PlatformId>,
    #[serde(default)]
    destination_station: Option<String>,
    #[serde(default)]
    stops: Vec<String>,
    #[serde(default)]
    plan_only: bool,
}

fn start_next_trip(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: NextTripRequest = parse_body(input)?;
    let simulation = &game.state.simulation;
    let destinations: Vec<PlatformId> = match (request.destination, &request.destination_station) {
        (Some(platform), None) => vec![platform],
        (None, Some(station)) => simulation
            .world
            .track
            .platforms()
            .iter()
            .filter(|platform| platform.station == *station)
            .map(|platform| platform.id)
            .collect(),
        _ => {
            return Err(ControlError::new(
                400,
                "destination or destination_station: expected one of them",
            ));
        }
    };
    if destinations.is_empty() {
        return Err(ControlError::new(
            400,
            "destination_station: no platform of the route has this station name",
        ));
    }
    let stops: Vec<&str> = request.stops.iter().map(String::as_str).collect();
    let plan = simulation
        .plan_next_trip(&destinations, &stops)
        .map_err(refused)?;
    if request.plan_only {
        return Ok(CommandOutput::Json(describe_plan(simulation, &plan)));
    }
    game.state
        .start_next_trip_without_fade(plan, &mut game.renderer)
        .map_err(refused)?;
    Ok(driving_reply(&mut game.state))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShuntingRequest {
    siding: String,
}

fn start_shunting(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ShuntingRequest = parse_body(input)?;
    let simulation = &game.state.simulation;
    let siding_index = simulation
        .sidings()
        .iter()
        .position(|siding| siding.name == request.siding)
        .ok_or_else(|| ControlError::new(400, "siding: the route has no siding of this name"))?;
    let plan = simulation.plan_shunting(siding_index).map_err(refused)?;
    game.state
        .start_next_trip_without_fade(plan, &mut game.renderer)
        .map_err(refused)?;
    Ok(driving_reply(&mut game.state))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PointRouteRequest {
    segment: SegmentId,
    distance: f64,
    /// Each with a segment and a distance.
    #[serde(default)]
    waypoints: Vec<(SegmentId, f64)>,
    #[serde(default)]
    check_only: bool,
}

fn start_route(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: PointRouteRequest = parse_body(input)?;
    let simulation = &game.state.simulation;
    let position = |segment: SegmentId, distance: f64| {
        let geometry = simulation.world.track.segment(segment);
        let length = geometry
            .ok_or_else(|| ControlError::new(400, "segment: the route has no segment of this id"))?
            .length();
        if !(0.0..=length).contains(&distance) {
            return Err(ControlError::new(400, "distance: outside the segment"));
        }
        Ok(TrackPosition { segment, distance })
    };
    let target = position(request.segment, request.distance)?;
    let waypoints = request
        .waypoints
        .iter()
        .map(|&(segment, distance)| position(segment, distance))
        .collect::<Result<Vec<_>, _>>()?;
    let answer = simulation
        .route_to_point(&waypoints, target)
        .ok_or_else(|| ControlError::new(400, "there is no train to drive"))?;
    let (name, choice, held_by, free_at_seconds, reason) = match answer {
        RouteAnswer::Free(choice) => ("free", Some(choice), None, None, None),
        RouteAnswer::Held {
            choice,
            by,
            free_at_seconds,
        } => ("held", Some(choice), by, free_at_seconds, None),
        RouteAnswer::Impossible { reason } => ("impossible", None, None, None, Some(reason)),
    };
    let reply = json!({
        "answer": name,
        "metres": choice.as_ref().map(|choice| choice.metres),
        "needs_cab_change": choice.as_ref().map(|choice| choice.plan.needs_cab_change),
        "joins": choice.as_ref().and_then(|choice| choice.joins),
        "is_rear_on_switch": choice.as_ref().map(|choice| choice.is_rear_on_switch),
        "arrival_seconds": choice.as_ref().and_then(|choice| Some(choice.expected?.arrival_seconds)),
        "wait_seconds": choice.as_ref().and_then(|choice| Some(choice.expected?.wait_seconds)),
        "held_by": held_by,
        "free_at_seconds": free_at_seconds,
        "reason": reason,
    });
    if !request.check_only {
        let choice = match choice {
            Some(choice) if name == "free" => choice,
            _ => {
                let refusal = reason.unwrap_or_else(|| match held_by {
                    Some(train) => format!("the way is held by train {}", train.0),
                    None => "the way is held".to_owned(),
                });
                return Err(ControlError::new(400, refusal));
            }
        };
        game.state
            .start_next_trip_without_fade(choice.plan, &mut game.renderer)
            .map_err(refused)?;
    }
    Ok(CommandOutput::Json(reply))
}

fn describe_plan(simulation: &Simulation, plan: &PlannedTrip) -> Value {
    let describe_platform = |id: PlatformId| {
        let platform = simulation.world.track.platform(id);
        json!({
            "platform": id,
            "station": platform.map(|platform| &platform.station),
            "track": platform.map(|platform| &platform.track),
        })
    };
    let times: Vec<Value> = plan
        .times
        .iter()
        .map(|time| {
            let mut described = describe_platform(time.platform);
            described["arrival_seconds"] = json!(time.arrival_seconds);
            described["departure_seconds"] = json!(time.departure_seconds);
            described["is_stop"] = json!(time.is_stop);
            described
        })
        .collect();
    json!({
        "needs_cab_change": plan.needs_cab_change,
        "stops": plan.trip.stops.iter().map(|stop| describe_platform(stop.platform)).collect::<Vec<_>>(),
        "times": times,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActionRequest {
    action: Action,
    #[serde(default)]
    held: Option<bool>,
}

fn perform_action(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let ActionRequest { action, held } = parse_body(input)?;
    match held {
        Some(is_held) if action.is_held() => game.state.input.hold_by_script(action, is_held),
        None if !action.is_held() => game.state.press(action).map_err(refused)?,
        Some(_) => {
            return Err(ControlError::new(
                400,
                "held: this action works once per press, leave this field out",
            ));
        }
        None => {
            return Err(ControlError::new(
                400,
                "held: expected true to hold this action, then false to release it",
            ));
        }
    }
    Ok(driving_reply(&mut game.state))
}

fn describe_signals(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let simulation = &game.state.simulation;
    let world = &simulation.world;
    let front = simulation.player_train().map_or(0.0, Train::front_distance);
    let mut step_start = 0.0;
    let path_steps: Vec<(DirectedSegment, f64)> = simulation
        .player_train()
        .iter()
        .flat_map(|train| train.travel_path().segments())
        .map(|step| {
            let start = step_start;
            step_start += world
                .track
                .segment(step.segment)
                .map_or(0.0, |segment| segment.length());
            (step, start)
        })
        .collect();
    let signals: Vec<Value> = world
        .track
        .signals()
        .iter()
        .map(|signal| {
            let segment = world.track.segment(signal.segment);
            let distance = path_steps.iter().find_map(|(step, start)| {
                if step.segment != signal.segment {
                    return None;
                }
                let from_entrance = match (step.direction, signal.direction) {
                    (Direction::Forward, TravelDirection::Forward) => signal.distance,
                    (Direction::Backward, TravelDirection::Backward) => {
                        segment?.length() - signal.distance
                    }
                    _ => return None,
                };
                Some(start + from_entrance - front)
            });
            let aspect = world.signalling.aspect(signal.id);
            json!({
                "id": signal.id,
                "name": signal.name,
                "kind": signal.kind,
                "segment": signal.segment,
                "segment_distance": signal.distance,
                "direction": signal.direction,
                "mount": signal.mount,
                "position": segment.map(|segment| segment.pose_at(signal.distance).position),
                "aspect": aspect.name,
                "lamps": aspect.lamps,
                "distance": distance,
            })
        })
        .collect();
    let switches: Vec<Value> = world
        .track
        .switches()
        .iter()
        .map(|node| {
            let state = world.signalling.switch_position(node.id);
            json!({
                "node": node.id,
                "position": state.map(|state| state.diverging_share()),
                "is_locked": state.map(|state| state.is_locked),
                "place": world.track.node(node.id).map(|place| place.position),
            })
        })
        .collect();
    let routes: Vec<Value> = world
        .signalling
        .routes()
        .map(|route| {
            json!({
                "train": route.train,
                "entry": route.entry,
                "exit": route.exit,
                "is_locked": route.is_locked,
            })
        })
        .collect();
    Ok(CommandOutput::Json(json!({
        "signals": signals,
        "switches": switches,
        "routes": routes,
    })))
}

fn describe_level_crossings(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let crossings: Vec<Value> = game
        .state
        .simulation
        .world
        .level_crossings
        .iter()
        .map(|crossing| {
            json!({
                "id": crossing.id,
                "state": crossing.state(),
                "lowered_share": crossing.lowered_share(1.0),
                "are_lights_on": crossing.are_lights_on(),
                "is_bell_ringing": crossing.is_bell_ringing(),
                "segments": crossing.segments().collect::<Vec<_>>(),
                "position": crossing.position,
            })
        })
        .collect();
    Ok(CommandOutput::Json(json!({ "level_crossings": crossings })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignalLookRequest {
    #[serde(default)]
    id: Option<SignalId>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default = "usual_signal_distance")]
    distance: f64,
}

fn usual_signal_distance() -> f64 {
    100.0
}

fn look_at_signal(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: SignalLookRequest = parse_body(input)?;
    if !request.distance.is_finite() {
        return Err(ControlError::new(400, "distance: expected a number"));
    }
    let state = &mut game.state;
    let track = &state.simulation.world.track;
    let signal = track
        .signals()
        .iter()
        .find(|signal| match (&request.id, &request.name) {
            (Some(id), _) => signal.id == *id,
            (None, Some(name)) => signal.name == *name,
            (None, None) => false,
        });
    let found = signal.and_then(|signal| {
        let eye = driver_eye(track, signal, request.distance)?;
        let foot = driver_eye(track, signal, 0.0)?;
        let target = state.signal_scenery.middle_of(signal.id);
        Some((eye, target.unwrap_or(foot)))
    });
    let Some((eye, target)) = found else {
        return Err(ControlError::new(
            400,
            "id or name: expected one of the signals listed by /signals, on the route of a trip",
        ));
    };
    state.scene.camera.position = eye;
    state.scene.camera.look_at(target);
    state.cameras.select(View::Free);
    state.cameras.cut();
    state.update_view(Duration::ZERO);
    Ok(CommandOutput::Json(
        json!({ "camera": describe_camera(&state.scene.camera) }),
    ))
}

const DEFAULT_SWITCH_DISTANCE_METRES: f64 = 3000.0;

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct SwitchListRequest {
    within: Option<f64>,
}

fn switch_list_within(input: &CommandInput) -> Result<f64, ControlError> {
    if let Some((_, value)) = input.query.iter().find(|(name, _)| name == "within") {
        return value.parse::<f64>().map_err(|_| {
            ControlError::new(400, format!("within: expected metres, got \"{value}\""))
        });
    }
    let request: SwitchListRequest = if input.body.is_empty() {
        SwitchListRequest::default()
    } else {
        parse_body(input)?
    };
    Ok(request.within.unwrap_or(DEFAULT_SWITCH_DISTANCE_METRES))
}

fn switch_position_name(position: SwitchPosition) -> &'static str {
    match position {
        SwitchPosition::Through => "through",
        SwitchPosition::Diverging => "diverging",
    }
}

fn describe_switches(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let within = switch_list_within(input)?;
    let simulation = &game.state.simulation;
    let world = &simulation.world;
    let train_position = simulation.player_train().map(|train| {
        train
            .travel_path()
            .pose_at(&world.track, train.front_distance())
            .position
    });
    let switches: Vec<Value> = world
        .track
        .switches()
        .iter()
        .filter_map(|node| {
            let place = world.track.node(node.id)?;
            let distance = train_position.map(|position| place.position.distance(position));
            if distance.is_some_and(|metres| metres > within) {
                return None;
            }
            let state = world.signalling.switch_position(node.id);
            Some(json!({
                "node": node.id,
                "position": state.map(|state| switch_position_name(state.position)),
                "is_moving": state.map(|state| state.moved_share < 1.0),
                "east": place.position.x,
                "north": -place.position.z,
                "distance_metres": distance,
            }))
        })
        .collect();
    Ok(CommandOutput::Json(json!({ "switches": switches })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThrowSwitchRequest {
    node: NodeId,
}

fn throw_switch(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ThrowSwitchRequest = parse_body(input)?;
    let position = game
        .state
        .simulation
        .throw_switch(request.node)
        .map_err(refused)?;
    Ok(CommandOutput::Json(json!({
        "node": request.node,
        "position": switch_position_name(position),
    })))
}

fn describe_way(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let simulation = &game.state.simulation;
    let train = simulation.player_train_id().ok_or_else(no_train)?;
    let [ahead, behind] = simulation.world.present_ways(train).ok_or_else(no_train)?;
    let track = &simulation.world.track;
    Ok(CommandOutput::Json(json!({
        "ahead": describe_way_path(track, &ahead),
        "behind": describe_way_path(track, &behind),
    })))
}

fn describe_way_path(track: &Track, path: &railer_sim::track::Path) -> Value {
    let mut extended = path.clone();
    extended.extend_ahead(track, 1.0);
    json!({
        "length_metres": path.length(),
        "ends_at_track_end": extended.length() <= path.length(),
        "switches": switches_met(track, path),
    })
}

fn switches_met(track: &Track, path: &railer_sim::track::Path) -> Vec<Value> {
    let steps: Vec<DirectedSegment> = path.segments().collect();
    steps
        .windows(2)
        .filter_map(|pair| {
            let leaving = exit_end(pair[0]);
            let entering = entrance_end(pair[1]);
            track.switches().iter().find_map(|node| {
                let NodeKind::Switch {
                    stem,
                    through,
                    diverging,
                } = node.kind
                else {
                    return None;
                };
                let branch = if leaving == stem {
                    entering
                } else if entering == stem {
                    leaving
                } else {
                    return None;
                };
                let position = if branch == through {
                    SwitchPosition::Through
                } else if branch == diverging {
                    SwitchPosition::Diverging
                } else {
                    return None;
                };
                Some(json!({
                    "node": node.id,
                    "position": switch_position_name(position),
                }))
            })
        })
        .collect()
}

fn exit_end(step: DirectedSegment) -> SegmentEnd {
    match step.direction {
        Direction::Forward => SegmentEnd::End(step.segment),
        Direction::Backward => SegmentEnd::Start(step.segment),
    }
}

fn entrance_end(step: DirectedSegment) -> SegmentEnd {
    match step.direction {
        Direction::Forward => SegmentEnd::Start(step.segment),
        Direction::Backward => SegmentEnd::End(step.segment),
    }
}

fn describe_cab(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    cab_reply(&game.state)
}

fn cab_reply(state: &GameState) -> CommandResult {
    let cab = state.known_cab().map_err(refused)?;
    let Some(train) = state.simulation.player_train() else {
        return Err(ControlError::new(
            400,
            "there is no train to drive: start a trip first",
        ));
    };
    let parts: Vec<Value> = cab
        .parts()
        .iter()
        .map(|part| {
            let kind = part.function.kind();
            let has_position = matches!(kind, PartKind::Lever | PartKind::Button | PartKind::Gauge);
            json!({
                "node": part.node_name,
                "represents": part.function,
                "kind": kind,
                "title": part.function.title(train),
                "state": part.function.describe(train),
                "position": has_position.then(|| part.position(train, false)),
            })
        })
        .collect();
    Ok(CommandOutput::Json(json!({
        "folder": cab.folder(),
        "eye_point": cab.eye_point,
        "parts": parts,
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CabClickRequest {
    node: String,
    #[serde(default)]
    notches: Option<i32>,
}

fn click_cab_part(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: CabClickRequest = parse_body(input)?;
    let state = &mut game.state;
    state
        .click_cab_part(&request.node, request.notches)
        .map_err(refused)?;
    state.update_view(Duration::ZERO);
    cab_reply(state)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CabHoverRequest {
    node: Option<String>,
}

fn hover_cab_part(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: CabHoverRequest = parse_body(input)?;
    let state = &mut game.state;
    state
        .hover_cab_part(request.node.as_deref())
        .map_err(refused)?;
    state.update_view(Duration::ZERO);
    cab_reply(state)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewRequest {
    view: View,
    /// Counted from 1, at the front of the train.
    #[serde(default)]
    car: Option<usize>,
    /// Of the head of the driver.
    #[serde(default)]
    yaw_degrees: Option<f32>,
    #[serde(default)]
    pitch_degrees: Option<f32>,
    #[serde(default)]
    zoom: Option<f32>,
}

fn choose_view(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let state = &mut game.state;
    let request: ViewRequest = parse_body(input)?;
    if let Some(car) = request.car {
        let car_count = state.simulation.player_train().map_or(0, car_count);
        if !(1..=car_count).contains(&car) {
            return Err(ControlError::new(
                400,
                format!("car: expected a number from 1 to {car_count}, got {car}"),
            ));
        }
        state.cameras.choose_car(car - 1);
    }
    if request.yaw_degrees.is_some() || request.pitch_degrees.is_some() {
        if request.view != View::Cab {
            return Err(ControlError::new(
                400,
                "yaw_degrees and pitch_degrees: only for the cab view".to_owned(),
            ));
        }
        state
            .cameras
            .turn_head(request.yaw_degrees, request.pitch_degrees)
            .map_err(refused)?;
    }
    if let Some(zoom) = request.zoom {
        state.cameras.zoom_cab(zoom).map_err(refused)?;
    }
    if request.view == View::OnFoot {
        return Err(ControlError::new(
            400,
            "use /foot with leave_cab".to_owned(),
        ));
    }
    state.cameras.select(request.view);
    Ok(driving_reply(state))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScreenRequest {
    screen: Screen,
    #[serde(default)]
    options_page: Option<OptionsPage>,
}

fn choose_screen(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ScreenRequest = parse_body(input)?;
    game.state.show_screen(request.screen).map_err(refused)?;
    if let Some(page) = request.options_page {
        game.state.options_page = page;
    }
    Ok(driving_reply(&mut game.state))
}

/// The scene is updated too, so that a screenshot shows the result even without a new frame.
fn driving_reply(state: &mut GameState) -> CommandOutput {
    state.update_view(Duration::ZERO);
    CommandOutput::Json(json!({
        "screen": state.screen,
        "trip": describe_trip(state),
        "controls": describe_controls(state),
        "view": describe_view(state),
        "panels": state.panels,
    }))
}

fn place_train(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: TrainRequest = parse_body(input)?;
    game.state
        .place_train(&request, &mut game.renderer)
        .map_err(refused)?;
    Ok(simulation_reply(&mut game.state))
}

fn control_time(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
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
    let state = &mut game.state;
    if let Some(is_paused) = is_paused {
        state.simulation.is_paused = is_paused;
    }
    state.simulation.run_steps(step_count.unwrap_or(0) as u32);
    Ok(simulation_reply(state))
}

/// The scene is updated too, so that a screenshot shows the result even without a new frame.
fn simulation_reply(state: &mut GameState) -> CommandOutput {
    state.update_view(Duration::ZERO);
    CommandOutput::Json(json!({ "simulation": describe_simulation(&state.simulation) }))
}

fn control_fast_forward(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let fields = parse_fields(&input.body, &["on"])?;
    let is_on = fields
        .get("on")
        .map(|value| parse_boolean("on", value))
        .transpose()?;
    let state = &mut game.state;
    match is_on {
        Some(true) => state.simulation.start_fast_forward().map_err(refused)?,
        Some(false) => state.simulation.stop_fast_forward(),
        None => {}
    }
    Ok(CommandOutput::Json(json!({
        "is_on": state.simulation.is_fast_forwarding(),
        "clock": state.clock_text(),
        "stop_reason": state.simulation.fast_forward_stop_reason(),
    })))
}

fn start_fast_run(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: FastRunRequest = parse_body(input)?;
    game.state
        .start_fast_run(&request, &game.renderer)
        .map_err(refused)?;
    Ok(driving_reply(&mut game.state))
}

fn describe_fast_run(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let state = &game.state;
    let Some((run, trip)) = state.fast_run.as_ref().zip(state.simulation.trip()) else {
        return Err(ControlError::new(
            400,
            "there is no fast run on this trip: start one with /fast_run",
        ));
    };
    let summary = run.summary(&trip.path, &state.simulation.world.track);
    Ok(CommandOutput::Json(json!({ "fast_run": summary })))
}

fn describe_rendering(state: &GameState, renderer: &Renderer) -> Value {
    json!({
        "can_measure_passes": renderer.can_measure_passes(),
        "gpu_budget_ms": GPU_BUDGET_MILLISECONDS,
        "passes": describe_passes(renderer),
        "quality": describe_quality(renderer),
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

fn describe_quality(renderer: &Renderer) -> Value {
    let (drawn_width, drawn_height) = renderer.drawn_size();
    json!({
        "level": renderer.quality(),
        "upscaling": renderer.upscaling(),
        "drawn_width": drawn_width,
        "drawn_height": drawn_height,
    })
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
        "debug_panel": state.panels.rendering_time,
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

fn take_screenshot(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let RunningGame {
        state,
        renderer,
        interface: game_interface,
        ..
    } = game;
    let (default_width, default_height) = renderer.window_image_size();
    let width = pixel_count(input, "width")?.unwrap_or(default_width);
    let height = pixel_count(input, "height")?.unwrap_or(default_height);
    let is_smoothed = is_asked(input, "anti_aliasing")?;
    state.load_whole_view(renderer);
    state.update_view(Duration::ZERO);
    game_interface.cab_screens.draw(state, renderer);
    let interface = is_asked(input, "interface")?
        .then(|| game_interface.run_for_screenshot(width, height, state, renderer));
    // The camera of the editor depends on the size of the image and on the panels.
    if interface.is_some()
        && state.screen == Screen::Editor
        && let Some(camera) = game_interface.editor_camera()
    {
        state.scene.camera = camera;
    }
    state.prepare_image(renderer);
    renderer
        .take_screenshot(&state.scene, width, height, interface, is_smoothed)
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

/// False when the parameter is not given.
fn is_asked(input: &CommandInput, name: &str) -> Result<bool, ControlError> {
    let parameter = input.query.iter().find(|(given, _)| given == name);
    match parameter.map(|(_, value)| value.as_str()) {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(value) => Err(ControlError::new(
            400,
            format!("{name}: expected true or false, got \"{value}\""),
        )),
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct WaitRequest {
    seconds: u64,
}

impl Default for WaitRequest {
    fn default() -> Self {
        Self { seconds: 120 }
    }
}

fn wait_for_loading(input: &CommandInput, _game: &mut RunningGame) -> CommandResult {
    let request = if input.body.is_empty() {
        WaitRequest::default()
    } else {
        parse_body(input)?
    };
    if request.seconds > LONGEST_WAIT_SECONDS {
        return Err(ControlError::new(
            400,
            format!(
                "seconds: expected at most {LONGEST_WAIT_SECONDS}, got {}",
                request.seconds
            ),
        ));
    }
    Ok(CommandOutput::Waiting(Waiting {
        is_over: |game| {
            if let Some(problem) = loading_problem(&game.state) {
                return Some(Err(ControlError::new(400, problem)));
            }
            // Much faster than a little during each frame.
            game.state.load_whole_view(&mut game.renderer);
            game.state
                .is_everything_loaded()
                .then(|| Ok(CommandOutput::Json(json!({ "screen": game.state.screen }))))
        },
        longest: Duration::from_secs(request.seconds),
    }))
}

fn loading_problem(state: &GameState) -> Option<String> {
    let error = state.loading.as_ref()?.error.as_ref()?;
    Some(format!("{}: {}", error.title, error.causes.join(": ")))
}

fn move_camera(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let state = &mut game.state;
    state.scene.camera = changed_camera(state.scene.camera, &input.body)?;
    match &mut state.photo {
        Some(photo) => {
            let field_of_view = state.scene.camera.vertical_field_of_view.to_degrees();
            photo.values.field_of_view =
                f64::from(field_of_view).clamp(*FIELDS_OF_VIEW.start(), *FIELDS_OF_VIEW.end());
            state.scene.camera_cut_count = state.scene.camera_cut_count.wrapping_add(1);
        }
        None => {
            state.cameras.select(View::Free);
            state.cameras.cut();
        }
    }
    state.update_view(Duration::ZERO);
    Ok(CommandOutput::Json(
        json!({ "camera": describe_camera(&state.scene.camera) }),
    ))
}

/// Null while photo mode is closed.
fn describe_photo(state: &GameState) -> Value {
    let Some(photo) = &state.photo else {
        return Value::Null;
    };
    let mut description = json!(photo.values);
    description["time"] = json!(format_clock_time(photo.values.time));
    description["focus_at"] = json!(photo.focus_place);
    description["interface_hidden"] = json!(photo.is_interface_hidden);
    description["save_problem"] = match &photo.save_result {
        Some(Err(problem)) => json!(problem),
        _ => Value::Null,
    };
    description
}

fn change_photo(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let field_names = [
        "field_of_view",
        "exposure",
        "depth_of_field",
        "focus_distance",
        "aperture",
        "time",
        "weather",
        "image_size",
        "focus_at",
        "interface_hidden",
        "reset",
    ];
    let mut fields = if input.body.is_empty() {
        Map::new()
    } else {
        parse_fields(&input.body, &field_names)?
    };
    let focus_place = fields
        .remove("focus_at")
        .map(|value| {
            serde_json::from_value::<Vec2>(value.clone())
                .ok()
                .filter(|place| place.cmpge(Vec2::ZERO).all() && place.cmple(Vec2::ONE).all())
                .ok_or_else(|| {
                    ControlError::new(
                        400,
                        format!("focus_at: expected two numbers from 0 to 1, got {value}"),
                    )
                })
        })
        .transpose()?;
    let mut remove_boolean = |name: &str| {
        fields
            .remove(name)
            .map(|value| parse_boolean(name, &value))
            .transpose()
    };
    let is_interface_hidden = remove_boolean("interface_hidden")?;
    let is_reset = remove_boolean("reset")?;

    let RunningGame {
        state, renderer, ..
    } = game;
    state.show_screen(Screen::Photo).map_err(refused)?;
    if is_reset == Some(true) {
        state.reset_photo().map_err(refused)?;
    }
    // Opening and resetting focus on the middle of the view: a distance that is given comes after.
    state.update_view(Duration::ZERO);
    state.measure_photo_focus(renderer);
    let mut changed = json!(state.open_photo().map_err(refused)?.values);
    for (name, value) in fields {
        changed[&name] = match (name.as_str(), value.as_str()) {
            ("time", Some(time)) => json!(parse_clock_time(time).map_err(refused)?),
            ("time", None) => {
                return Err(ControlError::new(
                    400,
                    format!("time: expected HH:MM, such as 08:30, got {value}"),
                ));
            }
            _ => value,
        };
    }
    let values: PhotoValues = serde_json::from_value(changed)
        .map_err(|error| ControlError::new(400, format!("body: {error}")))?;
    state.change_photo(values).map_err(refused)?;
    let photo = state.open_photo().map_err(refused)?;
    if let Some(place) = focus_place {
        photo.focus_on(place);
    }
    if let Some(is_hidden) = is_interface_hidden {
        photo.is_interface_hidden = is_hidden;
    }
    state.update_view(Duration::ZERO);
    state.measure_photo_focus(renderer);
    Ok(CommandOutput::Json(
        json!({ "screen": state.screen, "photo": describe_photo(state) }),
    ))
}

fn save_photo(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let RunningGame {
        state,
        renderer,
        interface,
        ..
    } = game;
    interface.cab_screens.draw(state, renderer);
    let (reply_sender, reply_receiver) = mpsc::channel();
    state
        .save_photo(Some(reply_sender), renderer)
        .map_err(refused)?;
    Ok(CommandOutput::SavedPhoto(reply_receiver))
}

fn close_photo(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    game.state.open_photo().map_err(refused)?;
    game.state.show_screen(Screen::Driving).map_err(refused)?;
    Ok(driving_reply(&mut game.state))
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

fn change_weather(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let fields = parse_fields(
        &input.body,
        &["cloud_coverage", "fog_density", "wind", "rain", "wetness"],
    )?;
    let mut changed = json!(game.state.scene.weather);
    for (name, value) in fields {
        changed[name] = value;
    }
    let weather: WeatherConditions = serde_json::from_value(changed)
        .map_err(|error| ControlError::new(400, format!("body: {error}")))?;
    weather.check().map_err(refused)?;
    game.state.set_weather(weather);
    Ok(CommandOutput::Json(json!({ "weather": weather })))
}

fn switch_passes(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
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
        game.renderer.switch_pass(pass, is_on);
    }
    Ok(CommandOutput::Json(
        json!({ "passes": describe_passes(&game.renderer) }),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QualityRequest {
    #[serde(default)]
    level: Option<Quality>,
    #[serde(default)]
    upscaling: Option<Upscaling>,
}

fn change_quality(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: QualityRequest = parse_body(input)?;
    if request.level.is_none() && request.upscaling.is_none() {
        return Err(ControlError::new(
            400,
            "body: expected at least one of level, upscaling",
        ));
    }
    let settings = &mut game.state.settings;
    if let Some(quality) = request.level {
        settings.choose_quality(quality);
    }
    if let Some(upscaling) = request.upscaling {
        settings.upscaling = upscaling;
    }
    game.renderer
        .set_quality(settings.quality, settings.upscaling);
    Ok(CommandOutput::Json(
        json!({ "quality": describe_quality(&game.renderer) }),
    ))
}

fn change_profile(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let mut names = vec!["name"];
    names.extend(PROFILE_VALUES.iter().map(|value| value.name));
    let fields = parse_fields(&input.body, &names)?;

    let renderer = &mut game.renderer;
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

fn change_display(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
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
    let material_test = read_field("material_test")?;
    let RunningGame {
        state, renderer, ..
    } = game;
    if let Some(is_shown) = ground_grid {
        renderer.is_ground_grid_shown = is_shown;
    }
    if let Some(is_open) = debug_panel {
        state.panels.rendering_time = is_open;
    }
    if let Some(is_shown) = material_test {
        renderer.is_material_test_shown = is_shown;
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

fn quit(_input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    game.state.quit_requested = true;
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
