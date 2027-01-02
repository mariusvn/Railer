//! The cars of the roads: reads their models once, whatever the trips, and tells them where the roads are.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use glam::{DVec2, DVec3};
use railer_editor::Editor;
use railer_play::road_traffic::{CarModel, RoadCars, RoadGround, read_cars};
use railer_play::streaming::Streaming;
use railer_renderer::scene::ModelInstance;
use railer_renderer::{Renderer, UploadedModel};
use railer_scenery::processor_cores::give_way;
use railer_scenery::terrain::Terrain;

use crate::people::ModelState;

struct ReadyCars {
    cars: Vec<CarModel>,
    models: Vec<UploadedModel>,
}

#[derive(Default)]
enum Models {
    #[default]
    NotAsked,
    Loading(Receiver<anyhow::Result<ReadyCars>>),
    Shown,
    /// Already told in the log.
    Missing,
}

#[derive(Default)]
pub struct CarModels(Models);

impl CarModels {
    /// Once per frame, as soon as there is a world to show.
    pub fn load(&mut self, renderer: &mut Renderer, road_cars: &mut RoadCars) {
        match &self.0 {
            Models::NotAsked => {
                let (sender, receiver) = mpsc::channel();
                let uploader = renderer.model_uploader();
                thread::spawn(move || {
                    give_way();
                    let mut models = Vec::new();
                    let cars = read_cars(|data| {
                        let model = uploader.upload(data)?;
                        let id = model.id;
                        models.push(model);
                        Ok(id)
                    });
                    let _ = sender.send(cars.map(|cars| ReadyCars { cars, models }));
                });
                self.0 = Models::Loading(receiver);
            }
            Models::Loading(receiver) => match receiver.try_recv() {
                Ok(Ok(ready)) => {
                    log::info!("{} kinds of cars are ready", ready.cars.len());
                    for model in ready.models {
                        renderer.show_model(model);
                    }
                    road_cars.set_models(ready.cars);
                    self.0 = Models::Shown;
                }
                Ok(Err(error)) => {
                    log::warn!("the roads stay empty: {error:#}");
                    self.0 = Models::Missing;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.0 = Models::Missing,
            },
            Models::Shown | Models::Missing => {}
        }
    }

    pub fn state(&self) -> ModelState {
        match self.0 {
            Models::NotAsked => ModelState::NotAsked,
            Models::Loading(_) => ModelState::Loading,
            Models::Shown => ModelState::Shown,
            Models::Missing => ModelState::Missing,
        }
    }
}

/// The ground of the loaded route, with what is built on it.
pub struct RouteGround<'a> {
    pub streaming: &'a Streaming,
    pub terrain: &'a Terrain,
    pub objects: &'a [ModelInstance],
}

/// The same in a test drive of the editor.
pub struct EditedGround<'a> {
    pub editor: &'a Editor,
    pub terrain: &'a Terrain,
}

impl RoadGround for EditedGround<'_> {
    fn ground_height(&self, place: DVec2) -> Option<f64> {
        self.terrain.ground_height(place.x, -place.y)
    }

    fn add_solids_near(&self, place: DVec3, reach: f64, solids: &mut Vec<[DVec3; 3]>) {
        self.editor.add_solids_near(place, reach, solids);
    }
}

impl RoadGround for RouteGround<'_> {
    fn ground_height(&self, place: DVec2) -> Option<f64> {
        self.terrain.ground_height(place.x, -place.y)
    }

    fn add_solids_near(&self, place: DVec3, reach: f64, solids: &mut Vec<[DVec3; 3]>) {
        self.streaming
            .add_solids_near(self.objects, self.terrain, place, reach, solids);
    }
}
