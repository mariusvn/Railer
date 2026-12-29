//! Textures of the ground and of the track, drawn by assets/materials/generate.py. All are layers of
//! the same two texture arrays, so that a shader can use any of them without changing bind group. The
//! files of model_surfaces.rs are read the same way.

use std::fs;
use std::path::Path;

use anyhow::{Context, ensure};
use wgpu::util::{BufferInitDescriptor, DeviceExt, TextureDataOrder};

use super::fullscreen_pass::create_bind_group;

const DIRECTORY: &str = "content-packs/materials";
const SIGNATURE: [u8; 4] = *b"RLMT";
/// Of the files with compressed textures.
const VERSION: u32 = 1;
/// Of a BC7 block, which covers 4 texels on each side.
const BLOCK_BYTES: usize = 16;
const ANISOTROPY: u16 = 8;

struct Layer {
    name: &'static str,
    /// Metres that the texture covers. A whole number of them fits in a tile of 1 km.
    period: f32,
    /// Metres between its lowest and its highest points, for the parallax and the small shadows of the
    /// ground. 0 without them.
    relief: f32,
    /// The average colour in sRGB, shown when the textures are missing.
    plain_color: [u8; 3],
}

const fn layer(name: &'static str, period: f32, plain_color: [u8; 3]) -> Layer {
    Layer {
        name,
        period,
        relief: 0.0,
        plain_color,
    }
}

impl Layer {
    const fn with_relief(self, relief: f32) -> Self {
        Self { relief, ..self }
    }
}

/// The order must match shaders/ground_materials.wgsl, and the periods generate.py.
const LAYERS: [Layer; 23] = [
    layer("ballast", 2.0, [113, 111, 107]),
    layer("concrete_sleeper", 1.0, [162, 154, 143]),
    layer("rail", 5.0, [203, 203, 203]),
    layer("dry_grass", 2.5, [113, 107, 82]).with_relief(0.04),
    layer("garrigue_soil", 4.0, [142, 121, 101]).with_relief(0.06),
    layer("limestone", 5.0, [155, 151, 143]).with_relief(0.12),
    layer("sand", 2.0, [170, 158, 137]),
    layer("salt_marsh", 5.0, [110, 105, 92]).with_relief(0.05),
    layer("field_soil", 4.0, [141, 125, 106]).with_relief(0.08),
    layer("gravel_path", 2.0, [142, 136, 125]).with_relief(0.025),
    layer("asphalt", 2.5, [99, 98, 96]),
    layer("old_asphalt", 5.0, [126, 123, 117]),
    layer("concrete_slabs", 4.0, [164, 159, 149]),
    layer("paving_stones", 2.5, [150, 143, 132]),
    layer("water_ripples", 5.0, [39, 39, 39]),
    layer("ploughed_soil", 4.0, [120, 104, 88]).with_relief(0.13),
    layer("crop_rows", 2.5, [150, 134, 104]).with_relief(0.05),
    layer("meadow", 2.5, [112, 108, 76]).with_relief(0.04),
    layer("withered_grass", 2.0, [140, 126, 98]).with_relief(0.04),
    layer("green_grass", 1.25, [88, 96, 62]).with_relief(0.04),
    layer("leaf_litter", 2.5, [96, 84, 64]).with_relief(0.04),
    layer("pine_litter", 2.0, [116, 94, 72]).with_relief(0.03),
    layer("stony_soil", 3.125, [136, 120, 100]).with_relief(0.07),
];
const RAIL_LAYER: u32 = 2;

/// Materials of the same folder, each with all its levels, one after the other.
pub struct MaterialLayers {
    count: u32,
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
        let layers = LAYERS.map(|layer| (layer.name, layer.plain_color));
        let [color_texture, surface_texture] =
            MaterialLayers::load(device, "the ground", Path::new(DIRECTORY), &layers)
                .upload(device, queue);
        let sampler = create_material_sampler(device);
        let sizes = LAYERS.map(|layer| [layer.period, layer.relief, 0.0, 0.0]);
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
        let bind_group = create_bind_group(
            device,
            "ground materials",
            &layout,
            &[
                wgpu::BindingResource::TextureView(&array_view(&color_texture)),
                wgpu::BindingResource::TextureView(&array_view(&surface_texture)),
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

/// Repeats the texture.
pub fn create_material_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("materials"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: ANISOTROPY,
        ..Default::default()
    })
}

/// Of all the layers.
pub fn array_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

impl MaterialLayers {
    /// Each layer has the name of its file, and the colour in sRGB that it takes when a file is
    /// missing. `owner` is what has these materials.
    pub fn load(
        device: &wgpu::Device,
        owner: &str,
        directory: &Path,
        layers: &[(&str, [u8; 3])],
    ) -> Self {
        let has_compression = device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
        if !has_compression {
            log::error!("no texture for {owner}: this graphics card cannot read BC7");
            return Self::plain(layers);
        }
        Self::read(directory, layers).unwrap_or_else(|error| {
            log::error!("no texture for {owner}: {error:#}");
            Self::plain(layers)
        })
    }

    fn read(directory: &Path, layers: &[(&str, [u8; 3])]) -> anyhow::Result<Self> {
        let mut materials = Self {
            count: 0,
            side: 0,
            color_format: wgpu::TextureFormat::Bc7RgbaUnormSrgb,
            surface_format: wgpu::TextureFormat::Bc7RgbaUnorm,
            colors: Vec::new(),
            surfaces: Vec::new(),
        };
        for (name, _) in layers {
            let path = directory.join(format!("{name}.material"));
            fs::read(&path)
                .map_err(anyhow::Error::from)
                .and_then(|bytes| materials.add_layer(&bytes))
                .with_context(|| format!("invalid file {}", path.display()))?;
        }
        Ok(materials)
    }

    fn add_layer(&mut self, bytes: &[u8]) -> anyhow::Result<()> {
        let ([side], [color, surface]) = read_compressed_pair(bytes, SIGNATURE)?;
        ensure!(
            self.side == 0 || self.side == side,
            "side: expected {} like the other materials, got {side}",
            self.side
        );
        self.count += 1;
        self.side = side;
        self.colors.extend(color);
        self.surfaces.extend(surface);
        Ok(())
    }

    fn plain(layers: &[(&str, [u8; 3])]) -> Self {
        Self {
            count: layers.len() as u32,
            side: 1,
            color_format: wgpu::TextureFormat::Rgba8UnormSrgb,
            surface_format: wgpu::TextureFormat::Rgba8Unorm,
            colors: layers
                .iter()
                .flat_map(|(_, [red, green, blue])| [*red, *green, *blue, 128])
                .collect(),
            surfaces: [128, 128, 230, 255].repeat(layers.len()),
        }
    }

    /// The colours, then the surfaces.
    pub fn upload(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> [wgpu::Texture; 2] {
        let size = wgpu::Extent3d {
            width: self.side,
            height: self.side,
            depth_or_array_layers: self.count,
        };
        [
            (self.color_format, &self.colors),
            (self.surface_format, &self.surfaces),
        ]
        .map(|(format, texels)| {
            create_compressed_texture(device, queue, "materials", size, format, texels)
        })
    }
}

/// With all its levels, one layer after the other.
pub fn create_compressed_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    size: wgpu::Extent3d,
    format: wgpu::TextureFormat,
    texels: &[u8],
) -> wgpu::Texture {
    device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size,
            mip_level_count: size.width.max(size.height).ilog2() + 1,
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

/// A file with two BC7 textures of the same size, each with all its levels: the signature, the version,
/// the width and, unless they are square, the height, then the blocks.
pub fn read_compressed_pair<const SIZE_COUNT: usize>(
    bytes: &[u8],
    signature: [u8; 4],
) -> anyhow::Result<([u32; SIZE_COUNT], [&[u8]; 2])> {
    let (fields, _) = bytes.as_chunks::<4>();
    let field_count = 2 + SIZE_COUNT;
    ensure!(fields.len() >= field_count, "the file is too short");
    ensure!(fields[0] == signature, "this is not such a file");
    let version = u32::from_le_bytes(fields[1]);
    ensure!(
        version == VERSION,
        "version: this game reads version {VERSION}, got {version}"
    );
    let sizes: [u32; SIZE_COUNT] =
        std::array::from_fn(|index| u32::from_le_bytes(fields[2 + index]));
    ensure!(
        sizes
            .iter()
            .all(|size| size.is_power_of_two() && (4..=8192).contains(size)),
        "size: expected powers of 2 from 4 to 8192, got {sizes:?}"
    );
    let blocks = &bytes[4 * field_count..];
    let texture_size = compressed_size(sizes[0], sizes[SIZE_COUNT - 1]);
    ensure!(
        blocks.len() == 2 * texture_size,
        "expected {} bytes after the header, got {}",
        2 * texture_size,
        blocks.len()
    );
    Ok((sizes, blocks.split_at(texture_size).into()))
}

/// Of a BC7 texture with all its levels. The smallest ones still take a whole block.
fn compressed_size(width: u32, height: u32) -> usize {
    let block_count = |size: u32, level: u32| (size >> level).max(1).div_ceil(4) as usize;
    (0..=width.max(height).ilog2())
        .map(|level| block_count(width, level) * block_count(height, level) * BLOCK_BYTES)
        .sum()
}

#[cfg(test)]
mod tests {
    use railer_scenery::mesh::RAIL_PERIOD;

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
        bytes.resize(bytes.len() + 6 * BLOCK_BYTES, 0);
        let plain = || MaterialLayers::plain(&[("plain", [128; 3])]);
        assert!(plain().add_layer(&bytes).is_err(), "other side");
        let mut materials = MaterialLayers { side: 0, ..plain() };
        assert!(materials.add_layer(&bytes).is_ok());
        assert!(materials.add_layer(&bytes[..bytes.len() - 1]).is_err());
    }
}
