use std::panic;
use std::thread::{self, Scope, ScopedJoinHandle};

use railer_scenery::processor_cores::give_way;
use std::num::NonZeroU32;

use anyhow::anyhow;

use super::atmosphere::{Atmosphere, AtmospherePipelines};
use super::bloom::{Bloom, BloomPipelines};
use super::cab_light::CabLight;
use super::clouds::create_cloud_pipeline;
use super::color_grading::ColorGrading;
use super::culling::CullingPipelines;
use super::depth_of_field::{DISTANCE_FORMAT, DepthOfFieldEffect};
use super::draw_group::MESH_VERTEX_BUFFERS;
use super::exposure::Exposure;
use super::lamps::Lamps;
use super::local_exposure::{LocalExposure, LocalExposurePipelines};
use super::material_textures::{TEXTURE_ARRAY_FEATURES, TEXTURE_ARRAY_LENGTH, TEXTURE_FORMAT};
use super::motion_blur::MotionBlur;
use super::passes::{
    AMBIENT_OCCLUSION_FORMAT, BASE_COLOR_FORMAT, COLOR_FORMAT, DEPTH_FORMAT, MATERIAL_FORMAT,
    MOTION_FORMAT, NORMAL_FORMAT,
};
use super::people_drawer::{PERSON_VERTEX_BUFFERS, PeopleDrawer, PeoplePipelines};
use super::quality::QualityLevel;
use super::rain::Rain;
use super::reflections::ReflectionPipelines;
use super::shaders::ShaderSources;
use super::shadows::{ShadowPipelines, Shadows, create_depth_pipeline};
use super::signal_lights::SignalLights;
use super::sky_visibility::SkyVisibility;
use super::terrain_drawer::{TerrainDrawer, TerrainPipelines};
use super::vegetation_drawer::{VegetationDrawer, VegetationPipelines};
use super::volumetric_fog::{FogPipelines, VolumetricFog};

/// Visibility of the sky, and distance along the camera axis.
pub const HORIZON_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// Written by the geometry pass.
const GEOMETRY_FORMATS: [wgpu::TextureFormat; 4] = [
    BASE_COLOR_FORMAT,
    NORMAL_FORMAT,
    MATERIAL_FORMAT,
    MOTION_FORMAT,
];

const COLOR_IMAGE: wgpu::BindingType =
    image_type(wgpu::TextureSampleType::Float { filterable: true });
const IMAGE_ARRAY: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D2Array,
    multisampled: false,
};
const DEPTH_IMAGE: wgpu::BindingType = image_type(wgpu::TextureSampleType::Depth);
const SAMPLER: wgpu::BindingType = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
const UNIFORMS: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};

const READ_STORAGE: wgpu::BindingType = storage_type(true);
const WRITTEN_STORAGE: wgpu::BindingType = storage_type(false);

const fn storage_type(read_only: bool) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only },
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

const fn image_type(sample_type: wgpu::TextureSampleType) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

/// What the pipelines expect to be given. Fixed, so that a reloaded shader that needs something else
/// is refused when its pipeline is created, and not in the middle of a frame.
pub struct BindGroupLayouts {
    /// Group 0 of nearly every shader, see frame_uniforms.rs.
    pub frame: wgpu::BindGroupLayout,
    pub ground: wgpu::BindGroupLayout,
    /// Base colours of the meshes: all of them, or a single one without texture arrays. Then the
    /// textures of the surfaces. Group 3 of the shaders that draw meshes.
    pub material: wgpu::BindGroupLayout,
    pub has_texture_array: bool,
    /// The views culled together, then a draw group: groups 0 and 1 of the culling.
    pub cull_batch: wgpu::BindGroupLayout,
    pub draw_group: wgpu::BindGroupLayout,
    /// The input image of a full-screen pass.
    pub input_image: wgpu::BindGroupLayout,
    /// The depth and another image.
    pub ambient_occlusion: wgpu::BindGroupLayout,
    pub temporal: wgpu::BindGroupLayout,
    pub lighting: wgpu::BindGroupLayout,
    pub depth_of_field: wgpu::BindGroupLayout,
    pub motion_blur: wgpu::BindGroupLayout,
    pub color_grading: wgpu::BindGroupLayout,
    /// The first step of the reflections. The second one uses that of the lighting.
    pub reflection_rays: wgpu::BindGroupLayout,
    pub rain: RainLayouts,
    pub signal_lights: wgpu::BindGroupLayout,
}

/// Group 2 of the passes of the rain. Each one starts with the uniforms of rain.rs.
pub struct RainLayouts {
    pub wet_surfaces: wgpu::BindGroupLayout,
    pub falling: wgpu::BindGroupLayout,
    pub windscreen: wgpu::BindGroupLayout,
}

impl BindGroupLayouts {
    pub fn new(device: &wgpu::Device) -> Self {
        let create_layout = |label, visibility, types: &[wgpu::BindingType]| {
            let entries: Vec<wgpu::BindGroupLayoutEntry> = (0..)
                .zip(types)
                .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility,
                    ty: *ty,
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let compute = wgpu::ShaderStages::COMPUTE;
        let every_stage = wgpu::ShaderStages::VERTEX_FRAGMENT | compute;
        let has_texture_array = device.features().contains(TEXTURE_ARRAY_FEATURES);
        let material_entry = |binding, ty, count| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fragment,
            ty,
            count,
        };
        let texture_count = NonZeroU32::new(TEXTURE_ARRAY_LENGTH).filter(|_| has_texture_array);
        Self {
            frame: create_layout("frame", every_stage, &[UNIFORMS]),
            ground: create_layout("ground", wgpu::ShaderStages::VERTEX_FRAGMENT, &[UNIFORMS]),
            material: device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("material"),
                entries: &[
                    material_entry(0, COLOR_IMAGE, texture_count),
                    material_entry(1, SAMPLER, None),
                    material_entry(2, IMAGE_ARRAY, None),
                    material_entry(3, IMAGE_ARRAY, None),
                    material_entry(4, SAMPLER, None),
                ],
            }),
            has_texture_array,
            cull_batch: create_layout("culled views", compute, &[UNIFORMS]),
            draw_group: create_layout(
                "draw group",
                compute,
                &[
                    READ_STORAGE,
                    READ_STORAGE,
                    WRITTEN_STORAGE,
                    WRITTEN_STORAGE,
                    WRITTEN_STORAGE,
                ],
            ),
            input_image: create_layout("input image", fragment, &[COLOR_IMAGE]),
            ambient_occlusion: create_layout(
                "ambient occlusion",
                fragment,
                &[DEPTH_IMAGE, COLOR_IMAGE],
            ),
            temporal: create_layout(
                "temporal anti-aliasing",
                fragment,
                &[
                    COLOR_IMAGE,
                    DEPTH_IMAGE,
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                    DEPTH_IMAGE,
                    SAMPLER,
                    UNIFORMS,
                    COLOR_IMAGE,
                ],
            ),
            depth_of_field: create_layout(
                "depth of field",
                fragment,
                &[
                    UNIFORMS,
                    COLOR_IMAGE,
                    DEPTH_IMAGE,
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                ],
            ),
            motion_blur: create_layout(
                "motion blur",
                fragment,
                &[
                    UNIFORMS,
                    COLOR_IMAGE,
                    DEPTH_IMAGE,
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                ],
            ),
            color_grading: create_layout("color grading", fragment, &[COLOR_IMAGE, UNIFORMS]),
            reflection_rays: create_layout(
                "reflection rays",
                fragment,
                &[COLOR_IMAGE, DEPTH_IMAGE, COLOR_IMAGE, COLOR_IMAGE],
            ),
            rain: RainLayouts {
                wet_surfaces: create_layout(
                    "wet surfaces",
                    fragment,
                    &[UNIFORMS, COLOR_IMAGE, COLOR_IMAGE, COLOR_IMAGE, DEPTH_IMAGE],
                ),
                falling: create_layout(
                    "rain",
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                    &[UNIFORMS, DEPTH_IMAGE],
                ),
                windscreen: create_layout(
                    "windscreen",
                    fragment,
                    &[UNIFORMS, COLOR_IMAGE, DEPTH_IMAGE],
                ),
            },
            signal_lights: create_layout(
                "signal lights",
                wgpu::ShaderStages::VERTEX_FRAGMENT,
                &[UNIFORMS, DEPTH_IMAGE],
            ),
            lighting: create_layout(
                "lighting",
                fragment,
                &[
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                    DEPTH_IMAGE,
                    COLOR_IMAGE,
                    COLOR_IMAGE,
                ],
            ),
        }
    }
}

/// The passes that own their textures and buffers.
pub struct LightPasses {
    pub atmosphere: Atmosphere,
    pub sky_visibility: SkyVisibility,
    pub cab_light: CabLight,
    pub lamps: Lamps,
    pub shadows: Shadows,
    pub fog: VolumetricFog,
    pub exposure: Exposure,
    pub depth_of_field: DepthOfFieldEffect,
    pub motion_blur: MotionBlur,
    pub bloom: Bloom,
    pub local_exposure: LocalExposure,
    pub color_grading: ColorGrading,
    pub rain: Rain,
    pub signal_lights: SignalLights,
    pub terrain: TerrainDrawer,
    pub vegetation: VegetationDrawer,
    pub people: PeopleDrawer,
}

impl LightPasses {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, level: &QualityLevel) -> Self {
        let sky_visibility = SkyVisibility::new(device);
        let cab_light = CabLight::new(device);
        let lamps = Lamps::new(device);
        Self {
            atmosphere: Atmosphere::new(
                device,
                &sky_visibility,
                &cab_light,
                &lamps,
                level.fog_grid_size,
            ),
            sky_visibility,
            cab_light,
            lamps,
            shadows: Shadows::new(device, level.shadow_map_size, level.shadow_cascade_count),
            fog: VolumetricFog::new(device, level.fog_grid_size),
            exposure: Exposure::new(device),
            depth_of_field: DepthOfFieldEffect::new(device),
            motion_blur: MotionBlur::new(device),
            bloom: Bloom::new(device),
            local_exposure: LocalExposure::new(device),
            color_grading: ColorGrading::new(device),
            rain: Rain::new(device),
            signal_lights: SignalLights::new(device),
            terrain: TerrainDrawer::new(device, queue),
            vegetation: VegetationDrawer::new(device, level.vegetation),
            people: PeopleDrawer::new(device, level.people),
        }
    }

    /// Creates again what depends on the level. The pipelines must then be compiled again.
    pub fn change_level(&mut self, device: &wgpu::Device, level: &QualityLevel) {
        self.atmosphere = Atmosphere::new(
            device,
            &self.sky_visibility,
            &self.cab_light,
            &self.lamps,
            level.fog_grid_size,
        );
        self.shadows = Shadows::new(device, level.shadow_map_size, level.shadow_cascade_count);
        self.fog = VolumetricFog::new(device, level.fog_grid_size);
        self.vegetation.detail = level.vegetation;
        self.people.detail = level.people;
    }
}

pub struct GeometryPipelines {
    pub single_sided_mesh: wgpu::RenderPipeline,
    pub double_sided_mesh: wgpu::RenderPipeline,
    pub thin_mesh: wgpu::RenderPipeline,
    pub ground: wgpu::RenderPipeline,
}

pub struct TransparentPipelines {
    pub thin_mesh: wgpu::RenderPipeline,
    pub single_sided_glass: wgpu::RenderPipeline,
    pub double_sided_glass: wgpu::RenderPipeline,
}

pub struct DepthOfFieldPipelines {
    pub circles: wgpu::RenderPipeline,
    pub split: wgpu::RenderPipeline,
    pub tiles: wgpu::RenderPipeline,
    pub gather: wgpu::RenderPipeline,
    pub fill_gaps: wgpu::RenderPipeline,
    pub composite: wgpu::RenderPipeline,
    /// Not a step of the pass: measures the distance of one place of the image.
    pub distance: wgpu::RenderPipeline,
}

pub struct MotionBlurPipelines {
    pub velocity: wgpu::RenderPipeline,
    pub row_tiles: wgpu::RenderPipeline,
    pub tiles: wgpu::RenderPipeline,
    pub neighbour_tiles: wgpu::RenderPipeline,
    pub blur: wgpu::RenderPipeline,
}

pub struct RainPipelines {
    pub wet_surfaces: wgpu::RenderPipeline,
    pub falling: wgpu::RenderPipeline,
    pub windscreen: wgpu::RenderPipeline,
}

pub struct Pipelines {
    pub mipmap: wgpu::RenderPipeline,
    pub atmosphere: AtmospherePipelines,
    pub shadows: ShadowPipelines,
    pub fog: FogPipelines,
    pub clouds: wgpu::RenderPipeline,
    pub culling: CullingPipelines,
    pub geometry: GeometryPipelines,
    pub horizons: wgpu::RenderPipeline,
    pub ambient_occlusion_filter: wgpu::RenderPipeline,
    pub lighting: wgpu::RenderPipeline,
    pub lamps: wgpu::RenderPipeline,
    pub reflections: ReflectionPipelines,
    /// The same lighting under a uniform sky.
    pub material_test_lighting: wgpu::RenderPipeline,
    pub transparent: TransparentPipelines,
    pub safety_net: wgpu::RenderPipeline,
    pub temporal: wgpu::RenderPipeline,
    pub accumulation: wgpu::RenderPipeline,
    pub exposure: wgpu::ComputePipeline,
    pub depth_of_field: DepthOfFieldPipelines,
    pub motion_blur: MotionBlurPipelines,
    pub bloom: BloomPipelines,
    pub local_exposure: LocalExposurePipelines,
    pub color_grading: wgpu::RenderPipeline,
    pub rain: RainPipelines,
    pub signal_lights: wgpu::RenderPipeline,
    pub agx_tone_mapping: wgpu::RenderPipeline,
    pub clamp_tone_mapping: wgpu::RenderPipeline,
    pub terrain: TerrainPipelines,
    pub vegetation: VegetationPipelines,
    pub people: PeoplePipelines,
}

impl Pipelines {
    /// Reports a broken shader as an error, where wgpu would otherwise stop the game.
    // shortcut: compiles everything when one shader changes, compile only its pipelines once a
    // reload takes more than a moment.
    pub fn compile(
        device: &wgpu::Device,
        layouts: &BindGroupLayouts,
        light_passes: &LightPasses,
        display_format: wgpu::TextureFormat,
        sources: &ShaderSources,
    ) -> anyhow::Result<Self> {
        let LightPasses {
            atmosphere,
            shadows,
            fog,
            exposure,
            depth_of_field: _,
            motion_blur: _,
            bloom,
            local_exposure,
            color_grading: _,
            rain: _,
            signal_lights: _,
            terrain,
            vegetation,
            people,
            sky_visibility: _,
            cab_light: _,
            lamps: _,
        } = light_passes;
        let create_module = |file_names: &[&'static str]| sources.create_module(device, file_names);
        let create_sparse_layout =
            |label, bind_group_layouts: &[Option<&wgpu::BindGroupLayout>]| {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(label),
                    bind_group_layouts,
                    immediate_size: 0,
                })
            };
        let create_layout = |label, bind_group_layouts: &[&wgpu::BindGroupLayout]| {
            let bind_group_layouts: Vec<Option<&wgpu::BindGroupLayout>> = bind_group_layouts
                .iter()
                .map(|layout| Some(*layout))
                .collect();
            create_sparse_layout(label, &bind_group_layouts)
        };
        let create_fullscreen = |file_names: &[&'static str],
                                 fragment_entry_point: &str,
                                 layout: &wgpu::PipelineLayout,
                                 formats: &[wgpu::TextureFormat]| {
            let targets: Vec<Option<wgpu::ColorTargetState>> = formats
                .iter()
                .map(|format| Some((*format).into()))
                .collect();
            create_render_pipeline(
                device,
                &PipelineOptions {
                    module: &create_module(file_names),
                    layout,
                    vertex_entry_point: "vertex_fullscreen",
                    fragment_entry_point,
                    vertex_buffers: &[],
                    cull_mode: None,
                    writes_depth: None,
                    targets: &targets,
                },
            )
        };

        let image_layout = create_layout("input image", &[&layouts.input_image]);
        let ambient_occlusion_layout = create_layout(
            "ambient occlusion",
            &[&layouts.frame, &layouts.ambient_occlusion],
        );
        let temporal_layout = create_layout(
            "temporal anti-aliasing",
            &[&layouts.frame, &layouts.temporal],
        );
        let lighting_layout = create_layout(
            "lighting",
            &[
                &layouts.frame,
                atmosphere.bind_group_layout(),
                shadows.bind_group_layout(),
                &layouts.lighting,
            ],
        );
        // Adds to the image what the lamps or the reflections change.
        let relighting_layout = create_layout(
            "relighting",
            &[
                &layouts.frame,
                atmosphere.bind_group_layout(),
                &layouts.lighting,
            ],
        );
        let create_relighting = |file_names: &[&'static str], fragment_entry_point: &str| {
            let sum = wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            };
            create_render_pipeline(
                device,
                &PipelineOptions {
                    module: &create_module(file_names),
                    layout: &relighting_layout,
                    vertex_entry_point: "vertex_fullscreen",
                    fragment_entry_point,
                    vertex_buffers: &[],
                    cull_mode: None,
                    writes_depth: None,
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: sum,
                            alpha: sum,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                },
            )
        };
        let tone_mapping_files = ["fullscreen.wgsl", "tone_mapping.wgsl"];
        let temporal_files = ["common.wgsl", "fullscreen.wgsl", "temporal.wgsl"];
        let depth_of_field_layout =
            create_layout("depth of field", &[&layouts.frame, &layouts.depth_of_field]);
        let create_depth_of_field = |fragment_entry_point, formats: &[wgpu::TextureFormat]| {
            create_fullscreen(
                &["common.wgsl", "fullscreen.wgsl", "depth_of_field.wgsl"],
                fragment_entry_point,
                &depth_of_field_layout,
                formats,
            )
        };
        let motion_blur_layout =
            create_layout("motion blur", &[&layouts.frame, &layouts.motion_blur]);
        let create_motion_blur = |fragment_entry_point, format| {
            create_fullscreen(
                &["common.wgsl", "fullscreen.wgsl", "motion_blur.wgsl"],
                fragment_entry_point,
                &motion_blur_layout,
                &[format],
            )
        };
        let create_rain_layout = |label, layout| {
            create_layout(
                label,
                &[&layouts.frame, atmosphere.bind_group_layout(), layout],
            )
        };
        let local_exposure_module =
            create_module(&["local_exposure.wgsl", "local_exposure_grid.wgsl"]);
        let texture_file = if layouts.has_texture_array {
            "texture_array.wgsl"
        } else {
            "single_texture.wgsl"
        };

        thread::scope(|scope| {
            let mipmap = compile_apart(scope, device, || {
                create_fullscreen(
                    &["fullscreen.wgsl", "mipmap.wgsl"],
                    "fragment_mipmap",
                    &image_layout,
                    &[TEXTURE_FORMAT],
                )
            });
            let atmosphere_pipelines = compile_apart(scope, device, || {
                atmosphere.create_pipelines(
                    device,
                    &create_module(&[
                        "common.wgsl",
                        "atmosphere_model.wgsl",
                        "atmosphere_tables.wgsl",
                    ]),
                )
            });
            let shadows_pipelines = compile_apart(scope, device, || {
                shadows.create_pipelines(
                    device,
                    &layouts.frame,
                    &create_module(&["shadows_depth.wgsl"]),
                    &create_module(&["common.wgsl", "fullscreen.wgsl", "contact_shadows.wgsl"]),
                )
            });
            let fog_pipelines = compile_apart(scope, device, || {
                fog.create_pipelines(
                    device,
                    [
                        &layouts.frame,
                        atmosphere.bind_group_layout(),
                        shadows.bind_group_layout(),
                    ],
                    [
                        &create_module(&[
                            "common.wgsl",
                            "atmosphere_model.wgsl",
                            "atmosphere.wgsl",
                            "weather_model.wgsl",
                            "fog_grid.wgsl",
                            "weather_light.wgsl",
                            "sky_visibility.wgsl",
                            "cab_space.wgsl",
                            "lamps.wgsl",
                            "shadows.wgsl",
                            "fog_scattering.wgsl",
                        ]),
                        &create_module(&["common.wgsl", "fog_grid.wgsl", "fog_accumulation.wgsl"]),
                    ],
                )
            });
            let clouds = compile_apart(scope, device, || {
                create_cloud_pipeline(
                    device,
                    &create_layout("clouds", &[&layouts.frame, atmosphere.bind_group_layout()]),
                    &create_module(&[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "atmosphere_model.wgsl",
                        "atmosphere.wgsl",
                        "weather_model.wgsl",
                        "fog_grid.wgsl",
                        "weather_light.wgsl",
                        "clouds.wgsl",
                    ]),
                )
            });
            let culling = compile_apart(scope, device, || {
                CullingPipelines::new(device, layouts, &create_module(&["culling.wgsl"]))
            });
            let geometry = compile_apart(scope, device, || {
                create_geometry_pipelines(
                    device,
                    &create_sparse_layout(
                        "geometry",
                        &[Some(&layouts.frame), None, None, Some(&layouts.material)],
                    ),
                    &create_layout("ground", &[&layouts.frame, &layouts.ground]),
                    &create_module(&[
                        texture_file,
                        "common.wgsl",
                        "geometry_buffer.wgsl",
                        "mesh.wgsl",
                        "model_surfaces.wgsl",
                        "mesh_material.wgsl",
                        "geometry.wgsl",
                    ]),
                    &create_module(&["common.wgsl", "geometry_buffer.wgsl", "ground.wgsl"]),
                )
            });
            let horizons = compile_apart(scope, device, || {
                create_fullscreen(
                    &[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "geometry_buffer.wgsl",
                        "ambient_occlusion.wgsl",
                    ],
                    "fragment_horizons",
                    &ambient_occlusion_layout,
                    &[HORIZON_FORMAT],
                )
            });
            let ambient_occlusion_filter = compile_apart(scope, device, || {
                create_fullscreen(
                    &[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "ambient_occlusion_filter.wgsl",
                    ],
                    "fragment_filter",
                    &ambient_occlusion_layout,
                    &[AMBIENT_OCCLUSION_FORMAT],
                )
            });
            let lighting = compile_apart(scope, device, || {
                create_fullscreen(
                    &[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "atmosphere_model.wgsl",
                        "atmosphere.wgsl",
                        "weather_model.wgsl",
                        "fog_grid.wgsl",
                        "weather_light.wgsl",
                        "sky_visibility.wgsl",
                        "shadows.wgsl",
                        "geometry_buffer.wgsl",
                        "surface_lighting.wgsl",
                        "cab_space.wgsl",
                        "cab_light.wgsl",
                        "vegetation_light.wgsl",
                        "lighting.wgsl",
                    ],
                    "fragment_lighting",
                    &lighting_layout,
                    &[COLOR_FORMAT],
                )
            });
            let material_test_lighting = compile_apart(scope, device, || {
                create_fullscreen(
                    &[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "uniform_sky.wgsl",
                        "weather_model.wgsl",
                        "shadows.wgsl",
                        "geometry_buffer.wgsl",
                        "surface_lighting.wgsl",
                        "cab_space.wgsl",
                        "cab_light.wgsl",
                        "vegetation_light.wgsl",
                        "lighting.wgsl",
                    ],
                    "fragment_lighting",
                    &lighting_layout,
                    &[COLOR_FORMAT],
                )
            });
            let lamps = compile_apart(scope, device, || {
                create_relighting(
                    &[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "atmosphere_model.wgsl",
                        "atmosphere.wgsl",
                        "weather_model.wgsl",
                        "fog_grid.wgsl",
                        "weather_light.wgsl",
                        "cab_space.wgsl",
                        "lamps.wgsl",
                        "geometry_buffer.wgsl",
                        "lit_surface.wgsl",
                        "lamp_lighting.wgsl",
                    ],
                    "fragment_lamp_lighting",
                )
            });
            let reflections = compile_apart(scope, device, || ReflectionPipelines {
                trace: create_fullscreen(
                    &[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "geometry_buffer.wgsl",
                        "reflections.wgsl",
                        "reflections_trace.wgsl",
                    ],
                    "fragment_reflection_trace",
                    &create_layout(
                        "reflection rays",
                        &[&layouts.frame, &layouts.reflection_rays],
                    ),
                    &[COLOR_FORMAT],
                ),
                apply: create_relighting(
                    &[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "atmosphere_model.wgsl",
                        "atmosphere.wgsl",
                        "weather_model.wgsl",
                        "fog_grid.wgsl",
                        "weather_light.wgsl",
                        "sky_visibility.wgsl",
                        "geometry_buffer.wgsl",
                        "surface_lighting.wgsl",
                        "cab_space.wgsl",
                        "cab_light.wgsl",
                        "lit_surface.wgsl",
                        "reflections.wgsl",
                        "reflections_apply.wgsl",
                    ],
                    "fragment_reflections",
                ),
            });
            let transparent = compile_apart(scope, device, || {
                create_transparent_pipelines(
                    device,
                    &create_layout(
                        "transparent",
                        &[
                            &layouts.frame,
                            atmosphere.bind_group_layout(),
                            shadows.bind_group_layout(),
                            &layouts.material,
                        ],
                    ),
                    &create_module(&[
                        texture_file,
                        "common.wgsl",
                        "atmosphere_model.wgsl",
                        "atmosphere.wgsl",
                        "weather_model.wgsl",
                        "fog_grid.wgsl",
                        "weather_light.wgsl",
                        "sky_visibility.wgsl",
                        "shadows.wgsl",
                        "geometry_buffer.wgsl",
                        "surface_lighting.wgsl",
                        "cab_space.wgsl",
                        "cab_light.wgsl",
                        "lamps.wgsl",
                        "mesh.wgsl",
                        "model_surfaces.wgsl",
                        "mesh_material.wgsl",
                        "transparent.wgsl",
                    ]),
                )
            });
            let safety_net = compile_apart(scope, device, || {
                create_fullscreen(
                    &["fullscreen.wgsl", "safety_net.wgsl"],
                    "fragment_safety_net",
                    &image_layout,
                    &[COLOR_FORMAT],
                )
            });
            let temporal = compile_apart(scope, device, || {
                create_fullscreen(
                    &temporal_files,
                    "fragment_temporal",
                    &temporal_layout,
                    &[COLOR_FORMAT; 3],
                )
            });
            let accumulation = compile_apart(scope, device, || {
                create_fullscreen(
                    &temporal_files,
                    "fragment_accumulation",
                    &temporal_layout,
                    &[COLOR_FORMAT; 3],
                )
            });
            let exposure_pipelines = compile_apart(scope, device, || {
                exposure.create_pipeline(device, &create_module(&["exposure.wgsl"]))
            });
            let depth_of_field = compile_apart(scope, device, || DepthOfFieldPipelines {
                circles: create_depth_of_field("fragment_circles", &[MOTION_FORMAT]),
                split: create_depth_of_field(
                    "fragment_split",
                    &[COLOR_FORMAT, COLOR_FORMAT, MOTION_FORMAT],
                ),
                tiles: create_depth_of_field("fragment_tiles", &[MOTION_FORMAT]),
                gather: create_depth_of_field("fragment_gather", &[COLOR_FORMAT; 2]),
                fill_gaps: create_depth_of_field("fragment_fill_gaps", &[COLOR_FORMAT; 2]),
                composite: create_depth_of_field("fragment_composite", &[COLOR_FORMAT]),
                distance: create_depth_of_field("fragment_distance", &[DISTANCE_FORMAT]),
            });
            let motion_blur = compile_apart(scope, device, || MotionBlurPipelines {
                velocity: create_motion_blur("fragment_velocity", COLOR_FORMAT),
                row_tiles: create_motion_blur("fragment_row_tiles", MOTION_FORMAT),
                tiles: create_motion_blur("fragment_tiles", MOTION_FORMAT),
                neighbour_tiles: create_motion_blur("fragment_neighbour_tiles", MOTION_FORMAT),
                blur: create_motion_blur("fragment_motion_blur", COLOR_FORMAT),
            });
            let bloom_pipelines = compile_apart(scope, device, || {
                bloom.create_pipelines(device, &create_module(&["bloom.wgsl"]))
            });
            let local_exposure_pipelines =
                compile_apart(scope, device, || LocalExposurePipelines {
                    fill: local_exposure.create_grid_pipeline(
                        device,
                        &local_exposure_module,
                        "fill_grid",
                    ),
                    blur: local_exposure.create_grid_pipeline(
                        device,
                        &local_exposure_module,
                        "blur_grid",
                    ),
                    apply: create_fullscreen(
                        &[
                            "fullscreen.wgsl",
                            "local_exposure.wgsl",
                            "local_exposure_apply.wgsl",
                        ],
                        "fragment_local_exposure",
                        &create_layout("local exposure", &[local_exposure.apply_layout()]),
                        &[COLOR_FORMAT],
                    ),
                });
            let color_grading = compile_apart(scope, device, || {
                create_fullscreen(
                    &["fullscreen.wgsl", "color_grading.wgsl"],
                    "fragment_color_grading",
                    &create_layout("color grading", &[&layouts.color_grading]),
                    &[COLOR_FORMAT],
                )
            });
            let rain = compile_apart(scope, device, || RainPipelines {
                wet_surfaces: create_fullscreen(
                    &[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "geometry_buffer.wgsl",
                        "sky_visibility.wgsl",
                        "rain_common.wgsl",
                        "wet_surfaces.wgsl",
                    ],
                    "fragment_wet_surfaces",
                    &create_rain_layout("wet surfaces", &layouts.rain.wet_surfaces),
                    &[BASE_COLOR_FORMAT, NORMAL_FORMAT, MATERIAL_FORMAT],
                ),
                falling: create_render_pipeline(
                    device,
                    &PipelineOptions {
                        module: &create_module(&[
                            "common.wgsl",
                            "atmosphere_model.wgsl",
                            "atmosphere.wgsl",
                            "weather_model.wgsl",
                            "fog_grid.wgsl",
                            "weather_light.wgsl",
                            "sky_visibility.wgsl",
                            "rain_common.wgsl",
                            "falling_rain.wgsl",
                        ]),
                        layout: &create_rain_layout("rain", &layouts.rain.falling),
                        vertex_entry_point: "vertex_streak",
                        fragment_entry_point: "fragment_streak",
                        vertex_buffers: &[],
                        cull_mode: None,
                        writes_depth: None,
                        targets: &[Some(wgpu::ColorTargetState {
                            format: COLOR_FORMAT,
                            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    },
                ),
                windscreen: create_fullscreen(
                    &[
                        "common.wgsl",
                        "fullscreen.wgsl",
                        "rain_common.wgsl",
                        "windscreen.wgsl",
                    ],
                    "fragment_windscreen",
                    &create_rain_layout("windscreen", &layouts.rain.windscreen),
                    &[COLOR_FORMAT],
                ),
            });
            let signal_lights = compile_apart(scope, device, || {
                create_render_pipeline(
                    device,
                    &PipelineOptions {
                        module: &create_module(&[
                            "common.wgsl",
                            "atmosphere_model.wgsl",
                            "atmosphere.wgsl",
                            "weather_model.wgsl",
                            "fog_grid.wgsl",
                            "weather_light.wgsl",
                            "signal_lights.wgsl",
                        ]),
                        layout: &create_layout(
                            "signal lights",
                            &[
                                &layouts.frame,
                                atmosphere.bind_group_layout(),
                                &layouts.signal_lights,
                            ],
                        ),
                        vertex_entry_point: "vertex_signal_light",
                        fragment_entry_point: "fragment_signal_light",
                        vertex_buffers: &[],
                        cull_mode: None,
                        writes_depth: None,
                        targets: &[Some(wgpu::ColorTargetState {
                            format: COLOR_FORMAT,
                            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    },
                )
            });
            let agx_tone_mapping = compile_apart(scope, device, || {
                create_fullscreen(
                    &tone_mapping_files,
                    "fragment_agx",
                    &image_layout,
                    &[display_format],
                )
            });
            let terrain_pipelines = compile_apart(scope, device, || {
                terrain.create_pipelines(
                    device,
                    &layouts.frame,
                    shadows.projection_layout(),
                    &create_module(&[
                        "common.wgsl",
                        "geometry_buffer.wgsl",
                        "ground.wgsl",
                        "ground_materials.wgsl",
                        "terrain.wgsl",
                    ]),
                    &create_module(&[
                        "common.wgsl",
                        "geometry_buffer.wgsl",
                        "ground_materials.wgsl",
                        "ballast.wgsl",
                    ]),
                )
            });
            let vegetation_pipelines = compile_apart(scope, device, || {
                vegetation.create_pipelines(
                    device,
                    &layouts.frame,
                    shadows.projection_layout(),
                    &create_module(&[
                        "common.wgsl",
                        "geometry_buffer.wgsl",
                        "detail_focus.wgsl",
                        "vegetation_air.wgsl",
                        "vegetation.wgsl",
                    ]),
                    &create_module(&[
                        "common.wgsl",
                        "geometry_buffer.wgsl",
                        "detail_focus.wgsl",
                        "vegetation_air.wgsl",
                        "grass.wgsl",
                    ]),
                )
            });
            let people_pipelines = compile_apart(scope, device, || {
                create_people_pipelines(
                    device,
                    &create_sparse_layout(
                        "people",
                        &[
                            Some(&layouts.frame),
                            Some(people.layout()),
                            None,
                            Some(&layouts.material),
                        ],
                    ),
                    &create_layout(
                        "shadows of the people",
                        &[shadows.projection_layout(), people.layout()],
                    ),
                    &create_module(&[
                        texture_file,
                        "common.wgsl",
                        "geometry_buffer.wgsl",
                        "mesh.wgsl",
                        "model_surfaces.wgsl",
                        "mesh_material.wgsl",
                        "geometry.wgsl",
                        "people.wgsl",
                    ]),
                    &create_module(&["shadows_depth.wgsl", "people_shadows.wgsl"]),
                )
            });
            let clamp_tone_mapping = compile_apart(scope, device, || {
                create_fullscreen(
                    &tone_mapping_files,
                    "fragment_clamp",
                    &image_layout,
                    &[display_format],
                )
            });
            Ok(Self {
                mipmap: finish(mipmap)?,
                atmosphere: finish(atmosphere_pipelines)?,
                shadows: finish(shadows_pipelines)?,
                fog: finish(fog_pipelines)?,
                clouds: finish(clouds)?,
                culling: finish(culling)?,
                geometry: finish(geometry)?,
                horizons: finish(horizons)?,
                ambient_occlusion_filter: finish(ambient_occlusion_filter)?,
                lighting: finish(lighting)?,
                material_test_lighting: finish(material_test_lighting)?,
                lamps: finish(lamps)?,
                reflections: finish(reflections)?,
                transparent: finish(transparent)?,
                safety_net: finish(safety_net)?,
                temporal: finish(temporal)?,
                accumulation: finish(accumulation)?,
                exposure: finish(exposure_pipelines)?,
                depth_of_field: finish(depth_of_field)?,
                motion_blur: finish(motion_blur)?,
                bloom: finish(bloom_pipelines)?,
                local_exposure: finish(local_exposure_pipelines)?,
                color_grading: finish(color_grading)?,
                rain: finish(rain)?,
                signal_lights: finish(signal_lights)?,
                agx_tone_mapping: finish(agx_tone_mapping)?,
                terrain: finish(terrain_pipelines)?,
                vegetation: finish(vegetation_pipelines)?,
                people: finish(people_pipelines)?,
                clamp_tone_mapping: finish(clamp_tone_mapping)?,
            })
        })
    }
}

/// On its own thread: all of them on one take more than a second. An error scope only sees its thread.
fn compile_apart<'scope, T: Send + 'scope>(
    scope: &'scope Scope<'scope, '_>,
    device: &'scope wgpu::Device,
    compile: impl FnOnce() -> T + Send + 'scope,
) -> ScopedJoinHandle<'scope, anyhow::Result<T>> {
    scope.spawn(move || {
        give_way();
        let validation_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let internal_scope = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let pipelines = compile();
        let internal_error = pollster::block_on(internal_scope.pop());
        let validation_error = pollster::block_on(validation_scope.pop());
        match validation_error.or(internal_error) {
            Some(error) => Err(anyhow!("{error}")),
            None => Ok(pipelines),
        }
    })
}

fn finish<T>(pipelines: ScopedJoinHandle<'_, anyhow::Result<T>>) -> anyhow::Result<T> {
    pipelines
        .join()
        .unwrap_or_else(|panic| panic::resume_unwind(panic))
}

fn create_geometry_pipelines(
    device: &wgpu::Device,
    mesh_layout: &wgpu::PipelineLayout,
    ground_layout: &wgpu::PipelineLayout,
    mesh_module: &wgpu::ShaderModule,
    ground_module: &wgpu::ShaderModule,
) -> GeometryPipelines {
    let targets = GEOMETRY_FORMATS.map(|format| Some(wgpu::ColorTargetState::from(format)));
    let create_mesh = |fragment_entry_point, cull_mode| {
        create_render_pipeline(
            device,
            &PipelineOptions {
                module: mesh_module,
                layout: mesh_layout,
                vertex_entry_point: "vertex_mesh",
                fragment_entry_point,
                vertex_buffers: &MESH_VERTEX_BUFFERS,
                cull_mode,
                writes_depth: Some(true),
                targets: &targets,
            },
        )
    };
    GeometryPipelines {
        single_sided_mesh: create_mesh("fragment_mesh", Some(wgpu::Face::Back)),
        double_sided_mesh: create_mesh("fragment_mesh", None),
        thin_mesh: create_mesh("fragment_thin_mesh", Some(wgpu::Face::Back)),
        ground: create_render_pipeline(
            device,
            &PipelineOptions {
                module: ground_module,
                layout: ground_layout,
                vertex_entry_point: "vertex_ground",
                fragment_entry_point: "fragment_ground",
                vertex_buffers: &[],
                cull_mode: None,
                writes_depth: Some(true),
                targets: &targets,
            },
        ),
    }
}

fn create_people_pipelines(
    device: &wgpu::Device,
    geometry_layout: &wgpu::PipelineLayout,
    shadow_layout: &wgpu::PipelineLayout,
    geometry_module: &wgpu::ShaderModule,
    shadow_module: &wgpu::ShaderModule,
) -> PeoplePipelines {
    PeoplePipelines {
        geometry: create_render_pipeline(
            device,
            &PipelineOptions {
                module: geometry_module,
                layout: geometry_layout,
                vertex_entry_point: "vertex_person",
                fragment_entry_point: "fragment_person",
                vertex_buffers: &PERSON_VERTEX_BUFFERS,
                // Hair and skirts are open surfaces.
                cull_mode: None,
                writes_depth: Some(true),
                targets: &GEOMETRY_FORMATS.map(|format| Some(format.into())),
            },
        ),
        shadow: create_depth_pipeline(
            device,
            "shadows of the people",
            shadow_layout,
            shadow_module,
            "vertex_person_shadow",
            &PERSON_VERTEX_BUFFERS,
        ),
    }
}

fn create_transparent_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
) -> TransparentPipelines {
    // Glass keeps the depth and the motion of what is seen through it.
    let create_pipeline = |fragment_entry_point, cull_mode, is_glass: bool| {
        create_render_pipeline(
            device,
            &PipelineOptions {
                module,
                layout,
                vertex_entry_point: "vertex_mesh",
                fragment_entry_point,
                vertex_buffers: &MESH_VERTEX_BUFFERS,
                cull_mode,
                writes_depth: Some(!is_glass),
                targets: &[
                    Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    Some(wgpu::ColorTargetState {
                        format: MOTION_FORMAT,
                        blend: None,
                        write_mask: if is_glass {
                            wgpu::ColorWrites::empty()
                        } else {
                            wgpu::ColorWrites::ALL
                        },
                    }),
                ],
            },
        )
    };
    TransparentPipelines {
        thin_mesh: create_pipeline("fragment_thin_mesh", Some(wgpu::Face::Back), false),
        single_sided_glass: create_pipeline("fragment_glass", Some(wgpu::Face::Back), true),
        double_sided_glass: create_pipeline("fragment_glass", None, true),
    }
}

struct PipelineOptions<'a> {
    module: &'a wgpu::ShaderModule,
    layout: &'a wgpu::PipelineLayout,
    vertex_entry_point: &'a str,
    fragment_entry_point: &'a str,
    vertex_buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    cull_mode: Option<wgpu::Face>,
    /// Nothing for a pipeline without a depth test.
    writes_depth: Option<bool>,
    targets: &'a [Option<wgpu::ColorTargetState>],
}

fn create_render_pipeline(
    device: &wgpu::Device,
    options: &PipelineOptions<'_>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(options.fragment_entry_point),
        layout: Some(options.layout),
        vertex: wgpu::VertexState {
            module: options.module,
            entry_point: Some(options.vertex_entry_point),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: options.vertex_buffers,
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: options.cull_mode,
            ..Default::default()
        },
        depth_stencil: options
            .writes_depth
            .map(|writes_depth| wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(writes_depth),
                // Reversed depth: 1 at the near plane, 0 at infinity.
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: options.module,
            entry_point: Some(options.fragment_entry_point),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: options.targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}
