//! The threads that plant the tiles, and make the version of each one that is shown.

use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;

use railer_renderer::{PlantUploader, PlantedTile};
use railer_scenery::processor_cores::{give_way, loading_thread_count};
use railer_scenery::terrain::{DisplayedTile, LoadedTile};
use railer_scenery::vegetation::{GroundPhoto, Planter, TileGrass};

/// One thread out of so many: planting is shorter than loading, which goes on at the same time.
const LOADING_SHARE: usize = 3;

pub struct NewGround {
    pub tile: LoadedTile,
    pub is_detailed: bool,
}

pub enum GroundToPlant {
    /// With all its details, which are left out if they are not wanted.
    New(Box<NewGround>),
    /// Already shown, with its photo.
    Shown(DisplayedTile, Option<Arc<GroundPhoto>>),
}

pub struct PlantingOrder {
    /// The highest is the most recent.
    pub number: u64,
    pub planter: Arc<Planter>,
    pub ground: GroundToPlant,
}

pub struct PlantedGround {
    /// Nothing for a tile already shown.
    pub new_ground: Option<NewGround>,
    /// Already on the graphics card.
    pub plants: PlantedTile,
    pub grass: Option<Arc<TileGrass>>,
}

pub struct FinishedOrder {
    pub number: u64,
    /// Nothing when its thread failed.
    pub content: Option<PlantedGround>,
}

/// Threads stop by themselves when this is dropped.
pub struct PlantingThreads {
    orders: mpsc::Sender<PlantingOrder>,
    finished: mpsc::Receiver<FinishedOrder>,
}

impl PlantingThreads {
    pub fn start(uploader: &PlantUploader) -> Self {
        let (orders, waiting_orders) = mpsc::channel::<PlantingOrder>();
        let (sender, finished) = mpsc::channel();
        let waiting_orders = Arc::new(Mutex::new(waiting_orders));
        for _ in 0..loading_thread_count().div_ceil(LOADING_SHARE) {
            let (waiting_orders, uploader, sender) = (
                Arc::clone(&waiting_orders),
                uploader.clone(),
                sender.clone(),
            );
            thread::spawn(move || {
                give_way();
                loop {
                    let order = waiting_orders
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .recv();
                    let Ok(order) = order else { break };
                    let number = order.number;
                    // The editor would wait forever for a tile whose thread is gone.
                    let content =
                        panic::catch_unwind(AssertUnwindSafe(|| order.plant(&uploader))).ok();
                    if sender.send(FinishedOrder { number, content }).is_err() {
                        break;
                    }
                }
            });
        }
        Self { orders, finished }
    }

    /// Returns whether a thread will do it.
    pub fn order(&self, order: PlantingOrder) -> bool {
        self.orders.send(order).is_ok()
    }

    /// Without waiting.
    pub fn take_finished(&self) -> Option<FinishedOrder> {
        self.finished.try_recv().ok()
    }
}

impl PlantingOrder {
    fn plant(self, uploader: &PlantUploader) -> PlantedGround {
        let planter = self.planter;
        let (new_ground, mut plants) = match self.ground {
            GroundToPlant::New(ground) => {
                let NewGround {
                    mut tile,
                    is_detailed,
                } = *ground;
                if is_detailed {
                    let shares = planter.town_shares(tile.displayed.coordinates);
                    tile.textures.set_town_shares(&shares);
                } else {
                    tile = tile.distant();
                }
                let photo = tile.textures.image.as_ref();
                let photo = photo.map(|image| Arc::new(GroundPhoto::new(image)));
                let plants = planter.plant(&tile.displayed, photo);
                if is_detailed && let Some(grass) = &plants.grass {
                    tile.textures.set_ground_shares(grass.ground_shares());
                    tile.textures.set_ground_materials(grass.ground_materials());
                }
                if let Some(image) = &mut tile.textures.image {
                    image.encode();
                }
                (Some(NewGround { tile, is_detailed }), plants)
            }
            GroundToPlant::Shown(tile, photo) => (None, planter.plant(&tile, photo)),
        };
        PlantedGround {
            new_ground,
            grass: plants.grass.take(),
            plants: uploader.upload(plants, None),
        }
    }
}
