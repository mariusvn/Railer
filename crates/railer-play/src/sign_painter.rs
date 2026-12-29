//! Paints the signs of the stations, with the font embedded in egui: Ubuntu Light, whose licence
//! allows it. The fonts of Windows, which the interface prefers, would change the signs from one
//! computer to the next.

use egui::epaint::text::{FontDefinitions, Fonts, TextOptions};
use egui::{Color32, FontId, vec2};
use gltf::image::{Data as ImageData, Format as ImageFormat};

/// In sRGB.
pub struct SignColors {
    pub background: [u8; 3],
    pub text: [u8; 3],
}

/// The same as the `sign_face` material of the sign frame.
pub const STATION_COLORS: SignColors = SignColors {
    background: [0x1d, 0x2a, 0x44],
    text: [0xf2, 0xf3, 0xf1],
};
/// Of the font, as a share of the height of the sign. Capitals take about 0.7 of it.
const FONT_SIZE: f32 = 0.66;
/// Share of the width that the text can take.
const WIDEST_TEXT: f32 = 0.88;
/// Pixels added around the strokes, as a share of the height of the sign: the font is too light for a
/// sign read from a train.
const ADDED_WEIGHT: f32 = 0.011;

pub struct SignPainter {
    fonts: Fonts,
}

impl SignPainter {
    pub fn new() -> Self {
        Self {
            fonts: Fonts::new(TextOptions::default(), FontDefinitions::default()),
        }
    }

    /// One line in the middle of an image of this width and height, in pixels.
    pub fn paint(
        &mut self,
        text: &str,
        [width, height]: [usize; 2],
        colors: &SignColors,
    ) -> ImageData {
        let image_size = vec2(width as f32, height as f32);
        let mut font_size = image_size.y * FONT_SIZE;
        let mut lay_out = |font_size: f32| {
            self.fonts.with_pixels_per_point(1.0).layout_no_wrap(
                text.to_owned(),
                FontId::proportional(font_size),
                Color32::WHITE,
            )
        };
        let mut galley = lay_out(font_size);
        let too_wide = galley.mesh_bounds.width() / (image_size.x * WIDEST_TEXT);
        if too_wide > 1.0 {
            font_size /= too_wide;
            galley = lay_out(font_size);
        }

        let weight = (image_size.y * ADDED_WEIGHT).round() as i32;
        let brush: Vec<(i32, i32)> = (-weight..=weight)
            .flat_map(|y| (-weight..=weight).map(move |x| (x, y)))
            .filter(|(x, y)| x * x + y * y <= weight * weight)
            .collect();
        let glyphs = self.fonts.texture_atlas().image();
        let mut coverage = vec![0_u8; width * height];
        let corner = image_size / 2.0 - galley.mesh_bounds.center().to_vec2();
        for row in &galley.rows {
            for glyph in &row.row.glyphs {
                let place = glyph.uv_rect;
                let start = row.pos + glyph.pos.to_vec2() + place.offset + corner;
                let (left, top) = (start.x.round() as i32, start.y.round() as i32);
                for y in place.min[1]..place.max[1] {
                    for x in place.min[0]..place.max[0] {
                        let opacity = glyphs[(usize::from(x), usize::from(y))].a();
                        if opacity == 0 {
                            continue;
                        }
                        for (brush_x, brush_y) in &brush {
                            let column = left + i32::from(x - place.min[0]) + brush_x;
                            let line = top + i32::from(y - place.min[1]) + brush_y;
                            if (0..width as i32).contains(&column)
                                && (0..height as i32).contains(&line)
                            {
                                let pixel = &mut coverage[line as usize * width + column as usize];
                                *pixel = (*pixel).max(opacity);
                            }
                        }
                    }
                }
            }
        }

        let pixels = coverage.into_iter().flat_map(|opacity| {
            let share = f32::from(opacity) / 255.0;
            let mix = |index: usize| {
                let (from, to) = (
                    f32::from(colors.background[index]),
                    f32::from(colors.text[index]),
                );
                (from + (to - from) * share).round() as u8
            };
            [mix(0), mix(1), mix(2), 255]
        });
        ImageData {
            pixels: pixels.collect(),
            format: ImageFormat::R8G8B8A8,
            width: width as u32,
            height: height as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_whole_with_their_accents() {
        let mut painter = SignPainter::new();
        let size = [1152, 272];
        let mut bright_rows = |text: &str| -> Vec<usize> {
            let image = painter.paint(text, size, &STATION_COLORS);
            assert_eq!(image.pixels.len(), size[0] * size[1] * 4);
            let rows = image.pixels.chunks(size[0] * 4);
            rows.map(|row| row.iter().step_by(4).filter(|red| **red > 200).count())
                .collect()
        };
        let accented = bright_rows("Sète");
        let plain = bright_rows("Sete");
        assert!(accented.iter().sum::<usize>() > plain.iter().sum::<usize>());
        // A name that is too long is made smaller, and never touches the border.
        for text in ["Sète", "Vic-Mireval", "Saint-Raphaël-Valescure"] {
            let rows = bright_rows(text);
            assert!(rows.iter().sum::<usize>() > 1000, "{text}");
            assert_eq!(rows[0] + rows[size[1] - 1], 0, "{text}");
        }
    }
}
