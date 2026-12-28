// Replaces atmosphere.wgsl for the material test: the same light comes from everywhere, so a white
// surface that neither creates nor loses light cannot be told from the background.

const UNIFORM_RADIANCE = vec3<f32>(0.3);
const GREY_SKY_SHARE: f32 = 0.12;

fn sky_radiance(direction: vec3<f32>) -> vec3<f32> {
    return UNIFORM_RADIANCE;
}

fn sun_disc(direction: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(0.0);
}

fn sky_irradiance(normal: vec3<f32>) -> vec3<f32> {
    return UNIFORM_RADIANCE * PI;
}

fn ambient_irradiance(normal: vec3<f32>, sky_seen: f32, ground_light: f32) -> vec3<f32> {
    return UNIFORM_RADIANCE * PI;
}

fn sky_reflection(direction: vec3<f32>, roughness: f32) -> vec3<f32> {
    return UNIFORM_RADIANCE;
}

struct Surroundings {
    sky: f32,
    ground: f32,
    rain: f32,
}

fn surroundings(camera_relative_position: vec3<f32>, normal: vec3<f32>) -> Surroundings {
    return Surroundings(1.0, 1.0, 1.0);
}

fn sun_color() -> vec3<f32> {
    return vec3<f32>(0.0);
}

fn dark_air(camera_relative_position: vec3<f32>, pixel: vec2<f32>) -> f32 {
    return 0.0;
}

fn aerial_perspective(
    color: vec3<f32>,
    camera_relative_position: vec3<f32>,
    dark_share: f32,
) -> vec3<f32> {
    return color;
}

fn fog_over_sky(color: vec3<f32>, direction: vec3<f32>) -> vec3<f32> {
    return color;
}
