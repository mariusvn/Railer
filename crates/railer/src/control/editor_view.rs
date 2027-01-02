//! What the interface of the editor shows, in the control API. With `/screenshot?interface=true`,
//! every state of the mockups can be looked at.

use std::time::Duration;

use glam::DVec2;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::RunningGame;
use crate::control::commands::{
    Command, CommandInput, CommandOutput, CommandResult, ControlError, parse_body, refused,
};
use crate::control::editor::edited;
use railer_editor::Editor;
use railer_editor::overlay::{Overlay, height_of_ground};
use railer_editor::survey::{plan, world};
use railer_editor::view::{Destination, EditorWindow, Mode, SCALES, Tool};
use railer_editor_interface::track_heading;

pub static EDITOR_VIEW_COMMANDS: &[Command] = &[Command {
    method: "POST",
    path: "/editor/view",
    query_parameters: &[],
    description: "Changes what the interface of the editor shows, and describes it. Fields, all optional ({} only describes): mode (track, profile, terrain, scenery, yards), tool (select, draw, parallel, switch, cut, signal, sign, gradient_point, bridge, tunnel, object, structure, building, platform, vegetation, catenary, terrain_rectangle, terrain_ellipse, terrain_polygon, terrain_path, siding, yard, among those of the mode), view (top, 3d), centre ([east, north]), metres_per_point, heading_degrees and tilt_degrees (of the 3D view), frame (true shows the selection, or the whole route), layers, properties, problems, profile (true or false for each panel), profile_range ([start, end] in metres along its line), follow_view, vertical_scale (0 for the largest that fits), earth_moved (colours of the terrain function), missing_structures (true lists them in place of the layers, in the scenery function), current_layer, problem (its number in /editor/problems, from 0), window (none, menu, open_route, leave, import, import_result, test_drive), and for the selected terrain layer: open_effect (number of the effect whose settings are open, -1 for none), chosen_point (of its path, -1 for none), shows_paint (painted places drawn over the photo).",
    example_arguments: r#"-d '{"mode":"profile","view":"top","problem":0}'"#,
    handler: change_view,
}];

/// A field left out keeps its value.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ViewRequest {
    mode: Option<Mode>,
    tool: Option<Tool>,
    view: Option<ViewName>,
    centre: Option<[f64; 2]>,
    metres_per_point: Option<f64>,
    heading_degrees: Option<f64>,
    tilt_degrees: Option<f64>,
    frame: bool,
    layers: Option<bool>,
    properties: Option<bool>,
    problems: Option<bool>,
    profile: Option<bool>,
    profile_range: Option<[f64; 2]>,
    follow_view: Option<bool>,
    vertical_scale: Option<u32>,
    earth_moved: Option<bool>,
    current_layer: Option<String>,
    problem: Option<usize>,
    window: Option<WindowName>,
    open_effect: Option<i64>,
    chosen_point: Option<i64>,
    shows_paint: Option<bool>,
    missing_structures: Option<bool>,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq)]
enum ViewName {
    #[serde(rename = "top")]
    Top,
    #[serde(rename = "3d")]
    Tilted,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum WindowName {
    None,
    Menu,
    OpenRoute,
    Leave,
    Import,
    ImportResult,
    TestDrive,
}

impl WindowName {
    fn window(self) -> Option<EditorWindow> {
        match self {
            Self::None => None,
            Self::Menu => Some(EditorWindow::Menu),
            Self::OpenRoute => Some(EditorWindow::OpenRoute),
            Self::Leave => Some(EditorWindow::Leave(Destination::Launcher)),
            Self::Import => Some(EditorWindow::Import {
                shows_result: false,
            }),
            Self::ImportResult => Some(EditorWindow::Import { shows_result: true }),
            Self::TestDrive => Some(EditorWindow::TestDrive),
        }
    }
}

fn wrong_value(message: String) -> ControlError {
    ControlError::new(400, message)
}

fn change_view(input: &CommandInput, game: &mut RunningGame) -> CommandResult {
    let request: ViewRequest = parse_body(input)?;
    let editor = edited(game)?;
    // Everything is checked before anything changes.
    let mode = request.mode.unwrap_or(editor.view.mode);
    if let Some(tool) = request.tool
        && !mode.tools().contains(&tool)
    {
        return Err(wrong_value(format!(
            "tool: expected one of {}",
            json!(mode.tools())
        )));
    }
    if let Some(scale) = request.metres_per_point
        && !SCALES.contains(&scale)
    {
        return Err(wrong_value(format!(
            "metres_per_point: expected a number from {} to {}, got {scale}",
            SCALES.start(),
            SCALES.end()
        )));
    }
    if let Some(index) = request.problem {
        let problems = editor.find_problems();
        let problem = problems.get(index).cloned().ok_or_else(|| {
            let count = problems.len();
            wrong_value(format!("problem: expected a number below {count}"))
        })?;
        editor.show_problem(problem).map_err(refused)?;
    }
    change_viewpoint(editor, &request);

    let view = &mut editor.view;
    if request.mode.is_some() {
        view.choose_mode(mode);
    }
    if let Some(tool) = request.tool {
        view.choose_tool(tool);
    }
    for (is_open, new) in [
        (&mut view.panels.layers, request.layers),
        (&mut view.panels.properties, request.properties),
        (&mut view.panels.problems, request.problems),
        (&mut view.panels.profile, request.profile),
        (&mut view.shows_earth_moved, request.earth_moved),
        (
            &mut view.shows_missing_structures,
            request.missing_structures,
        ),
        (&mut view.profile.is_following, request.follow_view),
    ] {
        *is_open = new.unwrap_or(*is_open);
    }
    if let Some([start, end]) = request.profile_range {
        view.profile.is_following = false;
        (view.profile.start, view.profile.end) = (start, end);
    }
    if let Some(scale) = request.vertical_scale {
        view.profile.vertical_scale = Some(scale).filter(|scale| *scale > 0);
    }
    if request.current_layer.is_some() {
        view.current_layer = request.current_layer;
    }
    if let Some(window) = request.window {
        view.window = window.window();
    }
    // A negative number chooses none.
    if let Some(number) = request.open_effect {
        view.terrain.open_effect = usize::try_from(number).ok();
    }
    if let Some(number) = request.chosen_point {
        view.terrain.chosen_point = usize::try_from(number).ok();
    }
    view.terrain.shows_paint = request.shows_paint.unwrap_or(view.terrain.shows_paint);
    let description = describe_view(editor);
    game.state.update_view(Duration::ZERO);
    Ok(CommandOutput::Json(description))
}

fn change_viewpoint(editor: &mut Editor, request: &ViewRequest) {
    if let Some(centre) = request.centre {
        let centre = DVec2::from_array(centre);
        editor.view.viewpoint.centre = world(centre, height_of_ground(editor, centre));
    }
    if let Some(name) = request.view {
        let heading = track_heading(&Overlay::new(editor), &editor.view);
        let is_tilted = name == ViewName::Tilted;
        editor.view.viewpoint.set_tilted(is_tilted, heading);
    }
    // The closest one depends on the view.
    if let Some(scale) = request.metres_per_point {
        editor.view.viewpoint.set_scale(scale);
    }
    if let Some(heading) = request.heading_degrees {
        editor.view.viewpoint.heading = heading.to_radians();
    }
    if let Some(tilt) = request.tilt_degrees {
        editor.view.viewpoint.set_tilt(tilt.to_radians());
    }
    // A chosen place wins over the first look at the route.
    editor.view.must_frame = request.frame || (editor.view.must_frame && request.centre.is_none());
}

fn describe_view(editor: &Editor) -> Value {
    let view = &editor.view;
    let viewpoint = view.viewpoint;
    json!({
        "view": {
            "mode": view.mode,
            "tool": view.tool,
            "view": if viewpoint.is_tilted { "3d" } else { "top" },
            "centre": plan(viewpoint.centre),
            "metres_per_point": viewpoint.metres_per_point,
            "heading_degrees": viewpoint.heading.to_degrees(),
            "tilt_degrees": viewpoint.tilt.to_degrees(),
            "panels": view.panels,
            "profile": view.profile,
            "earth_moved": view.shows_earth_moved,
            "missing_structures": view.shows_missing_structures,
            "current_layer": view.current_layer,
            "shown_problem": view.shown_problem.as_ref().map(|problem| &problem.text),
            "window": view.window,
            "open_effect": view.terrain.open_effect,
            "chosen_point": view.terrain.chosen_point,
            "shows_paint": view.terrain.shows_paint,
            "message": view.message,
            "failure": view.failure,
        }
    })
}
