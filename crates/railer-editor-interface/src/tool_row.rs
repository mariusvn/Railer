//! The tools of the chosen function, their options and what they expect.

use std::fs;
use std::path::Path;

use egui::{Align, Align2, Color32, CornerRadius, Key, Layout, Rect, Ui, pos2, vec2};
use railer_import::laying::edit::TURNOUTS;
use railer_scenery::structures::fitting::FittedKind;
use railer_sim::format::scenery::MastKind;
use railer_sim::format::track::{Side, SignKind, SignalKind, SignalMount};

use super::colours::{LOWERED, RAISED, siding_colour};
use super::fields::{
    FieldEdit, KeyButtonLook, key_button_width, show_key_button, show_number_field,
};
use super::structure_properties::{STYLES, TUNNEL_SHAPES};
use super::{BAR_PADDING, BUTTON_SPACING, EditorRun, GROUP_SPACING, show_bar};
use railer_editor::commands::EditCommand;
use railer_editor::structures::kind_title;
use railer_editor::view::{Mode, Tool};
use railer_editor::yards::{MOST_TRACKS, SidingUse};
use railer_play::simulation::{ensure_content_name, model_path};
use railer_widgets::style::DARK;
use railer_widgets::widgets::{
    FIELD_HEIGHT, child_ui, show_checkbox, show_choice, show_text, show_text_within, text_width,
};

const STRUCTURE_FOLDER: &str = "structures";
const OPTION_SPACING: f32 = 6.0;
const NUMBER_WIDTH: f32 = 60.0;
/// The curves fitted along a drawing are never tighter, in metres.
const SMALLEST_RADIUS: &str = "120";
/// The first settings of a new terrain layer, for an area and for a path.
pub const AREA_STARTS: [&str; 5] = ["Raise", "Dig", "Flatten", "Paint", "Clear"];
pub const PATH_STARTS: [&str; 6] = [
    "Dirt track",
    "Dyke",
    "Ditch",
    "Level path",
    "Paint",
    "Clear",
];

pub struct ToolDescription {
    pub title: &'static str,
    pub key: Key,
    pub key_name: &'static str,
    pub hint: &'static str,
}

pub fn describe_tool(tool: Tool) -> ToolDescription {
    let (title, key, key_name, hint) = match tool {
        Tool::Select => ("Select", Key::V, "V", ""),
        Tool::Draw => (
            "Draw",
            Key::D,
            "D",
            "Click along the track. Curves are fitted. Enter ends.",
        ),
        Tool::Parallel => ("Parallel", Key::P, "P", "Click the track to follow."),
        Tool::Switch => (
            "Switch",
            Key::W,
            "W",
            "Click a track where it divides. R turns it.",
        ),
        Tool::Cut => (
            "Cut",
            Key::C,
            "C",
            "Click a track. Signals and limits stay in place.",
        ),
        Tool::Signal => ("Signal", Key::S, "S", "Click a track. R turns it."),
        Tool::Sign => ("Sign", Key::N, "N", "Click a track. R turns it."),
        Tool::GradientPoint => (
            "Gradient point",
            Key::G,
            "G",
            "Click the profile to add a point.",
        ),
        Tool::Bridge => ("Bridge", Key::B, "B", "Drag along the profile."),
        Tool::Tunnel => ("Tunnel", Key::U, "U", "Drag along the profile."),
        Tool::Object => ("Object", Key::O, "O", "Click to place. R turns it."),
        Tool::Structure => (
            "Structure",
            Key::S,
            "S",
            "Click where a road meets the track, or on the track. Ctrl: a road bridge anywhere. Drag for a tunnel. R turns.",
        ),
        Tool::Building => ("Building", Key::B, "B", "Click the corners. Enter ends."),
        Tool::Platform => ("Platform", Key::P, "P", "Drag along a track."),
        Tool::Vegetation => ("Vegetation", Key::G, "G", "Click the corners. Enter ends."),
        Tool::Catenary => ("Catenary", Key::C, "C", "Drag along the tracks to cover."),
        Tool::TerrainRectangle => ("Rectangle", Key::B, "B", "Drag from corner to corner."),
        Tool::TerrainEllipse => ("Ellipse", Key::E, "E", "Drag from the middle."),
        Tool::TerrainPolygon => ("Polygon", Key::G, "G", "Click the corners. Enter ends."),
        Tool::TerrainPath => ("Path", Key::P, "P", "Click along the path. Enter ends."),
        Tool::Siding => ("Yard track", Key::T, "T", "Drag along a track."),
        Tool::Yard => (
            "Yard",
            Key::Y,
            "Y",
            "Click a straight track where the yard starts. R turns it.",
        ),
    };
    ToolDescription {
        title,
        key,
        key_name,
        hint,
    }
}

/// The first two are bridges.
pub const STRUCTURE_KINDS: [FittedKind; 6] = [
    FittedKind::BridgeUnder,
    FittedKind::BridgeOver,
    FittedKind::LevelCrossing,
    FittedKind::RetainingWall,
    FittedKind::TunnelPortal,
    FittedKind::Tunnel,
];

pub struct PlantMix {
    pub title: &'static str,
    pub plants: &'static [&'static str],
    pub plants_per_hectare: f64,
}

pub const PLANT_MIXES: [PlantMix; 3] = [
    PlantMix {
        title: "Reeds and tamarisks",
        plants: &["reed", "tamarisk"],
        plants_per_hectare: 260.0,
    },
    PlantMix {
        title: "Plane trees",
        plants: &["plane"],
        plants_per_hectare: 60.0,
    },
    PlantMix {
        title: "Garrigue",
        plants: &["kermes_oak", "mastic", "aleppo_pine"],
        plants_per_hectare: 400.0,
    },
];

pub const MASTS: [(MastKind, &str); 2] = [
    (MastKind::Concrete, "Concrete"),
    (MastKind::SteelPortal, "Steel portal"),
];
pub const SIDES: [(Side, &str); 2] = [(Side::Left, "Left"), (Side::Right, "Right")];

pub const SIGNAL_KINDS: [(SignalKind, &str); 3] = [
    (SignalKind::Block, "Block (sémaphore)"),
    (SignalKind::ProtectedStop, "Protected stop (carré)"),
    (SignalKind::Shunting, "Shunting (carré violet)"),
];
pub const SIGN_KIND_TITLES: [&str; 6] = [
    "Speed announced",
    "Speed starts",
    "Zone starts (Z)",
    "Zone ends (R)",
    "Stop board",
    "Other plate",
];
pub const MOUNTS: [(SignalMount, &str); 3] = [
    (SignalMount::Left, "Left"),
    (SignalMount::Right, "Right"),
    (SignalMount::Above, "Above"),
];
pub const REDUCED_SPEEDS: [(Option<u32>, &str); 3] =
    [(None, "None"), (Some(30), "30"), (Some(60), "60")];
pub const USUAL_SIGN_SPEED: u32 = 90;

/// The one of `SIGN_KIND_TITLES` with this index.
pub fn sign_kind(index: usize, speed: u32, text: String) -> SignKind {
    match index {
        0 => SignKind::SpeedAnnounced(speed),
        1 => SignKind::SpeedStarts(speed),
        2 => SignKind::ZoneStarts,
        3 => SignKind::ZoneEnds,
        4 => SignKind::StopBoard,
        _ => SignKind::Plate(text),
    }
}

pub fn sign_kind_title(kind: &SignKind) -> &'static str {
    SIGN_KIND_TITLES[match kind {
        SignKind::SpeedAnnounced(_) => 0,
        SignKind::SpeedStarts(_) => 1,
        SignKind::ZoneStarts => 2,
        SignKind::ZoneEnds => 3,
        SignKind::StopBoard => 4,
        SignKind::Plate(_) => 5,
    }]
}

/// Kilometres per hour, from what was typed.
pub fn sign_speed(typed: f64) -> u32 {
    typed.round().max(1.0) as u32
}

/// Kept from one use of a tool to the next.
pub struct ToolOptions {
    /// Drawn tracks go along those of the source.
    pub follows_source: bool,
    /// Metres between the middles of two tracks.
    pub spacing: f64,
    /// In `TURNOUTS`.
    pub turnout: usize,
    /// Trains choose at the switch while going to the end of the segment.
    pub is_switch_forward: bool,
    /// In `SIGNAL_KINDS`.
    pub signal_kind: usize,
    /// In `REDUCED_SPEEDS`.
    pub reduced_speed: usize,
    /// In `SIGN_KIND_TITLES`.
    pub sign_kind: usize,
    pub sign_speed: u32,
    /// In `MOUNTS`. Signals and signs beside the track stand on the side of the pointer.
    pub mount: usize,
    /// Signals and signs are for the trains that go towards the increasing kilometre points.
    pub is_mark_increasing: bool,
    /// Objects of the content packs.
    pub models: Vec<String>,
    pub model: usize,
    pub object_heading: f64,
    /// In `STRUCTURE_KINDS`.
    pub structure_kind: usize,
    /// From its size at 0, then those of `STYLES`.
    pub structure_style: usize,
    pub is_structure_turned: bool,
    /// Of the next bridge away from the line, from the heading of its road.
    pub free_bridge_turn: f64,
    /// Of the next tunnel or tunnel mouth, in `TUNNEL_SHAPES`.
    pub tunnel_shape: usize,
    pub building_height: f64,
    pub platform_side: usize,
    pub plant_mix: usize,
    pub masts: usize,
    /// In `AREA_STARTS`.
    pub area_start: usize,
    /// In `PATH_STARTS`.
    pub path_start: usize,
    /// Of the next track of a yard, in `SidingUse::ALL`.
    pub siding_use: usize,
    /// Of the next whole yard.
    pub yard_track_count: usize,
    /// Of its shortest track, in metres.
    pub yard_length: f64,
    pub is_yard_open_at_both_ends: bool,
    /// Towards the end of the segment.
    pub is_yard_forward: bool,
}

impl ToolOptions {
    pub fn new() -> Self {
        Self {
            follows_source: true,
            spacing: 3.6,
            turnout: 2,
            is_switch_forward: true,
            signal_kind: 0,
            reduced_speed: 0,
            sign_kind: 0,
            sign_speed: USUAL_SIGN_SPEED,
            mount: 0,
            is_mark_increasing: true,
            models: installed_models(),
            model: 0,
            object_heading: 0.0,
            structure_kind: 0,
            structure_style: 0,
            is_structure_turned: false,
            free_bridge_turn: 0.0,
            tunnel_shape: 0,
            building_height: 6.0,
            platform_side: 0,
            plant_mix: 0,
            masts: 0,
            area_start: 0,
            path_start: 0,
            siding_use: 0,
            yard_track_count: 4,
            yard_length: 150.0,
            is_yard_open_at_both_ends: true,
            is_yard_forward: true,
        }
    }
}

fn installed_models() -> Vec<String> {
    let mut models: Vec<String> = fs::read_dir(Path::new("content-packs").join(STRUCTURE_FOLDER))
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| ensure_content_name(name).is_ok())
        .map(|name| format!("{STRUCTURE_FOLDER}/{name}"))
        .filter(|model| model_path(model).exists())
        .collect();
    models.sort();
    models
}

/// Such as `Frontignan station` for `structures/frontignan_station`.
pub fn model_title(model: &str) -> String {
    let name = model.rsplit('/').next().unwrap_or(model).replace('_', " ");
    let mut characters = name.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

/// Lays the row from left to right.
struct Row<'a> {
    ui: &'a mut Ui,
    top: f32,
    left: f32,
}

impl Row<'_> {
    fn show_button(&mut self, text: &str, key: &str, look: KeyButtonLook) -> bool {
        let position = pos2(self.left, self.top);
        self.left += key_button_width(self.ui, text, key) + BUTTON_SPACING;
        show_key_button(self.ui, position, text, key, look).clicked()
    }

    fn end_group(&mut self) {
        self.left += GROUP_SPACING - BUTTON_SPACING;
    }

    fn show_label(&mut self, text: &str) {
        let position = pos2(self.left, self.top + FIELD_HEIGHT / 2.0);
        let rect = show_text(self.ui, position, Align2::LEFT_CENTER, text, DARK.text);
        self.left = rect.right() + OPTION_SPACING;
    }

    fn show_choice(&mut self, name: &str, selected: usize, options: &[&str]) -> Option<usize> {
        self.show_label(name);
        let widest = options
            .iter()
            .map(|option| text_width(self.ui, option))
            .fold(0.0, f32::max);
        let size = vec2(widest + 36.0, FIELD_HEIGHT);
        let rect = Rect::from_min_size(pos2(self.left, self.top), size);
        self.left = rect.right() + GROUP_SPACING;
        let shown = options.get(selected).copied().unwrap_or_default();
        show_choice(self.ui, rect, name, shown, options, |_| true)
    }

    fn show_number(
        &mut self,
        name: &str,
        value: &str,
        unit: &str,
        is_enabled: bool,
        edit: &mut Option<FieldEdit>,
    ) -> Option<f64> {
        self.show_label(name);
        let size = vec2(NUMBER_WIDTH, FIELD_HEIGHT);
        let rect = Rect::from_min_size(pos2(self.left, self.top), size);
        self.left = rect.right() + OPTION_SPACING;
        let number = show_number_field(self.ui, rect, name, value, unit, is_enabled, edit);
        self.show_label(unit);
        self.end_group();
        number
    }

    fn show_check(&mut self, is_checked: &mut bool, title: &str) {
        let size = vec2(text_width(self.ui, title) + 30.0, FIELD_HEIGHT);
        let layout = Layout::left_to_right(Align::Center);
        let mut box_ui = child_ui(self.ui, pos2(self.left, self.top), size, layout);
        show_checkbox(&mut box_ui, is_checked, title, &DARK);
        self.left += size.x;
        self.end_group();
    }

    fn show_legend(&mut self, text: &str, colour: Color32) {
        let centre = pos2(self.left + 9.0, self.top + FIELD_HEIGHT / 2.0);
        let swatch = Rect::from_center_size(centre, vec2(18.0, 8.0));
        self.ui
            .painter()
            .rect_filled(swatch, CornerRadius::ZERO, colour);
        self.left = swatch.right() + OPTION_SPACING;
        self.show_label(text);
        self.end_group();
    }
}

pub fn show_tool_row(
    ui: &mut Ui,
    bar: Rect,
    run: &mut EditorRun<'_>,
    options: &mut ToolOptions,
    edit: &mut Option<FieldEdit>,
) {
    show_bar(ui, bar, DARK.window);
    let is_blank = run.editor.is_blank();
    let mut row = Row {
        ui,
        top: bar.top() + 4.0,
        left: bar.left() + BAR_PADDING,
    };
    for &tool in run.view.mode.tools() {
        let description = describe_tool(tool);
        let look = if is_blank {
            KeyButtonLook::Disabled
        } else {
            KeyButtonLook::pressed_if(tool == run.view.tool)
        };
        if row.show_button(description.title, description.key_name, look) {
            run.view.choose_tool(tool);
        }
    }
    row.end_group();
    if run.view.tool == Tool::Select {
        show_mode_actions(&mut row, run);
    } else {
        show_options(&mut row, run.view.tool, options, edit);
    }
    show_messages(&row, bar, run);
}

fn show_mode_actions(row: &mut Row<'_>, run: &mut EditorRun<'_>) {
    let layers = run.editor.layers();
    match run.view.mode {
        Mode::Track => {
            let look = KeyButtonLook::enabled_if(layers.track_source().is_some());
            if row.show_button("Lay from sources", "", look) {
                run.lay_from_sources();
            }
        }
        Mode::Scenery => {
            let has_buildings = layers
                .features()
                .any(|(_, features)| !features.buildings.is_empty());
            let has_vegetation = layers
                .features()
                .any(|(_, features)| !features.vegetation.is_empty());
            let look = KeyButtonLook::enabled_if(has_buildings);
            if row.show_button("Import buildings", "", look) {
                run.apply(EditCommand::ImportBuildings {});
            }
            let look = KeyButtonLook::enabled_if(has_vegetation);
            if row.show_button("Import vegetation", "", look) {
                run.apply(EditCommand::ImportVegetation {});
            }
            let is_shown = run.view.shows_missing_structures;
            let look = KeyButtonLook::pressed_if(is_shown);
            if row.show_button("Missing structures", "", look) {
                run.view.shows_missing_structures = !is_shown;
                run.view.panels.layers |= !is_shown;
            }
        }
        Mode::Terrain => {
            let shows_earth_moved = run.view.shows_earth_moved;
            if row.show_button(
                "Adapted terrain",
                "",
                KeyButtonLook::pressed_if(!shows_earth_moved),
            ) {
                run.view.shows_earth_moved = false;
            }
            // The renderer only holds the terrain that follows the track.
            row.show_button("Imported ground", "", KeyButtonLook::Disabled);
            if row.show_button(
                "Difference",
                "",
                KeyButtonLook::pressed_if(shows_earth_moved),
            ) {
                run.view.shows_earth_moved = true;
            }
            row.end_group();
            row.show_check(&mut run.view.terrain.shows_paint, "Paint over the photo");
            if shows_earth_moved {
                row.show_legend("Raised", RAISED);
                row.show_legend("Lowered", LOWERED);
            }
        }
        Mode::Yards => {
            for usage in SidingUse::ALL {
                row.show_legend(usage.title(), siding_colour(usage));
            }
        }
        Mode::Profile => {}
    }
    row.end_group();
}

fn show_options(
    row: &mut Row<'_>,
    tool: Tool,
    options: &mut ToolOptions,
    edit: &mut Option<FieldEdit>,
) {
    let choose = |row: &mut Row<'_>, name: &str, titles: &[&str], selected: &mut usize| {
        if let Some(index) = row.show_choice(name, *selected, titles) {
            *selected = index;
        }
    };
    match tool {
        Tool::Draw => {
            let mut selected = usize::from(!options.follows_source);
            choose(row, "Follow", &["OpenStreetMap", "Nothing"], &mut selected);
            options.follows_source = selected == 0;
            row.show_number("Smallest radius", SMALLEST_RADIUS, "m", false, edit);
        }
        Tool::Parallel => {
            let value = format!("{:.2}", options.spacing);
            if let Some(spacing) = row.show_number("Spacing", &value, "m", true, edit) {
                options.spacing = spacing.abs();
            }
        }
        Tool::Switch => {
            let titles = turnout_titles();
            let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
            choose(row, "Turnout", &titles, &mut options.turnout);
        }
        Tool::Signal => {
            let titles = SIGNAL_KINDS.map(|(_, title)| title);
            choose(row, "Kind", &titles, &mut options.signal_kind);
            let titles = MOUNTS.map(|(_, title)| title);
            choose(row, "Stands", &titles, &mut options.mount);
            let titles = REDUCED_SPEEDS.map(|(_, title)| title);
            choose(row, "Reduced speed", &titles, &mut options.reduced_speed);
        }
        Tool::Sign => {
            choose(row, "Kind", &SIGN_KIND_TITLES, &mut options.sign_kind);
            let has_speed = matches!(
                sign_kind(options.sign_kind, options.sign_speed, String::new()),
                SignKind::SpeedAnnounced(_) | SignKind::SpeedStarts(_)
            );
            let value = options.sign_speed.to_string();
            if let Some(speed) = row.show_number("Speed", &value, "km/h", has_speed, edit) {
                options.sign_speed = sign_speed(speed);
            }
            let titles = MOUNTS.map(|(_, title)| title);
            choose(row, "Stands", &titles, &mut options.mount);
        }
        Tool::Object => {
            let titles: Vec<String> = options
                .models
                .iter()
                .map(|model| model_title(model))
                .collect();
            let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
            choose(row, "Model", &titles, &mut options.model);
        }
        Tool::Structure => {
            let titles = STRUCTURE_KINDS.map(kind_title);
            choose(row, "Kind", &titles, &mut options.structure_kind);
            if options.structure_kind < 2 {
                let mut titles = vec!["From its size"];
                titles.extend(STYLES);
                choose(row, "Style", &titles, &mut options.structure_style);
            }
            if matches!(
                STRUCTURE_KINDS[options.structure_kind],
                FittedKind::TunnelPortal | FittedKind::Tunnel
            ) {
                let titles = TUNNEL_SHAPES.map(|(_, title)| title);
                choose(row, "Shape", &titles, &mut options.tunnel_shape);
            }
        }
        Tool::Building => {
            let value = format!("{:.1}", options.building_height);
            if let Some(height) = row.show_number("Height", &value, "m", true, edit) {
                options.building_height = height;
            }
        }
        Tool::Platform => {
            let titles = SIDES.map(|(_, title)| title);
            choose(row, "Side", &titles, &mut options.platform_side);
        }
        Tool::Vegetation => {
            let titles = PLANT_MIXES.each_ref().map(|mix| mix.title);
            choose(row, "Plants", &titles, &mut options.plant_mix);
        }
        Tool::Catenary => {
            let titles = MASTS.map(|(_, title)| title);
            choose(row, "Masts", &titles, &mut options.masts);
        }
        Tool::TerrainRectangle | Tool::TerrainEllipse | Tool::TerrainPolygon => {
            choose(row, "Start with", &AREA_STARTS, &mut options.area_start);
        }
        Tool::TerrainPath => {
            choose(row, "Start with", &PATH_STARTS, &mut options.path_start);
        }
        Tool::Siding => {
            let titles = SidingUse::ALL.map(SidingUse::title);
            choose(row, "Used for", &titles, &mut options.siding_use);
        }
        Tool::Yard => {
            let value = options.yard_track_count.to_string();
            if let Some(count) = row.show_number("Tracks", &value, "", true, edit) {
                options.yard_track_count = (count.round() as usize).clamp(1, MOST_TRACKS);
            }
            let value = format!("{:.0}", options.yard_length);
            if let Some(length) = row.show_number("Shortest", &value, "m", true, edit) {
                options.yard_length = length.abs();
            }
            let titles = SidingUse::ALL.map(SidingUse::title);
            choose(row, "Used for", &titles, &mut options.siding_use);
            row.show_check(&mut options.is_yard_open_at_both_ends, "Open at both ends");
        }
        Tool::Select | Tool::Cut | Tool::GradientPoint | Tool::Bridge | Tool::Tunnel => {}
    }
}

pub fn turnout_titles() -> [String; TURNOUTS.len()] {
    TURNOUTS.map(|turnout| format!("Radius {:.0} m", turnout.radius))
}

/// What the tool expects, what was refused, and on the right what was done.
fn show_messages(row: &Row<'_>, bar: Rect, run: &EditorRun<'_>) {
    let ui = &*row.ui;
    let message_width = text_width(ui, &run.view.message).min(bar.width() * 0.4);
    let message_rect = Rect::from_min_max(
        pos2(bar.right() - BAR_PADDING - message_width, bar.top()),
        pos2(bar.right() - BAR_PADDING, bar.bottom()),
    );
    show_text_within(ui, message_rect, &run.view.message, DARK.text);

    let rect = Rect::from_min_max(
        pos2(row.left, bar.top()),
        pos2(message_rect.left() - GROUP_SPACING, bar.bottom()),
    );
    let (text, colour) = match (&run.view.failure, run.view.mode, run.view.tool) {
        (Some(failure), ..) => (failure.as_str(), DARK.danger),
        _ if run.editor.is_blank() => ("", DARK.muted),
        (None, Mode::Profile, Tool::Select) => (
            "Drag a point in the profile to change its height.",
            DARK.muted,
        ),
        (None, _, tool) => (describe_tool(tool).hint, DARK.muted),
    };
    if rect.width() > 0.0 {
        show_text_within(ui, rect, text, colour);
    }
}
