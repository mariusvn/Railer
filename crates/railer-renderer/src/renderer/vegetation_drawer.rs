//! Draws the plants: chooses the level of detail of the near ones, and what each pass draws.
//!
//! Near plants are listed one by one at each frame. The others stay in the buffers of their tile and
//! are drawn as impostors, a whole square of plants at a time. The shaders fade each plant from one
//! level to the next.

use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bytemuck::{Pod, Zeroable};
use glam::{DVec2, DVec3, Vec2, Vec3, Vec4};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use super::detail_focus::DetailMetric;
use super::fullscreen_pass::create_bind_group;
use super::grass_drawer::{GrassDrawer, GrassView, LEVEL_COUNT, level_values};
use super::passes::{
    BASE_COLOR_FORMAT, DEPTH_FORMAT, MATERIAL_FORMAT, MOTION_FORMAT, NORMAL_FORMAT,
};
use super::quality::VegetationDetail;
use super::scene_drawer::FrameContent;
use super::static_mesh::Frustum;
use super::upload_budget::UploadBudget;
use railer_scenery::terrain::{Terrain, TileCoordinates};
use railer_scenery::vegetation::{
    Air, GrassField, HEIGHT_STEPS, ImpostorImages, MovingVehicle, PLANT_CELL_SIZE,
    PLANT_CELLS_PER_SIDE, PlantCell, PlantInstance, PlantLibrary, PlantVertex, SPECIES,
    TextureLevels, TilePlants,
};

/// Low plants only cast shadows in the first cascades, and no plant does in the last one.
const CASCADES_WITH_LOW_PLANTS: usize = 2;
const CASCADES_WITH_TALL_PLANTS: usize = 3;

// These must match shaders/vegetation.wgsl.
const FADE_SHARE: f32 = 0.2;
/// Where the bark ends in the textures of the leaves.
const BARK_EDGE: f32 = 0.25;
const IMPOSTOR_SIDE: usize = 1024;
const LEAVES_SIDE: usize = 1024;

// These must match shaders/vegetation_air.wgsl.
const MOST_VEHICLES: usize = 8;
const GUST_PERIOD: f64 = 1024.0;
/// A whole number of oscillations: their speeds are multiples of 1/8 radian per second.
const TIME_PERIOD: f64 = 16.0 * std::f64::consts::PI * 64.0;
/// Metres per second.
const STRONG_WIND: f64 = 14.0;
/// Of the gusts, as a share of that of the wind.
const GUST_SPEED: f64 = 0.8;
/// Metres from the camera, beyond which the wake of a train is not seen.
const WAKE_RANGE: f64 = 150.0;
/// Seconds. After a longer pause, plants start again from where they are.
const LONGEST_FRAME: f64 = 0.25;

/// Metres in one frame. Beyond, the camera did not move but jumped somewhere else.
const LARGEST_CAMERA_MOVEMENT: f64 = 30.0;
/// Per second, how fast the density of the grass follows the speed.
const SPEED_SMOOTHING: f64 = 1.5;

/// A telephoto lens shows impostors from closer than their images allow, rather than thousands of
/// models.
const SMALLEST_ZOOM: f32 = 0.35;

const MOST_TILES: usize = 4096;
const INITIAL_NEAR_CAPACITY: u64 = 4096;
const ANISOTROPY: u16 = 4;
/// Metres added around a square of plants for their crowns and the wind.
const CELL_MARGIN: f32 = 8.0;
/// Above the ground, for the tallest trees.
const TALLEST_PLANT: f32 = 19.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct VehicleWake {
    rear: Vec3,
    speed: f32,
    front: Vec3,
    padding: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct VegetationUniforms {
    wind: Vec2,
    camera_offset: Vec2,
    gust_travel: Vec2,
    previous_gust_travel: Vec2,
    time: f32,
    elapsed: f32,
    model_zoom: f32,
    vehicle_count: u32,
    camera_movement: Vec3,
    visibility_zoom: f32,
    vehicles: [VehicleWake; MOST_VEHICLES],
    grass_levels: [[f32; 4]; LEVEL_COUNT],
    /// Dryness, height, share of the flowers and fall of the leaves, as in `Meadow`.
    meadow: [f32; 4],
    detail_metric: DetailMetric,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct VariantUniforms {
    center_height: f32,
    frame_radius: f32,
    crown_radius: f32,
    flexibility: f32,
    ranges: [f32; 3],
    leaves_layer: u32,
    impostor_corner: [f32; 2],
    impostor_size: f32,
    impostor_layer: u32,
    leaves_middle: f32,
    leaves_half_height: f32,
    leaves_radius: f32,
    brightness: f32,
    /// 1 for a plant that loses its leaves, or else 0.
    deciduous: f32,
    padding: [f32; 3],
}

/// Where the leaves of a plant are, without its few longest branches. Metres, for a scale of 1.
#[derive(Clone, Copy)]
pub struct Crown {
    /// Above the foot.
    pub bottom: f32,
    pub top: f32,
    pub radius: f32,
}

const PLANT_INSTANCE_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<PlantInstance>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![4 => Uint32x4],
};

const PLANT_VERTEX_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<PlantVertex>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x2,
        3 => Unorm8x4,
    ],
};

/// To be created again when the shaders change.
pub struct VegetationPipelines {
    detailed_plants: wgpu::RenderPipeline,
    light_plants: wgpu::RenderPipeline,
    impostors: wgpu::RenderPipeline,
    impostor_shadows: wgpu::RenderPipeline,
    grass: wgpu::RenderPipeline,
}

struct Variant {
    /// The detailed one, then the light one.
    meshes: [Range<u32>; 2],
    base_vertex: i32,
    ranges: [f32; 3],
    center_height: f32,
    frame_radius: f32,
}

struct UploadedPlants {
    variants: Vec<Variant>,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

struct UploadedTile {
    coordinates: TileCoordinates,
    /// Known by the instances.
    place: TilePlace,
    base: f64,
    instances: Vec<PlantInstance>,
    cells: Vec<PlantCell>,
    /// Around the spheres of all the cells, from the origin of the tile.
    sphere_center: Vec3,
    sphere_radius: f32,
    buffer: wgpu::Buffer,
}

/// The plants of a tile, on the graphics card. A tile can have none.
pub struct PlantedTile {
    coordinates: TileCoordinates,
    content: Option<UploadedTile>,
}

/// Sends plants to the graphics card, from any thread.
#[derive(Clone)]
pub struct PlantUploader {
    device: wgpu::Device,
    /// One per variant. Empty until the models are loaded.
    crowns: Arc<[Crown]>,
    /// Whether each place is taken.
    places: Arc<Mutex<Vec<bool>>>,
}

/// In the list of tiles of the drawer. Free again once dropped.
struct TilePlace {
    index: usize,
    places: Arc<Mutex<Vec<bool>>>,
}

/// Plants of the same variant and level of detail.
struct NearDraw {
    variant: usize,
    is_light: bool,
    instances: Range<u32>,
}

/// Plants that follow one another in the buffer of a tile.
#[derive(Clone, Debug, PartialEq)]
struct PlantRange {
    tile: usize,
    instances: Range<u32>,
}

/// From metres to the distances that `Species::ranges` are made for.
#[derive(Clone, Copy)]
struct PlantZoom {
    models: f32,
    visibility: f32,
}

pub struct VegetationDrawer {
    pub air: Air,
    pub detail: VegetationDetail,
    pub uploader: PlantUploader,
    plant_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    tile_origin_buffer: wgpu::Buffer,
    /// Two triangles between four corners.
    square_index_buffer: wgpu::Buffer,
    near_buffer: wgpu::Buffer,
    /// Missing until the models are loaded. The grass does not need them.
    plants: Option<UploadedPlants>,
    /// Each one at its place.
    tiles: Vec<Option<UploadedTile>>,
    grass: GrassDrawer,
    /// Two lists per variant, kept for their memory.
    near_lists: Vec<Vec<PlantInstance>>,
    near_draws: Vec<NearDraw>,
    far_draws: Vec<PlantRange>,
    /// Of the last frame, for the shadows.
    tile_origins: Vec<Vec4>,
    /// Of the last remembered frame.
    previous_seconds: Option<f64>,
    previous_camera: Option<DVec3>,
    /// Of the camera, in metres per second. Smoothed.
    viewer_speed: f32,
}

impl VegetationDrawer {
    pub fn new(device: &wgpu::Device, detail: VegetationDetail) -> Self {
        let create_buffer = |label, size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as wgpu::BufferAddress,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let create_index_buffer = |label, indices: &[u16]| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(indices),
                usage: wgpu::BufferUsages::INDEX,
            })
        };
        let vertex_entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let read_only = wgpu::BufferBindingType::Storage { read_only: true };
        let plant_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("plants"),
            entries: &[
                vertex_entry(0, wgpu::BufferBindingType::Uniform),
                vertex_entry(1, read_only),
                vertex_entry(2, read_only),
                texture_entry(3),
                texture_entry(4),
                texture_entry(5),
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let uniform_buffer = create_buffer(
            "vegetation",
            size_of::<VegetationUniforms>(),
            wgpu::BufferUsages::UNIFORM,
        );
        Self {
            air: Air::default(),
            detail,
            uploader: PlantUploader {
                device: device.clone(),
                crowns: Arc::default(),
                places: Arc::default(),
            },
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("plants"),
                // The bark goes on from the top to the bottom of the texture.
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: ANISOTROPY,
                ..Default::default()
            }),
            tile_origin_buffer: create_buffer(
                "vegetation tiles",
                MOST_TILES * size_of::<Vec4>(),
                wgpu::BufferUsages::STORAGE,
            ),
            square_index_buffer: create_index_buffer("impostor", &[0, 1, 3, 0, 3, 2]),
            near_buffer: create_near_buffer(
                device,
                INITIAL_NEAR_CAPACITY * size_of::<PlantInstance>() as wgpu::BufferAddress,
            ),
            grass: GrassDrawer::new(device, &uniform_buffer),
            plant_layout,
            uniform_buffer,
            plants: None,
            tiles: Vec::new(),
            near_lists: Vec::new(),
            near_draws: Vec::new(),
            far_draws: Vec::new(),
            tile_origins: Vec::new(),
            previous_seconds: None,
            previous_camera: None,
            viewer_speed: 0.0,
        }
    }

    /// `projection_layout` is the group 0 of the shadow maps. `plant_module` ends with
    /// vegetation.wgsl, and `grass_module` with grass.wgsl.
    pub fn create_pipelines(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        projection_layout: &wgpu::BindGroupLayout,
        plant_module: &wgpu::ShaderModule,
        grass_module: &wgpu::ShaderModule,
    ) -> VegetationPipelines {
        let targets = [
            BASE_COLOR_FORMAT,
            NORMAL_FORMAT,
            MATERIAL_FORMAT,
            MOTION_FORMAT,
        ]
        .map(|format| Some(wgpu::ColorTargetState::from(format)));
        let create_pipeline =
            |module: &wgpu::ShaderModule,
             layouts: [&wgpu::BindGroupLayout; 2],
             entry_points: [&str; 2],
             buffers: &[Option<wgpu::VertexBufferLayout<'static>>],
             targets: &[Option<wgpu::ColorTargetState>]| {
                let [vertex_entry_point, fragment_entry_point] = entry_points;
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(vertex_entry_point),
                    bind_group_layouts: &layouts.map(Some),
                    immediate_size: 0,
                });
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(vertex_entry_point),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module,
                        entry_point: Some(vertex_entry_point),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers,
                    },
                    // Leaves are seen from both sides.
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: Some(wgpu::DepthStencilState {
                        // The shadow maps have the same format.
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::Greater),
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState::default(),
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module,
                        entry_point: Some(fragment_entry_point),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets,
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            };
        let near_buffers = [Some(PLANT_VERTEX_BUFFER), Some(PLANT_INSTANCE_BUFFER)];
        let far_buffers = [Some(PLANT_INSTANCE_BUFFER)];
        let plant_layouts = [frame_layout, &self.plant_layout];
        VegetationPipelines {
            detailed_plants: create_pipeline(
                plant_module,
                plant_layouts,
                ["vertex_detailed_plant", "fragment_plant"],
                &near_buffers,
                &targets,
            ),
            light_plants: create_pipeline(
                plant_module,
                plant_layouts,
                ["vertex_light_plant", "fragment_plant"],
                &near_buffers,
                &targets,
            ),
            impostors: create_pipeline(
                plant_module,
                plant_layouts,
                ["vertex_impostor", "fragment_impostor"],
                &far_buffers,
                &targets,
            ),
            impostor_shadows: create_pipeline(
                plant_module,
                [projection_layout, &self.plant_layout],
                ["vertex_impostor_shadow", "fragment_impostor_shadow"],
                &far_buffers,
                &[],
            ),
            grass: self
                .grass
                .create_pipeline(device, frame_layout, grass_module),
        }
    }

    /// About 160 MB on the graphics card. Once per game.
    pub fn load_plants(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        library: &PlantLibrary,
    ) {
        let mut vertices: Vec<PlantVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut variants = Vec::new();
        let mut uniforms = Vec::new();
        let mut crowns = Vec::new();
        let mut places = ImpostorPlaces::default();
        let mut impostors: Vec<(ImpostorPlace, &ImpostorImages)> = Vec::new();
        for (leaves_layer, (species, model)) in SPECIES.iter().zip(&library.models).enumerate() {
            let base_vertex = vertices.len() as i32;
            let first_index = indices.len() as u32;
            vertices.extend_from_slice(&model.vertices);
            indices.extend_from_slice(&model.indices);
            for (levels, images) in model.levels.iter().zip(&model.impostors) {
                let place = places.reserve(images.color.side);
                impostors.push((place, images));
                let size = images.size;
                variants.push(Variant {
                    meshes: levels
                        .clone()
                        .map(|level| level.start + first_index..level.end + first_index),
                    base_vertex,
                    ranges: species.ranges,
                    center_height: size.center_height,
                    frame_radius: size.frame_radius,
                });
                let [detailed, _] = levels;
                let crown = Crown::measure(
                    &model.vertices,
                    &model.indices[detailed.start as usize..detailed.end as usize],
                );
                crowns.push(crown);
                let share = |texels: usize| texels as f32 / IMPOSTOR_SIDE as f32;
                uniforms.push(VariantUniforms {
                    center_height: size.center_height,
                    frame_radius: size.frame_radius,
                    crown_radius: size.crown_radius,
                    flexibility: species.flexibility,
                    ranges: species.ranges,
                    leaves_layer: leaves_layer as u32,
                    impostor_corner: place.corner.map(share),
                    impostor_size: share(images.color.side),
                    impostor_layer: place.layer,
                    leaves_middle: (crown.bottom + crown.top) * 0.5,
                    leaves_half_height: (crown.top - crown.bottom) * 0.5,
                    leaves_radius: crown.radius,
                    brightness: species.brightness,
                    deciduous: f32::from(u8::from(species.is_deciduous)),
                    padding: [0.0; 3],
                });
            }
        }

        self.uploader.crowns = crowns.into();

        let create_texture = |label, side: usize, layers: usize, levels: usize, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: side as u32,
                    height: side as u32,
                    depth_or_array_layers: layers as u32,
                },
                mip_level_count: levels as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let level_count =
            |texture: Option<&TextureLevels>| texture.map_or(1, |texture| texture.levels.len());
        let leaves = create_texture(
            "leaves",
            LEAVES_SIDE,
            library.models.len(),
            level_count(library.models.first().map(|model| &model.leaves)),
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        for (layer, model) in (0..).zip(&library.models) {
            write_levels(queue, &leaves, &model.leaves, [0, 0], layer);
        }
        let first_images = impostors.first().map(|(_, images)| *images);
        let impostor_colors = create_texture(
            "impostor colours",
            IMPOSTOR_SIDE,
            places.layer_count(),
            level_count(first_images.map(|images| &images.color)),
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        let impostor_reliefs = create_texture(
            "impostor reliefs",
            IMPOSTOR_SIDE / 2,
            places.layer_count(),
            level_count(first_images.map(|images| &images.relief)),
            wgpu::TextureFormat::Rgba8Unorm,
        );
        for (place, images) in &impostors {
            let corner = place.corner;
            write_levels(queue, &impostor_colors, &images.color, corner, place.layer);
            let half_corner = corner.map(|texels| texels / 2);
            write_levels(
                queue,
                &impostor_reliefs,
                &images.relief,
                half_corner,
                place.layer,
            );
        }

        let create_buffer = |label, contents: &[u8], usage| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let variant_buffer = create_buffer(
            "plant variants",
            bytemuck::cast_slice(&uniforms),
            wgpu::BufferUsages::STORAGE,
        );
        let [leaves_view, color_view, relief_view] = [&leaves, &impostor_colors, &impostor_reliefs]
            .map(|texture| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    // Also when there is a single layer.
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    ..Default::default()
                })
            });
        self.near_lists = vec![Vec::new(); 2 * variants.len()];
        self.plants = Some(UploadedPlants {
            variants,
            vertex_buffer: create_buffer(
                "plants",
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            index_buffer: create_buffer(
                "plants",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            ),
            bind_group: create_bind_group(
                device,
                "plants",
                &self.plant_layout,
                &[
                    self.uniform_buffer.as_entire_binding(),
                    self.tile_origin_buffer.as_entire_binding(),
                    variant_buffer.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&leaves_view),
                    wgpu::BindingResource::TextureView(&color_view),
                    wgpu::BindingResource::TextureView(&relief_view),
                    wgpu::BindingResource::Sampler(&self.sampler),
                ],
            ),
        });
        // Frees the upload memory.
        queue.submit([]);
    }

    /// For a change of route. The models stay.
    pub fn clear(&mut self) {
        self.tiles.clear();
        self.near_draws.clear();
        self.far_draws.clear();
        self.grass.clear();
    }

    /// Replaces the plants of the tile. Returns the previous ones.
    pub fn replace_tile(&mut self, planted: PlantedTile) -> PlantedTile {
        let PlantedTile {
            coordinates,
            content,
        } = planted;
        let previous = self
            .tiles
            .iter_mut()
            .find_map(|tile| tile.take_if(|known| known.coordinates == coordinates));
        if let Some(tile) = content {
            let place = tile.place.index;
            if self.tiles.len() <= place {
                self.tiles.resize_with(place + 1, || None);
            }
            self.tiles[place] = Some(tile);
        }
        PlantedTile {
            coordinates,
            content: previous,
        }
    }

    pub fn remove_tile(&mut self, coordinates: TileCoordinates) {
        self.replace_tile(PlantedTile {
            coordinates,
            content: None,
        });
    }

    /// Orders the grass around the camera, and shows what is ready. Once per frame.
    pub fn grow_grass(
        &mut self,
        queue: &wgpu::Queue,
        camera: DVec3,
        focus_strength: f32,
        metric: &DetailMetric,
        field: &GrassField,
        terrain: &Terrain,
    ) {
        let view = GrassView {
            camera,
            metric,
            has_focus: focus_strength > 0.0,
            detail: &self.detail,
        };
        self.grass.update(queue, &view, field, terrain);
    }

    /// Chooses what the passes of the frame will draw.
    pub fn prepare_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        content: &FrameContent<'_>,
    ) {
        self.near_draws.clear();
        self.far_draws.clear();
        self.grass.forget_draws();
        self.tile_origins.clear();
        if content.is_material_test {
            return;
        }
        let camera = &content.scene.camera;
        let frustum = Frustum::new(
            camera.orientation(),
            camera.vertical_field_of_view,
            content.resolution.x / content.resolution.y,
        );
        let usual_half_height = 30_f32.to_radians().tan();
        let view_zoom =
            ((camera.vertical_field_of_view * 0.5).tan() / usual_half_height).max(SMALLEST_ZOOM);
        let zoom = PlantZoom {
            models: view_zoom / self.detail.plant_model_range,
            visibility: view_zoom / self.detail.plant_visible_range,
        };
        let metric = &content.detail_metric;
        let focus_strength = content.scene.detail_focus.strength;
        let mut uniforms = self.uniforms(camera.position, zoom, content.is_remembered);
        uniforms.detail_metric = *metric;
        let meadow = content.scene.meadow;
        uniforms.meadow = [meadow.dryness, meadow.height, meadow.flowers, meadow.leaves];
        uniforms.grass_levels = level_values(self.viewer_speed, focus_strength, &self.detail);
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        self.list_plants(camera.position, zoom, metric, &frustum);
        queue.write_buffer(
            &self.tile_origin_buffer,
            0,
            bytemuck::cast_slice(&self.tile_origins),
        );
        self.write_near_plants(device, queue);

        self.grass.prepare_frame(
            queue,
            camera.position,
            metric,
            &uniforms.grass_levels,
            &frustum,
        );
    }

    fn uniforms(
        &mut self,
        camera: DVec3,
        zoom: PlantZoom,
        is_remembered: bool,
    ) -> VegetationUniforms {
        let air = &self.air;
        let mut elapsed = 0.0;
        let mut camera_movement = Vec3::ZERO;
        // The images of a screenshot all show the same instant.
        if is_remembered {
            let since_last = air.seconds - self.previous_seconds.unwrap_or(air.seconds);
            if (0.0..=LONGEST_FRAME).contains(&since_last) {
                elapsed = since_last;
            }
            self.previous_seconds = Some(air.seconds);
            let movement = camera - self.previous_camera.replace(camera).unwrap_or(camera);
            if movement.length() < LARGEST_CAMERA_MOVEMENT {
                camera_movement = movement.as_vec3();
                if elapsed > 0.0 {
                    let speed = (movement.length() / elapsed) as f32;
                    let progress = (elapsed * SPEED_SMOOTHING).min(1.0) as f32;
                    self.viewer_speed += (speed - self.viewer_speed) * progress;
                }
            }
        }
        let repeated = |position: DVec2| position.rem_euclid(DVec2::splat(GUST_PERIOD)).as_vec2();
        let travel = |seconds: f64| repeated(air.wind * GUST_SPEED * seconds);

        let mut vehicles: Vec<(f64, &MovingVehicle)> = air
            .vehicles
            .iter()
            .map(|vehicle| {
                let middle = (vehicle.rear + vehicle.front) / 2.0;
                (middle.distance(camera), vehicle)
            })
            .filter(|(distance, vehicle)| *distance < WAKE_RANGE && vehicle.speed.abs() > 1.0)
            .collect();
        vehicles.sort_by(|(first, _), (second, _)| first.total_cmp(second));
        vehicles.truncate(MOST_VEHICLES);
        let mut wakes = [VehicleWake::zeroed(); MOST_VEHICLES];
        for (wake, (_, vehicle)) in wakes.iter_mut().zip(&vehicles) {
            *wake = VehicleWake {
                rear: (vehicle.rear - camera).as_vec3(),
                speed: vehicle.speed as f32,
                front: (vehicle.front - camera).as_vec3(),
                padding: 0.0,
            };
        }
        VegetationUniforms {
            wind: (air.wind / STRONG_WIND).as_vec2(),
            camera_offset: repeated(DVec2::new(camera.x, camera.z)),
            gust_travel: travel(air.seconds),
            previous_gust_travel: travel(air.seconds - elapsed),
            time: air.seconds.rem_euclid(TIME_PERIOD) as f32,
            elapsed: elapsed as f32,
            model_zoom: zoom.models,
            vehicle_count: vehicles.len() as u32,
            camera_movement,
            visibility_zoom: zoom.visibility,
            vehicles: wakes,
            ..VegetationUniforms::zeroed()
        }
    }

    fn list_plants(
        &mut self,
        camera: DVec3,
        zoom: PlantZoom,
        metric: &DetailMetric,
        frustum: &Frustum,
    ) {
        for list in &mut self.near_lists {
            list.clear();
        }
        let Some(plants) = &self.plants else { return };
        let longest_model_range = SPECIES
            .iter()
            .map(|species| species.ranges[1])
            .fold(0.0, f32::max);
        let model_reach = metric.farthest_reach(longest_model_range / zoom.models);
        let visible_range = |is_tall: bool| {
            SPECIES
                .iter()
                .filter(|species| species.is_tall == is_tall)
                .map(|species| species.ranges[2])
                .fold(0.0, f32::max)
        };
        let (tall_range, low_range) = (visible_range(true), visible_range(false));
        let density = self.detail.plant_density;
        for (place, tile) in self.tiles.iter().enumerate() {
            let Some(tile) = tile else {
                self.tile_origins.push(Vec4::ZERO);
                continue;
            };
            let origin = tile.origin(camera);
            self.tile_origins.push(origin.extend(0.0));
            // Most tiles of a route have nothing to draw: their cells are not even looked at.
            let center = origin + tile.sphere_center;
            let nearest = (center.length() - tile.sphere_radius).max(0.0);
            let is_seen = nearest * zoom.visibility < tall_range.max(low_range)
                && frustum.touches_sphere(center, tile.sphere_radius);
            if nearest >= model_reach && !is_seen {
                continue;
            }
            for (index, cell) in tile.cells.iter().enumerate() {
                let Some(space) = CellSpace::new(index, cell, origin) else {
                    continue;
                };
                let (middle, radius) = (space.middle, space.half_extents.length());
                let nearest = (middle.length() - radius).max(0.0);
                let [tall, low] = [&cell.tall, &cell.low].map(|range| tile.thinned(range, density));
                if nearest < model_reach
                    && metric.least_distance(middle, space.half_extents) * zoom.models
                        < longest_model_range
                {
                    for range in [&tall, &low] {
                        for plant in &tile.instances[range.start as usize..range.end as usize] {
                            let variant_index = usize::from(plant.variant);
                            let variant = &plants.variants[variant_index];
                            let [is_detailed, is_light] =
                                variant.levels_in_view(plant, origin, zoom.models, metric, frustum);
                            if is_detailed {
                                self.near_lists[2 * variant_index].push(*plant);
                            }
                            if is_light {
                                self.near_lists[2 * variant_index + 1].push(*plant);
                            }
                        }
                    }
                }
                if !frustum.touches_sphere(middle, radius) {
                    continue;
                }
                for (range, visible_range) in [(&tall, tall_range), (&low, low_range)] {
                    let share_of_range = nearest * zoom.visibility / visible_range;
                    let range = kept_range(tile, range, share_of_range);
                    add_range(&mut self.far_draws, place, range);
                }
            }
        }
    }

    fn write_near_plants(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let mut instances: Vec<PlantInstance> = Vec::new();
        for (index, list) in self.near_lists.iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            let first = instances.len() as u32;
            instances.extend_from_slice(list);
            self.near_draws.push(NearDraw {
                variant: index / 2,
                is_light: index % 2 == 1,
                instances: first..instances.len() as u32,
            });
        }
        let instance_bytes: &[u8] = bytemuck::cast_slice(&instances);
        let required_size = instance_bytes.len() as wgpu::BufferAddress;
        if required_size > self.near_buffer.size() {
            self.near_buffer = create_near_buffer(device, required_size.next_power_of_two());
        }
        queue.write_buffer(&self.near_buffer, 0, instance_bytes);
    }

    /// The caller sets the frame in group 0.
    pub fn draw_geometry(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &VegetationPipelines,
    ) {
        if let Some(plants) = &self.plants {
            render_pass.set_bind_group(1, &plants.bind_group, &[]);
            render_pass.set_index_buffer(plants.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            render_pass.set_vertex_buffer(0, plants.vertex_buffer.slice(..));
            render_pass.set_vertex_buffer(1, self.near_buffer.slice(..));
            for is_light in [false, true] {
                render_pass.set_pipeline(if is_light {
                    &pipelines.light_plants
                } else {
                    &pipelines.detailed_plants
                });
                for draw in self
                    .near_draws
                    .iter()
                    .filter(|draw| draw.is_light == is_light)
                {
                    let variant = &plants.variants[draw.variant];
                    render_pass.draw_indexed(
                        variant.meshes[usize::from(is_light)].clone(),
                        variant.base_vertex,
                        draw.instances.clone(),
                    );
                }
            }
        }
        self.grass.draw(render_pass, &pipelines.grass);
        // Last, because they write their own depth: the graphics card cannot skip those hidden by
        // what comes later.
        self.draw_impostors(render_pass, &pipelines.impostors, &self.far_draws);
    }

    /// For the shadow map of this cascade. The caller sets its projection in group 0.
    pub fn draw_depth_only(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &VegetationPipelines,
        cascade: usize,
        volume: &Frustum,
    ) {
        if cascade >= CASCADES_WITH_TALL_PLANTS {
            return;
        }
        let mut draws = Vec::new();
        // The origins are those of the last frame, which is the one being drawn.
        for (place, (tile, origin)) in self.tiles.iter().zip(&self.tile_origins).enumerate() {
            let Some(tile) = tile else { continue };
            if !volume.touches_sphere(origin.truncate() + tile.sphere_center, tile.sphere_radius) {
                continue;
            }
            for (index, cell) in tile.cells.iter().enumerate() {
                let is_touched =
                    CellSpace::new(index, cell, origin.truncate()).is_some_and(|space| {
                        volume.touches_sphere(space.middle, space.half_extents.length())
                    });
                if is_touched {
                    let density = self.detail.plant_density;
                    add_range(&mut draws, place, tile.thinned(&cell.tall, density));
                    if cascade < CASCADES_WITH_LOW_PLANTS {
                        add_range(&mut draws, place, tile.thinned(&cell.low, density));
                    }
                }
            }
        }
        self.draw_impostors(render_pass, &pipelines.impostor_shadows, &draws);
    }

    fn draw_impostors(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        draws: &[PlantRange],
    ) {
        let Some(plants) = &self.plants else { return };
        if draws.is_empty() {
            return;
        }
        render_pass.set_pipeline(pipeline);
        render_pass.set_bind_group(1, &plants.bind_group, &[]);
        render_pass.set_index_buffer(
            self.square_index_buffer.slice(..),
            wgpu::IndexFormat::Uint16,
        );
        for group in draws.chunk_by(|draw, next| draw.tile == next.tile) {
            let Some(tile) = &self.tiles[group[0].tile] else {
                continue;
            };
            render_pass.set_vertex_buffer(0, tile.buffer.slice(..));
            for draw in group {
                render_pass.draw_indexed(0..6, 0, draw.instances.clone());
            }
        }
    }
}

impl Crown {
    fn measure(vertices: &[PlantVertex], indices: &[u32]) -> Self {
        const LEFT_OUT_SHARE: f32 = 0.05;
        const SMALLEST_SIZE: f32 = 0.1;
        let leaves: Vec<Vec3> = indices
            .iter()
            .map(|index| &vertices[*index as usize])
            .filter(|vertex| vertex.texture_coordinates[0] > BARK_EDGE)
            .map(|vertex| Vec3::from(vertex.position))
            .collect();
        let value_above = |share: f32, value: fn(&Vec3) -> f32| {
            let mut values: Vec<f32> = leaves.iter().map(value).collect();
            let index = (values.len().saturating_sub(1) as f32 * share) as usize;
            if values.is_empty() {
                return 0.0;
            }
            *values.select_nth_unstable_by(index, f32::total_cmp).1
        };
        let bottom = value_above(LEFT_OUT_SHARE, |leaf| leaf.y);
        Self {
            bottom,
            top: value_above(1.0 - LEFT_OUT_SHARE, |leaf| leaf.y).max(bottom + SMALLEST_SIZE),
            radius: value_above(1.0 - LEFT_OUT_SHARE, |leaf| leaf.x.hypot(leaf.z))
                .max(SMALLEST_SIZE),
        }
    }
}

impl PlantUploader {
    /// Of a variant, as numbered by the instances.
    pub fn crown(&self, variant: u8) -> Option<Crown> {
        self.crowns.get(usize::from(variant)).copied()
    }

    /// With a budget, waits for the frames to have room for the plants.
    pub fn upload(&self, plants: TilePlants, budget: Option<&UploadBudget>) -> PlantedTile {
        let TilePlants {
            coordinates,
            base,
            mut instances,
            cells,
            ..
        } = plants;
        let place = if instances.is_empty() {
            None
        } else {
            self.reserve_place()
        };
        let content = place.map(|place| {
            for plant in &mut instances {
                plant.tile = place.index as u32;
            }
            let contents: &[u8] = bytemuck::cast_slice(&instances);
            if let Some(budget) = budget {
                budget.take(contents.len() as u64);
            }
            let buffer = self.device.create_buffer_init(&BufferInitDescriptor {
                label: Some("plants of a tile"),
                contents,
                usage: wgpu::BufferUsages::VERTEX,
            });
            let (sphere_center, sphere_radius) = sphere_around(&cells);
            UploadedTile {
                coordinates,
                place,
                base,
                sphere_center,
                sphere_radius,
                buffer,
                instances,
                cells,
            }
        });
        PlantedTile {
            coordinates,
            content,
        }
    }

    fn reserve_place(&self) -> Option<TilePlace> {
        let mut places = lock(&self.places);
        let index = match places.iter().position(|is_taken| !is_taken) {
            Some(index) => index,
            None if places.len() < MOST_TILES => {
                places.push(false);
                places.len() - 1
            }
            None => {
                log::error!("more than {MOST_TILES} tiles have plants: some stay bare");
                return None;
            }
        };
        places[index] = true;
        Some(TilePlace {
            index,
            places: Arc::clone(&self.places),
        })
    }
}

fn lock(places: &Mutex<Vec<bool>>) -> MutexGuard<'_, Vec<bool>> {
    places.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Drop for TilePlace {
    fn drop(&mut self) {
        lock(&self.places)[self.index] = false;
    }
}

impl PlantedTile {
    /// On the graphics card.
    pub fn byte_count(&self) -> u64 {
        self.content.as_ref().map_or(0, |tile| tile.buffer.size())
    }
}

impl UploadedTile {
    /// Of its corner and its base, relative to the camera.
    fn origin(&self, camera: DVec3) -> Vec3 {
        let corner = self.coordinates.corner();
        (DVec3::new(corner.x, self.base, corner.y) - camera).as_vec3()
    }

    /// The part of these plants, sorted by rank, that a density leaves.
    fn thinned(&self, range: &Range<u32>, density: f32) -> Range<u32> {
        let plants = &self.instances[range.start as usize..range.end as usize];
        let count = plants.partition_point(|plant| f32::from(plant.rank) <= density * 255.0);
        range.start..range.start + count as u32
    }
}

impl Variant {
    /// Whether the detailed and the light models of this plant are drawn. Same as `plant_fades` in
    /// the shader.
    fn levels_in_view(
        &self,
        plant: &PlantInstance,
        tile_origin: Vec3,
        zoom: f32,
        metric: &DetailMetric,
        frustum: &Frustum,
    ) -> [bool; 2] {
        let horizontal = plant.position().as_vec2();
        let height = f32::from(plant.height) / HEIGHT_STEPS as f32;
        let foot = tile_origin + Vec3::new(horizontal.x, height, horizontal.y);
        let distance = metric.distance(foot) * zoom;
        // A little more than in the shader, whose rounding is not the same.
        let [detailed_range, light_range, _] = self.ranges.map(|range| range * 1.001);
        if distance >= light_range {
            return [false; 2];
        }
        let middle = foot + Vec3::Y * self.center_height * plant.scale();
        if !frustum.touches_sphere(middle, self.frame_radius * plant.scale() + 1.0) {
            return [false; 2];
        }
        [
            distance < detailed_range,
            distance > self.ranges[0] * (0.999 - FADE_SHARE),
        ]
    }
}

/// Where the images of an impostor are in their textures.
#[derive(Clone, Copy)]
struct ImpostorPlace {
    layer: u32,
    /// In texels.
    corner: [usize; 2],
}

/// Gives a whole layer to the large images, and a quarter of a layer to the others.
#[derive(Default)]
struct ImpostorPlaces {
    layer_count: u32,
    /// Quarters of the last shared layer that are left.
    free_quarters: Vec<ImpostorPlace>,
}

impl ImpostorPlaces {
    fn reserve(&mut self, side: usize) -> ImpostorPlace {
        if side < IMPOSTOR_SIDE
            && let Some(place) = self.free_quarters.pop()
        {
            return place;
        }
        let layer = self.layer_count;
        self.layer_count += 1;
        if side < IMPOSTOR_SIDE {
            let half = IMPOSTOR_SIDE / 2;
            self.free_quarters = [[half, half], [0, half], [half, 0]]
                .map(|corner| ImpostorPlace { layer, corner })
                .into();
        }
        ImpostorPlace {
            layer,
            corner: [0, 0],
        }
    }

    /// At least one, as a texture cannot be empty.
    fn layer_count(&self) -> usize {
        self.layer_count.max(1) as usize
    }
}

/// `corner` is in texels of the largest level.
fn write_levels(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    image: &TextureLevels,
    corner: [usize; 2],
    layer: u32,
) {
    for (level, texels) in image.levels.iter().enumerate() {
        let side = (image.side >> level) as u32;
        let [x, y] = corner.map(|texel| (texel >> level) as u32);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d { x, y, z: layer },
                aspect: wgpu::TextureAspect::All,
            },
            texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
    }
}

/// The box around the plants of a square, relative to the camera.
struct CellSpace {
    middle: Vec3,
    half_extents: Vec3,
}

impl CellSpace {
    /// Nothing when there are no plants.
    fn new(index: usize, cell: &PlantCell, tile_origin: Vec3) -> Option<Self> {
        if cell.tall.is_empty() && cell.low.is_empty() {
            return None;
        }
        let side = PLANT_CELL_SIZE as f32;
        let place = |index: usize| (index as f32 + 0.5) * side;
        let half_height = (cell.highest + TALLEST_PLANT - cell.lowest) / 2.0;
        let middle = tile_origin
            + Vec3::new(
                place(index % PLANT_CELLS_PER_SIDE),
                cell.lowest + half_height,
                place(index / PLANT_CELLS_PER_SIDE),
            );
        Some(Self {
            middle,
            half_extents: Vec3::new(side / 2.0, half_height, side / 2.0) + CELL_MARGIN,
        })
    }
}

/// Around the spheres of all these cells, from the origin of their tile.
fn sphere_around(cells: &[PlantCell]) -> (Vec3, f32) {
    let spaces = || {
        cells
            .iter()
            .enumerate()
            .filter_map(|(index, cell)| CellSpace::new(index, cell, Vec3::ZERO))
    };
    let lowest = spaces().fold(Vec3::INFINITY, |lowest, space| lowest.min(space.middle));
    let highest = spaces().fold(Vec3::NEG_INFINITY, |highest, space| {
        highest.max(space.middle)
    });
    let center = (lowest + highest) * 0.5;
    let radius = spaces()
        .map(|space| space.middle.distance(center) + space.half_extents.length())
        .fold(0.0, f32::max);
    (center, radius)
}

/// The plants that are left at a distance, given as a share of the visible range. Same as
/// `plant_fades` in the shader.
fn kept_range(tile: &UploadedTile, range: &Range<u32>, share_of_range: f32) -> Range<u32> {
    let wanted_share = (2.2 * (1.0 - share_of_range)).clamp(0.0, 1.0);
    let plants = &tile.instances[range.start as usize..range.end as usize];
    range.start..range.start + drawn_count(plants, |plant| plant.rank, wanted_share)
}

/// How many of these, sorted by rank, the shaders do not leave out.
fn drawn_count<T>(sorted: &[T], rank: impl Fn(&T) -> u8, share: f32) -> u32 {
    sorted.partition_point(|item| f32::from(rank(item)) / 255.0 < share * 1.125) as u32
}

fn add_range(draws: &mut Vec<PlantRange>, tile: usize, instances: Range<u32>) {
    if instances.is_empty() {
        return;
    }
    if let Some(last) = draws.last_mut()
        && last.tile == tile
        && last.instances.end == instances.start
    {
        last.instances.end = instances.end;
        return;
    }
    draws.push(PlantRange { tile, instances });
}

fn create_near_buffer(device: &wgpu::Device, size: wgpu::BufferAddress) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("near plants"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use railer_scenery::vegetation::{GrassBlade, GrassInstance};

    #[test]
    fn ranges_that_follow_one_another_are_drawn_together() {
        let mut draws = Vec::new();
        for (tile, instances) in [(0, 0..5), (0, 5..9), (0, 9..9), (0, 12..14), (1, 14..20)] {
            add_range(&mut draws, tile, instances);
        }
        let expected = [(0, 0..9), (0, 12..14), (1, 14..20)]
            .map(|(tile, instances)| PlantRange { tile, instances });
        assert_eq!(draws, expected);
    }

    #[test]
    fn uniforms_have_the_layout_of_the_shaders() {
        assert_eq!(std::mem::offset_of!(VegetationUniforms, time), 32);
        assert_eq!(std::mem::offset_of!(VegetationUniforms, vehicles), 64);
        assert_eq!(size_of::<VehicleWake>(), 32);
        assert_eq!(std::mem::offset_of!(VariantUniforms, impostor_corner), 32);
        assert_eq!(size_of::<VariantUniforms>(), 80);
        assert_eq!(size_of::<PlantInstance>(), 16);
        assert_eq!(
            std::mem::offset_of!(VegetationUniforms, camera_movement),
            48
        );
        assert_eq!(std::mem::offset_of!(VegetationUniforms, grass_levels), 320);
        assert_eq!(std::mem::offset_of!(VegetationUniforms, meadow), 384);
        assert_eq!(std::mem::offset_of!(VegetationUniforms, detail_metric), 400);
        assert_eq!(size_of::<VegetationUniforms>(), 448);
        assert_eq!(size_of::<GrassInstance>(), 16);
        assert_eq!(size_of::<GrassBlade>(), 32);
    }

    #[test]
    fn small_impostors_share_their_layers() {
        let mut places = ImpostorPlaces::default();
        let mut taken = Vec::new();
        for side in [1024, 512, 512, 1024, 512, 512, 512] {
            let ImpostorPlace { layer, corner } = places.reserve(side);
            assert!(!taken.contains(&(layer, corner)));
            taken.push((layer, corner));
        }
        assert_eq!(places.layer_count(), 4);
    }
}
