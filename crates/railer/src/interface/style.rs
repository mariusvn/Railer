//! The `.dark` theme of docs/ui-mockups/style.css.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use egui::style::{HandleShape, WidgetVisuals};
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke,
    TextStyle, vec2,
};

pub const WINDOW: Color32 = Color32::from_rgb(0x23, 0x28, 0x2a);
pub const CAPTION: Color32 = Color32::from_rgb(0x2e, 0x35, 0x38);
pub const FIELD: Color32 = Color32::from_rgb(0x17, 0x1b, 0x1d);
pub const HOVER: Color32 = Color32::from_rgb(0x35, 0x3d, 0x41);
pub const BORDER: Color32 = Color32::from_rgb(0x4a, 0x55, 0x59);
pub const TEXT: Color32 = Color32::from_rgb(0xe8, 0xec, 0xea);
pub const MUTED: Color32 = Color32::from_rgb(0xab, 0xb5, 0xb4);
pub const ACCENT: Color32 = Color32::from_rgb(0x2d, 0x7a, 0x86);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0x38, 0x90, 0x9e);
pub const WARNING: Color32 = Color32::from_rgb(0xe8, 0xad, 0x45);
pub const DANGER: Color32 = Color32::from_rgb(0xf0, 0x7f, 0x70);

const TEXT_SIZE: f32 = 14.0;
const CODE_SIZE: f32 = 12.0;

pub fn text_font() -> FontId {
    FontId::proportional(TEXT_SIZE)
}

pub fn heading_font() -> FontId {
    FontId::new(TEXT_SIZE, heading_family())
}

fn heading_family() -> FontFamily {
    FontFamily::Name("heading".into())
}

pub fn apply(context: &egui::Context) {
    context.set_fonts(load_fonts());
    context.all_styles_mut(|style| {
        style.text_styles = BTreeMap::from([
            (TextStyle::Small, FontId::proportional(CODE_SIZE)),
            (TextStyle::Body, text_font()),
            (TextStyle::Button, text_font()),
            (TextStyle::Monospace, FontId::monospace(CODE_SIZE)),
            (TextStyle::Heading, heading_font()),
        ]);

        let spacing = &mut style.spacing;
        spacing.button_padding = vec2(8.0, 2.0);
        spacing.interact_size = vec2(40.0, 24.0);
        spacing.icon_width = 13.0;
        spacing.icon_width_inner = 7.0;
        spacing.icon_spacing = 8.0;

        let widget = |fill: Color32, border: Color32| WidgetVisuals {
            bg_fill: fill,
            weak_bg_fill: fill,
            bg_stroke: Stroke::new(1.0, border),
            corner_radius: CornerRadius::same(2),
            fg_stroke: Stroke::new(1.0, TEXT),
            expansion: 0.0,
        };
        let visuals = &mut style.visuals;
        visuals.widgets.noninteractive = widget(WINDOW, BORDER);
        visuals.widgets.inactive = widget(FIELD, BORDER);
        visuals.widgets.hovered = widget(HOVER, BORDER);
        visuals.widgets.active = widget(HOVER, ACCENT);
        visuals.widgets.open = widget(HOVER, BORDER);
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke = Stroke::new(1.0, TEXT);
        visuals.extreme_bg_color = FIELD;
        visuals.window_fill = WINDOW;
        visuals.window_stroke = Stroke::new(1.0, BORDER);
        visuals.menu_corner_radius = CornerRadius::same(2);
        visuals.popup_shadow = Shadow::NONE;
        visuals.slider_trailing_fill = true;
        visuals.handle_shape = HandleShape::Circle;
    });
}

/// The mockups use the fonts of Windows, which cannot be shipped with the game. Elsewhere, the
/// fonts of egui replace them.
fn load_fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let default_fonts = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.insert(heading_family(), default_fonts);

    let windows_directory = std::env::var_os("SystemRoot").unwrap_or_default();
    let font_directory = PathBuf::from(windows_directory).join("Fonts");
    for (file_name, family) in [
        ("segoeui.ttf", FontFamily::Proportional),
        ("seguisb.ttf", heading_family()),
        ("consola.ttf", FontFamily::Monospace),
    ] {
        if let Ok(font_file) = std::fs::read(font_directory.join(file_name)) {
            let font_data = Arc::new(FontData::from_owned(font_file));
            fonts.font_data.insert(file_name.to_owned(), font_data);
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, file_name.to_owned());
        }
    }
    fonts
}
