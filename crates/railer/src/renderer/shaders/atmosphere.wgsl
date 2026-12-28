// What the other shaders ask of the atmosphere. Every result is already exposed. Without the tables,
// the sky has a single colour and the illuminances of the rendering profile. weather_light.wgsl adds
// what the clouds and the fog change.

@group(1) @binding(0) var<uniform> atmosphere: AtmosphereUniforms;
@group(1) @binding(1) var<uniform> atmosphere_light: AtmosphereLight;
@group(1) @binding(2) var transmittance_table: texture_2d<f32>;
@group(1) @binding(3) var sky_view_table: texture_2d<f32>;
@group(1) @binding(4) var reflection_table: texture_3d<f32>;
@group(1) @binding(5) var table_sampler: sampler;

// Colours of the simple sky, with a luminance of 1.
const SIMPLE_SUN_TINT = vec3<f32>(1.072, 0.992, 0.870);
const SIMPLE_SKY_TINT = vec3<f32>(0.799, 1.027, 1.331);
const SIMPLE_VISIBLE_SKY_TINT = vec3<f32>(0.684, 1.045, 1.482);
// Metres. Hides the edge of the ground.
const SIMPLE_FADE_START: f32 = 300.0;
const SIMPLE_FADE_END: f32 = 1800.0;

// Half of a 16-bit float, so that a blur can still add a few of them.
const BRIGHTEST_SUN: f32 = 32000.0;
const LIMB_DARKENING: f32 = 0.6;

fn table_exposure() -> f32 {
    return SUN_ILLUMINANCE_ABOVE_ATMOSPHERE / TABLE_SUN_ILLUMINANCE * frame.exposure;
}

fn simple_hemisphere_light(direction: vec3<f32>) -> vec3<f32> {
    let sky_light = SIMPLE_SKY_TINT * frame.sky_illuminance_lux / PI;
    let sun_light = SIMPLE_SUN_TINT * frame.sun_illuminance_lux / PI
        * max(frame.direction_to_sun.y, 0.0);
    let ground_light = atmosphere.ground_albedo.rgb * (sky_light + sun_light);
    return mix(ground_light, sky_light, direction.y * 0.5 + 0.5) * frame.exposure;
}

// Luminance seen in a direction, without the sun itself. Below the horizon, shows a distant ground.
fn sky_radiance(direction: vec3<f32>) -> vec3<f32> {
    if atmosphere.is_enabled == 0u {
        return SIMPLE_VISIBLE_SKY_TINT * frame.sky_illuminance_lux / PI * frame.exposure;
    }
    let coordinates = sky_table_coordinates(direction, SKY_VIEW_TABLE_SIZE);
    return textureSampleLevel(sky_view_table, table_sampler, coordinates, 0.0).rgb * table_exposure();
}

// Luminance of the sun itself, to be added to `sky_radiance`. Zero away from it.
fn sun_disc(direction: vec3<f32>) -> vec3<f32> {
    let direction_to_sun = frame.direction_to_sun.xyz;
    // The cosine of such a small angle would be rounded.
    let distance_to_center = length(cross(direction, direction_to_sun)) / SUN_ANGULAR_RADIUS;
    let is_above_horizon = asin(clamp(direction.y, -1.0, 1.0)) + atmosphere.horizon_dip > 0.0;
    if atmosphere.is_enabled == 0u || !is_above_horizon || distance_to_center > 2.0
        || dot(direction, direction_to_sun) < 0.0 {
        return vec3<f32>(0.0);
    }
    let pixel_size = frame.vertical_field_of_view / frame.resolution.y / SUN_ANGULAR_RADIUS;
    let coverage = saturate((1.0 - distance_to_center) / pixel_size + 0.5);
    let surface_cosine = sqrt(saturate(1.0 - distance_to_center * distance_to_center));
    let darkening = (1.0 - LIMB_DARKENING * (1.0 - surface_cosine)) / (1.0 - LIMB_DARKENING / 3.0);
    let solid_angle = PI * SUN_ANGULAR_RADIUS * SUN_ANGULAR_RADIUS;
    let luminance = SUN_ILLUMINANCE_ABOVE_ATMOSPHERE / solid_angle * darkening * coverage
        * transmittance_to_space(atmosphere.camera_height, direction.y);
    return min(luminance * frame.exposure, vec3<f32>(BRIGHTEST_SUN));
}

// Illuminance from the whole sky and from the distant ground, in every direction around a normal. A
// diffuse surface sends back this times its colour, divided by pi.
fn clear_sky_irradiance(normal: vec3<f32>) -> vec3<f32> {
    if atmosphere.is_enabled == 0u {
        return simple_hemisphere_light(normal) * PI;
    }
    var basis = spherical_harmonics(normal);
    var irradiance = vec3<f32>(0.0);
    for (var index = 0u; index < 9u; index++) {
        irradiance += atmosphere_light.sky_irradiance[index].rgb * basis[index];
    }
    return max(irradiance, vec3<f32>(0.0)) * frame.exposure;
}

// Average luminance of the sky around a reflected direction, over the lobe of a rough surface.
fn clear_sky_reflection(direction: vec3<f32>, roughness: f32) -> vec3<f32> {
    if atmosphere.is_enabled == 0u {
        return simple_hemisphere_light(direction);
    }
    // Layer 0 holds a roughness of 1/8, and a mirror reads the sky itself.
    let layer = saturate(roughness) * REFLECTION_TABLE_SIZE.z - 1.0;
    let coordinates = vec3<f32>(
        sky_table_coordinates(direction, REFLECTION_TABLE_SIZE.xy),
        (max(layer, 0.0) + 0.5) / REFLECTION_TABLE_SIZE.z,
    );
    let blurred = textureSampleLevel(reflection_table, table_sampler, coordinates, 0.0).rgb
        * table_exposure();
    if layer >= 0.0 {
        return blurred;
    }
    return mix(sky_radiance(direction), blurred, layer + 1.0);
}

// Illuminance on a surface facing the sun, after the atmosphere. Zero once the sun has set.
fn sun_color() -> vec3<f32> {
    if atmosphere.is_enabled == 0u {
        return SIMPLE_SUN_TINT * frame.sun_illuminance_lux * frame.exposure;
    }
    return atmosphere_light.sun_illuminance.rgb * frame.exposure;
}

// Length of a sea-level path that crosses as much matter, for a density that falls with height.
fn equivalent_distance(climb: f32, distance: f32, scale_height: f32) -> f32 {
    let start_density = exp(-max(frame.camera_height_metres * 0.001, 0.0) / scale_height);
    let ratio = climb / scale_height;
    if abs(ratio) < 0.001 {
        return start_density * distance * (1.0 - ratio * 0.5);
    }
    return start_density * distance * (1.0 - exp(-ratio)) / ratio;
}

// Adds the haze between the camera and a surface. The light received by the air is taken as the same
// all along the ray: within 2% of the full computation up to 10 km with a high sun, 5% with a sun
// 5 degrees high.
// `dark_share` of the ray is in the dark, not far from the camera, and only dims what is behind it.
fn haze_over(
    color: vec3<f32>,
    camera_relative_position: vec3<f32>,
    dark_share: f32,
) -> vec3<f32> {
    let metres = length(camera_relative_position);
    if atmosphere.is_enabled == 0u {
        let fade = smoothstep(SIMPLE_FADE_START, SIMPLE_FADE_END, metres);
        return mix(color, sky_radiance(vec3<f32>(0.0, 1.0, 0.0)), fade);
    }
    let direction = camera_relative_position / max(metres, 1e-6);
    let climb = camera_relative_position.y * 0.001;
    let air_distance = equivalent_distance(climb, metres * 0.001, AIR_SCALE_HEIGHT);
    let aerosol_distance = equivalent_distance(climb, metres * 0.001, AEROSOL_SCALE_HEIGHT);

    let phases = phase_functions(dot(direction, frame.direction_to_sun.xyz));
    let clear_sun = atmosphere_light.sun_illuminance.rgb;
    let sun = clear_sun * frame.weather.direct_sun_share;
    let scattered = atmosphere_light.scattered_luminance.rgb * frame.weather.sky_share
        + clear_sun * frame.weather.diffused_sun_share / (2.0 * PI);
    let gained = atmosphere.air_scattering.rgb * air_distance * (sun * phases.x + scattered)
        + atmosphere.aerosol_scattering.rgb * aerosol_distance * (sun * phases.y + scattered);
    let optical_depth = atmosphere.air_scattering.rgb * air_distance
        + atmosphere.aerosol_extinction.rgb * aerosol_distance;
    let transmittance = exp(-optical_depth);
    let lit_share = max(
        (1.0 - transmittance) / max(optical_depth, vec3<f32>(1e-9)) - dark_share,
        vec3<f32>(0.0),
    );
    return color * transmittance + gained * lit_share * frame.exposure;
}
