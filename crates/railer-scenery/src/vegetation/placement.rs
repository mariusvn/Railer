//! Chooses the place of each plant, one terrain tile at a time.
//!
//! Candidates stand on grids fixed to the world, and each one belongs to the tile it falls in: two
//! neighbours have neither a gap nor the same plant twice along their common edge.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::f64::consts::TAU;
use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::DVec2;
use railer_sim::format::scenery::{GeneratedBuilding, VegetationArea};
use railer_sim::format::terrain_layers::ClearedKind;

use super::grass::GRASS_CORRIDOR;
use super::grass_cover::{GroundPhoto, TOWN_REACH, TileGrass, town_shares};
use super::noise::{RandomValues, hash, smooth_noise};
use super::obstacles::{Obstacles, bounds, edges, is_surrounded, to_world};
use super::species::{
    KINDS, PlantKind, SPECIES, TREES_BY_LAND, UNSEEN_BY_HEIGHT_MAPS, first_variant, species_index,
};
use crate::terrain::{
    DisplayedTile, KnownTree, LandKind, TILE_SIZE, TOWN_SIDE, TerrainLayers, TileCoordinates,
    TileLand, TilePaving, finest_level,
};

/// Along one side of a tile. Cells are what the renderer draws or skips at once.
pub const PLANT_CELLS_PER_SIDE: usize = 16;
pub const PLANT_CELL_SIZE: f64 = TILE_SIZE / PLANT_CELLS_PER_SIDE as f64;
/// Per metre, in the heights of the instances. Must match shaders/vegetation.wgsl.
pub const HEIGHT_STEPS: f64 = 64.0;

const HECTARE: f64 = 10_000.0;
/// Beyond, the plants of the area are thinned out.
const MOST_PLANTS_PER_HECTARE: f64 = 12_000.0;
/// Share of the candidates that the density noise keeps, on average.
const KEPT_SHARE: f64 = 0.5;
const SHORTEST_ROW_STEP: f64 = 0.4;
/// Metres from the tracks, a little more than the distance from which low plants are seen. Beyond,
/// imported areas only have their trees: otherwise a route would have millions of vines and bushes
/// that no train shows.
const LOW_PLANT_REACH: f64 = 1200.0;
/// Metres. The edges of an outline are sorted in bands from north to south, to only look at a few.
const BAND_HEIGHT: f64 = 16.0;
const MOST_BANDS: f64 = 1024.0;
/// Square metres. The ground around a station or a warehouse is paved as in a town.
const LARGEST_PAVED_BUILDING: f64 = 2000.0;
/// Between the plants of a species named directly.
const USUAL_GRASS_SHARE: f64 = 0.7;
/// Metres. Walls only see this much of the crown of a real tree: those beside houses stay. The tracks
/// and the view of the signals see it whole.
const WIDEST_KNOWN_CROWN: f64 = 1.5;
/// Scales of a model that still look like the plant.
const NATURAL_SCALES: (f64, f64) = (0.6, 1.45);
/// Metres. Higher on paved ground, a height map has found a roof, a bridge or a mast.
const TALLEST_STREET_TREE: f64 = 20.0;
/// Metres. Lower in a vineyard, a height map has found the vine itself.
const LOWEST_VINEYARD_TREE: f64 = 2.5;

/// One plant, as the graphics card reads it. Must match shaders/vegetation.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct PlantInstance {
    /// East then south from the corner of the tile, in 1/65536 of its size.
    pub horizontal: [u16; 2],
    /// Above the base of the tile, in `HEIGHT_STEPS`.
    pub height: u16,
    /// Among those of all the species.
    pub variant: u8,
    /// When plants are thinned out with distance, those of the highest rank disappear first.
    pub rank: u8,
    /// In 1/256 of a turn, counter-clockwise seen from above.
    pub heading: u8,
    /// From 0.5 to 1.5.
    pub scale: u8,
    pub tint: u8,
    pub padding: u8,
    /// Set by the renderer.
    pub tile: u32,
}

/// The plants of a square, sorted by rank.
#[derive(Clone, Debug, PartialEq)]
pub struct PlantCell {
    /// In the instances of the tile.
    pub tall: Range<u32>,
    pub low: Range<u32>,
    /// Heights of the ground under them, above the base of the tile. Meaningless without plants.
    pub lowest: f32,
    pub highest: f32,
}

pub struct TilePlants {
    pub coordinates: TileCoordinates,
    pub base: f64,
    /// Tall plants first, cell after cell, then the low ones.
    pub instances: Vec<PlantInstance>,
    /// Rows from north to south.
    pub cells: Vec<PlantCell>,
    /// Nothing far from the tracks.
    pub grass: Option<Arc<TileGrass>>,
}

/// Plants of an area that are laid out together.
struct PlantGroup {
    /// Index of the species, and its share.
    mix: Vec<(usize, f64)>,
    plants_per_hectare: f64,
    row_spacing: Option<f64>,
}

pub(super) struct PlantedArea {
    origin: Arc<VegetationArea>,
    id: i64,
    /// Otherwise, drawn by hand.
    is_imported: bool,
    outline: Vec<DVec2>,
    /// Edges of the outline and of its holes that touch each band, from `low.y`.
    bands: Vec<Vec<(DVec2, DVec2)>>,
    band_height: f64,
    low: DVec2,
    high: DVec2,
    groups: Vec<PlantGroup>,
    /// Left by its plants.
    pub(super) grass_share: f64,
}

/// Knows the areas and the obstacles of a route.
pub struct Planter {
    /// Where an imported area is under another one, the first of the list is planted.
    areas: Arc<[Arc<PlantedArea>]>,
    obstacles: Arc<Obstacles>,
    /// What they clear has no plants and no grass, and their paint changes the grass.
    layers: Arc<TerrainLayers>,
}

/// What a change of the route touches.
pub enum ChangedTiles {
    All,
    Only(BTreeSet<TileCoordinates>),
}

struct Candidate {
    position: DVec2,
    species: usize,
    /// Radians, when it is not free.
    heading: Option<f64>,
    random: RandomValues,
}

impl Planter {
    /// Kinds of plants that do not exist are reported and left out.
    pub fn new(areas: &[Arc<VegetationArea>], obstacles: Obstacles) -> Self {
        Self::with_known_areas(areas, obstacles, &[])
    }

    /// For another version of the same route. The areas that did not change are shared.
    pub fn renewed(&self, areas: &[Arc<VegetationArea>], obstacles: Obstacles) -> Self {
        Self {
            layers: Arc::clone(&self.layers),
            ..Self::with_known_areas(areas, obstacles, &self.areas)
        }
    }

    /// The same plants with other terrain layers. `changed_tiles` does not see them: the tiles that
    /// they change are loaded again.
    pub fn with_layers(&self, layers: Arc<TerrainLayers>) -> Self {
        Self {
            areas: Arc::clone(&self.areas),
            obstacles: Arc::clone(&self.obstacles),
            layers,
        }
    }

    fn with_known_areas(
        areas: &[Arc<VegetationArea>],
        obstacles: Obstacles,
        known_areas: &[Arc<PlantedArea>],
    ) -> Self {
        let known_areas: HashMap<*const VegetationArea, &Arc<PlantedArea>> = known_areas
            .iter()
            .map(|area| (Arc::as_ptr(&area.origin), area))
            .collect();
        let mut planted: Vec<(&Arc<VegetationArea>, Arc<PlantedArea>)> = areas
            .iter()
            .filter_map(|area| {
                let planted = match known_areas.get(&Arc::as_ptr(area)) {
                    Some(known) => Arc::clone(known),
                    None => Arc::new(PlantedArea::new(area)?),
                };
                Some((area, planted))
            })
            .collect();
        // The work of the author, then the priority of the sources, then the smallest.
        planted.sort_by(|(first, first_planted), (second, second_planted)| {
            let order = |area: &VegetationArea| match (&area.source, area.is_edited) {
                (None, _) => (0, Reverse(0)),
                (Some(_), true) => (1, Reverse(area.priority)),
                (Some(_), false) => (2, Reverse(area.priority)),
            };
            let size = |area: &PlantedArea| {
                if area.is_imported {
                    (area.high - area.low).element_product()
                } else {
                    0.0
                }
            };
            order(first)
                .cmp(&order(second))
                .then(size(first_planted).total_cmp(&size(second_planted)))
        });
        Self {
            areas: planted.into_iter().map(|(_, area)| area).collect(),
            obstacles: Arc::new(obstacles),
            layers: Arc::default(),
        }
    }

    /// Without a photo, the grass is spread at random.
    pub fn plant(&self, tile: &DisplayedTile, photo: Option<Arc<GroundPhoto>>) -> TilePlants {
        let corner = tile.coordinates.corner();
        let largest_crown = largest_crown();
        let obstacles = self
            .obstacles
            .near(corner, corner + TILE_SIZE, largest_crown);
        let areas: Vec<Arc<PlantedArea>> = self
            .areas
            .iter()
            .filter(|area| {
                area.high.cmpge(corner).all() && area.low.cmple(corner + TILE_SIZE).all()
            })
            .cloned()
            .collect();

        let known_land = tile
            .land
            .as_deref()
            .and_then(|land| Some((land, land.trees.as_deref()?)));

        // Among all the buildings of a village, a plant only looks at those of its cell.
        let cell_obstacles: Vec<Obstacles> = if areas.is_empty() && known_land.is_none() {
            Vec::new()
        } else {
            (0..PLANT_CELLS_PER_SIDE.pow(2))
                .map(|index| {
                    let column = (index % PLANT_CELLS_PER_SIDE) as f64;
                    let row = (index / PLANT_CELLS_PER_SIDE) as f64;
                    let low = corner + DVec2::new(column, row) * PLANT_CELL_SIZE;
                    obstacles.near(low, low + PLANT_CELL_SIZE, largest_crown)
                })
                .collect()
        };
        let has_low_plants = self.has_low_plants(tile.coordinates);
        let clearing = self
            .layers
            .has_clearing(ClearedKind::Plants)
            .then_some(&*self.layers);

        // At random, unless the trees of the tile are known.
        let is_planted = |area: &PlantedArea, group: &PlantGroup, species: usize| {
            (has_low_plants || !area.is_imported || SPECIES[species].is_tall)
                && (known_land.is_none()
                    || !area.is_imported
                    || group.row_spacing.is_some()
                    || UNSEEN_BY_HEIGHT_MAPS.contains(&SPECIES[species].name))
        };

        let mut plants = Vec::new();
        for (index, area) in areas.iter().enumerate() {
            let low = area.low.max(corner);
            let high = area.high.min(corner + TILE_SIZE);
            // Areas drawn by hand can be mixed on purpose.
            let covering: Vec<&PlantedArea> = areas[..index]
                .iter()
                .filter(|other| {
                    area.is_imported && other.high.cmpge(low).all() && other.low.cmple(high).all()
                })
                .map(Arc::as_ref)
                .collect();
            for (group_index, group) in (0..).zip(&area.groups) {
                if !group
                    .mix
                    .iter()
                    .any(|(species, _)| is_planted(area, group, *species))
                {
                    continue;
                }
                area.candidates(group, group_index, low, high, |candidate| {
                    if is_planted(area, group, candidate.species) {
                        plants.extend(place(
                            candidate,
                            area,
                            &covering,
                            tile,
                            &cell_obstacles,
                            clearing,
                        ));
                    }
                });
            }
        }
        if let Some((land, trees)) = known_land {
            for tree in trees {
                let position = corner + tree.position.as_dvec2();
                let area = areas.iter().find(|area| area.contains(position));
                // What is still planted there already stands for its trees.
                let is_taken = area.is_some_and(|area| {
                    area.groups.iter().any(|group| {
                        group
                            .mix
                            .iter()
                            .any(|(species, _)| is_planted(area, group, *species))
                    })
                });
                if is_taken {
                    continue;
                }
                plants.extend(
                    known_tree(tree, land, area.map(Arc::as_ref), tile)
                        .filter(|plant| has_low_plants || SPECIES[plant.species].is_tall)
                        .and_then(|plant| grow(plant, tile, &cell_obstacles, clearing)),
                );
            }
        }
        let (instances, cells) = sort_into_cells(plants);
        let grass = self.has_grass(tile.coordinates).then(|| {
            let obstacles = self.obstacles.near(corner, corner + TILE_SIZE, TOWN_REACH);
            let layers = Arc::clone(&self.layers);
            Arc::new(TileGrass::new(tile, photo, obstacles, areas, layers))
        });
        TilePlants {
            coordinates: tile.coordinates,
            base: tile.base,
            instances,
            cells,
            grass,
        }
    }
}

impl Planter {
    /// In the imported areas.
    fn has_low_plants(&self, tile: TileCoordinates) -> bool {
        self.obstacles.is_empty() || self.has_track_near(tile, LOW_PLANT_REACH)
    }

    fn has_grass(&self, tile: TileCoordinates) -> bool {
        self.has_track_near(tile, GRASS_CORRIDOR)
    }

    fn has_track_near(&self, tile: TileCoordinates, reach: f64) -> bool {
        let corner = tile.corner();
        self.obstacles
            .has_track_near(corner, corner + TILE_SIZE, reach)
    }

    /// The tiles where `new`, made by `renewed`, can plant something else. With the buildings of both.
    pub fn changed_tiles(
        &self,
        new: &Self,
        buildings: &[Arc<GeneratedBuilding>],
        new_buildings: &[Arc<GeneratedBuilding>],
    ) -> ChangedTiles {
        let (areas, is_same_order) = compare(&self.areas, &new.areas);
        if !is_same_order || self.obstacles.is_empty() != new.obstacles.is_empty() {
            return ChangedTiles::All;
        }
        let mut tiles = BTreeSet::new();
        for area in areas {
            tiles.extend(tiles_around((area.low, area.high), 0.0));
        }
        let reach = Obstacles::reach(largest_crown().max(TOWN_REACH));
        let (buildings, _) = compare(buildings, new_buildings);
        for building in buildings {
            let outline: Vec<DVec2> = building.footprint.iter().copied().map(to_world).collect();
            tiles.extend(tiles_around(bounds(&outline), reach));
        }
        let mut around_tracks = BTreeSet::new();
        for piece in self.obstacles.changed_pieces(&new.obstacles) {
            tiles.extend(tiles_around(piece.bounds(), reach));
            if piece.is_track() {
                around_tracks.extend(tiles_around(piece.bounds(), LOW_PLANT_REACH));
            }
        }
        // Farther away, a track only decides which kinds of plants there are.
        tiles.extend(around_tracks.into_iter().filter(|tile| {
            self.has_low_plants(*tile) != new.has_low_plants(*tile)
                || self.has_grass(*tile) != new.has_grass(*tile)
        }));
        ChangedTiles::Only(tiles)
    }

    /// How much each place of a tile is between houses, for `TileTextures::set_town_shares`.
    pub fn town_shares(&self, tile: TileCoordinates) -> Vec<f32> {
        let corner = tile.corner();
        let obstacles = self.obstacles.near(corner, corner + TILE_SIZE, TOWN_REACH);
        town_shares(corner, &obstacles, TOWN_SIDE - 1, LARGEST_PAVED_BUILDING)
    }
}

impl ChangedTiles {
    pub fn contains(&self, tile: TileCoordinates) -> bool {
        match self {
            Self::All => true,
            Self::Only(tiles) => tiles.contains(&tile),
        }
    }
}

impl TilePlants {
    /// Those seen from kilometres away.
    pub fn tall_only(&self) -> Self {
        let mut cells = self.cells.clone();
        for cell in &mut cells {
            cell.low = 0..0;
        }
        // They come first.
        let tall_count = cells.iter().map(|cell| cell.tall.end).max().unwrap_or(0);
        Self {
            coordinates: self.coordinates,
            base: self.base,
            instances: self.instances[..tall_count as usize].to_vec(),
            cells,
            grass: None,
        }
    }
}

impl PlantInstance {
    /// As x and z from the corner of the tile.
    pub fn position(&self) -> DVec2 {
        let [east, south] = self
            .horizontal
            .map(|steps| (f64::from(steps) + 0.5) / 65536.0 * TILE_SIZE);
        DVec2::new(east, south)
    }

    pub fn scale(&self) -> f32 {
        0.5 + f32::from(self.scale) / 255.0
    }

    fn cell(&self) -> usize {
        let [column, row] = self
            .horizontal
            .map(|steps| usize::from(steps) * PLANT_CELLS_PER_SIDE / 65536);
        row * PLANT_CELLS_PER_SIDE + column
    }
}

impl PlantedArea {
    fn new(area: &Arc<VegetationArea>) -> Option<Self> {
        let outline: Vec<DVec2> = area.outline.iter().copied().map(to_world).collect();
        let (low, high) = bounds(&outline);
        let height = high.y - low.y;
        let band_height = (height / MOST_BANDS).max(BAND_HEIGHT);
        let last_band = (height / band_height) as usize;
        let mut bands = vec![Vec::new(); last_band + 1];
        for ring in std::iter::once(&area.outline).chain(&area.holes) {
            let ring: Vec<DVec2> = ring.iter().copied().map(to_world).collect();
            for (start, end) in edges(&ring) {
                let band_at = |y: f64| (((y - low.y) / band_height) as usize).min(last_band);
                for band in &mut bands[band_at(start.y.min(end.y))..=band_at(start.y.max(end.y))] {
                    band.push((start, end));
                }
            }
        }
        let share = 1.0 / area.plants.len() as f64;
        let density = area.plants_per_hectare.min(MOST_PLANTS_PER_HECTARE);
        let mut groups = Vec::new();
        let mut scattered = Vec::new();
        let mut grass_share: f64 = 1.0;
        for name in &area.plants {
            // A vine alone is still planted in rows.
            let kind_name = if name == "vine" { "vineyard" } else { name };
            let kind = KINDS.iter().find(|kind| kind.name == kind_name);
            if let Some(PlantKind {
                mix,
                row_spacing,
                grass_share: kind_grass_share,
                ..
            }) = kind
            {
                let species = mix.iter().filter_map(|&(species_name, species_share)| {
                    Some((species_index(species_name)?, species_share))
                });
                grass_share = grass_share.min(*kind_grass_share);
                if row_spacing.is_some() {
                    groups.push(PlantGroup {
                        mix: species.collect(),
                        plants_per_hectare: density * share,
                        row_spacing: *row_spacing,
                    });
                } else {
                    scattered.extend(species.map(|(index, part)| (index, part * share)));
                }
            } else if let Some(index) = species_index(name) {
                grass_share = grass_share.min(USUAL_GRASS_SHARE);
                scattered.push((index, share));
            } else {
                log::warn!("vegetation {}: no plant is called {name:?}", area.id.0);
            }
        }
        if !scattered.is_empty() {
            let total: f64 = scattered.iter().map(|(_, part)| part).sum();
            groups.push(PlantGroup {
                mix: scattered,
                plants_per_hectare: density * total,
                row_spacing: None,
            });
        }
        (!groups.is_empty()).then_some(Self {
            origin: Arc::clone(area),
            id: i64::from(area.id.0),
            is_imported: area.source.is_some(),
            outline,
            bands,
            band_height,
            low,
            high,
            groups,
            grass_share,
        })
    }

    pub(super) fn contains(&self, position: DVec2) -> bool {
        if !(position.cmpge(self.low).all() && position.cmple(self.high).all()) {
            return false;
        }
        let band = ((position.y - self.low.y) / self.band_height) as usize;
        is_surrounded(self.bands[band].iter().copied(), position)
    }

    /// Those that can fall in the box, and some around it.
    fn candidates(
        &self,
        group: &PlantGroup,
        group_index: i64,
        low: DVec2,
        high: DVec2,
        mut add: impl FnMut(Candidate),
    ) {
        let random_at =
            |column: i64, row: i64| RandomValues::new(hash([self.id, group_index, column, row]));
        let Some(row_spacing) = group.row_spacing else {
            let spacing = (HECTARE * KEPT_SHARE / group.plants_per_hectare).sqrt();
            let first = (low / spacing).floor();
            let last = (high / spacing).floor();
            for row in first.y as i64..=last.y as i64 {
                for column in first.x as i64..=last.x as i64 {
                    let mut random = random_at(column, row);
                    let shift = DVec2::new(random.draw(), random.draw()) * 0.8 + 0.1;
                    let position = (DVec2::new(column as f64, row as f64) + shift) * spacing;
                    if random.draw() < clumping(position, self.id) {
                        add(Candidate {
                            position,
                            species: group.pick(random.draw()),
                            heading: None,
                            random,
                        });
                    }
                }
            }
            return;
        };

        // Rows follow the longest side of the field.
        let (origin, along) = edges(&self.outline)
            .map(|(start, end)| (start, end - start))
            .max_by(|(_, first), (_, second)| {
                first.length_squared().total_cmp(&second.length_squared())
            })
            .expect("an outline has 3 corners or more");
        let along = along.normalize_or(DVec2::X);
        let middle = self.outline.iter().sum::<DVec2>() / self.outline.len() as f64;
        let across = along.perp() * (middle - origin).dot(along.perp()).signum();
        let step = (HECTARE / (group.plants_per_hectare * row_spacing)).max(SHORTEST_ROW_STEP);
        let corners = [
            low,
            high,
            DVec2::new(low.x, high.y),
            DVec2::new(high.x, low.y),
        ]
        .map(|corner| {
            let offset = corner - origin;
            DVec2::new(offset.dot(along) / step, offset.dot(across) / row_spacing)
        });
        let first = corners
            .into_iter()
            .fold(DVec2::INFINITY, DVec2::min)
            .floor();
        let last = corners
            .into_iter()
            .fold(DVec2::NEG_INFINITY, DVec2::max)
            .floor();
        for row in first.y as i64..=last.y as i64 {
            for column in first.x as i64..=last.x as i64 {
                let mut random = random_at(column, row);
                let shift = DVec2::new(random.draw(), random.draw()) * 0.06 + 0.47;
                let species = group.pick(random.draw());
                let position = origin
                    + along * (column as f64 + shift.x) * step
                    + across * (row as f64 + shift.y) * row_spacing;
                // The model of a trained plant lies along its X axis.
                let heading = (!SPECIES[species].is_tall).then(|| (-along.y).atan2(along.x));
                add(Candidate {
                    position,
                    species,
                    heading,
                    random,
                });
            }
        }
    }
}

impl PlantGroup {
    /// `value` goes from 0 to 1.
    fn pick(&self, value: f64) -> usize {
        let total: f64 = self.mix.iter().map(|(_, share)| share).sum();
        let mut remaining = value * total;
        for &(species, share) in &self.mix {
            remaining -= share;
            if remaining < 0.0 {
                return species;
            }
        }
        self.mix[0].0
    }
}

/// Metres. Of all the plants.
fn largest_crown() -> f64 {
    SPECIES
        .iter()
        .map(|species| species.crown_radius * species.largest_scale)
        .fold(0.0, f64::max)
}

/// The elements that only one of two lists has, and whether the others are in the same order.
fn compare<'a, T>(first: &'a [Arc<T>], second: &'a [Arc<T>]) -> (Vec<&'a Arc<T>>, bool) {
    let pointers =
        |list: &[Arc<T>]| -> HashSet<*const T> { list.iter().map(Arc::as_ptr).collect() };
    let (first_pointers, second_pointers) = (pointers(first), pointers(second));
    let (first_shared, mut changed): (Vec<&Arc<T>>, Vec<&Arc<T>>) = first
        .iter()
        .partition(|element| second_pointers.contains(&Arc::as_ptr(element)));
    let (second_shared, added): (Vec<&Arc<T>>, Vec<&Arc<T>>) = second
        .iter()
        .partition(|element| first_pointers.contains(&Arc::as_ptr(element)));
    changed.extend(added);
    let is_same_order = first_shared.len() == second_shared.len()
        && first_shared
            .iter()
            .zip(&second_shared)
            .all(|(first, second)| Arc::ptr_eq(first, second));
    (changed, is_same_order)
}

/// Those that touch a box, widened by `margin`.
fn tiles_around((low, high): (DVec2, DVec2), margin: f64) -> impl Iterator<Item = TileCoordinates> {
    let first = TileCoordinates::containing(low - margin);
    let last = TileCoordinates::containing(high + margin);
    (first.south..=last.south).flat_map(move |south| {
        (first.east..=last.east).map(move |east| TileCoordinates { east, south })
    })
}

/// Chance for a candidate to grow here: wild plants gather and leave clearings.
fn clumping(position: DVec2, seed: i64) -> f64 {
    let noise =
        smooth_noise(position, 45.0, seed) * 0.65 + smooth_noise(position, 13.0, seed) * 0.35;
    // The same below and above its middle, so that half of the candidates are kept on average.
    let progress = ((noise - 0.2) / 0.6).clamp(0.0, 1.0);
    progress * progress * (3.0 - 2.0 * progress)
}

/// A plant of which only the place remains to be checked.
struct Sapling {
    position: DVec2,
    species: usize,
    /// Among those of the species.
    variant: usize,
    scale: f64,
    /// Metres.
    crown_radius: f64,
    /// Metres of it that walls and platforms see.
    radius_at_walls: f64,
    /// Radians, when it is not free.
    heading: Option<f64>,
    random: RandomValues,
}

/// Nothing when it falls in another tile, out of the area, in one that covers it, or where `grow`
/// refuses it.
fn place(
    candidate: Candidate,
    area: &PlantedArea,
    covering: &[&PlantedArea],
    tile: &DisplayedTile,
    obstacles: &[Obstacles],
    clearing: Option<&TerrainLayers>,
) -> Option<PlantInstance> {
    let Candidate {
        position,
        species: index,
        heading,
        mut random,
    } = candidate;
    if TileCoordinates::containing(position) != tile.coordinates
        || !area.contains(position)
        || covering.iter().any(|other| other.contains(position))
    {
        return None;
    }
    let species = &SPECIES[index];
    let scale =
        species.smallest_scale + (species.largest_scale - species.smallest_scale) * random.draw();
    let sapling = Sapling {
        position,
        species: index,
        variant: (random.draw() * species.variant_count as f64) as usize,
        scale,
        crown_radius: species.crown_radius * scale,
        radius_at_walls: species.crown_radius * scale,
        heading,
        random,
    };
    grow(sapling, tile, obstacles, clearing)
}

/// The model and the size that look the most like a tree of a height map. `area` is the imported one
/// that contains it, if any. Nothing when what was found is not a tree.
fn known_tree(
    tree: &KnownTree,
    land: &TileLand,
    area: Option<&PlantedArea>,
    tile: &DisplayedTile,
) -> Option<Sapling> {
    let from_corner = tree.position.as_dvec2();
    let height = f64::from(tree.height);
    let kind = land.kind_at(from_corner);
    match kind {
        LandKind::Water => return None,
        LandKind::Sealed if height > TALLEST_STREET_TREE => return None,
        LandKind::Vineyard if height < LOWEST_VINEYARD_TREE => return None,
        _ => {}
    }
    let listed = |wanted: LandKind| {
        let (_, mix) = TREES_BY_LAND.iter().find(|(kind, _)| *kind == wanted)?;
        let species = mix
            .iter()
            .filter_map(|&(name, share)| Some((species_index(name)?, share)));
        Some(species.collect::<Vec<_>>())
    };
    let of_area = || {
        let groups = area?.groups.iter();
        Some(groups.flat_map(|group| group.mix.iter().copied()).collect())
    };
    let mix = (kind != LandKind::Unknown)
        .then(|| listed(kind))
        .flatten()
        .or_else(of_area)
        .or_else(|| listed(LandKind::Unknown))?;

    let centimetres = (from_corner * 100.0).round();
    let mut random = RandomValues::new(hash([
        i64::from(tile.coordinates.east),
        i64::from(tile.coordinates.south),
        centimetres.x as i64,
        centimetres.y as i64,
    ]));
    // Index of the species, of its variant, the scale that gives the height, and the share.
    let models: Vec<(usize, usize, f64, f64)> = mix
        .iter()
        .flat_map(|&(index, share)| {
            let heights = SPECIES[index].heights;
            (0..).zip(heights).map(move |(variant, model)| {
                (index, variant, height / model, share / heights.len() as f64)
            })
        })
        .collect();
    let (smallest, largest) = NATURAL_SCALES;
    let distortion = |scale: f64| (scale - scale.clamp(smallest, largest)).abs();
    let fitting: Vec<_> = models
        .iter()
        .filter(|model| (smallest..=largest).contains(&model.2))
        .collect();
    let mut remaining = random.draw() * fitting.iter().map(|model| model.3).sum::<f64>();
    let drawn = fitting.into_iter().find(|model| {
        remaining -= model.3;
        remaining < 0.0
    });
    let &(index, variant, scale, _) = drawn.or_else(|| {
        models
            .iter()
            .min_by(|first, second| distortion(first.2).total_cmp(&distortion(second.2)))
    })?;
    let scale = scale.clamp(0.5, 1.5);
    let crown_radius = SPECIES[index].crown_radius * scale;
    Some(Sapling {
        position: tile.coordinates.corner() + from_corner,
        species: index,
        variant,
        scale,
        crown_radius,
        radius_at_walls: crown_radius.min(WIDEST_KNOWN_CROWN),
        heading: None,
        random,
    })
}

/// Nothing in water, on paved ground, on an obstacle or where `clearing` removes plants. There are
/// obstacles for each cell of the tile.
fn grow(
    sapling: Sapling,
    tile: &DisplayedTile,
    obstacles: &[Obstacles],
    clearing: Option<&TerrainLayers>,
) -> Option<PlantInstance> {
    let Sapling {
        position,
        species: index,
        variant,
        scale,
        crown_radius,
        radius_at_walls,
        heading,
        mut random,
    } = sapling;
    let from_corner = position - tile.coordinates.corner();
    let is_paved = |paving: &Arc<TilePaving>| paving.edge_distance(from_corner) > 0.0;
    if tile.paving.as_ref().is_some_and(is_paved) {
        return None;
    }
    let [column, row] = (from_corner / PLANT_CELL_SIZE)
        .to_array()
        .map(|cell| (cell as usize).min(PLANT_CELLS_PER_SIDE - 1));
    if water_depth(tile, position) > SPECIES[index].deepest_water
        || !obstacles[row * PLANT_CELLS_PER_SIDE + column].is_free(
            position,
            crown_radius,
            radius_at_walls,
        )
        || clearing.is_some_and(|layers| layers.clears(ClearedKind::Plants, position))
    {
        return None;
    }
    let height = tile.height_at(finest_level(tile.intervals), position)? - tile.base;
    let to_byte = |share: f64| (share * 256.0) as u8;
    let variant = first_variant(index) + variant;
    let rank = to_byte(random.draw());
    let turn = heading.map_or_else(|| random.draw(), |angle| (angle / TAU).rem_euclid(1.0));
    Some(PlantInstance {
        horizontal: (from_corner / TILE_SIZE * 65536.0)
            .to_array()
            .map(|steps| steps as u16),
        height: (height * HEIGHT_STEPS).round() as u16,
        variant: variant as u8,
        rank,
        heading: to_byte(turn),
        scale: ((scale - 0.5) * 255.0).round() as u8,
        tint: to_byte(random.draw()),
        padding: 0,
        tile: 0,
    })
}

/// Above the nearest sample of the ground.
pub fn water_depth(tile: &DisplayedTile, position: DVec2) -> f64 {
    if tile.water_depths.is_empty() {
        return 0.0;
    }
    let intervals = tile.intervals as f64;
    let samples = ((position - tile.coordinates.corner()) / TILE_SIZE * intervals)
        .round()
        .clamp(DVec2::ZERO, DVec2::splat(intervals));
    let index = samples.y as usize * (tile.intervals + 1) + samples.x as usize;
    f64::from(tile.water_depths[index])
}

fn is_tall(plant: &PlantInstance) -> bool {
    let mut variant = usize::from(plant.variant);
    SPECIES
        .iter()
        .find(|species| {
            let is_found = variant < species.variant_count;
            variant = variant.wrapping_sub(species.variant_count);
            is_found
        })
        .is_some_and(|species| species.is_tall)
}

fn sort_into_cells(mut plants: Vec<PlantInstance>) -> (Vec<PlantInstance>, Vec<PlantCell>) {
    let key = |plant: &PlantInstance| (!is_tall(plant), plant.cell());
    plants.sort_by_cached_key(|plant| (key(plant), plant.rank, plant.horizontal));
    let mut cells = vec![
        PlantCell {
            tall: 0..0,
            low: 0..0,
            lowest: f32::INFINITY,
            highest: f32::NEG_INFINITY,
        };
        PLANT_CELLS_PER_SIDE.pow(2)
    ];
    let mut first = 0;
    for group in plants.chunk_by(|plant, next| key(plant) == key(next)) {
        let (is_low, cell) = key(&group[0]);
        let range = first..first + group.len() as u32;
        first = range.end;
        let cell = &mut cells[cell];
        for plant in group {
            let height = f32::from(plant.height) / HEIGHT_STEPS as f32;
            cell.lowest = cell.lowest.min(height);
            cell.highest = cell.highest.max(height);
        }
        if is_low {
            cell.low = range;
        } else {
            cell.tall = range;
        }
    }
    (plants, cells)
}
