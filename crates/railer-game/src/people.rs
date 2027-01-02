//! The persons of the scene: reads them once, whatever the trips, and gives those to draw.

use std::f64::consts::TAU;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use glam::{DVec3, Quat};
use railer_play::simulation::Simulation;
use railer_renderer::luggage::{Carried, Luggage};
use railer_renderer::people::{Gesture, GestureMoment, PersonPose};
use railer_renderer::scene::{PersonInstance, USUAL_OUTFIT};
use railer_renderer::{Renderer, UploadedPeople};
use railer_scenery::processor_cores::give_way;
use serde::{Deserialize, Serialize};

/// Apart from those of the passengers.
const LINE_UP_INSTANCES: u64 = 1 << 63;
/// Metres per second.
const LINE_UP_WALKING_SPEED: f64 = 1.3;

#[derive(Default)]
enum Models {
    #[default]
    NotAsked,
    Loading(Receiver<anyhow::Result<UploadedPeople>>),
    Shown,
    /// Already told in the log.
    Missing,
}

#[derive(Default)]
pub struct People {
    models: Models,
    pub model_count: usize,
    /// To look at the models: one person of each, side by side.
    pub line_up: Option<LineUp>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineUp {
    /// Of the first one, in the world.
    pub position: [f64; 3],
    /// Where they look, clockwise from the north.
    #[serde(default)]
    pub heading_degrees: f64,
    /// Metres between two of them, to their left.
    #[serde(default = "usual_spacing")]
    pub spacing: f64,
    /// By its number in `Gesture::ALL`. Each person has another one when missing.
    #[serde(default)]
    pub gesture: Option<usize>,
}

fn usual_spacing() -> f64 {
    0.9
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelState {
    NotAsked,
    Loading,
    Shown,
    Missing,
}

impl People {
    /// Once per frame, as soon as there is a world to show.
    pub fn load(&mut self, renderer: &mut Renderer, simulation: &mut Simulation) {
        match &self.models {
            Models::NotAsked => {
                let (sender, receiver) = mpsc::channel();
                let uploader = renderer.people_uploader();
                thread::spawn(move || {
                    give_way();
                    let _ = sender.send(uploader.load());
                });
                self.models = Models::Loading(receiver);
            }
            Models::Loading(receiver) => match receiver.try_recv() {
                Ok(Ok(people)) => {
                    log::info!("{} persons are ready", people.models().models.len());
                    self.model_count = people.models().models.len();
                    let models = people.models().models.iter();
                    let descriptions: Vec<_> =
                        models.map(|model| model.description.clone()).collect();
                    simulation.yard_staff.set_models(&descriptions);
                    simulation
                        .passengers
                        .change(|people| people.set_models(descriptions));
                    renderer.show_people(people);
                    self.models = Models::Shown;
                }
                Ok(Err(error)) => {
                    log::warn!("the platforms and the trains stay empty: {error:#}");
                    self.models = Models::Missing;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.models = Models::Missing,
            },
            Models::Shown | Models::Missing => {}
        }
    }

    pub fn state(&self) -> ModelState {
        match self.models {
            Models::NotAsked => ModelState::NotAsked,
            Models::Loading(_) => ModelState::Loading,
            Models::Shown => ModelState::Shown,
            Models::Missing => ModelState::Missing,
        }
    }

    pub fn add_line_up(&self, seconds: f64, people: &mut Vec<PersonInstance>) {
        let Some(line_up) = &self.line_up else {
            return;
        };
        let orientation = Quat::from_rotation_y(
            std::f32::consts::PI - line_up.heading_degrees.to_radians() as f32,
        );
        let left = (orientation * glam::Vec3::X).as_dvec3();
        people.extend((0..self.model_count).map(|model| {
            let gesture = Gesture::ALL[line_up.gesture.unwrap_or(model) % Gesture::ALL.len()];
            let progress = if gesture.is_walk() {
                seconds * LINE_UP_WALKING_SPEED
            } else {
                seconds + model as f64 * TAU
            };
            PersonInstance {
                instance_id: LINE_UP_INSTANCES | model as u64,
                model,
                position: DVec3::from(line_up.position) + left * line_up.spacing * model as f64,
                orientation,
                scale: 1.0,
                pose: PersonPose {
                    now: GestureMoment { gesture, progress },
                    before: None,
                    look: [0.0; 2],
                },
                outfit: USUAL_OUTFIT,
                carried: Carried {
                    luggage: [Luggage::Rucksack, Luggage::Suitcase, Luggage::None][model % 3],
                    umbrella: 0.0,
                },
                carried_colors: [[0.02, 0.05, 0.12]; 2],
                lamp_illuminance: 0.0,
                is_in_saloon: false,
            }
        }));
    }
}
