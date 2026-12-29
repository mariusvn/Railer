//! The natural ground saved with the route, around the camera. The imported grids only cover the last
//! import, and a long route is made of several.

use std::collections::{BTreeSet, HashMap};
use std::sync::{PoisonError, RwLock};

use glam::DVec2;

use railer_scenery::terrain::{NaturalTile, TileCoordinates};

/// Shared with the threads that build the scenery. `EditorGround` fills it with the tiles it loads.
#[derive(Default)]
pub struct SavedGround(RwLock<Tiles>);

#[derive(Default)]
struct Tiles {
    /// With the number of each arrival.
    known: HashMap<TileCoordinates, (u64, NaturalTile)>,
    last_arrival: u64,
}

impl SavedGround {
    /// The natural ground of a tile only changes with an import, which starts with `clear`.
    pub fn insert(&self, coordinates: TileCoordinates, tile: NaturalTile) {
        if self.contains(coordinates) {
            return;
        }
        let mut tiles = self.0.write().unwrap_or_else(PoisonError::into_inner);
        tiles.last_arrival += 1;
        let arrival = tiles.last_arrival;
        tiles.known.insert(coordinates, (arrival, tile));
    }

    pub fn remove(&self, coordinates: TileCoordinates) {
        self.write_known(|known| {
            known.remove(&coordinates);
        });
    }

    pub fn clear(&self) {
        self.write_known(HashMap::clear);
    }

    fn write_known(&self, change: impl FnOnce(&mut HashMap<TileCoordinates, (u64, NaturalTile)>)) {
        change(&mut self.0.write().unwrap_or_else(PoisonError::into_inner).known);
    }

    fn read<T>(&self, answer: impl FnOnce(&Tiles) -> T) -> T {
        answer(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn contains(&self, coordinates: TileCoordinates) -> bool {
        self.read(|tiles| tiles.known.contains_key(&coordinates))
    }

    pub fn last_arrival(&self) -> u64 {
        self.read(|tiles| tiles.last_arrival)
    }

    pub fn arrived_since(&self, arrival: u64) -> BTreeSet<TileCoordinates> {
        self.read(|tiles| {
            let known = tiles.known.iter();
            known
                .filter(|(_, (number, _))| *number > arrival)
                .map(|(tile, _)| *tile)
                .collect()
        })
    }

    /// `position` is x and z in the world. Water included.
    pub fn height_at(&self, position: DVec2) -> Option<f64> {
        let coordinates = TileCoordinates::containing(position);
        self.read(|tiles| {
            let (_, tile) = tiles.known.get(&coordinates)?;
            Some(tile.surface_at(position - coordinates.corner()))
        })
    }
}
