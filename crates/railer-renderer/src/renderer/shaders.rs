//! Shader sources: embedded in the game, and read again from the source folder in development. Each
//! module is made of several files put one after the other.

use std::borrow::Cow;
use std::path::Path;

use super::watched_file::WatchedFile;

struct ShaderFile {
    name: &'static str,
    source: Cow<'static, str>,
    file: WatchedFile,
}

impl ShaderFile {
    fn new(name: &'static str, source: &'static str) -> Self {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/src/renderer/shaders");
        Self {
            name,
            source: Cow::Borrowed(source),
            file: WatchedFile::new(Path::new(directory).join(name)),
        }
    }

    fn reload(&mut self) -> bool {
        match self.file.read_if_changed() {
            Some(source) if source != self.source => {
                self.source = Cow::Owned(source);
                true
            }
            _ => false,
        }
    }
}

macro_rules! shader_files {
    ($($name:literal),* $(,)?) => {
        vec![$(ShaderFile::new($name, include_str!(concat!("shaders/", $name)))),*]
    };
}

pub struct ShaderSources {
    files: Vec<ShaderFile>,
    /// At the end of every module: those of the quality level.
    pub constants: String,
}

impl ShaderSources {
    pub fn embedded(constants: String) -> Self {
        Self {
            constants,
            files: shader_files![
                "ambient_occlusion.wgsl",
                "ambient_occlusion_filter.wgsl",
                "atmosphere.wgsl",
                "atmosphere_model.wgsl",
                "atmosphere_tables.wgsl",
                "ballast.wgsl",
                "bloom.wgsl",
                "cab_light.wgsl",
                "cab_space.wgsl",
                "clouds.wgsl",
                "color_grading.wgsl",
                "common.wgsl",
                "contact_shadows.wgsl",
                "culling.wgsl",
                "depth_of_field.wgsl",
                "detail_focus.wgsl",
                "exposure.wgsl",
                "falling_rain.wgsl",
                "fog_accumulation.wgsl",
                "fog_grid.wgsl",
                "fog_scattering.wgsl",
                "fullscreen.wgsl",
                "geometry.wgsl",
                "geometry_buffer.wgsl",
                "grass.wgsl",
                "ground.wgsl",
                "ground_materials.wgsl",
                "lamp_lighting.wgsl",
                "lamps.wgsl",
                "lighting.wgsl",
                "lit_surface.wgsl",
                "local_exposure.wgsl",
                "local_exposure_apply.wgsl",
                "local_exposure_grid.wgsl",
                "mesh.wgsl",
                "mesh_material.wgsl",
                "mipmap.wgsl",
                "model_surfaces.wgsl",
                "motion_blur.wgsl",
                "people.wgsl",
                "people_shadows.wgsl",
                "rain_common.wgsl",
                "reflections.wgsl",
                "reflections_apply.wgsl",
                "reflections_trace.wgsl",
                "safety_net.wgsl",
                "shadows.wgsl",
                "shadows_depth.wgsl",
                "signal_lights.wgsl",
                "single_texture.wgsl",
                "sky_visibility.wgsl",
                "surface_lighting.wgsl",
                "temporal.wgsl",
                "terrain.wgsl",
                "texture_array.wgsl",
                "tone_mapping.wgsl",
                "transparent.wgsl",
                "uniform_sky.wgsl",
                "vegetation.wgsl",
                "vegetation_air.wgsl",
                "vegetation_light.wgsl",
                "weather_light.wgsl",
                "weather_model.wgsl",
                "wet_surfaces.wgsl",
                "windscreen.wgsl",
            ],
        }
    }

    /// Returns true when at least one source changed.
    pub fn reload(&mut self) -> bool {
        let mut has_changed = false;
        for file in &mut self.files {
            has_changed |= file.reload();
        }
        has_changed
    }

    /// Puts the files one after the other, in this order. The last one names the module.
    pub fn create_module(
        &self,
        device: &wgpu::Device,
        file_names: &[&'static str],
    ) -> wgpu::ShaderModule {
        let mut source: String = file_names
            .iter()
            .map(|name| {
                self.files
                    .iter()
                    .find(|file| file.name == *name)
                    .map(|file| &*file.source)
                    .expect("every shader file is in the embedded list")
            })
            .collect();
        source.push_str(&self.constants);
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: file_names.last().copied(),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        })
    }
}
