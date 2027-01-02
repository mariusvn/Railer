//! Sends the textures of the models to the graphics card. Any thread can do it: they are the slowest part
//! of a model to send, and only the rest is left to the thread of the frames.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use super::Renderer;
use super::material_textures::{MaterialUploader, UploadedTextures};
use super::model::ModelData;
use super::painted_textures::PaintedTextures;
use super::structure_model::SHARED_SHEETS;
use crate::scene::ModelId;

/// Takes the models that the game reads, wherever they are read.
pub trait ModelSink {
    /// Replaces the model already loaded under the same identifier, if any.
    fn add(&mut self, model: ModelData) -> anyhow::Result<ModelId>;
}

/// The place of each model in the renderer, known before the model is there.
#[derive(Clone, Default)]
pub struct ModelNames(Arc<Mutex<Vec<String>>>);

impl ModelNames {
    fn reserve(&self, identifier: &str) -> ModelId {
        let mut names = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let known = names.iter().position(|name| name == identifier);
        ModelId(known.unwrap_or_else(|| {
            names.push(identifier.to_owned());
            names.len() - 1
        }))
    }
}

#[derive(Clone)]
pub struct ModelUploader {
    pub(super) names: ModelNames,
    pub(super) materials: MaterialUploader,
    pub(super) shared_sheets: SharedSheets,
}

/// Painted textures that many models share, once each on the graphics card.
#[derive(Clone, Default)]
pub struct SharedSheets(Arc<Mutex<HashMap<PathBuf, [wgpu::Texture; 2]>>>);

/// Shown by `Renderer::show_model`.
pub struct UploadedModel {
    pub id: ModelId,
    pub(super) data: ModelData,
    /// One per material.
    pub(super) textures: Vec<UploadedTextures>,
}

impl ModelUploader {
    /// For a model that will be uploaded later. Its instances can already be placed.
    pub fn reserve(&self, model: &ModelData) -> ModelId {
        self.names.reserve(&model.summary.identifier)
    }

    fn upload_painted(&self, path: &Path) -> anyhow::Result<[wgpu::Texture; 2]> {
        let upload = || self.materials.upload_painted(&PaintedTextures::read(path)?);
        if !path.starts_with(SHARED_SHEETS) {
            return upload();
        }
        let mut sheets = self
            .shared_sheets
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = sheets.get(path) {
            return Ok(known.clone());
        }
        let textures = upload()?;
        sheets.insert(path.to_owned(), textures.clone());
        Ok(textures)
    }

    /// Also reads its images.
    pub fn upload(&self, mut data: ModelData) -> anyhow::Result<UploadedModel> {
        let mut textures = Vec::with_capacity(data.materials.len());
        // Two materials can share their file.
        let mut known_painted: HashMap<PathBuf, [wgpu::Texture; 2]> = HashMap::new();
        for (index, material) in data.materials.iter_mut().enumerate() {
            let mut uploaded = UploadedTextures::default();
            if let Some(painted) = material.painted.take() {
                let known = known_painted.get(&painted).cloned();
                match known.map_or_else(|| self.upload_painted(&painted), Ok) {
                    Ok(sheets) => {
                        known_painted.insert(painted, sheets.clone());
                        uploaded.painted = Some(sheets);
                        material.become_painted();
                    }
                    Err(error) => {
                        let summary = &data.summary;
                        log::error!(
                            "{}: material {} is not painted: {error:#}",
                            summary.identifier,
                            summary.materials.get(index).map_or("", String::as_str)
                        );
                    }
                }
            }
            if let Some(image) = material.base_color_image.take()
                && (uploaded.painted.is_none() || material.has_replaced_color)
            {
                uploaded.color = Some(self.materials.upload_color(&image.read()?)?);
            }
            textures.push(uploaded);
        }
        Ok(UploadedModel {
            id: self.names.reserve(&data.summary.identifier),
            data,
            textures,
        })
    }
}

impl ModelSink for Renderer {
    fn add(&mut self, model: ModelData) -> anyhow::Result<ModelId> {
        self.add_model(model)
    }
}
