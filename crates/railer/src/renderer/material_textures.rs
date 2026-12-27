//! Base colour textures of the models, on the GPU.

use anyhow::{bail, ensure};
use gltf::image::{Data as ImageData, Format as ImageFormat};

use super::fullscreen_pass::{FullscreenPass, create_bind_group};
use super::pipelines::{BindGroupLayouts, Pipelines};

pub const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Of the view the interface draws on: it encodes sRGB by itself.
pub const SCREEN_DRAWING_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Keeps the sides of a train sharp when they are seen at an angle.
const ANISOTROPY: u16 = 16;

pub struct MaterialTextures {
    sampler: wgpu::Sampler,
    /// For the materials without a texture.
    pub white: wgpu::BindGroup,
}

/// The image of a screen of the cab.
pub struct ScreenTexture {
    pub texture: wgpu::Texture,
    pub bind_group: wgpu::BindGroup,
}

impl ScreenTexture {
    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }
}

impl MaterialTextures {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("base colour"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..Default::default()
        });
        let white_texture = create_texture(device, 1, 1, 1);
        write_pixels(queue, &white_texture, &[255; 4]);
        let white = bind_texture(device, layout, &white_texture, &sampler);
        Self { sampler, white }
    }

    /// Computes the smaller levels too.
    pub fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: &BindGroupLayouts,
        pipelines: &Pipelines,
        image: &ImageData,
    ) -> anyhow::Result<wgpu::BindGroup> {
        let largest_side = image.width.max(image.height);
        let limit = device.limits().max_texture_dimension_2d;
        ensure!(
            largest_side <= limit,
            "the texture is too large: {}x{}, at most {limit} on each side",
            image.width,
            image.height
        );
        let level_count = mip_level_count(image.width, image.height);
        let texture = create_texture(device, image.width, image.height, level_count);
        write_pixels(queue, &texture, &to_rgba(image)?);

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("mipmaps"),
        });
        encode_mipmaps(device, &mut encoder, layouts, pipelines, &texture);
        queue.submit([encoder.finish()]);
        Ok(bind_texture(
            device,
            &layouts.material,
            &texture,
            &self.sampler,
        ))
    }

    /// Black until something is drawn on it.
    pub fn create_screen(
        &self,
        device: &wgpu::Device,
        layouts: &BindGroupLayouts,
        [width, height]: [u32; 2],
    ) -> ScreenTexture {
        let texture = create_texture(device, width, height, mip_level_count(width, height));
        ScreenTexture {
            bind_group: bind_texture(device, &layouts.material, &texture, &self.sampler),
            texture,
        }
    }
}

/// Fills the smaller levels from the largest one.
pub fn encode_mipmaps(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    layouts: &BindGroupLayouts,
    pipelines: &Pipelines,
    texture: &wgpu::Texture,
) {
    let level_view = |base_mip_level| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    };
    for level in 1..texture.mip_level_count() {
        let larger_level = create_bind_group(
            device,
            "mipmap",
            &layouts.input_image,
            &[wgpu::BindingResource::TextureView(&level_view(level - 1))],
        );
        FullscreenPass {
            label: "mipmap",
            pipeline: &pipelines.mipmap,
            bind_groups: &[&larger_level],
            outputs: &[&level_view(level)],
            timestamp_writes: None,
        }
        .encode(encoder);
    }
}

fn mip_level_count(width: u32, height: u32) -> u32 {
    width.max(height).ilog2() + 1
}

fn create_texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    mip_level_count: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("base colour"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TEXTURE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[SCREEN_DRAWING_FORMAT],
    })
}

fn write_pixels(queue: &wgpu::Queue, texture: &wgpu::Texture, rgba: &[u8]) {
    queue.write_texture(
        texture.as_image_copy(),
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texture.width() * 4),
            rows_per_image: None,
        },
        texture.size(),
    );
}

fn bind_texture(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    create_bind_group(
        device,
        "base colour",
        layout,
        &[
            wgpu::BindingResource::TextureView(&view),
            wgpu::BindingResource::Sampler(sampler),
        ],
    )
}

fn to_rgba(image: &ImageData) -> anyhow::Result<Vec<u8>> {
    let pixels = &image.pixels;
    Ok(match image.format {
        ImageFormat::R8G8B8A8 => pixels.clone(),
        ImageFormat::R8G8B8 => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[red, green, blue]| [red, green, blue, 255])
            .collect(),
        ImageFormat::R8 => pixels
            .iter()
            .flat_map(|&grey| [grey, grey, grey, 255])
            .collect(),
        ImageFormat::R8G8 => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[grey, alpha]| [grey, grey, grey, alpha])
            .collect(),
        format => bail!("unsupported pixels {format:?}: expected an image with 8 bits per channel"),
    })
}
