//! Imported data, shown over the route. It is never changed by an edit, and never saved with it.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::DVec2;
use railer_import::{
    Area, ElevationContent, ElevationGrid, ImportedFeatures, KilometreReference, Source, SourceKind,
};
use railer_sim::format::route::SourceCredit;
use railer_sim::format::scenery::SceneryFile;

use super::has_same_terrain_layers;
use super::saved_ground::SavedGround;
use super::survey::nearest_on_line;
use railer_scenery::terrain::{GroundTrack, TerrainLayers, TileCoordinates, TrackGround};

use super::elements::{SCENERY_LAYER, SIGNS_LAYER, TERRAIN_LAYERS_LAYER, TRACK_LAYER};

/// Layers of the route itself, above those of the sources.
pub const ROUTE_LAYERS: [&str; 6] = [
    TRACK_LAYER,
    "terrain",
    SCENERY_LAYER,
    SIGNS_LAYER,
    "kilometre_points",
    TERRAIN_LAYERS_LAYER,
];

/// The grids of the bare ground on each tile, in the order in which they are asked for a height.
type GroundTiles = BTreeMap<TileCoordinates, Vec<(Arc<Layer>, usize)>>;

/// Metres between the places where kilometre points are computed. They are interpolated between.
const KILOMETRE_STEP: f64 = 100.0;
/// Further from the line, a place has no kilometre point.
const LARGEST_KILOMETRE_OFFSET: f64 = 100.0;
/// Lines that share a station are this close. The longest one then gives the kilometre points.
const SAME_PLATFORM_OFFSET: f64 = 40.0;

pub struct Layer {
    pub source: Source,
    pub data: LayerData,
}

pub enum LayerData {
    Features(Box<ImportedFeatures>),
    Elevation(Vec<ElevationGrid>),
    /// Drawn with the terrain, from the files written during the import.
    Images(Vec<TileCoordinates>),
    /// The number of tiles with a land cover map, written like the images.
    LandCover(usize),
    /// Heights above the ground: only the trees they show are kept, written like the images.
    Trees {
        tile_count: usize,
        tree_count: usize,
    },
}

/// Cloned to work on another thread: the data is shared.
#[derive(Clone, Default)]
pub struct Layers {
    pub area: Option<Area>,
    layers: BTreeMap<String, Arc<Layer>>,
    kilometre_lines: Arc<Vec<KilometreLine>>,
    ground_tiles: Arc<GroundTiles>,
    /// Where these have nothing.
    pub saved_ground: Arc<SavedGround>,
    /// The last of its tiles that `track_revision` counts.
    last_arrival: u64,
    /// Changes of the ground made by the author, applied to every height.
    pub terrain_layers: Arc<TerrainLayers>,
    /// The scenery from which `terrain_layers` was made.
    shaped_by: Arc<SceneryFile>,
    /// Of the track that the 3D view shows, once it is known.
    track_ground: Option<Arc<TrackGround>>,
    /// Changes with `track_ground` and `saved_ground`.
    pub track_revision: u64,
}

struct KilometreLine {
    line: String,
    /// Kilometre points in metres, `KILOMETRE_STEP` apart at most.
    marks: Vec<(f64, DVec2)>,
}

#[derive(Clone, Copy, Debug)]
pub struct KilometrePlace<'a> {
    pub line: &'a str,
    /// In metres.
    pub kilometre_point: f64,
    /// From the line, in metres.
    pub offset: f64,
}

impl Layers {
    pub fn insert(&mut self, layer: Arc<Layer>) {
        self.layers.insert(layer.source.id.clone(), layer);
        self.follow_layers();
    }

    pub fn retain(&mut self, is_kept: impl Fn(&str) -> bool) {
        self.layers.retain(|id, _| is_kept(id));
        self.follow_layers();
    }

    fn follow_layers(&mut self) {
        self.kilometre_lines = Arc::new(kilometre_lines(&self.all_features()));
        self.ground_tiles = Arc::new(ground_tiles(&self.layers));
    }

    pub fn contains(&self, id: &str) -> bool {
        self.layers.contains_key(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Layer)> {
        self.layers
            .iter()
            .map(|(id, layer)| (id.as_str(), layer.as_ref()))
    }

    pub fn features(&self) -> impl Iterator<Item = (&str, &ImportedFeatures)> {
        self.iter().filter_map(|(id, layer)| match &layer.data {
            LayerData::Features(features) => Some((id, features.as_ref())),
            _ => None,
        })
    }

    /// Those of every source that describe the line and its buildings, put together.
    pub fn all_features(&self) -> ImportedFeatures {
        let mut all = ImportedFeatures::default();
        for (_, features) in self.features() {
            all.tracks.extend_from_slice(&features.tracks);
            all.points.extend_from_slice(&features.points);
            all.buildings.extend_from_slice(&features.buildings);
            all.gradients.extend_from_slice(&features.gradients);
            all.curves.extend_from_slice(&features.curves);
            all.line_shapes.extend_from_slice(&features.line_shapes);
        }
        all
    }

    /// The source whose tracks are laid: each one is a real track, not a whole line.
    pub fn track_source(&self) -> Option<(&str, &ImportedFeatures)> {
        self.iter().find_map(|(id, layer)| match &layer.data {
            LayerData::Features(features)
                if layer.source.kind == SourceKind::Overpass && !features.tracks.is_empty() =>
            {
                Some((id, features.as_ref()))
            }
            _ => None,
        })
    }

    /// The most detailed bare ground.
    pub fn ground(&self) -> &[ElevationGrid] {
        finest_ground(&self.layers)
            .map(|(_, grids)| grids)
            .unwrap_or_default()
    }

    /// Returns whether the terrain layers of the scenery changed.
    pub fn follow_terrain_layers(&mut self, scenery: &Arc<SceneryFile>) -> bool {
        if has_same_terrain_layers(&self.shaped_by, scenery) {
            return false;
        }
        self.terrain_layers = Arc::new(TerrainLayers::new(scenery));
        self.shaped_by = Arc::clone(scenery);
        true
    }

    /// The track whose earthworks `shown_ground_height` follows.
    pub fn follow_track(&mut self, track: &Arc<GroundTrack>) {
        let known = self.track_ground.as_ref();
        if known.is_none_or(|known| !Arc::ptr_eq(&known.track, track)) {
            self.track_ground = Some(Arc::new(TrackGround::new(Arc::clone(track))));
            self.track_revision += 1;
        }
    }

    /// Once per frame.
    pub fn follow_saved_ground(&mut self, saved_ground: &Arc<SavedGround>) {
        let last_arrival = saved_ground.last_arrival();
        if !Arc::ptr_eq(&self.saved_ground, saved_ground) || self.last_arrival != last_arrival {
            self.saved_ground = Arc::clone(saved_ground);
            self.last_arrival = last_arrival;
            self.track_revision += 1;
        }
    }

    /// For answers that must not depend on where the camera is.
    pub fn without_saved_ground(&self) -> Self {
        Self {
            saved_ground: Arc::default(),
            ..self.clone()
        }
    }

    /// With the terrain layers and the earthworks of the track, as the 3D view shows it. `None` where
    /// no source has data.
    pub fn shown_ground_height(&self, position: DVec2) -> Option<f64> {
        self.shown_ground_height_with(&self.terrain_layers, position)
    }

    /// The same, if these were the terrain layers.
    pub fn shown_ground_height_with(
        &self,
        terrain_layers: &TerrainLayers,
        position: DVec2,
    ) -> Option<f64> {
        let imported = self.imported_ground_height(position)?;
        let place = DVec2::new(position.x, -position.y);
        Some(match &self.track_ground {
            Some(track) => track.height_at(terrain_layers, place, imported),
            None => terrain_layers.height_at(place, imported),
        })
    }

    /// With the terrain layers, before the track. `None` where no source has data.
    pub fn ground_height(&self, position: DVec2) -> Option<f64> {
        let imported = self.imported_ground_height(position)?;
        let place = DVec2::new(position.x, -position.y);
        Some(self.terrain_layers.height_at(place, imported))
    }

    /// Without the terrain layers. `None` where no source has data and the terrain is not loaded.
    pub fn imported_ground_height(&self, position: DVec2) -> Option<f64> {
        let place = DVec2::new(position.x, -position.y);
        let grids = self.ground_tiles.get(&TileCoordinates::containing(place));
        let mut heights =
            grids
                .into_iter()
                .flatten()
                .filter_map(|(layer, index)| match &layer.data {
                    LayerData::Elevation(grids) => height_in(&grids[*index], position),
                    _ => None,
                });
        heights
            .next()
            .or_else(|| self.saved_ground.height_at(place))
    }

    /// On the nearest line, or on the main one in a station.
    pub fn kilometre_place(&self, position: DVec2) -> Option<KilometrePlace<'_>> {
        self.kilometre_lines
            .iter()
            .filter_map(|line| Some((line.marks.len(), line.place(position)?)))
            .filter(|(_, place)| place.offset <= LARGEST_KILOMETRE_OFFSET)
            .min_by(|(first_length, first), (second_length, second)| {
                let is_beside = |place: &KilometrePlace| place.offset < SAME_PLATFORM_OFFSET;
                if is_beside(first) && is_beside(second) {
                    second_length.cmp(first_length)
                } else {
                    first.offset.total_cmp(&second.offset)
                }
            })
            .map(|(_, place)| place)
    }

    pub fn credits<'a>(&self, sources: impl IntoIterator<Item = &'a str>) -> Vec<SourceCredit> {
        sources
            .into_iter()
            .filter_map(|id| self.layers.get(id))
            .map(|layer| SourceCredit {
                name: layer.source.name.clone(),
                address: layer
                    .source
                    .address
                    .split('?')
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
                licence: layer.source.licence.clone(),
                attribution: layer.source.attribution.clone(),
            })
            .collect()
    }
}

impl KilometreLine {
    fn place(&self, position: DVec2) -> Option<KilometrePlace<'_>> {
        self.marks
            .windows(2)
            .filter_map(|pair| {
                let (start, end) = (pair[0], pair[1]);
                let (offset, along) = nearest_on_line(&[start.1, end.1], position)?;
                let ratio = along / start.1.distance(end.1);
                Some(KilometrePlace {
                    line: &self.line,
                    kilometre_point: start.0 + (end.0 - start.0) * ratio,
                    offset,
                })
            })
            .min_by(|first, second| first.offset.total_cmp(&second.offset))
    }
}

fn kilometre_lines(features: &ImportedFeatures) -> Vec<KilometreLine> {
    let mut lines = Vec::new();
    for shape in &features.line_shapes {
        let reference =
            match KilometreReference::new(shape, &features.known_kilometre_points(shape)) {
                Ok(reference) => reference,
                Err(error) => {
                    log::warn!("kilometre points cannot be placed: {error:#}");
                    continue;
                }
            };
        let (start, end) = (shape.start_kilometre_point, shape.end_kilometre_point);
        let step_count = ((end - start) / KILOMETRE_STEP).ceil() as usize;
        let marks = (0..=step_count)
            .filter_map(|step| {
                let kilometre_point = (start + step as f64 * KILOMETRE_STEP).min(end);
                Some((kilometre_point, reference.position(kilometre_point)?))
            })
            .collect();
        lines.push(KilometreLine {
            line: shape.line.clone(),
            marks,
        });
    }
    lines
}

fn grounds(
    layers: &BTreeMap<String, Arc<Layer>>,
) -> impl Iterator<Item = (&Arc<Layer>, &[ElevationGrid])> {
    layers.values().filter_map(|layer| match &layer.data {
        LayerData::Elevation(grids) if layer.source.elevation == ElevationContent::Ground => {
            Some((layer, grids.as_slice()))
        }
        _ => None,
    })
}

fn finest_ground(layers: &BTreeMap<String, Arc<Layer>>) -> Option<(&Arc<Layer>, &[ElevationGrid])> {
    let spacing =
        |grids: &[ElevationGrid]| grids.first().map_or(f64::INFINITY, |grid| grid.spacing);
    grounds(layers).min_by(|(_, first), (_, second)| spacing(first).total_cmp(&spacing(second)))
}

/// The most detailed source comes first, then all of them for its holes.
fn ground_tiles(layers: &BTreeMap<String, Arc<Layer>>) -> GroundTiles {
    let mut tiles = GroundTiles::new();
    for (layer, grids) in finest_ground(layers).into_iter().chain(grounds(layers)) {
        for (index, grid) in grids.iter().enumerate() {
            let corner = DVec2::new(grid.west, -grid.north);
            let steps = DVec2::new((grid.columns - 1) as f64, (grid.rows - 1) as f64);
            let first = TileCoordinates::containing(corner);
            let last = TileCoordinates::containing(corner + steps * grid.spacing);
            for east in first.east..=last.east {
                for south in first.south..=last.south {
                    let tile = tiles.entry(TileCoordinates { east, south }).or_default();
                    tile.push((Arc::clone(layer), index));
                }
            }
        }
    }
    tiles
}

/// Bilinear. A hole next to the place makes it unknown.
fn height_in(grid: &ElevationGrid, position: DVec2) -> Option<f64> {
    let column = (position.x - grid.west) / grid.spacing;
    let row = (grid.north - position.y) / grid.spacing;
    let is_covered = (0.0..=(grid.columns - 1) as f64).contains(&column)
        && (0.0..=(grid.rows - 1) as f64).contains(&row);
    if !is_covered {
        return None;
    }
    let first_column = (column as usize).min(grid.columns.saturating_sub(2));
    let first_row = (row as usize).min(grid.rows.saturating_sub(2));
    let sample = |row: usize, column: usize| {
        f64::from(grid.heights[(first_row + row) * grid.columns + first_column + column])
    };
    let (across, down) = (column - first_column as f64, row - first_row as f64);
    let upper = sample(0, 0) * (1.0 - across) + sample(0, 1) * across;
    let lower = sample(1, 0) * (1.0 - across) + sample(1, 1) * across;
    let height = upper * (1.0 - down) + lower * down;
    height.is_finite().then_some(height)
}

/// Such as `93 tracks, 41 points`.
pub fn found_text(data: &LayerData) -> String {
    let counts = match data {
        LayerData::Features(features) => vec![
            (features.tracks.len(), "track"),
            (features.points.len(), "point"),
            (features.buildings.len(), "building"),
            (features.water.len(), "body of water"),
            (features.coastlines.len(), "coastline"),
            (features.vegetation.len(), "planted area"),
            (features.roads.len(), "road"),
            (features.paved_areas.len(), "paved area"),
            (features.gradients.len(), "gradient"),
            (features.curves.len(), "curve"),
            (features.line_shapes.len(), "line shape"),
        ],
        LayerData::Elevation(grids) => vec![(grids.len(), "ground tile")],
        LayerData::Images(tiles) => vec![(tiles.len(), "image")],
        LayerData::LandCover(tile_count) => vec![(*tile_count, "land cover tile")],
        LayerData::Trees {
            tile_count,
            tree_count,
        } => vec![(*tile_count, "height tile"), (*tree_count, "tree")],
    };
    let texts: Vec<String> = counts
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, name)| match name {
            _ if count == 1 => format!("1 {name}"),
            "body of water" => format!("{count} bodies of water"),
            _ => format!("{count} {name}s"),
        })
        .collect();
    if texts.is_empty() {
        "Nothing in this area".to_owned()
    } else {
        texts.join(", ")
    }
}

/// A few words for a list, from the message of `railer-import`.
pub fn short_reason(reason: &str) -> String {
    let Some((field, expected)) = reason.split_once(": expected ") else {
        return match reason {
            "expected a point" => "Not a point".to_owned(),
            _ if reason.starts_with("expected positions") => "Incomplete position".to_owned(),
            _ if reason.contains("outline") => "No outline".to_owned(),
            _ => reason.to_owned(),
        };
    };
    // `KilometrePoint` becomes `Kilometre point`.
    let mut name = String::new();
    for character in field.chars() {
        if character.is_uppercase() && !name.is_empty() {
            name.push(' ');
            name.extend(character.to_lowercase());
        } else {
            name.push(character);
        }
    }
    if expected.ends_with("got \"\"") {
        format!("No {}", name.to_lowercase())
    } else if expected.starts_with("a number") {
        format!("{name} is not a number")
    } else {
        format!("{name} not understood")
    }
}
