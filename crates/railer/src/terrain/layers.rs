//! The terrain layers of a scenery, applied to the tiles. Every value only depends on the place in the
//! world, so that two neighbours find exactly the same ones. See `docs/TERRAIN_LAYERS.md`.

use std::collections::BTreeSet;
use std::sync::Arc;

use glam::DVec2;
use railer_sim::format::scenery::{GeneratedBuilding, PlacedObject, SceneryFile};
use railer_sim::format::shared_list::SharedList;
use railer_sim::format::terrain_layers::{
    ClearedKind, EarthMoved, FadeShape, GroundMaterial, HeightChange, TerrainEffect,
    TerrainEffectKind, TerrainLayer, TerrainShape,
};

use super::layer_shapes::{Footprint, Place, Segment};
use super::natural::{NaturalTile, natural_heights};
use super::paving::EDGE_REACH;
use super::{BLOCK_QUADS, FINEST_INTERVALS, TILE_SIZE, TileCoordinates, for_each_row};
use crate::vegetation::{bounds, smooth_noise, to_world};

/// Texels along one side of `TilePaint`.
const PAINT_SIDE: usize = FINEST_INTERVALS;
/// Number of dry grass in the shader of the terrain, the first material that can be painted.
const FIRST_PAINT_MATERIAL: u8 = 3;
/// Samples across the narrowest transition of the heights.
const SAMPLES_PER_TRANSITION: f64 = 4.0;
/// Metres of culling beyond what an effect reaches, against rounding.
const CULLING_SLACK: f64 = 1.0;
/// Metres by which the edge of cleared grass goes in and out.
const GRASS_EDGE: f64 = 1.0;

/// The visible terrain layers of a scenery, ready to be applied. Cheap to share between threads.
#[derive(Default)]
pub struct TerrainLayers {
    /// From the bottom to the top.
    layers: Vec<Layer>,
}

/// SIDE x SIDE texels (SIDE = `FINEST_INTERVALS`, same places as the texels of `TileTextures`), rows
/// from north to south. Each texel: material number of the shader (0 without paint), strength, 255 if
/// it covers roads, and 0.
pub struct TilePaint {
    pub texels: Vec<[u8; 4]>,
}

struct Layer {
    shape: TerrainShape,
    footprint: Footprint,
    /// From the bottom to the top, like the two other lists.
    heights: Vec<HeightEffect>,
    paints: Vec<PaintEffect>,
    clears: Vec<ClearEffect>,
    /// Metres beyond the shape that the effects of each list reach. Nothing for an empty list.
    height_margin: Option<f64>,
    paint_margin: Option<f64>,
    clear_margin: Option<f64>,
}

#[derive(Clone, Copy, PartialEq)]
struct Falloff {
    size: f64,
    fade: f64,
    fade_shape: FadeShape,
    /// From 0 to 1, like the strength.
    unevenness: f64,
    strength: f64,
}

#[derive(PartialEq)]
struct HeightEffect {
    falloff: Falloff,
    change: HeightChange,
    earth: EarthMoved,
    is_over_track: bool,
}

#[derive(PartialEq)]
struct PaintEffect {
    falloff: Falloff,
    material: GroundMaterial,
    covers_roads: bool,
}

#[derive(PartialEq)]
struct ClearEffect {
    size: f64,
    kinds: Vec<ClearedKind>,
}

impl Falloff {
    fn new(effect: &TerrainEffect) -> Self {
        Self {
            size: effect.size,
            fade: effect.fade,
            fade_shape: effect.fade_shape,
            unevenness: f64::from(effect.unevenness_percent) / 100.0,
            strength: f64::from(effect.strength_percent) / 100.0,
        }
    }

    /// Metres by which the unevenness can move the edge.
    fn amplitude(self) -> f64 {
        self.unevenness * self.fade.max(2.0)
    }

    fn margin(self, footprint: &Footprint) -> f64 {
        self.size.abs() * footprint.largest_factor + self.fade + self.amplitude() + CULLING_SLACK
    }

    /// `from_edge` is in metres beyond the size of the effect.
    fn weight(self, from_edge: f64, position: DVec2) -> f64 {
        let amplitude = self.amplitude();
        if from_edge > self.fade + amplitude {
            return 0.0;
        }
        let mut distance = from_edge;
        if amplitude > 0.0 && from_edge + amplitude > 0.0 {
            let noise = smooth_noise(position, 3.0, 1) + smooth_noise(position, 9.0, 2) - 1.0;
            distance += noise * amplitude;
        }
        if distance <= 0.0 {
            return self.strength;
        }
        if distance >= self.fade {
            return 0.0;
        }
        let share = 1.0 - distance / self.fade;
        let share = match self.fade_shape {
            FadeShape::Smooth => share * share * (3.0 - 2.0 * share),
            FadeShape::Straight => share,
        };
        share * self.strength
    }
}

impl Layer {
    fn new(layer: &TerrainLayer) -> Self {
        let footprint = Footprint::new(&layer.shape);
        let (mut heights, mut paints, mut clears) = (Vec::new(), Vec::new(), Vec::new());
        for effect in layer
            .effects
            .iter()
            .rev()
            .filter(|effect| effect.is_enabled)
        {
            let falloff = Falloff::new(effect);
            match &effect.kind {
                TerrainEffectKind::Height {
                    change,
                    earth,
                    over_track,
                } if falloff.strength > 0.0 => {
                    heights.push(HeightEffect {
                        falloff,
                        change: *change,
                        earth: *earth,
                        is_over_track: *over_track,
                    });
                }
                TerrainEffectKind::Paint {
                    material,
                    covers_roads,
                } if falloff.strength > 0.0 => paints.push(PaintEffect {
                    falloff,
                    material: *material,
                    covers_roads: *covers_roads,
                }),
                TerrainEffectKind::Clear { kinds } => clears.push(ClearEffect {
                    size: effect.size,
                    kinds: kinds.clone(),
                }),
                TerrainEffectKind::Height { .. } | TerrainEffectKind::Paint { .. } => {}
            }
        }
        let height_margin = heights
            .iter()
            .map(|effect| effect.falloff.margin(&footprint))
            .reduce(f64::max);
        let paint_margin = paints
            .iter()
            .map(|effect| effect.falloff.margin(&footprint))
            .reduce(f64::max);
        let clear_margin = clears
            .iter()
            // Cut roads know the distance to their edge as far as the paving, beyond `GRASS_EDGE`.
            .map(|effect| effect.size.abs() * footprint.largest_factor + EDGE_REACH + CULLING_SLACK)
            .reduce(f64::max);
        Self {
            shape: layer.shape.clone(),
            footprint,
            heights,
            paints,
            clears,
            height_margin,
            paint_margin,
            clear_margin,
        }
    }

    fn has_heights(&self, are_over_track: bool) -> bool {
        self.heights
            .iter()
            .any(|effect| effect.is_over_track == are_over_track)
    }

    /// Changes the ground of a row, on the samples of `places` that `measure_row` wrote.
    fn shape_row(
        &self,
        are_over_track: bool,
        places: &[Place],
        range: std::ops::Range<usize>,
        start: DVec2,
        spacing: f64,
        ground: &mut [f64],
    ) {
        let effects = self.heights.iter();
        for effect in effects.filter(|effect| effect.is_over_track == are_over_track) {
            for column in range.clone() {
                let place = places[column];
                let position = start + DVec2::new(column as f64 * spacing, 0.0);
                let weight = effect
                    .falloff
                    .weight(place.beyond_edge(effect.falloff.size), position);
                if weight <= 0.0 {
                    continue;
                }
                let height = &mut ground[column];
                let target = match effect.change {
                    HeightChange::RaiseBy { metres } => *height + metres,
                    HeightChange::FlattenAt { height } => height,
                    HeightChange::FollowPath => place.height,
                };
                let change = (target - *height) * weight;
                *height += match effect.earth {
                    EarthMoved::FillAndDig => change,
                    EarthMoved::OnlyFill => change.max(0.0),
                    EarthMoved::OnlyDig => change.min(0.0),
                };
            }
        }
    }
}

impl TerrainLayers {
    pub fn new(scenery: &SceneryFile) -> Self {
        let is_shown = |layer: &&std::sync::Arc<TerrainLayer>| {
            layer.is_visible
                && !scenery
                    .terrain_groups
                    .iter()
                    .any(|group| !group.is_visible && layer.group == Some(group.id))
        };
        Self {
            layers: scenery
                .terrain_layers
                .iter()
                .rev()
                .filter(is_shown)
                .map(|layer| Layer::new(layer))
                .filter(|layer| {
                    !(layer.heights.is_empty()
                        && layer.paints.is_empty()
                        && layer.clears.is_empty())
                })
                .collect(),
        }
    }

    /// Without the track. `position` is x and z in the world. `natural` is the imported height there.
    pub fn height_at(&self, position: DVec2, natural: f64) -> f64 {
        let ground = self.shaped_height(position, natural, false);
        self.shaped_height(position, ground, true)
    }

    /// Only with the effects that come before the earthworks of the track, or after them.
    pub(super) fn shaped_height(&self, position: DVec2, natural: f64, are_over_track: bool) -> f64 {
        let mut ground = [natural];
        let mut places = [Place::FAR];
        let mut crossings = Vec::new();
        for layer in &self.layers {
            let Some(margin) = layer
                .height_margin
                .filter(|_| layer.has_heights(are_over_track))
            else {
                continue;
            };
            let footprint = &layer.footprint;
            let range = footprint.measure_row(
                &footprint.segments,
                position,
                1.0,
                margin,
                &mut places,
                &mut crossings,
            );
            layer.shape_row(are_over_track, &places, range, position, 1.0, &mut ground);
        }
        ground[0]
    }

    /// The layers that reach this tile, with what is needed to measure them there.
    fn reaching(
        &self,
        coordinates: TileCoordinates,
        margin: impl Fn(&Layer) -> Option<f64>,
    ) -> Vec<(&Layer, f64, Vec<Segment>)> {
        self.layers
            .iter()
            .filter_map(|layer| {
                let margin = margin(layer)?;
                layer.footprint.touches(coordinates, margin).then(|| {
                    let segments = layer.footprint.segments_near(coordinates, margin);
                    (layer, margin, segments)
                })
            })
            .collect()
    }

    /// Changes the natural tile, with more samples if an edge needs them. What goes over the track is
    /// left for `DisplayedTile::new`.
    pub fn apply(&self, coordinates: TileCoordinates, tile: &mut NaturalTile) {
        let intervals = self.intervals_of(coordinates, tile.intervals);
        if intervals != tile.intervals {
            refine(tile, intervals);
        }
        self.shape_grid(coordinates, intervals, &mut tile.heights, false);
    }

    /// Whether the heights of the tile change, over the track or not.
    pub(super) fn reshapes(&self, coordinates: TileCoordinates) -> bool {
        self.layers.iter().any(|layer| {
            layer
                .height_margin
                .is_some_and(|margin| layer.footprint.touches(coordinates, margin))
        })
    }

    /// Whether `shape_grid` has something to do over the track.
    pub(super) fn is_over_track(&self, coordinates: TileCoordinates) -> bool {
        self.layers.iter().any(|layer| {
            layer.has_heights(true)
                && layer
                    .height_margin
                    .is_some_and(|margin| layer.footprint.touches(coordinates, margin))
        })
    }

    /// `heights` are those of a whole tile, rows from north to south.
    pub(super) fn shape_grid(
        &self,
        coordinates: TileCoordinates,
        intervals: usize,
        heights: &mut [f32],
        are_over_track: bool,
    ) {
        let reaching = self.reaching(coordinates, |layer| {
            layer
                .height_margin
                .filter(|_| layer.has_heights(are_over_track))
        });
        if reaching.is_empty() {
            return;
        }
        let row_length = intervals + 1;
        let spacing = TILE_SIZE / intervals as f64;
        let corner = coordinates.corner();
        for_each_row(heights, row_length, |rows| {
            let mut places = vec![Place::FAR; row_length];
            let mut crossings = Vec::new();
            let mut ground = vec![0.0; row_length];
            for (row, heights) in rows {
                let start = corner + DVec2::new(0.0, row as f64 * spacing);
                for (ground, height) in ground.iter_mut().zip(heights.iter()) {
                    *ground = f64::from(*height);
                }
                for (layer, margin, segments) in &reaching {
                    let range = layer.footprint.measure_row(
                        segments,
                        start,
                        spacing,
                        *margin,
                        &mut places,
                        &mut crossings,
                    );
                    layer.shape_row(are_over_track, &places, range, start, spacing, &mut ground);
                }
                for (height, ground) in heights.iter_mut().zip(&ground) {
                    *height = *ground as f32;
                }
            }
        });
    }

    /// Intervals of this tile once the layers are applied.
    pub fn intervals_of(&self, coordinates: TileCoordinates, natural_intervals: usize) -> usize {
        let narrowest = self
            .layers
            .iter()
            .filter(|layer| {
                layer
                    .height_margin
                    .is_some_and(|margin| layer.footprint.touches(coordinates, margin))
            })
            .flat_map(|layer| {
                layer.heights.iter().map(|effect| {
                    let width = if layer.footprint.is_path() {
                        effect.falloff.size * layer.footprint.smallest_factor * 2.0
                    } else {
                        f64::INFINITY
                    };
                    effect.falloff.fade.min(width)
                })
            })
            .fold(f64::INFINITY, f64::min);
        // A hard edge asks for an infinity of samples.
        let needed = (SAMPLES_PER_TRANSITION * TILE_SIZE / narrowest)
            .ceil()
            .min(FINEST_INTERVALS as f64) as usize;
        natural_intervals.max(needed.next_power_of_two())
    }

    /// Tiles whose ground (heights) differs between the two versions.
    pub fn reshaped_tiles(&self, other: &Self) -> BTreeSet<TileCoordinates> {
        let mut tiles = BTreeSet::new();
        let shaping = |layer: &&Layer| layer.height_margin.is_some();
        let old: Vec<&Layer> = self.layers.iter().filter(shaping).collect();
        let new: Vec<&Layer> = other.layers.iter().filter(shaping).collect();
        for layer in unmatched(&old, &new, |first, second| {
            first.shape == second.shape && first.heights == second.heights
        }) {
            if let Some(margin) = layer.height_margin {
                layer.footprint.add_tiles(margin, &mut tiles);
            }
        }
        // The neighbours of a tile whose detail changes join its edges differently.
        let neighbours: Vec<TileCoordinates> = tiles
            .iter()
            .filter(|&&tile| {
                self.intervals_of(tile, BLOCK_QUADS) != other.intervals_of(tile, BLOCK_QUADS)
            })
            .flat_map(|tile| tile.direct_neighbours())
            .collect();
        tiles.extend(neighbours);
        tiles
    }

    /// Tiles whose paint or cleared places differ between the two versions.
    pub fn repainted_tiles(&self, other: &Self) -> BTreeSet<TileCoordinates> {
        let covering =
            |layer: &&Layer| layer.paint_margin.is_some() || layer.clear_margin.is_some();
        let old: Vec<&Layer> = self.layers.iter().filter(covering).collect();
        let new: Vec<&Layer> = other.layers.iter().filter(covering).collect();
        let mut tiles = BTreeSet::new();
        for layer in unmatched(&old, &new, |first, second| {
            first.shape == second.shape
                && first.paints == second.paints
                && first.clears == second.clears
        }) {
            for margin in [layer.paint_margin, layer.clear_margin]
                .into_iter()
                .flatten()
            {
                layer.footprint.add_tiles(margin, &mut tiles);
            }
        }
        tiles
    }

    /// Whether a clear effect of this kind covers the place.
    pub fn clears(&self, kind: ClearedKind, position: DVec2) -> bool {
        let edge = if kind == ClearedKind::Grass {
            (smooth_noise(position, 2.0, 3) * 2.0 - 1.0) * GRASS_EDGE
        } else {
            0.0
        };
        let mut places = [Place::FAR];
        let mut crossings = Vec::new();
        self.layers.iter().any(|layer| {
            let Some(margin) = layer.clear_margin else {
                return false;
            };
            let mut effects = layer
                .clears
                .iter()
                .filter(|effect| effect.kinds.contains(&kind))
                .peekable();
            if effects.peek().is_none() {
                return false;
            }
            let footprint = &layer.footprint;
            let range = footprint.measure_row(
                &footprint.segments,
                position,
                1.0,
                margin,
                &mut places,
                &mut crossings,
            );
            !range.is_empty()
                && effects.any(|effect| places[0].beyond_edge(effect.size) + edge <= 0.0)
        })
    }

    pub fn has_clearing(&self, kind: ClearedKind) -> bool {
        self.layers
            .iter()
            .flat_map(|layer| &layer.clears)
            .any(|effect| effect.kinds.contains(&kind))
    }

    /// Those whose middle, that of the box around the footprint, is not cleared.
    pub fn shown_buildings(
        &self,
        buildings: &SharedList<GeneratedBuilding>,
    ) -> SharedList<GeneratedBuilding> {
        if !self.has_clearing(ClearedKind::Buildings) {
            return buildings.clone();
        }
        let is_shown = |building: &&Arc<GeneratedBuilding>| {
            let corners: Vec<DVec2> = building.footprint.iter().copied().map(to_world).collect();
            let (low, high) = bounds(&corners);
            !self.clears(ClearedKind::Buildings, (low + high) / 2.0)
        };
        let shown: Vec<_> = buildings.iter().filter(is_shown).cloned().collect();
        shown.into()
    }

    pub fn shows_object(&self, object: &PlacedObject) -> bool {
        object.is_always_shown || !self.clears(ClearedKind::Objects, to_world(object.position))
    }

    /// The scenery without the buildings and objects that are cleared.
    pub fn shown_scenery(&self, scenery: &SceneryFile) -> SceneryFile {
        let mut shown = scenery.clone();
        shown.buildings = self.shown_buildings(&scenery.buildings);
        shown.objects.retain(|object| self.shows_object(object));
        shown
    }

    /// For each of the `side` x `side` texels of a tile, rows from north to south, the metres to the
    /// places cleared of this kind, negative inside, up to `EDGE_REACH`. Nothing when none is near.
    pub(super) fn cleared_distances(
        &self,
        kind: ClearedKind,
        coordinates: TileCoordinates,
        side: usize,
    ) -> Option<Vec<f64>> {
        let is_of_kind = |effect: &&ClearEffect| effect.kinds.contains(&kind);
        let reaching = self.reaching(coordinates, |layer| {
            layer
                .clear_margin
                .filter(|_| layer.clears.iter().any(|effect| is_of_kind(&effect)))
        });
        if reaching.is_empty() {
            return None;
        }
        let spacing = TILE_SIZE / side as f64;
        let corner = coordinates.corner();
        let mut distances = vec![EDGE_REACH; side * side];
        for_each_row(&mut distances, side, |rows| {
            let mut places = vec![Place::FAR; side];
            let mut crossings = Vec::new();
            for (row, distances) in rows {
                let start = corner + DVec2::new(0.5, row as f64 + 0.5) * spacing;
                for (layer, margin, segments) in &reaching {
                    let range = layer.footprint.measure_row(
                        segments,
                        start,
                        spacing,
                        *margin,
                        &mut places,
                        &mut crossings,
                    );
                    for effect in layer.clears.iter().filter(is_of_kind) {
                        for column in range.clone() {
                            let distance = places[column].beyond_edge(effect.size);
                            distances[column] = distances[column].min(distance);
                        }
                    }
                }
            }
        });
        Some(distances)
    }

    /// What paints this tile, from the bottom to the top. Nothing when no paint touches it.
    ///
    /// A texel holds one material: the one that shows the most. Its strength is that of all the paints
    /// together, so that a material that fades over another one does not let the ground show between
    /// them.
    pub fn paint_of_tile(&self, coordinates: TileCoordinates) -> Option<TilePaint> {
        let reaching = self.reaching(coordinates, |layer| layer.paint_margin);
        if reaching.is_empty() {
            return None;
        }
        let spacing = TILE_SIZE / PAINT_SIDE as f64;
        let corner = coordinates.corner();
        let mut texels = vec![[0_u8; 4]; PAINT_SIDE * PAINT_SIDE];
        for_each_row(&mut texels, PAINT_SIDE, |rows| {
            let mut places = vec![Place::FAR; PAINT_SIDE];
            let mut crossings = Vec::new();
            for (row, texels) in rows {
                let start = corner + DVec2::new(0.5, row as f64 + 0.5) * spacing;
                for (layer, margin, segments) in &reaching {
                    let range = layer.footprint.measure_row(
                        segments,
                        start,
                        spacing,
                        *margin,
                        &mut places,
                        &mut crossings,
                    );
                    for effect in &layer.paints {
                        for column in range.clone() {
                            let position = start + DVec2::new(column as f64 * spacing, 0.0);
                            let from_edge = places[column].beyond_edge(effect.falloff.size);
                            paint(
                                &mut texels[column],
                                effect,
                                effect.falloff.weight(from_edge, position),
                            );
                        }
                    }
                }
            }
        });
        texels
            .iter()
            .any(|texel| texel[1] > 0)
            .then_some(TilePaint { texels })
    }
}

fn paint(texel: &mut [u8; 4], effect: &PaintEffect, weight: f64) {
    let older = f64::from(texel[1]) / 255.0 * (1.0 - weight);
    let strength = ((weight + older) * 255.0).round() as u8;
    if weight <= 0.0 || strength == 0 {
        return;
    }
    if weight >= older {
        texel[0] = FIRST_PAINT_MATERIAL + effect.material as u8;
        texel[2] = if effect.covers_roads { 255 } else { 0 };
    }
    texel[1] = strength;
}

/// Interpolates the heights, and gives each new sample the water of the nearest old one.
fn refine(tile: &mut NaturalTile, intervals: usize) {
    let heights = natural_heights(tile, intervals).into_owned();
    if let Some(water) = &mut tile.water {
        let ratio = intervals / tile.intervals;
        let old_row_length = tile.intervals + 1;
        let nearest = |index: usize| (index + ratio / 2) / ratio;
        let samples: Vec<usize> = (0..=intervals)
            .flat_map(|row| {
                (0..=intervals).map(move |column| nearest(row) * old_row_length + nearest(column))
            })
            .collect();
        water.bodies = samples.iter().map(|&sample| water.bodies[sample]).collect();
        if !water.shares.is_empty() {
            water.shares = samples.iter().map(|&sample| water.shares[sample]).collect();
        }
    }
    tile.heights = heights;
    tile.intervals = intervals;
}

/// The layers of both versions that are not in their longest common sequence: the changed, added,
/// removed and moved ones. Two layers that are in it keep their order, so nothing changes where only
/// they are.
fn unmatched<'a>(
    old: &[&'a Layer],
    new: &[&'a Layer],
    is_same: impl Fn(&Layer, &Layer) -> bool,
) -> Vec<&'a Layer> {
    let width = new.len() + 1;
    // Length of the longest common sequence of what follows each pair of places.
    let mut lengths = vec![0_u32; (old.len() + 1) * width];
    for first in (0..old.len()).rev() {
        for second in (0..new.len()).rev() {
            lengths[first * width + second] = if is_same(old[first], new[second]) {
                lengths[(first + 1) * width + second + 1] + 1
            } else {
                lengths[(first + 1) * width + second].max(lengths[first * width + second + 1])
            };
        }
    }
    let (mut first, mut second) = (0, 0);
    let mut others = Vec::new();
    while first < old.len() && second < new.len() {
        if is_same(old[first], new[second]) {
            first += 1;
            second += 1;
        } else if lengths[(first + 1) * width + second] >= lengths[first * width + second + 1] {
            others.push(old[first]);
            first += 1;
        } else {
            others.push(new[second]);
            second += 1;
        }
    }
    others.extend(&old[first..]);
    others.extend(&new[second..]);
    others
}
