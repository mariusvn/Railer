//! Draws the ground: chooses the level of detail of each part of the terrain, holds its textures, and
//! draws the ballast laid on it.
//!
//! Every pass draws the same blocks with the same shape, so that the ground does not cast shadows on
//! itself.

use std::ops::Range;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use glam::{DVec2, DVec3, Vec2, Vec3};
use wgpu::util::{BufferInitDescriptor, DeviceExt};

use super::ballast_drawer::{BallastDrawer, BallastPipelines};
use super::fullscreen_pass::create_bind_group;
use super::ground_materials::GroundMaterials;
use super::passes::{
    BASE_COLOR_FORMAT, DEPTH_FORMAT, MATERIAL_FORMAT, MOTION_FORMAT, NORMAL_FORMAT,
};
use super::scene_drawer::FrameContent;
use super::static_mesh::Frustum;
use super::upload_budget::{UploadBudget, create_texture};
use railer_scenery::mesh::{BedChunk, TrackPart};
use railer_scenery::terrain::{
    BLOCK_QUADS, COARSEST_LEVEL, DisplayedTile, FINEST_INTERVALS, LAND_SIDE, LevelLayout,
    LoadedTile, RoadPiece, SAMPLE_SPACING, TILE_SIZE, TOWN_SIDE, TileCoordinates, levels,
    surface_height, texture_level_count,
};

/// Metres. Must match shaders/terrain.wgsl, which also says when a level turns into the next one: it
/// has to be done at the end of its own range, and not to start where blocks of the finer level can
/// still be, up to 1.35 times the range of that one.
const FINEST_RANGE: f64 = 128.0;
const MOST_OPENINGS: usize = 8;

/// Of the openings cut at the tunnels, for one track. A portal hides their edges.
const OPENING_HALF_WIDTH: f32 = 3.0;
/// Above the platform: enough for the catenary.
const OPENING_HEIGHT: f32 = 7.7;
/// Leaves the bottom of the triangles, which the ballast hides.
const OPENING_BOTTOM: f32 = 0.05;

const VERTICES_PER_BLOCK_SIDE: u16 = BLOCK_QUADS as u16 + 1;
const INDEX_COUNT: u32 = (BLOCK_QUADS * BLOCK_QUADS * 6) as u32;
const ANISOTROPY: u16 = 8;
/// For the aerial images of all the tiles together. Beyond, tiles get smaller images.
const IMAGE_MEMORY_BUDGET: u64 = 1280 << 20;
/// Texels along one side of `tint_texture` in terrain.wgsl: about 4 m each, its `TINT_TEXEL_SIZE`.
const TINT_SIDE: usize = 256;
const INITIAL_BLOCK_CAPACITY: u64 = 4096;
/// Seconds after which the waves are back at their first place.
const WAVE_PERIOD: f64 = 1000.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlockInstance {
    tile_origin: Vec3,
    camera: Vec3,
    least_view_distance: f32,
    first_sample: [u32; 2],
    level: [u32; 4],
    is_grid_shown: u32,
    water_time: f32,
    /// Metres between two contour lines, 0 without any, then their opacity.
    contours: [f32; 2],
}

const BLOCK_VERTEX_BUFFER: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<BlockInstance>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x4,
        2 => Uint32x2,
        3 => Uint32x4,
        4 => Uint32,
        5 => Float32,
        6 => Float32x2,
    ],
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OpeningUniforms {
    position: Vec2,
    direction: Vec2,
    half_width: f32,
    bottom: f32,
    top: f32,
    padding: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TileUniforms {
    openings: [OpeningUniforms; MOST_OPENINGS],
    opening_count: u32,
    /// East then south, so that the rows of the fields go on from one tile to the next.
    coordinates: [i32; 2],
    padding: u32,
}

/// To be created again when the shaders change.
pub struct TerrainPipelines {
    geometry: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    ballast: BallastPipelines,
}

/// Which blocks of a tile are drawn, and where.
struct TileShape {
    coordinates: TileCoordinates,
    base: f64,
    levels: Vec<LevelLayout>,
    block_extents: Vec<[f32; 2]>,
    /// The coarsest level, for the height of the camera.
    coarsest_heights: Vec<f32>,
}

/// A version of a tile that is on the graphics card.
pub struct UploadedTile {
    shape: TileShape,
    bind_group: wgpu::BindGroup,
    image_bytes: u64,
    /// Without the image.
    other_bytes: u64,
}

/// Sends tiles to the graphics card, from any thread.
#[derive(Clone)]
pub struct TileUploader {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// For the tiles without water nor track, or without image: far from both, or fully transparent.
    no_surroundings: wgpu::TextureView,
    no_image: wgpu::TextureView,
    /// Far outside any edge, and in the country.
    no_paving_edges: wgpu::TextureView,
    no_paving_covers: wgpu::TextureView,
    no_roads: wgpu::Buffer,
    no_town: wgpu::TextureView,
    no_paint: wgpu::TextureView,
    /// Some grass, in the country.
    no_ground_shares: wgpu::TextureView,
    /// No opinion.
    no_ground_materials: wgpu::TextureView,
}

/// A square of `BLOCK_QUADS` quads on each side, at one level of detail.
#[derive(Clone, Copy)]
struct Block {
    layout: LevelLayout,
    column: usize,
    row: usize,
}

/// A block of the current frame. Its instance has the same index.
struct DrawnBlock {
    /// Index in the uploaded tiles.
    tile: usize,
    /// Relative to the camera.
    sphere_center: Vec3,
    sphere_radius: f32,
    is_in_view: bool,
}

pub struct TerrainDrawer {
    pub uploader: TileUploader,
    index_buffer: wgpu::Buffer,
    instance_buffer: wgpu::Buffer,
    pub materials: GroundMaterials,
    ballast: BallastDrawer,
    /// Stands still in screenshots, so that their images can be averaged.
    water_time: f32,
    first_frame: Instant,
    tiles: Vec<UploadedTile>,
    blocks: Vec<DrawnBlock>,
}

impl TerrainDrawer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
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
        let fragment_entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture_type = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let tile_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain tile"),
            entries: &[
                vertex_entry(0, wgpu::BufferBindingType::Storage { read_only: true }),
                fragment_entry(
                    1,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                fragment_entry(2, texture_type),
                fragment_entry(3, texture_type),
                fragment_entry(4, texture_type),
                fragment_entry(
                    5,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                fragment_entry(6, texture_type),
                fragment_entry(
                    7,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                fragment_entry(
                    8,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                fragment_entry(9, texture_type),
                fragment_entry(
                    10,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                fragment_entry(11, texture_type),
                fragment_entry(12, texture_type),
                fragment_entry(
                    13,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let materials = GroundMaterials::new(device, queue);
        let create_texel = |format, texel: &[u8]| {
            create_texture(device, queue, None, "no terrain", format, 1, texel)
        };
        Self {
            uploader: TileUploader {
                device: device.clone(),
                queue: queue.clone(),
                layout: tile_layout,
                sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("terrain"),
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    anisotropy_clamp: ANISOTROPY,
                    ..Default::default()
                }),
                no_surroundings: create_texel(wgpu::TextureFormat::Rg8Unorm, &[0; 2]),
                no_image: create_texel(wgpu::TextureFormat::Rgba8UnormSrgb, &[0; 4]),
                no_paving_edges: create_texel(wgpu::TextureFormat::Rg8Unorm, &[0; 2]),
                no_paving_covers: create_texel(wgpu::TextureFormat::R16Uint, &[0; 2]),
                no_roads: create_road_buffer(device, &[RoadPiece::zeroed()]),
                no_town: create_texel(wgpu::TextureFormat::R8Unorm, &[0]),
                no_paint: create_texel(wgpu::TextureFormat::Rgba8Uint, &[0; 4]),
                no_ground_shares: create_texel(wgpu::TextureFormat::Rgba8Unorm, &[153, 0, 0, 0]),
                no_ground_materials: create_texel(wgpu::TextureFormat::Rgba8Uint, &[0; 4]),
            },
            ballast: BallastDrawer::new(device),
            materials,
            water_time: 0.0,
            first_frame: Instant::now(),
            index_buffer: device.create_buffer_init(&BufferInitDescriptor {
                label: Some("terrain block"),
                contents: bytemuck::cast_slice(&block_indices()),
                usage: wgpu::BufferUsages::INDEX,
            }),
            instance_buffer: create_instance_buffer(
                device,
                INITIAL_BLOCK_CAPACITY * size_of::<BlockInstance>() as wgpu::BufferAddress,
            ),
            tiles: Vec::new(),
            blocks: Vec::new(),
        }
    }

    /// `projection_layout` is the group 0 of the shadow maps. `module` holds common.wgsl,
    /// geometry_buffer.wgsl, ground.wgsl, ground_materials.wgsl and terrain.wgsl. `ballast_module`
    /// holds common.wgsl, geometry_buffer.wgsl, ground_materials.wgsl and ballast.wgsl.
    pub fn create_pipelines(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        projection_layout: &wgpu::BindGroupLayout,
        module: &wgpu::ShaderModule,
        ballast_module: &wgpu::ShaderModule,
    ) -> TerrainPipelines {
        let targets = [
            BASE_COLOR_FORMAT,
            NORMAL_FORMAT,
            MATERIAL_FORMAT,
            MOTION_FORMAT,
        ]
        .map(|format| Some(wgpu::ColorTargetState::from(format)));
        let create_pipeline = |label, vertex_entry_point, first_layout, cull_mode, fragment| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[
                    Some(first_layout),
                    Some(&self.uploader.layout),
                    Some(&self.materials.layout),
                ],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vertex_entry_point),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(BLOCK_VERTEX_BUFFER)],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    // The shadow maps have the same format.
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment,
                multiview_mask: None,
                cache: None,
            })
        };
        TerrainPipelines {
            geometry: create_pipeline(
                "terrain",
                "vertex_terrain",
                frame_layout,
                Some(wgpu::Face::Back),
                Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("fragment_terrain"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &targets,
                }),
            ),
            shadow: create_pipeline(
                "terrain shadow",
                "vertex_terrain_shadow",
                projection_layout,
                None,
                None,
            ),
            ballast: self.ballast.create_pipelines(
                device,
                frame_layout,
                projection_layout,
                &self.materials.layout,
                ballast_module,
            ),
        }
    }

    /// Without any tile, the flat ground is drawn instead.
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// For a change of route.
    pub fn clear(&mut self) {
        self.tiles.clear();
        self.blocks.clear();
    }

    pub fn remove_tile(&mut self, coordinates: TileCoordinates) {
        self.tiles
            .retain(|tile| tile.shape.coordinates != coordinates);
        // They know the tiles by their place in the list.
        self.blocks.clear();
    }

    /// Replaces the ballast and the sleepers of a part of the track. An empty list removes them.
    pub fn set_ballast(&mut self, device: &wgpu::Device, part: TrackPart, chunks: &[BedChunk]) {
        self.ballast.set_chunks(device, part, chunks);
    }

    pub fn clear_ballast(&mut self) {
        self.ballast.clear();
    }

    /// Returns the previous version of the tile, if any.
    pub fn replace_tile(&mut self, tile: UploadedTile) -> Option<UploadedTile> {
        let known = self
            .tiles
            .iter_mut()
            .find(|known| known.shape.coordinates == tile.shape.coordinates);
        match known {
            Some(known) => Some(std::mem::replace(known, tile)),
            None => {
                self.tiles.push(tile);
                None
            }
        }
    }

    /// Replaces the previous version of the tile. Up to 40 MB for the most detailed ones, image
    /// included, all at once: while driving, tiles go through `TileUploader` instead.
    pub fn upload_tile(&mut self, tile: &LoadedTile) {
        let used_image_bytes: u64 = self
            .tiles
            .iter()
            .filter(|known| known.shape.coordinates != tile.displayed.coordinates)
            .map(|known| known.image_bytes)
            .sum();
        let available_bytes = IMAGE_MEMORY_BUDGET.saturating_sub(used_image_bytes);
        let uploaded = self.uploader.upload(tile, available_bytes, None);
        self.replace_tile(uploaded);
    }

    /// Chooses the blocks that the passes of the frame will draw.
    pub fn prepare_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        content: &FrameContent<'_>,
    ) {
        self.blocks.clear();
        self.ballast.prepare_frame(queue, content);
        if content.is_material_test {
            return;
        }
        if content.is_remembered {
            self.water_time = (self.first_frame.elapsed().as_secs_f64() % WAVE_PERIOD) as f32;
        }
        let camera = &content.scene.camera;
        let frustum = Frustum::new(
            camera.orientation(),
            camera.vertical_field_of_view,
            content.resolution.x / content.resolution.y,
        );
        let view = TerrainView::new(camera.position, self.tiles.iter().map(|tile| &tile.shape));
        let mut instances = Vec::new();
        for (index, tile) in self.tiles.iter().enumerate() {
            view.select_blocks(&tile.shape, |block| {
                let instance = BlockInstance {
                    water_time: self.water_time,
                    contours: content
                        .contours
                        .map_or([0.0; 2], |lines| [lines.step, lines.opacity]),
                    ..view.instance(&tile.shape, block, content.is_ground_grid_shown)
                };
                let (sphere_center, sphere_radius) = tile.shape.sphere(block, &instance);
                self.blocks.push(DrawnBlock {
                    tile: index,
                    sphere_center,
                    sphere_radius,
                    is_in_view: frustum.touches_sphere(sphere_center, sphere_radius),
                });
                instances.push(instance);
            });
        }
        let instance_bytes: &[u8] = bytemuck::cast_slice(&instances);
        let required_size = instance_bytes.len() as wgpu::BufferAddress;
        if required_size > self.instance_buffer.size() {
            self.instance_buffer =
                create_instance_buffer(device, required_size.next_power_of_two());
        }
        queue.write_buffer(&self.instance_buffer, 0, instance_bytes);
    }

    /// The caller sets the frame in group 0.
    pub fn draw_geometry(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &TerrainPipelines,
    ) {
        render_pass.set_bind_group(2, &self.materials.bind_group, &[]);
        // First what hides the rest.
        self.ballast.draw_geometry(render_pass, &pipelines.ballast);
        render_pass.set_pipeline(&pipelines.geometry);
        self.draw(render_pass, |block| block.is_in_view);
    }

    /// The caller sets the projection of the shadow map in group 0.
    pub fn draw_depth_only(
        &self,
        render_pass: &mut wgpu::RenderPass<'_>,
        pipelines: &TerrainPipelines,
        volume: &Frustum,
    ) {
        render_pass.set_bind_group(2, &self.materials.bind_group, &[]);
        self.ballast
            .draw_depth_only(render_pass, &pipelines.ballast, volume);
        render_pass.set_pipeline(&pipelines.shadow);
        self.draw(render_pass, |block| {
            volume.touches_sphere(block.sphere_center, block.sphere_radius)
        });
    }

    fn draw(&self, render_pass: &mut wgpu::RenderPass<'_>, is_drawn: impl Fn(&DrawnBlock) -> bool) {
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
        render_pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
        let mut first = 0;
        // Blocks of the same tile that follow one another are drawn together.
        for group in self
            .blocks
            .chunk_by(|block, next| block.tile == next.tile && is_drawn(block) == is_drawn(next))
        {
            let instances: Range<u32> = first..first + group.len() as u32;
            first = instances.end;
            if is_drawn(&group[0]) {
                render_pass.set_bind_group(1, &self.tiles[group[0].tile].bind_group, &[]);
                render_pass.draw_indexed(0..INDEX_COUNT, 0, instances);
            }
        }
    }
}

impl TileUploader {
    /// The image loses its largest levels until it fits. With a budget, waits for the frames to have
    /// room for each part of the tile.
    pub fn upload(
        &self,
        tile: &LoadedTile,
        largest_image_bytes: u64,
        budget: Option<&UploadBudget>,
    ) -> UploadedTile {
        let Self { device, queue, .. } = self;
        let LoadedTile {
            displayed,
            textures,
            paint,
            ..
        } = tile;
        let upload = |format, side, texels: &[u8]| {
            create_texture(device, queue, budget, "terrain", format, side, texels)
        };

        let mut image_view = self.no_image.clone();
        let mut tint_view = self.no_image.clone();
        let mut image_bytes = 0;
        if let Some(image) = &textures.image {
            // Block textures have sides that are multiples of 4.
            let is_compressed = !image.blocks.is_empty()
                && image.side >= 4
                && device
                    .features()
                    .contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
            let (format, mut texels): (_, &[u8]) = if is_compressed {
                (wgpu::TextureFormat::Bc1RgbaUnormSrgb, &image.blocks)
            } else {
                (
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    bytemuck::cast_slice(&image.texels),
                )
            };
            let block_side = format.block_dimensions().0 as usize;
            let block_size = format.block_copy_size(None).unwrap_or(1) as usize;
            let mut side = image.side;
            while side > block_side && texels.len() as u64 > largest_image_bytes {
                texels = &texels[side.div_ceil(block_side).pow(2) * block_size..];
                side /= 2;
            }
            image_bytes = texels.len() as u64;
            image_view = upload(format, side, texels);
            tint_view = image_view.clone();
            if is_compressed && image.side > TINT_SIDE {
                let level_count = texture_level_count(TINT_SIDE);
                let tint_size: usize = (0..level_count)
                    .map(|level| (TINT_SIDE >> level).pow(2))
                    .sum();
                let tint: &[u8] =
                    bytemuck::cast_slice(&image.texels[image.texels.len() - tint_size..]);
                image_bytes += tint.len() as u64;
                tint_view = upload(wgpu::TextureFormat::Rgba8UnormSrgb, TINT_SIDE, tint);
            }
        }
        let surroundings_view = if textures.surroundings.is_empty() {
            self.no_surroundings.clone()
        } else {
            upload(
                wgpu::TextureFormat::Rg8Unorm,
                textures.side,
                bytemuck::cast_slice(&textures.surroundings),
            )
        };
        let town_view = if textures.town_shares.is_empty() {
            self.no_town.clone()
        } else {
            upload(
                wgpu::TextureFormat::R8Unorm,
                TOWN_SIDE,
                &textures.town_shares,
            )
        };
        let ground_shares_view = if textures.ground_shares.is_empty() {
            self.no_ground_shares.clone()
        } else {
            upload(
                wgpu::TextureFormat::Rgba8Unorm,
                LAND_SIDE,
                bytemuck::cast_slice(&textures.ground_shares),
            )
        };
        let ground_materials_view = if textures.ground_materials.is_empty() {
            self.no_ground_materials.clone()
        } else {
            upload(
                wgpu::TextureFormat::Rgba8Uint,
                LAND_SIDE,
                bytemuck::cast_slice(&textures.ground_materials),
            )
        };
        let mut paving_edges_view = self.no_paving_edges.clone();
        let mut paving_covers_view = self.no_paving_covers.clone();
        let mut road_buffer = self.no_roads.clone();
        let mut paving_bytes = 0;
        if let Some(paving) = &displayed.paving {
            let edges: &[u8] = bytemuck::cast_slice(&paving.edges);
            let covers: &[u8] = bytemuck::cast_slice(&paving.covers);
            paving_edges_view = upload(wgpu::TextureFormat::Rg8Unorm, displayed.intervals, edges);
            paving_covers_view = upload(wgpu::TextureFormat::R16Uint, displayed.intervals, covers);
            if !paving.roads.is_empty() {
                road_buffer = create_road_buffer(device, &paving.roads);
            }
            paving_bytes = edges.len() + covers.len() + size_of_val(paving.roads.as_slice());
        }
        let mut paint_view = self.no_paint.clone();
        let mut paint_bytes = 0;
        if let Some(paint) = paint {
            let texels: &[u8] = bytemuck::cast_slice(&paint.texels);
            paint_view = upload(wgpu::TextureFormat::Rgba8Uint, FINEST_INTERVALS, texels);
            paint_bytes = texels.len();
        }
        let slope_view = upload(
            wgpu::TextureFormat::Rg16Float,
            textures.side,
            bytemuck::cast_slice(&textures.slopes),
        );
        let heights: &[u8] = bytemuck::cast_slice(&displayed.heights);
        if let Some(budget) = budget {
            budget.take(heights.len() as u64);
        }
        let height_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("terrain heights"),
            contents: heights,
            usage: wgpu::BufferUsages::STORAGE,
        });
        let uniform_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("terrain tile"),
            contents: bytemuck::bytes_of(&TileUniforms::new(displayed)),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        UploadedTile {
            bind_group: create_bind_group(
                device,
                "terrain tile",
                &self.layout,
                &[
                    height_buffer.as_entire_binding(),
                    uniform_buffer.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&slope_view),
                    wgpu::BindingResource::TextureView(&surroundings_view),
                    wgpu::BindingResource::TextureView(&image_view),
                    wgpu::BindingResource::Sampler(&self.sampler),
                    wgpu::BindingResource::TextureView(&paving_edges_view),
                    wgpu::BindingResource::TextureView(&paving_covers_view),
                    road_buffer.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&town_view),
                    wgpu::BindingResource::TextureView(&paint_view),
                    wgpu::BindingResource::TextureView(&tint_view),
                    wgpu::BindingResource::TextureView(&ground_shares_view),
                    wgpu::BindingResource::TextureView(&ground_materials_view),
                ],
            ),
            shape: TileShape::new(displayed),
            image_bytes,
            other_bytes: (heights.len()
                + size_of_val(textures.slopes.as_slice())
                + size_of_val(textures.surroundings.as_slice())
                + textures.town_shares.len()
                + size_of_val(textures.ground_shares.as_slice())
                + size_of_val(textures.ground_materials.as_slice())
                + paving_bytes
                + paint_bytes) as u64,
        }
    }
}

impl UploadedTile {
    /// On the graphics card.
    pub fn byte_count(&self) -> u64 {
        self.image_bytes + self.other_bytes
    }
}

/// Where the terrain is seen from.
struct TerrainView {
    camera_tile: TileCoordinates,
    /// The whole metre below the camera.
    reference_height: f64,
    /// From the corner of its tile, at the reference height.
    camera: DVec3,
    /// Height above the ground: from high above, no part of it needs the finest levels.
    least_view_distance: f64,
}

impl TerrainView {
    fn new<'a>(camera_position: DVec3, mut tiles: impl Iterator<Item = &'a TileShape>) -> Self {
        let horizontal_position = DVec2::new(camera_position.x, camera_position.z);
        let camera_tile = TileCoordinates::containing(horizontal_position);
        let from_corner = horizontal_position - camera_tile.corner();
        let reference_height = camera_position.y.floor();
        let ground_height = tiles
            .find(|tile| tile.coordinates == camera_tile)
            .map(|tile| {
                let samples = from_corner / TILE_SIZE * BLOCK_QUADS as f64;
                tile.base
                    + surface_height(&tile.coarsest_heights, BLOCK_QUADS, samples.x, samples.y)
            });
        Self {
            camera_tile,
            reference_height,
            camera: DVec3::new(
                from_corner.x,
                camera_position.y - reference_height,
                from_corner.y,
            ),
            least_view_distance: ground_height
                .map_or(0.0, |height| (camera_position.y - height).max(0.0)),
        }
    }

    fn select_blocks(&self, tile: &TileShape, mut select: impl FnMut(Block)) {
        let to_camera = DVec2::new(self.camera.x, self.camera.z) + self.camera_tile.corner()
            - tile.coordinates.corner();
        let finest = COARSEST_LEVEL + 1 - tile.levels.len();
        // The whole tile, cut in 4 as long as a finer level is in range.
        let mut waiting = vec![(COARSEST_LEVEL, 0, 0)];
        while let Some((level, column, row)) = waiting.pop() {
            let size = SAMPLE_SPACING * (BLOCK_QUADS << level) as f64;
            let corner = DVec2::new(column as f64, row as f64) * size;
            let distance = (to_camera.clamp(corner, corner + size) - to_camera).length();
            if level > finest && distance.max(self.least_view_distance) < level_range(level - 1) {
                waiting.extend(
                    [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .map(|(east, south)| (level - 1, column * 2 + east, row * 2 + south)),
                );
            } else {
                select(Block {
                    layout: tile.levels[level - finest],
                    column,
                    row,
                });
            }
        }
    }

    fn instance(&self, tile: &TileShape, block: Block, is_grid_shown: bool) -> BlockInstance {
        let Block {
            layout,
            column,
            row,
        } = block;
        let tile_corner = tile.coordinates.corner() - self.camera_tile.corner();
        let row_length = layout.intervals + 1;
        BlockInstance {
            // All whole numbers of metres.
            tile_origin: DVec3::new(
                tile_corner.x,
                tile.base - self.reference_height,
                tile_corner.y,
            )
            .as_vec3(),
            camera: self.camera.as_vec3(),
            least_view_distance: self.least_view_distance as f32,
            first_sample: [column, row].map(|block| (block * BLOCK_QUADS) as u32),
            level: [
                layout.level,
                layout.first_sample,
                // The next level follows.
                layout.first_sample + row_length * row_length,
                row_length,
            ]
            .map(|value| value as u32),
            is_grid_shown: u32::from(is_grid_shown),
            water_time: 0.0,
            contours: [0.0; 2],
        }
    }
}

/// Metres from the camera to which a level of detail is drawn.
fn level_range(level: usize) -> f64 {
    FINEST_RANGE * f64::from(1_u32 << level)
}

impl TileShape {
    fn new(tile: &DisplayedTile) -> Self {
        let coarsest_height_count = (BLOCK_QUADS + 1).pow(2);
        Self {
            coordinates: tile.coordinates,
            base: tile.base,
            levels: levels(tile.intervals).collect(),
            block_extents: tile.block_extents.clone(),
            coarsest_heights: tile.heights[tile.heights.len() - coarsest_height_count..].to_vec(),
        }
    }

    /// Around a block, relative to the camera.
    fn sphere(&self, block: Block, instance: &BlockInstance) -> (Vec3, f32) {
        let Block {
            layout,
            column,
            row,
        } = block;
        let blocks_per_side = layout.intervals / BLOCK_QUADS;
        let [lowest, highest] =
            self.block_extents[layout.first_block + row * blocks_per_side + column];
        let half_size = (TILE_SIZE / blocks_per_side as f64 * 0.5) as f32;
        let half_extents = Vec3::new(half_size, (highest - lowest) * 0.5, half_size);
        let corner = Vec3::new(
            2.0 * half_size * column as f32,
            lowest,
            2.0 * half_size * row as f32,
        );
        (
            instance.tile_origin + corner + half_extents - instance.camera,
            half_extents.length(),
        )
    }
}

impl TileUniforms {
    fn new(tile: &DisplayedTile) -> Self {
        let mut uniforms = Self::zeroed();
        for (opening, uniform) in tile.openings.iter().zip(&mut uniforms.openings) {
            let platform_height = (opening.platform_height - tile.base) as f32;
            *uniform = OpeningUniforms {
                position: (opening.position - tile.coordinates.corner()).as_vec2(),
                direction: opening.direction.as_vec2(),
                half_width: OPENING_HALF_WIDTH,
                bottom: platform_height + OPENING_BOTTOM,
                top: platform_height + OPENING_HEIGHT,
                padding: 0.0,
            };
        }
        uniforms.opening_count = tile.openings.len().min(MOST_OPENINGS) as u32;
        uniforms.coordinates = [tile.coordinates.east, tile.coordinates.south];
        uniforms
    }
}

/// Two triangles per quad, counter-clockwise seen from above. The cut goes from the north-west to the
/// south-east, as in `surface_height`.
fn block_indices() -> Vec<u16> {
    let quads = 0..VERTICES_PER_BLOCK_SIDE - 1;
    quads
        .clone()
        .flat_map(|row| {
            quads.clone().flat_map(move |column| {
                let north_west = row * VERTICES_PER_BLOCK_SIDE + column;
                let south_west = north_west + VERTICES_PER_BLOCK_SIDE;
                [
                    north_west,
                    south_west,
                    south_west + 1,
                    north_west,
                    south_west + 1,
                    north_west + 1,
                ]
            })
        })
        .collect()
}

fn create_road_buffer(device: &wgpu::Device, roads: &[RoadPiece]) -> wgpu::Buffer {
    device.create_buffer_init(&BufferInitDescriptor {
        label: Some("terrain roads"),
        contents: bytemuck::cast_slice(roads),
        usage: wgpu::BufferUsages::STORAGE,
    })
}

fn create_instance_buffer(device: &wgpu::Device, size: wgpu::BufferAddress) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("terrain blocks"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use railer_scenery::terrain::test_support::{displayed_tile, test_route};

    const MORPH_START: f32 = 0.7;
    const MORPH_END: f32 = 0.98;

    /// Same as `place_terrain_vertex` in the shader.
    fn place_vertex(instance: &BlockInstance, heights: &[f32], column: u32, row: u32) -> Vec3 {
        let [level, first_height, next_first_height, row_length] = instance.level;
        let spacing = SAMPLE_SPACING as f32 * (1_u32 << level) as f32;
        let grid_point = [
            instance.first_sample[0] + column,
            instance.first_sample[1] + row,
        ];
        let height_at = |first: u32, row_length: u32, [column, row]: [u32; 2]| {
            instance.tile_origin.y + heights[(first + row * row_length + column) as usize]
        };
        let place = |[column, row]: [u32; 2], spacing: f32| {
            let axis =
                |origin: f32, index: u32, camera: f32| (origin + index as f32 * spacing) - camera;
            Vec2::new(
                axis(instance.tile_origin.x, column, instance.camera.x),
                axis(instance.tile_origin.z, row, instance.camera.z),
            )
        };
        let mut position = place(grid_point, spacing);
        let mut height = height_at(first_height, row_length, grid_point);
        if level < COARSEST_LEVEL as u32 {
            let view_distance = position.length().max(instance.least_view_distance);
            let share_of_range = view_distance / level_range(level as usize) as f32;
            let morph =
                ((share_of_range - MORPH_START) / (MORPH_END - MORPH_START)).clamp(0.0, 1.0);
            let before = grid_point.map(|index| index / 2);
            let after = grid_point.map(|index| index.div_ceil(2));
            let next_row_length = row_length / 2 + 1;
            let height_before = height_at(next_first_height, next_row_length, before);
            let height_after = height_at(next_first_height, next_row_length, after);
            height = height * (1.0 - morph) + (height_before + height_after) * 0.5 * morph;
            if morph >= 1.0 {
                position = place(before, spacing * 2.0);
                height = height_before;
            }
        }
        Vec3::new(position.x, height - instance.camera.y, position.y)
    }

    /// A surface without crack holds each side of its triangles twice, or once along its outline.
    /// Blocks are whole inside, so their outlines are enough.
    #[test]
    fn blocks_meet_without_cracks() {
        const TILES: Range<i32> = -2..1;
        let (_, _, ground_track) = test_route();
        let tiles: Vec<(TileShape, Vec<f32>)> = TILES
            .flat_map(|south| TILES.map(move |east| TileCoordinates { east, south }))
            .map(|coordinates| {
                let tile = displayed_tile(coordinates, &ground_track);
                (TileShape::new(&tile), tile.heights)
            })
            .collect();

        for camera in [
            DVec3::new(0.0, 5.0, -1000.0),
            DVec3::new(-173.6, 5.0, -533.9),
            DVec3::new(431.2, 181.3, -1377.7),
            DVec3::new(-1810.4, 12.0, 700.1),
        ] {
            let view = TerrainView::new(camera, tiles.iter().map(|(shape, _)| shape));
            let mut sides: HashMap<[[u32; 3]; 2], u32> = HashMap::new();
            for (shape, heights) in &tiles {
                view.select_blocks(shape, |block| {
                    let instance = view.instance(shape, block, false);
                    let place = |column, row| place_vertex(&instance, heights, column, row);
                    let last = BLOCK_QUADS as u32;
                    for outline in [
                        (0..=last).map(|index| place(index, 0)).collect::<Vec<_>>(),
                        (0..=last).map(|index| place(index, last)).collect(),
                        (0..=last).map(|index| place(0, index)).collect(),
                        (0..=last).map(|index| place(last, index)).collect(),
                    ] {
                        for side in outline.windows(2) {
                            let mut ends = [side[0], side[1]]
                                .map(|end| (end + 0.0).to_array().map(f32::to_bits));
                            ends.sort_unstable();
                            if ends[0] != ends[1] {
                                *sides.entry(ends).or_default() += 1;
                            }
                        }
                    }
                });
            }

            let is_on_outline = |ends: &[[u32; 3]; 2]| {
                [0, 2].into_iter().any(|axis| {
                    let camera = camera.as_vec3()[axis];
                    [TILES.start, TILES.end].into_iter().any(|edge| {
                        let edge = edge as f32 * TILE_SIZE as f32 - camera;
                        ends.iter()
                            .all(|end| (f32::from_bits(end[axis]) - edge).abs() < 0.01)
                    })
                })
            };
            assert!(sides.len() > 10_000);
            for (ends, count) in &sides {
                let is_once = !count.is_multiple_of(2);
                let positions = ends.map(|end| end.map(f32::from_bits));
                assert_eq!(
                    is_once,
                    is_on_outline(ends),
                    "camera at {camera}: {positions:?}"
                );
            }
        }
    }
}
