//! Where grass grows on a tile, how tall and how dry, from the aerial photo, the shape of the ground,
//! the water and the buildings. The limits on colours follow those of shaders/terrain.wgsl, so that
//! grass stands where the ground is drawn as grass.

use std::sync::{Arc, OnceLock};

use glam::{DVec2, Vec2, Vec3};
use railer_sim::format::terrain_layers::ClearedKind;

use super::noise::smooth_noise;
use super::obstacles::{Obstacles, distance_to_line, edges};
use super::placement::{PlantedArea, water_depth};
use crate::terrain::{
    AerialImage, DisplayedTile, TILE_SIZE, TerrainLayers, TileCoordinates, TilePaving, levels,
    surface_height,
};

/// Along one side of a tile: about 2 m each, which is enough to see a road.
const COVER_CELLS: usize = 512;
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
        let paint = &self.map().paint;
        if paint.is_empty() {
            return (cover, 1.0);
        }
        let side = paint.len().isqrt();
        let paint_at = |place: DVec2| {
            let texel = (place / TILE_SIZE * side as f64).max(DVec2::ZERO);
            let (column, row) = (texel.x as usize, texel.y as usize);
            let byte = paint[row.min(side - 1) * side + column.min(side - 1)];
            (
                byte >> 6,
                f32::from(byte & PAINT_STEPS) / f32::from(PAINT_STEPS),
            )
        };
        let (kind, strength) = paint_at(position);
        // Water stays without grass.
        if kind == DRY_MEADOW && cover.height > 0.0 {
            cover.density += (0.8 - cover.density) * strength;
            cover.dryness += (0.8 - cover.dryness) * strength;
        }
        let kept = around(reach)
            .map(|offset| match paint_at(position + offset) {
                (BARE, strength) => 1.0 - strength,
                (SOIL, strength) => 1.0 - 0.85 * strength,
                _ => 1.0,
            })
            .fold(1.0, f32::min);
        cover.density *= kept;
        (cover, kept)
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
        if let Some(photo) = &self.photo {
            let seen = sharp_colors.iter_mut().zip(&mut trusts);
            for (cell, (sharp_color, trust)) in seen.enumerate() {
                let (color, opacity) = photo.at_cell(cell / COVER_CELLS, cell % COVER_CELLS);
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
        let plants_around = blurred(&seen_plants, NEIGHBOUR_REACH);
        let trust_around = blurred(&trusts, NEIGHBOUR_REACH);

        let mean_heights = blurred(&heights, HOLLOW_REACH);
        let water_around = (!self.is_wet.is_empty()).then(|| {
            let wet: Vec<f32> = self.is_wet.iter().copied().map(f32::from).collect();
            blurred(&wet, WATER_REACH)
        });
        let corner = self.coordinates.corner();
        let towns = town_shares(corner, &self.obstacles, TOWN_STEPS, LARGEST_BUILDING);
        let cells = (0..CELL_COUNT)
            .map(|cell| {
                if self.is_wet.get(cell) == Some(&true) {
                    return CoverCell::default();
                }
                let place = cell_middle(cell);
                let position = corner + place;
                let noise = (smooth_noise(position, 24.0, 1) * 0.6
                    + smooth_noise(position, 7.0, 2) * 0.4) as f32;
                let slope = slope_at(cell).length();
                let town = interpolated_step(TOWN_STEPS, place, |step| towns[step]);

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
                let paved = seen.paved.max(sharp_paved) * trust;
                let stony = seen.stony * trust;
                let guess = if trust_around[cell] > 0.02 {
                    plants_around[cell] / trust_around[cell]
                } else {
                    USUAL_PLANTS
                };
                // Bare ground is rare in the country, even where the photo shows none of the grass.
                let plants = (guess + (seen.plants() - guess) * trust).max(0.45);
                let greenness = 0.3 + (seen.green - 0.3) * trust;

                let area = self.areas.iter().find(|area| area.contains(position));
                let left_by_plants = area.map_or(1.0, |area| area.grass_share) as f32;
                let bareness = (1.0 - paved).powi(2)
                    * (1.0 - 0.7 * stony)
                    * (1.0 - 0.95 * town)
                    * (1.0 - 0.65 * salty)
                    * (1.0 - smooth_step(0.9, 1.3, slope));
                let density = plants * (0.62 + 0.38 * smooth_step(0.25, 0.6, noise))
                    + 0.35 * damp * smooth_step(0.05, 0.3, plants)
                    - 0.25 * (-hollow).max(0.0);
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
                    * (1.0 - 0.5 * town);
                let to_byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
                CoverCell {
                    density: to_byte(density * bareness * left_by_plants),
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
        CoverMap {
            cells,
            tints,
            paint: self.grass_paint(),
        }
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

/// Average of the square around each cell of the cover. At the edges, of what is in the tile.
fn blurred(values: &[f32], reach: usize) -> Vec<f32> {
    // Along the rows, then along the columns, as the result of each pass is turned over.
    let once = average_rows(values, reach);
    average_rows(&once, reach)
}

fn average_rows(values: &[f32], reach: usize) -> Vec<f32> {
    let mut turned = vec![0.0; values.len()];
    let mut sums = [0.0_f64; COVER_CELLS + 1];
    for (row, cells) in values.as_chunks::<COVER_CELLS>().0.iter().enumerate() {
        for (column, value) in cells.iter().enumerate() {
            sums[column + 1] = sums[column] + f64::from(*value);
        }
        for column in 0..COVER_CELLS {
            let first = column.saturating_sub(reach);
            let end = (column + reach + 1).min(COVER_CELLS);
            turned[column * COVER_CELLS + row] =
                ((sums[end] - sums[first]) / (end - first) as f64) as f32;
        }
    }
    turned
}

pub fn smooth_step(start: f32, end: f32, value: f32) -> f32 {
    let progress = ((value - start) / (end - start)).clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}
