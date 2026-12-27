//! The ordered list of rendering passes, and the images they exchange.

use super::texture_pool::{TextureKey, TexturePool};

/// Goal for the whole frame, see docs/RENDERING.md.
pub const GPU_BUDGET_MILLISECONDS: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Scene,
    SafetyNet,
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
    pub outputs: &'static [FrameImage],
}

pub const PASS_COUNT: usize = 4;

pub static PASSES: [PassDescription; PASS_COUNT] = [
    PassDescription {
        pass: Pass::Scene,
        name: "scene",
        title: "Scene",
        when_off: WhenOff::Unavailable,
        inputs: &[],
        outputs: &[FrameImage::Color, FrameImage::Depth],
    },
    PassDescription {
        pass: Pass::SafetyNet,
        name: "safety_net",
        title: "Safety net",
        when_off: WhenOff::Skipped,
        inputs: &[FrameImage::Color],
        outputs: &[FrameImage::Color],
    },
    PassDescription {
        pass: Pass::ToneMapping,
        name: "tone_mapping",
        title: "Tone mapping",
        when_off: WhenOff::Simplified,
        inputs: &[FrameImage::Color],
        outputs: &[FrameImage::Display],
    },
    PassDescription {
        pass: Pass::Interface,
        name: "interface",
        title: "Interface",
        when_off: WhenOff::Unavailable,
        inputs: &[],
        outputs: &[FrameImage::Display],
    },
];

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The current version of each image while a frame is encoded.
pub struct FrameImages {
    pub width: u32,
    pub height: u32,
    color: Option<wgpu::TextureView>,
    depth: Option<wgpu::TextureView>,
    display: wgpu::TextureView,
}

impl FrameImages {
    pub fn new(display: wgpu::TextureView) -> Self {
        let wgpu::Extent3d { width, height, .. } = display.texture().size();
        Self {
            width,
            height,
            color: None,
            depth: None,
            display,
        }
    }

    pub fn read(&self, image: FrameImage) -> &wgpu::TextureView {
        match image {
            FrameImage::Color => self.color.as_ref(),
            FrameImage::Depth => self.depth.as_ref(),
            FrameImage::Display => Some(&self.display),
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
        let (format, usage) = match image {
            FrameImage::Color => (
                COLOR_FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            ),
            FrameImage::Depth => (DEPTH_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT),
            FrameImage::Display => return self.display.clone(),
        };
        let key = TextureKey {
            width: self.width,
            height: self.height,
            format,
            usage,
        };
        texture_pool.acquire(device, key)
    }

    pub fn finish_write(
        &mut self,
        image: FrameImage,
        view: wgpu::TextureView,
        texture_pool: &mut TexturePool,
    ) {
        let current = match image {
            FrameImage::Color => &mut self.color,
            FrameImage::Depth => &mut self.depth,
            FrameImage::Display => return,
        };
        if let Some(previous) = current.replace(view) {
            texture_pool.release(&previous);
        }
    }

    pub fn release_all(self, texture_pool: &mut TexturePool) {
        for view in [self.color, self.depth].into_iter().flatten() {
            texture_pool.release(&view);
        }
    }
}
