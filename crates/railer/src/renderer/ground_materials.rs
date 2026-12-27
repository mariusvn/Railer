//! Textures of the ground and of the track, drawn by assets/materials/generate.py. All are layers of
//! the same two texture arrays, so that a shader can use any of them without changing bind group.

use std::fs;
use std::path::Path;

use anyhow::{Context, ensure};
use wgpu::util::{BufferInitDescriptor, DeviceExt, TextureDataOrder};

use super::fullscreen_pass::create_bind_group;

const DIRECTORY: &str = "content-packs/materials";
const SIGNATURE: [u8; 4] = *b"RLMT";
const VERSION: u32 = 1;
const HEADER_SIZE: usize = 12;
/// Of a BC7 block, which covers 4 texels on each side.
const BLOCK_BYTES: usize = 16;
const ANISOTROPY: u16 = 8;

struct Layer {
    name: &'static str,
    /// Metres that the texture covers. A whole number of them fits in a tile of 1 km.
    period: f32,
    /// The average colour in sRGB, shown when the textures are missing.
    plain_color: [u8; 3],
}

const fn layer(name: &'static str, period: f32, plain_color: [u8; 3]) -> Layer {
    Layer {
        name,
        period,
        plain_color,
    }
}

/// The order must match shaders/ground_materials.wgsl, and the periods generate.py.
const LAYERS: [Layer; 15] = [
    layer("ballast", 2.0, [113, 111, 107]),
    layer("concrete_sleeper", 1.0, [162, 154, 143]),
    layer("rail", 5.0, [203, 203, 203]),
    layer("dry_grass", 2.5, [113, 107, 82]),
    layer("garrigue_soil", 4.0, [142, 121, 101]),
    layer("limestone", 5.0, [155, 151, 143]),
    layer("sand", 2.0, [170, 158, 137]),
    layer("salt_marsh", 5.0, [110, 105, 92]),
    layer("field_soil", 4.0, [141, 125, 106]),
    layer("gravel_path", 2.0, [142, 136, 125]),
    layer("asphalt", 2.5, [99, 98, 96]),
    layer("old_asphalt", 5.0, [126, 123, 117]),
    layer("concrete_slabs", 4.0, [164, 159, 149]),
    layer("paving_stones", 2.5, [150, 143, 132]),
    layer("water_ripples", 5.0, [39, 39, 39]),
];
const RAIL_LAYER: u32 = 2;
/// Metres of rail that its texture covers.
pub const RAIL_PERIOD: f64 = 5.0;

/// All the layers, each with all its levels, one after the other.
struct Textures {
    side: u32,
    color_format: wgpu::TextureFormat,
    surface_format: wgpu::TextureFormat,
    colors: Vec<u8>,
    surfaces: Vec<u8>,
}

pub struct GroundMaterials {
    pub layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
    /// What the colour of the rails is multiplied by. A plain texture, for the static meshes.
    pub rail_view: wgpu::TextureView,
}

impl GroundMaterials {
    /// Without the files, everything keeps its average colour.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let has_compression = device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
        let textures = if has_compression {
            Textures::read(Path::new(DIRECTORY)).unwrap_or_else(|error| {
                log::error!("the ground has no texture: {error:#}");
                Textures::plain()
            })
        } else {
            log::error!("the ground has no texture: this graphics card cannot read BC7");
            Textures::plain()
        };

        let color_texture = textures.upload(device, queue, textures.color_format, &textures.colors);
        let surface_texture =
            textures.upload(device, queue, textures.surface_format, &textures.surfaces);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ground materials"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: ANISOTROPY,
            ..Default::default()
        });
        let sizes = LAYERS.map(|layer| [layer.period, 0.0, 0.0, 0.0]);
        let size_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("ground materials"),
            contents: bytemuck::cast_slice(&sizes),
            usage: wgpu::BufferUsages::UNIFORM,
        });

        let array_type = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let entries: Vec<wgpu::BindGroupLayoutEntry> = (0..)
            .zip([
                array_type,
                array_type,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ])
            .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty,
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ground materials"),
            entries: &entries,
        });
        let whole_view = |texture: &wgpu::Texture| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        let bind_group = create_bind_group(
            device,
            "ground materials",
            &layout,
            &[
                wgpu::BindingResource::TextureView(&whole_view(&color_texture)),
                wgpu::BindingResource::TextureView(&whole_view(&surface_texture)),
                wgpu::BindingResource::Sampler(&sampler),
                size_buffer.as_entire_binding(),
            ],
        );
        Self {
            layout,
            bind_group,
            rail_view: color_texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("rail"),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: RAIL_LAYER,
                array_layer_count: Some(1),
                ..Default::default()
            }),
        }
    }
}

impl Textures {
    fn read(directory: &Path) -> anyhow::Result<Self> {
        let mut textures = Self {
            side: 0,
            color_format: wgpu::TextureFormat::Bc7RgbaUnormSrgb,
            surface_format: wgpu::TextureFormat::Bc7RgbaUnorm,
            colors: Vec::new(),
            surfaces: Vec::new(),
        };
        for layer in &LAYERS {
            let path = directory.join(format!("{}.material", layer.name));
            fs::read(&path)
                .map_err(anyhow::Error::from)
                .and_then(|bytes| textures.add_layer(&bytes))
                .with_context(|| format!("invalid file {}", path.display()))?;
        }
        Ok(textures)
    }

    fn add_layer(&mut self, bytes: &[u8]) -> anyhow::Result<()> {
        let (header, blocks) = bytes
            .split_first_chunk::<HEADER_SIZE>()
            .context("the file is too short")?;
        let [signature, version, side] =
            std::array::from_fn(|field| [0, 1, 2, 3].map(|byte| header[field * 4 + byte]));
        ensure!(signature == SIGNATURE, "this is not a material");
        let version = u32::from_le_bytes(version);
        ensure!(
            version == VERSION,
            "version: this game reads version {VERSION}, got {version}"
        );
        let side = u32::from_le_bytes(side);
        ensure!(
            side.is_power_of_two() && (4..=8192).contains(&side),
            "side: expected a power of 2 from 4 to 8192, got {side}"
        );
        ensure!(
            self.side == 0 || self.side == side,
            "side: expected {} like the other materials, got {side}",
            self.side
        );
        let texture_size = compressed_size(side);
        ensure!(
            blocks.len() == 2 * texture_size,
            "expected {} bytes after the header, got {}",
            2 * texture_size,
            blocks.len()
        );
        let (color, surface) = blocks.split_at(texture_size);
        self.side = side;
        self.colors.extend(color);
        self.surfaces.extend(surface);
        Ok(())
    }

    fn plain() -> Self {
        Self {
            side: 1,
            color_format: wgpu::TextureFormat::Rgba8UnormSrgb,
            surface_format: wgpu::TextureFormat::Rgba8Unorm,
            colors: LAYERS
                .iter()
                .flat_map(|layer| {
                    let [red, green, blue] = layer.plain_color;
                    [red, green, blue, 128]
                })
                .collect(),
            surfaces: [128, 128, 230, 255].repeat(LAYERS.len()),
        }
    }

    fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        texels: &[u8],
    ) -> wgpu::Texture {
        device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("ground materials"),
                size: wgpu::Extent3d {
                    width: self.side,
                    height: self.side,
                    depth_or_array_layers: LAYERS.len() as u32,
                },
                mip_level_count: self.side.ilog2() + 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::LayerMajor,
            texels,
        )
    }
}

/// Of a BC7 texture with all its levels. The smallest ones still take a whole block.
fn compressed_size(side: u32) -> usize {
    (0..=side.ilog2())
        .map(|level| (side >> level).div_ceil(4).pow(2) as usize * BLOCK_BYTES)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_continue_from_one_tile_to_the_next() {
        for layer in &LAYERS {
            let repetitions = 1000.0 / layer.period;
            assert_eq!(repetitions, repetitions.round(), "{}", layer.name);
        }
        assert_eq!(LAYERS[RAIL_LAYER as usize].name, "rail");
        assert_eq!(f64::from(LAYERS[RAIL_LAYER as usize].period), RAIL_PERIOD);
    }

    #[test]
    fn a_truncated_material_is_refused() {
        let mut bytes = [SIGNATURE, VERSION.to_le_bytes(), 4_u32.to_le_bytes()].concat();
        // 4, 2 and 1 texels: one block each, for both textures.
        bytes.resize(HEADER_SIZE + 6 * BLOCK_BYTES, 0);
        assert!(Textures::plain().add_layer(&bytes).is_err(), "other side");
        let mut textures = Textures {
            side: 0,
            ..Textures::plain()
        };
        assert!(textures.add_layer(&bytes).is_ok());
        assert!(textures.add_layer(&bytes[..bytes.len() - 1]).is_err());
    }
}
