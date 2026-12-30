//! Properties of the scenery, and of the features of a source.

use std::time::Instant;

use egui::Id;
use glam::DVec2;
use railer_import::Building;
use railer_sim::format::scenery::{
    CatenaryRange, GeneratedBuilding, ImportedElement, ObjectHeight, PlacedObject, SceneryId,
    VegetationArea,
};

use super::EditorRun;
use super::fields::{Fields, SourceRow};
use super::names::plants_name;
use super::properties::show_delete;
use super::structure_properties::show_structure_object;
use super::terrain_properties::{cached, show_terrain_layer};
use super::tool_row::{MASTS, PLANT_MIXES};
use railer_editor::commands::EditCommand;
use railer_editor::overlay::{height_of_ground, thousands};
use railer_editor::view::Bounds;
use railer_widgets::style::DARK;
use railer_widgets::widgets::ButtonKind;

/// The core looks for a footprint this far, in metres.
const FOOTPRINT_RADIUS: f64 = 20.0;
const LARGEST_FOOTPRINT_OFFSET: f64 = 1.0;
const SQUARE_METRES_PER_HECTARE: f64 = 10_000.0;
const OBJECT_HEIGHTS: [&str; 2] = ["On the terrain", "Fixed height"];

pub fn show_scenery(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, id: SceneryId) {
    let scenery = &run.editor.content().scenery;
    if let Some(object) = scenery.objects.iter().find(|object| object.id == id) {
        if let Some(structure) = &object.structure {
            show_structure_object(fields, run, object, structure);
        } else {
            show_object(fields, run, object);
        }
    } else if let Some(building) = run.overlay.buildings.element(id) {
        show_building(fields, run, building);
    } else if let Some(area) = run.overlay.vegetation.element(id) {
        show_vegetation(fields, run, area);
    } else if let Some(range) = scenery.catenary.iter().find(|range| range.id == id) {
        show_catenary(fields, run, range);
    } else if scenery.terrain_layers.iter().any(|layer| layer.id == id) {
        show_terrain_layer(fields, run, id);
    }
}

fn show_object(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, object: &PlacedObject) {
    let editor = run.editor;
    let position = DVec2::from_array(object.position);
    fields.show_value("Model", &object.model);

    let mut new_position = None;
    if let Some((line, distance, offset)) = run.overlay.nearest_line(position) {
        let place = line.place_text(distance);
        let new_place = fields.show_number(line.place_name(), &place, "", true);
        let side = if offset > 0.0 { "right" } else { "left" };
        let offset_text = format!("{:.1}", offset.abs());
        let new_offset = fields.show_number(
            "From centre line",
            &offset_text,
            &format!("m, {side}"),
            true,
        );
        if new_place.is_some() || new_offset.is_some() {
            let distance = new_place.map_or(distance, |place| line.distance_at(place * 1000.0));
            let offset = new_offset.map_or(offset, |new| new.abs().copysign(offset));
            let moved = line.at(distance).beside(offset);
            new_position = Some([moved.x, -moved.z]);
        }
    }
    let rotation = format!("{:.1}", object.heading_degrees);
    let heading_degrees = fields.show_number("Rotation", &rotation, "°", true);

    let (is_fixed, metres) = match object.height {
        ObjectHeight::AboveGround { metres } => (false, metres),
        ObjectHeight::Absolute { metres } => (true, metres),
    };
    let selected = OBJECT_HEIGHTS[usize::from(is_fixed)];
    let mut height = fields
        .show_choice("Height", selected, &OBJECT_HEIGHTS, true)
        .map(|index| {
            let ground = height_of_ground(editor, position);
            // The object stays where it is.
            match (index, is_fixed) {
                (0, true) => ObjectHeight::AboveGround {
                    metres: metres - ground,
                },
                (1, false) => ObjectHeight::Absolute {
                    metres: metres + ground,
                },
                _ => object.height,
            }
        });
    let name = if is_fixed { "Altitude" } else { "Above ground" };
    if let Some(metres) = fields.show_number(name, &format!("{metres:.2}"), "m", true) {
        height = Some(if is_fixed {
            ObjectHeight::Absolute { metres }
        } else {
            ObjectHeight::AboveGround { metres }
        });
    }
    let is_always_shown = fields.show_check("Always shown", object.is_always_shown, "");
    fields.show_line("Even where a terrain layer clears the objects.", DARK.muted);
    let is_changed = new_position.is_some()
        || is_always_shown.is_some()
        || heading_degrees.is_some()
        || height.is_some_and(|height| height != object.height);
    if is_changed {
        run.apply(EditCommand::ChangeObject {
            object: object.id,
            model: None,
            position: new_position,
            height,
            heading_degrees,
            is_always_shown,
        });
    }

    fields.show_rule();
    // Looking through all the imported buildings is too slow for each image.
    let footprint = cached(
        fields.ui,
        Id::unique("nearest imported footprint"),
        (imported_key(run), position),
        |old, new| old == new,
        |_| {
            let found = nearest_footprint(run, position);
            found.map(|(building, distance)| (building.footprint.clone(), distance))
        },
    );
    if let Some((corners, distance)) = &footprint {
        fields.show_sources(&[
            SourceRow {
                source: "Imported footprint".to_owned(),
                value: size_text(corners.iter().copied()),
                deviation: String::new(),
                is_too_far: false,
            },
            SourceRow {
                source: "Imported footprint, centre".to_owned(),
                value: String::new(),
                deviation: format!("{distance:.1} m"),
                is_too_far: *distance > LARGEST_FOOTPRINT_OFFSET,
            },
        ]);
    } else {
        fields.show_heading("Deviation from the sources");
        fields.show_line("No footprint within 20 m.", DARK.text);
    }
    let move_kind = if footprint.is_some() {
        ButtonKind::Normal
    } else {
        ButtonKind::Disabled
    };
    match fields.show_buttons(&[
        ("Move to footprint", move_kind),
        ("Delete", ButtonKind::Normal),
    ]) {
        Some(0) => run.apply(EditCommand::MoveObjectToFootprint { object: object.id }),
        Some(_) => run.delete_selection(),
        None => {}
    }
}

pub fn centre_of(footprint: impl Iterator<Item = DVec2>) -> DVec2 {
    let bounds = Bounds::around(footprint);
    bounds.minimum.midpoint(bounds.maximum)
}

fn size_text(footprint: impl Iterator<Item = DVec2>) -> String {
    let bounds = Bounds::around(footprint);
    let size = bounds.maximum - bounds.minimum;
    format!("{:.1} × {:.1} m", size.max_element(), size.min_element())
}

fn nearest_footprint<'a>(run: &EditorRun<'a>, position: DVec2) -> Option<(&'a Building, f64)> {
    let features = run.editor.layers().features();
    features
        .flat_map(|(_, features)| &features.buildings)
        .map(|building| {
            let centre = centre_of(building.footprint.iter().copied());
            (building, centre.distance(position))
        })
        .filter(|(_, distance)| *distance <= FOOTPRINT_RADIUS)
        .min_by(|first, second| first.1.total_cmp(&second.1))
}

fn show_building(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, building: &GeneratedBuilding) {
    let corners = || building.footprint.iter().copied().map(DVec2::from_array);
    fields.show_value("Footprint", &size_text(corners()));
    fields.show_value("Corners", &building.footprint.len().to_string());
    let height = format!("{:.1}", building.height);
    if let Some(height) = fields.show_number("Height", &height, "m", true) {
        run.apply(EditCommand::ChangeBuilding {
            building: building.id,
            footprint: None,
            height: Some(height),
        });
    }
    fields.show_value("Placed", origin_of(building));

    fields.show_rule();
    // The height of the imported building, if it is still there.
    let imported = building.source.as_ref().and_then(|source| {
        cached(
            fields.ui,
            Id::unique("imported height"),
            (
                imported_key(run),
                source.source.clone(),
                source.feature.clone(),
            ),
            |old, new| old == new,
            |_| {
                let mut features = run.editor.layers().features();
                let (_, found) = features.find(|(id, _)| *id == source.source)?;
                let mut buildings = found.buildings.iter();
                let found = buildings.find(|known| known.identifier == source.feature)?;
                Some(found.height)
            },
        )
    });
    if let Some(imported) = imported {
        let value = imported.map_or_else(|| "none".to_owned(), |height| format!("{height:.1} m"));
        let deviation = imported.map_or_else(String::new, |height| {
            format!("{:.1} m", (building.height - height).abs())
        });
        fields.show_sources(&[SourceRow {
            source: "Imported height".to_owned(),
            value,
            deviation,
            is_too_far: false,
        }]);
    } else {
        fields.show_heading("Deviation from the sources");
        fields.show_line("No imported source has this building.", DARK.text);
    }
    show_delete(fields, run);
}

fn origin_of(element: &impl ImportedElement) -> &'static str {
    match (element.source(), element.is_edited()) {
        (None, _) => "Drawn by hand",
        (Some(_), true) => "Imported, then changed",
        (Some(_), false) => "Imported",
    }
}

fn show_vegetation(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, area: &VegetationArea) {
    let titles = PLANT_MIXES.each_ref().map(|mix| mix.title);
    let selected = plants_name(&area.plants);
    let mix = fields.show_choice("Plants", &selected, &titles, true);
    let clearings: f64 = area.holes.iter().map(|hole| square_metres(hole)).sum();
    let hectares = (square_metres(&area.outline) - clearings) / SQUARE_METRES_PER_HECTARE;
    fields.show_value("Area", &format!("{} ha", thousands(hectares, 1)));
    let density = thousands(area.plants_per_hectare, 0);
    let plants_per_hectare = fields.show_number("Density", &density, "per ha", true);
    if mix.is_some() || plants_per_hectare.is_some() {
        run.apply(EditCommand::ChangeVegetation {
            area: area.id,
            outline: None,
            plants: mix.map(|index| owned_plants(PLANT_MIXES[index].plants)),
            plants_per_hectare,
        });
    }
    fields.show_value("Placed", origin_of(area));
    if area.source.is_none() {
        fields.show_rule();
        fields.show_heading("Deviation from the sources");
        fields.show_line(
            "No imported source has this area. Check it on the aerial photo.",
            DARK.text,
        );
    }
    show_delete(fields, run);
}

pub fn owned_plants(plants: &[&str]) -> Vec<String> {
    plants.iter().map(|plant| (*plant).to_owned()).collect()
}

/// Shoelace formula.
fn square_metres(outline: &[[f64; 2]]) -> f64 {
    let next_corners = outline.iter().cycle().skip(1);
    let doubled: f64 = outline
        .iter()
        .zip(next_corners)
        .map(|(corner, next)| corner[0] * next[1] - next[0] * corner[1])
        .sum();
    doubled.abs() / 2.0
}

fn show_catenary(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, range: &CatenaryRange) {
    let Some(line) = run.overlay.line(range.segment) else {
        return;
    };
    let titles = MASTS.map(|(_, title)| title);
    let selected = MASTS
        .iter()
        .position(|(kind, _)| *kind == range.masts)
        .map_or("", |index| titles[index]);
    let masts = fields
        .show_choice("Masts", selected, &titles, true)
        .map(|index| MASTS[index].0);
    let mut place = |name: &str, distance: f64| {
        let name = format!("{name} {}", line.place_name());
        fields
            .show_number(&name, &line.place_text(distance), "", true)
            .map(|kilometres| line.distance_at(kilometres * 1000.0))
    };
    let start_distance = place("Starts at", range.start_distance);
    let end_distance = place("Ends at", range.end_distance);
    let length = thousands(range.end_distance - range.start_distance, 0);
    fields.show_value("Length", &format!("{length} m"));
    if masts.is_some() || start_distance.is_some() || end_distance.is_some() {
        run.apply(EditCommand::ChangeCatenary {
            catenary: range.id,
            start_distance,
            end_distance,
            masts,
        });
    }
    show_delete(fields, run);
}

/// Something imported, which only the import can change.
pub fn show_source_feature(
    fields: &mut Fields<'_>,
    run: &mut EditorRun<'_>,
    source: &str,
    feature: &str,
) {
    let mut layers = run.editor.layers().iter();
    if let Some((_, layer)) = layers.find(|(id, _)| *id == source) {
        fields.show_value("Source", &layer.source.name);
    }
    let lines = cached(
        fields.ui,
        Id::unique("source feature"),
        (imported_key(run), source.to_owned(), feature.to_owned()),
        |old, new| old == new,
        |_| feature_lines(run, source, feature),
    );
    for (name, value) in lines {
        if let Some(value) = value {
            fields.show_value(name, &value);
        }
    }
    fields.show_note("Imported data never changes with the route.", DARK.muted);
}

/// Changes when the imported data may have.
fn imported_key(run: &EditorRun<'_>) -> (Instant, u64) {
    (run.editor.view.opened_at, run.editor.layers_revision())
}

/// What a source knows about one of its features.
fn feature_lines(
    run: &EditorRun<'_>,
    source: &str,
    feature: &str,
) -> Vec<(&'static str, Option<String>)> {
    let mut features = run.editor.layers().features();
    let Some((_, features)) = features.find(|(id, _)| *id == source) else {
        return Vec::new();
    };
    let mut lines: Vec<(&str, Option<String>)> = Vec::new();
    if let Some(track) = features
        .tracks
        .iter()
        .find(|known| known.identifier == feature)
    {
        let speed = track.maximum_speed_kilometres_per_hour;
        let voltages: Vec<String> = track
            .voltages
            .iter()
            .map(|voltage| format!("{} V", thousands(*voltage, 0)))
            .collect();
        lines.extend([
            ("Name", track.name.clone()),
            ("Line", track.line.clone()),
            ("Track", track.track.clone()),
            ("Service", track.service.clone()),
            ("Speed limit", speed.map(|speed| format!("{speed:.0} km/h"))),
            (
                "Electrified",
                (!voltages.is_empty()).then(|| voltages.join(", ")),
            ),
        ]);
    } else if let Some(point) = features
        .points
        .iter()
        .find(|known| known.identifier == feature)
    {
        let place = point.kilometre_point;
        lines.extend([
            ("Name", point.name.clone()),
            ("Kind", point.category.clone()),
            ("Line", point.line.clone()),
            ("Track", point.track.clone()),
            ("KP", place.map(|place| format!("{:.3}", place / 1000.0))),
        ]);
    } else if let Some(building) = features
        .buildings
        .iter()
        .find(|known| known.identifier == feature)
    {
        lines.extend([
            ("Name", building.name.clone()),
            ("Use", building.usage.clone()),
            (
                "Footprint",
                Some(size_text(building.footprint.iter().copied())),
            ),
            (
                "Height",
                building.height.map(|height| format!("{height:.1} m")),
            ),
        ]);
    }
    lines
}
