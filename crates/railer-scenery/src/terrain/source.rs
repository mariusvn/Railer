//! Loads the terrain of a route, one tile at a time.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use glam::DVec2;
use railer_sim::format::roads::RoadsFile;
use railer_sim::format::track::SegmentId;

use super::displayed::DisplayedTile;
use super::files::TerrainFolder;
use super::ground_track::{GroundTrack, Piece};
use super::layers::{TerrainLayers, TilePaint};
use super::natural::NaturalTile;
use super::paving::{GroundSurface, PavedArea, PavedSource, Paving, Road};
use super::shore::{Neighbour, WaterAround};
use super::textures::TileTextures;
use super::{BLOCK_QUADS, FINEST_INTERVALS, TILE_SIZE, TileCoordinates};
use crate::track_mesh::BALLAST_FOOT;

/// Tiles around the track of a route without terrain, enough for their edge to be lost in the haze.
const FLAT_GROUND_MARGIN: i32 = 15;
/// Metres between the platform and the natural ground beyond which something is probably wrong: a
/// forgotten bridge, or a wrong altitude.
const LARGEST_EARTHWORK: f64 = 8.0;
/// Metres from a tile within which a tunnel opening can still cut one of its levels of detail.
const OPENING_REACH: f64 = 130.0;
/// The source of the paving that holds the roads written by hand.
const ROADS_SOURCE: &str = "roads.ron";

pub struct TerrainSource {
    folder: TerrainFolder,
    /// With the number of intervals of the natural terrain.
    tiles: BTreeMap<TileCoordinates, usize>,
    /// The route has no terrain yet: the ground is flat, just below the ballast at height 0.
    is_flat: bool,
    paving: Paving,
}

/// Ready for the graphics card.
pub struct LoadedTile {
    pub displayed: DisplayedTile,
    pub textures: TileTextures,
    pub earthworks: Vec<LargeEarthwork>,
    /// Only for the detailed versions of the tiles that the terrain layers paint.
    pub paint: Option<Arc<TilePaint>>,
    /// Before the terrain layers and the track. Nothing for a route without terrain.
    pub natural: Option<Box<NaturalTile>>,
}

/// A stretch of track that is suspiciously far from the natural ground.
#[derive(Clone, Copy, Debug)]
pub struct LargeEarthwork {
    pub segment: SegmentId,
    pub start_distance: f64,
    pub end_distance: f64,
    /// Metres from the natural ground to the platform, where it is the largest. Positive on an
    /// embankment.
    pub height: f64,
}

impl TerrainSource {
    /// `directory` is `content-packs/routes/<route>/terrain`. It does not have to exist.
    pub fn open(directory: PathBuf, track: &GroundTrack) -> anyhow::Result<Self> {
        let folder = TerrainFolder { path: directory };
        let mut tiles = folder.list()?;
        let is_flat = tiles.is_empty();
        if is_flat && let Some((low, high)) = track.bounds() {
            let first = TileCoordinates::containing(low);
            let last = TileCoordinates::containing(high);
            for south in first.south - FLAT_GROUND_MARGIN..=last.south + FLAT_GROUND_MARGIN {
                for east in first.east - FLAT_GROUND_MARGIN..=last.east + FLAT_GROUND_MARGIN {
                    tiles.insert(TileCoordinates { east, south }, BLOCK_QUADS);
                }
            }
        }
        // A route stays usable without its roads.
        let paving = folder.read_paving().unwrap_or_else(|error| {
            log::error!("the ground has no road: {error:#}");
            Paving::default()
        });
        Ok(Self {
            folder,
            tiles,
            is_flat,
            paving,
        })
    }

    /// Paves the ground under structures and around them, from their outlines as x and z in the world.
    /// The ballast and the imported areas stay over it.
    pub fn pave_structures(&mut self, outlines: impl IntoIterator<Item = Vec<DVec2>>) {
        self.paving.structures = outlines
            .into_iter()
            .map(|outline| PavedArea {
                surface: GroundSurface::OldAsphalt,
                rings: vec![outline],
            })
            .collect();
    }

    /// Adds the roads written by hand to the ground, over those of the same file added before. A flat
    /// route shows them too.
    pub fn add_roads(&mut self, roads: &RoadsFile) {
        self.paving
            .set_source(ROADS_SOURCE.to_owned(), PavedSource::from(roads));
    }

    /// Every road of every source.
    pub fn roads(&self) -> impl Iterator<Item = &Road> {
        self.paving.roads()
    }

    /// Every paved area of every source, those around the placed stations aside.
    pub fn paved_areas(&self) -> impl Iterator<Item = &PavedArea> {
        self.paving.areas()
    }

    /// Whether the tiles depend on where the track is.
    pub fn is_flat(&self) -> bool {
        self.is_flat
    }

    pub fn tiles(&self) -> impl Iterator<Item = TileCoordinates> {
        self.tiles.keys().copied()
    }

    /// Reads the tile, applies the terrain layers and the track to it, and prepares its textures.
    /// Works on any thread.
    pub fn load(
        &self,
        coordinates: TileCoordinates,
        track: &GroundTrack,
        layers: &TerrainLayers,
    ) -> anyhow::Result<LoadedTile> {
        let mut natural = if self.is_flat {
            NaturalTile::flat(BALLAST_FOOT.y as f32)
        } else {
            self.folder.read_natural(coordinates)?
        };
        let water = if self.is_flat {
            None
        } else {
            self.water_around(coordinates, &natural)?
                .map(|water| water.smooth_shores(&mut natural))
        };
        let untouched = (!self.is_flat && layers.reshapes(coordinates)).then(|| natural.clone());
        layers.apply(coordinates, &mut natural);
        let near_runs = track.runs_near(coordinates);
        let neighbour_intervals = coordinates.direct_neighbours().map(|neighbour| {
            let intervals = *self.tiles.get(&neighbour)?;
            Some(if track.is_near(neighbour) {
                FINEST_INTERVALS
            } else {
                layers.intervals_of(neighbour, intervals)
            })
        });
        let mut displayed = DisplayedTile::new(
            coordinates,
            &natural,
            water,
            &near_runs,
            track.slopes,
            layers,
            neighbour_intervals,
        );
        displayed.openings = track
            .openings()
            .iter()
            .filter(|opening| {
                let center = coordinates.corner() + TILE_SIZE / 2.0;
                let distance = (opening.position - center).abs().max_element();
                distance < TILE_SIZE / 2.0 + OPENING_REACH
            })
            .copied()
            .collect();
        if displayed.intervals == FINEST_INTERVALS {
            displayed.paving = self.paving.of_tile(coordinates, layers).map(Arc::new);
        }
        // A tile stays usable without its maps.
        displayed.land = self
            .folder
            .read_land(coordinates)
            .unwrap_or_else(|error| {
                log::error!("the photo replaces the land cover: {error:#}");
                None
            })
            .map(Arc::new);
        let earthworks = if self.is_flat {
            Vec::new()
        } else {
            large_earthworks(coordinates, &natural, &near_runs)
        };
        let image = self.folder.read_image(coordinates)?;
        let textures = TileTextures::new(&displayed, &near_runs, image);
        Ok(LoadedTile {
            displayed,
            textures,
            earthworks,
            paint: layers.paint_of_tile(coordinates).map(Arc::new),
            natural: (!self.is_flat).then(|| Box::new(untouched.unwrap_or(natural))),
        })
    }

    /// Nothing when there is no water in the tile and beside it.
    fn water_around(
        &self,
        coordinates: TileCoordinates,
        natural: &NaturalTile,
    ) -> anyhow::Result<Option<WaterAround>> {
        WaterAround::new(natural, |east, south| {
            let neighbour = TileCoordinates {
                east: coordinates.east + east,
                south: coordinates.south + south,
            };
            if self.tiles.get(&neighbour) != Some(&natural.intervals) {
                return Ok(Neighbour::Unknown);
            }
            let water = self.folder.read_water(neighbour)?;
            Ok(water.map_or(Neighbour::Dry, Neighbour::Wet))
        })
    }
}

fn large_earthworks(
    coordinates: TileCoordinates,
    natural: &NaturalTile,
    near_runs: &[Vec<Piece>],
) -> Vec<LargeEarthwork> {
    let mut earthworks: Vec<LargeEarthwork> = Vec::new();
    for piece in near_runs.iter().flatten() {
        let (position, platform_height) = piece.start();
        if TileCoordinates::containing(position) != coordinates {
            continue;
        }
        let height = platform_height - natural.surface_at(position - coordinates.corner());
        if height.abs() < LARGEST_EARTHWORK {
            continue;
        }
        match earthworks.last_mut() {
            Some(last)
                if last.segment == piece.segment && last.end_distance == piece.start_distance =>
            {
                last.end_distance = piece.end_distance;
                if height.abs() > last.height.abs() {
                    last.height = height;
                }
            }
            _ => earthworks.push(LargeEarthwork {
                segment: piece.segment,
                start_distance: piece.start_distance,
                end_distance: piece.end_distance,
                height,
            }),
        }
    }
    earthworks
}
