//! The tools of the chosen function, their options and what they expect.

use std::fs;
use std::path::Path;

use egui::{Align2, Color32, CornerRadius, Key, Rect, Ui, pos2, vec2};
use railer_import::laying::edit::TURNOUTS;
use railer_sim::format::scenery::MastKind;
use railer_sim::format::track::Side;

use super::colours::{LOWERED, RAISED};
use super::fields::{
    FieldEdit, FieldLook, KeyButtonLook, key_button_width, parse_number, show_key_button,
    show_text_field,
};
use super::{BAR_PADDING, BUTTON_SPACING, EditorRun, GROUP_SPACING, show_bar};
use crate::editor::commands::EditCommand;
use crate::editor::view::{Mode, Tool};
use crate::interface::style::DARK;
use crate::interface::widgets::{
    FIELD_HEIGHT, show_choice, show_text, show_text_within, text_width,
};
use crate::simulation::{ensure_content_name, model_path};

const STRUCTURE_FOLDER: &str = "structures";
const OPTION_SPACING: f32 = 6.0;
const NUMBER_WIDTH: f32 = 60.0;
/// The curves fitted along a drawing are never tighter, in metres.
const SMALLEST_RADIUS: &str = "120";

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
        Tool::GradientPoint => (
            "Gradient point",
            Key::G,
            "G",
            "Click the profile to add a point.",
        ),
        Tool::Bridge => ("Bridge", Key::B, "B", "Drag along the profile."),
        Tool::Tunnel => ("Tunnel", Key::U, "U", "Drag along the profile."),
        Tool::Object => ("Object", Key::O, "O", "Click to place. R turns it."),
        Tool::Building => ("Building", Key::B, "B", "Click the corners. Enter ends."),
        Tool::Platform => ("Platform", Key::P, "P", "Drag along a track."),
        Tool::Vegetation => ("Vegetation", Key::G, "G", "Click the corners. Enter ends."),
        Tool::Catenary => ("Catenary", Key::C, "C", "Drag along the tracks to cover."),
    };
    ToolDescription {
        title,
        key,
        key_name,
        hint,
    }
}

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
        plants: &["plane_tree"],
        plants_per_hectare: 60.0,
    },
    PlantMix {
        title: "Garrigue",
        plants: &["kermes_oak", "rosemary", "aleppo_pine"],
        plants_per_hectare: 400.0,
    },
];

pub const MASTS: [(MastKind, &str); 2] = [
    (MastKind::Concrete, "Concrete"),
    (MastKind::SteelPortal, "Steel portal"),
];
pub const SIDES: [(Side, &str); 2] = [(Side::Left, "Left"), (Side::Right, "Right")];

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
    /// Objects of the content packs.
    pub models: Vec<String>,
    pub model: usize,
    pub object_heading: f64,
    pub building_height: f64,
    pub platform_side: usize,
    pub plant_mix: usize,
    pub masts: usize,
}

impl ToolOptions {
    pub fn new() -> Self {
        Self {
            follows_source: true,
            spacing: 3.6,
            turnout: 2,
            is_switch_forward: true,
            models: installed_models(),
            model: 0,
            object_heading: 0.0,
            building_height: 6.0,
            platform_side: 0,
            plant_mix: 0,
            masts: 0,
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
        is_enabled: bool,
        edit: &mut Option<FieldEdit>,
    ) -> Option<f64> {
        self.show_label(name);
        let size = vec2(NUMBER_WIDTH, FIELD_HEIGHT);
        let rect = Rect::from_min_size(pos2(self.left, self.top), size);
        self.left = rect.right() + OPTION_SPACING;
        let look = FieldLook {
            is_number: true,
            is_enabled,
        };
        let typed = show_text_field(self.ui, rect, name, value, look, edit);
        self.show_label("m");
        self.end_group();
        typed.and_then(|text| parse_number(&text))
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
            if shows_earth_moved {
                row.show_legend("Raised", RAISED);
                row.show_legend("Lowered", LOWERED);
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
            row.show_number("Smallest radius", SMALLEST_RADIUS, false, edit);
        }
        Tool::Parallel => {
            let value = format!("{:.2}", options.spacing);
            if let Some(spacing) = row.show_number("Spacing", &value, true, edit) {
                options.spacing = spacing.abs();
            }
        }
        Tool::Switch => {
            let titles = turnout_titles();
            let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
            choose(row, "Turnout", &titles, &mut options.turnout);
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
        Tool::Building => {
            let value = format!("{:.1}", options.building_height);
            if let Some(height) = row.show_number("Height", &value, true, edit) {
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
