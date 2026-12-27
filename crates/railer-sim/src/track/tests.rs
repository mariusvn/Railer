use std::path::Path as FilePath;

use super::*;
use crate::format::parse;
use crate::format::read_file;
use crate::format::route::RouteFile;

const STEP: f64 = 0.1;
/// The tightest radius of the test route.
const LARGEST_CURVATURE: f64 = 1.0 / 500.0;

fn test_route_file(name: &str) -> std::path::PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../content/routes/test_route")
        .join(name)
}

fn at(segment: u32, distance: f64) -> TrackPosition {
    TrackPosition {
        segment: SegmentId(segment),
        distance,
    }
}

fn segment_numbers(path: &Path) -> Vec<u32> {
    path.segments().map(|step| step.segment.0).collect()
}

/// No jump in position or direction, gradients and cant included.
fn assert_continuous(track: &Track, path: &Path) {
    let mut previous = path.pose_at(track, 0.0);
    for step in 1..=(path.length() / STEP) as usize {
        let distance = step as f64 * STEP;
        let pose = path.pose_at(track, distance);
        let movement = pose.position - previous.position;
        assert!(
            (movement.length() - STEP).abs() < 2.0 * JOINT_POSITION_TOLERANCE,
            "moved {} m at {distance}",
            movement.length()
        );
        assert!(
            movement.normalize().dot(pose.forward()) > 0.9999,
            "does not face its movement at {distance}"
        );
        let forward = pose.forward();
        let gradient = forward.y / forward.x.hypot(forward.z);
        assert!((path.gradient_at(track, distance) - gradient).abs() < 1e-9);
        let turn = previous.orientation.angle_between(pose.orientation);
        assert!(
            turn < 1.5 * LARGEST_CURVATURE * STEP + JOINT_ANGLE_TOLERANCE,
            "turned {turn} rad at {distance}"
        );
        previous = pose;
    }
}

#[test]
fn both_branches_are_continuous_in_both_directions() {
    read_file::<RouteFile>(&test_route_file("route.ron")).unwrap();
    let track = Track::new(&read_file(&test_route_file("track.ron")).unwrap()).unwrap();

    for (origin, direction, destinations, expected_segments) in [
        (
            at(1, 0.0),
            Direction::Forward,
            vec![at(5, 0.0)],
            vec![1, 2, 4, 5],
        ),
        (
            at(1, 0.0),
            Direction::Forward,
            vec![at(3, 200.0), at(5, 0.0)],
            vec![1, 3, 4, 5],
        ),
        (
            at(5, 0.0),
            Direction::Forward,
            vec![at(1, 0.0)],
            vec![5, 4, 2, 1],
        ),
        (
            at(5, 0.0),
            Direction::Forward,
            vec![at(3, 200.0), at(1, 0.0)],
            vec![5, 4, 3, 1],
        ),
    ] {
        let path = Path::find(&track, origin, direction, &destinations).unwrap();
        assert_eq!(segment_numbers(&path), expected_segments);
        assert_continuous(&track, &path);
    }

    // From one branch to the other, the train would have to reverse.
    assert!(Path::find(&track, at(2, 10.0), Direction::Forward, &[at(3, 10.0)]).is_err());
}

#[test]
fn a_positive_radius_turns_right_and_a_positive_cant_leans_right() {
    let track = Track::new(&read_file(&test_route_file("track.ron")).unwrap()).unwrap();
    let curve = track.segment(SegmentId(4)).unwrap();
    let start = curve.pose_at(0.0);
    assert!(start.forward().distance(glam::DVec3::NEG_Z) < 1e-9);
    let middle = curve.pose_at(230.0);
    assert!(middle.position.x > 1.0, "north then right is east");
    let left = middle.orientation * glam::DVec3::X;
    assert!((left.y - 0.1 / 1.5).abs() < 1e-4, "{left}");
}

#[test]
fn segments_that_do_not_meet_are_refused() {
    let text = std::fs::read_to_string(test_route_file("track.ron")).unwrap();
    for (joined, apart) in [
        ("north: 300, height: 0", "north: 300.01, height: 0"),
        (
            "(distance: 460, millimetres: 0)",
            "(distance: 460, millimetres: 20)",
        ),
    ] {
        assert!(text.contains(joined), "{joined}");
        let file: TrackFile = parse(&text.replacen(joined, apart, 1)).unwrap();
        let error = Track::new(&file).err().expect(apart);
        assert!(format!("{error:#}").contains("node"), "{error:#}");
    }
}
