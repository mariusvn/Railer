//! Grass around the camera, in square patches of four levels. The coarser levels go on under the
//! finer ones instead of being replaced by them, and each tuft has its own distance at which it sinks
//! into the ground: it always looks the same from the same place, whatever the way that led there.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use bytemuck::{Pod, Zeroable};
use glam::{DVec2, DVec3};

use super::grass_cover::{GroundPhoto, ROW_DIRECTIONS, STUBBLE, TileGrass, smooth_step};
use super::grass_shapes::{MEADOW, OATS, TUSSOCK, WEED};
use super::noise::{RandomValues, hash, smooth_noise};
use crate::terrain::{TILE_SIZE, TileCoordinates};

pub struct GrassLevel {
    /// Metres from the camera to which it is seen.
    pub range: f32,
    /// Metres from the camera within which nothing is left out.
    pub dense_range: f32,
    /// Metres from the camera at which it sinks under the finer levels, which are dense there.
    pub nearest: f32,
    /// Metres per second at which half of its tufts are left. The range stays the same.
    pub speed_of_half: f32,
    /// In one mesh.
    pub blades: usize,
    /// Along a blade.
    pub segments: u16,
    /// Groups of blades in one mesh, and metres from its middle to them.
    pub tufts: usize,
    pub reach: f32,
    /// Size of each group, as a share of that of a single tuft.
    pub spread: f32,
}

/// Single tufts, pairs of tufts, then squares of about one and two metres.
pub const GRASS_LEVELS: [GrassLevel; 4] = [
    GrassLevel {
        range: 16.0,
        dense_range: 5.5,
        nearest: 0.0,
        speed_of_half: 35.0,
        blades: 24,
        segments: 3,
        tufts: 1,
        reach: 0.0,
        spread: 1.0,
    },
    GrassLevel {
        range: 40.0,
        dense_range: 11.0,
        nearest: 0.0,
        speed_of_half: 90.0,
        blades: 26,
        segments: 3,
        tufts: 2,
        reach: 0.14,
        spread: 1.2,
    },
    GrassLevel {
        range: 115.0,
        dense_range: 30.0,
        nearest: 0.0,
        speed_of_half: 250.0,
        blades: 24,
        segments: 2,
        tufts: 6,
        reach: 0.42,
        spread: 1.4,
    },
    GrassLevel {
        range: 300.0,
        dense_range: 85.0,
        nearest: 26.0,
        speed_of_half: f32::INFINITY,
        blades: 12,
        segments: 2,
        tufts: 4,
        reach: 0.9,
        spread: 2.4,
    },
];

/// Metres, on each side, for the finest level. The next ones are 2, 4 and 8 times as large. Always
/// a whole number of patches in a tile.
const FINEST_PATCH_SIZE: f64 = TILE_SIZE / 128.0;
const TUFTS_PER_SIDE: usize = 35;
/// Whatever the level: 20, 5, 1.25 and 0.3 per square metre. Must match shaders/grass.wgsl.
pub const TUFTS_PER_PATCH: usize = TUFTS_PER_SIDE * TUFTS_PER_SIDE;
/// Metres from the tracks within which there is grass: what is seen from a train.
pub const GRASS_CORRIDOR: f64 = 500.0;

/// Metres from the axis of a track to the foot of the ballast.
const BALLAST_EDGE: f64 = 2.7;
/// Metres from the axis of a track to the end of the gravel beside it, where only weeds grow.
const GRAVEL_EDGE: f64 = 4.8;
const WALL_CLEARANCE: f64 = 0.3;
/// Metres from the axis of a track from which the fields are sown.
const CROP_EDGE: f64 = GRAVEL_EDGE + 2.0;
/// Metres between two rows of a crop, and from a row to its farthest tuft.
const ROW_SPACING: f64 = 0.5;
const ROW_JITTER: f64 = 0.03;
/// Of a place of a crop to have a tuft, for each level.
const CROP_CHANCES: [f32; 4] = [0.9, 0.85, 0.7, 0.55];
/// Metres of the edge of a road or of a car park that the grass covers.
const PAVING_OVERGROWTH: f64 = 0.1;
/// Metres.
const CROP_EDGE_WIDTH: f64 = 4.0;
const GROWING_THREADS: usize = 2;
/// Only to notice that a thread is gone.
const LONGEST_GROWTH: Duration = Duration::from_secs(2);

/// A tuft or a small square of meadow, as the graphics card reads it. Must match shaders/grass.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct GrassInstance {
    /// East then south from the corner of the patch, in 1/65536 of its size.
    pub horizontal: [u16; 2],
    /// Above the origin of the patch, in 1/256 m.
    pub height: u16,
    /// Rise of the ground towards the east and the south, 127 being 2 m per metre.
    pub slope: [i8; 2],
    /// As shares of the largest height.
    pub size: u8,
    /// When grass is thinned out, the highest ranks disappear first.
    pub rank: u8,
    pub dryness: u8,
    /// The shape in the 2 lower bits, then the heading in 1/64 of a turn.
    pub shape: u8,
    /// Square roots of the linear colour of the ground.
    pub tint: [u8; 3],
    /// What its stems carry: 0 for ears, then the kinds of `Flower`.
    pub flower: u8,
}

/// Counted in patches of its level from the origin of the route.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct PatchCoordinates {
    pub level: usize,
    pub east: i32,
    pub south: i32,
}

pub struct GrassPatch {
    pub coordinates: PatchCoordinates,
    /// Where it grew.
    pub ground: Arc<TileGrass>,
    /// World position of its corner, at its lowest tuft.
    pub origin: DVec3,
    /// Metres from its lowest to its highest tuft.
    pub height_range: f32,
    /// Sorted by rank.
    pub instances: Vec<GrassInstance>,
}

/// Where grass grows, on the loaded tiles.
#[derive(Default)]
pub struct GrassField {
    tiles: BTreeMap<TileCoordinates, Arc<TileGrass>>,
}

type GrassOrder = (PatchCoordinates, Arc<TileGrass>);

/// The threads that make the patches. They stop when this is dropped.
pub struct GrassGrower {
    orders: mpsc::Sender<GrassOrder>,
    /// The lock is only there so that several threads can compile the shaders.
    grown: Mutex<mpsc::Receiver<GrassPatch>>,
}

impl PatchCoordinates {
    /// Metres, on each side.
    pub fn size(level: usize) -> f64 {
        FINEST_PATCH_SIZE * f64::from(1_u32 << level)
    }

    /// `position` is x and z in the world.
    pub fn containing(level: usize, position: DVec2) -> Self {
        let patch = (position / Self::size(level)).floor();
        Self {
            level,
            east: patch.x as i32,
            south: patch.y as i32,
        }
    }

    /// The north-west corner, as x and z in the world.
    pub fn corner(self) -> DVec2 {
        DVec2::new(f64::from(self.east), f64::from(self.south)) * Self::size(self.level)
    }

    pub fn tile(self) -> TileCoordinates {
        TileCoordinates::containing(self.corner() + Self::size(self.level) / 2.0)
    }
}

impl GrassField {
    /// Replaces the grass of a tile. Nothing removes it.
    pub fn insert(&mut self, tile: TileCoordinates, grass: Option<Arc<TileGrass>>) {
        match grass {
            Some(grass) => self.tiles.insert(tile, grass),
            None => self.tiles.remove(&tile),
        };
    }

    pub fn tile(&self, tile: TileCoordinates) -> Option<&Arc<TileGrass>> {
        self.tiles.get(&tile)
    }

    /// Kept from the first time the tile was planted.
    pub fn photo(&self, tile: TileCoordinates) -> Option<Arc<GroundPhoto>> {
        self.tiles.get(&tile)?.photo.clone()
    }
}

impl GrassGrower {
    pub fn start() -> Self {
        let (orders, waiting_orders) = mpsc::channel::<GrassOrder>();
        let (sender, grown) = mpsc::channel();
        let waiting_orders = Arc::new(Mutex::new(waiting_orders));
        for _ in 0..GROWING_THREADS {
            let (waiting_orders, sender) = (Arc::clone(&waiting_orders), sender.clone());
            thread::spawn(move || {
                loop {
                    let order = waiting_orders
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .recv();
                    let Ok((patch, ground)) = order else { break };
                    if sender.send(grow_patch(patch, &ground)).is_err() {
                        break;
                    }
                }
            });
        }
        Self {
            orders,
            grown: Mutex::new(grown),
        }
    }

    pub fn order(&self, patch: PatchCoordinates, ground: &Arc<TileGrass>) {
        if self.orders.send((patch, Arc::clone(ground))).is_err() {
            log::error!("nothing makes the grass any more");
        }
    }

    fn grown(&self) -> MutexGuard<'_, mpsc::Receiver<GrassPatch>> {
        self.grown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Without waiting.
    pub fn take_grown(&self) -> Option<GrassPatch> {
        self.grown().try_recv().ok()
    }

    /// Nothing when no patch comes any more.
    pub fn wait_for_grown(&self) -> Option<GrassPatch> {
        self.grown().recv_timeout(LONGEST_GROWTH).ok()
    }
}

/// Chance for a tuft to grow, from the density around: grass gathers in clusters of one to three
/// metres, with bare ground between them where it is sparse.
fn clustered(density: f32, position: DVec2) -> f32 {
    let noise = smooth_noise(position, 2.6, 5) * 0.65 + smooth_noise(position, 1.0, 6) * 0.35;
    // A dense meadow has no hole.
    let filling = 0.3 * smooth_step(0.5, 0.8, density);
    // Without the last factor, the highest peaks of the noise would grow on roads.
    smooth_step(0.0, 0.25, noise as f32 - (1.0 - density) * 0.75 + filling)
        * smooth_step(0.0, 0.12, density)
}

/// Of the stems of a tuft. Must match `FLOWER_COLORS` in shaders/grass.wgsl, from 1.
#[derive(Clone, Copy)]
enum Flower {
    Poppy = 1,
    Mustard,
    Carrot,
    Mallow,
}

/// Flowers gather in spots of a few metres, one kind beside another. Poppies like the edges: of the gravel
/// along the track, and of the fields.
fn flower_at(position: DVec2, dryness: f32, is_at_edge: bool, chance: f64) -> u8 {
    const SPOT_SIZE: f64 = 9.0;
    let most_common = [
        (Flower::Poppy, if is_at_edge { 0.56 } else { 0.7 }),
        (Flower::Mustard, 0.68),
        (Flower::Carrot, 0.66),
        (Flower::Mallow, 0.72),
    ];
    let drought = f64::from(smooth_step(0.7, 1.0, dryness));
    for (flower, threshold) in most_common {
        let seed = 30 + flower as i64;
        let spot = smooth_noise(position, SPOT_SIZE, seed) * 0.8
            + smooth_noise(position, SPOT_SIZE / 4.0, seed) * 0.2;
        let share = smooth_step(threshold as f32, threshold as f32 + 0.2, spot as f32);
        if chance < f64::from(share) * 0.35 * (1.0 - 0.6 * drought) {
            return flower as u8;
        }
    }
    0
}

/// The first shape whose limit is above `value`.
fn shape_among(shapes: [(u8, f64); 2], last: u8, value: f64) -> u8 {
    shapes
        .into_iter()
        .find(|(_, limit)| value < *limit)
        .map_or(last, |(shape, _)| shape)
}

pub fn grow_patch(patch: PatchCoordinates, ground: &Arc<TileGrass>) -> GrassPatch {
    let corner = patch.corner();
    let size = PatchCoordinates::size(patch.level);
    let tile_corner = patch.tile().corner();
    let reach = f64::from(GRASS_LEVELS[patch.level].reach);
    let obstacles = ground
        .obstacles
        .near(corner, corner + size, GRAVEL_EDGE + reach);
    let spacing = size / TUFTS_PER_SIDE as f64;
    let mut tufts: Vec<(f64, GrassInstance)> = Vec::new();
    for index in 0..TUFTS_PER_PATCH {
        let mut random = RandomValues::new(hash([
            i64::from(patch.east),
            i64::from(patch.south),
            index as i64,
            10 + patch.level as i64,
        ]));
        let cell = DVec2::new(
            (index % TUFTS_PER_SIDE) as f64,
            (index / TUFTS_PER_SIDE) as f64,
        );
        let mut offset = (cell + DVec2::new(random.draw(), random.draw())) * spacing;
        let mut position = corner + offset;
        let mut in_tile = position - tile_corner;
        // The plants of two fields mix over the same width as their soils.
        let stray = (DVec2::new(random.draw(), random.draw()) * 2.0 - 1.0) * CROP_EDGE_WIDTH / 2.0;
        let crop = ground
            .crop_at(in_tile + stray)
            .filter(|_| obstacles.track_distance(position) > CROP_EDGE);
        // The 2 finest levels stand in the rows, measured from the corner of the tile so that the
        // levels agree.
        if let Some((_, direction, _)) = crop
            && patch.level < 2
        {
            let angle = f64::from(direction) * std::f64::consts::PI / ROW_DIRECTIONS as f64;
            let across = DVec2::new(-angle.sin(), angle.cos());
            let distance = in_tile.dot(across);
            let row = (distance / ROW_SPACING).round() * ROW_SPACING;
            let jitter = (random.draw() * 2.0 - 1.0) * ROW_JITTER;
            offset += across * (row + jitter - distance);
            if offset.min_element() < 0.0 || offset.max_element() >= size {
                continue;
            }
            position = corner + offset;
            in_tile = position - tile_corner;
        }

        let track_distance = obstacles.track_distance(position);
        if track_distance < BALLAST_EDGE + reach * 0.8
            || !obstacles.is_clear(position, 0.0, WALL_CLEARANCE + reach * 0.6)
        {
            continue;
        }
        let is_paved = ground
            .paving
            .as_ref()
            .is_some_and(|paving| paving.edge_distance(in_tile) > PAVING_OVERGROWTH - reach * 0.6);
        if is_paved || ground.is_cleared(in_tile, reach * 0.6) {
            continue;
        }
        let (cover, kept) = ground.painted_cover_at(in_tile, reach * 0.6);
        let is_weed = track_distance < GRAVEL_EDGE;
        let chance = if let Some((_, _, worn)) = crop {
            let density = 0.75 + 0.25 * smooth_noise(position, 18.0, 11) as f32;
            CROP_CHANCES[patch.level] * density * kept * (1.0 - 0.8 * worn)
        } else if is_weed {
            // A few groups of weeds at the edge of the ballast.
            0.3 * smooth_step(0.55, 0.75, smooth_noise(position, 3.5, 7) as f32) * kept
        } else {
            let from_gravel = smooth_step(GRAVEL_EDGE as f32, 7.0, track_distance as f32);
            clustered(cover.density, position) * (0.45 + 0.55 * from_gravel)
        };
        if random.draw() as f32 >= chance {
            continue;
        }

        let variation = random.draw() as f32;
        let kind = random.draw();
        let size_draw = random.draw() as f32;
        let (dryness, shape, tuft_size) = match crop {
            Some((STUBBLE, ..)) => (
                0.95 + 0.05 * variation,
                shape_among([(TUSSOCK, 0.7), (MEADOW, 1.0)], MEADOW, kind),
                0.10 + 0.06 * size_draw,
            ),
            Some(_) => (0.15 * variation, MEADOW, 0.3 + 0.12 * size_draw),
            None => {
                let dryness = cover.dryness + (variation - 0.5) * 0.25;
                let shape = if is_weed {
                    shape_among([(WEED, 0.7), (OATS, 0.85)], MEADOW, kind)
                } else if dryness < 0.45 {
                    shape_among([(TUSSOCK, 0.5), (MEADOW, 0.9)], WEED, kind)
                } else {
                    shape_among([(MEADOW, 0.45), (OATS, 0.82)], TUSSOCK, kind)
                };
                // Taller in the middle of the clusters.
                let height = if is_weed { 0.35 } else { cover.height };
                let size = height * (0.6 + 0.4 * chance) * (0.75 + 0.5 * size_draw);
                (dryness, shape, size)
            }
        };
        // From values of its own, so that flowers change nothing else.
        let place = [patch.east, patch.south].map(i64::from);
        let mut flower_random = RandomValues::new(hash([
            place[0],
            place[1],
            index as i64,
            50 + patch.level as i64,
        ]));
        let is_stubble = matches!(crop, Some((STUBBLE, ..)));
        // Few of them in a sown field.
        let crop_share = if crop.is_some() { 6.0 } else { 1.0 };
        let flower = if is_stubble {
            0
        } else {
            let is_at_edge = crop.is_some() || track_distance < 12.0;
            let flower_draw = flower_random.draw() * crop_share;
            flower_at(position, dryness, is_at_edge, flower_draw)
        };
        // Several stems.
        let shape = if flower > 0 { OATS } else { shape };
        let slope = ground.slope_at(in_tile);
        let to_byte = |share: f32| (share.clamp(0.0, 1.0) * 255.0).round() as u8;
        let tint = ground.tint_at(in_tile);
        tufts.push((
            ground.height_at(in_tile),
            GrassInstance {
                horizontal: (offset / size * 65536.0)
                    .to_array()
                    .map(|steps| steps as u16),
                height: 0,
                slope: slope
                    .to_array()
                    .map(|rise| (rise / 2.0 * 127.0).clamp(-127.0, 127.0).round() as i8),
                size: to_byte(tuft_size),
                rank: to_byte(random.draw() as f32),
                dryness: to_byte(dryness),
                shape: shape | (((random.draw() * 64.0) as u8) << 2),
                tint: tint
                    .to_array()
                    .map(|channel| to_byte(channel.max(0.0).sqrt())),
                flower,
            },
        ));
    }
    let heights = || tufts.iter().map(|(height, _)| *height);
    let lowest = heights().reduce(f64::min).unwrap_or_default();
    let highest = heights().reduce(f64::max).unwrap_or_default();
    let mut instances: Vec<GrassInstance> = tufts
        .into_iter()
        .map(|(height, instance)| GrassInstance {
            height: ((height - lowest) * 256.0).round() as u16,
            ..instance
        })
        .collect();
    instances.sort_by_key(|instance| instance.rank);
    GrassPatch {
        coordinates: patch,
        ground: Arc::clone(ground),
        origin: DVec3::new(corner.x, lowest, corner.y),
        height_range: (highest - lowest) as f32,
        instances,
    }
}
