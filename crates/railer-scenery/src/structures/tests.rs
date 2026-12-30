use glam::{DVec2, DVec3, Vec3};

use super::preview::{Sheets, View, draw, surroundings, triangles_of};
use super::samples::samples;
use super::shape::Shape;
use super::*;
use crate::processor_cores::map_in_parallel;

const MOST_PARTS: usize = 11;

/// For each level of a whole structure, all of its nodes together.
fn budget(name: &str) -> [usize; 3] {
    match name.split('_').next() {
        // Balusters, viaducts and trusses have many small pieces, and are longer.
        Some("under") => [3700, 1800, 700],
        Some("over") => [4200, 2200, 850],
        Some("crossing") => [3000, 1200, 700],
        // Two pieces of it.
        Some("tunnel") => [400, 200, 120],
        _ => [800, 600, 350],
    }
}

/// Corners in the plane of a triangle.
fn flattened(corners: [DVec3; 3], [right, up]: [DVec3; 2]) -> [DVec2; 3] {
    corners.map(|corner| DVec2::new(corner.dot(right), corner.dot(up)))
}

/// What two triangles of the same plane share, in square metres.
fn shared_area(first: [DVec2; 3], second: [DVec2; 3]) -> f64 {
    let counter_clockwise = |mut corners: [DVec2; 3]| {
        if (corners[1] - corners[0]).perp_dot(corners[2] - corners[0]) < 0.0 {
            corners.swap(1, 2);
        }
        corners
    };
    let (first, second) = (counter_clockwise(first), counter_clockwise(second));
    let mut left: Vec<DVec2> = first.to_vec();
    for index in 0..3 {
        let (from, to) = (second[index], second[(index + 1) % 3]);
        let side = |point: DVec2| (to - from).perp_dot(point - from);
        let mut kept = Vec::new();
        for place in 0..left.len() {
            let (here, next) = (left[place], left[(place + 1) % left.len()]);
            let (inside, next_inside) = (side(here), side(next));
            if inside >= 0.0 {
                kept.push(here);
            }
            if (inside > 0.0) != (next_inside > 0.0) && inside != next_inside {
                kept.push(here.lerp(next, inside / (inside - next_inside)));
            }
        }
        left = kept;
        if left.len() < 3 {
            return 0.0;
        }
    }
    (1..left.len() - 1)
        .map(|index| (left[index] - left[0]).perp_dot(left[index + 1] - left[0]) / 2.0)
        .sum()
}

fn faults(shape: &Shape) -> Vec<String> {
    const SAME_PLANE: f64 = 0.002;
    const LARGEST_OVERLAP: f64 = 0.002;
    /// A sliver between two pieces of one wall: they look the same.
    const LARGEST_SAME_OVERLAP: f64 = 0.01;
    let mut faults = Vec::new();
    let mut known: Vec<([DVec3; 3], DVec3, &str)> = Vec::new();
    for (material, corners) in shape.triangles() {
        let places = corners.map(|vertex| Vec3::from(vertex.position).as_dvec3());
        let flat = (places[1] - places[0]).cross(places[2] - places[0]);
        if !flat.is_finite() || flat.length() < 1e-9 {
            faults.push(format!("{}: no area at {}", material.name, places[0]));
            continue;
        }
        let flat = flat.normalize();
        for vertex in corners {
            let normal = Vec3::from(vertex.normal).as_dvec3();
            if (normal.length() - 1.0).abs() > 0.001 || normal.dot(flat) < 0.5 {
                faults.push(format!("{}: wrong normal at {}", material.name, places[0]));
            }
        }
        for (others, other_flat, other_name) in &known {
            if flat.dot(*other_flat) < 0.9999
                || places
                    .iter()
                    .any(|place| (*place - others[0]).dot(*other_flat).abs() > SAME_PLANE)
            {
                continue;
            }
            let right = other_flat.any_orthonormal_vector();
            let axes = [right, other_flat.cross(right)];
            let shared = shared_area(flattened(places, axes), flattened(*others, axes));
            let largest = if material.name == *other_name {
                LARGEST_SAME_OVERLAP
            } else {
                LARGEST_OVERLAP
            };
            if shared > largest {
                faults.push(format!(
                    "{} over {other_name}: {shared:.4} m2 at {:.2}",
                    material.name,
                    super::shape::middle(&places)
                ));
            }
        }
        known.push((places, flat, material.name));
    }
    faults
}

fn problems_of(name: &str, structure: &Structure) -> Vec<String> {
    if let Err(error) = structure.validate() {
        return vec![format!("{name}: {error:#}")];
    }
    let mut problems = Vec::new();
    let nodes = build(structure);
    for (level, most_triangles) in budget(name).into_iter().enumerate() {
        let mut report =
            |problem: String| problems.push(format!("{name} level {level}: {problem}"));
        let shapes = || nodes.iter().map(|node| &node.levels[level]);
        let count: usize = shapes().map(Shape::triangle_count).sum();
        if count > most_triangles {
            report(format!("{count} triangles"));
        }
        for shape in shapes() {
            if shape.parts.len() > MOST_PARTS {
                report(format!("{} materials", shape.parts.len()));
            }
            let found = faults(shape);
            if let Some(first) = found.first() {
                report(format!("{} faults, {first}", found.len()));
            }
        }
        // With the ground, which hides what is open below it.
        let mut triangles = triangles_of(&nodes, level);
        triangles.extend(surroundings(structure));
        for eye in [
            DVec3::new(30.0, 14.0, -12.0),
            DVec3::new(-30.0, 14.0, 12.0),
            DVec3::new(24.0, 1.8, 3.0),
            DVec3::new(-5.0, 1.8, -24.0),
        ] {
            // Nobody sees the back of a wall or of a tunnel mouth, inside the bank.
            let is_behind = match structure {
                Structure::RetainingWall(_) => eye.x < 0.0,
                Structure::TunnelPortal(_) => eye.z > -13.0,
                // Only its inside is ever seen.
                Structure::Tunnel(_) => true,
                _ => false,
            };
            if is_behind {
                continue;
            }
            let view = View {
                eye,
                target: DVec3::ZERO,
                field_of_view: 60.0,
            };
            let holes = draw(&triangles, &Sheets::default(), &view, [320, 200]).wrong_side_count;
            if holes > 3 {
                report(format!("{holes} pixels of holes from {eye}"));
            }
        }
    }
    problems
}

#[test]
fn every_sample_is_clean_closed_and_light() {
    let samples = samples();
    let problems = map_in_parallel(&samples, |(name, structure)| problems_of(name, structure));
    let problems = problems.concat();
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_edges_of_a_skewed_deck_stay_parallel_to_its_road() {
    let way = super::way::Way::new(
        &[[0.0, 0.0, 0.0], [0.0, 0.0, 20.0]],
        [30.0, -20.0],
        Level::Full,
    );
    for (distance, skew) in [(0.0, 30.0_f64), (20.0, -20.0)] {
        for offset in [-5.0, 5.0] {
            let corner = way.place(distance, offset, 0.0);
            assert!((corner.x - offset).abs() < 1e-9);
            let expected = distance + offset * skew.to_radians().tan();
            assert!((corner.z - expected).abs() < 1e-9);
        }
    }
}
