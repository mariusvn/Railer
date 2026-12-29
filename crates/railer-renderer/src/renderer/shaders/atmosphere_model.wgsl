// Physical atmosphere, after Hillaire, "A Scalable and Production Ready Sky and Atmosphere Rendering
// Technique", 2020. Shared by the shaders that compute the tables and by those that read them: each
// declares `atmosphere`, `transmittance_table` and `table_sampler` in its own bind group.
// Lengths are in kilometres here. Must match atmosphere.rs.

const PLANET_RADIUS: f32 = 6360.0;
const ATMOSPHERE_HEIGHT: f32 = 100.0;
const AIR_SCALE_HEIGHT: f32 = 8.0;
const AEROSOL_SCALE_HEIGHT: f32 = 1.2;
// How much aerosols, such as dust and droplets, scatter light forwards.
const AEROSOL_ASYMMETRY: f32 = 0.76;

const SUN_ILLUMINANCE_ABOVE_ATMOSPHERE: f32 = 128000.0;
// The image tables are computed for a sun of this many lux, so that dusk fits in 16-bit floats.
const TABLE_SUN_ILLUMINANCE: f32 = 1000.0;
const SUN_ANGULAR_RADIUS: f32 = 0.004653;

const TRANSMITTANCE_TABLE_SIZE = vec2<f32>(256.0, 64.0);
const SKY_VIEW_TABLE_SIZE = vec2<f32>(256.0, 192.0);
const REFLECTION_TABLE_SIZE = vec3<f32>(64.0, 64.0, 8.0);

struct AtmosphereUniforms {
    // At sea level, per kilometre.
    air_scattering: vec4<f32>,
    aerosol_scattering: vec4<f32>,
    aerosol_extinction: vec4<f32>,
    ozone_absorption: vec4<f32>,
    ground_albedo: vec4<f32>,
    // The one the tables were computed for: the current one can be up to a hundredth of a degree away.
    direction_to_sun: vec4<f32>,
    // Horizontal, unit length, X and Z axes.
    sun_azimuth: vec2<f32>,
    camera_height: f32,
    // Angle between the horizontal and the horizon, which is lower.
    horizon_dip: f32,
    is_enabled: u32,
    padding_0: u32,
    padding_1: u32,
    padding_2: u32,
}

struct AtmosphereLight {
    // Lux on a surface facing the sun.
    sun_illuminance: vec4<f32>,
    // Light scattered several times, received at the camera from any direction, in cd/m2.
    scattered_luminance: vec4<f32>,
    // Spherical harmonics, in lux.
    sky_irradiance: array<vec4<f32>, 9>,
}

struct Medium {
    air_scattering: vec3<f32>,
    aerosol_scattering: vec3<f32>,
    extinction: vec3<f32>,
}

fn medium_at(height: f32) -> Medium {
    let air_density = exp(-max(height, 0.0) / AIR_SCALE_HEIGHT);
    let aerosol_density = exp(-max(height, 0.0) / AEROSOL_SCALE_HEIGHT);
    let ozone_density = max(1.0 - abs(height - 25.0) / 15.0, 0.0);
    var medium: Medium;
    medium.air_scattering = atmosphere.air_scattering.rgb * air_density;
    medium.aerosol_scattering = atmosphere.aerosol_scattering.rgb * aerosol_density;
    medium.extinction = medium.air_scattering
        + atmosphere.aerosol_extinction.rgb * aerosol_density
        + atmosphere.ozone_absorption.rgb * ozone_density;
    return medium;
}

// Share of the light scattered in a direction, per steradian: air in x, aerosols in y.
fn phase_functions(cosine: f32) -> vec2<f32> {
    let air = 3.0 / (16.0 * PI) * (1.0 + cosine * cosine);
    let g = AEROSOL_ASYMMETRY;
    let aerosol_base = 1.0 + g * g - 2.0 * g * cosine;
    let aerosol = (1.0 - g * g) / (4.0 * PI * aerosol_base * sqrt(aerosol_base));
    return vec2<f32>(air, aerosol);
}

// The planet is so much larger than the heights that they are never computed as a difference of
// radii: 32-bit floats would round them.

// Squared distance from a point to its horizon.
fn squared_horizon_distance(height: f32) -> f32 {
    return height * (2.0 * PLANET_RADIUS + height);
}

fn height_along_ray(start_height: f32, zenith_cosine: f32, distance: f32) -> f32 {
    let start_radius = PLANET_RADIUS + start_height;
    let radius_squared_excess = squared_horizon_distance(start_height)
        + distance * (distance + 2.0 * start_radius * zenith_cosine);
    return radius_squared_excess
        / (sqrt(PLANET_RADIUS * PLANET_RADIUS + radius_squared_excess) + PLANET_RADIUS);
}

fn distance_to_space(height: f32, zenith_cosine: f32) -> f32 {
    let along = (PLANET_RADIUS + height) * zenith_cosine;
    let squared_reach = (ATMOSPHERE_HEIGHT - height)
        * (2.0 * PLANET_RADIUS + ATMOSPHERE_HEIGHT + height);
    return max(sqrt(along * along + max(squared_reach, 0.0)) - along, 0.0);
}

// Only for rays that go below the horizon.
fn distance_to_ground(height: f32, zenith_cosine: f32) -> f32 {
    let along = (PLANET_RADIUS + height) * zenith_cosine;
    return max(-along - sqrt(max(along * along - squared_horizon_distance(height), 0.0)), 0.0);
}

// Table coordinates go through the texel centres, so that the first and last texels hold the ends.
fn to_texel_centers(position: vec2<f32>, table_size: vec2<f32>) -> vec2<f32> {
    return (position * (table_size - 1.0) + 0.5) / table_size;
}

// Mapping of Bruneton and Neyret, 2008: precise near the horizon.
fn transmittance_coordinates(height: f32, zenith_cosine: f32) -> vec2<f32> {
    let longest_horizon = sqrt(squared_horizon_distance(ATMOSPHERE_HEIGHT));
    let horizon = sqrt(squared_horizon_distance(max(height, 0.0)));
    let shortest = ATMOSPHERE_HEIGHT - height;
    let longest = horizon + longest_horizon;
    let distance = distance_to_space(height, zenith_cosine);
    let position = vec2<f32>(
        (distance - shortest) / max(longest - shortest, 0.001),
        horizon / longest_horizon,
    );
    return to_texel_centers(saturate(position), TRANSMITTANCE_TABLE_SIZE);
}

fn transmittance_to_space(height: f32, zenith_cosine: f32) -> vec3<f32> {
    let coordinates = transmittance_coordinates(height, zenith_cosine);
    return textureSampleLevel(transmittance_table, table_sampler, coordinates, 0.0).rgb;
}

// Share of the sunlight that arrives, with the part of the disc above the horizon.
fn transmittance_to_sun(height: f32, sun_zenith_cosine: f32) -> vec3<f32> {
    let horizon_sine = PLANET_RADIUS / (PLANET_RADIUS + max(height, 0.0));
    let horizon_cosine = -sqrt(max(1.0 - horizon_sine * horizon_sine, 0.0));
    let half_disc = horizon_sine * SUN_ANGULAR_RADIUS;
    let visible_share = smoothstep(-half_disc, half_disc, sun_zenith_cosine - horizon_cosine);
    return transmittance_to_space(height, sun_zenith_cosine) * visible_share;
}

// Position in a table of the sky: x from the azimuth of the sun to the opposite one, y from the zenith
// to the horizon in the first half and from the horizon to the ground below in the second half.
fn sky_table_coordinates(direction: vec3<f32>, table_size: vec2<f32>) -> vec2<f32> {
    let azimuth = direction.xz / max(length(direction.xz), 1e-6);
    let across = sqrt(saturate(0.5 - 0.5 * dot(azimuth, atmosphere.sun_azimuth)));

    let above_horizon = asin(clamp(direction.y, -1.0, 1.0)) + atmosphere.horizon_dip;
    let last_row_of_half = table_size.y * 0.5 - 1.0;
    let row_above = (1.0 - sqrt(saturate(above_horizon / (PI * 0.5 + atmosphere.horizon_dip))))
        * last_row_of_half;
    let row_below = sqrt(saturate(-above_horizon / (PI * 0.5 - atmosphere.horizon_dip)))
        * last_row_of_half + table_size.y * 0.5;
    let row = select(row_below, row_above, above_horizon >= 0.0);
    return vec2<f32>(
        (across * (table_size.x - 1.0) + 0.5) / table_size.x,
        (row + 0.5) / table_size.y,
    );
}

// The first 9 real spherical harmonics.
fn spherical_harmonics(direction: vec3<f32>) -> array<f32, 9> {
    let x = direction.x;
    let y = direction.y;
    let z = direction.z;
    return array<f32, 9>(
        0.282095,
        0.488603 * x,
        0.488603 * y,
        0.488603 * z,
        1.092548 * x * y,
        1.092548 * y * z,
        1.092548 * x * z,
        0.315392 * (3.0 * z * z - 1.0),
        0.546274 * (x * x - y * y),
    );
}
