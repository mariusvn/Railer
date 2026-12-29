//! The tufts of grass: their blades, of different heights, bends and widths, and their ears. One mesh
//! covers one tuft near the camera, then one or two metres of meadow farther.

use std::f32::consts::TAU;

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use super::grass::GRASS_LEVELS;
use super::noise::RandomValues;

/// Of each level. In the order of the constants below.
pub const SHAPES_PER_LEVEL: usize = 4;
/// Fine and dense, in hollows and near water.
pub const TUSSOCK: u8 = 0;
/// Open and even, the most common one.
pub const MEADOW: u8 = 1;
/// Low leaves under tall stems with ears.
pub const OATS: u8 = 2;
/// Broad leaves close to the ground.
pub const WEED: u8 = 3;
/// Room for each shape in the list of blades.
pub const MOST_BLADES: usize = 28;

/// Must match shaders/grass.wgsl. Lengths are in metres, except the height.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GrassBlade {
    pub root: Vec2,
    /// How far its tip goes to the side, as a share of its height.
    pub lean: Vec2,
    /// As a share of that of the tuft.
    pub height: f32,
    pub width: f32,
    /// From 0 to 1. The blades of a tuft grow one after the other.
    pub threshold: f32,
    /// 1 for a stem with an ear.
    pub stem: f32,
}

struct Style {
    /// Metres, for the roots of a tuft.
    radius: f32,
    leans: [f32; 2],
    heights: [f32; 2],
    width: f32,
    /// Share of the blades.
    stems: f32,
}

const STYLES: [Style; SHAPES_PER_LEVEL] = [
    Style {
        radius: 0.1,
        leans: [0.25, 1.1],
        heights: [0.55, 1.0],
        width: 0.0045,
        stems: 0.05,
    },
    Style {
        radius: 0.17,
        leans: [0.2, 0.9],
        heights: [0.4, 1.0],
        width: 0.0055,
        stems: 0.08,
    },
    Style {
        radius: 0.15,
        leans: [0.3, 1.0],
        heights: [0.3, 0.7],
        width: 0.0055,
        stems: 0.2,
    },
    Style {
        radius: 0.07,
        leans: [0.6, 1.3],
        heights: [0.3, 0.75],
        width: 0.016,
        stems: 0.08,
    },
];

/// All the shapes of all the levels, each one with room for `MOST_BLADES`.
pub fn grass_blades() -> Vec<GrassBlade> {
    let mut blades = Vec::with_capacity(GRASS_LEVELS.len() * SHAPES_PER_LEVEL * MOST_BLADES);
    for (level_index, level) in GRASS_LEVELS.iter().enumerate() {
        for (shape, style) in STYLES.iter().enumerate() {
            let mut values = RandomValues::new((level_index * SHAPES_PER_LEVEL + shape) as u64);
            let mut random = |[low, high]: [f32; 2]| low + (high - low) * values.draw() as f32;
            let tufts: Vec<Vec2> = (0..level.tufts)
                .map(|tuft| {
                    // Evenly spread around, at different distances.
                    let angle = (tuft as f32 + random([0.0, 0.7])) / level.tufts as f32 * TAU;
                    Vec2::from_angle(angle) * level.reach * random([0.35, 1.0])
                })
                .collect();
            for index in 0..MOST_BLADES {
                if index >= level.blades {
                    blades.push(GrassBlade::zeroed());
                    continue;
                }
                let angle = random([0.0, TAU]);
                let distance = random([0.0, 1.0]).sqrt();
                let from_tuft = Vec2::from_angle(angle) * distance;
                // Stems are spread over the tufts, like the other blades.
                let is_stem = (index as f32 + 0.5) / level.blades as f32 > 1.0 - style.stems;
                // Blades at the edge of a tuft lean outwards, those of the middle anywhere.
                let direction = Vec2::from_angle(angle + random([-0.9, 0.9]));
                let lean = random(style.leans) * (0.55 + 0.45 * distance);
                blades.push(GrassBlade {
                    root: tufts[index % level.tufts] + from_tuft * style.radius * level.spread,
                    lean: direction * if is_stem { 0.12 + lean * 0.2 } else { lean },
                    height: if is_stem {
                        random([1.15, 1.5])
                    } else {
                        random(style.heights) * (1.1 - 0.3 * distance)
                    },
                    width: if is_stem {
                        0.004
                    } else {
                        style.width * random([0.75, 1.3])
                    },
                    threshold: random([0.0, 1.0]),
                    stem: f32::from(u8::from(is_stem)),
                });
            }
        }
    }
    blades
}
