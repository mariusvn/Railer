//! The sky, its light and the haze, computed from the composition of the air.
//!
//! Tables are computed on the GPU only when the sun, the air or the camera height change. The other
//! shaders read them through the functions of shaders/atmosphere.wgsl. When off, the same functions
//! give the simple sky of the rendering profile.
//!
//! Shader modules: common.wgsl + atmosphere_model.wgsl + atmosphere_tables.wgsl for the tables, and
//! common.wgsl + atmosphere_model.wgsl + atmosphere.wgsl + ... for the shaders that read them.

use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};

use super::cab_light::CabLight;
use super::lamps::Lamps;
use super::sky_visibility::SkyVisibility;
use super::timings::PassTimer;

// These must match shaders/atmosphere_model.wgsl.
const PLANET_RADIUS_KILOMETRES: f32 = 6360.0;
const AEROSOL_SCALE_HEIGHT_KILOMETRES: f32 = 1.2;
const TRANSMITTANCE_TABLE_SIZE: [u32; 3] = [256, 64, 1];
const MULTIPLE_SCATTERING_TABLE_SIZE: [u32; 3] = [32, 32, 1];
const SKY_VIEW_TABLE_SIZE: [u32; 3] = [256, 192, 1];
const REFLECTION_TABLE_SIZE: [u32; 3] = [64, 64, 8];

const TABLE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const TABLE_COUNT: usize = 5;
/// The first tables only depend on the air.
const FIRST_TABLE_WITH_SUN: usize = 2;

// Red, green and blue light, per kilometre at sea level. Air and ozone: Hillaire, 2020.
const AIR_SCATTERING: Vec3 = Vec3::new(0.005802, 0.013558, 0.0331);
const OZONE_ABSORPTION: Vec3 = Vec3::new(0.00065, 0.001881, 0.000085);
/// Aerosols dim blue more than red.
const AEROSOL_TINT: Vec3 = Vec3::new(0.81, 1.0, 1.25);
/// Share of the light met by aerosols that is scattered. The rest is absorbed.
const AEROSOL_SCATTERING_SHARE: f32 = 0.93;

/// Radians, about a hundredth of a degree. At its real speed, the sun moves that much in 3 seconds.
const SUN_MOVEMENT_BEFORE_UPDATE: f32 = 0.0002;
const LOWEST_CAMERA_HEIGHT_METRES: f32 = 2.0;
const HIGHEST_CAMERA_HEIGHT_METRES: f32 = 90_000.0;

#[derive(Clone, Copy)]
pub struct AtmosphereParameters {
    /// Unit vector. The sun can be below the horizon.
    pub direction_to_sun: Vec3,
    /// Above the sea.
    pub camera_height_metres: f32,
    /// How much dust and droplets dim a vertical ray of green light: 0.05 is very clear, 0.12 a fine
    /// Mediterranean day that lets see 35 km away, 0.4 hazy.
    pub aerosol_optical_depth: f32,
    /// Linear colour of the distant ground.
    pub ground_albedo: Vec3,
    pub is_enabled: bool,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct Air {
    air_scattering: Vec4,
    aerosol_scattering: Vec4,
    aerosol_extinction: Vec4,
    ozone_absorption: Vec4,
    ground_albedo: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct AtmosphereUniforms {
    air: Air,
    direction_to_sun: Vec4,
    sun_azimuth: Vec2,
    camera_height_kilometres: f32,
    horizon_dip: f32,
    is_enabled: u32,
    padding: [u32; 3],
}

const UNIFORMS_SIZE: u64 = size_of::<AtmosphereUniforms>() as u64;
/// Two colours and nine harmonics.
const LIGHT_SIZE: u64 = 11 * size_of::<Vec4>() as u64;

struct Table {
    pipeline: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    workgroup_counts: [u32; 3],
}

/// To be created again when the shader changes.
pub struct AtmospherePipelines {
    tables: [Table; TABLE_COUNT],
}

pub struct Atmosphere {
    uniform_buffer: wgpu::Buffer,
    /// Written by the GPU.
    light_buffer: wgpu::Buffer,
    transmittance: wgpu::TextureView,
    multiple_scattering: wgpu::TextureView,
    sky_view: wgpu::TextureView,
    reflection: wgpu::TextureView,
    /// Written by `VolumetricFog`. Here because it is read with the haze.
    pub fog_volume: wgpu::TextureView,
    sampler: wgpu::Sampler,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    uploaded_uniforms: Option<AtmosphereUniforms>,
    /// What the tables were last computed for.
    table_uniforms: Option<AtmosphereUniforms>,
}

impl Atmosphere {
    /// The sky visibility, the light of the cab and the lamps are given to the same shaders.
    pub fn new(
        device: &wgpu::Device,
        sky_visibility: &SkyVisibility,
        cab_light: &CabLight,
        lamps: &Lamps,
        fog_grid_size: [u32; 3],
    ) -> Self {
        let create_buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let uniform_buffer = create_buffer(
            "atmosphere",
            UNIFORMS_SIZE,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let light_buffer = create_buffer(
            "atmosphere light",
            LIGHT_SIZE,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE,
        );
        let transmittance = create_table_view(device, "transmittance", TRANSMITTANCE_TABLE_SIZE);
        let multiple_scattering = create_table_view(
            device,
            "multiple scattering",
            MULTIPLE_SCATTERING_TABLE_SIZE,
        );
        let sky_view = create_table_view(device, "sky view", SKY_VIEW_TABLE_SIZE);
        let reflection = create_table_view(device, "sky reflection", REFLECTION_TABLE_SIZE);
        let fog_volume = create_table_view(device, "fog", fog_grid_size);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atmosphere tables"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let uniform_type = |size| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(size),
        };
        let table_type = |view_dimension| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension,
            multisampled: false,
        };
        let cells_type = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Uint,
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let layout_entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atmosphere"),
            entries: &[
                layout_entry(0, uniform_type(UNIFORMS_SIZE)),
                layout_entry(1, uniform_type(LIGHT_SIZE)),
                layout_entry(2, table_type(wgpu::TextureViewDimension::D2)),
                layout_entry(3, table_type(wgpu::TextureViewDimension::D2)),
                layout_entry(4, table_type(wgpu::TextureViewDimension::D3)),
                layout_entry(
                    5,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                layout_entry(6, uniform_type(sky_visibility.uniform_buffer.size())),
                layout_entry(7, cells_type),
                layout_entry(8, table_type(wgpu::TextureViewDimension::D3)),
                layout_entry(9, uniform_type(lamps.uniform_buffer.size())),
                layout_entry(10, cells_type),
                layout_entry(11, uniform_type(cab_light.uniform_buffer.size())),
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atmosphere"),
            layout: &bind_group_layout,
            entries: &[
                bind(0, uniform_buffer.as_entire_binding()),
                bind(1, light_buffer.as_entire_binding()),
                bind(2, wgpu::BindingResource::TextureView(&transmittance)),
                bind(3, wgpu::BindingResource::TextureView(&sky_view)),
                bind(4, wgpu::BindingResource::TextureView(&reflection)),
                bind(5, wgpu::BindingResource::Sampler(&sampler)),
                bind(6, sky_visibility.uniform_buffer.as_entire_binding()),
                bind(7, wgpu::BindingResource::TextureView(&sky_visibility.cells)),
                bind(8, wgpu::BindingResource::TextureView(&fog_volume)),
                bind(9, lamps.uniform_buffer.as_entire_binding()),
                bind(
                    10,
                    wgpu::BindingResource::TextureView(&sky_visibility.canopies),
                ),
                bind(11, cab_light.uniform_buffer.as_entire_binding()),
            ],
        });
        Self {
            uniform_buffer,
            light_buffer,
            transmittance,
            multiple_scattering,
            sky_view,
            reflection,
            fog_volume,
            sampler,
            bind_group_layout,
            bind_group,
            uploaded_uniforms: None,
            table_uniforms: None,
        }
    }

    /// For the shaders that include atmosphere.wgsl, in group 1.
    pub fn bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bind_group_layout
    }

    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    /// `module` holds atmosphere_tables.wgsl.
    pub fn create_pipelines(
        &self,
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
    ) -> AtmospherePipelines {
        let uniforms = || bind(0, self.uniform_buffer.as_entire_binding());
        let sampler = || bind(1, wgpu::BindingResource::Sampler(&self.sampler));
        let table = |binding, view| bind(binding, wgpu::BindingResource::TextureView(view));
        let create_table = |entry_point, entries: &[wgpu::BindGroupEntry<'_>], workgroup_counts| {
            let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: None,
                module,
                entry_point: Some(entry_point),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(entry_point),
                layout: &pipeline.get_bind_group_layout(0),
                entries,
            });
            Table {
                pipeline,
                bind_group,
                workgroup_counts,
            }
        };
        AtmospherePipelines {
            tables: [
                create_table(
                    "compute_transmittance",
                    &[uniforms(), table(5, &self.transmittance)],
                    [32, 8, 1],
                ),
                create_table(
                    "compute_multiple_scattering",
                    &[
                        uniforms(),
                        sampler(),
                        table(2, &self.transmittance),
                        table(6, &self.multiple_scattering),
                    ],
                    [4, 4, 1],
                ),
                create_table(
                    "compute_sky_view",
                    &[
                        uniforms(),
                        sampler(),
                        table(2, &self.transmittance),
                        table(3, &self.multiple_scattering),
                        table(7, &self.sky_view),
                    ],
                    [32, 24, 1],
                ),
                create_table(
                    "compute_reflection",
                    &[
                        uniforms(),
                        sampler(),
                        table(4, &self.sky_view),
                        table(8, &self.reflection),
                    ],
                    [8, 8, 2],
                ),
                create_table(
                    "compute_light",
                    &[
                        uniforms(),
                        sampler(),
                        table(2, &self.transmittance),
                        table(3, &self.multiple_scattering),
                        table(4, &self.sky_view),
                        bind(9, self.light_buffer.as_entire_binding()),
                    ],
                    [1, 1, 1],
                ),
            ],
        }
    }

    /// Computes the tables again at the next frame, after a change of their shader.
    pub fn invalidate(&mut self) {
        self.table_uniforms = None;
    }

    /// Runs even when the atmosphere is off, to tell the shaders.
    pub fn encode(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &AtmospherePipelines,
        parameters: &AtmosphereParameters,
        timer: Option<PassTimer<'_>>,
    ) {
        let mut uniforms = AtmosphereUniforms::new(parameters);
        if let Some(previous) = &self.table_uniforms
            && previous
                .direction_to_sun
                .distance(uniforms.direction_to_sun)
                < SUN_MOVEMENT_BEFORE_UPDATE
        {
            uniforms.direction_to_sun = previous.direction_to_sun;
            uniforms.sun_azimuth = previous.sun_azimuth;
        }
        if self.uploaded_uniforms != Some(uniforms) {
            queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));
            self.uploaded_uniforms = Some(uniforms);
        }

        let first_table = match &self.table_uniforms {
            _ if !parameters.is_enabled => TABLE_COUNT,
            Some(previous) if *previous == uniforms => TABLE_COUNT,
            Some(previous) if previous.air == uniforms.air => FIRST_TABLE_WITH_SUN,
            _ => 0,
        };
        if parameters.is_enabled {
            self.table_uniforms = Some(uniforms);
        }
        // An empty pass still writes the timestamps, which are always read back.
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("atmosphere"),
            timestamp_writes: timer.and_then(|timer| timer.compute(true, true)),
        });
        for table in &pipelines.tables[first_table..] {
            let [x, y, z] = table.workgroup_counts;
            compute_pass.set_pipeline(&table.pipeline);
            compute_pass.set_bind_group(0, &table.bind_group, &[]);
            compute_pass.dispatch_workgroups(x, y, z);
        }
    }
}

impl AtmosphereUniforms {
    fn new(parameters: &AtmosphereParameters) -> Self {
        let aerosol_extinction =
            AEROSOL_TINT * parameters.aerosol_optical_depth / AEROSOL_SCALE_HEIGHT_KILOMETRES;
        let direction_to_sun = parameters.direction_to_sun;
        let camera_height = camera_height_bucket(parameters.camera_height_metres) * 0.001;
        let horizon_distance =
            (camera_height * (2.0 * PLANET_RADIUS_KILOMETRES + camera_height)).sqrt();
        Self {
            air: Air {
                air_scattering: AIR_SCATTERING.extend(0.0),
                aerosol_scattering: (aerosol_extinction * AEROSOL_SCATTERING_SHARE).extend(0.0),
                aerosol_extinction: aerosol_extinction.extend(0.0),
                ozone_absorption: OZONE_ABSORPTION.extend(0.0),
                ground_albedo: parameters.ground_albedo.extend(0.0),
            },
            direction_to_sun: direction_to_sun.extend(0.0),
            // Any direction will do when the sun is at the zenith.
            sun_azimuth: Vec2::new(direction_to_sun.x, direction_to_sun.z)
                .try_normalize()
                .unwrap_or(Vec2::X),
            camera_height_kilometres: camera_height,
            horizon_dip: horizon_distance.atan2(PLANET_RADIUS_KILOMETRES),
            is_enabled: u32::from(parameters.is_enabled),
            padding: [0; 3],
        }
    }
}

/// Metres. Rounded to half powers of two, so that the tables are not computed again at each slope.
fn camera_height_bucket(height: f32) -> f32 {
    let height = height.clamp(LOWEST_CAMERA_HEIGHT_METRES, HIGHEST_CAMERA_HEIGHT_METRES);
    ((height.log2() * 2.0).round() * 0.5).exp2()
}

fn bind(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn create_table_view(device: &wgpu::Device, label: &str, size: [u32; 3]) -> wgpu::TextureView {
    let [width, height, depth_or_array_layers] = size;
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: if depth_or_array_layers > 1 {
                wgpu::TextureDimension::D3
            } else {
                wgpu::TextureDimension::D2
            },
            format: TABLE_FORMAT,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

/// A moment in universal time.
#[derive(Clone, Copy, Debug)]
pub struct UniversalTime {
    pub year: i32,
    /// From 1 to 12.
    pub month: u32,
    /// From 1.
    pub day: u32,
    /// Can go below 0 or beyond 24, to the day before or after.
    pub hours: f64,
}

impl UniversalTime {
    /// Days since 1 January 2000 at noon, in the Gregorian calendar.
    fn days_since_2000(&self) -> f64 {
        // Years start in March, so that the leap day comes last.
        let months_since_march = (i64::from(self.month) + 9) % 12;
        let year = i64::from(self.year) - i64::from(self.month <= 2);
        let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
        let day_of_year = (153 * months_since_march + 2) / 5 + i64::from(self.day) - 1;
        // 730,425 days go from 1 March of year 0 to 1 January 2000.
        let whole_days = 365 * year + leap_days + day_of_year - 730_425;
        whole_days as f64 + (self.hours - 12.0) / 24.0
    }
}

/// Unit vector in world axes: X east, Y up, Z south. Low-precision formulas of the Astronomical
/// Almanac, valid from 1950 to 2050, raised by the refraction of the air near the horizon.
/// "North" is the true north: a map projection turns it slightly.
pub fn direction_to_sun(
    latitude_degrees: f64,
    longitude_degrees: f64,
    time: &UniversalTime,
) -> Vec3 {
    let days = time.days_since_2000();
    let mean_longitude = 280.460 + 0.985_647_4 * days;
    let mean_anomaly = (357.528 + 0.985_600_3 * days).to_radians();
    let ecliptic_longitude =
        (mean_longitude + 1.915 * mean_anomaly.sin() + 0.020 * (2.0 * mean_anomaly).sin())
            .to_radians();
    let obliquity = (23.439 - 0.000_000_4 * days).to_radians();
    let right_ascension =
        (obliquity.cos() * ecliptic_longitude.sin()).atan2(ecliptic_longitude.cos());
    let declination = (obliquity.sin() * ecliptic_longitude.sin()).asin();

    let sidereal_degrees = 280.460_618_37 + 360.985_647_366_29 * days + longitude_degrees;
    let hour_angle = sidereal_degrees.rem_euclid(360.0).to_radians() - right_ascension;
    let (latitude_sine, latitude_cosine) = latitude_degrees.to_radians().sin_cos();
    let east = -declination.cos() * hour_angle.sin();
    let north =
        latitude_cosine * declination.sin() - latitude_sine * declination.cos() * hour_angle.cos();
    let up =
        latitude_sine * declination.sin() + latitude_cosine * declination.cos() * hour_angle.cos();

    let elevation = up.clamp(-1.0, 1.0).asin().to_degrees();
    let apparent_elevation = (elevation + refraction_degrees(elevation)).to_radians();
    let azimuth = east.atan2(north);
    let horizontal = apparent_elevation.cos();
    Vec3::new(
        (horizontal * azimuth.sin()) as f32,
        apparent_elevation.sin() as f32,
        (-horizontal * azimuth.cos()) as f32,
    )
}

/// Saemundsson, 1986. Fades out below the horizon, where the formula has no meaning.
fn refraction_degrees(elevation_degrees: f64) -> f64 {
    let elevation = elevation_degrees.max(-1.0);
    let arc_minutes = 1.02 / (elevation + 10.3 / (elevation + 5.11)).to_radians().tan();
    arc_minutes.max(0.0) / 60.0 * ((elevation_degrees + 5.0) / 4.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Azimuths clockwise from the north, and elevations with refraction, in degrees. The first is
    /// the example of the NREL Solar Position Algorithm, the others come from Astropy 6.1.
    #[test]
    fn the_sun_is_where_astronomers_see_it() {
        let time = |year, month, day, hours| UniversalTime {
            year,
            month,
            day,
            hours,
        };
        let golden = (39.742476, -105.1786);
        let sete = (43.4128, 3.6969);
        let sydney = (-33.87, 151.21);
        for ((latitude, longitude), time, azimuth, elevation) in [
            (golden, time(2003, 10, 17, 19.508333), 194.340, 39.888),
            (sete, time(2026, 6, 21, 11.75), 178.639, 70.026),
            (sete, time(2026, 12, 21, 15.5), 230.341, 5.475),
            (sete, time(2028, 2, 29, 8.0), 117.504, 15.954),
            (sete, time(2026, 3, 1, 20.0), 286.605, -27.073),
            (sydney, time(2030, 1, 15, 2.0), 4.680, 77.231),
        ] {
            let azimuth = f32::to_radians(azimuth);
            let elevation = f32::to_radians(elevation);
            let expected = Vec3::new(
                elevation.cos() * azimuth.sin(),
                elevation.sin(),
                -elevation.cos() * azimuth.cos(),
            );
            let error = direction_to_sun(latitude, longitude, &time).distance(expected);
            assert!(error.to_degrees() < 0.1, "{time:?}: {}", error.to_degrees());
        }
    }
}
