//! The two themes of docs/ui-mockups/style.css: light for the windows, dark over the 3D view.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use egui::style::{HandleShape, WidgetVisuals};
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke, Style,
    TextStyle, Theme, vec2,
};

pub struct Palette {
    pub window: Color32,
    pub caption: Color32,
    pub field: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

pub const LIGHT: Palette = Palette {
    window: Color32::from_rgb(0xec, 0xee, 0xed),
    caption: Color32::from_rgb(0xdd, 0xe1, 0xdf),
    field: Color32::from_rgb(0xfb, 0xfc, 0xfb),
    hover: Color32::from_rgb(0xdf, 0xe8, 0xe7),
    border: Color32::from_rgb(0xa3, 0xab, 0xa8),
    text: Color32::from_rgb(0x1c, 0x23, 0x21),
    muted: Color32::from_rgb(0x4d, 0x58, 0x55),
    accent: Color32::from_rgb(0x1d, 0x5a, 0x63),
    accent_hover: Color32::from_rgb(0x17, 0x4a, 0x51),
    on_accent: Color32::from_rgb(0xf7, 0xfa, 0xfa),
    warning: Color32::from_rgb(0x85, 0x51, 0x00),
    danger: Color32::from_rgb(0xa3, 0x27, 0x1b),
};

pub const DARK: Palette = Palette {
    window: Color32::from_rgb(0x23, 0x28, 0x2a),
    caption: Color32::from_rgb(0x2e, 0x35, 0x38),
    field: Color32::from_rgb(0x17, 0x1b, 0x1d),
    hover: Color32::from_rgb(0x35, 0x3d, 0x41),
    border: Color32::from_rgb(0x4a, 0x55, 0x59),
    text: Color32::from_rgb(0xe8, 0xec, 0xea),
    muted: Color32::from_rgb(0xab, 0xb5, 0xb4),
    accent: Color32::from_rgb(0x2d, 0x7a, 0x86),
    accent_hover: Color32::from_rgb(0x38, 0x90, 0x9e),
    on_accent: LIGHT.on_accent,
    warning: Color32::from_rgb(0xe8, 0xad, 0x45),
    danger: Color32::from_rgb(0xf0, 0x7f, 0x70),
};

/// The menus: dark grey panels, as a desktop tool. Mockups: the `.studio` theme of style.css.
pub const STUDIO: Palette = Palette {
    window: Color32::from_rgb(0x2b, 0x2b, 0x2b),
    caption: Color32::from_rgb(0x38, 0x38, 0x38),
    field: Color32::from_rgb(0x1f, 0x1f, 0x1f),
    hover: Color32::from_rgb(0x3a, 0x3a, 0x3a),
    border: Color32::from_rgb(0x4a, 0x4a, 0x4a),
    text: Color32::from_rgb(0xdd, 0xdd, 0xdd),
    muted: Color32::from_rgb(0x99, 0x99, 0x99),
    accent: Color32::from_rgb(0x5a, 0x9b, 0xd5),
    accent_hover: Color32::from_rgb(0x74, 0xad, 0xd9),
    on_accent: Color32::from_rgb(0x0b, 0x14, 0x1c),
    warning: Color32::from_rgb(0xe0, 0xa4, 0x4a),
    danger: Color32::from_rgb(0xf0, 0x7f, 0x70),
};

/// Behind the windows that open without a 3D view.
pub const DESKTOP: Color32 = Color32::from_rgb(0x1d, 0x1d, 0x1d);

pub const TEXT_SIZE: f32 = 14.0;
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
    context.style_mut_of(Theme::Light, |style| {
        style.visuals = egui::Visuals::dark();
        apply_palette(style, &STUDIO);
    });
    context.style_mut_of(Theme::Dark, |style| apply_palette(style, &DARK));
}

fn apply_palette(style: &mut Style, palette: &Palette) {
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
        fg_stroke: Stroke::new(1.0, palette.text),
        expansion: 0.0,
    };
    let visuals = &mut style.visuals;
    visuals.widgets.noninteractive = widget(palette.window, palette.border);
    visuals.widgets.inactive = widget(palette.field, palette.border);
    visuals.widgets.hovered = widget(palette.hover, palette.border);
    visuals.widgets.active = widget(palette.hover, palette.accent);
    visuals.widgets.open = widget(palette.hover, palette.border);
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, palette.on_accent);
    visuals.extreme_bg_color = palette.field;
    visuals.window_fill = palette.window;
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.menu_corner_radius = CornerRadius::same(2);
    visuals.popup_shadow = Shadow::NONE;
    visuals.slider_trailing_fill = true;
    visuals.handle_shape = HandleShape::Circle;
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
