//! What the ground of a tile is, from its land cover map where there is one and from the aerial photo
//! elsewhere, and where grass grows on it, how tall and how dry. The terrain shader chooses its
//! materials from the same shares, so that grass stands where the ground is drawn as grass.

use std::f32::consts::PI;
use std::sync::{Arc, OnceLock};

use glam::{DVec2, Vec2, Vec3};
use railer_sim::format::terrain_layers::ClearedKind;

use super::noise::smooth_noise;
use super::obstacles::{Obstacles, distance_to_line, edges};
use super::placement::{PlantedArea, water_depth};
use crate::terrain::{
    AerialImage, DisplayedTile, LAND_FADE, LAND_SIDE, LandKind, TILE_SIZE, TerrainLayers,
    TileCoordinates, TileLand, TilePaving, levels, surface_height,
};

/// Along one side of a tile: about 2 m each, which is enough to see a road. Those of the land cover.
const COVER_CELLS: usize = LAND_SIDE;
const CELL_SIZE: f64 = TILE_SIZE / COVER_CELLS as f64;
/// Along one side of a tile, for the colour of the ground: about 8 m each.
const TINT_CELLS: usize = 128;
/// Between two places where the buildings around are counted, along one side of a tile.
const TOWN_STEPS: usize = 64;
/// Metres around a place where buildings make a town of it.
pub const TOWN_REACH: f64 = 60.0;
/// Square metres. Beyond, a building does not count more: a warehouse alone is not a town.
const LARGEST_BUILDING: f64 = 400.0;

// These must match shaders/terrain.wgsl.
const IMAGE_GAIN: Vec3 = Vec3::new(0.68, 0.60, 0.52);
const SUN_OF_IMAGE: Vec3 = Vec3::new(0.10, 0.87, 0.48);
const TRACK_REACH: f64 = 16.0;

/// Average of the dry grass in ground_materials.rs, in linear light.
const DRY_GRASS_COLOR: Vec3 = Vec3::new(0.165, 0.147, 0.084);
/// Share of plants where nothing is known.
const USUAL_PLANTS: f32 = 0.62;

// Numbers of the materials in the shader of the terrain. 0 leaves the choice to the shader.
const NO_MATERIAL: u8 = 0;
const GARRIGUE_SOIL: u8 = 4;
const GRAVEL_PATH: u8 = 9;
const PLOUGHED_SOIL: u8 = 15;
const CROP_ROWS: u8 = 16;
const MEADOW_GROUND: u8 = 17;
const WITHERED_GRASS: u8 = 18;
const GREEN_GRASS: u8 = 19;
const LEAF_LITTER: u8 = 20;
const PINE_LITTER: u8 = 21;
const STONY_SOIL: u8 = 22;

/// Share of green above which grass or a crop is green.
const GREEN_LIMIT: f32 = 0.45;
/// Brightness of the photo under which a field that is not green is ploughed: turned earth is measured
/// from 0.37 to 0.43, and straw from 0.49 to 0.58.
const PLOUGHED_BRIGHTNESS: f32 = 0.45;
/// Share of hard ground seen on the photo above which a place has no material without a map.
const PAVED_LIMIT: f32 = 0.5;

pub(super) const STUBBLE: u8 = 1;
pub(super) const GREEN_CROP: u8 = 2;

/// Along one side of a tile, for the direction of the rows: about 8 m each.
const DIRECTION_SQUARES: usize = 128;
/// Directions of the rows, over half a turn.
pub(super) const ROW_DIRECTIONS: usize = 16;
/// Largest step of brightness between two texels, out of 765, so that roofs and trees do not
/// dominate the rows.
const LARGEST_GRADIENT: i32 = 92;

impl LandKind {
    /// Shares of plants, scrub, open ground and hard ground.
    fn ground_shares(self) -> [f32; 4] {
        match self {
            Self::Unknown => [0.0; 4],
            Self::Crop => [0.12, 0.0, 1.0, 0.0],
            Self::PloughedField => [0.03, 0.0, 1.0, 0.0],
            Self::Grass => [1.0, 0.0, 1.0, 0.0],
            Self::Vineyard => [0.12, 0.0, 1.0, 0.0],
            Self::Scrub => [0.75, 0.6, 1.0, 0.0],
            Self::Broadleaved => [0.8, 0.15, 1.0, 0.0],
            Self::Conifer => [0.6, 0.5, 1.0, 0.0],
            Self::BareGround => [0.12, 0.2, 0.6, 0.0],
            Self::Sealed => [0.02, 0.0, 0.0, 1.0],
            Self::Water => [0.5, 0.0, 1.0, 0.0],
        }
    }

    fn is_field(self) -> bool {
        matches!(self, Self::Crop | Self::PloughedField | Self::Vineyard)
    }
}

/// What the land cover map says of a cell.
#[derive(Clone, Copy, Default)]
struct MappedGround {
    shares: [f32; 4],
    /// From 0 where the photo must be used to 1.
    confidence: f32,
}

/// What a painted material does to the grass, in the 2 upper bits of a byte. The 6 others are the
/// strength of the paint.
const UNCHANGED: u8 = 0;
const BARE: u8 = 1;
const SOIL: u8 = 2;
const DRY_MEADOW: u8 = 3;
const PAINT_STEPS: u8 = 63;

/// The aerial photo of a tile, small enough to be kept.
pub struct GroundPhoto {
    side: usize,
    /// sRGB, transparent where there is no photo.
    colors: Vec<[u8; 4]>,
    /// Structure tensor of each square of the largest level: the sums of gx² - gy², 2 gx gy and
    /// gx² + gy². Empty when the photo is too small.
    row_gradients: Vec<[f32; 3]>,
}

/// From 0 to 255.
#[derive(Clone, Copy, Default)]
struct CoverCell {
    density: u8,
    dryness: u8,
    height: u8,
}

/// From 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Cover {
    pub density: f32,
    pub dryness: f32,
    pub height: f32,
}

struct CoverMap {
    cells: Vec<CoverCell>,
    /// Linear colour of the ground.
    tints: Vec<Vec3>,
    ground_shares: Vec<[u8; 4]>,
    /// Material, direction of the rows, how worn it is, then nothing.
    ground_materials: Vec<[u8; 4]>,
    /// 0, `STUBBLE` or `GREEN_CROP`.
    crops: Vec<u8>,
    /// One byte per texel of the paint of the tile, about 1 m: the cells of the cover are too coarse
    /// for the edge of a path. Empty without paint.
    paint: Vec<u8>,
}

/// What is needed to grow grass on a tile, from any thread.
pub struct TileGrass {
    coordinates: TileCoordinates,
    base: f64,
    intervals: usize,
    /// At the finest level, above the base.
    heights: Vec<f32>,
    /// For each cell of the cover.
    is_wet: Vec<bool>,
    pub photo: Option<Arc<GroundPhoto>>,
    pub(super) paving: Option<Arc<TilePaving>>,
    pub(super) obstacles: Obstacles,
    land: Option<Arc<TileLand>>,
    /// Those that touch the tile.
    areas: Vec<Arc<PlantedArea>>,
    layers: Arc<TerrainLayers>,
    map: OnceLock<CoverMap>,
}

/// What the photo tells about a place.
struct SeenGround {
    green: f32,
    straw: f32,
    paved: f32,
    /// Bright, and without plants.
    stony: f32,
}

impl GroundPhoto {
    pub fn new(image: &AerialImage) -> Self {
        let mut side = image.side;
        let mut first = 0;
        while side > COVER_CELLS {
            first += side * side;
            side /= 2;
        }
        Self {
            side,
            colors: image.texels[first..first + side * side].to_vec(),
            row_gradients: row_gradients(&image.texels[..image.side.pow(2)], image.side),
        }
    }

    /// Linear colour, and opacity.
    fn at_cell(&self, row: usize, column: usize) -> (Vec3, f32) {
        let texel = |cell: usize| cell * self.side / COVER_CELLS;
        let [red, green, blue, alpha] = self.colors[texel(row) * self.side + texel(column)];
        let linear = [red, green, blue].map(|channel| {
            let encoded = f32::from(channel) / 255.0;
            if encoded <= 0.040_45 {
                encoded / 12.92
            } else {
                ((encoded + 0.055) / 1.055).powf(2.4)
            }
        });
        (Vec3::from(linear), f32::from(alpha) / 255.0)
    }
}

impl SeenGround {
    fn new(color: Vec3) -> Self {
        let brightest = color.max_element();
        let saturation = (brightest - color.min_element()) / brightest.max(0.001);
        let greenness = color.y / color.x.max(color.z).max(0.001);
        let green = smooth_step(0.98, 1.2, greenness);
        // Asphalt reflects the blue of the sky, straw never does.
        let bluish = smooth_step(1.0, 1.15, color.z / color.x.max(0.001));
        Self {
            green,
            straw: smooth_step(0.76, 0.86, greenness)
                * smooth_step(0.2, 0.34, saturation)
                * smooth_step(0.07, 0.12, brightest)
                * (1.0 - bluish),
            paved: (1.0 - smooth_step(0.12, 0.24, saturation * (1.0 - 0.5 * bluish)))
                * smooth_step(0.05, 0.09, brightest)
                * (1.0 - smooth_step(1.05, 1.15, greenness)),
            stony: smooth_step(0.17, 0.28, brightest) * (1.0 - green),
        }
    }

    fn plants(&self) -> f32 {
        self.green.max(self.straw * 0.85)
    }
}

impl TileGrass {
    /// `obstacles` are those around the tile, up to `TOWN_REACH`, and `areas` those that touch it: the
    /// whole route has thousands, and each cell of the cover looks for its own. The cover itself is computed the
    /// first time it is needed.
    pub(super) fn new(
        tile: &DisplayedTile,
        photo: Option<Arc<GroundPhoto>>,
        obstacles: Obstacles,
        areas: Vec<Arc<PlantedArea>>,
        layers: Arc<TerrainLayers>,
    ) -> Self {
        let finest = levels(tile.intervals)
            .next()
            .expect("every tile has the coarsest level");
        let sample_count = (finest.intervals + 1).pow(2);
        let corner = tile.coordinates.corner();
        let is_wet = if tile.water_depths.is_empty() {
            Vec::new()
        } else {
            (0..COVER_CELLS * COVER_CELLS)
                .map(|cell| water_depth(tile, corner + cell_middle(cell)) > 0.0)
                .collect()
        };
        Self {
            coordinates: tile.coordinates,
            base: tile.base,
            intervals: finest.intervals,
            heights: tile.heights[finest.first_sample..][..sample_count].to_vec(),
            is_wet,
            photo,
            paving: tile.paving.clone(),
            obstacles,
            land: tile.land.clone(),
            areas,
            layers,
            map: OnceLock::new(),
        }
    }

    /// Takes some tens of milliseconds. Not for the thread of the frames.
    pub fn prepare(&self) {
        self.map();
    }

    /// Of the ground. `position` is from the corner of the tile, and can be a little out of it.
    pub fn height_at(&self, position: DVec2) -> f64 {
        let samples = position.clamp(DVec2::ZERO, DVec2::splat(TILE_SIZE))
            * (self.intervals as f64 / TILE_SIZE);
        self.base + surface_height(&self.heights, self.intervals, samples.x, samples.y)
    }

    /// Rise per metre towards the east and the south.
    pub fn slope_at(&self, position: DVec2) -> Vec2 {
        let rise = |step: DVec2| self.height_at(position + step) - self.height_at(position - step);
        (DVec2::new(rise(DVec2::X), rise(DVec2::Y)) / 2.0).as_vec2()
    }

    /// `position` is from the corner of the tile.
    pub fn cover_at(&self, position: DVec2) -> Cover {
        let map = self.map();
        let channel = |value: fn(&CoverCell) -> u8| {
            interpolated(COVER_CELLS, position, |cell| {
                f32::from(value(&map.cells[cell])) / 255.0
            })
        };
        Cover {
            density: channel(|cell| cell.density),
            dryness: channel(|cell| cell.dryness),
            height: channel(|cell| cell.height),
        }
    }

    /// The cover once the paint is applied, and the share of the plants that bare paint leaves, which
    /// is already in its density. `position` is from the corner of the tile, and `reach` the metres
    /// around it where blades grow too: bare paint there counts.
    pub fn painted_cover_at(&self, position: DVec2, reach: f64) -> (Cover, f32) {
        let mut cover = self.cover_at(position);
        if self.map().paint.is_empty() {
            return (cover, 1.0);
        }
        let (kind, strength) = self.paint_at(position);
        // Water stays without grass.
        if kind == DRY_MEADOW && cover.height > 0.0 {
            cover.density += (0.8 - cover.density) * strength;
            cover.dryness += (0.8 - cover.dryness) * strength;
        }
        let kept = around(reach)
            .map(|offset| match self.paint_at(position + offset) {
                (BARE, strength) => 1.0 - strength,
                (SOIL, strength) => 1.0 - 0.85 * strength,
                _ => 1.0,
            })
            .fold(1.0, f32::min);
        cover.density *= kept;
        (cover, kept)
    }

    /// Kind of the paint and its strength.
    fn paint_at(&self, position: DVec2) -> (u8, f32) {
        let paint = &self.map().paint;
        if paint.is_empty() {
            return (UNCHANGED, 0.0);
        }
        let side = paint.len().isqrt();
        let texel = (position / TILE_SIZE * side as f64).max(DVec2::ZERO);
        let (column, row) = (texel.x as usize, texel.y as usize);
        let byte = paint[row.min(side - 1) * side + column.min(side - 1)];
        (
            byte >> 6,
            f32::from(byte & PAINT_STEPS) / f32::from(PAINT_STEPS),
        )
    }

    /// The crop of the cell of a place, `STUBBLE` or `GREEN_CROP`, and the direction of its rows.
    pub(super) fn crop_at(&self, position: DVec2) -> Option<(u8, u8, f32)> {
        let map = self.map();
        let cell = (position / CELL_SIZE).max(DVec2::ZERO);
        let cell = (cell.y as usize).min(COVER_CELLS - 1) * COVER_CELLS
            + (cell.x as usize).min(COVER_CELLS - 1);
        let crop = map.crops[cell];
        (crop != 0 && self.paint_at(position).0 != DRY_MEADOW).then(|| {
            let [_, direction, worn, _] = map.ground_materials[cell];
            (crop, direction, f32::from(worn) / 255.0)
        })
    }

    /// Whether the terrain layers remove the grass there. Same parameters as `painted_cover_at`.
    pub fn is_cleared(&self, position: DVec2, reach: f64) -> bool {
        let corner = self.coordinates.corner();
        self.layers.has_clearing(ClearedKind::Grass)
            && around(reach).any(|offset| {
                self.layers
                    .clears(ClearedKind::Grass, corner + position + offset)
            })
    }

    /// Linear colour of the ground, seen from far away.
    pub fn tint_at(&self, position: DVec2) -> Vec3 {
        let tints = &self.map().tints;
        interpolated(TINT_CELLS, position, |cell| tints[cell])
    }

    /// Plants, scrub, open and hard ground of each cell, from 0 to 255. `COVER_CELLS` rows from north
    /// to south.
    pub fn ground_shares(&self) -> &[[u8; 4]] {
        &self.map().ground_shares
    }

    /// Material of each cell and direction of its rows, from 0 to 15: they run at this many times
    /// PI / 16 from the east towards the south. `COVER_CELLS` rows from north to south.
    pub fn ground_materials(&self) -> &[[u8; 4]] {
        &self.map().ground_materials
    }

    fn map(&self) -> &CoverMap {
        self.map.get_or_init(|| self.compute_map())
    }

    fn compute_map(&self) -> CoverMap {
        const CELL_COUNT: usize = COVER_CELLS * COVER_CELLS;
        /// Cells, on each side.
        const HOLLOW_REACH: usize = 6;
        const WATER_REACH: usize = 8;
        const COLOR_REACH: usize = 2;
        const NEIGHBOUR_REACH: usize = 10;
        const PATCH_REACH: usize = 6;
        const SCRUB_REACH: usize = 4;
        const SHADOW_REACH: usize = 8;

        let heights: Vec<f32> = (0..CELL_COUNT)
            .map(|cell| (self.height_at(cell_middle(cell)) - self.base) as f32)
            .collect();
        let slope_at = |cell: usize| {
            let (row, column) = (cell / COVER_CELLS, cell % COVER_CELLS);
            let last = COVER_CELLS - 1;
            let rise = |after: usize, before: usize, cells: usize| {
                (heights[after] - heights[before]) / (cells as f32 * CELL_SIZE as f32)
            };
            let (west, east) = (column.saturating_sub(1), (column + 1).min(last));
            let (north, south) = (row.saturating_sub(1), (row + 1).min(last));
            Vec2::new(
                rise(
                    row * COVER_CELLS + east,
                    row * COVER_CELLS + west,
                    east - west,
                ),
                rise(
                    south * COVER_CELLS + column,
                    north * COVER_CELLS + column,
                    south - north,
                ),
            )
        };

        // What the photo shows, without the light of that day.
        let track_distances = self.track_distances();
        let mut sharp_colors = vec![Vec3::ZERO; CELL_COUNT];
        let mut trusts = vec![0.0_f32; CELL_COUNT];
        let mut brightness = vec![0.0_f32; CELL_COUNT];
        if let Some(photo) = &self.photo {
            let seen = sharp_colors
                .iter_mut()
                .zip(&mut trusts)
                .zip(&mut brightness);
            for (cell, ((sharp_color, trust), brightness)) in seen.enumerate() {
                let (color, opacity) = photo.at_cell(cell / COVER_CELLS, cell % COVER_CELLS);
                *brightness = (color.element_sum() / 3.0).sqrt();
                let slope = slope_at(cell);
                let normal = Vec3::new(-slope.x, 1.0, -slope.y).normalize();
                let light = 0.25 + 0.75 * normal.dot(SUN_OF_IMAGE).max(0.0) / SUN_OF_IMAGE.y;
                *sharp_color = color * IMAGE_GAIN / light.clamp(0.5, 1.6);
                // Near the track, the photo shows the real one, which is not exactly where ours is.
                let track_share = track_distances[cell] / TRACK_REACH as f32;
                *trust = opacity * smooth_step(0.35, 0.7, track_share);
            }
        }
        let [red, green, blue] = [0, 1, 2].map(|channel| {
            let values: Vec<f32> = sharp_colors.iter().map(|color| color[channel]).collect();
            blurred(&values, COLOR_REACH)
        });
        let color_at = |cell: usize| Vec3::new(red[cell], green[cell], blue[cell]);
        // Where the photo cannot be used, what is seen around counts.
        let seen_plants: Vec<f32> = (0..CELL_COUNT)
            .map(|cell| SeenGround::new(color_at(cell)).plants() * trusts[cell])
            .collect();
        let seen_green: Vec<f32> = (0..CELL_COUNT)
            .map(|cell| SeenGround::new(color_at(cell)).green * trusts[cell])
            .collect();
        let patch_green = blurred(&seen_green, PATCH_REACH);
        let plants_around = blurred(&seen_plants, NEIGHBOUR_REACH);
        let trust_around = blurred(&trusts, NEIGHBOUR_REACH);
        let patch_plants = blurred(&seen_plants, PATCH_REACH);
        let patch_trust = blurred(&trusts, PATCH_REACH);
        let trusted_blur = |value: fn(f32) -> f32| {
            let values: Vec<f32> = brightness
                .iter()
                .zip(&trusts)
                .map(|(&brightness, trust)| value(brightness) * trust)
                .collect();
            blurred(&values, PATCH_REACH)
        };
        let patch_brightness = trusted_blur(|brightness| brightness);
        let patch_squares = trusted_blur(|brightness| brightness * brightness);

        let corner = self.coordinates.corner();
        let left_by_plants: Vec<f32> = (0..CELL_COUNT)
            .map(|cell| {
                let position = corner + cell_middle(cell);
                let area = self.areas.iter().find(|area| area.contains(position));
                area.map_or(1.0, |area| area.grass_share) as f32
            })
            .collect();
        // Garrigue and pine woods leave this much grass.
        let wild: Vec<f32> = left_by_plants
            .iter()
            .map(|&share| {
                if share > 0.3 && share < 0.65 {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        let scrub_around = blurred(&wild, SCRUB_REACH);

        let mapped = self.mapped_ground();
        let grounds: Vec<[f32; 4]> = (0..CELL_COUNT)
            .map(|cell| {
                let guess = if trust_around[cell] > 0.02 {
                    plants_around[cell] / trust_around[cell]
                } else {
                    USUAL_PLANTS
                };
                // Bare ground is rare in the country, even where the photo shows none of the grass.
                let unseen = guess.max(0.45);
                // Decided over wide patches: cell by cell, a field looks like waste ground.
                let patch_trust = patch_trust[cell].max(0.001);
                let patch = patch_plants[cell] / patch_trust;
                // A tilled field is even, and dry grass is not, while both have the same colour.
                // Measured against the land cover map of 7 places: roughness of 0.05 to 0.10 for
                // fields and vineyards, 0.16 to 0.23 for grass, scrub and woods.
                let mean = patch_brightness[cell] / patch_trust;
                let variance = (patch_squares[cell] / patch_trust - mean * mean).max(0.0);
                let roughness = variance.sqrt() / mean.max(0.01);
                let wildness = 0.75 * smooth_step(0.07, 0.17, roughness) + 0.6 * patch;
                let seen = 0.06 + 0.84 * smooth_step(0.3, 0.6, wildness);
                let plants = unseen + (seen - unseen) * trusts[cell];
                let photo = [plants, scrub_around[cell], 0.0, 0.0];
                let map = mapped[cell];
                let [plants, scrub, open, hard] = [0, 1, 2, 3].map(|share| {
                    photo[share] + (map.shares[share] - photo[share]) * map.confidence
                });
                // Verges, where the photo cannot be used either.
                let off_track = smooth_step(0.35, 0.7, track_distances[cell] / TRACK_REACH as f32);
                [
                    0.6 + (plants - 0.6) * off_track,
                    scrub,
                    open * off_track,
                    hard * off_track,
                ]
            })
            .collect();

        let greens: Vec<f32> = patch_green
            .iter()
            .zip(&patch_trust)
            .map(|(green, trust)| green / trust.max(0.001))
            .collect();
        let chosen: Vec<u8> = (0..CELL_COUNT)
            .map(|cell| {
                let green = greens[cell];
                let grass = || {
                    if green > GREEN_LIMIT {
                        return GREEN_GRASS;
                    }
                    let position = corner + cell_middle(cell);
                    let noise = (smooth_noise(position, 35.0, 8) + smooth_noise(position, 9.0, 9))
                        as f32
                        / 2.0;
                    if noise < 0.3 + green {
                        MEADOW_GROUND
                    } else {
                        WITHERED_GRASS
                    }
                };
                let field = || {
                    let brightness = patch_brightness[cell] / patch_trust[cell].max(0.001);
                    if green <= GREEN_LIMIT && brightness < PLOUGHED_BRIGHTNESS {
                        PLOUGHED_SOIL
                    } else {
                        CROP_ROWS
                    }
                };
                let kind = self.land.as_ref().and_then(|land| land.kinds.get(cell));
                if let Some(kind) = kind.filter(|_| mapped[cell].confidence >= 0.5) {
                    return match kind {
                        // The map does not tell them apart, or not for the year of the photo.
                        LandKind::Crop | LandKind::PloughedField => field(),
                        LandKind::Vineyard => STONY_SOIL,
                        LandKind::Broadleaved => LEAF_LITTER,
                        LandKind::Conifer => PINE_LITTER,
                        LandKind::Scrub => GARRIGUE_SOIL,
                        LandKind::BareGround => GRAVEL_PATH,
                        LandKind::Grass => grass(),
                        LandKind::Sealed | LandKind::Water | LandKind::Unknown => NO_MATERIAL,
                    };
                }
                let [plants, scrub, ..] = grounds[cell];
                if patch_trust[cell] < 0.3 {
                    NO_MATERIAL
                } else if scrub > 0.5 {
                    GARRIGUE_SOIL
                } else if plants >= 0.45 {
                    grass()
                } else {
                    field()
                }
            })
            .collect();
        // An isolated cell looks like a stain.
        let mut materials = majority(&chosen, COVER_CELLS, 1);
        // What is left of the ploughed fields once their edges are taken away: a dark strip along a
        // hedge is its shadow on the photo.
        let ploughed: Vec<f32> = materials
            .iter()
            .map(|&material| if material == PLOUGHED_SOIL { 1.0 } else { 0.0 })
            .collect();
        let hearts: Vec<f32> = blurred(&ploughed, SHADOW_REACH)
            .iter()
            .map(|&share| if share > 0.95 { 1.0 } else { 0.0 })
            .collect();
        for (material, heart) in materials.iter_mut().zip(blurred(&hearts, SHADOW_REACH + 6)) {
            if *material == PLOUGHED_SOIL && heart <= 0.0 {
                *material = CROP_ROWS;
            }
        }

        // A map has no shades: all of a meadow is a meadow. The photo has them, compared with the ground
        // around.
        let near_brightness = blurred(&brightness, 1);
        let worn: Vec<f32> = materials
            .iter()
            .enumerate()
            .map(|(cell, &material)| {
                let place = corner + cell_middle(cell);
                let noise = (smooth_noise(place, 19.0, 12) * 0.6
                    + smooth_noise(place, 6.0, 13) * 0.4) as f32;
                let around = patch_brightness[cell] / patch_trust[cell].max(0.001);
                let brighter = (near_brightness[cell] / around.max(0.01) - 1.0).clamp(-0.25, 0.25)
                    * trusts[cell];
                let greener = (SeenGround::new(color_at(cell)).green - greens[cell]) * trusts[cell];
                let worn = match material {
                    NO_MATERIAL => return 0.0,
                    MEADOW_GROUND | WITHERED_GRASS | GREEN_GRASS => {
                        0.15 + 2.2 * brighter - 0.5 * greener
                    }
                    CROP_ROWS => 0.12 - 2.0 * brighter,
                    // Weeds.
                    PLOUGHED_SOIL => greener,
                    _ => 0.12 + 1.2 * greener,
                };
                (worn + 0.9 * (noise - 0.5)).clamp(0.0, 0.65)
            })
            .collect();

        let mean_heights = blurred(&heights, HOLLOW_REACH);
        let water_around = (!self.is_wet.is_empty()).then(|| {
            let wet: Vec<f32> = self.is_wet.iter().copied().map(f32::from).collect();
            blurred(&wet, WATER_REACH)
        });
        let towns = town_shares(corner, &self.obstacles, TOWN_STEPS, LARGEST_BUILDING);
        let cells = (0..CELL_COUNT)
            .map(|cell| {
                if self.is_wet.get(cell) == Some(&true) {
                    materials[cell] = NO_MATERIAL;
                    return CoverCell::default();
                }
                let place = cell_middle(cell);
                let position = corner + place;
                let noise = (smooth_noise(position, 24.0, 1) * 0.6
                    + smooth_noise(position, 7.0, 2) * 0.4) as f32;
                let slope = slope_at(cell).length();
                let [plants, _, open, hard] = grounds[cell];
                let map = mapped[cell];
                let is_field = self
                    .land
                    .as_ref()
                    .and_then(|land| land.kinds.get(cell))
                    .is_some_and(|kind| kind.is_field());
                let field = if is_field { map.confidence } else { 0.0 };
                // A field beside houses is not a yard.
                let town = interpolated_step(TOWN_STEPS, place, |step| towns[step]) * (1.0 - field);

                // Less certain near the edges, where part of the ground around is in another tile.
                let to_edge = place.min(TILE_SIZE - place).min_element() / CELL_SIZE;
                let certainty = (to_edge / HOLLOW_REACH as f64).min(1.0) as f32;
                let hollow =
                    ((mean_heights[cell] - heights[cell]) * 2.0).clamp(-1.0, 1.0) * certainty;
                let near_water = water_around
                    .as_ref()
                    .map_or(0.0, |around| smooth_step(0.02, 0.25, around[cell]));
                let damp = near_water.max(hollow.max(0.0) * 0.8);
                // Beside the lagoons, the lowest ground is mud and salt, sometimes under water.
                let altitude = self.base as f32 + heights[cell];
                let salty = if water_around.is_some() {
                    let shore = near_water * (1.0 - smooth_step(0.9, 1.9, altitude));
                    shore.max(1.0 - smooth_step(0.2, 0.6, altitude))
                } else {
                    0.0
                };

                let trust = trusts[cell];
                let seen = SeenGround::new(color_at(cell));
                let sharp_paved = SeenGround::new(sharp_colors[cell]).paved;
                let paved = (seen.paved.max(sharp_paved) * trust * (1.0 - open)).max(hard);
                let stony = seen.stony * trust;
                // After the vote, which would otherwise cover narrow roads.
                let is_left_to_shader = if map.confidence >= 0.5 {
                    chosen[cell] == NO_MATERIAL
                } else {
                    town > 0.5 || paved > PAVED_LIMIT
                };
                if is_left_to_shader {
                    materials[cell] = NO_MATERIAL;
                }
                let greenness = 0.3 + (seen.green - 0.3) * trust;

                // The map already says what the areas leave.
                let left_by_areas = 1.0 - (1.0 - left_by_plants[cell]) * (1.0 - map.confidence);
                let bareness = (1.0 - paved).powi(2)
                    * (1.0 - 0.7 * stony)
                    * (1.0 - 0.95 * town)
                    * (1.0 - 0.65 * salty)
                    * (1.0 - smooth_step(0.9, 1.3, slope));
                let density = plants * (0.62 + 0.38 * smooth_step(0.25, 0.6, noise))
                    + 0.35 * damp * smooth_step(0.05, 0.3, plants)
                    - 0.25 * (-hollow).max(0.0);
                let density = density + (plants - density) * field;
                // Weeds are ploughed in.
                let density = if materials[cell] == PLOUGHED_SOIL {
                    density * 0.3
                } else if matches!(
                    materials[cell],
                    MEADOW_GROUND | WITHERED_GRASS | GREEN_GRASS
                ) {
                    density * (1.0 - 0.55 * worn[cell])
                } else {
                    density + 0.35 * worn[cell]
                };
                let dryness =
                    0.75 - 0.5 * greenness - 0.35 * damp + 0.15 * stony + 0.3 * (noise - 0.5);
                // Nobody mows the strip between the track and the fence, nor the embankments.
                let track_distance = track_distances[cell];
                let verge = smooth_step(5.0, 7.0, track_distance)
                    * (1.0 - smooth_step(12.0, 15.0, track_distance));
                let height = (0.42
                    + 0.25 * damp
                    + 0.25 * smooth_step(0.2, 0.5, slope)
                    + 0.18 * verge
                    + 0.35 * (noise - 0.5)
                    - 0.15 * stony)
                    * (1.0 - 0.5 * town)
                    // Shorter before it leaves the ground bare.
                    * (1.0 - 0.9 * worn[cell]);
                let to_byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
                CoverCell {
                    density: to_byte(density * bareness * left_by_areas),
                    dryness: to_byte(dryness),
                    height: to_byte(height.max(0.12)),
                }
            })
            .collect();

        let ratio = COVER_CELLS / TINT_CELLS;
        let tints = (0..TINT_CELLS * TINT_CELLS)
            .map(|tint| {
                let middle = |index: usize| index * ratio + ratio / 2;
                let cell = middle(tint / TINT_CELLS) * COVER_CELLS + middle(tint % TINT_CELLS);
                DRY_GRASS_COLOR.lerp(color_at(cell), trusts[cell])
            })
            .collect();
        let ground_shares = grounds
            .iter()
            .map(|shares| shares.map(|share| (share.clamp(0.0, 1.0) * 255.0).round() as u8))
            .collect();
        let directions = self.row_directions(&materials);
        let ratio = COVER_CELLS / DIRECTION_SQUARES;
        let ground_materials = materials
            .iter()
            .enumerate()
            .map(|(cell, &material)| {
                // Never interpolated: the rows of a field are all parallel.
                let square =
                    cell / COVER_CELLS / ratio * DIRECTION_SQUARES + cell % COVER_CELLS / ratio;
                let worn = (worn[cell] * 255.0).round() as u8;
                [material, directions[square], worn, 0]
            })
            .collect();
        let crops = materials
            .iter()
            .zip(&greens)
            .map(|(&material, &green)| match material {
                CROP_ROWS if green <= GREEN_LIMIT => STUBBLE,
                CROP_ROWS => GREEN_CROP,
                _ => 0,
            })
            .collect();
        CoverMap {
            cells,
            tints,
            ground_shares,
            ground_materials,
            crops,
            paint: self.grass_paint(),
        }
    }

    /// Of the rows seen on the photo in each square, 0 without a photo.
    fn row_directions(&self, materials: &[u8]) -> Vec<u8> {
        const SQUARE_COUNT: usize = DIRECTION_SQUARES * DIRECTION_SQUARES;
        let Some(photo) = self
            .photo
            .as_ref()
            .filter(|photo| !photo.row_gradients.is_empty())
        else {
            return vec![0; SQUARE_COUNT];
        };
        let [difference, product, strength] = [0, 1, 2].map(|part| {
            let values: Vec<f32> = photo.row_gradients.iter().map(|sums| sums[part]).collect();
            blurred(&values, 4)
        });
        let directions: Vec<u8> = (0..SQUARE_COUNT)
            .map(|square| {
                if strength[square] <= 0.0 {
                    return 0;
                }
                let across = 0.5 * product[square].atan2(difference[square]);
                let steps = (across / PI * ROW_DIRECTIONS as f32).round() as i32;
                // The rows are at a quarter turn from the steepest change of brightness.
                (steps + ROW_DIRECTIONS as i32 / 2).rem_euclid(ROW_DIRECTIONS as i32) as u8
            })
            .collect();
        let once = majority(&directions, DIRECTION_SQUARES, 2);
        let ratio = COVER_CELLS / DIRECTION_SQUARES;
        let is_field: Vec<bool> = (0..SQUARE_COUNT)
            .map(|square| {
                let middle = |index: usize| index * ratio + ratio / 2;
                let cell = middle(square / DIRECTION_SQUARES) * COVER_CELLS
                    + middle(square % DIRECTION_SQUARES);
                matches!(materials[cell], CROP_ROWS | PLOUGHED_SOIL)
            })
            .collect();
        parallel_fields(&majority(&once, DIRECTION_SQUARES, 2), &is_field)
    }

    /// Nothing is trusted without a map.
    fn mapped_ground(&self) -> Vec<MappedGround> {
        let mut mapped = vec![MappedGround::default(); COVER_CELLS * COVER_CELLS];
        let Some(land) = self.land.as_ref().filter(|land| !land.kinds.is_empty()) else {
            return mapped;
        };
        let known: Vec<f32> = land
            .kinds
            .iter()
            .map(|&kind| if kind == LandKind::Unknown { 0.0 } else { 1.0 })
            .collect();
        // Sharp limits, without steps.
        let known_around = blurred(&known, 1);
        for share in 0..4 {
            let values: Vec<f32> = land
                .kinds
                .iter()
                .map(|kind| kind.ground_shares()[share])
                .collect();
            for ((ground, value), known) in mapped
                .iter_mut()
                .zip(blurred(&values, 1))
                .zip(&known_around)
            {
                ground.shares[share] = value / known.max(0.001);
            }
        }
        // Half of the square around the last known cell is known: this is where it reaches 0.
        let fade = blurred(&known, (LAND_FADE / CELL_SIZE) as usize);
        for (cell, ground) in mapped.iter_mut().enumerate() {
            let place = cell_middle(cell);
            let [north, south, west, east] = land.has_neighbours;
            let to_edges = [
                (north, place.y),
                (south, TILE_SIZE - place.y),
                (west, place.x),
                (east, TILE_SIZE - place.x),
            ];
            let edge_share = to_edges
                .into_iter()
                .filter(|(has_map, _)| !has_map)
                .map(|(_, distance)| (distance / LAND_FADE) as f32)
                .fold(1.0, f32::min);
            ground.confidence = (2.0 * fade[cell] - 1.0).clamp(0.0, 1.0) * edge_share * known[cell];
        }
        mapped
    }

    fn grass_paint(&self) -> Vec<u8> {
        let Some(paint) = self.layers.paint_of_tile(self.coordinates) else {
            return Vec::new();
        };
        paint
            .texels
            .iter()
            .map(|&[material, strength, ..]| {
                // Numbers of the materials in the shader of the terrain.
                let kind = match material {
                    3 => DRY_MEADOW,
                    4 | 8 => SOIL,
                    5 | 6 | 9..=13 => BARE,
                    _ => UNCHANGED,
                };
                (kind << 6) | (strength >> 2)
            })
            .collect()
    }

    /// From the middle of each cell, up to `TRACK_REACH`.
    fn track_distances(&self) -> Vec<f32> {
        let mut distances = vec![TRACK_REACH as f32; COVER_CELLS * COVER_CELLS];
        let corner = self.coordinates.corner();
        for (start, end) in self.obstacles.track_pieces() {
            let (start, end) = (start - corner, end - corner);
            let first = ((start.min(end) - TRACK_REACH) / CELL_SIZE).max(DVec2::ZERO);
            let last = (start.max(end) + TRACK_REACH) / CELL_SIZE;
            for row in first.y as usize..(last.y.max(0.0) as usize).min(COVER_CELLS) {
                for column in first.x as usize..(last.x.max(0.0) as usize).min(COVER_CELLS) {
                    let cell = row * COVER_CELLS + column;
                    let distance = distance_to_line(cell_middle(cell), start, end) as f32;
                    distances[cell] = distances[cell].min(distance);
                }
            }
        }
        distances
    }
}

/// `texels` holds one level of `side` by `side`. See `GroundPhoto::row_gradients`.
fn row_gradients(texels: &[[u8; 4]], side: usize) -> Vec<[f32; 3]> {
    if side < DIRECTION_SQUARES {
        return Vec::new();
    }
    // -1 where there is no photo.
    let brightness: Vec<i32> = texels
        .iter()
        .map(|&[red, green, blue, alpha]| {
            if alpha == 0 {
                -1
            } else {
                i32::from(red) + i32::from(green) + i32::from(blue)
            }
        })
        .collect();
    let square_side = side / DIRECTION_SQUARES;
    let mut sums = vec![[0.0_f32; 3]; DIRECTION_SQUARES * DIRECTION_SQUARES];
    for row in 1..side - 1 {
        let [north, here, south] =
            [row - 1, row, row + 1].map(|row| &brightness[row * side..][..side]);
        let squares = &mut sums[row / square_side * DIRECTION_SQUARES..][..DIRECTION_SQUARES];
        for (square, sums) in squares.iter_mut().enumerate() {
            let (mut difference, mut product, mut strength) = (0, 0, 0);
            for column in (square * square_side).max(1)..((square + 1) * square_side).min(side - 1)
            {
                let (west, east) = (here[column - 1], here[column + 1]);
                let (up, down) = (north[column], south[column]);
                if (west | east | up | down) < 0 {
                    continue;
                }
                let x = (east - west).clamp(-LARGEST_GRADIENT, LARGEST_GRADIENT);
                let y = (down - up).clamp(-LARGEST_GRADIENT, LARGEST_GRADIENT);
                difference += x * x - y * y;
                product += 2 * x * y;
                strength += x * x + y * y;
            }
            sums[0] += difference as f32;
            sums[1] += product as f32;
            sums[2] += strength as f32;
        }
    }
    sums
}

/// The most frequent value of the square around each place of a grid, for values under 32. A tie
/// keeps the value in place.
fn majority(values: &[u8], side: usize, reach: usize) -> Vec<u8> {
    (0..values.len())
        .map(|place| {
            let (row, column) = (place / side, place % side);
            let mut counts = [0_u8; 32];
            let mut best = values[place];
            for row in row.saturating_sub(reach)..(row + reach + 1).min(side) {
                for column in column.saturating_sub(reach)..(column + reach + 1).min(side) {
                    counts[usize::from(values[row * side + column])] += 1;
                }
            }
            for (value, &count) in (0..).zip(&counts) {
                if count > counts[usize::from(best)] {
                    best = value;
                }
            }
            best
        })
        .collect()
}

/// Neighbours that differ by one step are parallel, measured on each side of a limit between two steps:
/// they all take the most frequent direction, or the rows would break in the middle of a field. Then the
/// small parts of a field follow the rest of it: a hedge across its end is seen as rows too.
fn parallel_fields(directions: &[u8], is_field: &[bool]) -> Vec<u8> {
    /// Squares, about 2 hectares.
    const SMALL_PART: usize = 300;
    let mut fields = directions.to_vec();
    let parts = connected_squares(|seed, square| {
        let gap = usize::from(directions[square].abs_diff(directions[seed]));
        gap.min(ROW_DIRECTIONS - gap) <= 1 && is_field[square] == is_field[seed]
    });
    let mut part_sizes = vec![0; directions.len()];
    for part in &parts {
        let direction = most_frequent(part, directions);
        for &square in part {
            fields[square] = direction;
            part_sizes[square] = part.len();
        }
    }
    for field in connected_squares(|seed, square| is_field[seed] && is_field[square]) {
        let direction = most_frequent(&field, &fields);
        for square in field {
            if part_sizes[square] < SMALL_PART {
                fields[square] = direction;
            }
        }
    }
    // Squares at the edge of a field hold some of its cells too.
    let inside = fields.clone();
    for square in (0..fields.len()).filter(|&square| !is_field[square]) {
        let (row, column) = (square / DIRECTION_SQUARES, square % DIRECTION_SQUARES);
        let last = DIRECTION_SQUARES - 1;
        let near_field = (row.saturating_sub(1)..=(row + 1).min(last))
            .flat_map(|row| {
                (column.saturating_sub(1)..=(column + 1).min(last))
                    .map(move |column| row * DIRECTION_SQUARES + column)
            })
            .find(|&near| is_field[near]);
        if let Some(near) = near_field {
            fields[square] = inside[near];
        }
    }
    fields
}

fn most_frequent(squares: &[usize], directions: &[u8]) -> u8 {
    let mut counts = [0_usize; ROW_DIRECTIONS];
    for &square in squares {
        counts[usize::from(directions[square])] += 1;
    }
    (0..ROW_DIRECTIONS)
        .max_by_key(|&direction| counts[direction])
        .unwrap_or_default() as u8
}

/// Groups the squares of the directions that touch by a side. `belongs` receives the first square of a
/// group, then another one.
fn connected_squares(belongs: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    let last = DIRECTION_SQUARES - 1;
    let mut is_done = vec![false; DIRECTION_SQUARES * DIRECTION_SQUARES];
    let mut groups = Vec::new();
    for seed in 0..is_done.len() {
        if is_done[seed] {
            continue;
        }
        is_done[seed] = true;
        let mut squares = vec![seed];
        let mut next = 0;
        while let Some(&square) = squares.get(next) {
            next += 1;
            let (row, column) = (square / DIRECTION_SQUARES, square % DIRECTION_SQUARES);
            for neighbour in [
                (row > 0).then(|| square - DIRECTION_SQUARES),
                (row < last).then(|| square + DIRECTION_SQUARES),
                (column > 0).then(|| square - 1),
                (column < last).then(|| square + 1),
            ]
            .into_iter()
            .flatten()
            {
                if !is_done[neighbour] && belongs(seed, neighbour) {
                    is_done[neighbour] = true;
                    squares.push(neighbour);
                }
            }
        }
        groups.push(squares);
    }
    groups
}

/// The place itself, and 4 others at `reach` metres when it is not zero.
fn around(reach: f64) -> impl Iterator<Item = DVec2> {
    let count = if reach > 0.0 { 5 } else { 1 };
    [DVec2::ZERO, DVec2::X, DVec2::NEG_X, DVec2::Y, DVec2::NEG_Y]
        .into_iter()
        .take(count)
        .map(move |direction| direction * reach)
}

/// From 0 in the country to 1 between houses. At the corners of a grid of `steps` squares along one
/// side of the tile, so that two tiles have the same values along their edge. `obstacles` are those
/// around the tile, up to `TOWN_REACH`. Beyond `largest_building`, in square metres, a building does
/// not count more.
pub(super) fn town_shares(
    corner: DVec2,
    obstacles: &Obstacles,
    steps: usize,
    largest_building: f64,
) -> Vec<f32> {
    let buildings: Vec<(DVec2, f64)> = obstacles
        .outlines()
        .iter()
        .map(|outline| {
            let (low, high) = (outline.low, outline.high);
            let area = edges(&outline.points)
                .map(|(start, end)| (start - low).perp_dot(end - low))
                .sum::<f64>()
                .abs()
                / 2.0;
            ((low + high) / 2.0 - corner, area.min(largest_building))
        })
        .collect();
    let step = TILE_SIZE / steps as f64;
    (0..(steps + 1).pow(2))
        .map(|index| {
            let place =
                DVec2::new((index % (steps + 1)) as f64, (index / (steps + 1)) as f64) * step;
            let built: f64 = buildings
                .iter()
                .map(|(middle, area)| {
                    let share = middle.distance_squared(place) / TOWN_REACH.powi(2);
                    area * (1.0 - share).max(0.0)
                })
                .sum();
            let whole_area = std::f64::consts::PI * TOWN_REACH.powi(2) / 2.0;
            smooth_step(0.05, 0.16, (built / whole_area) as f32)
        })
        .collect()
}

/// From the corner of the tile.
fn cell_middle(cell: usize) -> DVec2 {
    DVec2::new((cell % COVER_CELLS) as f64, (cell / COVER_CELLS) as f64) * CELL_SIZE
        + CELL_SIZE / 2.0
}

/// Between the middles of the cells of a grid that covers the tile.
fn interpolated<T>(cells_per_side: usize, position: DVec2, value: impl Fn(usize) -> T) -> T
where
    T: std::ops::Mul<f32, Output = T> + std::ops::Add<Output = T>,
{
    let last = cells_per_side - 1;
    let place = (position / TILE_SIZE * cells_per_side as f64 - 0.5)
        .clamp(DVec2::ZERO, DVec2::splat(last as f64));
    mix_four(place, last, |row, column| {
        value(row * cells_per_side + column)
    })
}

/// Between the corners of a grid of squares that covers the tile.
fn interpolated_step(steps: usize, position: DVec2, value: impl Fn(usize) -> f32) -> f32 {
    let place = position / TILE_SIZE * steps as f64;
    mix_four(place, steps, |row, column| {
        value(row * (steps + 1) + column)
    })
}

fn mix_four<T>(place: DVec2, last: usize, value: impl Fn(usize, usize) -> T) -> T
where
    T: std::ops::Mul<f32, Output = T> + std::ops::Add<Output = T>,
{
    let (column, row) = (place.x as usize, place.y as usize);
    let (eastwards, southwards) = ((place.x.fract()) as f32, (place.y.fract()) as f32);
    let (east, south) = ((column + 1).min(last), (row + 1).min(last));
    let north_side = value(row, column) * (1.0 - eastwards) + value(row, east) * eastwards;
    let south_side = value(south, column) * (1.0 - eastwards) + value(south, east) * eastwards;
    north_side * (1.0 - southwards) + south_side * southwards
}

/// Average of the square around each value of a square grid. At the edges, of what is in the grid.
fn blurred(values: &[f32], reach: usize) -> Vec<f32> {
    // Along the rows, then along the columns, as the result of each pass is turned over.
    let once = average_rows(values, reach);
    average_rows(&once, reach)
}

fn average_rows(values: &[f32], reach: usize) -> Vec<f32> {
    let side = values.len().isqrt();
    let mut turned = vec![0.0; values.len()];
    let mut sums = vec![0.0_f64; side + 1];
    for (row, cells) in values.chunks_exact(side).enumerate() {
        for (column, value) in cells.iter().enumerate() {
            sums[column + 1] = sums[column] + f64::from(*value);
        }
        for column in 0..side {
            let first = column.saturating_sub(reach);
            let end = (column + reach + 1).min(side);
            turned[column * side + row] = ((sums[end] - sums[first]) / (end - first) as f64) as f32;
        }
    }
    turned
}

pub fn smooth_step(start: f32, end: f32, value: f32) -> f32 {
    let progress = ((value - start) / (end - start)).clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_has_one_direction() {
        // Steps 0 and 15 are neighbours. The last rows are another field, and a corner of the first
        // one follows it.
        let directions: Vec<u8> = (0..DIRECTION_SQUARES * DIRECTION_SQUARES)
            .map(|square| match square / DIRECTION_SQUARES {
                0..10 if square % DIRECTION_SQUARES < 10 => 7,
                0..40 => 15,
                40..100 => 0,
                _ => 6,
            })
            .collect();
        let fields = parallel_fields(&directions, &vec![true; directions.len()]);
        assert_eq!(fields[0], 0);
        assert_eq!(fields[50 * DIRECTION_SQUARES], 0);
        assert_eq!(fields[110 * DIRECTION_SQUARES], 6);
    }

    fn flat_tile(photo: GroundPhoto, land: Option<Arc<TileLand>>) -> TileGrass {
        const INTERVALS: usize = 64;
        TileGrass {
            coordinates: TileCoordinates { east: 0, south: 0 },
            base: 10.0,
            intervals: INTERVALS,
            heights: vec![0.0; (INTERVALS + 1).pow(2)],
            is_wet: Vec::new(),
            photo: Some(Arc::new(photo)),
            paving: None,
            obstacles: Obstacles::default(),
            land,
            areas: Vec::new(),
            layers: Arc::default(),
            map: OnceLock::new(),
        }
    }

    const MIDDLE: usize = COVER_CELLS / 2 * COVER_CELLS + COVER_CELLS / 2;

    fn plants_under_a_green_photo(land: Option<Arc<TileLand>>) -> f32 {
        let photo = GroundPhoto {
            side: 1,
            colors: vec![[70, 120, 50, 255]],
            row_gradients: Vec::new(),
        };
        f32::from(flat_tile(photo, land).ground_shares()[MIDDLE][0]) / 255.0
    }

    #[test]
    fn crops_have_rows_along_the_stripes_of_the_photo() {
        const SIDE: usize = 512;
        const DIRECTION: u8 = 3;
        let angle = f32::from(DIRECTION) * PI / ROW_DIRECTIONS as f32;
        let across = Vec2::new(-angle.sin(), angle.cos());
        let texels = (0..SIDE * SIDE)
            .map(|texel| {
                let place = Vec2::new((texel % SIDE) as f32, (texel / SIDE) as f32);
                let stripe = (place.dot(across) * PI / 4.0).sin();
                let value = (128.0 + 20.0 * stripe) as u8;
                [value, value, value, 255]
            })
            .collect();
        let crops = TileLand {
            kinds: vec![LandKind::Crop; LAND_SIDE * LAND_SIDE],
            trees: None,
            has_neighbours: [true; 4],
        };
        let photo = GroundPhoto::new(&AerialImage::new(SIDE, texels));
        let [material, direction, ..] =
            flat_tile(photo, Some(Arc::new(crops))).ground_materials()[MIDDLE];
        assert_eq!(material, CROP_ROWS);
        assert!(direction.abs_diff(DIRECTION) <= 1, "{direction}");
    }

    #[test]
    fn the_map_says_more_than_the_photo() {
        let ploughed = TileLand {
            kinds: vec![LandKind::PloughedField; LAND_SIDE * LAND_SIDE],
            trees: None,
            has_neighbours: [true; 4],
        };
        assert!(plants_under_a_green_photo(Some(Arc::new(ploughed))) < 0.15);
        assert!(plants_under_a_green_photo(None) > 0.7);
    }
}
