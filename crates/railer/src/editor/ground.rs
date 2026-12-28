//! The terrain shown in the editor: computed again where the track changes, and after an import.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use glam::{DVec2, DVec3};
use railer_sim::format::scenery::SceneryFile;
use railer_sim::format::track::TrackFile;
use railer_sim::track::Track;

use super::are_same;
use crate::renderer::Renderer;
use crate::terrain::{
    DisplayedTile, EarthworkSlopes, GroundTrack, Terrain, TerrainLoader, TileCoordinates,
};
use crate::vegetation::{GrassField, GroundPhoto, Obstacles, Planter};

/// Uploads are spread over several frames.
const TILES_PER_FRAME: usize = 4;
/// Metres from the viewer up to which tiles get all their details, and beyond which they lose them.
const DETAIL_DISTANCE: f64 = 3000.0;
const FORGOTTEN_DETAIL_DISTANCE: f64 = 4000.0;

#[derive(Default)]
pub struct EditorGround {
    pub terrain: Terrain,
    /// Whether each tile has all its details.
    tiles: BTreeMap<TileCoordinates, bool>,
    loader: Option<TerrainLoader>,
    /// What the terrain follows now.
    followed: Option<(Arc<TrackFile>, f64)>,
    was_importing: bool,
    garden: Option<Garden>,
}

/// The plants of the terrain, for one state of the route.
struct Garden {
    planter: Planter,
    grass_field: GrassField,
    track: Arc<TrackFile>,
    scenery: Arc<SceneryFile>,
    /// Loaded tiles whose plants are out of date.
    waiting: Vec<TileCoordinates>,
}

pub struct FollowedTrack<'a> {
    pub file: &'a Arc<TrackFile>,
    pub track: &'a Track,
    pub slope_degrees: f64,
    pub scenery: &'a Arc<SceneryFile>,
}

impl EditorGround {
    /// `directory` is that of the natural terrain, which an import writes.
    pub fn update(
        &mut self,
        directory: &Path,
        followed: &FollowedTrack<'_>,
        is_importing: bool,
        viewer: DVec3,
        renderer: &mut Renderer,
    ) {
        let is_import_over = self.was_importing && !is_importing;
        self.was_importing = is_importing;
        let is_followed = self.followed.as_ref().is_some_and(|(file, slope)| {
            Arc::ptr_eq(file, followed.file) && *slope == followed.slope_degrees
        });
        let viewer = DVec2::new(viewer.x, viewer.z);
        let started = if self.loader.is_none() || is_import_over {
            renderer.clear_terrain();
            self.terrain = Terrain::default();
            self.tiles.clear();
            TerrainLoader::new(directory.to_owned(), followed.ground_track(), viewer)
                .map(|loader| self.loader = Some(loader))
        } else if let Some(loader) = &mut self.loader
            && !is_followed
        {
            loader.change_track(followed.ground_track(), viewer)
        } else {
            Ok(())
        };
        if let Err(error) = started {
            log::error!("terrain: {error:#}");
        }
        self.followed = Some((Arc::clone(followed.file), followed.slope_degrees));

        let mut garden = match self.garden.take() {
            Some(garden) if garden.is_up_to_date(followed) => garden,
            old => Garden::new(followed, old, &self.terrain, viewer),
        };
        if let Some(loader) = &mut self.loader {
            for mut tile in loader.take_ready(TILES_PER_FRAME) {
                let coordinates = tile.displayed.coordinates;
                let is_detailed = coordinates.distance_to(viewer) < DETAIL_DISTANCE;
                if !is_detailed {
                    tile = tile.distant();
                } else {
                    let shares = garden.planter.town_shares(coordinates);
                    tile.textures.set_town_shares(&shares);
                }
                renderer.upload_terrain_tile(&tile);
                let photo = tile.textures.image.as_ref();
                let photo = photo.map(|image| Arc::new(GroundPhoto::new(image)));
                garden.plant(&tile.displayed, photo, renderer);
                self.terrain.insert(tile.displayed);
                self.tiles.insert(coordinates, is_detailed);
            }
            if !loader.is_loading() {
                let outdated: Vec<TileCoordinates> = self
                    .tiles
                    .iter()
                    .filter(|(tile, is_detailed)| {
                        let distance = tile.distance_to(viewer);
                        if **is_detailed {
                            distance > FORGOTTEN_DETAIL_DISTANCE
                        } else {
                            distance < DETAIL_DISTANCE
                        }
                    })
                    .map(|(tile, _)| *tile)
                    .collect();
                if !outdated.is_empty() {
                    // Not asked for again if it fails.
                    for tile in &outdated {
                        self.tiles
                            .entry(*tile)
                            .and_modify(|detail| *detail = !*detail);
                    }
                    loader.request(outdated, viewer);
                }
            }
        }
        for _ in 0..TILES_PER_FRAME {
            let Some(tile) = garden.waiting.pop() else {
                break;
            };
            if let Some(tile) = self.terrain.tile(tile) {
                let photo = garden.grass_field.photo(tile.coordinates);
                garden.plant(tile, photo, renderer);
            }
        }
        self.garden = Some(garden);
    }

    pub fn grass(&self) -> Option<(&Terrain, &GrassField)> {
        let garden = self.garden.as_ref()?;
        Some((&self.terrain, &garden.grass_field))
    }

    pub fn is_loading(&self) -> bool {
        self.loader.as_ref().is_some_and(TerrainLoader::is_loading)
    }

    /// Loading, or planting what is loaded.
    pub fn is_busy(&self) -> bool {
        let is_planting = |garden: &Garden| !garden.waiting.is_empty();
        self.is_loading() || self.garden.as_ref().is_some_and(is_planting)
    }
}

impl Garden {
    fn new(
        followed: &FollowedTrack<'_>,
        old: Option<Self>,
        terrain: &Terrain,
        viewer: DVec2,
    ) -> Self {
        let planter = Planter::new(
            &followed.scenery.vegetation,
            Obstacles::new(followed.file, followed.track, followed.scenery),
        );
        // The tiles keep their grass until they are planted again.
        let grass_field = old.map(|old| old.grass_field).unwrap_or_default();
        let mut waiting: Vec<TileCoordinates> = terrain.loaded_tiles().collect();
        // The nearest is taken first, from the end.
        waiting.sort_by(|first, second| {
            let distance = |tile: &TileCoordinates| tile.corner().distance_squared(viewer);
            distance(second).total_cmp(&distance(first))
        });
        Self {
            planter,
            grass_field,
            track: Arc::clone(followed.file),
            scenery: Arc::clone(followed.scenery),
            waiting,
        }
    }

    fn is_up_to_date(&self, followed: &FollowedTrack<'_>) -> bool {
        Arc::ptr_eq(&self.track, followed.file)
            && (Arc::ptr_eq(&self.scenery, followed.scenery)
                || (are_same(&self.scenery.vegetation, &followed.scenery.vegetation)
                    && are_same(&self.scenery.buildings, &followed.scenery.buildings)))
    }

    fn plant(
        &mut self,
        tile: &DisplayedTile,
        photo: Option<Arc<GroundPhoto>>,
        renderer: &mut Renderer,
    ) {
        let mut plants = self.planter.plant(tile, photo);
        self.grass_field
            .insert(plants.coordinates, plants.grass.take());
        renderer.upload_tile_plants(plants);
    }
}

impl FollowedTrack<'_> {
    fn ground_track(&self) -> GroundTrack {
        let slope = self.slope_degrees.to_radians().tan();
        GroundTrack::new(
            self.file,
            self.track,
            EarthworkSlopes {
                cutting: slope,
                embankment: slope,
            },
        )
    }
}
