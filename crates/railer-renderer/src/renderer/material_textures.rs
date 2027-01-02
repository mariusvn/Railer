//! Base colour textures of the models, on the GPU. They are all bound at once when the graphics card
//! can do it. Otherwise, the draws are sorted by texture. The textures of the surfaces are always bound
//! with them.

use anyhow::{bail, ensure};
use gltf::image::{Data as ImageData, Format as ImageFormat};

use super::fullscreen_pass::{FullscreenPass, create_bind_group};
use super::model_surfaces::SurfaceTextures;
use super::painted_textures::PaintedTextures;
use super::pipelines::{BindGroupLayouts, Pipelines};
use super::surface_gate::submit_aside;

pub const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Of the view the interface draws on: it encodes sRGB by itself.
pub const SCREEN_DRAWING_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Keeps the sides of a train sharp when they are seen at an angle.
const ANISOTROPY: u16 = 16;

/// What it takes to bind all the textures at once.
pub const TEXTURE_ARRAY_FEATURES: wgpu::Features = wgpu::Features::TEXTURE_BINDING_ARRAY
    .union(wgpu::Features::SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING)
    .union(wgpu::Features::PARTIALLY_BOUND_BINDING_ARRAY);
/// When they are bound at once. A route of 200 km with all its stations needs more than 1024.
pub const TEXTURE_ARRAY_LENGTH: u32 = 4096;

/// Place of the texture of the materials that have none.
pub const WHITE_TEXTURE: u32 = 0;

/// Of each place in `MaterialTextures::record`. Must match shaders/mesh.wgsl.
const PLACE_BITS: u32 = 16;
const _: () = assert!(TEXTURE_ARRAY_LENGTH <= 1 << PLACE_BITS);

/// Those of a material.
#[derive(Clone, Copy, Default)]
pub struct TexturePlaces {
    /// The white texture without an image.
    pub color: u32,
    /// Only for a painted material: normal, roughness and metallic, then the occlusion, in the alpha
    /// of the painted colour. The white texture otherwise.
    pub details: u32,
    pub occlusion: u32,
}

/// Those of a material, on the graphics card but not in `MaterialTextures` yet.
#[derive(Default)]
pub struct UploadedTextures {
    /// The colours, then the details.
    pub painted: Option<[wgpu::Texture; 2]>,
    /// Replaces the painted colour.
    pub color: Option<wgpu::Texture>,
}

/// Any thread can use it.
#[derive(Clone)]
pub struct MaterialUploader {
    device: wgpu::Device,
    queue: wgpu::Queue,
    is_array: bool,
    image_layout: wgpu::BindGroupLayout,
    mipmap_pipeline: wgpu::RenderPipeline,
}

/// A texture is known by its place in the list.
pub struct MaterialTextures {
    sampler: wgpu::Sampler,
    surfaces: SurfaceTextures,
    is_array: bool,
    views: Vec<wgpu::TextureView>,
    /// Hold the white texture.
    free_places: Vec<u32>,
    /// A single one with an array, otherwise one per texture.
    bind_groups: Vec<wgpu::BindGroup>,
    are_bind_groups_outdated: bool,
}

/// The image of a screen of the cab.
pub struct ScreenTexture {
    pub texture: wgpu::Texture,
    /// Among the material textures.
    pub place: u32,
}

impl ScreenTexture {
    pub fn size(&self) -> [u32; 2] {
        [self.texture.width(), self.texture.height()]
    }
}

impl MaterialTextures {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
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
        Self {
            sampler,
            surfaces: SurfaceTextures::new(device, queue),
            is_array: device.features().contains(TEXTURE_ARRAY_FEATURES),
            views: vec![white_texture.create_view(&wgpu::TextureViewDescriptor::default())],
            free_places: Vec::new(),
            bind_groups: Vec::new(),
            are_bind_groups_outdated: true,
        }
    }

    fn add(&mut self, texture: &wgpu::Texture) -> u32 {
        self.add_view(texture.create_view(&wgpu::TextureViewDescriptor::default()))
    }

    pub fn add_view(&mut self, view: wgpu::TextureView) -> u32 {
        let place = match self.free_places.pop() {
            Some(place) => {
                self.views[place as usize] = view;
                place
            }
            None if self.is_array && self.views.len() >= TEXTURE_ARRAY_LENGTH as usize => {
                log::error!("a texture stays white: there are already {TEXTURE_ARRAY_LENGTH}");
                return WHITE_TEXTURE;
            }
            None => {
                self.views.push(view);
                self.views.len() as u32 - 1
            }
        };
        self.are_bind_groups_outdated = true;
        place
    }

    pub fn remove(&mut self, place: u32) {
        if place != WHITE_TEXTURE {
            self.views[place as usize] = self.views[WHITE_TEXTURE as usize].clone();
            self.free_places.push(place);
            self.are_bind_groups_outdated = true;
        }
    }

    pub fn remove_all(&mut self, places: TexturePlaces) {
        self.remove(places.color);
        self.remove(places.details);
        if places.occlusion != places.color {
            self.remove(places.occlusion);
        }
    }

    /// For the shader: the colour and the details, then the occlusion, to be added to the first number
    /// of the surface, which leaves these bits free.
    pub fn record(&self, places: TexturePlaces) -> [u32; 2] {
        if self.is_array {
            [
                places.color | (places.details << PLACE_BITS),
                places.occlusion << PLACE_BITS,
            ]
        } else {
            [WHITE_TEXTURE, 0]
        }
    }

    /// The painted colour is the colour of the material, unless `color` replaces it.
    pub fn add_uploaded(&mut self, uploaded: &UploadedTextures) -> TexturePlaces {
        let mut places = TexturePlaces::default();
        if let Some([colors, details]) = &uploaded.painted {
            let color = self.add(colors);
            places = TexturePlaces {
                color,
                details: self.add(details),
                occlusion: color,
            };
        }
        if let Some(color) = &uploaded.color {
            places.color = self.add(color);
        }
        places
    }

    /// To be called before the textures are drawn, once those of the frame are known.
    pub fn update_bind_groups(&mut self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout) {
        if !std::mem::take(&mut self.are_bind_groups_outdated) {
            return;
        }
        let bind = |texture| {
            let resources = [
                texture,
                wgpu::BindingResource::Sampler(&self.sampler),
                wgpu::BindingResource::TextureView(&self.surfaces.colors),
                wgpu::BindingResource::TextureView(&self.surfaces.details),
                wgpu::BindingResource::Sampler(&self.surfaces.sampler),
            ];
            create_bind_group(device, "materials", layout, &resources)
        };
        self.bind_groups = if self.is_array {
            let views: Vec<&wgpu::TextureView> = self.views.iter().collect();
            vec![bind(wgpu::BindingResource::TextureViewArray(&views))]
        } else {
            self.views
                .iter()
                .map(|view| bind(wgpu::BindingResource::TextureView(view)))
                .collect()
        };
    }

    /// Draws with different buckets need different bind groups.
    pub fn bucket(&self, place: u32) -> usize {
        if self.is_array { 0 } else { place as usize }
    }

    pub fn bind_group(&self, bucket: usize) -> &wgpu::BindGroup {
        &self.bind_groups[bucket]
    }

    /// Black until something is drawn on it.
    pub fn create_screen(
        &mut self,
        device: &wgpu::Device,
        [width, height]: [u32; 2],
    ) -> ScreenTexture {
        let texture = create_texture(device, width, height, mip_level_count(width, height));
        ScreenTexture {
            place: self.add(&texture),
            texture,
        }
    }
}

impl MaterialUploader {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layouts: &BindGroupLayouts,
        pipelines: &Pipelines,
    ) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            is_array: device.features().contains(TEXTURE_ARRAY_FEATURES),
            image_layout: layouts.input_image.clone(),
            mipmap_pipeline: pipelines.mipmap.clone(),
        }
    }

    /// The colours, then the details.
    pub fn upload_painted(&self, painted: &PaintedTextures) -> anyhow::Result<[wgpu::Texture; 2]> {
        ensure!(
            self.is_array,
            "this graphics card cannot use enough textures at once"
        );
        let textures = painted.upload(&self.device, &self.queue)?;
        // Frees the upload memory.
        submit_aside(&self.queue, None);
        Ok(textures)
    }

    /// Computes the smaller levels too.
    pub fn upload_color(&self, image: &ImageData) -> anyhow::Result<wgpu::Texture> {
        let largest_side = image.width.max(image.height);
        let limit = self.device.limits().max_texture_dimension_2d;
        ensure!(
            largest_side <= limit,
            "the texture is too large: {}x{}, at most {limit} on each side",
            image.width,
            image.height
        );
        let level_count = mip_level_count(image.width, image.height);
        let texture = create_texture(&self.device, image.width, image.height, level_count);
        write_pixels(&self.queue, &texture, &to_rgba(image)?);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mipmaps"),
            });
        self.encode_mipmaps(&mut encoder, &texture);
        submit_aside(&self.queue, Some(encoder.finish()));
        Ok(texture)
    }

    /// Fills the smaller levels from the largest one.
    pub fn encode_mipmaps(&self, encoder: &mut wgpu::CommandEncoder, texture: &wgpu::Texture) {
        let level_view = |base_mip_level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        for level in 1..texture.mip_level_count() {
            let larger_level = create_bind_group(
                &self.device,
                "mipmap",
                &self.image_layout,
                &[wgpu::BindingResource::TextureView(&level_view(level - 1))],
            );
            FullscreenPass {
                label: "mipmap",
                pipeline: &self.mipmap_pipeline,
                bind_groups: &[&larger_level],
                outputs: &[&level_view(level)],
                timestamp_writes: None,
            }
            .encode(encoder);
        }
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
