//! Photo mode: the trip stands still, while the camera, the lens, the time and the weather change for
//! the picture only. Mockup: docs/ui-mockups/photo-mode.html.

use std::ops::RangeInclusive;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{Context, ensure};
use glam::Vec2;
use serde::{Deserialize, Serialize};
use winit::keyboard::KeyCode;

use crate::game::{CurrentTrip, GameState};
use railer_play::free_camera::FreeCamera;
use railer_play::input::InputState;
use railer_renderer::photo_file::SaveResult;
use railer_renderer::scene::Camera;
use railer_renderer::weather::Weather;
use railer_renderer::weather::WeatherConditions;
use railer_renderer::{DepthOfField, Renderer};

/// Degrees.
pub const FIELDS_OF_VIEW: RangeInclusive<f64> = 5.0..=100.0;
/// Stops.
pub const EXPOSURE_COMPENSATIONS: RangeInclusive<f64> = -3.0..=3.0;
/// Metres.
pub const FOCUS_DISTANCES: RangeInclusive<f64> = 0.5..=2000.0;
pub const APERTURES: [f64; 9] = [1.4, 2.0, 2.8, 4.0, 5.6, 8.0, 11.0, 16.0, 22.0];
/// Offered in addition to the size of the window.
pub const IMAGE_SIZES: [[u32; 2]; 3] = [[2560, 1440], [3840, 2160], [7680, 4320]];

const FIRST_APERTURE: f64 = 2.8;
/// Until the distance of what is in the middle of the view is known.
const FIRST_FOCUS_DISTANCE: f64 = 23.0;
const HIDE_KEY: KeyCode = KeyCode::KeyH;
/// Metres from the eyes of the driver. Beyond, the camera has left the cab and shows the train from
/// outside.
const CAB_REACH: f64 = 1.5;

/// What the panel changes. The control API uses the same names, except for the time.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PhotoValues {
    /// Vertical, in degrees.
    pub field_of_view: f64,
    /// Stops.
    pub exposure: f64,
    pub depth_of_field: bool,
    /// Metres.
    pub focus_distance: f64,
    /// One of `APERTURES`.
    pub aperture: f64,
    /// Local, in seconds since midnight.
    pub time: f64,
    pub weather: Weather,
    /// Of the saved image, in pixels. Missing when it is that of the window.
    pub image_size: Option<[u32; 2]>,
}

pub struct PhotoMode {
    pub values: PhotoValues,
    first_values: PhotoValues,
    /// Of the focus frame, from (0, 0) at the top left corner of the view to (1, 1).
    pub focus_place: Vec2,
    /// What is seen at `focus_place` has to be measured.
    is_focus_wanted: bool,
    pub is_interface_hidden: bool,
    /// Of the last image saved.
    pub save_result: Option<SaveResult>,
    free_camera: FreeCamera,
    /// Given back with the next one when photo mode ends.
    trip_camera: Camera,
    trip_weather: WeatherConditions,
}

impl PhotoValues {
    pub fn check(&self) -> anyhow::Result<()> {
        for (name, range, value) in [
            ("field_of_view", FIELDS_OF_VIEW, self.field_of_view),
            ("exposure", EXPOSURE_COMPENSATIONS, self.exposure),
            ("focus_distance", FOCUS_DISTANCES, self.focus_distance),
        ] {
            ensure!(
                range.contains(&value),
                "{name}: expected a number from {} to {}, got {value}",
                range.start(),
                range.end()
            );
        }
        ensure!(
            APERTURES.contains(&self.aperture),
            "aperture: expected one of {APERTURES:?}, got {}",
            self.aperture
        );
        ensure!(self.time.is_finite(), "time: expected a time of day");
        Ok(())
    }
}

impl PhotoMode {
    fn new(
        camera: Camera,
        weather: WeatherConditions,
        trip: Option<&CurrentTrip>,
        time: f64,
    ) -> Self {
        let field_of_view = f64::from(camera.vertical_field_of_view.to_degrees());
        let first_values = PhotoValues {
            field_of_view: field_of_view.clamp(*FIELDS_OF_VIEW.start(), *FIELDS_OF_VIEW.end()),
            exposure: 0.0,
            depth_of_field: true,
            focus_distance: FIRST_FOCUS_DISTANCE,
            aperture: FIRST_APERTURE,
            time,
            weather: trip.map_or_else(Weather::default, |trip| trip.request.weather),
            image_size: None,
        };
        Self {
            values: first_values,
            first_values,
            focus_place: Vec2::splat(0.5),
            is_focus_wanted: true,
            is_interface_hidden: false,
            save_result: None,
            free_camera: FreeCamera::default(),
            trip_camera: camera,
            trip_weather: weather,
        }
    }

    pub fn move_camera(&mut self, camera: &mut Camera, input: &InputState, elapsed: Duration) {
        camera.vertical_field_of_view = self.values.field_of_view.to_radians() as f32;
        self.free_camera.update(camera, input, elapsed);
    }

    pub fn lens(&self) -> Option<DepthOfField> {
        self.values.depth_of_field.then_some(DepthOfField {
            focus_distance: self.values.focus_distance as f32,
            aperture: self.values.aperture as f32,
        })
    }

    pub fn is_near_the_first_view(&self, camera: &Camera) -> bool {
        camera.position.distance(self.trip_camera.position) < CAB_REACH
    }

    pub fn focus_on(&mut self, place: Vec2) {
        self.focus_place = place;
        self.is_focus_wanted = true;
    }
}

impl GameState {
    /// The picture does not change yet: everything starts as it is in the trip.
    pub fn open_photo_mode(&mut self) {
        self.photo = Some(PhotoMode::new(
            self.scene.camera,
            self.scene.weather,
            self.current_trip.as_ref(),
            self.trip_seconds(),
        ));
    }

    /// Not that of the picture while photo mode is open.
    pub(crate) fn trip_weather(&self) -> WeatherConditions {
        self.photo
            .as_ref()
            .map_or(self.scene.weather, |photo| photo.trip_weather)
    }

    /// Returns false when photo mode was not open.
    pub fn restore_after_photo(&mut self) -> bool {
        let Some(photo) = self.photo.take() else {
            return false;
        };
        self.scene.camera = photo.trip_camera;
        self.scene.weather = photo.trip_weather;
        true
    }

    pub fn open_photo(&mut self) -> anyhow::Result<&mut PhotoMode> {
        self.photo
            .as_mut()
            .context("photo mode is closed: open it first")
    }

    pub fn change_photo(&mut self, values: PhotoValues) -> anyhow::Result<()> {
        values.check()?;
        let photo = self.open_photo()?;
        let is_weather_new = values.weather != photo.values.weather;
        photo.values = values;
        photo.save_result = None;
        if is_weather_new {
            let trip_weather = photo.trip_weather;
            self.scene.weather = if values.weather == photo.first_values.weather {
                trip_weather
            } else {
                WeatherConditions {
                    // Another one would move the clouds and the plants at once.
                    wind: trip_weather.wind,
                    ..values.weather.conditions()
                }
            };
        }
        Ok(())
    }

    /// The camera stays where it is, and so does the choice of the size.
    pub fn reset_photo(&mut self) -> anyhow::Result<()> {
        let photo = self.open_photo()?;
        photo.focus_on(Vec2::splat(0.5));
        let values = PhotoValues {
            image_size: photo.values.image_size,
            ..photo.first_values
        };
        self.change_photo(values)
    }

    /// Draws the image now, and leaves the writing to another thread. The result goes to the panel,
    /// and to `reply_sender`.
    pub fn save_photo(
        &mut self,
        reply_sender: Option<mpsc::Sender<SaveResult>>,
        renderer: &mut Renderer,
    ) -> anyhow::Result<()> {
        self.open_photo()?.save_result = None;
        // A command of the control API may just have changed the scene.
        self.update_view(Duration::ZERO);
        self.load_whole_view(renderer);
        self.measure_photo_focus(renderer);
        self.update_view(Duration::ZERO);
        self.prepare_image(renderer);
        let (width, height) = match self.open_photo()?.values.image_size {
            Some([width, height]) => (width, height),
            None => renderer.window_image_size(),
        };
        match renderer.take_screenshot(&self.scene, width, height, None, true) {
            Ok(image) => {
                self.photo_writer.write(image, reply_sender);
                Ok(())
            }
            Err(error) => {
                self.open_photo()?.save_result = Some(Err(format!("{error:#}")));
                Err(error)
            }
        }
    }

    /// Runs once per frame, once the camera is in place.
    pub fn update_photo(&mut self, renderer: &mut Renderer) {
        // Also taken when photo mode is closed, so that it is not shown the next time.
        let save_result = self.photo_writer.take_result();
        let Some(photo) = &mut self.photo else {
            return;
        };
        if save_result.is_some() {
            photo.save_result = save_result;
        }
        if self.input.is_key_just_pressed(HIDE_KEY) {
            photo.is_interface_hidden = !photo.is_interface_hidden;
        }
        if self.input.is_left_button_just_pressed()
            && let Some(pointer) = self.input.pointer_position()
        {
            if photo.is_interface_hidden {
                photo.is_interface_hidden = false;
            } else if photo.values.depth_of_field {
                let (width, height) = renderer.window_image_size();
                photo.focus_on(pointer / Vec2::new(width as f32, height as f32));
            }
        }
        self.measure_photo_focus(renderer);
    }

    /// Only when the player asked for it.
    pub fn measure_photo_focus(&mut self, renderer: &mut Renderer) {
        let Some(photo) = &mut self.photo else {
            return;
        };
        if !std::mem::take(&mut photo.is_focus_wanted) {
            return;
        }
        let place = photo.focus_place;
        self.prepare_image(renderer);
        let measured = renderer.distance_at(&self.scene, place);
        match (measured, &mut self.photo) {
            (Ok(distance), Some(photo)) => {
                photo.values.focus_distance =
                    f64::from(distance).clamp(*FOCUS_DISTANCES.start(), *FOCUS_DISTANCES.end());
            }
            (Err(error), _) => log::error!("focus distance kept: {error:#}"),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use railer_sim::format::parse;

    use super::*;
    use crate::game::Screen;
    use railer_play::cameras::View;
    use railer_play::settings::UserSettings;

    #[test]
    fn leaving_gives_back_the_view_the_time_and_the_weather() {
        let route = include_str!("../../../content/routes/test_route/route.ron");
        let request = r#"{"route":"test_route","train":"none","origin":1,"destination":4}"#;
        let mut state = GameState::new(UserSettings::default(), InputState::default()).unwrap();
        state.current_trip = Some(CurrentTrip {
            request: serde_json::from_str(request).unwrap(),
            train_name: String::new(),
            route: parse(route).unwrap(),
            fingerprints: Default::default(),
        });
        state.simulation.world.start_seconds = 30_767.0;
        state.cameras.select(View::Free);
        state.scene.camera.position = DVec3::new(700_000.0, 12.0, -4_800_000.0);
        state.scene.weather.wetness = 0.37;
        state.screen = Screen::Driving;
        state.update_view(Duration::ZERO);
        let before = state.scene.clone();

        state.screen = Screen::Photo;
        state.open_photo_mode();
        state.update_view(Duration::ZERO);
        // Opening it changes nothing in the picture.
        assert_eq!(state.scene.direction_to_sun, before.direction_to_sun);
        assert_eq!(state.scene.weather, before.weather);

        let values = PhotoValues {
            field_of_view: 20.0,
            exposure: 2.0,
            time: 79_200.0,
            weather: Weather::Rain,
            ..state.photo.as_ref().unwrap().values
        };
        state.change_photo(values).unwrap();
        state.scene.camera.position += DVec3::new(3.0, 1.0, 0.0);
        state.scene.camera.yaw = 1.0;
        state.update_view(Duration::from_millis(16));
        assert!(state.scene.direction_to_sun.y < 0.0);
        assert!(state.scene.weather.rain > 0.0);
        assert_eq!(state.scene.weather.wind, before.weather.wind);
        assert!(state.scene.depth_of_field.is_some());

        // Whatever closes it: the screen is enough.
        state.screen = Screen::Driving;
        state.update_view(Duration::ZERO);
        let after = &state.scene;
        assert_eq!(after.camera.position, before.camera.position);
        assert_eq!(
            (after.camera.yaw, after.camera.vertical_field_of_view),
            (before.camera.yaw, before.camera.vertical_field_of_view)
        );
        assert_eq!(after.weather, before.weather);
        assert_eq!(after.direction_to_sun, before.direction_to_sun);
        assert_eq!(after.exposure_compensation, 0.0);
        assert!(after.depth_of_field.is_none() && state.photo.is_none());
        // Nothing of the photo can be reused by the next image.
        assert_ne!(after.camera_cut_count, before.camera_cut_count);
    }
}
