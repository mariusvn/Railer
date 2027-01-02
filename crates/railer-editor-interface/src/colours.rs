//! Colours of the overlays. Mockup: docs/ui-mockups/editor.html.

use egui::Color32;
use railer_sim::format::terrain_layers::GroundMaterial;

use railer_editor::overlay::SourceLook;
use railer_editor::yards::SidingUse;

/// Around everything drawn over the image, to stand out on any ground.
pub const INK: Color32 = Color32::from_rgb(0x15, 0x19, 0x1a);
pub const RAIL: Color32 = Color32::from_rgb(0xf1, 0xf3, 0xf1);
pub const SELECTED: Color32 = Color32::from_rgb(0x8f, 0xe6, 0xf5);
pub const GROUND: Color32 = Color32::from_rgb(0x6b, 0x6a, 0x55);
pub const BRIDGE: Color32 = Color32::from_rgb(0xc9, 0xcf, 0xcc);
pub const PLATFORM: Color32 = Color32::from_rgb(0xb4, 0xb2, 0xa8);
pub const PLATFORM_EDGE: Color32 = Color32::from_rgb(0x55, 0x56, 0x4f);
pub const BUILDING: Color32 = Color32::from_rgb(0xb9, 0x8f, 0x72);
pub const VEGETATION: Color32 = Color32::from_rgb(0x59, 0x68, 0x4a);
/// The arrow that changes a height.
pub const GIZMO: Color32 = Color32::from_rgb(0x8b, 0xd4, 0x50);
pub const RAISED: Color32 = Color32::from_rgb(0xe8, 0xad, 0x45);
pub const LOWERED: Color32 = Color32::from_rgb(0x4f, 0x8f, 0xd0);
/// Vehicles that stand on a track of a yard.
pub const STANDING_TRAIN: Color32 = Color32::from_rgb(0x8b, 0x5e, 0x3c);
/// Where a route without any data has nothing to show.
pub const BLANK_LAND: Color32 = Color32::from_rgb(0x5e, 0x63, 0x58);

/// The average colour of a ground material, as in `renderer/ground_materials.rs`.
pub fn material_colour(material: GroundMaterial) -> [u8; 3] {
    match material {
        GroundMaterial::DryGrass => [113, 107, 82],
        GroundMaterial::GarrigueSoil => [142, 121, 101],
        GroundMaterial::Limestone => [155, 151, 143],
        GroundMaterial::Sand => [170, 158, 137],
        GroundMaterial::SaltMarsh => [110, 105, 92],
        GroundMaterial::FieldSoil => [141, 125, 106],
        GroundMaterial::Gravel => [142, 136, 125],
        GroundMaterial::Asphalt => [99, 98, 96],
        GroundMaterial::OldAsphalt => [126, 123, 117],
        GroundMaterial::ConcreteSlabs => [164, 159, 149],
        GroundMaterial::PavingStones => [150, 143, 132],
    }
}

pub fn siding_colour(usage: SidingUse) -> Color32 {
    match usage {
        SidingUse::Wagons => Color32::from_rgb(0xe8, 0xad, 0x45),
        SidingUse::Depot => Color32::from_rgb(0x6f, 0xa8, 0xdc),
        SidingUse::KeptClear => Color32::from_rgb(0xb9, 0xbd, 0xb8),
    }
}

pub fn source_colour(look: SourceLook) -> Color32 {
    match look {
        SourceLook::RealTracks => Color32::from_rgb(0xff, 0xb3, 0xe6),
        SourceLook::LineData | SourceLook::LinePoints => Color32::from_rgb(0xdc, 0xcb, 0xff),
        SourceLook::Buildings => Color32::from_rgb(0xff, 0xf0, 0xb0),
        SourceLook::Water => Color32::from_rgb(0x7f, 0xb7, 0xd6),
        SourceLook::Contours => Color32::from_rgb(0x95, 0x95, 0x95),
    }
}
