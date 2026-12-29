//! What the tiles need from one version of the route, made on a thread of its own: it takes too long
//! for a frame.

use std::collections::BTreeSet;
use std::sync::{Arc, mpsc};
use std::thread;

use railer_sim::format::scenery::SceneryFile;

use super::FollowedTrack;
use crate::survey::Survey;
use crate::{are_same, has_same_terrain_layers};
use railer_scenery::processor_cores::give_way;
use railer_scenery::terrain::{EarthworkSlopes, GroundTrack, TerrainLayers, TileCoordinates};
use railer_scenery::vegetation::{ChangedTiles, Obstacles, Planter};

#[derive(Clone)]
pub struct RouteVersion {
    survey: Arc<Survey>,
    slope_degrees: f64,
    scenery: Arc<SceneryFile>,
}

#[derive(Clone)]
pub struct PreparedRoute {
    version: RouteVersion,
    pub ground_track: Arc<GroundTrack>,
    pub planter: Arc<Planter>,
    pub terrain_layers: Arc<TerrainLayers>,
}

pub struct RouteChange {
    pub route: PreparedRoute,
    /// Tiles whose ground or paint changes.
    pub reshaped: BTreeSet<TileCoordinates>,
    /// Tiles whose plants can change on the same ground.
    pub replanted: ChangedTiles,
}

impl RouteVersion {
    pub fn new(followed: &FollowedTrack<'_>) -> Self {
        Self {
            survey: Arc::clone(followed.survey),
            slope_degrees: followed.slope_degrees,
            scenery: Arc::clone(followed.scenery),
        }
    }

    /// Whether the tiles would be the same with what is followed now.
    pub fn is_up_to_date(&mut self, followed: &FollowedTrack<'_>) -> bool {
        let is_same = Arc::ptr_eq(&self.survey.file, &followed.survey.file)
            && self.slope_degrees == followed.slope_degrees
            && has_same_plants(&self.scenery, followed.scenery)
            && has_same_terrain_layers(&self.scenery, followed.scenery);
        if is_same {
            // The lists are not compared again at the next frame.
            self.scenery = Arc::clone(followed.scenery);
        }
        is_same
    }

    fn ground_track(&self) -> GroundTrack {
        let slope = self.slope_degrees.to_radians().tan();
        GroundTrack::new(
            &self.survey.file,
            &self.survey.track,
            EarthworkSlopes {
                cutting: slope,
                embankment: slope,
            },
        )
    }

    /// What the layers hide leaves room for the plants.
    fn obstacles(&self, layers: &TerrainLayers) -> Obstacles {
        let shown = layers.shown_scenery(&self.scenery);
        Obstacles::new(&self.survey.file, &self.survey.track, &shown)
    }
}

fn has_same_plants(first: &Arc<SceneryFile>, second: &Arc<SceneryFile>) -> bool {
    Arc::ptr_eq(first, second)
        || (are_same(&first.vegetation, &second.vegetation)
            && are_same(&first.buildings, &second.buildings))
}

impl RouteChange {
    fn first(version: RouteVersion) -> Self {
        let terrain_layers = Arc::new(TerrainLayers::new(&version.scenery));
        let planter = Planter::new(
            &version.scenery.vegetation,
            version.obstacles(&terrain_layers),
        )
        .with_layers(Arc::clone(&terrain_layers));
        Self {
            route: PreparedRoute {
                ground_track: Arc::new(version.ground_track()),
                planter: Arc::new(planter),
                terrain_layers,
                version,
            },
            reshaped: BTreeSet::new(),
            replanted: ChangedTiles::All,
        }
    }

    fn between(old: &PreparedRoute, version: RouteVersion) -> Self {
        let has_same_track = Arc::ptr_eq(&old.version.survey.file, &version.survey.file);
        let ground_track = if has_same_track && old.version.slope_degrees == version.slope_degrees {
            Arc::clone(&old.ground_track)
        } else {
            Arc::new(version.ground_track())
        };
        let (scenery, old_scenery) = (&version.scenery, &old.version.scenery);
        let has_same_layers = has_same_terrain_layers(old_scenery, scenery);
        let terrain_layers = if has_same_layers {
            Arc::clone(&old.terrain_layers)
        } else {
            Arc::new(TerrainLayers::new(scenery))
        };
        let old_buildings = old.terrain_layers.shown_buildings(&old_scenery.buildings);
        let buildings = terrain_layers.shown_buildings(&scenery.buildings);
        let (mut planter, replanted) = if has_same_track
            && are_same(&old_scenery.vegetation, &scenery.vegetation)
            && are_same(&old_buildings, &buildings)
        {
            let nothing = ChangedTiles::Only(BTreeSet::new());
            (Arc::clone(&old.planter), nothing)
        } else {
            let planter = old
                .planter
                .renewed(&scenery.vegetation, version.obstacles(&terrain_layers));
            let replanted = old
                .planter
                .changed_tiles(&planter, &old_buildings, &buildings);
            (Arc::new(planter), replanted)
        };
        // Comparing all the runs of a long route is not free: not at each step of a drag of a layer.
        let mut reshaped = if Arc::ptr_eq(&old.ground_track, &ground_track) {
            BTreeSet::new()
        } else {
            old.ground_track.changed_tiles(&ground_track)
        };
        if !has_same_layers {
            reshaped.extend(old.terrain_layers.reshaped_tiles(&terrain_layers));
            // A tile that is only painted again is loaded again too.
            reshaped.extend(old.terrain_layers.repainted_tiles(&terrain_layers));
            planter = Arc::new(planter.with_layers(Arc::clone(&terrain_layers)));
        }
        Self {
            reshaped,
            replanted,
            route: PreparedRoute {
                version,
                ground_track,
                planter,
                terrain_layers,
            },
        }
    }
}

/// `old` is the version that the tiles follow now. Nothing comes, and the channel closes, if the
/// preparation fails.
pub fn prepare(version: RouteVersion, old: Option<PreparedRoute>) -> mpsc::Receiver<RouteChange> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        give_way();
        let change = match &old {
            Some(old) => RouteChange::between(old, version),
            None => RouteChange::first(version),
        };
        // The editor may be closed.
        let _ = sender.send(change);
    });
    receiver
}
