//! Properties of the elements of the track.

use glam::DVec2;
use railer_import::laying::edit::TURNOUTS;
use railer_import::{Track as SourceTrack, TrackStructure};
use railer_sim::format::track::{
    CantPoint, LayoutElement, NodeId, NodeKind, Platform, PlatformId, Segment, SegmentEnd,
    SegmentId, StructureKind,
};

use super::EditorRun;
use super::comparison::{
    LARGEST_DEVIATION, TrackDeviation, nearest_switch, official_curve, official_gradient,
    surveyed_heights, track_deviation,
};
use super::fields::{Fields, SourceRow};
use super::names::{find_segment, structure_name};
use super::profile::{gradient_cells, gradient_towards};
use super::properties::show_delete;
use super::test_drive::TestChoice;
use super::tool_row::turnout_titles;
use railer_editor::commands::EditCommand;
use railer_editor::elements::{ElementId, PLATFORM_EDGES};
use railer_editor::overlay::{SegmentLine, thousands};
use railer_editor::survey::{nearest_on_line, plan};
use railer_editor::view::{Mode, Tool};
use railer_widgets::style::DARK;
use railer_widgets::widgets::ButtonKind;

/// The same as in the search for problems: cant in mm that balances 1 km/h in a curve of 1 m.
const EQUILIBRIUM_FACTOR: f64 = 11.8;
/// The ends of a segment never move: closer to them, a point cannot either, in metres.
const FIXED_LENGTH: f64 = 10.0;
/// Differences that are not worth a correction, in metres.
const NEGLIGIBLE_DEVIATION: f64 = 0.05;
const GRADIENT_TOLERANCE: f64 = 0.3;
const SAME_DISTANCE: f64 = 1e-3;
/// Metres from a point of the track to the line of a source that says something about it.
const SOURCE_RADIUS: f64 = 5.0;
const STRUCTURES: [(Option<StructureKind>, &str); 4] = [
    (None, "On the ground"),
    (Some(StructureKind::Bridge), "Bridge"),
    (Some(StructureKind::Tunnel), "Tunnel"),
    (Some(StructureKind::Covered), "Covered"),
];

fn show_range(fields: &mut Fields<'_>, line: &SegmentLine, start: f64, end: f64) {
    let range = format!("{} to {}", line.place_text(start), line.place_text(end));
    fields.show_value(line.place_name(), &range);
}

/// The fields of the two ends of a stretch. Returns its new ends when one was typed.
pub fn show_ends(
    fields: &mut Fields<'_>,
    line: &SegmentLine,
    (start, end): (f64, f64),
    can_be_dragged: bool,
) -> Option<(f64, f64)> {
    let place_name = line.place_name();
    // Kilometre points can go down along a segment.
    let is_reversed = line.at(start).place > line.at(end).place;
    let mut ends = if is_reversed {
        (end, start)
    } else {
        (start, end)
    };
    let mut is_changed = false;
    for (name, distance) in [("Starts at", &mut ends.0), ("Ends at", &mut ends.1)] {
        let name = format!("{name} {place_name}");
        let value = line.place_text(*distance);
        let kilometres = if can_be_dragged {
            fields.show_number(&name, &value, "", true)
        } else {
            fields.show_typed_number(&name, &value)
        };
        if let Some(kilometres) = kilometres {
            *distance = line.distance_at(kilometres * 1000.0);
            is_changed = true;
        }
    }
    is_changed.then_some(if is_reversed { (ends.1, ends.0) } else { ends })
}

pub fn length_text(length: f64) -> String {
    format!("{} m", thousands(length, 0))
}

fn show_deviation(
    fields: &mut Fields<'_>,
    run: &EditorRun<'_>,
    deviation: Option<&TrackDeviation>,
    other_rows: Vec<SourceRow>,
) {
    let mut rows = deviation.map_or_else(Vec::new, |deviation| deviation.rows(run));
    rows.extend(other_rows);
    if rows.is_empty() {
        fields.show_heading("Deviation from the sources");
        fields.show_line("No imported source has a track here.", DARK.text);
        return;
    }
    fields.show_sources(&rows);
    if let Some(deviation) = deviation {
        deviation.show_chart(fields.ui, run);
    }
}

pub fn show_layout_element(
    fields: &mut Fields<'_>,
    run: &mut EditorRun<'_>,
    id: SegmentId,
    index: usize,
) {
    let (editor, overlay) = (run.editor, run.overlay);
    let Some(segment) = find_segment(editor, id) else {
        return;
    };
    let (Some(line), Some(element)) = (overlay.line(id), segment.layout.get(index)) else {
        return;
    };
    let start: f64 = segment.layout[..index]
        .iter()
        .map(LayoutElement::length)
        .sum();
    let end = start + element.length();
    let middle = f64::midpoint(start, end);
    let limit = editor.survey().speed_limit_at(id, middle);
    show_range(fields, line, start, end);

    let is_clothoid = matches!(element, LayoutElement::Clothoid { .. });
    let length = thousands(element.length(), 0);
    if let Some(length) = fields.show_number("Length", &length, "m", is_clothoid) {
        run.apply(EditCommand::SetTransitionLength {
            segment: id,
            element: index,
            length,
        });
    }
    let (start_curvature, end_curvature) = element.curvatures();
    let curvature = if start_curvature.abs() > end_curvature.abs() {
        start_curvature
    } else {
        end_curvature
    };
    if curvature != 0.0 {
        show_curve(fields, run, line, segment, (index, curvature), (start, end));
    }
    let limit_text = limit.map_or_else(String::new, |limit| thousands(limit, 0));
    if let Some(limit) = fields.show_number("Speed limit", &limit_text, "km/h", true) {
        run.apply(EditCommand::SetSpeedLimit {
            segment: id,
            start_distance: start,
            end_distance: end,
            kilometres_per_hour: Some(limit),
        });
    }
    let is_arc = matches!(element, LayoutElement::Arc { .. });
    if let Some(speed) = limit.filter(|_| is_arc) {
        let cant = cant_towards(run, id, middle, curvature);
        let deficiency = EQUILIBRIUM_FACTOR * speed.powi(2) * curvature.abs() - cant;
        let text = format!(
            "Cant deficiency at {speed:.0} km/h: {:.0} mm",
            deficiency.max(0.0)
        );
        fields.show_note(&text, DARK.muted);
    }

    fields.show_rule();
    let deviation = track_deviation(run, id, (start, end));
    let radius = curvature.recip().abs();
    let official = official_curve(run, &line.at(middle))
        .filter(|_| is_arc)
        .and_then(|curve| curve.radius)
        .map(|official| SourceRow {
            source: "SNCF radius, 2018".to_owned(),
            value: format!("{} m", thousands(official.abs(), 0)),
            deviation: format!("{} m", thousands((radius - official.abs()).abs(), 0)),
            is_too_far: false,
        });
    show_deviation(
        fields,
        run,
        deviation.as_ref(),
        official.into_iter().collect(),
    );

    let correction = deviation.filter(|deviation| {
        deviation.largest > NEGLIGIBLE_DEVIATION
            && deviation.largest_distance > FIXED_LENGTH
            && deviation.largest_distance < line.length() - FIXED_LENGTH
    });
    let fit_kind = if correction.is_some() {
        ButtonKind::Normal
    } else {
        ButtonKind::Disabled
    };
    let segment_name = format!("Segment {}", id.0);
    match fields.show_buttons(&[
        ("Fit to sources", fit_kind),
        (&segment_name, ButtonKind::Normal),
    ]) {
        Some(0) => {
            if let Some(correction) = correction {
                run.apply(EditCommand::MoveTrackPoint {
                    segment: id,
                    distance: correction.largest_distance,
                    position: correction.source_position.to_array(),
                });
            }
        }
        Some(_) => run.select(vec![ElementId::Segment(id)]),
        None => {}
    }
}

/// Millimetres, positive when the cant helps in this curve.
fn cant_towards(run: &EditorRun<'_>, segment: SegmentId, distance: f64, curvature: f64) -> f64 {
    let geometry = run.editor.survey().track.segment(segment);
    let cant = geometry.map_or(0.0, |geometry| geometry.cant_at(distance));
    cant * 1000.0 * curvature.signum()
}

fn show_curve(
    fields: &mut Fields<'_>,
    run: &mut EditorRun<'_>,
    line: &SegmentLine,
    segment: &Segment,
    (index, curvature): (usize, f64),
    (start, end): (f64, f64),
) {
    let is_arc = matches!(segment.layout[index], LayoutElement::Arc { .. });
    let side = if curvature > 0.0 { "right" } else { "left" };
    let name = if is_arc { "Radius" } else { "End radius" };
    let radius = thousands(curvature.recip().abs(), 0);
    if let Some(radius) = fields.show_number(name, &radius, &format!("m, {side}"), is_arc) {
        run.apply(EditCommand::SetArcRadius {
            segment: segment.id,
            element: index,
            radius: radius.abs().copysign(curvature),
        });
    }
    let cant = cant_towards(run, segment.id, f64::midpoint(start, end), curvature);
    if let Some(cant) = fields.show_number("Cant", &format!("{cant:.0}"), "mm", is_arc) {
        let run_up = |neighbour: Option<&LayoutElement>| match neighbour {
            Some(LayoutElement::Clothoid { length, .. }) => *length,
            _ => 0.0,
        };
        let before = index
            .checked_sub(1)
            .and_then(|index| segment.layout.get(index));
        let ramps = (
            (start - run_up(before)).max(0.0),
            (end + run_up(segment.layout.get(index + 1))).min(line.length()),
        );
        let cant_at = |distance: f64| {
            let geometry = run.editor.survey().track.segment(segment.id);
            geometry.map_or(0.0, |geometry| geometry.cant_at(distance) * 1000.0)
        };
        let points = changed_cant(
            &segment.cant,
            cant_at,
            (start, end),
            ramps,
            cant * curvature.signum(),
        );
        run.apply(EditCommand::SetCant {
            segment: segment.id,
            points,
        });
    }
}

/// The same value all along a curve, reached along its ramps. The rest stays.
fn changed_cant(
    points: &[CantPoint],
    cant_at: impl Fn(f64) -> f64,
    (start, end): (f64, f64),
    (ramp_start, ramp_end): (f64, f64),
    millimetres: f64,
) -> Vec<CantPoint> {
    let mut changed: Vec<CantPoint> = points
        .iter()
        .filter(|point| point.distance < ramp_start || point.distance > ramp_end)
        .copied()
        .collect();
    let mut add = |distance: f64, millimetres: f64| {
        changed.push(CantPoint {
            distance,
            millimetres,
        });
    };
    if start - ramp_start > SAME_DISTANCE {
        add(ramp_start, cant_at(ramp_start));
    }
    add(start, millimetres);
    add(end, millimetres);
    if ramp_end - end > SAME_DISTANCE {
        add(ramp_end, cant_at(ramp_end));
    }
    changed.sort_by(|first, second| first.distance.total_cmp(&second.distance));
    changed
}

pub fn show_segment(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, id: SegmentId) {
    let (editor, overlay) = (run.editor, run.overlay);
    let (Some(segment), Some(line)) = (find_segment(editor, id), overlay.line(id)) else {
        return;
    };
    let track = &editor.content().track;
    show_range(fields, line, 0.0, line.length());
    fields.show_value("Length", &length_text(line.length()));
    for (name, end) in [
        ("Starts at", SegmentEnd::Start(id)),
        ("Ends at", SegmentEnd::End(id)),
    ] {
        let node = track
            .nodes
            .iter()
            .find(|node| node.kind.segment_ends().contains(&end));
        let place = match node.map(|node| (node.id, node.kind)) {
            Some((node, NodeKind::Switch { .. })) => format!("switch {}", node.0),
            Some((_, kind @ NodeKind::Joint(..))) => kind
                .segment_ends()
                .into_iter()
                .find(|other| *other != end)
                .map_or_else(String::new, |other| {
                    format!("segment {}", segment_of(other).0)
                }),
            _ => "end of the track".to_owned(),
        };
        fields.show_value(name, &place);
    }
    // The format has no name for a track, nor what electrifies it.
    fields.show_name("Track name", "", false);
    fields.show_choice(
        "Electrified",
        "",
        &["1,500 V DC", "25 kV 50 Hz", "No"],
        false,
    );
    let count_text =
        |count: usize, name: &str| format!("{count} {name}{}", if count == 1 { "" } else { "s" });
    fields.show_value("Layout", &count_text(segment.layout.len(), "element"));
    let limits = track.speed_limits.iter();
    let limit_count = limits.filter(|limit| limit.segment == id).count();
    let platforms = track.platforms.iter();
    let platform_count = platforms.filter(|platform| platform.segment == id).count();
    let signals = track.signals.iter();
    let signal_count = signals.filter(|signal| signal.segment == id).count();
    let signs = track.signs.iter();
    let sign_count = signs.filter(|sign| sign.segment == id).count();
    let attached: Vec<String> = [
        (signal_count, "signal"),
        (sign_count, "sign"),
        (limit_count, "speed limit"),
        (platform_count, "platform"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, name)| count_text(count, name))
    .collect();
    let attached = if attached.is_empty() {
        "nothing".to_owned()
    } else {
        attached.join(", ")
    };
    fields.show_value("Attached", &attached);

    fields.show_rule();
    let deviation = track_deviation(run, id, (0.0, line.length()));
    show_deviation(fields, run, deviation.as_ref(), Vec::new());
    match fields.show_buttons(&[("Cut", ButtonKind::Normal), ("Delete", ButtonKind::Normal)]) {
        Some(0) => {
            run.view.choose_mode(Mode::Track);
            run.view.choose_tool(Tool::Cut);
        }
        Some(_) => run.delete_selection(),
        None => {}
    }
}

fn segment_of(end: SegmentEnd) -> SegmentId {
    let (SegmentEnd::Start(segment) | SegmentEnd::End(segment)) = end;
    segment
}

/// Distance along its segment of an end.
fn distance_of(line: &SegmentLine, end: SegmentEnd) -> f64 {
    match end {
        SegmentEnd::Start(_) => 0.0,
        SegmentEnd::End(_) => line.length(),
    }
}

pub fn show_node(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, id: NodeId) {
    let (editor, overlay) = (run.editor, run.overlay);
    let track = &editor.content().track;
    let Some(node) = track.nodes.iter().find(|node| node.id == id) else {
        return;
    };
    let NodeKind::Switch {
        stem,
        through,
        diverging,
    } = node.kind
    else {
        for end in node.kind.segment_ends() {
            fields.show_value("Segment", &segment_of(end).0.to_string());
        }
        return;
    };
    let Some(stem_line) = overlay.line(segment_of(stem)) else {
        return;
    };
    let place = stem_line.at(distance_of(stem_line, stem));
    let place_text = stem_line.place_text(place.distance);
    fields.show_number(stem_line.place_name(), &place_text, "", false);
    for (name, end) in [
        ("Stem", stem),
        ("Through", through),
        ("Diverging", diverging),
    ] {
        fields.show_value(name, &format!("Segment {}", segment_of(end).0));
    }

    let branch = segment_of(diverging);
    let turnout = turnout_of(editor.content().track.segments.as_slice(), stem, diverging);
    let titles = turnout_titles();
    let options: Vec<&str> = titles.iter().map(String::as_str).collect();
    let selected = turnout.map_or("Another radius", |index| options[index]);
    fields.show_choice("Turnout", selected, &options, false);
    let limit = overlay.line(branch).map(|line| {
        let near_switch = match diverging {
            SegmentEnd::Start(_) => 1.0,
            SegmentEnd::End(_) => line.length() - 1.0,
        };
        (line, editor.survey().speed_limit_at(branch, near_switch))
    });
    if let Some((line, limit)) = limit {
        let text = limit.map_or_else(String::new, |limit| thousands(limit, 0));
        if let Some(limit) = fields.show_number("Diverging speed", &text, "km/h", true) {
            run.apply(EditCommand::SetSpeedLimit {
                segment: branch,
                start_distance: 0.0,
                end_distance: line.length(),
                kilometres_per_hour: Some(limit),
            });
        }
    }

    fields.show_rule();
    let mut rows = Vec::new();
    if let Some(distance) = nearest_switch(run, plan(place.position)) {
        rows.push(SourceRow {
            source: "OpenStreetMap, position".to_owned(),
            value: String::new(),
            deviation: format!("{distance:.1} m"),
            is_too_far: distance > LARGEST_DEVIATION,
        });
    }
    let middle = overlay
        .line(branch)
        .map(|line| line.at(line.length() / 2.0));
    let source_speed = middle.and_then(|sample| {
        source_track(run, plan(sample.position))?.maximum_speed_kilometres_per_hour
    });
    if let Some(speed) = source_speed {
        let own_speed = limit.and_then(|(_, limit)| limit);
        rows.push(SourceRow {
            source: "OpenStreetMap, speed".to_owned(),
            value: format!("{speed:.0} km/h"),
            deviation: own_speed.map_or_else(String::new, |own_speed| {
                format!("{:.0} km/h", own_speed - speed)
            }),
            is_too_far: own_speed != Some(speed),
        });
    }
    show_deviation(fields, run, None, rows);
    match fields.show_buttons(&[
        ("Swap branches", ButtonKind::Normal),
        ("Delete", ButtonKind::Normal),
    ]) {
        Some(0) => run.apply(EditCommand::SwapSwitchBranches { node: id }),
        Some(_) => run.delete_selection(),
        None => {}
    }
}

/// The usual turnout whose radius is that of the first curve of the branch, seen from a straight
/// stem.
fn turnout_of(segments: &[Segment], stem: SegmentEnd, diverging: SegmentEnd) -> Option<usize> {
    let curvature_at = |end: SegmentEnd| {
        let segment = segments
            .iter()
            .find(|segment| segment.id == segment_of(end))?;
        Some(match end {
            SegmentEnd::Start(_) => segment.layout.first()?.curvatures().0,
            SegmentEnd::End(_) => -segment.layout.last()?.curvatures().1,
        })
    };
    // Both are seen leaving the switch: the stem curves the other way for a train that comes by it.
    let curvature = curvature_at(diverging)? + curvature_at(stem)?;
    TURNOUTS
        .iter()
        .position(|turnout| (turnout.radius * curvature.abs() - 1.0).abs() < 0.02)
}

/// The track of a source nearest to a place, with what it says about it.
fn source_track<'a>(run: &EditorRun<'a>, position: DVec2) -> Option<&'a SourceTrack> {
    let (_, features) = run.editor.layers().track_source()?;
    features
        .tracks
        .iter()
        .filter_map(|track| Some((track, nearest_on_line(&track.shape, position)?.0)))
        .filter(|(_, offset)| *offset < SOURCE_RADIUS)
        .min_by(|first, second| first.1.total_cmp(&second.1))
        .map(|(track, _)| track)
}

pub fn show_platform(
    fields: &mut Fields<'_>,
    run: &mut EditorRun<'_>,
    id: PlatformId,
    test: &mut TestChoice,
) {
    let (editor, overlay) = (run.editor, run.overlay);
    let platforms = &editor.content().track.platforms;
    let Some(platform) = platforms.iter().find(|platform| platform.id == id) else {
        return;
    };
    let Some(line) = overlay.line(platform.segment) else {
        return;
    };
    let Platform {
        start_distance,
        end_distance,
        ..
    } = *platform;
    let mut station = fields.show_name("Station", &platform.station, true);
    let mut track = fields.show_name("Track", &platform.track, true);
    // An empty name would be refused by the format, with a longer explanation.
    for name in [&mut station, &mut track] {
        *name = name.take().filter(|name| !name.trim().is_empty());
    }
    let ends = show_ends(fields, line, (start_distance, end_distance), true);
    fields.show_value("Length", &length_text(end_distance - start_distance));
    let width = PLATFORM_EDGES.1 - PLATFORM_EDGES.0;
    fields.show_number("Width", &format!("{width:.1}"), "m", false);
    let height = fields.show_number("Above rail", &format!("{:.2}", platform.height), "m", true);
    fields.show_number(
        "Edge to track",
        &format!("{:.2}", PLATFORM_EDGES.0),
        "m",
        false,
    );
    if station.is_some() || track.is_some() || ends.is_some() || height.is_some() {
        run.apply(EditCommand::ChangePlatform {
            platform: id,
            start_distance: ends.map(|(start, _)| start),
            end_distance: ends.map(|(_, end)| end),
            side: None,
            station,
            track,
            height,
            is_furnished: None,
        });
    }

    fields.show_rule();
    fields.show_heading("Deviation from the sources");
    fields.show_line(
        "No imported source has this platform. Check it on the aerial photo.",
        DARK.text,
    );
    match fields.show_buttons(&[
        ("Test drive from here", ButtonKind::Normal),
        ("Delete", ButtonKind::Normal),
    ]) {
        Some(0) => test.open_at(run, id),
        Some(_) => run.delete_selection(),
        None => {}
    }
}

pub fn show_structure(fields: &mut Fields<'_>, run: &mut EditorRun<'_>, index: usize) {
    let Some(structure) = run.editor.content().track.structures.get(index).copied() else {
        return;
    };
    let range = (structure.start_distance, structure.end_distance);
    show_track_section(fields, run, structure.segment, range, Some(structure.kind));
    show_delete(fields, run);
}

/// A bridge, a tunnel, or a stretch on the ground that should be one of them.
pub fn show_track_section(
    fields: &mut Fields<'_>,
    run: &mut EditorRun<'_>,
    segment: SegmentId,
    (start, end): (f64, f64),
    kind: Option<StructureKind>,
) {
    let Some(line) = run.overlay.line(segment) else {
        return;
    };
    let titles = STRUCTURES.map(|(_, title)| title);
    let selected = kind.map_or(titles[0], structure_name);
    let new_kind = fields
        .show_choice("Track is", selected, &titles, true)
        .map(|index| STRUCTURES[index].0);
    fields.show_value("Tracks", &format!("Segment {}", segment.0));
    // Each change makes another section, with another number.
    let ends = show_ends(fields, line, (start, end), false);
    fields.show_value("Length", &length_text(end - start));
    let middle = line.at(f64::midpoint(start, end));
    fields.show_value("Rail height", &format!("{:.1} m", middle.position.y));
    let note = match kind {
        None => "The terrain is raised to the rail.",
        Some(StructureKind::Bridge) => "The terrain does not move under a bridge.",
        Some(StructureKind::Tunnel) => "The terrain does not move above a tunnel.",
        Some(StructureKind::Covered) => {
            "The terrain follows the rail, and the ceiling holds the wires."
        }
    };
    fields.show_note(note, DARK.muted);

    let new_kind = new_kind.unwrap_or(kind);
    let (new_start, new_end) = ends.unwrap_or((start, end));
    if new_kind != kind || ends.is_some() {
        let section = |start_distance: f64, end_distance: f64, kind| EditCommand::SetStructure {
            segment,
            start_distance,
            end_distance,
            kind,
        };
        // What the section no longer covers goes back to the ground.
        run.apply_all(vec![
            section(start, end, None),
            section(new_start, new_end, new_kind),
        ]);
    }

    fields.show_rule();
    let mut rows = Vec::new();
    let position = plan(middle.position);
    for (source, height, is_ground) in surveyed_heights(run, position) {
        let clearance = middle.position.y - height;
        rows.push(SourceRow {
            source,
            value: format!("{height:.1} m"),
            deviation: format!("{clearance:.1} m"),
            is_too_far: is_ground && kind.is_none() && clearance.abs() > LARGEST_DEVIATION,
        });
    }
    if let Some(track) = source_track(run, position) {
        let value = match track.structure {
            Some(TrackStructure::Bridge) => "bridge",
            Some(TrackStructure::Tunnel) => "tunnel",
            _ => "no bridge",
        };
        rows.push(SourceRow {
            source: "OpenStreetMap".to_owned(),
            value: value.to_owned(),
            deviation: String::new(),
            is_too_far: false,
        });
    }
    show_deviation(fields, run, None, rows);
}

pub fn show_gradient(
    fields: &mut Fields<'_>,
    run: &mut EditorRun<'_>,
    id: SegmentId,
    index: usize,
) {
    let (editor, overlay) = (run.editor, run.overlay);
    let (Some(segment), Some(line)) = (find_segment(editor, id), overlay.line(id)) else {
        return;
    };
    let cells = gradient_cells(segment);
    // A rounding belongs to the gradient before it.
    let Some(cell) = cells.iter().rev().find(|cell| cell.element <= index) else {
        return;
    };
    let (start, end, gradient) = (cell.start, cell.end, cell.per_mille);
    let range = (start.distance, end.distance);
    show_range(fields, line, range.0, range.1);
    let new_gradient = fields.show_number("Gradient", &format!("{gradient:.1}"), "‰", true);
    let start_height =
        fields.show_number("Start height", &format!("{:.2}", start.height), "m", true);
    let end_height = fields.show_number("End height", &format!("{:.2}", end.height), "m", true);
    let rounding = format!("{:.0}", end.rounding);
    fields.show_number("Rounding at end", &rounding, "m", false);
    fields.show_note(
        "The height half-way stays. The slopes around make up for the difference.",
        DARK.muted,
    );
    let per_mille = new_gradient
        .or_else(|| start_height.map(|height| gradient_towards(segment, range, range.0, height)))
        .or_else(|| end_height.map(|height| gradient_towards(segment, range, range.1, height)));
    let set_gradient = |per_mille: f64| EditCommand::SetGradient {
        segment: id,
        start_distance: range.0,
        end_distance: range.1,
        per_mille,
    };
    if let Some(per_mille) = per_mille {
        run.apply(set_gradient(per_mille));
    }

    fields.show_rule();
    let middle = line.at(f64::midpoint(range.0, range.1));
    let official = official_gradient(run, &middle).map(|official| {
        // Official gradients go towards the increasing kilometre points.
        let is_reversed = line.at(range.0).place > line.at(range.1).place;
        if is_reversed {
            -official.per_mille
        } else {
            official.per_mille
        }
    });
    let mut rows = vec![SourceRow {
        source: "SNCF gradient".to_owned(),
        value: official.map_or_else(|| "none".to_owned(), |value| format!("{value:.1} ‰")),
        deviation: official.map_or_else(String::new, |value| {
            format!("{:.1} ‰", (gradient - value).abs())
        }),
        is_too_far: official.is_some_and(|value| (gradient - value).abs() > GRADIENT_TOLERANCE),
    }];
    let survey = editor.survey();
    let largest = line
        .part(range.0, range.1)
        .filter(|sample| survey.structure_at(id, sample.distance).is_none())
        .filter_map(|sample| Some((sample.position.y - sample.ground?).abs()))
        .max_by(f64::total_cmp);
    if let Some(largest) = largest {
        rows.push(SourceRow {
            source: "Bare ground, largest".to_owned(),
            value: String::new(),
            deviation: format!("{largest:.1} m"),
            is_too_far: largest > LARGEST_DEVIATION,
        });
    }
    fields.show_sources(&rows);
    let fit_kind = if official.is_some() {
        ButtonKind::Normal
    } else {
        ButtonKind::Disabled
    };
    if fields
        .show_buttons(&[("Fit to sources", fit_kind)])
        .is_some()
        && let Some(official) = official
    {
        run.apply(set_gradient(official));
    }
}
