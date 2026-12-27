//! Colours of the overlays. Mockup: docs/ui-mockups/editor.html.

use egui::Color32;

use crate::editor::overlay::SourceLook;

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
pub const RAISED: Color32 = Color32::from_rgb(0xe8, 0xad, 0x45);
pub const LOWERED: Color32 = Color32::from_rgb(0x4f, 0x8f, 0xd0);
/// Where a route without any data has nothing to show.
pub const BLANK_LAND: Color32 = Color32::from_rgb(0x5e, 0x63, 0x58);

pub fn source_colour(look: SourceLook) -> Color32 {
    match look {
        SourceLook::RealTracks => Color32::from_rgb(0xff, 0xb3, 0xe6),
        SourceLook::LineData | SourceLook::LinePoints => Color32::from_rgb(0xdc, 0xcb, 0xff),
        SourceLook::Buildings => Color32::from_rgb(0xff, 0xf0, 0xb0),
        SourceLook::Water => Color32::from_rgb(0x7f, 0xb7, 0xd6),
        SourceLook::Contours => Color32::from_rgb(0xc8, 0xb4, 0x8a),
    }
}
