//! Properties of the structures that are computed from a few sizes: bridges, level crossings, walls,
//! tunnels and their mouths. Mockup: docs/ui-mockups/editor-structures.html.

use std::sync::Arc;

use railer_editor::commands::EditCommand;
use railer_editor::overlay::height_of_ground;
use railer_editor::structures::{
    RoadPart, StructureAxes, WIRE_CLEARANCE, crossing_misfit, distance_from_fit, fitted_tunnel,
    kind_of, move_pier, pier_skew, raise_road, refitted, resize, road_height, road_parts,
    set_pier_count, set_pier_skew, set_road_height, tunnel_misfit, turns_over_tracks, widen_face,
    with_heading, with_lining_length,
};
use railer_scenery::structures::fitting::tunnel::respaced;
use railer_scenery::structures::fitting::{Fitted, FittedKind, Fitter};
use railer_sim::format::scenery::{ObjectHeight, PlacedObject, SceneryId};
use railer_sim::format::structure::{
    Bridge, BridgeStyle, Carried, LevelCrossing, Masonry, Paint, PierKind, Railing, RetainingWall,
    Structure, Tunnel, TunnelPortal, TunnelShape, TunnelSize, WingWalls, path_length,
};
use railer_widgets::style::DARK;
use railer_widgets::widgets::ButtonKind;

use super::EditorRun;
use super::fields::Fields;
use super::missing_structures::opening_commands;

/// Metres. More, and the structure no longer fits its track.
const LARGEST_MISFIT: f64 = 0.15;
const MOST_PIERS: f64 = 40.0;
const MOST_LISTED_PIERS: usize = 8;
/// Under the ballast, from the top of the rails.
const BALLAST_FLOOR: f64 = 0.79;
const LEAST_HEADROOM: f64 = 2.5;

pub const STYLES: [&str; 6] = [
    "Concrete slab",
    "Concrete beams",
    "Steel girders",
    "Steel trough",
    "Steel truss",
    "Arches",
];
const MASONRY: [(Masonry, &str); 8] = [
    (Masonry::Concrete, "Concrete"),
    (Masonry::Shotcrete, "Sprayed concrete"),
    (Masonry::Stone, "Cut stone"),
    (Masonry::Rubble, "Rubble"),
    (Masonry::RockBlocks, "Rock blocks"),
    (Masonry::Brick, "Red brick"),
    (Masonry::DarkBrick, "Dark brick"),
    (Masonry::Rock, "Bare rock"),
];
const PAINTS: [(Paint, &str); 5] = [
    (Paint::Grey, "Grey"),
    (Paint::Green, "Green"),
    (Paint::Blue, "Blue"),
    (Paint::Rust, "Rust"),
    (Paint::White, "White"),
];
const RAILINGS: [(Railing, &str); 4] = [
    (Railing::None, "None"),
    (Railing::Rails, "Rails"),
    (Railing::Balusters, "Balusters"),
    (Railing::Parapet, "Solid wall"),
];
pub const TUNNEL_SHAPES: [(TunnelShape, &str); 2] = [
    (TunnelShape::Vault, "Vault"),
    (TunnelShape::Square, "Square"),
];
const WINGS: [(WingWalls, &str); 3] = [
    (WingWalls::None, "None"),
    (WingWalls::Along, "In line"),
    (WingWalls::Splayed, "Splayed"),
];
const PIER_KINDS: [(PierKind, &str); 2] =
    [(PierKind::Wall, "Wall"), (PierKind::Columns, "Columns")];
const HUTS: [&str; 5] = [
    "Before the tracks, left",
    "Before the tracks, right",
    "After the tracks, left",
    "After the tracks, right",
    "None",
];

pub fn style_index(style: BridgeStyle) -> usize {
    match style {
        BridgeStyle::ConcreteSlab => 0,
        BridgeStyle::ConcreteBeams => 1,
        BridgeStyle::SteelGirders => 2,
        BridgeStyle::SteelTrough => 3,
        BridgeStyle::SteelTruss { .. } => 4,
        BridgeStyle::Arches { .. } => 5,
    }
}

/// The style of `STYLES`, with the usual sizes for what the bridge carries.
pub fn style_at(index: usize, carries: Carried) -> BridgeStyle {
    let height = match carries {
        Carried::Track => 6.8,
        // It is also the railing.
        Carried::Road { .. } | Carried::Footpath => 1.8,
    };
    match index {
        0 => BridgeStyle::ConcreteSlab,
        1 => BridgeStyle::ConcreteBeams,
        2 => BridgeStyle::SteelGirders,
        3 => BridgeStyle::SteelTrough,
        4 => BridgeStyle::SteelTruss { height },
        _ => BridgeStyle::Arches { rise: 0.35 },
    }
}

/// Changes a value to the one chosen in a list.
fn choose<Value: Copy + PartialEq>(
    fields: &mut Fields<'_>,
    name: &str,
    value: &mut Value,
    options: &[(Value, &str)],
) {
    let titles: Vec<&str> = options.iter().map(|(_, title)| *title).collect();
    let selected = options
        .iter()
        .find(|(option, _)| option == value)
        .map_or("", |(_, title)| title);
    if let Some(index) = fields.show_choice(name, selected, &titles, true) {
        *value = options[index].0;
    }
}

fn change_number(
    fields: &mut Fields<'_>,
    name: &str,
    value: &mut f64,
    unit: &str,
    decimals: usize,
) {
    let text = format!("{value:.decimals$}");
    if let Some(number) = fields.show_number(name, &text, unit, true) {
        *value = number;
    }
}

/// Of a bridge under or over the line, above the smaller sizes.
fn show_height(fields: &mut Fields<'_>, bridge: &mut Bridge) {
    fields.show_heading("Height");
    if matches!(bridge.carries, Carried::Track) {
        let headroom = -bridge.foot - 1.0 - BALLAST_FLOOR - bridge.depth;
        let colour = if headroom < LEAST_HEADROOM {
            DARK.warning
        } else {
            DARK.text
        };
        fields.show_coloured_value("Under the deck", &format!("{headroom:.2} m"), colour);
        let mut ground = -bridge.foot - 1.0;
        let known = ground;
        change_number(fields, "Rails over road", &mut ground, "m", 2);
        // Exact numbers stay as they were in the file.
        if ground.to_bits() != known.to_bits() {
            bridge.foot = -ground - 1.0;
        }
        return;
    }
    let mut height = road_height(bridge);
    let known = height;
    let is_over_line = !bridge.is_away_from_line;
    let name = if is_over_line {
        "Road over rails"
    } else {
        "Road over ground"
    };
    change_number(fields, name, &mut height, "m", 2);
    if height.to_bits() != known.to_bits() {
        set_road_height(bridge, height);
    }
    if let [(_, start), _, (_, end)] = road_parts(&Structure::Bridge(bridge.clone()))[..] {
        let mut ends = [start.y, end.y];
        let [first, last] = &mut ends;
        fields.change_pair("Both ends", [first, last], "m", 2);
        for (part, (old, new)) in [RoadPart::Start, RoadPart::End]
            .into_iter()
            .zip([start.y, end.y].into_iter().zip(ends))
        {
            raise_road(bridge, part, new - old);
        }
    }
    let headroom = height - bridge.depth;
    let (text, colour) = if is_over_line && headroom < WIRE_CLEARANCE {
        let text = format!("{headroom:.2} m, {WIRE_CLEARANCE:.2} needed");
        (text, DARK.danger)
    } else {
        (format!("{headroom:.2} m"), DARK.text)
    };
    fields.show_coloured_value("Under the deck", &text, colour);
    if fields
        .show_check("Over the line", is_over_line, "")
        .is_some()
    {
        bridge.is_away_from_line = is_over_line;
    }
}

fn show_bridge(fields: &mut Fields<'_>, bridge: &mut Bridge) {
    show_height(fields, bridge);

    fields.show_rule();
    fields.show_heading("Deck");
    let style = style_index(bridge.style);
    if let Some(index) = fields.show_choice("Style", STYLES[style], &STYLES, true)
        && index != style
    {
        bridge.style = style_at(index, bridge.carries);
    }
    match &mut bridge.style {
        BridgeStyle::Arches { rise } => {
            let mut percent = *rise * 100.0;
            change_number(fields, "Rise of the arch", &mut percent, "% of the span", 0);
            *rise = percent / 100.0;
        }
        BridgeStyle::SteelTruss { height } => {
            change_number(fields, "Truss", height, "m high", 2);
        }
        _ => {}
    }
    let length = bridge.length();
    let mut new_length = length;
    change_number(fields, "Length", &mut new_length, "m", 2);
    if new_length.to_bits() != length.to_bits() {
        let change = (new_length.max(1.5) - length) / 2.0;
        resize(bridge, [change; 2]);
    }
    fields.change_pair("Width", [&mut bridge.left, &mut bridge.right], "m", 2);
    if let Carried::Road { footways } = &mut bridge.carries {
        let [left, right] = footways;
        fields.change_pair("Footways", [left, right], "m", 2);
    }
    change_number(fields, "Thickness", &mut bridge.depth, "m", 2);
    show_angles(fields, bridge);

    fields.show_rule();
    fields.show_heading("Supports");
    choose(fields, "Material", &mut bridge.supports, &MASONRY);
    let mut count = bridge.piers.len() as f64;
    change_number(fields, "Piers", &mut count, "", 0);
    let count = count.round().clamp(0.0, MOST_PIERS) as usize;
    if count != bridge.piers.len() {
        set_pier_count(bridge, count);
    }
    if let Some(first) = bridge.piers.first().copied() {
        let mut model = first;
        choose(fields, "Kind", &mut model.kind, &PIER_KINDS);
        change_number(fields, "Pier thickness", &mut model.thickness, "m", 2);
        if model != first {
            for pier in &mut bridge.piers {
                (pier.kind, pier.thickness) = (model.kind, model.thickness);
            }
        }
    }
    let is_arched = matches!(bridge.style, BridgeStyle::Arches { .. });
    if let Some(first) = bridge.piers.first().filter(|_| !is_arched) {
        let known = pier_skew(bridge, first);
        let mut skew = known;
        change_number(fields, "Angle of piers", &mut skew, "°", 1);
        if skew.to_bits() != known.to_bits() {
            for index in 0..bridge.piers.len() {
                set_pier_skew(bridge, index, skew);
            }
        }
    }
    // More of them are moved on the map.
    if bridge.piers.len() <= MOST_LISTED_PIERS {
        for index in 0..bridge.piers.len() {
            let known = bridge.piers[index].distance;
            let mut distance = known;
            let name = format!("Pier {} at", index + 1);
            change_number(fields, &name, &mut distance, "m", 2);
            if distance.to_bits() != known.to_bits() {
                move_pier(bridge, index, distance);
            }
        }
    }
    choose(fields, "Wing walls", &mut bridge.wing_walls, &WINGS);

    fields.show_rule();
    fields.show_heading("Finish");
    if has_railing(bridge.style) {
        choose(fields, "Railing", &mut bridge.railing, &RAILINGS);
    }
    choose(fields, "Paint", &mut bridge.paint, &PAINTS);
    if !matches!(bridge.carries, Carried::Track) {
        let has_screens = bridge.screens.is_some();
        if fields
            .show_check("Screens above the tracks", has_screens, "")
            .is_some()
        {
            bridge.screens = if has_screens {
                None
            } else {
                screens_over_tracks(bridge)
            };
        }
    }
}

/// Both ends follow the one that is typed, unless the author takes them apart.
fn show_angles(fields: &mut Fields<'_>, bridge: &mut Bridge) {
    let id = fields.ui.make_persistent_id("ends apart");
    let was_apart = fields.ui.data(|data| data.get_temp(id).unwrap_or(false));
    let known = bridge.skew_degrees;
    let is_joined = known[0].to_bits() == known[1].to_bits() && !was_apart;
    let [start, end] = &mut bridge.skew_degrees;
    fields.change_pair("Angle of ends", [start, end], "°", 1);
    if is_joined && bridge.skew_degrees != known {
        let changed = usize::from(bridge.skew_degrees[0].to_bits() == known[0].to_bits());
        bridge.skew_degrees = [bridge.skew_degrees[changed]; 2];
    }
    if let Some(joins) = fields.show_check("Same at both ends", is_joined, "") {
        fields.ui.data_mut(|data| data.insert_temp(id, !joins));
        if joins {
            bridge.skew_degrees[1] = bridge.skew_degrees[0];
        }
    }
}

fn has_railing(style: BridgeStyle) -> bool {
    !matches!(
        style,
        BridgeStyle::SteelTrough | BridgeStyle::SteelTruss { .. }
    )
}

/// Around the origin, where the track is.
fn screens_over_tracks(bridge: &Bridge) -> Option<[f64; 2]> {
    const REACH: f64 = 7.0;
    let length = bridge.length();
    let start = path_length(
        &bridge
            .path
            .iter()
            .copied()
            .take_while(|point| point[2] < 0.0)
            .chain([[0.0; 3]])
            .collect::<Vec<_>>(),
    );
    let range = [(start - REACH).max(0.0), (start + REACH).min(length)];
    (range[1] > range[0] + 0.5).then_some(range)
}

fn show_crossing(fields: &mut Fields<'_>, crossing: &mut LevelCrossing) {
    let first = crossing.tracks.first().map_or(0.0, |track| track.forward);
    let last = crossing.tracks.last().map_or(0.0, |track| track.forward);
    fields.show_heading("Road");
    change_number(fields, "Width", &mut crossing.road_width, "m", 2);
    let [start, end] = &mut crossing.road_ends;
    let (mut before, mut after) = (first - start[1], end[1] - last);
    fields.change_pair("Length", [&mut before, &mut after], "m", 1);
    (start[1], end[1]) = (first - before, last + after);
    fields.change_pair("Both ends", [&mut start[0], &mut end[0]], "m", 2);

    fields.show_rule();
    fields.show_heading("Tracks");
    for (index, track) in crossing.tracks.iter().enumerate() {
        let lean = if track.slope.abs() < 0.005 {
            "level".to_owned()
        } else {
            format!("leans by {:.0} %", track.slope.abs() * 100.0)
        };
        let angle = 90.0 - track.skew_degrees.abs();
        let text = format!("at {angle:.0}° to the road, {lean}");
        fields.show_value(&format!("Track {}", index + 1), &text);
    }

    fields.show_rule();
    fields.show_heading("Equipment");
    fields.show_value("Barriers", "Two half barriers");
    let selected = match crossing.hut {
        Some([left, forward]) => 2 * usize::from(forward > last) + usize::from(left < 0.0),
        None => 4,
    };
    if let Some(index) = fields.show_choice("Relay hut", HUTS[selected], &HUTS, true) {
        crossing.hut = (index < 4).then(|| {
            let side = if index % 2 == 0 { 1.0 } else { -1.0 };
            let left = side * (crossing.road_width / 2.0 + 4.0);
            let track = if index < 2 {
                crossing.tracks.first()
            } else {
                crossing.tracks.last()
            };
            let skew = track.map_or(0.0, |track| track.skew_degrees.to_radians());
            let away = 5.5 / skew.cos() * if index < 2 { -1.0 } else { 1.0 };
            let forward = if index < 2 { first } else { last };
            [left, forward + away + left * skew.tan()]
        });
    }
}

fn show_wall(fields: &mut Fields<'_>, wall: &mut RetainingWall) {
    fields.show_heading("Wall");
    fields.show_value("Length", &format!("{:.1} m", path_length(&wall.path)));
    // Above the ground, which its foot goes one metre into.
    let mut height = wall.path[0][1] - wall.foot - 1.0;
    let known = height;
    change_number(fields, "Height", &mut height, "m", 2);
    for point in &mut wall.path {
        point[1] += height - known;
    }
    choose(fields, "Material", &mut wall.masonry, &MASONRY);
    change_number(
        fields,
        "Pilasters every",
        &mut wall.pilaster_spacing,
        "m",
        1,
    );
    fields.show_rule();
    fields.show_heading("Finish");
    choose(fields, "Railing", &mut wall.railing, &RAILINGS);
    choose(fields, "Paint", &mut wall.paint, &PAINTS);
}

fn show_size(fields: &mut Fields<'_>, size: &mut TunnelSize) {
    change_number(fields, "Width", &mut size.width, "m", 2);
    change_number(fields, "Height", &mut size.height, "m", 2);
    change_number(fields, "Middle to the left", &mut size.offset, "m", 2);
}

/// Returns the new length of the lining, which only the track can give.
fn show_portal(fields: &mut Fields<'_>, portal: &mut TunnelPortal) -> Option<f64> {
    fields.show_heading("Opening");
    choose(fields, "Shape", &mut portal.shape, &TUNNEL_SHAPES);
    let mut opening = portal.opening();
    show_size(fields, &mut opening);
    if opening != portal.opening() {
        portal.opening_width = opening.width;
        portal.opening_height = opening.height;
        portal.opening_offset = opening.offset;
        widen_face(portal);
    }
    fields.show_rule();
    fields.show_heading("Lining");
    let length = format!("{:.1}", path_length(&portal.path));
    let length = fields.show_number("Length", &length, "m", true);
    let mut lining = portal.lining_masonry();
    choose(fields, "Lined with", &mut lining, &MASONRY);
    if lining != portal.lining_masonry() {
        portal.lining = Some(lining);
    }
    let is_same = portal.lining_end.is_none();
    if let Some(is_same) = fields.show_check("Same size at its end", is_same, "") {
        portal.lining_end = (!is_same).then(|| portal.opening());
    }
    if let Some(end) = &mut portal.lining_end {
        change_number(fields, "End width", &mut end.width, "m", 2);
        change_number(fields, "End height", &mut end.height, "m", 2);
        change_number(fields, "End to the left", &mut end.offset, "m", 2);
    }
    fields.show_rule();
    fields.show_heading("Face");
    change_number(fields, "Face width", &mut portal.width, "m", 2);
    change_number(fields, "Face height", &mut portal.height, "m", 2);
    choose(fields, "Material", &mut portal.masonry, &MASONRY);
    choose(fields, "Wing walls", &mut portal.wing_walls, &WINGS);
    length
}

/// `chosen` is the point whose size is shown. Without one, a change is for all of them.
fn show_tunnel(fields: &mut Fields<'_>, tunnel: &mut Tunnel, chosen: &mut Option<usize>) {
    const CLOSEST_POINTS: f64 = 5.0;
    fields.show_heading("Tunnel");
    fields.show_value("Length", &format!("{:.1} m", tunnel.length()));
    choose(fields, "Shape", &mut tunnel.shape, &TUNNEL_SHAPES);
    choose(fields, "Material", &mut tunnel.masonry, &MASONRY);
    fields.show_rule();
    fields.show_heading("Size");
    let mut spacing = tunnel.point_spacing;
    change_number(fields, "A point every", &mut spacing, "m", 0);
    if spacing.to_bits() != tunnel.point_spacing.to_bits() {
        *tunnel = respaced(tunnel, spacing.max(CLOSEST_POINTS));
        *chosen = None;
    }
    *chosen = chosen.filter(|index| *index < tunnel.points.len());
    let mut titles = vec!["All".to_owned()];
    let points = (1..).zip(&tunnel.points);
    titles.extend(points.map(|(number, point)| format!("{number}, at {:.0} m", point.distance)));
    let names: Vec<&str> = titles.iter().map(String::as_str).collect();
    let selected = names[chosen.map_or(0, |index| index + 1)];
    if let Some(index) = fields.show_choice("Point", selected, &names, true) {
        *chosen = index.checked_sub(1);
    }
    let old = tunnel.points[chosen.unwrap_or(0)].size;
    let mut size = old;
    show_size(fields, &mut size);
    if let Some(index) = *chosen {
        tunnel.points[index].size = size;
        return;
    }
    // Only what was changed: the rest can differ from one point to the next.
    for point in &mut tunnel.points {
        for (value, old, new) in [
            (&mut point.size.width, old.width, size.width),
            (&mut point.size.height, old.height, size.height),
            (&mut point.size.offset, old.offset, size.offset),
        ] {
            if new.to_bits() != old.to_bits() {
                *value = new;
            }
        }
    }
    let is_varied = tunnel.points.iter().any(|point| point.size != size);
    if is_varied {
        fields.show_note(
            "Sizes differ along the tunnel: these are those of the first point.",
            DARK.muted,
        );
    }
}

pub fn show_structure_object(
    fields: &mut Fields<'_>,
    run: &mut EditorRun<'_>,
    object: &PlacedObject,
    structure: &Arc<Structure>,
) {
    let editor = run.editor;
    let axes = StructureAxes::of(object, |position| height_of_ground(editor, position));
    let kind = kind_of(structure);
    let place = [object.position[0], object.position[1]];
    if let Some((line, distance, _)) = run.overlay.nearest_line(place.into()) {
        fields.show_value(line.place_name(), &line.place_text(distance));
    }
    let mut heading = object.heading_degrees;
    change_number(fields, "Rotation", &mut heading, "°", 1);
    let mut altitude = axes.origin.y;
    change_number(fields, "Altitude", &mut altitude, "m", 2);
    // The rails and the piers do not turn with the road.
    if turns_over_tracks(structure) {
        let track = match &**structure {
            Structure::LevelCrossing(crossing) => crossing.tracks.first(),
            _ => None,
        };
        let known = track.map_or(0.0, |track| track.skew_degrees);
        let mut angle = known;
        if track.is_some() {
            change_number(fields, "From square", &mut angle, "°", 1);
        }
        // Only once something was typed: a rounding must not turn what is only looked at.
        if heading.to_bits() != object.heading_degrees.to_bits()
            || angle.to_bits() != known.to_bits()
        {
            // To the right, the track seems to turn to the left.
            let wanted = heading + known - angle;
            let found = run.editor.found_structures();
            let fitter = found.as_ref().map(|found| &found.fitter);
            if let Some(command) = with_heading(fitter, object.id, (&axes, structure), wanted) {
                run.apply(command);
            }
            heading = object.heading_degrees;
        }
    }
    if heading.to_bits() != object.heading_degrees.to_bits()
        || altitude.to_bits() != axes.origin.y.to_bits()
    {
        run.apply(EditCommand::ChangeObject {
            object: object.id,
            model: None,
            position: None,
            height: Some(ObjectHeight::Absolute { metres: altitude }),
            heading_degrees: Some(heading.rem_euclid(360.0)),
            is_always_shown: None,
        });
    }
    // The line says nothing about them.
    let is_free = kind == FittedKind::RetainingWall
        || matches!(&**structure, Structure::Bridge(bridge) if bridge.is_away_from_line);
    let fitted = (!is_free).then(|| fit_of(run, object, kind)).flatten();
    let misfit = fitted.as_ref().map(|fitted| match &**structure {
        Structure::Tunnel(tunnel) => tunnel_misfit(&axes, tunnel, fitted),
        Structure::LevelCrossing(crossing) => run
            .editor
            .found_structures()
            .and_then(|found| crossing_misfit(&found.fitter, &axes, crossing))
            .unwrap_or_else(|| distance_from_fit(&axes, fitted)),
        _ => distance_from_fit(&axes, fitted),
    });
    if !is_free {
        show_fit(fields, run, fitted.as_ref(), misfit);
    }

    fields.show_rule();
    let mut changed = Structure::clone(structure);
    let mut lining = None;
    match &mut changed {
        Structure::Bridge(bridge) => show_bridge(fields, bridge),
        Structure::LevelCrossing(crossing) => show_crossing(fields, crossing),
        Structure::RetainingWall(wall) => show_wall(fields, wall),
        Structure::TunnelPortal(portal) => lining = show_portal(fields, portal),
        Structure::Tunnel(tunnel) => show_tunnel(fields, tunnel, &mut run.view.tunnel_point),
    }
    // A size that cannot be built is left as it was.
    if changed != **structure && changed.validate().is_ok() {
        run.apply(change(object.id, changed));
    }
    if let (Some(length), Structure::TunnelPortal(portal)) = (lining, &**structure)
        && let Some(found) = run.editor.found_structures()
        && let Some(command) = with_lining_length(&found.fitter, object, portal, length)
    {
        run.apply(command);
    }

    let is_moved = misfit.is_some_and(|misfit| misfit > LARGEST_MISFIT);
    let fit_kind = match &fitted {
        Some(_) if is_moved => ButtonKind::Primary,
        Some(_) => ButtonKind::Normal,
        None => ButtonKind::Disabled,
    };
    let buttons = [("Fit again", fit_kind), ("Delete", ButtonKind::Normal)];
    let shown = if is_free { &buttons[1..] } else { &buttons[..] };
    let clicked = fields.show_buttons(shown);
    match clicked.map(|index| shown[index].0) {
        Some("Fit again") => {
            if let Some(fitted) = &fitted {
                run.apply_all(fit_again(object.id, structure, fitted));
            }
        }
        Some(_) => run.delete_selection(),
        None => {}
    }
}

fn show_fit(
    fields: &mut Fields<'_>,
    run: &EditorRun<'_>,
    fitted: Option<&Fitted>,
    misfit: Option<f64>,
) {
    let Some((fitted, misfit)) = fitted.zip(misfit) else {
        let text = if run.editor.is_searching_structures() {
            "Reading the roads"
        } else {
            "No track near it"
        };
        return fields.show_coloured_value("Fit", text, DARK.muted);
    };
    if misfit > LARGEST_MISFIT {
        let text = format!("{misfit:.1} m from its track");
        return fields.show_coloured_value("Fit", &text, DARK.warning);
    }
    let tracks = match fitted.track_count {
        1 => "the track".to_owned(),
        count => format!("{count} tracks"),
    };
    let road = if fitted.road_width.is_some() {
        "the road and "
    } else {
        ""
    };
    fields.show_value("Fit", &format!("Fits {road}{tracks}"));
}

/// The structure that the road and the tracks ask for, where an object is.
fn fit_of(run: &EditorRun<'_>, object: &PlacedObject, kind: FittedKind) -> Option<Fitted> {
    if matches!(object.structure.as_deref(), Some(Structure::Bridge(bridge)) if bridge.is_away_from_line)
    {
        return None;
    }
    let found = run.editor.found_structures()?;
    let fitter = &found.fitter;
    if let Some(Structure::Tunnel(tunnel)) = object.structure.as_deref() {
        let axes = StructureAxes::of(object, |place| height_of_ground(run.editor, place));
        let scenery = &run.editor.content().scenery;
        return fitted_tunnel(fitter, scenery, object.id, (&axes, tunnel), None);
    }
    let fitted = fitter.fit(kind, object.position, false)?;
    // Its own way round.
    let turn = (fitted.heading_degrees - object.heading_degrees).rem_euclid(360.0);
    if kind == FittedKind::TunnelPortal && (90.0..270.0).contains(&turn) {
        return with_same_lining(fitter, object, fitter.fit(kind, object.position, true)?);
    }
    with_same_lining(fitter, object, fitted)
}

fn change(object: SceneryId, structure: Structure) -> EditCommand {
    EditCommand::ChangeStructure {
        object,
        structure: Box::new(structure),
        position: None,
        altitude: None,
        heading_degrees: None,
    }
}

/// A mouth keeps the length that its lining had.
fn with_same_lining(fitter: &Fitter, object: &PlacedObject, mut fitted: Fitted) -> Option<Fitted> {
    let Some(Structure::TunnelPortal(old)) = object.structure.as_deref() else {
        return Some(fitted);
    };
    let path = fitter.lining_path(&fitted.object(object.id), path_length(&old.path))?;
    if let Structure::TunnelPortal(portal) = &mut fitted.structure {
        portal.path = path;
    }
    Some(fitted)
}

/// With the tunnels that the track misses there.
fn fit_again(object: SceneryId, old: &Structure, fitted: &Fitted) -> Vec<EditCommand> {
    let mut commands = opening_commands(fitted);
    commands.push(EditCommand::ChangeStructure {
        object,
        structure: Box::new(refitted(old, &fitted.structure)),
        position: Some(fitted.position),
        altitude: Some(fitted.altitude),
        heading_degrees: Some(fitted.heading_degrees),
    });
    commands
}

type BridgeEdit = Box<dyn Fn(&mut Bridge)>;

/// What several bridges have in common, above the rest of the panel about them.
pub fn show_bridges(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, ids: &[SceneryId]) {
    const MIXED: &str = "Several";
    let objects = &run.editor.content().scenery.objects;
    let bridges: Vec<(SceneryId, &Bridge)> = objects
        .iter()
        .filter(|object| ids.contains(&object.id))
        .filter_map(|object| match object.structure.as_deref() {
            Some(Structure::Bridge(bridge)) => Some((object.id, bridge)),
            _ => None,
        })
        .collect();
    let Some((_, first)) = bridges.first() else {
        return;
    };
    fields.show_rule();
    fields.show_heading(&format!("For {} bridges", bridges.len()));
    let mut edits: Vec<BridgeEdit> = Vec::new();
    let shared = |is_same: &dyn Fn(&Bridge) -> bool| bridges.iter().all(|(_, one)| is_same(one));

    let style = style_index(first.style);
    let is_shared = shared(&|bridge| style_index(bridge.style) == style);
    let selected = if is_shared { STYLES[style] } else { MIXED };
    if let Some(index) = fields.show_choice("Style", selected, &STYLES, true) {
        edits.push(Box::new(move |bridge| {
            bridge.style = style_at(index, bridge.carries);
        }));
    }
    let titles = MASONRY.map(|(_, title)| title);
    let known = MASONRY
        .iter()
        .find(|(value, _)| shared(&|bridge| bridge.supports == *value));
    if let Some(index) = fields.show_choice(
        "Material",
        known.map_or(MIXED, |known| known.1),
        &titles,
        true,
    ) {
        edits.push(Box::new(move |bridge| bridge.supports = MASONRY[index].0));
    }
    let titles = RAILINGS.map(|(_, title)| title);
    let known = RAILINGS
        .iter()
        .find(|(value, _)| shared(&|bridge| bridge.railing == *value));
    if let Some(index) = fields.show_choice(
        "Railing",
        known.map_or(MIXED, |known| known.1),
        &titles,
        true,
    ) {
        edits.push(Box::new(move |bridge| bridge.railing = RAILINGS[index].0));
    }
    let titles = PAINTS.map(|(_, title)| title);
    let known = PAINTS
        .iter()
        .find(|(value, _)| shared(&|bridge| bridge.paint == *value));
    if let Some(index) =
        fields.show_choice("Paint", known.map_or(MIXED, |known| known.1), &titles, true)
    {
        edits.push(Box::new(move |bridge| bridge.paint = PAINTS[index].0));
    }
    let mut commands: Vec<EditCommand> = Vec::new();
    for edit in &edits {
        commands.extend(bridges.iter().map(|(id, bridge)| {
            let mut changed = (*bridge).clone();
            edit(&mut changed);
            change(*id, Structure::Bridge(changed))
        }));
    }
    if fields
        .show_buttons(&[("Fit all again", ButtonKind::Normal)])
        .is_some()
    {
        let chosen = objects.iter().filter(|object| ids.contains(&object.id));
        commands.extend(
            chosen
                .filter_map(|object| {
                    let structure = object.structure.as_ref()?;
                    let kind = kind_of(structure);
                    let fitted = fit_of(run, object, kind)?;
                    (kind != FittedKind::RetainingWall)
                        .then(|| fit_again(object.id, structure, &fitted))
                })
                .flatten(),
        );
    }
    run.apply_all(commands);
}
