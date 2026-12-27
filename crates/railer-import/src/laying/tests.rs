use glam::{DVec2, dvec2};
use railer_sim::format::parse;
use railer_sim::format::route::Projection;
use railer_sim::format::track::{
    LayoutElement, NodeKind, Platform, PlatformId, ProfileElement, Side, Signal, SignalId,
    SignalKind, SignalMount, TravelDirection,
};

use super::alignment::{Alignment, Bend, Curve, Pose};
use super::*;
use crate::features::{GradientSection, LineSection};
use crate::projection::Converter;

const FRONTIGNAN: Area = Area {
    west: 4400.0,
    south: 4200.0,
    east: 5100.0,
    north: 5700.0,
};

fn curve_of(track: &TrackFile, segment: SegmentId) -> Curve {
    let segment = track
        .segments
        .iter()
        .find(|other| other.id == segment)
        .unwrap();
    Alignment::from_segment(segment).curve()
}

fn lay(
    tracks: &[Track],
    features: &ImportedFeatures,
    ground: &[ElevationGrid],
    area: Area,
    previous: Option<&TrackFile>,
) -> Laying {
    lay_tracks(
        &LayingSources {
            tracks,
            features,
            ground,
        },
        &LayingOptions {
            area,
            rail_height_above_ground: DEFAULT_RAIL_HEIGHT_ABOVE_GROUND,
        },
        previous,
    )
    .unwrap()
}

fn bend(length: f64, radius: f64, transition: f64) -> Bend {
    Bend {
        length,
        curvature: radius.recip(),
        transition,
    }
}

/// A right curve, then a left one, between long straights.
fn known_curve() -> Curve {
    let alignment = Alignment {
        start: Pose {
            position: DVec2::ZERO,
            heading: 0.7,
        },
        bends: vec![
            bend(650.0, f64::INFINITY, 100.0),
            bend(600.0, 1200.0, 100.0),
            bend(490.0, f64::INFINITY, 80.0),
            bend(380.0, -800.0, 80.0),
            bend(540.0, f64::INFINITY, 0.0),
        ],
    };
    alignment.curve()
}

/// The known curve, laid from points every 40 m with 0.4 m of noise.
fn laid_known_curve(previous: Option<&TrackFile>) -> Laying {
    let known = known_curve();
    let count = (known.length / 40.0).round();
    let shape = (0..=count as usize)
        .map(|index| {
            let pose = known.pose_at(index as f64 / count * known.length);
            pose.position + pose.right() * 0.4 * (7.3 * index as f64).sin()
        })
        .collect();
    let track = Track {
        identifier: "way/1".to_owned(),
        shape,
        name: None,
        line: Some("1".to_owned()),
        track: Some("1".to_owned()),
        service: None,
        gauges_millimetres: Vec::new(),
        electrification: None,
        voltages: Vec::new(),
        frequency: None,
        maximum_speed_kilometres_per_hour: Some(120.0),
        structure: None,
        layer: 0,
    };
    let area = Area {
        west: -10_000.0,
        south: -10_000.0,
        east: 10_000.0,
        north: 10_000.0,
    };
    lay(&[track], &ImportedFeatures::default(), &[], area, previous)
}

#[test]
fn a_known_track_is_found_again_through_noise() {
    let laying = laid_known_curve(None);
    let [segment] = &laying.track.segments[..] else {
        panic!("expected 1 segment, got {}", laying.track.segments.len());
    };
    let radii: Vec<f64> = segment
        .layout
        .iter()
        .filter_map(|element| match element {
            LayoutElement::Arc { radius, .. } => Some(*radius),
            _ => None,
        })
        .collect();
    let [first, second] = radii[..] else {
        panic!("expected 2 arcs, got {radii:?}");
    };
    assert!((first - 1200.0).abs() < 60.0, "{first}");
    assert!((second + 800.0).abs() < 40.0, "{second}");

    let known = known_curve();
    let laid = curve_of(&laying.track, segment.id);
    for step in 0..=(laid.length / 10.0) as usize {
        let position = laid.pose_at(step as f64 * 10.0).position;
        let distance = known.nearest(position);
        let gap = known.pose_at(distance).position.distance(position);
        assert!(gap < 0.5, "{gap} m away at {}", step * 10);
    }
    let largest_cant = segment
        .cant
        .iter()
        .map(|point| point.millimetres.abs())
        .fold(0.0, f64::max);
    assert!((80.0..=160.0).contains(&largest_cant), "{largest_cant}");
}

#[test]
fn edits_keep_attached_items_in_place_and_the_ends_fixed() {
    let mut track = laid_known_curve(None).track;
    let id = track.segments[0].id;
    track.platforms.push(Platform {
        id: PlatformId(1),
        station: "Somewhere".to_owned(),
        track: "1".to_owned(),
        segment: id,
        start_distance: 1100.0,
        end_distance: 1300.0,
        side: Side::Left,
        height: 0.55,
        is_furnished: true,
    });
    track.signals.push(Signal {
        id: SignalId(1),
        name: "C1".to_owned(),
        kind: SignalKind::ProtectedStop,
        segment: id,
        distance: 1250.0,
        direction: TravelDirection::Backward,
        mount: SignalMount::Left,
        shows_reduced_speed: None,
    });
    let whole = curve_of(&track, id);
    let places = |track: &TrackFile| -> Vec<DVec2> {
        let mut places: Vec<DVec2> = track
            .platforms
            .iter()
            .flat_map(|platform| {
                let curve = curve_of(track, platform.segment);
                [platform.start_distance, platform.end_distance]
                    .map(|distance| curve.pose_at(distance).position)
            })
            .chain(track.signals.iter().map(|signal| {
                let curve = curve_of(track, signal.segment);
                curve.pose_at(signal.distance).position
            }))
            .collect();
        places.sort_by(|first, second| first.y.total_cmp(&second.y));
        places
    };
    let assert_same_places = |changed: &TrackFile, tolerance: f64| {
        for (before, after) in places(&track).iter().zip(places(changed)) {
            assert!(before.distance(after) < tolerance, "{before} {after}");
        }
    };

    // Before the platform, in a clothoid, and after it.
    let (cut, second) = edit::cut_segment(&track, id, 640.0).unwrap();
    assert_eq!(cut.platforms[0].segment, second);
    assert_same_places(&cut, 1e-4);
    let joined = edit::join_segments(&cut, id, second).unwrap();
    assert_eq!(
        joined.segments[0].layout.len(),
        track.segments[0].layout.len()
    );
    assert_same_places(&joined, 1e-4);
    let (cut, _) = edit::cut_segment(&track, id, 1500.0).unwrap();
    assert_eq!(cut.platforms[0].segment, id);
    assert_same_places(&cut, 1e-4);
    // Through the platform.
    let (cut, second) = edit::cut_segment(&track, id, 1200.0).unwrap();
    assert_eq!(cut.platforms.len(), 2);
    let reversed = edit::reverse_segment(&cut, second).unwrap();
    assert_eq!(reversed.signals[0].direction, TravelDirection::Forward);
    let joined = edit::join_segments(&reversed, id, second).unwrap();
    assert_eq!(joined.platforms.len(), 1);
    assert_eq!(joined.platforms[0].side, Side::Left);
    assert_eq!(joined.signals[0].direction, TravelDirection::Backward);
    assert_same_places(&joined, 1e-4);

    let arc = track.segments[0]
        .layout
        .iter()
        .position(|element| matches!(element, LayoutElement::Arc { .. }))
        .unwrap();
    let wider = edit::set_arc_radius(&track, id, arc, 1260.0).unwrap();
    let longer = edit::set_transition_length(&track, id, arc - 1, 90.0).unwrap();
    let mut moved_tracks = vec![wider, longer];
    // On the first straight, then on the first curve.
    for (distance, offset) in [(300.0, 0.5), (950.0, 1.0)] {
        let pose = whole.pose_at(distance);
        let wanted = pose.position + pose.right() * offset;
        let moved = edit::move_control_point(&track, id, distance, wanted).unwrap();
        let curve = curve_of(&moved, id);
        let nearest = curve.pose_at(curve.nearest(wanted)).position;
        assert!(nearest.distance(wanted) < 1e-4, "{nearest} {wanted}");
        moved_tracks.push(moved);
    }
    for moved in moved_tracks {
        let end = curve_of(&moved, id).end;
        assert!(end.position.distance(whole.end.position) < 1e-4);
        assert!((end.heading - whole.end.heading).abs() < 1e-6);
        assert_same_places(&moved, 5.0);
    }

    let (doubled, beside) = edit::add_parallel_track(&track, id, 4.0).unwrap();
    let parallel = curve_of(&doubled, beside);
    for distance in [0.0, 900.0, 1900.0, parallel.length] {
        let position = parallel.pose_at(distance).position;
        let offset = whole.pose_at(whole.nearest(position)).offset_of(position);
        // The parallel of a clothoid is not exactly one: a few centimetres after four of them.
        assert!((offset - 4.0).abs() < 0.1, "{offset}");
    }
    let turnout = edit::TURNOUTS[2];
    let (switched, branch) =
        edit::insert_switch(&track, id, 900.0, false, Side::Left, turnout, 80.0).unwrap();
    assert_eq!(switched.segments.len(), 3);
    assert!((curve_of(&switched, branch).length - 80.0).abs() < 1e-4);

    let sloped = edit::set_gradient(&track, id, 500.0, 800.0, 6.0).unwrap();
    assert!(sloped.segments[0].profile.iter().any(|element| matches!(
        element,
        ProfileElement::Gradient { per_mille, .. } if (per_mille - 6.0).abs() < 1e-6
    )));
    // Laid again, a track that did not move keeps its identifier and its platforms.
    let mut renamed = track.clone();
    let new_id = SegmentId(5);
    renamed.segments[0].id = new_id;
    renamed.platforms[0].segment = new_id;
    renamed.signals[0].segment = new_id;
    let laid_again = laid_known_curve(Some(&renamed)).track;
    assert_eq!(laid_again.segments[0].id, new_id);
    assert_same_places(&laid_again, 1e-4);

    let trimmed = edit::trim_segment(&track, id, 1200.0, 2000.0).unwrap();
    assert_eq!(trimmed.platforms[0].start_distance, 0.0);
    assert!((trimmed.signals[0].distance - 50.0).abs() < 1e-6);
    let trimmed = edit::trim_segment(&track, id, 0.0, 1200.0).unwrap();
    assert!(trimmed.signals.is_empty());
}

/// Height of the ground north of the canal of Frontignan, over it and south of it, with a hole for
/// the canal.
fn frontignan_ground() -> ElevationGrid {
    let heights = [
        (4200.0, 2.6),
        (4640.0, 4.5),
        (4885.0, 6.0),
        (4937.0, 6.0),
        (5233.0, 4.2),
        (5700.0, 2.75),
    ];
    let (columns, rows) = (351, 751);
    let height_at = |north: f64| {
        if (4902.0..4932.0).contains(&north) {
            return 0.5;
        }
        let end = heights
            .partition_point(|(other, _)| *other <= north)
            .clamp(1, heights.len() - 1);
        let ((start_north, start), (end_north, end)) = (heights[end - 1], heights[end]);
        start + (end - start) * (north - start_north) / (end_north - start_north)
    };
    ElevationGrid {
        west: FRONTIGNAN.west,
        north: FRONTIGNAN.north,
        spacing: 2.0,
        columns,
        rows,
        heights: (0..rows)
            .flat_map(|row| {
                let height = height_at(FRONTIGNAN.north - 2.0 * row as f64);
                std::iter::repeat_n(height as f32, columns)
            })
            .collect(),
    }
}

/// Published for track V2 only.
fn frontignan_gradients() -> Vec<GradientSection> {
    let places = [
        dvec2(4988.0, 5854.0),
        dvec2(4808.0, 5233.0),
        dvec2(4762.0, 4937.0),
        dvec2(4756.0, 4885.0),
        dvec2(4718.0, 4638.0),
    ];
    let kilometre_points = [96_808.0, 97_450.0, 97_748.0, 97_800.0, 98_050.0];
    [3.1, 6.1, 0.0, -6.1]
        .into_iter()
        .enumerate()
        .map(|(index, per_mille)| GradientSection {
            section: LineSection {
                identifier: index.to_string(),
                line: "810000".to_owned(),
                line_part: None,
                track: Some("810000-1-V2".to_owned()),
                start_kilometre_point: kilometre_points[index],
                end_kilometre_point: kilometre_points[index + 1],
                start_position: Some(places[index]),
                end_position: Some(places[index + 1]),
            },
            per_mille,
        })
        .collect()
}

#[test]
fn frontignan_is_laid_with_its_crossovers_and_its_canal() {
    let route = Projection {
        central_latitude_degrees: 43.4,
        central_longitude_degrees: 3.7,
    };
    let mut features = crate::overpass::parse(
        include_bytes!("fixtures/frontignan.json"),
        &crate::overpass::tests::source("osm_railway"),
        &Converter::new(4326, &route).unwrap(),
        &FRONTIGNAN,
    )
    .unwrap();
    features.gradients = frontignan_gradients();
    let tracks = select_line_tracks(&features.tracks, "810000");
    let Laying { track, report } =
        lay(&tracks, &features, &[frontignan_ground()], FRONTIGNAN, None);

    let switch_count = track
        .nodes
        .iter()
        .filter(|node| matches!(node.kind, NodeKind::Switch { .. }))
        .count();
    assert_eq!((track.segments.len(), track.nodes.len()), (8, 8));
    assert_eq!(switch_count, 4);
    let deviations = report.segments.iter().flat_map(|laid| &laid.deviations);
    let largest = deviations
        .map(|deviation| deviation.maximum)
        .fold(0.0, f64::max);
    assert!(largest < 1.0, "{largest} m");
    for element in track.segments.iter().flat_map(|segment| &segment.profile) {
        let (start, end) = element.gradients_per_mille();
        assert!(start.abs().max(end.abs()) < 8.0, "{element:?}");
    }
    assert!(
        track
            .speed_limits
            .iter()
            .any(|limit| limit.kilometres_per_hour == 160.0)
    );
    assert!(!track.structures.is_empty());
    assert!(
        report
            .ground_gaps
            .iter()
            .any(|gap| gap.known_structure == Some(StructureKind::Bridge) && gap.height > 3.0),
        "{:?}",
        report.ground_gaps
    );

    let text = track_file_text(&track).unwrap();
    let read: TrackFile = parse(&text).unwrap();
    assert_eq!(track_file_text(&read).unwrap(), text);
}
