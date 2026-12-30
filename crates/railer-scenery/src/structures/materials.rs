//! Colours measured on photos for the models of `assets/cad`, under the same names.

use railer_sim::format::structure::{Masonry, Paint};

use super::shape::StructureMaterial;

const fn material(name: &'static str, color: [u8; 3], roughness: f32) -> StructureMaterial {
    StructureMaterial {
        name,
        color,
        metallic: 0.0,
        roughness,
        weathered: None,
        driven: None,
    }
}

/// A wall, with the material that its upright faces take: `assets/cad/weathering/paint_sheets.py`
/// paints a sheet for it, where the rain runs down from the top.
const fn wall(
    weathered: &'static StructureMaterial,
    name: &'static str,
    color: [u8; 3],
    roughness: f32,
) -> StructureMaterial {
    StructureMaterial {
        weathered: Some(weathered),
        ..material(name, color, roughness)
    }
}

static WEATHERED_CONCRETE: StructureMaterial =
    material("bridge_concrete_painted", [0xA5, 0x9F, 0x92], 0.93);
pub static CONCRETE: StructureMaterial = wall(
    &WEATHERED_CONCRETE,
    "bridge_concrete",
    [0xA5, 0x9F, 0x92],
    0.93,
);
pub static DARK_CONCRETE: StructureMaterial =
    material("bridge_concrete_dark", [0x7E, 0x78, 0x6C], 0.95);
pub static PAVEMENT: StructureMaterial = material("bridge_pavement", [0x8F, 0x8B, 0x82], 0.95);
static DRIVEN_ROAD: StructureMaterial = material("crossing_road_painted", [0x5E, 0x5C, 0x55], 0.95);
/// Its upper faces take a sheet with cracks, patches and the marks of the wheels.
pub static ROAD: StructureMaterial = StructureMaterial {
    driven: Some(&DRIVEN_ROAD),
    ..material("bridge_road", [0x55, 0x54, 0x4F], 0.95)
};
pub static MARKING: StructureMaterial = material("bridge_road_marking", [0xD9, 0xD7, 0xCC], 0.8);
pub static SCREEN: StructureMaterial = material("steel_mesh", [0x8D, 0x91, 0x91], 0.6);
pub static GALVANISED: StructureMaterial = material("galvanised_steel", [0xA2, 0xA5, 0xA5], 0.55);
pub static PANEL: StructureMaterial = material("crossing_panel", [0x4E, 0x4C, 0x48], 0.95);
/// Seen from above, see `PANEL_SHEET` in crossing.rs.
pub static PANEL_TOP: StructureMaterial =
    material("crossing_panel_painted", [0x55, 0x52, 0x4C], 0.95);
/// Grit and earth beside a road.
pub static VERGE: StructureMaterial = material("crossing_verge", [0x6F, 0x65, 0x52], 0.97);
pub static KERB: StructureMaterial = material("crossing_kerb", [0xD5, 0xD2, 0xC6], 0.85);
pub static BARRIER_GREY: StructureMaterial = material("barrier_grey", [0x9A, 0xA0, 0xA0], 0.6);
pub static BARRIER_WHITE: StructureMaterial = material("barrier_white", [0xE8, 0xE7, 0xE1], 0.5);
pub static BARRIER_RED: StructureMaterial = material("barrier_red", [0xB3, 0x20, 0x1F], 0.5);
pub static TARGET_BLACK: StructureMaterial =
    material("crossing_target_black", [0x17, 0x18, 0x1A], 0.6);
/// The game lights what has this name.
pub static RED_LAMP: StructureMaterial = material("crossing_lamp_red", [0x8E, 0x15, 0x12], 0.25);
static STONE_LINING: StructureMaterial = material("tunnel_lining", [0x6B, 0x64, 0x5A], 0.95);
static CONCRETE_LINING: StructureMaterial = material("bridge_concrete", [0x82, 0x7E, 0x75], 0.93);
static RUBBLE_LINING: StructureMaterial = material("rubble_stone", [0x62, 0x5B, 0x52], 0.95);
static BRICK_LINING: StructureMaterial = material("brick", [0x65, 0x3C, 0x31], 0.9);
/// Of a tunnel, beside the ballast.
pub static FLOOR: StructureMaterial = material("bridge_concrete_dark", [0x4E, 0x4A, 0x43], 0.95);

static WEATHERED_STONE: StructureMaterial =
    material("weathered_stone_painted", [0xA3, 0x9A, 0x8A], 0.95);
static STONE: StructureMaterial = wall(
    &WEATHERED_STONE,
    "weathered_stone",
    [0xA3, 0x9A, 0x8A],
    0.95,
);
static DRESSED_STONE: StructureMaterial =
    material("carved_weathered_stone", [0xB4, 0xAB, 0x99], 0.95);
static WEATHERED_RUBBLE: StructureMaterial =
    material("rubble_stone_painted", [0x85, 0x7C, 0x70], 0.95);
static RUBBLE: StructureMaterial =
    wall(&WEATHERED_RUBBLE, "rubble_stone", [0x85, 0x7C, 0x70], 0.95);
static WEATHERED_BRICK: StructureMaterial = material("brick_painted", [0x8A, 0x4B, 0x3B], 0.9);
static BRICK: StructureMaterial = wall(&WEATHERED_BRICK, "brick", [0x8A, 0x4B, 0x3B], 0.9);

static GREY_PAINT: StructureMaterial = material("bridge_railing_grey", [0x8F, 0x96, 0x98], 0.6);
static GREEN_PAINT: StructureMaterial = material("bridge_steel_green", [0x7C, 0x9A, 0x80], 0.6);
static BLUE_PAINT: StructureMaterial = material("bridge_steel_blue", [0x3F, 0x6E, 0x9E], 0.5);
static RUST_PAINT: StructureMaterial = material("bridge_steel_rust", [0x8C, 0x6A, 0x55], 0.8);
static WHITE_PAINT: StructureMaterial = material("painted_steel_white", [0xDD, 0xE0, 0xDE], 0.5);

pub fn walls(masonry: Masonry) -> &'static StructureMaterial {
    match masonry {
        Masonry::Concrete => &CONCRETE,
        Masonry::Stone => &STONE,
        Masonry::Rubble => &RUBBLE,
        Masonry::Brick => &BRICK,
    }
}

/// The inside of a tunnel: darker, and without the marks of the rain.
pub fn lining(masonry: Masonry) -> &'static StructureMaterial {
    match masonry {
        Masonry::Concrete => &CONCRETE_LINING,
        Masonry::Stone => &STONE_LINING,
        Masonry::Rubble => &RUBBLE_LINING,
        Masonry::Brick => &BRICK_LINING,
    }
}

/// Of the copings, and of the rings around arches.
pub fn trim(masonry: Masonry) -> &'static StructureMaterial {
    match masonry {
        Masonry::Concrete => &CONCRETE,
        Masonry::Stone | Masonry::Rubble | Masonry::Brick => &DRESSED_STONE,
    }
}

pub fn painted(paint: Paint) -> &'static StructureMaterial {
    match paint {
        Paint::Grey => &GREY_PAINT,
        Paint::Green => &GREEN_PAINT,
        Paint::Blue => &BLUE_PAINT,
        Paint::Rust => &RUST_PAINT,
        Paint::White => &WHITE_PAINT,
    }
}
