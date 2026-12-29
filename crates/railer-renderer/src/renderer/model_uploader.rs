//! Sends the textures of the models to the graphics card. Any thread can do it: they are the slowest part
//! of a model to send, and only the rest is left to the thread of the frames.

use std::sync::{Arc, Mutex, PoisonError};

use super::Renderer;
use super::material_textures::{MaterialUploader, UploadedTextures};
use super::model::ModelData;
use super::painted_textures::PaintedTextures;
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
}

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

    /// Also reads its images.
    pub fn upload(&self, mut data: ModelData) -> anyhow::Result<UploadedModel> {
        let mut textures = Vec::with_capacity(data.materials.len());
        for (index, material) in data.materials.iter_mut().enumerate() {
            let mut uploaded = UploadedTextures::default();
            if let Some(painted) = material.painted.take() {
                let painted = PaintedTextures::read(&painted)
                    .and_then(|painted| self.materials.upload_painted(&painted));
                match painted {
                    Ok(painted) => {
                        uploaded.painted = Some(painted);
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
