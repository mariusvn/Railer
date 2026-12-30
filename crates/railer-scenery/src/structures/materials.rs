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
        tile: None,
    }
}

/// A scan that `assets/materials/masonry.py` prepares, and the metres that it covers along and down.
const fn scan(name: &'static str, color: [u8; 3], tile: [f64; 2]) -> StructureMaterial {
    StructureMaterial {
        tile: Some(tile),
        ..material(name, color, 0.92)
    }
}

/// A wall, with the material that its upright faces take: a scan, or a sheet that
/// `assets/cad/weathering/paint_sheets.py` paints, where the rain runs down from the top.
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
static CONCRETE_SCAN: StructureMaterial =
    scan("masonry_concrete_painted", [0x8A, 0x85, 0x7C], [8.0, 4.0]);
static SHOTCRETE_SCAN: StructureMaterial =
    scan("masonry_shotcrete_painted", [0x80, 0x7D, 0x75], [8.0, 4.0]);
static CUT_STONE_SCAN: StructureMaterial =
    scan("masonry_cut_stone_painted", [0x96, 0x8C, 0x7A], [12.0, 6.0]);
static RUBBLE_SCAN: StructureMaterial =
    scan("masonry_rubble_painted", [0x7A, 0x70, 0x61], [9.2, 4.6]);
static ROCK_BLOCKS_SCAN: StructureMaterial = scan(
    "masonry_rock_blocks_painted",
    [0x7A, 0x74, 0x68],
    [12.0, 6.0],
);
static BRICK_SCAN: StructureMaterial =
    scan("masonry_brick_painted", [0x8A, 0x54, 0x42], [12.0, 6.0]);
static DARK_BRICK_SCAN: StructureMaterial = scan(
    "masonry_dark_brick_painted",
    [0x5C, 0x46, 0x3E],
    [12.0, 6.0],
);
static ROCK_SCAN: StructureMaterial = scan("masonry_rock_painted", [0x80, 0x75, 0x66], [16.0, 8.0]);

static SHOTCRETE: StructureMaterial = wall(
    &SHOTCRETE_SCAN,
    "masonry_shotcrete",
    [0x80, 0x7D, 0x75],
    0.95,
);
static ROCK_BLOCKS: StructureMaterial = wall(
    &ROCK_BLOCKS_SCAN,
    "masonry_rock_blocks",
    [0x7A, 0x74, 0x68],
    0.95,
);
static DARK_BRICK: StructureMaterial = wall(
    &DARK_BRICK_SCAN,
    "masonry_dark_brick",
    [0x5C, 0x46, 0x3E],
    0.9,
);
static ROCK: StructureMaterial = wall(&ROCK_SCAN, "masonry_rock", [0x80, 0x75, 0x66], 0.95);
/// Of a tunnel, beside the ballast.
pub static FLOOR: StructureMaterial = material("bridge_concrete_dark", [0x4E, 0x4A, 0x43], 0.95);

static STONE: StructureMaterial =
    wall(&CUT_STONE_SCAN, "weathered_stone", [0xA3, 0x9A, 0x8A], 0.95);
static DRESSED_STONE: StructureMaterial =
    material("carved_weathered_stone", [0xB4, 0xAB, 0x99], 0.95);
static RUBBLE: StructureMaterial = wall(&RUBBLE_SCAN, "rubble_stone", [0x85, 0x7C, 0x70], 0.95);
static BRICK: StructureMaterial = wall(&BRICK_SCAN, "brick", [0x8A, 0x4B, 0x3B], 0.9);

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
        Masonry::Shotcrete => &SHOTCRETE,
        Masonry::RockBlocks => &ROCK_BLOCKS,
        Masonry::DarkBrick => &DARK_BRICK,
        Masonry::Rock => &ROCK,
    }
}

/// The inside of a tunnel, without the marks of the rain.
pub fn lining(masonry: Masonry) -> &'static StructureMaterial {
    match masonry {
        Masonry::Concrete => &CONCRETE_SCAN,
        Masonry::Stone => &CUT_STONE_SCAN,
        Masonry::Rubble => &RUBBLE_SCAN,
        Masonry::Brick => &BRICK_SCAN,
        Masonry::Shotcrete => &SHOTCRETE_SCAN,
        Masonry::RockBlocks => &ROCK_BLOCKS_SCAN,
        Masonry::DarkBrick => &DARK_BRICK_SCAN,
        Masonry::Rock => &ROCK_SCAN,
    }
}

/// Of the copings, and of the rings around arches.
pub fn trim(masonry: Masonry) -> &'static StructureMaterial {
    match masonry {
        Masonry::Concrete | Masonry::Shotcrete => &CONCRETE,
        Masonry::Stone
        | Masonry::Rubble
        | Masonry::RockBlocks
        | Masonry::Brick
        | Masonry::DarkBrick
        | Masonry::Rock => &DRESSED_STONE,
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
