//! The plants of a route: where they stand, their models, and the air that moves them.
//!
//! Everything here runs on the CPU, on any thread. `renderer/vegetation_drawer.rs` draws the result.

mod grass;
mod grass_cover;
mod grass_shapes;
mod models;
mod noise;
mod obstacles;
mod placement;
mod species;

use glam::{DVec2, DVec3};

pub use grass::{
    GRASS_LEVELS, GrassField, GrassGrower, GrassInstance, GrassPatch, PatchCoordinates,
    TUFTS_PER_PATCH,
};
pub use grass_cover::{GroundPhoto, TileGrass};
#[cfg(test)]
pub use grass_shapes::GrassBlade;
pub use grass_shapes::{MOST_BLADES, grass_blades};
pub use models::{ImpostorImages, PlantLibrary, PlantVertex, TextureLevels};
pub use noise::smooth_noise;
pub use obstacles::{Obstacles, bounds, distance_to_line, edges, to_world};
pub use placement::{
    ChangedTiles, HEIGHT_STEPS, PLANT_CELL_SIZE, PLANT_CELLS_PER_SIDE, PlantCell, PlantInstance,
    Planter, TilePlants,
};
pub use species::{LOW_PLANT_RANGE, SPECIES};

/// What moves the plants. The same for the whole scene.
#[derive(Clone, Debug)]
pub struct Air {
    /// Time in the game: it stops when the game is paused.
    pub seconds: f64,
    /// Where the wind goes, as x and z in the world, in metres per second.
    pub wind: DVec2,
    pub vehicles: Vec<MovingVehicle>,
}

/// A vehicle that pushes the air around it.
#[derive(Clone, Copy, Debug)]
pub struct MovingVehicle {
    /// In the middle of each end.
    pub rear: DVec3,
    pub front: DVec3,
    /// Metres per second, positive towards the front.
    pub speed: f64,
}

impl Default for Air {
    /// A light breeze from the north-west, the usual direction there.
    fn default() -> Self {
        Self {
            seconds: 0.0,
            wind: DVec2::new(3.5, 3.5),
            vehicles: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
