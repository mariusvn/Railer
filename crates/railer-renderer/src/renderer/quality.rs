//! The quality levels, each a line of one table, and the upscaling. Everything that a level changes is
//! here.

use serde::{Deserialize, Serialize};

use super::detail_focus::FocusShape;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

/// How much smaller the image drawn is than the one shown.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Upscaling {
    #[default]
    Off,
    Quality,
    Balanced,
    Performance,
}

pub struct UpscalingMode {
    pub upscaling: Upscaling,
    pub title: &'static str,
    /// Pixels drawn for each pixel shown, along one side of the image.
    pub resolution_share: f64,
}

/// In the order of `Upscaling`.
pub static UPSCALING_MODES: [UpscalingMode; 4] = [
    UpscalingMode {
        upscaling: Upscaling::Off,
        title: "Off",
        resolution_share: 1.0,
    },
    UpscalingMode {
        upscaling: Upscaling::Quality,
        title: "Quality",
        resolution_share: 1.0 / 1.5,
    },
    UpscalingMode {
        upscaling: Upscaling::Balanced,
        title: "Balanced",
        resolution_share: 1.0 / 1.7,
    },
    UpscalingMode {
        upscaling: Upscaling::Performance,
        title: "Performance",
        resolution_share: 0.5,
    },
];

pub struct QualityLevel {
    pub quality: Quality,
    pub title: &'static str,
    /// Comes with the level. The player can then change it alone.
    pub upscaling: Upscaling,
    /// Texels along one side.
    pub shadow_map_size: u32,
    /// From 3 to 4: without the last one, the shadows stop at 325 m.
    pub shadow_cascade_count: usize,
    pub fog_grid_size: [u32; 3],
    pub occlusion_slices: u32,
    pub occlusion_steps: u32,
    /// Along each ray. None: only the sky is reflected.
    pub reflection_steps: Option<u32>,
    /// Pixels along one side for each ray: 1 is sharp on polished things, 2 costs four times less.
    pub reflection_pixel_size: u32,
    pub cloud_octaves: u32,
    /// Towards the sun.
    pub cloud_sun_steps: u32,
    pub vegetation: VegetationDetail,
    pub people: PeopleDetail,
    /// In the views from the front of the train.
    pub focus: FocusShape,
    /// Of the detailed tiles, on the graphics card, in bytes.
    pub detail_memory_budget: u64,
}

/// As shares of what the high level shows.
#[derive(Clone, Copy)]
pub struct VegetationDetail {
    /// To which plants are models and not images.
    pub plant_model_range: f32,
    /// To which plants are seen. Not above 1: there is nothing farther on the simplified tiles.
    pub plant_visible_range: f32,
    /// Not above 1.
    pub plant_density: f32,
    pub grass_range: f32,
    pub grass_density: f32,
    /// Part of the grass density that is left with a focus, which puts more grass in view.
    pub focused_grass_density: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct PeopleDetail {
    /// Cars on the roads around.
    pub most_cars: usize,
    /// Persons drawn at once, the nearest ones.
    pub most_drawn: usize,
    /// Metres from the camera.
    pub visible_range: f32,
    /// Cascades of the shadow maps, from the nearest, that show them.
    pub shadow_cascades: usize,
    /// Size on the screen at which each reduced level of detail is used, compared with High.
    pub detail_share: f32,
}

/// Detailed trees go to 135 m ahead and, at High, 44 m to the sides instead of 70 m all around, and
/// light ones to 357 m and 142 m instead of 260 m.
const USUAL_FOCUS: FocusShape = FocusShape {
    ahead: 2.6,
    ahead_reach: 400.0,
    sides: 3.0,
    rear: 3.0,
    spread: 30.0,
};

/// In the order of `Quality`.
pub static QUALITY_LEVELS: [QualityLevel; 4] = [
    QualityLevel {
        quality: Quality::Low,
        title: "Low",
        upscaling: Upscaling::Performance,
        shadow_map_size: 1024,
        shadow_cascade_count: 3,
        fog_grid_size: [80, 45, 32],
        occlusion_slices: 1,
        occlusion_steps: 3,
        reflection_steps: None,
        reflection_pixel_size: 2,
        cloud_octaves: 4,
        cloud_sun_steps: 1,
        vegetation: VegetationDetail {
            plant_model_range: 0.5,
            plant_visible_range: 0.5,
            plant_density: 0.75,
            grass_range: 0.4,
            grass_density: 0.5,
            focused_grass_density: 0.7,
        },
        people: PeopleDetail {
            most_cars: 30,
            most_drawn: 50,
            visible_range: 110.0,
            shadow_cascades: 1,
            detail_share: 0.6,
        },
        focus: USUAL_FOCUS,
        detail_memory_budget: 320 << 20,
    },
    QualityLevel {
        quality: Quality::Medium,
        title: "Medium",
        upscaling: Upscaling::Quality,
        shadow_map_size: 1536,
        shadow_cascade_count: 4,
        fog_grid_size: [120, 68, 48],
        occlusion_slices: 2,
        occlusion_steps: 3,
        reflection_steps: Some(32),
        reflection_pixel_size: 2,
        cloud_octaves: 5,
        cloud_sun_steps: 2,
        vegetation: VegetationDetail {
            plant_model_range: 0.75,
            plant_visible_range: 0.75,
            plant_density: 1.0,
            grass_range: 0.7,
            grass_density: 0.75,
            focused_grass_density: 0.7,
        },
        people: PeopleDetail {
            most_cars: 50,
            most_drawn: 90,
            visible_range: 170.0,
            shadow_cascades: 2,
            detail_share: 0.8,
        },
        focus: USUAL_FOCUS,
        detail_memory_budget: 640 << 20,
    },
    QualityLevel {
        quality: Quality::High,
        title: "High",
        upscaling: Upscaling::Off,
        shadow_map_size: 2048,
        shadow_cascade_count: 4,
        fog_grid_size: [160, 90, 64],
        occlusion_slices: 2,
        occlusion_steps: 4,
        reflection_steps: Some(48),
        reflection_pixel_size: 1,
        cloud_octaves: 6,
        cloud_sun_steps: 3,
        vegetation: VegetationDetail {
            plant_model_range: 1.0,
            plant_visible_range: 1.0,
            plant_density: 1.0,
            grass_range: 1.0,
            grass_density: 1.0,
            focused_grass_density: 0.7,
        },
        people: PeopleDetail {
            most_cars: 80,
            most_drawn: 150,
            visible_range: 250.0,
            shadow_cascades: 2,
            detail_share: 1.0,
        },
        focus: FocusShape {
            sides: 2.0,
            ..USUAL_FOCUS
        },
        detail_memory_budget: 960 << 20,
    },
    QualityLevel {
        quality: Quality::Ultra,
        title: "Ultra",
        upscaling: Upscaling::Off,
        shadow_map_size: 4096,
        shadow_cascade_count: 4,
        fog_grid_size: [240, 135, 96],
        occlusion_slices: 3,
        occlusion_steps: 6,
        reflection_steps: Some(96),
        reflection_pixel_size: 1,
        cloud_octaves: 7,
        cloud_sun_steps: 5,
        vegetation: VegetationDetail {
            plant_model_range: 1.5,
            plant_visible_range: 1.0,
            plant_density: 1.0,
            grass_range: 1.25,
            grass_density: 1.5,
            focused_grass_density: 0.75,
        },
        people: PeopleDetail {
            most_cars: 120,
            most_drawn: 240,
            visible_range: 350.0,
            shadow_cascades: 3,
            detail_share: 1.4,
        },
        focus: FocusShape {
            sides: 1.7,
            ..USUAL_FOCUS
        },
        detail_memory_budget: 1792 << 20,
    },
];

impl Quality {
    pub fn level(self) -> &'static QualityLevel {
        &QUALITY_LEVELS[self as usize]
    }
}

impl Upscaling {
    pub fn resolution_share(self) -> f64 {
        UPSCALING_MODES[self as usize].resolution_share
    }
}

impl QualityLevel {
    /// Added to every shader module.
    pub fn shader_constants(&self) -> String {
        let [columns, rows, slices] = self.fog_grid_size;
        format!(
            "
const SHADOW_MAP_SIZE: f32 = {}.0;
const CASCADE_COUNT: u32 = {}u;
const FOG_GRID_SIZE = vec3<u32>({columns}u, {rows}u, {slices}u);
const OCCLUSION_SLICE_COUNT: u32 = {}u;
const OCCLUSION_STEP_COUNT: u32 = {}u;
const REFLECTION_STEP_COUNT: u32 = {}u;
const REFLECTION_PIXEL_SIZE: i32 = {};
const CLOUD_OCTAVE_COUNT: u32 = {}u;
const CLOUD_SUN_STEP_COUNT: u32 = {}u;
",
            self.shadow_map_size,
            self.shadow_cascade_count,
            self.occlusion_slices,
            self.occlusion_steps,
            // The pass does not run without them, but its shader divides by their number.
            self.reflection_steps.unwrap_or(1),
            self.reflection_pixel_size,
            self.cloud_octaves,
            self.cloud_sun_steps,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_follow_the_order_of_the_levels_and_their_limits() {
        for (index, level) in QUALITY_LEVELS.iter().enumerate() {
            assert_eq!(level.quality as usize, index);
            assert!((3..=4).contains(&level.shadow_cascade_count));
            assert!(level.vegetation.plant_visible_range <= 1.0);
            assert!(level.vegetation.plant_density <= 1.0);
        }
        for (index, mode) in UPSCALING_MODES.iter().enumerate() {
            assert_eq!(mode.upscaling as usize, index);
        }
    }
}
