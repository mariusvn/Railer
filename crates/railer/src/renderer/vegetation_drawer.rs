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

use super::fullscreen_pass::create_bind_group;
use super::passes::{
    BASE_COLOR_FORMAT, DEPTH_FORMAT, MATERIAL_FORMAT, MOTION_FORMAT, NORMAL_FORMAT,
};
use super::scene_drawer::FrameContent;
use super::static_mesh::Frustum;
use super::upload_budget::UploadBudget;
use crate::terrain::{Terrain, TileCoordinates};
use crate::vegetation::{
    Air, GRASS_CLUMPS_PER_PATCH, GRASS_PATCH_SIZE, GrassClump, GrassField, HEIGHT_STEPS,
    ImpostorImages, MovingVehicle, PLANT_CELL_SIZE, PLANT_CELLS_PER_SIDE, PatchCoordinates,
    PlantCell, PlantInstance, PlantLibrary, PlantVertex, SPECIES, TextureLevels, TilePlants,
};

/// Low plants only cast shadows in the first cascades, and no plant does in the last one.
const CASCADES_WITH_LOW_PLANTS: usize = 2;
const CASCADES_WITH_TALL_PLANTS: usize = 3;

// These must match shaders/vegetation.wgsl.
const FADE_SHARE: f32 = 0.2;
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

// These must match shaders/grass.wgsl.
const VERTICES_PER_BLADE: u16 = 7;
const BLADES_PER_TUFT: u16 = 14;
const GRASS_RANGE: f64 = 60.0;
const DENSE_RANGE: f32 = 10.0;
/// Metres before a patch is seen, to have the time to make it.
const PATCH_MARGIN: f64 = 8.0;
const MOST_PATCHES: usize = 128;
/// While driving. Three times what is needed at 400 km/h and 60 images per second.
const NEW_PATCHES_PER_FRAME: usize = 3;
/// Metres per second at which half of the grass is left.
const SPEED_OF_HALF_GRASS: f32 = 45.0;
/// Metres per second. Beyond, the camera did not move but jumped somewhere else.
const FASTEST_CAMERA: f64 = 200.0;

/// A telephoto lens shows impostors from closer than their images allow, rather than thousands of
/// models.
const SMALLEST_ZOOM: f32 = 0.35;

const MOST_TILES: usize = 2048;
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
    zoom: f32,
    grass_share: f32,
    vehicle_count: u32,
    padding: [u32; 3],
    vehicles: [VehicleWake; MOST_VEHICLES],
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

const GRASS_CLUMP_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<GrassClump>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32],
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
    /// Whether each place is taken.
    places: Arc<Mutex<Vec<bool>>>,
}

/// In the list of tiles of the drawer. Free again once dropped.
struct TilePlace {
    index: usize,
    places: Arc<Mutex<Vec<bool>>>,
}

struct UploadedPatch {
    coordinates: PatchCoordinates,
    origin: DVec3,
    /// Sorted.
    ranks: Vec<u8>,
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

pub struct VegetationDrawer {
    pub air: Air,
    pub uploader: PlantUploader,
    plant_layout: wgpu::BindGroupLayout,
    grass_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    tile_origin_buffer: wgpu::Buffer,
    patch_origin_buffer: wgpu::Buffer,
    /// Two triangles between four corners.
    square_index_buffer: wgpu::Buffer,
    tuft_index_buffer: wgpu::Buffer,
    clump_buffer: wgpu::Buffer,
    near_buffer: wgpu::Buffer,
    grass_bind_group: wgpu::BindGroup,
    /// Missing until the models are loaded. The grass does not need them.
    plants: Option<UploadedPlants>,
    /// Each one at its place.
    tiles: Vec<Option<UploadedTile>>,
    patches: Vec<Option<UploadedPatch>>,
    /// Two lists per variant, kept for their memory.
    near_lists: Vec<Vec<PlantInstance>>,
    near_draws: Vec<NearDraw>,
    far_draws: Vec<PlantRange>,
    grass_draws: Vec<Range<u32>>,
    /// Of the last frame, for the shadows.
    tile_origins: Vec<Vec4>,
    /// Of the last remembered frame.
    previous_seconds: Option<f64>,
    /// When the grass was last updated.
    grass_viewer: Option<(f64, DVec3)>,
    /// Of the camera, in metres per second. Smoothed.
    viewer_speed: f32,
}

impl VegetationDrawer {
    pub fn new(device: &wgpu::Device) -> Self {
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
        let grass_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass"),
            entries: &[
                vertex_entry(0, wgpu::BufferBindingType::Uniform),
                vertex_entry(1, read_only),
            ],
        });
        let uniform_buffer = create_buffer(
            "vegetation",
            size_of::<VegetationUniforms>(),
            wgpu::BufferUsages::UNIFORM,
        );
        let patch_origin_buffer = create_buffer(
            "grass patches",
            MOST_PATCHES * size_of::<Vec4>(),
            wgpu::BufferUsages::STORAGE,
        );
        Self {
            air: Air::default(),
            uploader: PlantUploader {
                device: device.clone(),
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
            tuft_index_buffer: create_index_buffer("tuft of grass", &tuft_indices()),
            clump_buffer: create_buffer(
                "tufts of grass",
                MOST_PATCHES * GRASS_CLUMPS_PER_PATCH * size_of::<GrassClump>(),
                wgpu::BufferUsages::VERTEX,
            ),
            near_buffer: create_near_buffer(
                device,
                INITIAL_NEAR_CAPACITY * size_of::<PlantInstance>() as wgpu::BufferAddress,
            ),
            grass_bind_group: create_bind_group(
                device,
                "grass",
                &grass_layout,
                &[
                    uniform_buffer.as_entire_binding(),
                    patch_origin_buffer.as_entire_binding(),
                ],
            ),
            plant_layout,
            grass_layout,
            uniform_buffer,
            patch_origin_buffer,
            plants: None,
            tiles: Vec::new(),
            patches: Vec::new(),
            near_lists: Vec::new(),
            near_draws: Vec::new(),
            far_draws: Vec::new(),
            grass_draws: Vec::new(),
            tile_origins: Vec::new(),
            previous_seconds: None,
            grass_viewer: None,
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
            grass: create_pipeline(
                grass_module,
                [frame_layout, &self.grass_layout],
                ["vertex_grass", "fragment_grass"],
                &[Some(GRASS_CLUMP_BUFFER)],
                &targets,
            ),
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
                });
            }
        }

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
        self.patches.clear();
        self.near_draws.clear();
        self.far_draws.clear();
        self.grass_draws.clear();
    }

    /// Replaces the plants of the tile, and lets its grass grow again. Returns the previous ones.
    pub fn replace_tile(&mut self, planted: PlantedTile) -> PlantedTile {
        let PlantedTile {
            coordinates,
            content,
        } = planted;
        let previous = self
            .tiles
            .iter_mut()
            .find_map(|tile| tile.take_if(|known| known.coordinates == coordinates));
        for patch in &mut self.patches {
            patch.take_if(|known| {
                let middle = known.coordinates.corner() + GRASS_PATCH_SIZE / 2.0;
                TileCoordinates::containing(middle) == coordinates
            });
        }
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

    /// Makes the grass around the camera, a few patches at a time. To be called once per frame, after
    /// `air` is updated.
    pub fn grow_grass(
        &mut self,
        queue: &wgpu::Queue,
        camera: DVec3,
        field: &GrassField,
        terrain: &Terrain,
    ) {
        let seconds = self.air.seconds;
        if let Some((previous_seconds, previous_camera)) =
            self.grass_viewer.replace((seconds, camera))
        {
            let elapsed = seconds - previous_seconds;
            let speed = camera.distance(previous_camera) / elapsed;
            if elapsed > 0.0 && speed < FASTEST_CAMERA {
                let progress = (elapsed as f32 * 1.5).min(1.0);
                self.viewer_speed += (speed as f32 - self.viewer_speed) * progress;
            }
        }

        let viewer = DVec2::new(camera.x, camera.z);
        let ground_height = terrain.ground_height(camera.x, -camera.z);
        let is_near_ground =
            ground_height.is_some_and(|height| (camera.y - height).abs() < GRASS_RANGE);
        let farthest = GRASS_RANGE + PATCH_MARGIN;
        for patch in &mut self.patches {
            patch.take_if(|known| {
                !is_near_ground
                    || distance_to_patch(viewer, known.coordinates) > farthest + PATCH_MARGIN
            });
        }
        if !is_near_ground {
            return;
        }
        let first = PatchCoordinates::containing(viewer - farthest);
        let last = PatchCoordinates::containing(viewer + farthest);
        let mut missing: Vec<(f64, PatchCoordinates)> = (first.south..=last.south)
            .flat_map(|south| {
                (first.east..=last.east).map(move |east| PatchCoordinates { east, south })
            })
            .map(|patch| (distance_to_patch(viewer, patch), patch))
            .filter(|(distance, patch)| {
                *distance <= farthest
                    && !self
                        .patches
                        .iter()
                        .flatten()
                        .any(|known| known.coordinates == *patch)
            })
            .collect();
        missing.sort_by(|(first, _), (second, _)| first.total_cmp(second));
        // After a jump, everything is needed at once.
        let is_arriving = self.patches.iter().all(Option::is_none);
        let most_patches = if is_arriving {
            MOST_PATCHES
        } else {
            NEW_PATCHES_PER_FRAME
        };
        for (_, coordinates) in missing.into_iter().take(most_patches) {
            let Some(mut patch) = field.grow(coordinates, terrain) else {
                continue;
            };
            let Some(place) = free_place(&mut self.patches, MOST_PATCHES) else {
                return;
            };
            for clump in &mut patch.clumps {
                clump.patch = place as u8;
            }
            let offset = place * GRASS_CLUMPS_PER_PATCH * size_of::<GrassClump>();
            queue.write_buffer(
                &self.clump_buffer,
                offset as wgpu::BufferAddress,
                bytemuck::cast_slice(&patch.clumps),
            );
            self.patches[place] = Some(UploadedPatch {
                coordinates,
                origin: patch.origin,
                ranks: patch.clumps.iter().map(|clump| clump.rank).collect(),
            });
        }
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
        self.grass_draws.clear();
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
        let zoom =
            ((camera.vertical_field_of_view * 0.5).tan() / usual_half_height).max(SMALLEST_ZOOM);
        let uniforms = self.uniforms(camera.position, zoom, content.is_remembered);
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        self.list_plants(camera.position, zoom, &frustum);
        queue.write_buffer(
            &self.tile_origin_buffer,
            0,
            bytemuck::cast_slice(&self.tile_origins),
        );
        self.write_near_plants(device, queue);

        let mut patch_origins = vec![Vec4::ZERO; self.patches.len()];
        for (place, patch) in self.patches.iter().enumerate() {
            let Some(patch) = patch else { continue };
            let origin = (patch.origin - camera.position).as_vec3();
            patch_origins[place] = origin.extend(0.0);
            let half_side = GRASS_PATCH_SIZE as f32 / 2.0;
            let middle = origin + Vec3::new(half_side, 0.0, half_side);
            if !frustum.touches_sphere(middle, half_side * 2.0) {
                continue;
            }
            let viewer = DVec2::new(camera.position.x, camera.position.z);
            let distance = distance_to_patch(viewer, patch.coordinates) as f32;
            let share = uniforms.grass_share * grass_share(distance);
            let count = drawn_count(&patch.ranks, |rank| *rank, share);
            if count > 0 {
                let first = (place * GRASS_CLUMPS_PER_PATCH) as u32;
                self.grass_draws.push(first..first + count);
            }
        }
        queue.write_buffer(
            &self.patch_origin_buffer,
            0,
            bytemuck::cast_slice(&patch_origins),
        );
    }

    fn uniforms(&mut self, camera: DVec3, zoom: f32, is_remembered: bool) -> VegetationUniforms {
        let air = &self.air;
        let mut elapsed = 0.0;
        // The images of a screenshot all show the same instant.
        if is_remembered {
            let since_last = air.seconds - self.previous_seconds.unwrap_or(air.seconds);
            if (0.0..=LONGEST_FRAME).contains(&since_last) {
                elapsed = since_last;
            }
            self.previous_seconds = Some(air.seconds);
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
            zoom,
            grass_share: 1.0 / (1.0 + self.viewer_speed / SPEED_OF_HALF_GRASS),
            vehicle_count: vehicles.len() as u32,
            padding: [0; 3],
            vehicles: wakes,
        }
    }

    fn list_plants(&mut self, camera: DVec3, zoom: f32, frustum: &Frustum) {
        for list in &mut self.near_lists {
            list.clear();
        }
        let Some(plants) = &self.plants else { return };
        let longest_model_range = SPECIES
            .iter()
            .map(|species| species.ranges[1])
            .fold(0.0, f32::max);
        let visible_range = |is_tall: bool| {
            SPECIES
                .iter()
                .filter(|species| species.is_tall == is_tall)
                .map(|species| species.ranges[2])
                .fold(0.0, f32::max)
        };
        let (tall_range, low_range) = (visible_range(true), visible_range(false));
        for (place, tile) in self.tiles.iter().enumerate() {
            let Some(tile) = tile else {
                self.tile_origins.push(Vec4::ZERO);
                continue;
            };
            let origin = tile.origin(camera);
            self.tile_origins.push(origin.extend(0.0));
            for (index, cell) in tile.cells.iter().enumerate() {
                let Some((middle, radius)) = cell_sphere(index, cell, origin) else {
                    continue;
                };
                let nearest = (middle.length() - radius).max(0.0) * zoom;
                if nearest < longest_model_range {
                    for range in [&cell.tall, &cell.low] {
                        for plant in &tile.instances[range.start as usize..range.end as usize] {
                            let variant_index = usize::from(plant.variant);
                            let variant = &plants.variants[variant_index];
                            let [is_detailed, is_light] =
                                variant.levels_in_view(plant, origin, zoom, frustum);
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
                for (range, visible_range) in [(&cell.tall, tall_range), (&cell.low, low_range)] {
                    let range = kept_range(tile, range, nearest / visible_range);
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
        if !self.grass_draws.is_empty() {
            render_pass.set_pipeline(&pipelines.grass);
            render_pass.set_bind_group(1, &self.grass_bind_group, &[]);
            render_pass
                .set_index_buffer(self.tuft_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
            render_pass.set_vertex_buffer(0, self.clump_buffer.slice(..));
            let index_count = u32::from(BLADES_PER_TUFT) * 15;
            for instances in &self.grass_draws {
                render_pass.draw_indexed(0..index_count, 0, instances.clone());
            }
        }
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
            for (index, cell) in tile.cells.iter().enumerate() {
                let is_touched = cell_sphere(index, cell, origin.truncate())
                    .is_some_and(|(middle, radius)| volume.touches_sphere(middle, radius));
                if is_touched {
                    add_range(&mut draws, place, cell.tall.clone());
                    if cascade < CASCADES_WITH_LOW_PLANTS {
                        add_range(&mut draws, place, cell.low.clone());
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

impl PlantUploader {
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
            UploadedTile {
                coordinates,
                place,
                base,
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
}

impl Variant {
    /// Whether the detailed and the light models of this plant are drawn. Same as `plant_fades` in
    /// the shader.
    fn levels_in_view(
        &self,
        plant: &PlantInstance,
        tile_origin: Vec3,
        zoom: f32,
        frustum: &Frustum,
    ) -> [bool; 2] {
        let horizontal = plant.position().as_vec2();
        let height = f32::from(plant.height) / HEIGHT_STEPS as f32;
        let foot = tile_origin + Vec3::new(horizontal.x, height, horizontal.y);
        let distance = foot.length() * zoom;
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

/// The first empty place, or a new one. Nothing when there are already `most_places`.
fn free_place<T>(places: &mut Vec<Option<T>>, most_places: usize) -> Option<usize> {
    if let Some(place) = places.iter().position(Option::is_none) {
        return Some(place);
    }
    if places.len() == most_places {
        return None;
    }
    places.push(None);
    Some(places.len() - 1)
}

/// Around the plants of a square, relative to the camera. Nothing when there are none.
fn cell_sphere(index: usize, cell: &PlantCell, tile_origin: Vec3) -> Option<(Vec3, f32)> {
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
    let half_extents = Vec3::new(side / 2.0, half_height, side / 2.0);
    Some((middle, half_extents.length() + CELL_MARGIN))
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

/// Same as in shaders/grass.wgsl, at a standstill.
fn grass_share(distance: f32) -> f32 {
    (DENSE_RANGE / distance.max(0.1)).min(1.0).powf(1.2)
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

/// Horizontal, zero inside the patch.
fn distance_to_patch(position: DVec2, patch: PatchCoordinates) -> f64 {
    let corner = patch.corner();
    position.distance(position.clamp(corner, corner + GRASS_PATCH_SIZE))
}

/// Of all the blades of a tuft. Each one has two corners at three heights, then its tip.
fn tuft_indices() -> Vec<u16> {
    (0..BLADES_PER_TUFT)
        .flat_map(|blade| {
            [0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4, 4, 5, 6]
                .map(|corner| blade * VERTICES_PER_BLADE + corner)
        })
        .collect()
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
        assert_eq!(size_of::<VariantUniforms>(), 48);
        assert_eq!(size_of::<PlantInstance>(), 16);
        assert_eq!(size_of::<GrassClump>(), 16);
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
