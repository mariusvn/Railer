//! Colours of the coast around Frontignan and Sète, measured on daylight photos of Wikimedia Commons:
//! `Rue du 8 Mai 1945, Frontignan, Hérault 02`, `Boulevard Gambetta, Frontignan, Hérault 02`,
//! `Frontignan vue vers Sete`, `Quai Voltaire, Frontignan, Hérault 01` and `Quai Maréchal de Lattre de
//! Tassigny, Sète 01`. The light of the photos is only roughly removed.

use crate::renderer::Surface;
use crate::track_mesh::Material;

/// Of a texture of each kind: metres, relief and colour, see content/surfaces.ron. The textures of the
/// roofs go down their slope.
const RENDER: Surface = Surface::new("render_wall", 4.0, 1.0, 0.8);
const CONCRETE: Surface = Surface::new("concrete_wall", 3.0, 1.0, 0.8);
const METAL_SHEET: Surface = Surface::new("ribbed_sheet", 1.0, 1.0, 0.6);
const TILES: Surface = Surface::new("roof_tiles", 2.0, 1.0, 1.0);
const PAINTED_WOOD: Surface = Surface::new("painted_wood", 1.0, 1.0, 0.6);
const SMOOTH_PLASTER: Surface = Surface::new("render_wall", 4.0, 0.5, 0.4);

const fn matte(surface: Surface, red: f32, green: f32, blue: f32) -> Material {
    Material {
        base_color: [red, green, blue],
        metallic: 0.0,
        roughness: 0.9,
        night_luminance: 0.0,
        casts_shadow: true,
        surface: Some(surface),
    }
}

pub static RENDERED_WALLS: [Material; 7] = [
    // Cream, off-white, sand, straw, ochre, pale pink and brick red.
    matte(RENDER, 0.58, 0.49, 0.35),
    matte(RENDER, 0.58, 0.56, 0.49),
    matte(RENDER, 0.47, 0.39, 0.28),
    matte(RENDER, 0.55, 0.42, 0.24),
    matte(RENDER, 0.38, 0.30, 0.17),
    matte(RENDER, 0.46, 0.35, 0.29),
    matte(RENDER, 0.24, 0.11, 0.07),
];
/// How often each wall colour comes first, out of 20 buildings.
pub const RENDERED_WALL_SHARES: [usize; 7] = [5, 5, 3, 2, 2, 2, 1];
/// Concrete, white, beige and blue-grey cladding.
pub static HALL_WALLS: [Material; 4] = [
    matte(CONCRETE, 0.36, 0.34, 0.31),
    matte(METAL_SHEET, 0.55, 0.55, 0.53),
    matte(METAL_SHEET, 0.45, 0.40, 0.31),
    matte(METAL_SHEET, 0.22, 0.27, 0.32),
];
pub static ROOF_TILES: [Material; 3] = [
    matte(TILES, 0.33, 0.20, 0.13),
    matte(TILES, 0.36, 0.25, 0.17),
    matte(TILES, 0.27, 0.13, 0.085),
];
pub static METAL_ROOFS: [Material; 2] = [
    matte(METAL_SHEET, 0.30, 0.30, 0.29),
    matte(METAL_SHEET, 0.42, 0.41, 0.38),
];
pub static GRAVEL: Material = matte(CONCRETE, 0.32, 0.30, 0.27);
/// Of shutters and doors: white, brown, green, grey-blue and pale grey.
pub static JOINERY: [Material; 5] = [
    matte(PAINTED_WOOD, 0.60, 0.60, 0.58),
    matte(PAINTED_WOOD, 0.12, 0.065, 0.04),
    matte(PAINTED_WOOD, 0.035, 0.11, 0.06),
    matte(PAINTED_WOOD, 0.10, 0.17, 0.21),
    matte(PAINTED_WOOD, 0.35, 0.36, 0.35),
];
/// Window frames and the plaster around openings.
pub static TRIM: Material = matte(SMOOTH_PLASTER, 0.62, 0.60, 0.55);
pub static GLASS: Material = glass(0.0);
/// Rooms with a small lamp, and with a ceiling lamp. The same as the others by day.
pub static LIT_GLASS: [Material; 2] = [glass(250.0), glass(900.0)];

const fn glass(night_luminance: f32) -> Material {
    Material {
        base_color: [0.03, 0.04, 0.045],
        metallic: 0.0,
        roughness: 0.1,
        night_luminance,
        casts_shadow: false,
        surface: None,
    }
}
