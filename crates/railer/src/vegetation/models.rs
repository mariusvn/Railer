//! Reads the plants made by `assets/plants`: meshes, textures with cut-out leaves, and impostors.

use std::fs::File;
use std::io::BufReader;
use std::ops::Range;
use std::path::Path;
use std::thread;

use anyhow::{Context, anyhow, ensure};
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;

use super::species::{SPECIES, Species};
use crate::background_thread::give_way;

/// Opacity from which a texel is drawn. Must match shaders/vegetation.wgsl.
const OPACITY_LIMIT: f32 = 127.5;
/// The smallest level of the images made of 8 by 8 views: more would mix the views.
const SMALLEST_IMPOSTOR_SIDE: usize = 64;
/// Part of the texture that holds the bark, whose opacity does not count.
const BARK_SHARE: usize = 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct PlantVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub texture_coordinates: [f32; 2],
    /// Sway of the branch, flutter of the leaf, phase, and occlusion of the foliage.
    pub movement: [u8; 4],
}

/// sRGB or plain values, 4 bytes per texel.
pub struct TextureLevels {
    pub side: usize,
    /// From the largest, each one half as large as the previous one.
    pub levels: Vec<Vec<u8>>,
}

/// Sizes are in metres, for a scale of 1.
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImpostorSize {
    /// Of the middle of the images, above the foot.
    pub center_height: f32,
    /// Of the sphere that the images show.
    pub frame_radius: f32,
    pub crown_radius: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImpostorFile {
    variants: Vec<ImpostorSize>,
}

pub struct ImpostorImages {
    pub size: ImpostorSize,
    /// 1024 or 512 texels wide.
    pub color: TextureLevels,
    /// Half as wide: normal, and height towards the viewer.
    pub relief: TextureLevels,
}

/// The two levels of detail of a variant, as ranges of the indices of its species.
pub type VariantLevels = [Range<u32>; 2];

pub struct PlantModel {
    pub vertices: Vec<PlantVertex>,
    pub indices: Vec<u32>,
    /// One per variant.
    pub levels: Vec<VariantLevels>,
    pub leaves: TextureLevels,
    /// One per variant.
    pub impostors: Vec<ImpostorImages>,
}

/// In the order of `SPECIES`.
pub struct PlantLibrary {
    pub models: Vec<PlantModel>,
}

impl PlantLibrary {
    /// `directory` is `content-packs/plants`. Uses one thread per species.
    pub fn read(directory: &Path) -> anyhow::Result<Self> {
        let models = thread::scope(|scope| {
            let readers: Vec<_> = SPECIES
                .iter()
                .map(|species| {
                    scope.spawn(move || {
                        give_way();
                        read_model(&directory.join(species.name), species)
                            .with_context(|| format!("plant {}", species.name))
                    })
                })
                .collect();
            readers
                .into_iter()
                .map(|reader| {
                    reader
                        .join()
                        .map_err(|_| anyhow!("a plant could not be read"))?
                })
                .collect::<anyhow::Result<Vec<PlantModel>>>()
        })?;
        Ok(Self { models })
    }
}

fn read_model(directory: &Path, species: &Species) -> anyhow::Result<PlantModel> {
    let path = directory.join("model.glb");
    let gltf::Gltf { document, blob } =
        gltf::Gltf::open(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let buffers = gltf::import_buffers(&document, Some(directory), blob)?;
    let mut model = PlantModel {
        vertices: Vec::new(),
        indices: Vec::new(),
        levels: Vec::new(),
        leaves: TextureLevels::read(&directory.join("leaves.png"))?
            .with_smaller_levels(1, TextureUse::Needles),
        impostors: Vec::new(),
    };
    for variant in 1..=species.variant_count {
        let mut read_level = |level: usize| {
            let name = format!("variant_{variant}_LOD{level}");
            let mesh = document
                .meshes()
                .find(|mesh| mesh.name() == Some(name.as_str()))
                .with_context(|| format!("the mesh {name} is missing"))?;
            model
                .add_mesh(&mesh, &buffers)
                .with_context(|| format!("invalid mesh {name}"))
        };
        let levels = [read_level(0)?, read_level(1)?];
        model.levels.push(levels);
    }

    let path = directory.join("impostors.json");
    let file = File::open(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let sizes: ImpostorFile = serde_json::from_reader(BufReader::new(file))
        .with_context(|| format!("invalid file {}", path.display()))?;
    ensure!(
        sizes.variants.len() == species.variant_count,
        "expected {} variants, found {}: build the plants again",
        species.variant_count,
        sizes.variants.len()
    );
    for (number, size) in (1..).zip(sizes.variants) {
        let read_image = |kind: &str| {
            TextureLevels::read(&directory.join(format!("impostor_{number}_{kind}.png")))
        };
        let color = read_image("color")?;
        let relief = read_image("relief")?;
        ensure!(
            [1024, 512].contains(&color.side) && relief.side * 2 == color.side,
            "impostor {number}: unexpected sizes {} and {}",
            color.side,
            relief.side
        );
        // The same number of levels for all, as they share their textures.
        let is_large = color.side == 1024;
        let smallest = SMALLEST_IMPOSTOR_SIDE / if is_large { 1 } else { 2 };
        model.impostors.push(ImpostorImages {
            size,
            color: color.with_smaller_levels(smallest, TextureUse::Outline),
            relief: relief.with_smaller_levels(smallest, TextureUse::Relief),
        });
    }
    Ok(model)
}

impl PlantModel {
    /// Returns its indices.
    fn add_mesh(
        &mut self,
        mesh: &gltf::Mesh<'_>,
        buffers: &[gltf::buffer::Data],
    ) -> anyhow::Result<Range<u32>> {
        let first_index = self.indices.len() as u32;
        for primitive in mesh.primitives() {
            let first_vertex = self.vertices.len() as u32;
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let positions = reader.read_positions().context("no positions")?;
            let mut normals = reader.read_normals().context("no normals")?;
            let mut coordinates = reader
                .read_tex_coords(0)
                .context("no texture coordinates")?
                .into_f32();
            let mut occlusions = reader
                .read_colors(0)
                .context("no occlusion")?
                .into_rgba_u8();
            let mut movements = reader.read_colors(1).context("no movement")?.into_rgba_u8();
            for position in positions {
                let (Some(normal), Some(texture_coordinates), Some(occlusion), Some(movement)) = (
                    normals.next(),
                    coordinates.next(),
                    occlusions.next(),
                    movements.next(),
                ) else {
                    return Err(anyhow!("some vertices are incomplete"));
                };
                self.vertices.push(PlantVertex {
                    position,
                    normal,
                    texture_coordinates,
                    movement: [movement[0], movement[1], movement[2], occlusion[0]],
                });
            }
            let indices = reader.read_indices().context("no indices")?.into_u32();
            self.indices
                .extend(indices.map(|index| first_vertex + index));
        }
        let vertex_count = self.vertices.len() as u32;
        ensure!(
            self.indices[first_index as usize..]
                .iter()
                .all(|index| *index < vertex_count),
            "an index points outside the vertices"
        );
        Ok(first_index..self.indices.len() as u32)
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum TextureUse {
    /// The opacity is an average, which the shader compares with noise.
    Needles,
    /// Cut at a fixed opacity: each level keeps the share of drawn texels of the largest one,
    /// otherwise the plant would shrink with distance (Castano, 2010).
    Outline,
    Relief,
}

impl TextureLevels {
    /// Only the largest level.
    fn read(path: &Path) -> anyhow::Result<Self> {
        let read = || {
            let mut reader = png::Decoder::new(BufReader::new(File::open(path)?)).read_info()?;
            let size = reader
                .output_buffer_size()
                .context("the image is too large")?;
            let mut texels = vec![0; size];
            let frame = reader.next_frame(&mut texels)?;
            ensure!(
                (frame.color_type, frame.bit_depth) == (png::ColorType::Rgba, png::BitDepth::Eight)
                    && frame.width == frame.height
                    && frame.width.is_power_of_two(),
                "expected a square image with 4 channels of 8 bits, whose side is a power of 2"
            );
            Ok(Self {
                side: frame.width as usize,
                levels: vec![texels],
            })
        };
        read().with_context(|| format!("invalid image {}", path.display()))
    }

    fn with_smaller_levels(mut self, smallest_side: usize, texture_use: TextureUse) -> Self {
        let is_color = texture_use != TextureUse::Relief;
        let decode: [f32; 256] = std::array::from_fn(|value| {
            let value = value as f32 / 255.0;
            // Averages of light are only right on linear values.
            if is_color { value.powf(2.2) } else { value }
        });
        let wanted_coverage = coverage_histogram(&self.levels[0], self.side);
        let wanted_share = wanted_coverage.share_above(OPACITY_LIMIT);
        let mut side = self.side;
        while side > smallest_side {
            let larger = &self.levels[self.levels.len() - 1];
            let row_length = side * 4;
            side /= 2;
            let mut smaller = Vec::with_capacity(side * side * 4);
            for row in 0..side {
                for column in 0..side {
                    let first = 2 * row * row_length + 2 * column * 4;
                    let corners = [first, first + 4, first + row_length, first + row_length + 4];
                    for channel in 0..3 {
                        let sum: f32 = corners
                            .iter()
                            .map(|corner| decode[usize::from(larger[corner + channel])])
                            .sum();
                        let mean = sum / 4.0;
                        let encoded = if is_color { mean.powf(1.0 / 2.2) } else { mean };
                        smaller.push((encoded * 255.0).round() as u8);
                    }
                    let opacity: u32 = corners
                        .iter()
                        .map(|corner| u32::from(larger[corner + 3]))
                        .sum();
                    smaller.push(((opacity + 2) / 4) as u8);
                }
            }
            self.levels.push(smaller);
        }
        if texture_use == TextureUse::Outline {
            for (level, texels) in self.levels.iter_mut().enumerate().skip(1) {
                let limit = coverage_histogram(texels, self.side >> level).limit_for(wanted_share);
                let factor = OPACITY_LIMIT / limit;
                for texel in texels.as_chunks_mut::<4>().0 {
                    texel[3] = (f32::from(texel[3]) * factor).round() as u8;
                }
            }
        }
        self
    }
}

/// How many texels have each opacity.
struct Coverage([usize; 256]);

/// Leaves the bark out. It does not matter for the impostors, where that part is like the others.
fn coverage_histogram(texels: &[u8], side: usize) -> Coverage {
    let mut counts = [0; 256];
    for (index, texel) in texels.as_chunks::<4>().0.iter().enumerate() {
        if index % side >= side / BARK_SHARE {
            counts[usize::from(texel[3])] += 1;
        }
    }
    Coverage(counts)
}

impl Coverage {
    fn share_above(&self, limit: f32) -> f32 {
        let above: usize = (0..256)
            .filter(|value| *value as f32 > limit)
            .map(|value| self.0[value])
            .sum();
        above as f32 / self.0.iter().sum::<usize>().max(1) as f32
    }

    /// The opacity above which there is at least this share of the texels.
    fn limit_for(&self, share: f32) -> f32 {
        let wanted = share * self.0.iter().sum::<usize>() as f32;
        let mut above = 0;
        for value in (1..256).rev() {
            above += self.0[value];
            if above as f32 >= wanted {
                return value as f32 - 0.5;
            }
        }
        0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smaller_levels_hide_as_much_as_the_largest() {
        const SIDE: usize = 256;
        // Needles one texel wide, which plain averages would erase.
        let texels = (0..SIDE * SIDE)
            .flat_map(|index| {
                let is_leaf = index % SIDE % 4 == 0 || index / SIDE % 7 == 0;
                [80, 110, 50, if is_leaf { 255 } else { 0 }]
            })
            .collect();
        let texture = TextureLevels {
            side: SIDE,
            levels: vec![texels],
        }
        .with_smaller_levels(64, TextureUse::Outline);
        assert_eq!(texture.levels.len(), 3);
        let shares: Vec<f32> = texture
            .levels
            .iter()
            .enumerate()
            .map(|(level, texels)| {
                coverage_histogram(texels, SIDE >> level).share_above(OPACITY_LIMIT)
            })
            .collect();
        assert!((shares[0] - 0.357).abs() < 0.01, "{shares:?}");
        assert!(
            shares.iter().all(|share| *share >= shares[0] * 0.9),
            "{shares:?}"
        );
        // The colour stays the same.
        assert_eq!(texture.levels[2][..3], [80, 110, 50]);
    }
}
