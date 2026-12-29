//! The ordered list of rendering passes, and the images they exchange.

use super::shadows::CONTACT_SHADOW_FORMAT;
use super::texture_pool::{TextureKey, TexturePool};

/// Goal for the whole frame, see docs/RENDERING.md.
pub const GPU_BUDGET_MILLISECONDS: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Atmosphere,
    Shadows,
    Fog,
    Geometry,
    WetSurfaces,
    AmbientOcclusion,
    ContactShadows,
    Lighting,
    Lamps,
    Clouds,
    Reflections,
    Transparent,
    SafetyNet,
    TemporalAntiAliasing,
    Exposure,
    SignalLights,
    DepthOfField,
    MotionBlur,
    Rain,
    Windscreen,
    Bloom,
    LocalExposure,
    ColorGrading,
    ToneMapping,
    Interface,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhenOff {
    /// Without it there is no image, so it cannot be switched off.
    Unavailable,
    /// The next pass reads the image this one would have read.
    Skipped,
    /// The pass runs without its effect, because the next images depend on it.
    Simplified,
}

/// An image exchanged between passes. Writing one replaces its previous content.
#[derive(Clone, Copy, Debug)]
pub enum FrameImage {
    /// Linear light, already exposed.
    Color,
    Depth,
    /// The next three hold the surfaces, see shaders/geometry_buffer.wgsl.
    BaseColor,
    Normal,
    Material,
    /// How far each pixel moved since the previous frame.
    Motion,
    /// Share of the sky seen by each pixel.
    AmbientOcclusion,
    /// Share of the sun that small nearby details let through.
    ContactShadows,
    /// What the window or the screenshot shows, encoded in sRGB.
    Display,
}

pub struct PassDescription {
    pub pass: Pass,
    /// Identifier in the control API.
    pub name: &'static str,
    pub title: &'static str,
    pub when_off: WhenOff,
    pub inputs: &'static [FrameImage],
    /// Images drawn over, which keep the rest of their content.
    pub updates: &'static [FrameImage],
    pub outputs: &'static [FrameImage],
}

pub const PASS_COUNT: usize = 25;

pub static PASSES: [PassDescription; PASS_COUNT] = [
    PassDescription {
        pass: Pass::Atmosphere,
        name: "atmosphere",
        title: "Atmosphere",
        when_off: WhenOff::Simplified,
        inputs: &[],
        updates: &[],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::Shadows,
        name: "shadows",
        title: "Shadows",
        when_off: WhenOff::Simplified,
        inputs: &[],
        updates: &[],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::Fog,
        name: "fog",
        title: "Fog",
        when_off: WhenOff::Skipped,
        inputs: &[],
        updates: &[],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::Geometry,
        name: "geometry",
        title: "Geometry",
        when_off: WhenOff::Unavailable,
        inputs: &[],
        updates: &[],
        outputs: &[
            FrameImage::BaseColor,
            FrameImage::Normal,
            FrameImage::Material,
            FrameImage::Motion,
            FrameImage::Depth,
        ],
    },
    PassDescription {
        pass: Pass::WetSurfaces,
        name: "wet_surfaces",
        title: "Wet surfaces",
        when_off: WhenOff::Skipped,
        inputs: &[
            FrameImage::BaseColor,
            FrameImage::Normal,
            FrameImage::Material,
            FrameImage::Depth,
        ],
        updates: &[],
        outputs: &[
            FrameImage::BaseColor,
            FrameImage::Normal,
            FrameImage::Material,
        ],
    },
    PassDescription {
        pass: Pass::AmbientOcclusion,
        name: "ambient_occlusion",
        title: "Ambient occlusion",
        when_off: WhenOff::Simplified,
        inputs: &[FrameImage::Depth, FrameImage::Normal],
        updates: &[],
        outputs: &[FrameImage::AmbientOcclusion],
    },
    PassDescription {
        pass: Pass::ContactShadows,
        name: "contact_shadows",
        title: "Contact shadows",
        when_off: WhenOff::Simplified,
        inputs: &[FrameImage::Depth],
        updates: &[],
        outputs: &[FrameImage::ContactShadows],
    },
    PassDescription {
        pass: Pass::Lighting,
        name: "lighting",
        title: "Lighting",
        when_off: WhenOff::Unavailable,
        inputs: &[
            FrameImage::BaseColor,
            FrameImage::Normal,
            FrameImage::Material,
            FrameImage::Depth,
            FrameImage::AmbientOcclusion,
            FrameImage::ContactShadows,
        ],
        updates: &[],
        outputs: &[FrameImage::Color],
    },
    PassDescription {
        pass: Pass::Lamps,
        name: "lamps",
        title: "Lamps",
        when_off: WhenOff::Skipped,
        inputs: &[
            FrameImage::BaseColor,
            FrameImage::Normal,
            FrameImage::Material,
            FrameImage::Depth,
            FrameImage::AmbientOcclusion,
            FrameImage::ContactShadows,
        ],
        updates: &[FrameImage::Color],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::Clouds,
        name: "clouds",
        title: "Clouds",
        when_off: WhenOff::Skipped,
        inputs: &[],
        updates: &[FrameImage::Color, FrameImage::Depth],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::Reflections,
        name: "reflections",
        title: "Reflections",
        when_off: WhenOff::Skipped,
        inputs: &[
            FrameImage::BaseColor,
            FrameImage::Normal,
            FrameImage::Material,
            FrameImage::Depth,
            FrameImage::AmbientOcclusion,
        ],
        updates: &[FrameImage::Color],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::Transparent,
        name: "transparent",
        title: "Glass and wires",
        when_off: WhenOff::Skipped,
        inputs: &[],
        updates: &[FrameImage::Color, FrameImage::Motion, FrameImage::Depth],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::SafetyNet,
        name: "safety_net",
        title: "Safety net",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Color],
        updates: &[],
        outputs: &[FrameImage::Color],
    },
    PassDescription {
        pass: Pass::TemporalAntiAliasing,
        name: "temporal_anti_aliasing",
        title: "Anti-aliasing",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Color, FrameImage::Depth, FrameImage::Motion],
        updates: &[],
        outputs: &[FrameImage::Color],
    },
    PassDescription {
        pass: Pass::Exposure,
        name: "exposure",
        title: "Auto exposure",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Color],
        updates: &[],
        outputs: &[],
    },
    // At the size shown and without jitter, or the smallest ones would flicker.
    PassDescription {
        pass: Pass::SignalLights,
        name: "signal_lights",
        title: "Signal lights",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Depth],
        updates: &[FrameImage::Color],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::DepthOfField,
        name: "depth_of_field",
        title: "Depth of field",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Color, FrameImage::Depth],
        updates: &[],
        outputs: &[FrameImage::Color],
    },
    PassDescription {
        pass: Pass::MotionBlur,
        name: "motion_blur",
        title: "Motion blur",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Color, FrameImage::Depth, FrameImage::Motion],
        updates: &[],
        outputs: &[FrameImage::Color],
    },
    // After the passes that follow the landscape: neither a falling drop nor one on the glass moves
    // like what is seen behind it.
    PassDescription {
        pass: Pass::Rain,
        name: "rain",
        title: "Rain",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Depth],
        updates: &[FrameImage::Color],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::Windscreen,
        name: "windscreen",
        title: "Windscreen",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Color, FrameImage::Depth],
        updates: &[],
        outputs: &[FrameImage::Color],
    },
    PassDescription {
        pass: Pass::Bloom,
        name: "bloom",
        title: "Bloom",
        when_off: WhenOff::Skipped,
        inputs: &[],
        updates: &[FrameImage::Color],
        outputs: &[],
    },
    PassDescription {
        pass: Pass::LocalExposure,
        name: "local_exposure",
        title: "Local exposure",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Color],
        updates: &[],
        outputs: &[FrameImage::Color],
    },
    PassDescription {
        pass: Pass::ColorGrading,
        name: "color_grading",
        title: "Colour grading",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Color],
        updates: &[],
        outputs: &[FrameImage::Color],
    },
    PassDescription {
        pass: Pass::ToneMapping,
        name: "tone_mapping",
        title: "Tone mapping",
        when_off: WhenOff::Simplified,
        inputs: &[FrameImage::Color],
        updates: &[],
        outputs: &[FrameImage::Display],
    },
    PassDescription {
        pass: Pass::Interface,
        name: "interface",
        title: "Interface",
        when_off: WhenOff::Unavailable,
        inputs: &[],
        updates: &[FrameImage::Display],
        outputs: &[],
    },
];

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const BASE_COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
pub const MATERIAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const MOTION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
pub const AMBIENT_OCCLUSION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

const POOLED_IMAGE_COUNT: usize = FrameImage::Display as usize;

impl FrameImage {
    /// Nothing for the display, whose texture comes from the window or from the screenshot.
    fn pooled_format(self) -> Option<wgpu::TextureFormat> {
        match self {
            FrameImage::Color => Some(COLOR_FORMAT),
            FrameImage::Depth => Some(DEPTH_FORMAT),
            FrameImage::BaseColor => Some(BASE_COLOR_FORMAT),
            FrameImage::Normal => Some(NORMAL_FORMAT),
            FrameImage::Material => Some(MATERIAL_FORMAT),
            FrameImage::Motion => Some(MOTION_FORMAT),
            FrameImage::AmbientOcclusion => Some(AMBIENT_OCCLUSION_FORMAT),
            FrameImage::ContactShadows => Some(CONTACT_SHADOW_FORMAT),
            FrameImage::Display => None,
        }
    }
}

/// The current version of each image while a frame is encoded.
pub struct FrameImages {
    /// Of the next images written.
    pub width: u32,
    pub height: u32,
    pooled: [Option<wgpu::TextureView>; POOLED_IMAGE_COUNT],
    /// Missing for the frames of a screenshot that are only accumulated.
    display: Option<wgpu::TextureView>,
}

impl FrameImages {
    pub fn new(width: u32, height: u32, display: Option<wgpu::TextureView>) -> Self {
        Self {
            width,
            height,
            pooled: [const { None }; POOLED_IMAGE_COUNT],
            display,
        }
    }

    pub fn read(&self, image: FrameImage) -> &wgpu::TextureView {
        match image {
            FrameImage::Display => self.display.as_ref(),
            _ => self.pooled[image as usize].as_ref(),
        }
        .expect("the pass list writes an image before reading it")
    }

    /// Gives the texture to write. `read` returns the previous version until `finish_write`.
    pub fn begin_write(
        &self,
        image: FrameImage,
        device: &wgpu::Device,
        texture_pool: &mut TexturePool,
    ) -> wgpu::TextureView {
        match image.pooled_format() {
            Some(format) => {
                let key = TextureKey {
                    width: self.width,
                    height: self.height,
                    format,
                };
                texture_pool.acquire(device, key)
            }
            None => self.read(image).clone(),
        }
    }

    pub fn finish_write(
        &mut self,
        image: FrameImage,
        view: wgpu::TextureView,
        texture_pool: &mut TexturePool,
    ) {
        if let Some(current) = self.pooled.get_mut(image as usize)
            && let Some(previous) = current.replace(view)
        {
            texture_pool.release(&previous);
        }
    }

    pub fn release_all(self, texture_pool: &mut TexturePool) {
        for view in self.pooled.into_iter().flatten() {
            texture_pool.release(&view);
        }
    }
}
