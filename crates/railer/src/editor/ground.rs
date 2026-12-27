//! The terrain shown in the editor: computed again where the track changes, and after an import.

use std::path::Path;
use std::sync::Arc;

use glam::{DVec2, DVec3};
use railer_sim::format::track::TrackFile;
use railer_sim::track::Track;

use crate::renderer::Renderer;
use crate::terrain::{EarthworkSlopes, GroundTrack, Terrain, TerrainLoader};

/// Uploads are spread over several frames.
const TILES_PER_FRAME: usize = 4;

#[derive(Default)]
pub struct EditorGround {
    pub terrain: Terrain,
    loader: Option<TerrainLoader>,
    /// What the terrain follows now.
    followed: Option<(Arc<TrackFile>, f64)>,
    was_importing: bool,
}

pub struct FollowedTrack<'a> {
    pub file: &'a Arc<TrackFile>,
    pub track: &'a Track,
    pub slope_degrees: f64,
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

        if let Some(loader) = &mut self.loader {
            for tile in loader.take_ready(TILES_PER_FRAME) {
                renderer.upload_terrain_tile(&tile);
                self.terrain.insert(tile.displayed);
            }
        }
    }

    pub fn is_loading(&self) -> bool {
        self.loader.as_ref().is_some_and(TerrainLoader::is_loading)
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
