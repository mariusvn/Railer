//! The face of a tunnel, with the first metres of its lining.

use std::f64::consts::FRAC_1_SQRT_2;

use glam::DVec3;
use railer_sim::format::structure::{TunnelPortal, TunnelShape, WingWalls};

use super::Level;
use super::materials::{FLOOR, trim, walls};
use super::shape::Shape;
use super::tunnel::{FLOOR_HEIGHT, Lining, outline, springing};
use super::way::Way;

const FACE_THICKNESS: f64 = 0.8;
const RING_WIDTH: f64 = 0.6;
const RELIEF: f64 = 0.05;
const COURSE_HEIGHT: f64 = 0.3;
const WING_THICKNESS: f64 = 0.5;

pub fn build(portal: &TunnelPortal, level: Level) -> Shape {
    let mut shape = Shape::default();
    let way = Way::new(&portal.path, [0.0; 2], level);
    let (wall, dressed) = (walls(portal.masonry), trim(portal.masonry));
    let origin = way.place(0.0, 0.0, 0.0).y;
    let foot = portal.foot - origin;
    way.weather(
        &mut shape,
        portal.height - COURSE_HEIGHT,
        portal.height - foot,
    );
    let opening = portal.opening();
    let springing = springing(portal.shape, opening);
    let outline = |extra: f64| outline(portal.shape, opening, foot, extra, level);
    let room = (portal.width - portal.opening_width) / 2.0 - portal.opening_offset.abs();
    let ring = if level == Level::Distant {
        0.0
    } else {
        RING_WIDTH
            .min(room * 0.6)
            .min((portal.height - portal.opening_height - COURSE_HEIGHT) * 0.8)
    };
    let relief = if ring > 0.0 { RELIEF } else { 0.0 };
    let [inner, outer] = [outline(0.0), outline(ring)];
    let backward = -way.forward(0.0);
    let at = |(offset, height): (f64, f64), distance: f64| way.place(distance, offset, height);
    let axis = at((opening.offset, springing.min(opening.height / 2.0)), 0.0);

    // The lining, seen from inside.
    let mut stations = way.stations(0.0..way.length());
    stations[0] = -relief;
    let end = portal.end_of_lining();
    Lining {
        way: &way,
        shape: portal.shape,
        masonry: portal.lining_masonry(),
        level,
    }
    .build(&mut shape, &stations, |distance| {
        opening.lerp(end, (distance / way.length()).max(0.0))
    });
    // Under its floor, where the ground stops lower.
    let edges = [inner[0].0, inner[inner.len() - 1].0];
    let step = [
        (edges[0], foot),
        (edges[1], foot),
        (edges[1], FLOOR_HEIGHT),
        (edges[0], FLOOR_HEIGHT),
    ];
    if foot < FLOOR_HEIGHT {
        shape.face(&FLOOR, &step.map(|point| at(point, -relief)), backward);
    }

    // The ring of dressed stones, in front of the face.
    if ring > 0.0 {
        for index in 0..inner.len() - 1 {
            let (first, second) = (index, index + 1);
            let front = [inner[first], inner[second], outer[second], outer[first]]
                .map(|point| at(point, -relief));
            shape.face(dressed, &front, backward);
            let rim = [
                at(outer[first], -relief),
                at(outer[second], -relief),
                at(outer[second], 0.0),
                at(outer[first], 0.0),
            ];
            shape.face(dressed, &rim, super::shape::middle(&rim) - axis);
        }
    }

    // The face around it: columns above the arc, then both sides.
    let half = portal.width / 2.0;
    let top = portal.height - COURSE_HEIGHT;
    let arc = &outer[1..outer.len() - 1];
    for pair in arc.windows(2) {
        let quad = [pair[0], pair[1], (pair[1].0, top), (pair[0].0, top)];
        shape.face(wall, &quad.map(|point| at(point, 0.0)), backward);
    }
    for side in [1.0, -1.0] {
        let edge = opening.offset + side * (portal.opening_width / 2.0 + ring);
        let quad = [
            (edge, foot),
            (side * half, foot),
            (side * half, top),
            (edge, top),
        ];
        // Split where the columns begin.
        let split = match portal.shape {
            TunnelShape::Vault => springing,
            TunnelShape::Square => springing + ring,
        };
        let low = [quad[0], quad[1], (side * half, split), (edge, split)];
        let high = [(edge, split), (side * half, split), quad[2], quad[3]];
        for part in [low, high] {
            shape.face(wall, &part.map(|point| at(point, 0.0)), backward);
        }
        let flank = [
            at((side * half, foot), 0.0),
            at((side * half, foot), FACE_THICKNESS),
            at((side * half, top), FACE_THICKNESS),
            at((side * half, top), 0.0),
        ];
        shape.face(wall, &flank, way.leftward(0.0) * side);
    }
    // Above the lining.
    let crown = portal.opening_height + 0.05;
    let back = [(-half, crown), (half, crown), (half, top), (-half, top)]
        .map(|point| at(point, FACE_THICKNESS));
    shape.face(wall, &back, -backward);
    let overhang = if level == Level::Distant { 0.0 } else { 0.12 };
    let course = [
        (half + overhang, -overhang),
        (-half - overhang, -overhang),
        (-half - overhang, FACE_THICKNESS + overhang),
        (half + overhang, FACE_THICKNESS + overhang),
    ]
    .map(|(offset, distance)| at((offset, top), distance));
    shape.prism(dressed, &course, DVec3::Y * COURSE_HEIGHT, [true, true]);

    if portal.wing_walls != WingWalls::None {
        for side in [1.0, -1.0] {
            let outward = way.leftward(0.0) * side;
            let along = if portal.wing_walls == WingWalls::Splayed {
                (backward + outward) * FRAC_1_SQRT_2
            } else {
                backward
            };
            // Towards the track.
            let face = (backward - along * backward.dot(along) - outward)
                .reject_from(along)
                .with_y(0.0)
                .normalize();
            let corner = at((side * half, 0.0), 0.0);
            let run = ((portal.height - COURSE_HEIGHT - 1.5) * 1.5).clamp(1.0, 12.0);
            let end_top = (top - run / 1.5).max(foot + 0.3);
            let place = |distance: f64, height: f64, depth: f64| {
                corner + along * distance - face * depth + DVec3::Y * height
            };
            let section = |depth: f64| {
                [
                    place(0.0, foot, depth),
                    place(run, foot, depth),
                    place(run, end_top, depth),
                    place(0.0, top, depth),
                ]
            };
            let [front, rear] = [section(0.0), section(WING_THICKNESS)];
            shape.face(wall, &front, face);
            shape.face(wall, &rear, -face);
            shape.face(wall, &[front[1], rear[1], rear[2], front[2]], along);
            shape.face(dressed, &[front[2], rear[2], rear[3], front[3]], DVec3::Y);
        }
    }
    shape
}
