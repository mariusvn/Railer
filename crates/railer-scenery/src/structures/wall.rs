//! Walls that hold a bank, along a road or the line.

use glam::{DVec2, DVec3};
use railer_sim::format::structure::RetainingWall;

use super::Level;
use super::materials::{painted, trim, walls};
use super::railing::{RailingLine, spread};
use super::shape::Shape;
use super::way::{Profile, Way, closed, rectangle};

const THICKNESS: f64 = 0.45;
const COPING_HEIGHT: f64 = 0.18;
const COPING_OVERHANG: f64 = 0.05;
/// How far the face leans back for each metre up.
const BATTER: f64 = 0.06;
const PILASTER_WIDTH: f64 = 0.7;
const PILASTER_RELIEF: f64 = 0.18;

/// The wall, then its railing.
pub fn build(wall: &RetainingWall, level: Level) -> [Shape; 2] {
    let way = Way::new(&wall.path, [0.0; 2], level);
    let (face, coping) = (walls(wall.masonry), trim(wall.masonry));
    let mut structure = Shape::default();
    let mut railings = Shape::default();
    let lowest = wall
        .path
        .iter()
        .map(|point| point[1])
        .fold(f64::MAX, f64::min);
    let depth = wall.foot - lowest;
    let foot_offset = |height: f64| -height * BATTER;
    let overhang = if level == Level::Distant {
        0.0
    } else {
        COPING_OVERHANG
    };
    let below = -COPING_HEIGHT;
    let line: [(f64, f64, _); 8] = [
        (foot_offset(depth), depth, face),
        (foot_offset(below), below, coping),
        (foot_offset(below) + overhang, below, coping),
        (foot_offset(below) + overhang, 0.0, coping),
        (-THICKNESS - overhang, 0.0, coping),
        (-THICKNESS - overhang, below, coping),
        (-THICKNESS, below, face),
        (-THICKNESS, depth, face),
    ];
    let profile: Profile = line
        .map(|(offset, height, material)| (DVec2::new(offset, height), material))
        .to_vec();
    let length = way.length();
    way.weather(&mut structure, 0.0, -depth);
    way.sweep(&mut structure, &profile, &way.stations(0.0..length));
    let body = closed(
        [line[0], line[1], line[6], line[7]]
            .map(|(offset, height, material)| (DVec2::new(offset, height), material))
            .to_vec(),
    );
    let cap = rectangle(
        coping,
        [-THICKNESS - overhang, foot_offset(below) + overhang],
        [below, 0.0],
    );
    for (distance, is_last) in [(0.0, false), (length, true)] {
        // The body has the material of its first corner.
        way.cap(&mut structure, &body, distance, is_last);
        way.cap(&mut structure, &cap, distance, is_last);
    }

    if wall.pilaster_spacing > 0.0 && level != Level::Distant {
        let inset = PILASTER_WIDTH;
        for distance in spread(inset, length - inset, wall.pilaster_spacing) {
            let outline = |height: f64| {
                let front = foot_offset(height) + PILASTER_RELIEF;
                let half = PILASTER_WIDTH / 2.0;
                [
                    (-half, foot_offset(height)),
                    (half, foot_offset(height)),
                    (half, front),
                    (-half, front),
                ]
                .map(|(along, offset)| way.place(distance + along, offset, height))
            };
            let [low, high] = [outline(depth), outline(below - 0.02)];
            let center = way.place(distance, foot_offset(depth), depth / 2.0);
            // Its back is against the wall.
            for (from, to) in [(1, 2), (2, 3), (3, 0)] {
                let side = [low[from], low[to], high[to], high[from]];
                let outward = (super::shape::middle(&side) - center).with_y(0.0);
                structure.face(coping, &side, outward);
            }
            structure.face(coping, &high, DVec3::Y);
        }
    }
    RailingLine {
        way: &way,
        offset: -THICKNESS / 2.0,
        height: 0.0,
        start: 0.02,
        end: length - 0.02,
    }
    .build(
        &mut railings,
        wall.railing,
        painted(wall.paint),
        [face, coping],
        level,
    );
    [structure, railings]
}
