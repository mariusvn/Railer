//! The panel about what is selected: the route itself, one element or several.

use egui::{Align, CornerRadius, Layout, Margin, Rect, ScrollArea, Ui, Vec2};
use railer_sim::format::scenery::Earthworks;
use railer_sim::format::track::NodeKind;

use super::EditorRun;
use super::fields::{FieldEdit, Fields, PANEL_HEADER_HEIGHT, show_panel_header};
use super::names::title;
use super::scenery_properties::{show_scenery, show_source_feature};
use super::signal_properties::{show_sign, show_signal};
use super::structure_properties::show_bridges;
use super::terrain_properties::{self, show_terrain_group, show_terrain_layers};
use super::test_drive::TestChoice;
use super::track_properties::{
    show_gradient, show_layout_element, show_node, show_platform, show_segment, show_structure,
    show_track_section,
};
use super::yard_properties::{show_siding, show_use_of_all, show_yards};
use railer_editor::commands::EditCommand;
use railer_editor::elements::ElementId;
use railer_editor::overlay::{kilometre_text, thousands};
use railer_editor::problems::Severity;
use railer_editor::view::{Mode, sentence};
use railer_widgets::style::DARK;
use railer_widgets::widgets::{ButtonKind, child_ui};

const PADDING: Margin = Margin {
    left: 10,
    right: 10,
    top: 8,
    bottom: 8,
};

pub fn show_properties(
    ui: &mut Ui,
    panel: Rect,
    run: &mut EditorRun<'_>,
    edit: &mut Option<FieldEdit>,
    test: &mut TestChoice,
) {
    ui.painter()
        .rect_filled(panel, CornerRadius::ZERO, DARK.window);
    let selection = run.editor.selection().to_vec();
    let shows_earthworks = selection.is_empty() && run.view.mode == Mode::Terrain;
    let shows_yards = selection.is_empty() && run.view.mode == Mode::Yards;
    let terrain_title = terrain_properties::panel_title(run.editor);
    let panel_title = terrain_title
        .clone()
        .unwrap_or_else(|| match selection.as_slice() {
            _ if shows_earthworks => "Terrain under the track".to_owned(),
            _ if shows_yards => "Yards".to_owned(),
            [] => "Route".to_owned(),
            [element] => title(run.editor, element),
            elements => format!("{} elements selected", elements.len()),
        });
    if show_panel_header(ui, panel, &panel_title) {
        run.view.panels.properties = false;
    }
    let body = panel.with_min_y(panel.top() + PANEL_HEADER_HEIGHT);
    let mut body_ui = child_ui(ui, body.min, body.size(), Layout::top_down(Align::Min));
    body_ui.spacing_mut().item_spacing = Vec2::ZERO;
    ScrollArea::vertical()
        .id_salt("properties")
        .auto_shrink(false)
        .content_margin(PADDING)
        .show(&mut body_ui, |ui| {
            // What is typed about an element never ends up in another.
            ui.push_id(&selection, |ui| {
                let mut fields = Fields { ui, edit };
                match selection.as_slice() {
                    _ if shows_earthworks => show_earthworks(&mut fields, run),
                    _ if shows_yards => show_yards(&mut fields, run),
                    [] => show_route(&mut fields, run),
                    [element] => {
                        show_problem(&mut fields, run);
                        show_element(&mut fields, run, element, test);
                    }
                    _ if terrain_title.is_some() => show_terrain_layers(&mut fields, run),
                    elements => show_several(&mut fields, run, elements),
                }
            });
        });
}

fn show_element(
    fields: &mut Fields<'_>,
    run: &mut EditorRun<'_>,
    element: &ElementId,
    test: &mut TestChoice,
) {
    match *element {
        ElementId::Segment(id) | ElementId::Handle { segment: id, .. } => {
            show_segment(fields, run, id);
        }
        ElementId::LayoutElement { segment, index } => {
            show_layout_element(fields, run, segment, index);
        }
        ElementId::ProfileElement { segment, index } => {
            show_gradient(fields, run, segment, index);
        }
        ElementId::Node(id) => show_node(fields, run, id),
        ElementId::Platform(id) => show_platform(fields, run, id, test),
        ElementId::Siding(id) => show_siding(fields, run, id),
        ElementId::Signal(id) => show_signal(fields, run, id),
        ElementId::Sign(id) => show_sign(fields, run, id),
        ElementId::Structure(index) => show_structure(fields, run, index),
        ElementId::Scenery(id) => show_scenery(fields, run, id),
        ElementId::TerrainGroup(id) => show_terrain_group(fields, run, id),
        ElementId::SourceFeature {
            ref source,
            ref feature,
        } => show_source_feature(fields, run, source, feature),
    }
}

/// The problem chosen in the list, above the element it is about.
fn show_problem(fields: &mut Fields<'_>, run: &mut EditorRun<'_>) {
    let Some(problem) = run.view.shown_problem.clone() else {
        return;
    };
    let colour = match problem.severity {
        Severity::Error => DARK.danger,
        Severity::Warning => DARK.warning,
    };
    fields.show_line(&problem.text, colour);
    if let Some(fix) = &problem.fix
        && fields
            .show_buttons(&[(&fix.title, ButtonKind::Primary)])
            .is_some()
    {
        run.apply(fix.command.clone());
    }
    fields.show_rule();
    // A bridge or a tunnel that is only proposed has no element of its own.
    if let Some(EditCommand::SetStructure {
        segment,
        start_distance,
        end_distance,
        ..
    }) = problem.fix.map(|fix| fix.command)
    {
        show_track_section(fields, run, segment, (start_distance, end_distance), None);
        fields.show_rule();
    }
}

fn show_route(fields: &mut Fields<'_>, run: &mut EditorRun<'_>) {
    let editor = run.editor;
    let content = editor.content();
    if let Some(name) = fields.show_name("Name", &content.route.name, true) {
        run.apply(EditCommand::RenameRoute { name });
    }
    if editor.is_blank() {
        fields.show_value("Data source file", &format!("{}.ron", run.source_file));
        return;
    }
    if let Some(range) = &run.overlay.line_range {
        fields.show_value("Line", range);
    }
    let segments = &content.track.segments;
    let length: f64 = segments.iter().map(|segment| segment.length()).sum();
    let track = format!(
        "{:.1} km in {} segment{}",
        length / 1000.0,
        segments.len(),
        if segments.len() == 1 { "" } else { "s" }
    );
    fields.show_value("Track", &track);
    let switches = content.track.nodes.iter();
    let switch_count = switches
        .filter(|node| matches!(node.kind, NodeKind::Switch { .. }))
        .count();
    fields.show_value("Switches", &switch_count.to_string());
    fields.show_value("Platforms", &content.track.platforms.len().to_string());
    fields.show_value("Folder", &format!("content/routes/{}", editor.folder));
    if let Some(warning) = editor.missing_warning() {
        fields.show_note(&sentence(warning), DARK.warning);
    }

    fields.show_rule();
    fields.show_heading("Credits shown to players");
    let mut credits: Vec<&str> = Vec::new();
    for source in &content.route.sources {
        if !credits.contains(&source.attribution.as_str()) {
            credits.push(&source.attribution);
        }
    }
    if credits.is_empty() {
        fields.show_line("No source is used yet.", DARK.muted);
    }
    for credit in credits {
        fields.show_line(credit, DARK.text);
    }
}

fn show_several(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, elements: &[ElementId]) {
    let titles: Vec<String> = elements
        .iter()
        .map(|element| title(run.editor, element))
        .collect();
    for (element, title) in elements.iter().zip(&titles) {
        if fields.show_link(&run.place_text(element), title) {
            run.select(vec![element.clone()]);
        }
    }
    let objects: Vec<_> = elements
        .iter()
        .filter_map(|element| match element {
            ElementId::Scenery(id) => Some(*id),
            _ => None,
        })
        .collect();
    show_bridges(fields, run, &objects);
    fields.show_rule();
    fields.show_heading("For all");
    show_use_of_all(fields, run, elements);

    let ranges: Vec<_> = elements
        .iter()
        .filter_map(|element| run.track_range(element))
        .collect();
    let limits: Vec<Option<f64>> = ranges
        .iter()
        .map(|&(segment, start, end)| {
            let survey = run.editor.survey();
            survey.speed_limit_at(segment, f64::midpoint(start, end))
        })
        .collect();
    let is_mixed = limits.windows(2).any(|pair| pair[0] != pair[1]);
    let value = match limits.first() {
        Some(Some(limit)) if !is_mixed => thousands(*limit, 0),
        _ => String::new(),
    };
    let unit = if is_mixed { "km/h, mixed" } else { "km/h" };
    if let Some(limit) = fields.show_number("Speed limit", &value, unit, !ranges.is_empty()) {
        let commands = ranges
            .iter()
            .map(
                |&(segment, start_distance, end_distance)| EditCommand::SetSpeedLimit {
                    segment,
                    start_distance,
                    end_distance,
                    kilometres_per_hour: Some(limit),
                },
            )
            .collect();
        run.apply_all(commands);
    }
    fields.show_note("Leave empty to keep each value.", DARK.muted);
    show_delete(fields, run);
}

/// Below what cannot be changed any other way.
pub fn show_delete(fields: &mut Fields<'_>, run: &mut EditorRun<'_>) {
    let kind = if run.can_delete() {
        ButtonKind::Normal
    } else {
        ButtonKind::Disabled
    };
    if fields.show_buttons(&[("Delete", kind)]).is_some() {
        run.delete_selection();
    }
}

fn show_earthworks(fields: &mut Fields<'_>, run: &mut EditorRun<'_>) {
    let earthworks = run.editor.content().scenery.earthworks;
    let Earthworks {
        slope_degrees,
        shoulder,
        ballast,
    } = earthworks;
    let slope = fields.show_number("Slope angle", &format!("{slope_degrees:.0}"), "°", true);
    let new_shoulder = fields.show_number("Shoulder", &format!("{shoulder:.1}"), "m", true);
    let new_ballast = fields.show_number("Ballast", &format!("{ballast:.2}"), "m", true);
    if slope.is_some() || new_shoulder.is_some() || new_ballast.is_some() {
        run.apply(EditCommand::SetEarthworks {
            earthworks: Earthworks {
                slope_degrees: slope.unwrap_or(slope_degrees),
                shoulder: new_shoulder.unwrap_or(shoulder),
                ballast: new_ballast.unwrap_or(ballast),
            },
        });
    }
    fields.show_note(
        "Applies to the whole route. Bridges and tunnels leave the terrain as imported.",
        DARK.muted,
    );
    fields.show_rule();
    fields.show_heading("Earth moved");
    for (name, direction) in [("Raised", 1.0), ("Lowered", -1.0)] {
        fields.show_value(name, &largest_earth_moved(run, direction));
    }
}

fn largest_earth_moved(run: &EditorRun<'_>, direction: f64) -> String {
    let survey = run.editor.survey();
    let largest = run
        .overlay
        .lines
        .iter()
        .flat_map(|line| line.samples.iter().map(move |sample| (line, sample)))
        .filter(|(line, sample)| survey.structure_at(line.id, sample.distance).is_none())
        .filter_map(|(line, sample)| Some((line, sample, sample.earth_moved()? * direction)))
        .filter(|(.., height)| *height > 0.0)
        .max_by(|first, second| first.2.total_cmp(&second.2));
    largest.map_or_else(
        || "nowhere".to_owned(),
        |(line, sample, height)| {
            let place = kilometre_text(sample.place);
            format!("up to {height:.1} m, {} {place}", line.place_name())
        },
    )
}
