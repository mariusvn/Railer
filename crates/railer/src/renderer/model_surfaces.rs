//! Fine relief of the models and of the static meshes: grain, scratches, joints. The shader puts tiling
//! textures on them from their own position, so that no model has to be unwrapped. See
//! shaders/model_surfaces.wgsl, and docs/RENDERING.md for how to write content/surfaces.ron.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, ensure};
use railer_sim::format::{self, ContentFile};
use serde::Deserialize;

use super::ground_materials::{MaterialLayers, array_view, create_material_sampler};
use super::watched_file::WatchedFile;

const TEXTURE_DIRECTORY: &str = "content-packs/materials/surfaces";
const TABLE_PATH: &str = "content/surfaces.ron";

/// Names of the files of the textures. The place of roof_tiles must match shaders/model_surfaces.wgsl.
const LAYERS: [&str; 37] = [
    "grained_plastic",
    "smooth_plastic",
    "rubber",
    "leather",
    "seat_fabric",
    "floor_vinyl",
    "floor_plate",
    "painted_metal",
    "brushed_metal",
    "cast_metal",
    "dirty_steel",
    "galvanised_steel",
    "perforated_sheet",
    "ribbed_sheet",
    "composite_panel",
    "limestone_blocks",
    "render_wall",
    "concrete_wall",
    "roof_tiles",
    "wood_planks",
    "brick_wall",
    "painted_wood",
    "carved_stone",
    "terracotta",
    "old_paint",
    "dirty_skylight",
    "patterned_velour",
    "speckled_laminate",
    "grooved_aluminium",
    "textured_paint",
    "coated_fabric",
    "bristles",
    "anodised_aluminium",
    "smudged_glass",
    "dusty_paint",
    "worn_steel",
    "wire_braid",
];

const LARGEST_RELIEF: f32 = 2.0;
/// In the first number of `Surface::record`: the mesh gives the place of each vertex on the texture.
/// Must match shaders/mesh.wgsl.
const IS_MAPPED: u32 = 1 << 8;
<<<<<<< HEAD
/// The material only gets the light that comes through the windows of a coach.
const IS_IN_SALOON: u32 = 1 << 9;
/// Start of the names of the materials that are inside the coaches.
const SALOON_PREFIX: &str = "interior_";
=======
/// In the same number, with or without a surface.
pub const IS_HIGHLIGHTED: u32 = 1 << 9;
>>>>>>> look_surfaces

/// A texture and how it is put on a material.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    layer: u32,
    size_metres: f32,
    relief: f32,
    color: f32,
    is_in_saloon: bool,
}

impl Surface {
    /// For the materials made in the code, which do not compile with an unknown name. The numbers are
    /// those of content/surfaces.ron.
    pub const fn new(name: &str, size_metres: f32, relief: f32, color: f32) -> Self {
        match layer_index(name) {
            Some(layer) => Self {
                layer,
                size_metres,
                relief,
                color,
                is_in_saloon: false,
            },
            None => panic!("no surface has this name"),
        }
    }

    /// For the shader. `is_mapped` when the texture coordinates of the mesh are metres on the surface,
    /// to the right and upwards. Otherwise, the position in the node gives the place.
    pub fn record(self, is_mapped: bool) -> [u32; 3] {
        let share = |value: f32| (value.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u32;
        let flag = |is_set: bool, bit: u32| if is_set { bit } else { 0 };
        [
            (self.layer + 1) | flag(is_mapped, IS_MAPPED) | flag(self.is_in_saloon, IS_IN_SALOON),
            self.size_metres.recip().to_bits(),
            share(self.relief / LARGEST_RELIEF) | (share(self.color) << 16),
        ]
    }
}

const fn layer_index(name: &str) -> Option<u32> {
    let name = name.as_bytes();
    let mut layer = 0;
    while layer < LAYERS.len() {
        let known = LAYERS[layer].as_bytes();
        let mut equal_bytes = 0;
        while equal_bytes < name.len()
            && equal_bytes < known.len()
            && name[equal_bytes] == known[equal_bytes]
        {
            equal_bytes += 1;
        }
        if equal_bytes == name.len() && equal_bytes == known.len() {
            return Some(layer as u32);
        }
        layer += 1;
    }
    None
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFile {
    #[serde(rename = "version")]
    _version: u32,
    materials: BTreeMap<String, TableRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableRow {
    surface: String,
    size_metres: f32,
    relief: f32,
    color: f32,
}

impl ContentFile for TableFile {
    const VERSION: u32 = 1;

    fn parse_version(_version: u32, text: &str) -> anyhow::Result<Self> {
        Ok(ron::from_str(text)?)
    }

    fn validate(&self) -> anyhow::Result<()> {
        for (name, row) in &self.materials {
            row.check()
                .with_context(|| format!("material \"{name}\""))?;
        }
        Ok(())
    }
}

impl TableRow {
    fn check(&self) -> anyhow::Result<()> {
        ensure!(
            layer_index(&self.surface).is_some(),
            "surface: unknown name \"{}\", expected one of: {}",
            self.surface,
            LAYERS.join(", ")
        );
        ensure!(
            self.size_metres.is_finite() && self.size_metres > 0.0,
            "size_metres: expected a number above 0, got {}",
            self.size_metres
        );
        ensure!(
            (0.0..=LARGEST_RELIEF).contains(&self.relief),
            "relief: expected a number from 0 to {LARGEST_RELIEF}, got {}",
            self.relief
        );
        ensure!(
            (0.0..=1.0).contains(&self.color),
            "color: expected a number from 0 to 1, got {}",
            self.color
        );
        Ok(())
    }
}

/// Surfaces of the materials of the models, by name.
pub struct SurfaceTable {
    materials: BTreeMap<String, TableRow>,
    /// Set while the file is invalid. The previous surfaces are kept.
    pub error: Option<String>,
    file: WatchedFile,
}

impl SurfaceTable {
    /// Without the file, the models stay plain.
    pub fn load() -> Self {
        let path = Path::new(TABLE_PATH);
        let mut file = WatchedFile::new(path.to_owned());
        // Only remembers the modification time: `read_file` gives better errors.
        file.read_if_changed();
        let (materials, error) = match format::read_file::<TableFile>(path) {
            Ok(table) => (table.materials, None),
            Err(error) => {
                log::error!("the models have no surface: {error:#}");
                (BTreeMap::new(), Some(format!("{error:#}")))
            }
        };
        Self {
            materials,
            error,
            file,
        }
    }

    /// Returns true when the surfaces changed.
    pub fn reload_if_changed(&mut self) -> bool {
        let Some(text) = self.file.read_if_changed() else {
            return false;
        };
        match format::parse::<TableFile>(&text) {
            Ok(table) => {
                log::info!("reloaded {TABLE_PATH}");
                self.materials = table.materials;
                self.error = None;
                true
            }
            Err(error) => {
                let message = format!("{TABLE_PATH}: {error:#}");
                log::error!("previous surfaces kept: {message}");
                self.error = Some(message);
                false
            }
        }
    }

    /// Nothing for a material that stays plain.
    pub fn surface_of(&self, material_name: &str) -> Option<Surface> {
        let row = self.materials.get(material_name)?;
        Some(Surface {
            layer: layer_index(&row.surface)?,
            size_metres: row.size_metres,
            relief: row.relief,
            color: row.color,
            is_in_saloon: material_name.starts_with(SALOON_PREFIX),
        })
    }
}

/// On the graphics card. Bound with the base colours of the materials.
pub struct SurfaceTextures {
    pub colors: wgpu::TextureView,
    pub details: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
}

impl SurfaceTextures {
    /// Without the files, every layer is uniform, which changes nothing in a material.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let layers = LAYERS.map(|name| (name, [128; 3]));
        let [colors, details] =
            MaterialLayers::load(device, "the models", Path::new(TEXTURE_DIRECTORY), &layers)
                .upload(device, queue);
        Self {
            colors: array_view(&colors),
            details: array_view(&details),
            sampler: create_material_sampler(device),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_valid_and_a_wrong_row_is_named() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(TABLE_PATH);
        assert!(
            !format::read_file::<TableFile>(&path)
                .unwrap()
                .materials
                .is_empty()
        );

        let row = |surface: &str| {
            format!(
                "(version: 1, materials: {{\"desk\": (surface: \"{surface}\", size_metres: 0.5, \
                 relief: 1.0, color: 1.0)}})"
            )
        };
        assert!(format::parse::<TableFile>(&row("painted_wood")).is_ok());
        let error = format::parse::<TableFile>(&row("painted")).err().unwrap();
        assert!(format!("{error:#}").contains("material \"desk\": surface"));
    }

    #[test]
    fn a_surface_is_packed_as_the_shader_reads_it() {
        let surface = Surface::new("painted_wood", 0.5, 2.0, 0.0);
        assert_eq!(surface.record(true), [22 | 256, 2.0_f32.to_bits(), 0xFFFF]);
    }
}
