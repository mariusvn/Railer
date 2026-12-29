//! Rendering profiles: `content/rendering/profiles/<name>.ron`.

use std::ops::RangeInclusive;
use std::path::Path;

use anyhow::ensure;
use railer_sim::format::{self, ContentFile};
use serde::Deserialize;

use super::color_grading::ColorGrade;
use super::exposure::ExposureSettings;
use super::local_exposure::LocalExposureSettings;
use super::watched_file::WatchedFile;

const PROFILE_DIRECTORY: &str = "content/rendering/profiles";
const PROFILE_EXTENSION: &str = "ron";
pub const DEFAULT_PROFILE: &str = "outside";

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderingProfile {
    #[serde(rename = "version")]
    _version: u32,
    exposure_ev100: f64,
    sun_illuminance_lux: f64,
    sky_illuminance_lux: f64,
    exposure_compensation: f64,
    minimum_ev100: f64,
    maximum_ev100: f64,
    kept_darkness: f64,
    aerosol_optical_depth: f64,
    bloom_intensity: f64,
    motion_blur_intensity: f64,
    local_exposure_shadows: f64,
    local_exposure_highlights: f64,
    warmth: f64,
    contrast: f64,
    saturation: f64,
}

/// From cd/m2 to the values of the HDR image. The factor 1.2 is the usual calibration of cameras
/// (Lagarde and de Rousiers, 2014).
pub fn exposure_from_ev100(ev100: f64) -> f32 {
    (1.0 / (1.2 * ev100.exp2())) as f32
}

impl RenderingProfile {
    /// Used when the automatic exposure is off, and until it has measured an image.
    pub fn exposure_ev100(&self) -> f64 {
        self.exposure_ev100
    }

    /// `place_darkness` goes from 0 to 1, see `Scene`.
    pub fn exposure_settings(&self, place_darkness: f64) -> ExposureSettings {
        ExposureSettings {
            compensation: self.exposure_compensation,
            minimum_ev100: self.minimum_ev100,
            maximum_ev100: self.maximum_ev100,
            kept_darkness: self.kept_darkness * place_darkness,
        }
    }

    /// How much dust and droplets dim the light.
    pub fn aerosol_optical_depth(&self) -> f32 {
        self.aerosol_optical_depth as f32
    }

    /// Share of the light that goes to the halo.
    pub fn bloom_intensity(&self) -> f64 {
        self.bloom_intensity
    }

    /// Share of the longest shutter time. 0 removes the blur.
    pub fn motion_blur_intensity(&self) -> f64 {
        self.motion_blur_intensity
    }

    pub fn local_exposure(&self) -> LocalExposureSettings {
        LocalExposureSettings {
            shadows: self.local_exposure_shadows as f32,
            highlights: self.local_exposure_highlights as f32,
            compensation: 0.0,
        }
    }

    pub fn color_grade(&self) -> ColorGrade {
        ColorGrade {
            warmth: self.warmth as f32,
            contrast: self.contrast as f32,
            saturation: self.saturation as f32,
        }
    }

    /// Lux, facing the sun. Used when the atmosphere is off, like the next one.
    pub fn sun_illuminance(&self) -> f32 {
        self.sun_illuminance_lux as f32
    }

    /// Lux, on the ground.
    pub fn sky_illuminance(&self) -> f32 {
        self.sky_illuminance_lux as f32
    }
}

impl ContentFile for RenderingProfile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        Ok(ron::from_str(text)?)
    }

    fn validate(&self) -> anyhow::Result<()> {
        for value in &PROFILE_VALUES {
            value.check(value.get(*self))?;
        }
        Ok(())
    }
}

/// A value of the profile, as seen by the file, the control API and the debug panel.
pub struct ProfileValue {
    /// Field name in the file and in the control API.
    pub name: &'static str,
    pub title: &'static str,
    pub range: RangeInclusive<f64>,
    pub step: f64,
    pub decimals: usize,
    field: fn(&mut RenderingProfile) -> &mut f64,
}

pub static PROFILE_VALUES: [ProfileValue; 15] = [
    ProfileValue {
        name: "exposure_ev100",
        title: "Fixed exposure",
        range: -6.0..=20.0,
        step: 0.1,
        decimals: 1,
        field: |profile| &mut profile.exposure_ev100,
    },
    ProfileValue {
        name: "exposure_compensation",
        title: "Auto, correction",
        range: -5.0..=5.0,
        step: 0.1,
        decimals: 1,
        field: |profile| &mut profile.exposure_compensation,
    },
    ProfileValue {
        name: "minimum_ev100",
        title: "Auto, lowest",
        range: -6.0..=20.0,
        step: 0.1,
        decimals: 1,
        field: |profile| &mut profile.minimum_ev100,
    },
    ProfileValue {
        name: "maximum_ev100",
        title: "Auto, highest",
        range: -6.0..=20.0,
        step: 0.1,
        decimals: 1,
        field: |profile| &mut profile.maximum_ev100,
    },
    ProfileValue {
        name: "kept_darkness",
        title: "Auto, kept darkness",
        range: 0.0..=6.0,
        step: 0.1,
        decimals: 1,
        field: |profile| &mut profile.kept_darkness,
    },
    ProfileValue {
        name: "aerosol_optical_depth",
        title: "Haze",
        range: 0.0..=1.0,
        step: 0.01,
        decimals: 2,
        field: |profile| &mut profile.aerosol_optical_depth,
    },
    ProfileValue {
        name: "bloom_intensity",
        title: "Bloom",
        range: 0.0..=0.5,
        step: 0.005,
        decimals: 3,
        field: |profile| &mut profile.bloom_intensity,
    },
    ProfileValue {
        name: "motion_blur_intensity",
        title: "Motion blur",
        range: 0.0..=1.0,
        step: 0.05,
        decimals: 2,
        field: |profile| &mut profile.motion_blur_intensity,
    },
    ProfileValue {
        name: "local_exposure_shadows",
        title: "Local, shadows",
        range: 0.0..=1.0,
        step: 0.05,
        decimals: 2,
        field: |profile| &mut profile.local_exposure_shadows,
    },
    ProfileValue {
        name: "local_exposure_highlights",
        title: "Local, highlights",
        range: 0.0..=1.0,
        step: 0.05,
        decimals: 2,
        field: |profile| &mut profile.local_exposure_highlights,
    },
    ProfileValue {
        name: "warmth",
        title: "Warmth",
        range: -1.0..=1.0,
        step: 0.05,
        decimals: 2,
        field: |profile| &mut profile.warmth,
    },
    ProfileValue {
        name: "contrast",
        title: "Contrast",
        range: 0.5..=1.5,
        step: 0.01,
        decimals: 2,
        field: |profile| &mut profile.contrast,
    },
    ProfileValue {
        name: "saturation",
        title: "Saturation",
        range: 0.0..=2.0,
        step: 0.05,
        decimals: 2,
        field: |profile| &mut profile.saturation,
    },
    ProfileValue {
        name: "sun_illuminance_lux",
        title: "Simple sun, lux",
        range: 0.0..=150_000.0,
        step: 1000.0,
        decimals: 0,
        field: |profile| &mut profile.sun_illuminance_lux,
    },
    ProfileValue {
        name: "sky_illuminance_lux",
        title: "Simple sky, lux",
        range: 0.0..=50_000.0,
        step: 100.0,
        decimals: 0,
        field: |profile| &mut profile.sky_illuminance_lux,
    },
];

impl ProfileValue {
    pub fn get(&self, mut profile: RenderingProfile) -> f64 {
        *(self.field)(&mut profile)
    }

    pub fn set(&self, profile: &mut RenderingProfile, value: f64) -> anyhow::Result<()> {
        self.check(value)?;
        *(self.field)(profile) = value;
        Ok(())
    }

    fn check(&self, value: f64) -> anyhow::Result<()> {
        ensure!(
            self.range.contains(&value),
            "{}: expected a number from {} to {}, got {value}",
            self.name,
            self.range.start(),
            self.range.end()
        );
        Ok(())
    }
}

/// The profile in use. Its values can differ from the file, until the file changes.
#[derive(Clone)]
pub struct ActiveProfile {
    pub name: String,
    pub values: RenderingProfile,
    /// Set while the file on disk is invalid. The previous values are kept.
    pub error: Option<String>,
    file: WatchedFile,
}

impl ActiveProfile {
    pub fn load(name: &str) -> anyhow::Result<Self> {
        let known_names = list_profiles();
        ensure!(
            known_names.iter().any(|known_name| known_name == name),
            "no profile \"{name}\" in {PROFILE_DIRECTORY}, expected one of: {}",
            known_names.join(", ")
        );
        let path = Path::new(PROFILE_DIRECTORY).join(format!("{name}.{PROFILE_EXTENSION}"));
        let mut file = WatchedFile::new(path.clone());
        // Only remembers the modification time: `read_file` gives better errors.
        file.read_if_changed();
        Ok(Self {
            name: name.to_owned(),
            values: format::read_file(&path)?,
            error: None,
            file,
        })
    }

    pub fn reload_if_changed(&mut self) {
        let Some(text) = self.file.read_if_changed() else {
            return;
        };
        match format::parse(&text) {
            Ok(values) => {
                log::info!("reloaded rendering profile {}", self.name);
                self.values = values;
                self.error = None;
            }
            Err(error) => {
                let message = format!("{}.{PROFILE_EXTENSION}: {error:#}", self.name);
                log::error!("previous rendering profile kept: {message}");
                self.error = Some(message);
            }
        }
    }
}

/// Sorted. Empty when the folder cannot be read.
pub fn list_profiles() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(PROFILE_DIRECTORY)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == PROFILE_EXTENSION)
        })
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort();
    names
}
