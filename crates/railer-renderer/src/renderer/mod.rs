//! All GPU access. Positions reach the shaders relative to the camera, never absolute.

mod ambient_occlusion;
mod atmosphere;
mod ballast_drawer;
mod ballast_shapes;
mod bloom;
mod cab_light;
mod clouds;
mod color_grading;
mod cpu_timings;
mod culling;
mod depth_of_field;
mod detail_focus;
mod draw_group;
mod exposure;
mod frame_uniforms;
mod fullscreen_pass;
mod geometry_store;
mod grass_drawer;
mod ground_materials;
mod interface_painter;
mod lamps;
mod local_exposure;
mod map_lines;
mod material_test;
mod material_textures;
mod model;
mod model_surfaces;
mod model_uploader;
mod motion_blur;
mod painted_textures;
mod passes;
mod people_drawer;
mod pipelines;
mod profile;
mod profile_transition;
mod quality;
mod rain;
mod range_allocator;
mod reflections;
mod scene_drawer;
mod shaders;
mod shadows;
mod signal_lights;
mod sky_visibility;
mod start_image;
mod static_mesh;
mod structure_model;
mod surface_gate;
mod temporal;
mod terrain_drawer;
mod texture_pool;
mod timings;
mod upload_budget;
mod vegetation_drawer;
mod volumetric_fog;
mod watched_file;
mod weather_uniforms;

use std::io::Write;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow, bail, ensure};
use glam::{DVec3, Vec2, Vec3};
use railer_sim::format::track::NodeId;
use winit::window::Window;

use crate::people::PeopleModels;
use crate::scene::{DetailFocus, ModelId, Scene};
use ambient_occlusion::AmbientOcclusionPass;
use atmosphere::AtmosphereParameters;
pub use atmosphere::{UniversalTime, direction_to_sun};
use clouds::encode_clouds;
use color_grading::ColorGrade;
pub use cpu_timings::{CpuStep, CpuTimings};
pub use depth_of_field::DepthOfField;
use depth_of_field::{DISTANCE_FORMAT, DepthOfFieldPass, LensImages};
use detail_focus::DetailMetric;
pub use exposure::MeteringArea;
use frame_uniforms::{
    CAB_OCCLUSION_RADIUS, FrameUniforms, JITTER_COUNT, ViewPoint, jitter, jitter_count,
};
use fullscreen_pass::{FullscreenPass, clear_attachment, create_bind_group, update_attachment};
pub use interface_painter::InterfaceFrame;
use interface_painter::InterfacePainter;
use local_exposure::LocalExposureSettings;
pub use map_lines::{ContourLines, MapLineLayer, MapLines, MapSegment, MapView};
use material_textures::{
    MaterialUploader, SCREEN_DRAWING_FORMAT, TEXTURE_ARRAY_FEATURES, TEXTURE_ARRAY_LENGTH,
    WHITE_TEXTURE,
};
pub use model::{INTERIOR_NODES, ModelData, ModelSummary, NodeSummary, read_model_file};
use model_uploader::{ModelNames, SharedSheets};
pub use model_uploader::{ModelSink, ModelUploader, UploadedModel};
use motion_blur::{MotionBlurPass, shutter_seconds, shutter_share};
use passes::{COLOR_FORMAT, FrameImage, FrameImages, PASS_COUNT};
pub use passes::{GPU_BUDGET_MILLISECONDS, PASSES, Pass, PassDescription, WhenOff};
pub use people_drawer::{PeopleUploader, UploadedPeople};
use pipelines::{BindGroupLayouts, LightPasses, Pipelines};
pub use profile::{ActiveProfile, PROFILE_VALUES, list_profiles};
use profile::{DEFAULT_PROFILE, RenderingProfile};
pub use quality::{PeopleDetail, QUALITY_LEVELS, Quality, UPSCALING_MODES, Upscaling};
use railer_scenery::mesh::{PreparedMesh, TrackPart};
use railer_scenery::sky_visibility::SkyGrid;
use railer_scenery::terrain::{LoadedTile, Terrain, TileCoordinates};
use railer_scenery::track_mesh::TrackMeshes;
use railer_scenery::vegetation::{Air, GrassField, PlantLibrary};
use rain::RainPass;
use reflections::ReflectionPass;
use scene_drawer::{FrameContent, SceneDrawer};
use shaders::ShaderSources;
use shadows::ShadowView;
use signal_lights::SignalLightPass;
pub use sky_visibility::SKY_RANGE;
use start_image::show_start_image;
use static_mesh::BatchKey;
pub use static_mesh::{MeshBatch, StaticMeshGroup};
use temporal::{TemporalAntiAliasing, TemporalHistory, TemporalPass};
pub use terrain_drawer::{TileUploader, UploadedTile};
use texture_pool::{TextureKey, TexturePool};
use timings::PassTimings;
pub use upload_budget::UploadBudget;
pub use vegetation_drawer::{PlantUploader, PlantedTile};
use volumetric_fog::FogPass;
use weather_uniforms::WeatherUniforms;

/// Of the images asked for while the window is minimised.
const MINIMISED_WINDOW_IMAGE_SIZE: (u32, u32) = (1280, 720);
// Estimated: walls of seven sides, and a roof with two slopes.
const VERTICES_PER_DISTANT_BUILDING: u32 = 50;
const INDICES_PER_DISTANT_BUILDING: u32 = 90;
const RELOAD_CHECK_INTERVAL: Duration = Duration::from_millis(500);
/// Metres in one frame. Beyond, the camera did not move but jumped somewhere else.
const CAMERA_CUT_DISTANCE: f64 = 30.0;
/// Images averaged in a screenshot, each one shifted by a different fraction of a pixel.
const SCREENSHOT_IMAGE_COUNT: u32 = JITTER_COUNT;
/// Linear colour of the ground beyond the scene. Same as in shaders/ground.wgsl.
const DISTANT_GROUND_COLOR: Vec3 = Vec3::new(0.20, 0.19, 0.165);

/// sRGB pixels, 4 bytes each, without padding, from the top left corner.
pub struct Screenshot {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Screenshot {
    pub fn write_png(&self, output: impl Write) -> Result<(), png::EncodingError> {
        let mut encoder = png::Encoder::new(output, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.rgba)?;
        writer.finish()
    }
}

/// A pass as shown by the control API and the debug panel.
pub struct PassStatus {
    pub description: &'static PassDescription,
    pub is_on: bool,
    /// Smoothed. Missing when the pass did not run or cannot be measured.
    pub gpu_milliseconds: Option<f64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrameKind {
    Window,
    /// Only measures the brightness of a screenshot.
    Metering,
    /// One of the images of a screenshot, with the number of those already averaged.
    Accumulated(u32),
}

/// One image to draw.
struct FrameRequest<'a> {
    kind: FrameKind,
    scene: &'a Scene,
    width: u32,
    height: u32,
    /// Not above the width and the height, to which temporal anti-aliasing enlarges the image.
    drawn_size: (u32, u32),
    frame_index: u32,
    /// From cd/m2 to the values of the HDR image.
    exposure: f32,
    previous_view: ViewPoint,
    profile: RenderingProfile,
    /// Missing without motion blur.
    shutter_share: Option<f32>,
    /// Missing for an image that is not shown, whose last passes are skipped.
    display: Option<wgpu::TextureView>,
    interface: Option<&'a InterfaceFrame>,
    contours: Option<ContourLines>,
}

pub struct Renderer {
    pub profile: ActiveProfile,
    pub is_ground_grid_shown: bool,
    /// Shows white spheres that must disappear into the background, instead of the scene.
    pub is_material_test_shown: bool,
    pub cpu_timings: CpuTimings,
    are_passes_on: [bool; PASS_COUNT],
    quality: Quality,
    upscaling: Upscaling,
    surface: wgpu::Surface<'static>,
    /// Holds the window size, zero when minimised.
    surface_configuration: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_name: String,
    shader_sources: ShaderSources,
    shader_error: Option<String>,
    last_reload_check: Instant,
    layouts: BindGroupLayouts,
    pipelines: Pipelines,
    light_passes: LightPasses,
    temporal_anti_aliasing: TemporalAntiAliasing,
    frame_uniform_buffer: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    texture_pool: TexturePool,
    timings: Option<PassTimings>,
    scene_drawer: SceneDrawer,
    /// Among the material textures.
    rail_texture: u32,
    // What the last frame of the window leaves to the next one.
    window_history: Option<TemporalHistory>,
    window_camera_cut_count: u32,
    window_view: Option<ViewPoint>,
    window_ev100: f64,
    window_frame_index: u32,
    window_frame_start: Instant,
    /// The last one that `choose_profile` asked for.
    automatic_profile: &'static str,
    /// On the way to `profile`, after an automatic change.
    blended_profile: Option<RenderingProfile>,
    model_names: ModelNames,
    shared_sheets: SharedSheets,
    interface_painter: InterfacePainter,
    /// For the screens of the cab, which have their own fonts.
    screen_painter: InterfacePainter,
}

/// What the graphics card draws on, before anything else is ready.
pub struct WindowSurface {
    window: Arc<Window>,
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
}

impl WindowSurface {
    /// Quick, and only on the thread that created the window: Windows gives its handle to no other.
    pub fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            // WGPU_VALIDATION=0 removes the Vulkan validation of a development build, which hides the
            // real cost of each draw.
            ..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
        });
        let surface = instance
            .create_surface(Arc::clone(&window))
            .context("cannot create the window surface")?;
        Ok(Self {
            window,
            instance,
            surface,
        })
    }
}

impl Renderer {
    /// Takes seconds, and shows a first image in the window meanwhile. Not on the thread of the window,
    /// which would stop answering.
    pub fn new(
        window_surface: WindowSurface,
        quality: Quality,
        upscaling: Upscaling,
    ) -> anyhow::Result<Self> {
        let WindowSurface {
            window,
            instance,
            surface,
        } = window_surface;
        let window_size = window.inner_size();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .context("no graphics card supports Vulkan")?;
        let adapter_info = adapter.get_info();
        log::info!(
            "rendering on {} ({} {})",
            adapter_info.name,
            adapter_info.driver,
            adapter_info.driver_info
        );
        let has_texture_array = adapter.features().contains(TEXTURE_ARRAY_FEATURES)
            && adapter.limits().max_binding_array_elements_per_shader_stage >= TEXTURE_ARRAY_LENGTH;
        let mut optional_features = wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::MULTI_DRAW_INDIRECT_COUNT
            | wgpu::Features::TEXTURE_COMPRESSION_BC;
        if has_texture_array {
            optional_features |= TEXTURE_ARRAY_FEATURES;
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Railer"),
            // Every draw finds its record from its first instance.
            required_features: wgpu::Features::INDIRECT_FIRST_INSTANCE
                | (adapter.features() & optional_features),
            required_limits: wgpu::Limits {
                max_binding_array_elements_per_shader_stage: if has_texture_array {
                    TEXTURE_ARRAY_LENGTH
                } else {
                    0
                },
                ..wgpu::Limits::default().using_resolution(adapter.limits())
            },
            ..Default::default()
        }))
        .context("cannot open the graphics device")?;

        let mut surface_configuration = surface
            .get_default_config(&adapter, window_size.width, window_size.height)
            .context("the graphics card cannot draw to the window")?;
        // The tone mapping pass encodes sRGB itself: dithering has to come after the encoding.
        surface_configuration.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|format| {
                matches!(
                    format,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
            })
            .context("the window has no 8-bit format")?;
        surface_configuration.present_mode = wgpu::PresentMode::AutoVsync;

        show_start_image(&adapter, &device, &queue, &surface, &surface_configuration);

        let shader_sources = ShaderSources::embedded(quality.level().shader_constants());
        let layouts = BindGroupLayouts::new(&device);
        let (light_passes, pipelines, mut scene_drawer) = thread::scope(|scope| {
            // Reads the textures of the surfaces.
            let scene_drawer = scope.spawn(|| SceneDrawer::new(&device, &queue, &layouts));
            let light_passes = LightPasses::new(&device, &queue, quality.level());
            let pipelines = Pipelines::compile(
                &device,
                &layouts,
                &light_passes,
                surface_configuration.format,
                &shader_sources,
            )
            .context("cannot compile the shaders")?;
            let scene_drawer = scene_drawer
                .join()
                .map_err(|_| anyhow!("the preparation of the models stopped"))?;
            anyhow::Ok((light_passes, pipelines, scene_drawer))
        })?;
        let timings = PassTimings::new(&device, &queue);
        if timings.is_none() {
            log::warn!("this graphics card cannot measure the time of each pass");
        }

        let frame_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<FrameUniforms>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let profile = ActiveProfile::load(DEFAULT_PROFILE)?;
        let rail_view = light_passes.terrain.materials.rail_view.clone();
        let mut renderer = Self {
            window_history: None,
            window_camera_cut_count: 0,
            window_view: None,
            window_ev100: profile.values.exposure_ev100(),
            window_frame_index: 0,
            window_frame_start: Instant::now(),
            automatic_profile: DEFAULT_PROFILE,
            blended_profile: None,
            profile,
            is_ground_grid_shown: false,
            is_material_test_shown: false,
            cpu_timings: CpuTimings::new(),
            are_passes_on: [true; PASS_COUNT],
            quality,
            upscaling,
            rail_texture: scene_drawer.add_texture(rail_view),
            scene_drawer,
            temporal_anti_aliasing: TemporalAntiAliasing::new(&device),
            frame_bind_group: create_bind_group(
                &device,
                "frame",
                &layouts.frame,
                &[frame_uniform_buffer.as_entire_binding()],
            ),
            frame_uniform_buffer,
            interface_painter: InterfacePainter::new(&device, surface_configuration.format),
            screen_painter: InterfacePainter::new(&device, SCREEN_DRAWING_FORMAT),
            surface,
            surface_configuration,
            device,
            queue,
            adapter_name: adapter_info.name,
            shader_sources,
            shader_error: None,
            last_reload_check: Instant::now(),
            layouts,
            pipelines,
            light_passes,
            texture_pool: TexturePool::default(),
            model_names: ModelNames::default(),
            shared_sheets: SharedSheets::default(),
            timings,
        };
        renderer.resize(window_size.width, window_size.height);
        Ok(renderer)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.surface_configuration.width = width;
        self.surface_configuration.height = height;
        self.window_history = None;
        self.window_view = None;
        self.texture_pool.clear();
        if width > 0 && height > 0 {
            self.configure_surface();
        }
    }

    fn configure_surface(&self) {
        surface_gate::configure_surface(&self.surface, &self.device, &self.surface_configuration);
    }

    /// Replaces the model already loaded under this identifier, if any.
    pub fn add_model(&mut self, model_data: ModelData) -> anyhow::Result<ModelId> {
        let model = self.model_uploader().upload(model_data)?;
        let id = model.id;
        self.show_model(model);
        Ok(id)
    }

    /// For the threads that read models.
    pub fn model_uploader(&self) -> ModelUploader {
        ModelUploader {
            names: self.model_names.clone(),
            shared_sheets: self.shared_sheets.clone(),
            materials: self.material_uploader(),
        }
    }

    fn material_uploader(&self) -> MaterialUploader {
        MaterialUploader::new(&self.device, &self.queue, &self.layouts, &self.pipelines)
    }

    /// The model is only drawn from then on. Its instances can be placed before.
    pub fn show_model(&mut self, model: UploadedModel) {
        self.scene_drawer
            .show_model(&self.device, &self.queue, model);
    }

    /// Changes the image that `InstanceLight::screen` calls by this number. Its size is in pixels.
    pub fn draw_screen(&mut self, screen: usize, size: [u32; 2], mut frame: InterfaceFrame) {
        self.screen_painter
            .update_textures(&self.device, &self.queue, &mut frame.textures);
        let texture = self.scene_drawer.screen_texture(&self.device, screen, size);
        let drawing_view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(SCREEN_DRAWING_FORMAT),
            mip_level_count: Some(1),
            ..Default::default()
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("cab screen"),
            });
        self.screen_painter.encode(
            &self.device,
            &self.queue,
            &mut encoder,
            &frame,
            &drawing_view,
            None,
        );
        MaterialUploader::new(&self.device, &self.queue, &self.layouts, &self.pipelines)
            .encode_mipmaps(&mut encoder, texture);
        self.queue.submit([encoder.finish()]);
    }

    /// Nothing before it is there.
    pub fn model(&self, id: ModelId) -> Option<&ModelSummary> {
        self.scene_drawer.model(id)
    }

    pub fn models(&self) -> impl Iterator<Item = &ModelSummary> {
        self.scene_drawer.models()
    }

    /// For the thread that reads the persons.
    pub fn people_uploader(&self) -> PeopleUploader {
        PeopleUploader(self.material_uploader())
    }

    pub fn show_people(&mut self, people: UploadedPeople) {
        self.light_passes.people.show(
            &self.device,
            &self.queue,
            self.scene_drawer.textures_mut(),
            people,
        );
    }

    /// Nothing before they are there.
    pub fn people(&self) -> Option<&PeopleModels> {
        self.light_passes.people.models()
    }

    pub fn clear_terrain(&mut self) {
        self.light_passes.terrain.clear();
        self.light_passes.sky_visibility.clear();
        self.light_passes.vegetation.clear();
    }

    /// Its ground and its plants.
    pub fn remove_terrain_tile(&mut self, coordinates: TileCoordinates) {
        self.light_passes.terrain.remove_tile(coordinates);
        self.light_passes.vegetation.remove_tile(coordinates);
    }

    pub fn load_plants(&mut self, library: &PlantLibrary) {
        self.light_passes
            .vegetation
            .load_plants(&self.device, &self.queue, library);
    }

    /// For the threads that prepare tiles.
    pub fn plant_uploader(&self) -> PlantUploader {
        self.light_passes.vegetation.uploader.clone()
    }

    /// Replaces the plants of a tile by others already on the graphics card. Returns the previous ones.
    pub fn replace_tile_plants(&mut self, plants: PlantedTile) -> PlantedTile {
        self.light_passes.vegetation.replace_tile(plants)
    }

    /// Before each image without vegetation. It also moves the clouds.
    pub fn set_air(&mut self, air: Air) {
        self.light_passes.vegetation.air = air;
    }

    /// The distances that choose the levels of detail, around a camera.
    fn detail_metric(&self, focus: &DetailFocus, camera: DVec3) -> DetailMetric {
        DetailMetric::new(focus, &self.quality.level().focus, camera)
    }

    /// Before each image.
    pub fn update_vegetation(
        &mut self,
        air: Air,
        camera: DVec3,
        focus: &DetailFocus,
        field: &GrassField,
        terrain: &Terrain,
    ) {
        let metric = self.detail_metric(focus, camera);
        let vegetation = &mut self.light_passes.vegetation;
        vegetation.air = air;
        vegetation.grow_grass(&self.queue, camera, focus.strength, &metric, field, terrain);
    }

    /// For the threads that prepare tiles.
    pub fn tile_uploader(&self) -> TileUploader {
        self.light_passes.terrain.uploader.clone()
    }

    /// Shows a tile that is already on the graphics card. Returns its previous version, if any.
    pub fn replace_terrain_tile(&mut self, tile: UploadedTile) -> Option<UploadedTile> {
        self.light_passes.terrain.replace_tile(tile)
    }

    /// How much of the sky is seen from this tile. Only useful closer than `SKY_RANGE`.
    pub fn show_sky_grid(&mut self, tile: TileCoordinates, grid: &SkyGrid) {
        self.light_passes
            .sky_visibility
            .show_tile(&self.queue, tile, grid);
    }

    /// Frees the memory of what was sent, without waiting for the next frame.
    pub fn flush_uploads(&self) {
        self.queue.submit([]);
    }

    /// Bytes in use on the graphics card. Slow.
    pub fn graphics_memory(&self) -> Option<u64> {
        let report = self.device.generate_allocator_report()?;
        Some(report.total_allocated_bytes)
    }

    pub fn upload_terrain_tile(&mut self, tile: &LoadedTile) {
        self.light_passes.terrain.upload_tile(tile);
        // Frees the upload memory between tiles.
        self.queue.submit([]);
    }

    /// The other groups stay. The ballast and the blades of the switches go with the track.
    pub fn clear_static_meshes(&mut self, group: StaticMeshGroup) {
        self.scene_drawer.clear_static_meshes(group);
        if group == StaticMeshGroup::Track {
            self.scene_drawer.clear_blades();
            self.light_passes.terrain.clear_ballast();
        }
    }

    /// Its previous version must have been removed.
    pub fn add_track_part(&mut self, part: TrackPart, track: TrackMeshes) {
        for (meshes, texture) in [
            (track.rails, self.rail_texture),
            (track.equipment, WHITE_TEXTURE),
        ] {
            for mesh in meshes {
                self.scene_drawer.add_static_mesh(
                    &self.device,
                    &self.queue,
                    StaticMeshGroup::Track,
                    mesh,
                    texture,
                    Some(BatchKey::Track(part)),
                );
            }
        }
        for blade in track.blades {
            self.scene_drawer
                .add_blade(&self.device, &self.queue, part, blade, self.rail_texture);
        }
        self.light_passes
            .terrain
            .set_ballast(&self.device, part, &track.ballast);
    }

    pub fn remove_track_part(&mut self, part: TrackPart) {
        self.scene_drawer
            .remove_mesh_batch(StaticMeshGroup::Track, BatchKey::Track(part));
        self.scene_drawer.remove_blades(part);
        self.light_passes
            .terrain
            .set_ballast(&self.device, part, &[]);
    }

    /// Before each image, from 0 for the main track of a switch to 1 for the diverging one.
    pub fn move_switch_blades(&mut self, position_of: impl Fn(NodeId) -> f64) {
        self.scene_drawer.move_blades(position_of);
    }

    pub fn clear_all_static_meshes(&mut self) {
        for group in [StaticMeshGroup::Track, StaticMeshGroup::Buildings] {
            self.clear_static_meshes(group);
        }
    }

    /// Room for the simplified version of all the buildings of a route, which arrive while the train
    /// runs.
    pub fn reserve_buildings(&mut self, building_count: usize) {
        let count = building_count as u32;
        self.scene_drawer.reserve_geometry(
            &self.device,
            &self.queue,
            count * VERTICES_PER_DISTANT_BUILDING,
            count * INDICES_PER_DISTANT_BUILDING,
        );
    }

    pub fn add_static_mesh(&mut self, group: StaticMeshGroup, mesh: PreparedMesh) {
        self.scene_drawer.add_static_mesh(
            &self.device,
            &self.queue,
            group,
            mesh,
            WHITE_TEXTURE,
            None,
        );
    }

    pub fn add_batch_mesh(&mut self, group: StaticMeshGroup, batch: MeshBatch, mesh: PreparedMesh) {
        self.scene_drawer.add_static_mesh(
            &self.device,
            &self.queue,
            group,
            mesh,
            WHITE_TEXTURE,
            Some(BatchKey::Tile(batch)),
        );
    }

    /// Also decides for the meshes that are added to it later. Batches are shown until they are hidden.
    pub fn show_mesh_batch(&mut self, group: StaticMeshGroup, batch: MeshBatch, is_shown: bool) {
        self.scene_drawer
            .show_mesh_batch(group, BatchKey::Tile(batch), is_shown);
    }

    pub fn remove_mesh_batch(&mut self, group: StaticMeshGroup, batch: MeshBatch) {
        self.scene_drawer
            .remove_mesh_batch(group, BatchKey::Tile(batch));
    }

    pub fn window_size(&self) -> (u32, u32) {
        (
            self.surface_configuration.width,
            self.surface_configuration.height,
        )
    }

    /// Of an image like the one of the window, even while it is minimised.
    pub fn window_image_size(&self) -> (u32, u32) {
        match self.window_size() {
            (0, _) | (_, 0) => MINIMISED_WINDOW_IMAGE_SIZE,
            window_size => window_size,
        }
    }

    /// Of the images of the window before temporal anti-aliasing enlarges them. Without this pass,
    /// nothing would.
    pub fn drawn_size(&self) -> (u32, u32) {
        let (width, height) = self.window_size();
        if !self.is_pass_on(Pass::TemporalAntiAliasing) {
            return (width, height);
        }
        let share = self.upscaling.resolution_share();
        let scaled = |pixels: u32| ((f64::from(pixels) * share).round() as u32).max(1);
        (scaled(width), scaled(height))
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    pub fn upscaling(&self) -> Upscaling {
        self.upscaling
    }

    /// Does nothing when they are already in use. Another level stops the game for a moment, while the
    /// shaders are compiled.
    pub fn set_quality(&mut self, quality: Quality, upscaling: Upscaling) {
        if upscaling != self.upscaling {
            self.upscaling = upscaling;
            self.texture_pool.clear();
        }
        if quality != self.quality {
            self.quality = quality;
            let level = quality.level();
            self.light_passes.change_level(&self.device, level);
            self.shader_sources.constants = level.shader_constants();
            self.compile_shaders();
        }
    }

    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    /// In the order they run.
    pub fn passes(&self) -> impl Iterator<Item = PassStatus> {
        PASSES.iter().map(|description| PassStatus {
            description,
            is_on: self.are_passes_on[description.pass as usize],
            gpu_milliseconds: self
                .timings
                .as_ref()
                .and_then(|timings| timings.milliseconds(description.pass)),
        })
    }

    pub fn can_measure_passes(&self) -> bool {
        self.timings.is_some()
    }

    /// Has no effect on a pass that cannot be switched off.
    pub fn switch_pass(&mut self, description: &PassDescription, is_on: bool) {
        if description.when_off == WhenOff::Unavailable
            || self.is_pass_on(description.pass) == is_on
        {
            return;
        }
        self.are_passes_on[description.pass as usize] = is_on;
        match description.pass {
            Pass::Exposure => self.light_passes.exposure.restart(),
            // The size of the image drawn can change.
            Pass::TemporalAntiAliasing => self.texture_pool.clear(),
            _ => {}
        }
    }

    fn is_pass_on(&self, pass: Pass) -> bool {
        self.are_passes_on[pass as usize]
    }

    /// Files that could not be reloaded. Their previous version is still in use.
    pub fn reload_errors(&self) -> impl Iterator<Item = &str> {
        [
            self.shader_error.as_deref(),
            self.profile.error.as_deref(),
            self.scene_drawer.surface_error(),
        ]
        .into_iter()
        .flatten()
    }

    /// Reads the shaders, the profile and the surfaces of the models again when they changed, in
    /// development builds.
    pub fn reload_changed_files(&mut self) {
        if !cfg!(debug_assertions) || self.last_reload_check.elapsed() < RELOAD_CHECK_INTERVAL {
            return;
        }
        self.last_reload_check = Instant::now();
        self.profile.reload_if_changed();
        self.scene_drawer.reload_surfaces();
        if self.shader_sources.reload() {
            self.compile_shaders();
        }
    }

    fn compile_shaders(&mut self) {
        match Pipelines::compile(
            &self.device,
            &self.layouts,
            &self.light_passes,
            self.surface_configuration.format,
            &self.shader_sources,
        ) {
            Ok(pipelines) => {
                log::info!("compiled the shaders");
                self.pipelines = pipelines;
                self.light_passes.atmosphere.invalidate();
                self.shader_error = None;
            }
            Err(error) => {
                log::error!("previous shaders kept: {error}");
                self.shader_error = Some(error.to_string());
            }
        }
    }

    /// Returns false when nothing was shown, for example in a minimised window.
    pub fn render_to_window(
        &mut self,
        scene: &Scene,
        mut interface: InterfaceFrame,
    ) -> anyhow::Result<bool> {
        self.interface_painter
            .update_textures(&self.device, &self.queue, &mut interface.textures);
        let (width, height) = self.window_size();
        if width == 0 || height == 0 {
            return Ok(false);
        }
        self.cpu_timings.record(CpuStep::Interface);
        let (surface_texture, is_suboptimal) = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => (texture, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, true),
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.configure_surface();
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                bail!("the window surface was used incorrectly")
            }
        };
        self.cpu_timings.record(CpuStep::DisplayWait);
        let color_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        if interface.hides_scene {
            self.forget_window_images();
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("interface"),
                });
            self.interface_painter.encode(
                &self.device,
                &self.queue,
                &mut encoder,
                &interface,
                &color_view,
                None,
            );
            self.queue.submit([encoder.finish()]);
            self.cpu_timings.record(CpuStep::Submission);
            self.queue.present(surface_texture);
            self.cpu_timings.record(CpuStep::DisplayWait);
            if is_suboptimal {
                self.configure_surface();
            }
            return Ok(true);
        }
        // Its proportions are not exactly those of the window, and the motion must be measured with
        // the ones it is drawn with.
        let drawn_size = self.drawn_size();
        let drawn_resolution = Vec2::new(drawn_size.0 as f32, drawn_size.1 as f32);
        let view = ViewPoint::new(&scene.camera, drawn_resolution);
        let mut history = self.window_history.take();
        let elapsed = self.window_frame_start.elapsed();
        self.window_frame_start = Instant::now();
        if let Some(previous_view) = self.window_view
            && (previous_view.position.distance(view.position) > CAMERA_CUT_DISTANCE
                || self.window_camera_cut_count != scene.camera_cut_count)
        {
            self.window_history = history.take();
            self.forget_window_images();
        }
        self.advance_profile(elapsed);
        let profile = self.shown_profile();
        if !self.is_pass_on(Pass::Exposure) {
            self.window_ev100 = profile.exposure_ev100();
        } else if let Some(ev100) = self
            .light_passes
            .exposure
            .adapt(elapsed, &profile.exposure_settings(scene.place_darkness))
        {
            self.window_ev100 = ev100;
        }

        let request = FrameRequest {
            kind: FrameKind::Window,
            scene,
            width,
            height,
            drawn_size,
            frame_index: self.window_frame_index,
            exposure: compensated_exposure(self.window_ev100, scene),
            previous_view: self.window_view.unwrap_or(view),
            profile,
            shutter_share: self
                .window_view
                .and_then(|_| shutter_share(profile.motion_blur_intensity(), elapsed)),
            display: Some(color_view),
            contours: interface.contours(),
            interface: Some(&interface),
        };
        self.window_camera_cut_count = scene.camera_cut_count;
        let (encoder, new_history) = self.encode_frame(request, history);
        let commands = encoder.finish();
        self.cpu_timings.record(CpuStep::Encoding);
        self.queue.submit([commands]);
        self.window_history = new_history;
        self.window_view = Some(view);
        self.window_frame_index = self.window_frame_index.wrapping_add(1);
        self.light_passes.exposure.request_results();
        if let Some(timings) = &mut self.timings {
            timings.request_results();
        }
        self.cpu_timings.record(CpuStep::Submission);
        self.queue.present(surface_texture);
        self.cpu_timings.record(CpuStep::DisplayWait);
        if is_suboptimal {
            self.configure_surface();
        }
        Ok(true)
    }

    /// The next image has nothing in common with them.
    fn forget_window_images(&mut self) {
        self.window_view = None;
        self.blended_profile = None;
        self.light_passes.exposure.restart();
        self.light_passes.fog.forget_history();
        if let Some(history) = self.window_history.take() {
            history.release(&mut self.texture_pool);
        }
    }

    /// Independent of the window, which can be minimised. Goes through the same passes, but does not
    /// depend on the previous frames: when `is_smoothed`, it averages several images instead, and
    /// otherwise it has no anti-aliasing.
    pub fn take_screenshot(
        &mut self,
        scene: &Scene,
        width: u32,
        height: u32,
        interface: Option<InterfaceFrame>,
        is_smoothed: bool,
    ) -> anyhow::Result<Screenshot> {
        // Otherwise wgpu stops the game when the memory is full.
        let memory_scope = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation_scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let anti_aliasing = Pass::TemporalAntiAliasing as usize;
        let was_on = std::mem::replace(&mut self.are_passes_on[anti_aliasing], is_smoothed);
        let result = self.render_screenshot(scene, width, height, interface);
        self.are_passes_on[anti_aliasing] = was_on;
        let validation_error = pollster::block_on(validation_scope.pop());
        let memory_error = pollster::block_on(memory_scope.pop());
        if memory_error.is_some() || validation_error.is_some() {
            // It can hold textures that were never created.
            self.texture_pool.clear();
        }
        // First: a missing texture also makes everything that uses it invalid.
        if let Some(error) = memory_error {
            log::error!("{error}");
            bail!("the graphics card has not enough memory for an image of {width} x {height}");
        }
        if let Some(error) = validation_error {
            bail!("the graphics card refused an image of {width} x {height}: {error}");
        }
        result
    }

    fn render_screenshot(
        &mut self,
        scene: &Scene,
        width: u32,
        height: u32,
        mut interface: Option<InterfaceFrame>,
    ) -> anyhow::Result<Screenshot> {
        if let Some(interface) = &mut interface {
            self.interface_painter.update_textures(
                &self.device,
                &self.queue,
                &mut interface.textures,
            );
        }
        let limits = self.device.limits();
        let valid_sizes = 1..=limits.max_texture_dimension_2d;
        ensure!(
            valid_sizes.contains(&width) && valid_sizes.contains(&height),
            "this graphics card cannot hold an image of {width} x {height}: each side must be between 1 and {}",
            limits.max_texture_dimension_2d
        );
        let padded_bytes_per_row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer_size = u64::from(padded_bytes_per_row) * u64::from(height);
        ensure!(
            buffer_size <= limits.max_buffer_size,
            "this graphics card cannot hold an image of {width} x {height}: too many pixels"
        );

        let format = self.surface_configuration.format;
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let color_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("screenshot"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let color_view = color_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let read_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screenshot"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder =
            self.encode_screenshot(scene, width, height, &color_view, interface.as_ref())?;
        encoder.copy_texture_to_buffer(
            color_texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: None,
                },
            },
            extent,
        );
        self.queue.submit([encoder.finish()]);
        if (width, height) != self.drawn_size() {
            // The history of the window stays valid without the pool.
            self.texture_pool.clear();
        }

        self.wait_for(&read_buffer)?;
        let mapped_bytes = read_buffer.get_mapped_range(..)?;
        let bytes_per_row = width as usize * 4;
        let mut rgba = Vec::with_capacity(bytes_per_row * height as usize);
        for padded_row in mapped_bytes.chunks_exact(padded_bytes_per_row as usize) {
            rgba.extend_from_slice(&padded_row[..bytes_per_row]);
        }
        if format == wgpu::TextureFormat::Bgra8Unorm {
            for pixel in rgba.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        Ok(Screenshot {
            width,
            height,
            rgba,
        })
    }

    /// Until what was submitted has filled this buffer, which can then be read.
    fn wait_for(&self, read_buffer: &wgpu::Buffer) -> anyhow::Result<()> {
        let (sender, receiver) = mpsc::channel();
        read_buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // The receiver only disappears when waiting for the GPU failed, which is reported.
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .context("the graphics card did not finish the image")?;
        receiver
            .recv()
            .context("the image was never read back")?
            .context("cannot read the image back")
    }

    /// Metres along the camera axis, to what is seen at this place of the window, from (0, 0) at its
    /// top left corner to (1, 1). Draws the scene again: the last image can be older than the scene.
    pub fn distance_at(&mut self, scene: &Scene, place: Vec2) -> anyhow::Result<f32> {
        let (width, height) = match self.window_size() {
            (0, _) | (_, 0) => MINIMISED_WINDOW_IMAGE_SIZE,
            // The textures of the window are then used again.
            _ => self.drawn_size(),
        };
        let request = FrameRequest {
            kind: FrameKind::Accumulated(0),
            scene,
            width,
            height,
            drawn_size: (width, height),
            frame_index: 0,
            exposure: compensated_exposure(self.window_ev100, scene),
            previous_view: ViewPoint::new(&scene.camera, Vec2::new(width as f32, height as f32)),
            profile: self.shown_profile(),
            shutter_share: None,
            display: None,
            interface: None,
            contours: None,
        };
        // Only this pass keeps the depth after the frame.
        let anti_aliasing = Pass::TemporalAntiAliasing as usize;
        let was_on = std::mem::replace(&mut self.are_passes_on[anti_aliasing], true);
        let (mut encoder, history) = self.encode_frame(request, None);
        self.are_passes_on[anti_aliasing] = was_on;
        let history = history.context("the image has no depth")?;

        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("distance"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DISTANCE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.light_passes.depth_of_field.encode_distance(
            &self.device,
            &self.queue,
            &mut encoder,
            &LensImages {
                layouts: &self.layouts,
                pipelines: &self.pipelines.depth_of_field,
                frame_bind_group: &self.frame_bind_group,
                color: &history.color,
                depth: &history.depth,
            },
            place,
            &texture.create_view(&wgpu::TextureViewDescriptor::default()),
        );
        history.release(&mut self.texture_pool);
        let read_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("distance"),
            size: size_of::<f32>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read_buffer,
                layout: wgpu::TexelCopyBufferLayout::default(),
            },
            texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        self.wait_for(&read_buffer)?;
        let bytes = read_buffer.get_mapped_range(..)?;
        Ok(bytemuck::pod_read_unaligned(&bytes[..]))
    }

    /// Submits all the images but the last one, whose commands are returned.
    fn encode_screenshot(
        &mut self,
        scene: &Scene,
        width: u32,
        height: u32,
        display: &wgpu::TextureView,
        interface: Option<&InterfaceFrame>,
    ) -> anyhow::Result<wgpu::CommandEncoder> {
        let previous_view = ViewPoint::new(&scene.camera, Vec2::new(width as f32, height as f32));
        let profile = self.profile.values;
        let request = |kind, frame_index, ev100| FrameRequest {
            kind,
            scene,
            width,
            height,
            drawn_size: (width, height),
            frame_index,
            exposure: compensated_exposure(ev100, scene),
            previous_view,
            profile,
            shutter_share: None,
            display: None,
            interface: None,
            contours: interface.and_then(InterfaceFrame::contours),
        };

        let mut ev100 = self.profile.values.exposure_ev100();
        if self.is_pass_on(Pass::Exposure) {
            let metering_request = request(FrameKind::Metering, 0, self.window_ev100);
            let (encoder, _) = self.encode_frame(metering_request, None);
            self.queue.submit([encoder.finish()]);
            self.light_passes.exposure.request_results();
            ev100 = self.light_passes.exposure.measure_now(
                &self.device,
                &self.profile.values.exposure_settings(scene.place_darkness),
            )?;
        }

        let last_image = if self.is_pass_on(Pass::TemporalAntiAliasing) {
            SCREENSHOT_IMAGE_COUNT - 1
        } else {
            0
        };
        let mut history = None;
        for image in 0..last_image {
            let image_request = request(FrameKind::Accumulated(image), image, ev100);
            let (encoder, new_history) = self.encode_frame(image_request, history);
            self.queue.submit([encoder.finish()]);
            history = new_history;
        }
        let last_request = FrameRequest {
            display: Some(display.clone()),
            interface,
            ..request(FrameKind::Accumulated(last_image), last_image, ev100)
        };
        let (encoder, history) = self.encode_frame(last_request, history);
        if let Some(history) = history {
            history.release(&mut self.texture_pool);
        }
        Ok(encoder)
    }

    /// Takes the history of the previous image, and returns the one of this image.
    fn encode_frame(
        &mut self,
        request: FrameRequest<'_>,
        mut history: Option<TemporalHistory>,
    ) -> (wgpu::CommandEncoder, Option<TemporalHistory>) {
        let FrameRequest {
            kind,
            scene,
            width,
            height,
            drawn_size,
            ..
        } = request;
        let is_window = kind == FrameKind::Window;
        let is_shown = request.display.is_some();
        let is_temporal =
            self.is_pass_on(Pass::TemporalAntiAliasing) && kind != FrameKind::Metering;
        let resolution = Vec2::new(drawn_size.0 as f32, drawn_size.1 as f32);
        let resolution_share = resolution.y / height as f32;
        let mut weather = scene.weather;
        // Nor on a map, where the shadows of the clouds would be dark stains.
        if !self.is_pass_on(Pass::Clouds) || self.is_material_test_shown || !scene.has_haze {
            weather.cloud_coverage = 0.0;
        }
        if !self.is_pass_on(Pass::Fog) || self.is_material_test_shown {
            weather.fog_density = 0.0;
        }
        if self.is_material_test_shown {
            weather.rain = 0.0;
            weather.wetness = 0.0;
        }
        let mut uniforms = FrameUniforms::new(
            scene,
            &request.profile,
            request.exposure,
            resolution,
            request.frame_index,
            if is_temporal {
                jitter(request.frame_index, jitter_count(resolution_share))
            } else {
                Vec2::ZERO
            },
            &request.previous_view,
        );
        uniforms.resolution_share = resolution_share;
        if scene.wet_cab.is_some() {
            uniforms.near_occlusion_radius = CAB_OCCLUSION_RADIUS;
        }
        uniforms.weather = WeatherUniforms::new(
            &weather,
            &self.light_passes.vegetation.air,
            scene.camera.position,
            scene.direction_to_sun,
        );
        self.queue
            .write_buffer(&self.frame_uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
        self.light_passes.rain.prepare_frame(
            &self.queue,
            scene,
            &weather,
            self.light_passes.vegetation.air.seconds,
            shutter_seconds(request.profile.motion_blur_intensity()),
        );
        let content = FrameContent {
            scene,
            resolution,
            is_ground_grid_shown: self.is_ground_grid_shown,
            contours: request.contours,
            is_material_test: self.is_material_test_shown,
            has_terrain: !self.light_passes.terrain.is_empty(),
            is_remembered: is_window,
            detail_metric: self.detail_metric(&scene.detail_focus, scene.camera.position),
        };
        let are_lamps_needed = self.light_passes.lamps.prepare_frame(
            &self.queue,
            scene,
            resolution,
            self.are_passes_on[Pass::Lamps as usize] && !self.is_material_test_shown,
        );
        let are_signals_seen = self
            .light_passes
            .signal_lights
            .prepare_frame(&self.queue, scene)
            && !self.is_material_test_shown;
        self.light_passes
            .sky_visibility
            .prepare_frame(&self.queue, scene.camera.position);
        let cab = scene
            .wet_cab
            .as_ref()
            .filter(|_| !self.is_material_test_shown);
        self.light_passes
            .cab_light
            .prepare_frame(&self.queue, cab, scene.camera.position);
        let is_scene_replaced =
            self.scene_drawer
                .prepare_frame(&self.device, &self.queue, &self.layouts, &content);
        self.light_passes
            .terrain
            .prepare_frame(&self.device, &self.queue, &content);
        self.light_passes
            .vegetation
            .prepare_frame(&self.device, &self.queue, &content);
        self.light_passes.people.prepare_frame(
            &self.device,
            &self.queue,
            self.scene_drawer.textures(),
            &content,
        );
        if is_window {
            self.cpu_timings.record(CpuStep::Preparation);
        }
        if (!is_temporal || (is_window && is_scene_replaced))
            && let Some(old_history) = history.take()
        {
            old_history.release(&mut self.texture_pool);
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        let mut images = FrameImages::new(drawn_size.0, drawn_size.1, request.display);
        let interface = request
            .interface
            .filter(|frame| !frame.primitives.is_empty());
        let mut timings = self.timings.as_mut().filter(|_| is_window);
        if let Some(timings) = &mut timings {
            timings.begin_frame();
        }

        for description in &PASSES {
            let is_on = self.are_passes_on[description.pass as usize];
            let is_needed = match description.pass {
                Pass::Fog => weather.fog_density > 0.0,
                Pass::Lamps => are_lamps_needed,
                Pass::SignalLights => is_shown && are_signals_seen,
                Pass::Clouds => weather.cloud_coverage > 0.0,
                Pass::Reflections => {
                    !self.is_material_test_shown && self.quality.level().reflection_steps.is_some()
                }
                Pass::WetSurfaces => weather.wetness > 0.0,
                Pass::Rain => is_shown && weather.rain > 0.0,
                Pass::Windscreen => {
                    is_shown && scene.wet_cab.is_some() && weather.rain.max(weather.wetness) > 0.0
                }
                Pass::TemporalAntiAliasing => is_temporal,
                Pass::Exposure => matches!(kind, FrameKind::Window | FrameKind::Metering),
                Pass::DepthOfField => is_shown && scene.depth_of_field.is_some(),
                Pass::MotionBlur => request.shutter_share.is_some() && !is_scene_replaced,
                Pass::LocalExposure => is_shown && !request.profile.local_exposure().is_neutral(),
                Pass::ColorGrading => {
                    is_shown && request.profile.color_grade() != ColorGrade::NEUTRAL
                }
                Pass::Bloom | Pass::ToneMapping => is_shown,
                Pass::Interface => is_shown && interface.is_some(),
                _ => true,
            };
            if !is_needed || (!is_on && description.when_off == WhenOff::Skipped) {
                continue;
            }
            if description.pass == Pass::TemporalAntiAliasing {
                // From its result on, the images are as large as the one shown.
                (images.width, images.height) = (width, height);
            }
            let outputs: Vec<wgpu::TextureView> = description
                .outputs
                .iter()
                .map(|image| images.begin_write(*image, &self.device, &mut self.texture_pool))
                .collect();
            let timer = timings
                .as_deref_mut()
                .and_then(|timings| timings.measure(description.pass));
            let whole_pass = timer.and_then(|timer| timer.render(true, true));

            match description.pass {
                Pass::Atmosphere => self.light_passes.atmosphere.encode(
                    &self.queue,
                    &mut encoder,
                    &self.pipelines.atmosphere,
                    &AtmosphereParameters {
                        direction_to_sun: scene.direction_to_sun,
                        camera_height_metres: scene.camera.position.y as f32,
                        aerosol_optical_depth: request.profile.aerosol_optical_depth(),
                        ground_albedo: DISTANT_GROUND_COLOR,
                        is_enabled: is_on,
                    },
                    timer,
                ),
                Pass::Shadows => self.light_passes.shadows.encode(
                    &self.queue,
                    &mut encoder,
                    &self.pipelines.shadows,
                    &self.pipelines.culling,
                    &mut self.scene_drawer,
                    &self.light_passes.terrain,
                    &self.pipelines.terrain,
                    &self.light_passes.vegetation,
                    &self.pipelines.vegetation,
                    &self.light_passes.people,
                    &self.pipelines.people,
                    &ShadowView {
                        camera: &scene.camera,
                        direction_to_sun: scene.direction_to_sun,
                        aspect_ratio: resolution.x / resolution.y,
                        frame_index: request.frame_index,
                        is_complete: !is_window,
                        is_enabled: is_on,
                        is_in_cab: scene.wet_cab.is_some(),
                    },
                    timer,
                ),
                Pass::Fog => self.light_passes.fog.encode(
                    &self.device,
                    &self.queue,
                    &mut encoder,
                    FogPass {
                        pipelines: &self.pipelines.fog,
                        frame_bind_group: &self.frame_bind_group,
                        atmosphere_bind_group: self.light_passes.atmosphere.bind_group(),
                        shadow_bind_group: self.light_passes.shadows.bind_group(),
                        frame_index: request.frame_index,
                        exposure: request.exposure,
                        is_window,
                        output: &self.light_passes.atmosphere.fog_volume,
                        timer,
                    },
                ),
                Pass::Geometry => {
                    self.scene_drawer.cull_camera(
                        &self.queue,
                        &mut encoder,
                        &self.pipelines.culling,
                        timer.and_then(|timer| timer.compute(true, false)),
                    );
                    let (depth, surfaces) = outputs
                        .split_last()
                        .expect("the geometry pass writes several images");
                    let color_attachments: Vec<_> = surfaces
                        .iter()
                        .map(|view| Some(clear_attachment(view, wgpu::Color::TRANSPARENT)))
                        .collect();
                    let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some(description.name),
                        color_attachments: &color_attachments,
                        depth_stencil_attachment: Some(depth_attachment(
                            depth,
                            wgpu::LoadOp::Clear(0.0),
                        )),
                        timestamp_writes: timer.and_then(|timer| timer.render(false, true)),
                        ..Default::default()
                    });
                    render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
                    self.scene_drawer
                        .draw_geometry(&mut render_pass, &self.pipelines.geometry);
                    self.light_passes.people.draw_geometry(
                        &mut render_pass,
                        &self.pipelines.people,
                        self.scene_drawer.textures(),
                    );
                    self.light_passes
                        .terrain
                        .draw_geometry(&mut render_pass, &self.pipelines.terrain);
                    self.light_passes
                        .vegetation
                        .draw_geometry(&mut render_pass, &self.pipelines.vegetation);
                }
                Pass::AmbientOcclusion if is_on && !self.is_material_test_shown => {
                    AmbientOcclusionPass {
                        layouts: &self.layouts,
                        pipelines: &self.pipelines,
                        frame_bind_group: &self.frame_bind_group,
                        depth: images.read(FrameImage::Depth),
                        normal: images.read(FrameImage::Normal),
                        output: &outputs[0],
                        timer,
                    }
                    .encode(&self.device, &mut encoder, &mut self.texture_pool);
                }
                Pass::AmbientOcclusion => {
                    // The whole sky is visible.
                    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some(description.name),
                        color_attachments: &[Some(clear_attachment(
                            &outputs[0],
                            wgpu::Color::WHITE,
                        ))],
                        timestamp_writes: whole_pass,
                        ..Default::default()
                    });
                }
                Pass::ContactShadows => self.light_passes.shadows.encode_contact(
                    &self.device,
                    &mut encoder,
                    &self.pipelines.shadows,
                    &self.frame_bind_group,
                    images.read(FrameImage::Depth),
                    &outputs[0],
                    is_on,
                    timer,
                ),
                Pass::Lighting => {
                    // The shader numbers the images in the order of the pass list.
                    let resources: Vec<_> = description
                        .inputs
                        .iter()
                        .map(|image| wgpu::BindingResource::TextureView(images.read(*image)))
                        .collect();
                    let surfaces = create_bind_group(
                        &self.device,
                        description.name,
                        &self.layouts.lighting,
                        &resources,
                    );
                    FullscreenPass {
                        label: description.name,
                        pipeline: if self.is_material_test_shown {
                            &self.pipelines.material_test_lighting
                        } else {
                            &self.pipelines.lighting
                        },
                        bind_groups: &[
                            &self.frame_bind_group,
                            self.light_passes.atmosphere.bind_group(),
                            self.light_passes.shadows.bind_group(),
                            &surfaces,
                        ],
                        outputs: &[&outputs[0]],
                        timestamp_writes: whole_pass,
                    }
                    .encode(&mut encoder);
                }
                Pass::Lamps => {
                    let resources: Vec<_> = description
                        .inputs
                        .iter()
                        .map(|image| wgpu::BindingResource::TextureView(images.read(*image)))
                        .collect();
                    let surfaces = create_bind_group(
                        &self.device,
                        description.name,
                        &self.layouts.lighting,
                        &resources,
                    );
                    FullscreenPass {
                        label: description.name,
                        pipeline: &self.pipelines.lamps,
                        bind_groups: &[
                            &self.frame_bind_group,
                            self.light_passes.atmosphere.bind_group(),
                            &surfaces,
                        ],
                        outputs: &[images.read(description.updates[0])],
                        timestamp_writes: whole_pass,
                    }
                    .encode_over(&mut encoder);
                }
                Pass::Reflections => ReflectionPass {
                    layouts: &self.layouts,
                    pipelines: &self.pipelines.reflections,
                    frame_bind_group: &self.frame_bind_group,
                    atmosphere_bind_group: self.light_passes.atmosphere.bind_group(),
                    color: images.read(FrameImage::Color),
                    depth: images.read(FrameImage::Depth),
                    base_color: images.read(FrameImage::BaseColor),
                    normal: images.read(FrameImage::Normal),
                    material: images.read(FrameImage::Material),
                    ambient_occlusion: images.read(FrameImage::AmbientOcclusion),
                    pixel_size: self.quality.level().reflection_pixel_size,
                    timer,
                }
                .encode(&self.device, &mut encoder, &mut self.texture_pool),
                Pass::Clouds => encode_clouds(
                    &mut encoder,
                    &self.pipelines.clouds,
                    [
                        &self.frame_bind_group,
                        self.light_passes.atmosphere.bind_group(),
                    ],
                    images.read(description.updates[0]),
                    images.read(description.updates[1]),
                    whole_pass,
                ),
                Pass::Transparent => {
                    let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some(description.name),
                        color_attachments: &[
                            Some(update_attachment(images.read(description.updates[0]))),
                            Some(update_attachment(images.read(description.updates[1]))),
                        ],
                        depth_stencil_attachment: Some(depth_attachment(
                            images.read(description.updates[2]),
                            wgpu::LoadOp::Load,
                        )),
                        timestamp_writes: whole_pass,
                        ..Default::default()
                    });
                    render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
                    render_pass.set_bind_group(1, self.light_passes.atmosphere.bind_group(), &[]);
                    render_pass.set_bind_group(2, self.light_passes.shadows.bind_group(), &[]);
                    self.scene_drawer
                        .draw_transparent(&mut render_pass, &self.pipelines.transparent);
                }
                Pass::TemporalAntiAliasing => {
                    let history_key = TextureKey {
                        width,
                        height,
                        format: COLOR_FORMAT,
                    };
                    let history_color = self.texture_pool.acquire(&self.device, history_key);
                    let history_light = self.texture_pool.acquire(&self.device, history_key);
                    let depth = images.read(FrameImage::Depth);
                    self.temporal_anti_aliasing.encode(
                        &self.device,
                        &self.queue,
                        &mut encoder,
                        TemporalPass {
                            layouts: &self.layouts,
                            pipelines: &self.pipelines,
                            frame_bind_group: &self.frame_bind_group,
                            color: images.read(FrameImage::Color),
                            depth,
                            motion: images.read(FrameImage::Motion),
                            history: history.as_ref(),
                            accumulated_images: match kind {
                                FrameKind::Accumulated(image_count) => Some(image_count),
                                _ => None,
                            },
                            exposure: request.exposure,
                            output: &outputs[0],
                            new_history: &history_color,
                            new_light: &history_light,
                            timer,
                        },
                    );
                    self.texture_pool.retain(depth);
                    let new_history = TemporalHistory {
                        color: history_color,
                        light: history_light,
                        depth: depth.clone(),
                        exposure: request.exposure,
                    };
                    if let Some(old_history) = history.replace(new_history) {
                        old_history.release(&mut self.texture_pool);
                    }
                }
                Pass::Exposure => self.light_passes.exposure.encode(
                    &self.device,
                    &self.queue,
                    &mut encoder,
                    &self.pipelines.exposure,
                    images.read(FrameImage::Color),
                    request.exposure,
                    &scene.metering_area,
                    timer,
                ),
                Pass::SignalLights => self.light_passes.signal_lights.encode(
                    &self.device,
                    &mut encoder,
                    SignalLightPass {
                        label: description.name,
                        layout: &self.layouts.signal_lights,
                        pipeline: &self.pipelines.signal_lights,
                        frame_bind_group: &self.frame_bind_group,
                        atmosphere_bind_group: self.light_passes.atmosphere.bind_group(),
                        depth: images.read(FrameImage::Depth),
                        color: images.read(FrameImage::Color),
                        timestamp_writes: whole_pass,
                    },
                ),
                Pass::DepthOfField => {
                    if let Some(lens) = scene.depth_of_field {
                        self.light_passes.depth_of_field.encode(
                            &self.device,
                            &self.queue,
                            &mut encoder,
                            &mut self.texture_pool,
                            DepthOfFieldPass {
                                images: LensImages {
                                    layouts: &self.layouts,
                                    pipelines: &self.pipelines.depth_of_field,
                                    frame_bind_group: &self.frame_bind_group,
                                    color: images.read(FrameImage::Color),
                                    depth: images.read(FrameImage::Depth),
                                },
                                lens,
                                vertical_field_of_view: scene.camera.vertical_field_of_view,
                                is_window,
                                output: &outputs[0],
                                timer,
                            },
                        );
                    }
                }
                Pass::MotionBlur => {
                    if let Some(shutter_share) = request.shutter_share {
                        self.light_passes.motion_blur.encode(
                            &self.device,
                            &self.queue,
                            &mut encoder,
                            &mut self.texture_pool,
                            MotionBlurPass {
                                layouts: &self.layouts,
                                pipelines: &self.pipelines.motion_blur,
                                frame_bind_group: &self.frame_bind_group,
                                color: images.read(FrameImage::Color),
                                depth: images.read(FrameImage::Depth),
                                motion: images.read(FrameImage::Motion),
                                shutter_share,
                                output: &outputs[0],
                                timer,
                            },
                        );
                    }
                }
                Pass::WetSurfaces | Pass::Rain | Pass::Windscreen => {
                    self.light_passes.rain.encode(
                        &self.device,
                        &mut encoder,
                        RainPass {
                            description,
                            layouts: &self.layouts.rain,
                            pipelines: &self.pipelines.rain,
                            frame_bind_group: &self.frame_bind_group,
                            atmosphere_bind_group: self.light_passes.atmosphere.bind_group(),
                            images: &images,
                            outputs: &outputs,
                            timestamp_writes: whole_pass,
                        },
                    );
                }
                Pass::Bloom => self.light_passes.bloom.encode(
                    &self.device,
                    &mut encoder,
                    &self.pipelines.bloom,
                    history.as_ref().map(|history| &history.light),
                    images.read(description.updates[0]),
                    request.profile.bloom_intensity(),
                    timer,
                ),
                Pass::LocalExposure => self.light_passes.local_exposure.encode(
                    &self.device,
                    &self.queue,
                    &mut encoder,
                    &self.pipelines.local_exposure,
                    images.read(FrameImage::Color),
                    LocalExposureSettings {
                        compensation: scene.exposure_compensation,
                        ..request.profile.local_exposure()
                    },
                    &outputs[0],
                    timer,
                ),
                Pass::ColorGrading => self.light_passes.color_grading.encode(
                    &self.device,
                    &self.queue,
                    &mut encoder,
                    &self.layouts.color_grading,
                    &self.pipelines.color_grading,
                    images.read(FrameImage::Color),
                    request.profile.color_grade(),
                    &outputs[0],
                    timer,
                ),
                Pass::SafetyNet | Pass::ToneMapping => {
                    let input = create_bind_group(
                        &self.device,
                        description.name,
                        &self.layouts.input_image,
                        &[wgpu::BindingResource::TextureView(
                            images.read(FrameImage::Color),
                        )],
                    );
                    FullscreenPass {
                        label: description.name,
                        pipeline: match description.pass {
                            Pass::SafetyNet => &self.pipelines.safety_net,
                            _ if is_on => &self.pipelines.agx_tone_mapping,
                            _ => &self.pipelines.clamp_tone_mapping,
                        },
                        bind_groups: &[&input],
                        outputs: &[&outputs[0]],
                        timestamp_writes: whole_pass,
                    }
                    .encode(&mut encoder);
                }
                Pass::Interface => {
                    if let Some(frame) = interface {
                        self.interface_painter.encode(
                            &self.device,
                            &self.queue,
                            &mut encoder,
                            frame,
                            images.read(description.updates[0]),
                            whole_pass,
                        );
                    }
                }
            }

            for (image, view) in description.outputs.iter().zip(outputs) {
                images.finish_write(*image, view, &mut self.texture_pool);
            }
        }

        images.release_all(&mut self.texture_pool);
        if let Some(timings) = timings {
            timings.finish_encoding(&mut encoder);
        }
        (encoder, history)
    }
}

fn compensated_exposure(ev100: f64, scene: &Scene) -> f32 {
    profile::exposure_from_ev100(ev100 - f64::from(scene.exposure_compensation))
}

fn depth_attachment(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<f32>,
) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        }),
        stencil_ops: None,
    }
}
