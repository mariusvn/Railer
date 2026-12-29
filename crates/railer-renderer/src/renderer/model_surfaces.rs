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
use railer_scenery::mesh::{LARGEST_RELIEF, SURFACE_NAMES, Surface, surface_index};

const TEXTURE_DIRECTORY: &str = "content-packs/materials/surfaces";
const TABLE_PATH: &str = "content/surfaces.ron";

/// Start of the names of the materials that are inside the coaches.
const SALOON_PREFIX: &str = "interior_";
/// In the same number, with or without a surface.
pub const IS_HIGHLIGHTED: u32 = 1 << 10;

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
            surface_index(&self.surface).is_some(),
            "surface: unknown name \"{}\", expected one of: {}",
            self.surface,
            SURFACE_NAMES.join(", ")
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
            layer: surface_index(&row.surface)?,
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
        let layers = SURFACE_NAMES.map(|name| (name, [128; 3]));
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
