//! What is drawn on the terrain, ready to be copied to the graphics card. Each texture holds all its
//! levels one after the other, down to one texel.

use glam::DVec2;
use texpresso::{Algorithm, Format, Params};

use super::displayed::DisplayedTile;
use super::ground_track::Piece;
use super::land::LAND_SIDE;
use super::{SAMPLE_SPACING, finest_level, for_each_row};

/// Metres. The water looks the same beyond.
const DARKEST_DEPTH: f32 = 4.0;
/// Metres of depth over which dry ground turns into water, half of them above the water line. On a
/// beach, about one metre on each side.
const SHORE_DEPTH: f32 = 0.3;
/// Metres from the middle of a track to which the ground knows how far it is. Must match terrain.wgsl.
const TRACK_REACH: f64 = 16.0;
/// Texels along one side of `town_shares`. The first and the last ones are on the edges of the tile.
/// Must match terrain.wgsl.
pub const TOWN_SIDE: usize = 64;

pub struct TileTextures {
    /// Texels along one side of `slopes` and `surroundings`.
    pub side: usize,
    /// Rise per metre towards the east and the south, as 16-bit floats.
    pub slopes: Vec<[u16; 2]>,
    /// First the water: 0 when it is dry, 0.25 on the water line, then from 0.5 where the shore ends to 1
    /// where it is the darkest.
    /// Then the nearness of a track on the ground, from 0 at `TRACK_REACH` to 1 under its middle.
    /// Empty with neither.
    pub surroundings: Vec<[u8; 2]>,
    pub image: Option<AerialImage>,
    /// From 0 in the country to 1 between houses. Empty until `set_town_shares`.
    pub town_shares: Vec<u8>,
    /// Plants, scrub, open and hard ground, `LAND_SIDE` rows from north to south. Empty until
    /// `set_ground_shares`.
    pub ground_shares: Vec<[u8; 4]>,
    /// Material and direction of the rows, `LAND_SIDE` rows from north to south, one level only.
    /// How worn it is comes last but one: see `TileGrass::ground_materials`. Empty until
    /// `set_ground_materials`.
    pub ground_materials: Vec<[u8; 4]>,
}

pub struct AerialImage {
    /// Of its largest level, a power of 2.
    pub side: usize,
    /// Red, green, blue in sRGB, and alpha.
    pub texels: Vec<[u8; 4]>,
    /// All the levels in BC1, for the graphics card. Empty until `encode`.
    pub blocks: Vec<u8>,
}

impl AerialImage {
    /// `side` is a power of 2, and `texels` holds one level.
    pub fn new(side: usize, texels: Vec<[u8; 4]>) -> Self {
        Self {
            side,
            texels: with_smaller_levels(texels, side, average_colors),
            blocks: Vec::new(),
        }
    }

    /// Fills `blocks`. Not on the thread of the frames.
    pub fn encode(&mut self) {
        // The fastest fit: photos of 2048 texels are encoded while driving.
        let params = Params {
            algorithm: Algorithm::RangeFit,
            ..Params::default()
        };
        let mut remaining = self.texels.as_slice();
        let mut side = self.side;
        self.blocks.clear();
        while !remaining.is_empty() {
            let (level, smaller) = remaining.split_at(side * side);
            let first = self.blocks.len();
            self.blocks
                .resize(first + Format::Bc1.compressed_size(side, side), 0);
            Format::Bc1.compress(
                level.as_flattened(),
                side,
                side,
                params,
                &mut self.blocks[first..],
            );
            remaining = smaller;
            side /= 2;
        }
    }
}

impl TileTextures {
    /// `near_runs` comes from `GroundTrack::runs_near`.
    pub fn new(tile: &DisplayedTile, near_runs: &[Vec<Piece>], image: Option<AerialImage>) -> Self {
        let side = tile.intervals;
        let row_length = side + 1;
        let spacing = SAMPLE_SPACING * (1_usize << finest_level(side)) as f64;
        let to_slope = 0.5 / spacing as f32;
        let mut slopes = vec![[0.0_f32; 2]; side * side];
        for_each_row(&mut slopes, side, |rows| {
            for (row, slopes) in rows {
                let north = &tile.heights[row * row_length..][..row_length];
                let south = &tile.heights[(row + 1) * row_length..][..row_length];
                for (column, slope) in slopes.iter_mut().enumerate() {
                    let falling = south[column + 1] - north[column];
                    let rising = north[column + 1] - south[column];
                    *slope = [(falling + rising) * to_slope, (falling - rising) * to_slope];
                }
            }
        });
        let slopes = with_smaller_levels(slopes, side, |texels| {
            [0, 1].map(|axis| texels.iter().map(|texel| texel[axis]).sum::<f32>() * 0.25)
        });

        let mut surroundings = Vec::new();
        if !tile.water_depths.is_empty() || !near_runs.is_empty() {
            surroundings = vec![[0; 2]; side * side];
        }
        if !tile.water_depths.is_empty() {
            let corner = |row: usize, column: usize| {
                let depth = tile.water_depths[row * row_length + column];
                let shore = 0.25 + 0.5 * depth / SHORE_DEPTH;
                shore.clamp(0.0, 0.5) + 0.5 * (depth / DARKEST_DEPTH).clamp(0.0, 1.0)
            };
            for row in 0..side {
                for column in 0..side {
                    let sum = corner(row, column)
                        + corner(row, column + 1)
                        + corner(row + 1, column)
                        + corner(row + 1, column + 1);
                    surroundings[row * side + column][0] = (sum * 0.25 * 255.0).round() as u8;
                }
            }
        }
        add_track_nearness(tile, near_runs, spacing, &mut surroundings);
        if !surroundings.is_empty() {
            surroundings = with_smaller_levels(surroundings, side, |texels| {
                [0, 1].map(|channel| {
                    let sum: u32 = texels.iter().map(|texel| u32::from(texel[channel])).sum();
                    (sum / 4) as u8
                })
            });
        }
        Self {
            side,
            slopes: slopes
                .into_iter()
                .map(|slope| slope.map(half_float))
                .collect(),
            surroundings,
            image,
            town_shares: Vec::new(),
            ground_shares: Vec::new(),
            ground_materials: Vec::new(),
        }
    }

    /// `TOWN_SIDE` rows from north to south. It needs the buildings, which the terrain does not know.
    pub fn set_town_shares(&mut self, shares: &[f32]) {
        if shares.iter().any(|share| *share > 0.0) {
            let texels = shares.iter().map(|share| (share * 255.0).round() as u8);
            self.town_shares =
                with_smaller_levels(texels.collect(), TOWN_SIDE, |texels: [u8; 4]| {
                    (texels.iter().copied().map(u32::from).sum::<u32>() / 4) as u8
                });
        }
    }

    /// From `TileGrass::ground_materials`.
    pub fn set_ground_materials(&mut self, materials: &[[u8; 4]]) {
        self.ground_materials = materials.to_vec();
    }

    /// From `TileGrass::ground_shares`: what the ground is depends on the areas and the buildings too.
    pub fn set_ground_shares(&mut self, shares: &[[u8; 4]]) {
        self.ground_shares = with_smaller_levels(shares.to_vec(), LAND_SIDE, |texels| {
            [0, 1, 2, 3].map(|channel| {
                let sum: u32 = texels.iter().map(|texel| u32::from(texel[channel])).sum();
                (sum / 4) as u8
            })
        });
    }
}

fn add_track_nearness(
    tile: &DisplayedTile,
    near_runs: &[Vec<Piece>],
    spacing: f64,
    surroundings: &mut [[u8; 2]],
) {
    let side = tile.intervals;
    let corner = tile.coordinates.corner();
    let index = |samples: f64| (samples.max(0.0) as usize).min(side);
    for piece in near_runs.iter().flatten() {
        let (low, high) = piece.bounds(TRACK_REACH);
        let low = (low - corner) / spacing;
        let high = (high - corner) / spacing;
        for row in index(low.y)..index(high.y + 1.0) {
            for column in index(low.x)..index(high.x + 1.0) {
                let place = corner + (DVec2::new(column as f64, row as f64) + 0.5) * spacing;
                if let Some(contact) = piece.contact(place) {
                    let nearness = (1.0 - contact.distance / TRACK_REACH).max(0.0);
                    let known = &mut surroundings[row * side + column][1];
                    *known = (*known).max((nearness * 255.0).round() as u8);
                }
            }
        }
    }
}

/// Number of levels of a texture, down to one texel.
pub fn texture_level_count(side: usize) -> u32 {
    side.ilog2() + 1
}

pub(super) fn with_smaller_levels<T: Copy>(
    mut texels: Vec<T>,
    mut side: usize,
    average: impl Fn([T; 4]) -> T,
) -> Vec<T> {
    let mut first = 0;
    texels.reserve(texels.len().div_ceil(2));
    while side > 1 {
        let next_first = texels.len();
        for row in 0..side / 2 {
            for column in 0..side / 2 {
                let corner = first + 2 * row * side + 2 * column;
                texels.push(average([
                    texels[corner],
                    texels[corner + 1],
                    texels[corner + side],
                    texels[corner + side + 1],
                ]));
            }
        }
        first = next_first;
        side /= 2;
    }
    texels
}

/// Transparent texels have no colour to give. Squares are close enough to linear light.
fn average_colors(texels: [[u8; 4]; 4]) -> [u8; 4] {
    let alpha_sum: f32 = texels.iter().map(|texel| f32::from(texel[3])).sum();
    if alpha_sum == 0.0 {
        return [0; 4];
    }
    let channel = |channel: usize| {
        let sum: f32 = texels
            .iter()
            .map(|texel| f32::from(texel[channel]).powi(2) * f32::from(texel[3]))
            .sum();
        (sum / alpha_sum).sqrt().round() as u8
    };
    [
        channel(0),
        channel(1),
        channel(2),
        (alpha_sum / 4.0).round() as u8,
    ]
}

/// For values below 65504. Those too small for a normal 16-bit float become zero.
fn half_float(value: f32) -> u16 {
    const SMALLEST_NORMAL: u32 = 0x3880_0000;
    const EXPONENT_DIFFERENCE: u32 = 0x3800_0000;
    const HALF_OF_LAST_BIT: u32 = 0x1000;
    let bits = value.to_bits();
    let sign = (bits >> 16) as u16 & 0x8000;
    let magnitude = bits & 0x7fff_ffff;
    if magnitude < SMALLEST_NORMAL {
        return sign;
    }
    sign | ((magnitude - EXPONENT_DIFFERENCE + HALF_OF_LAST_BIT) >> 13) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_are_encoded_in_bc1_down_to_one_texel() {
        for color in [[90, 80, 60, 255], [0, 0, 0, 0]] {
            let mut image = AerialImage::new(16, vec![color; 16 * 16]);
            image.encode();
            // Levels of 16, 8, 4, 2 and 1 texels.
            assert_eq!(image.blocks.len(), 128 + 32 + 8 + 8 + 8);
            let mut decoded = [0; 16 * 16 * 4];
            Format::Bc1.decompress(&image.blocks[..128], 16, 16, &mut decoded);
            for texel in decoded.as_chunks::<4>().0 {
                assert_eq!(texel[3], color[3]);
                for (value, expected) in texel.iter().zip(color) {
                    assert!(value.abs_diff(expected) <= 4, "{texel:?}");
                }
            }
        }
    }

    #[test]
    fn half_floats_match_known_values() {
        for (value, expected) in [
            (0.0, 0x0000),
            (1.0, 0x3c00),
            (-2.0, 0xc000),
            (0.333_251_95, 0x3555),
            (65504.0, 0x7bff),
        ] {
            assert_eq!(half_float(value), expected, "{value}");
        }
    }
}
