// Must match weather_uniforms.rs.
struct WeatherUniforms {
    // Of the camera in the map of the clouds, which moves with the wind. In cells of this map.
    cloud_position: vec2<f32>,
    // There are clouds where the noise of the map is above it.
    cloud_threshold: f32,
    // At sea level, per metre.
    fog_extinction: f32,
    // Around the camera, on average: share of the sunlight that comes straight through the clouds and
    // the fog, then the light they scatter down on the ground for each unit of light facing the sun.
    direct_sun_share: f32,
    diffused_sun_share: f32,
    // Of the light of a clear sky.
    sky_share: f32,
    // Share of the sky that cannot be seen.
    hidden_sky_share: f32,
}

// Shared by every module that is drawn from the camera. Positions are relative to the camera, in
// axes parallel to the world. Must match frame_uniforms.rs.
struct FrameUniforms {
    view_projection: mat4x4<f32>,
    // Used to draw. Everything else is computed without the jitter.
    jittered_view_projection: mat4x4<f32>,
    inverse_view_projection: mat4x4<f32>,
    // From positions relative to the current camera to the previous image.
    previous_view_projection: mat4x4<f32>,
    direction_to_sun: vec4<f32>,
    sun_illuminance_lux: f32,
    sky_illuminance_lux: f32,
    // From cd/m2 to the values of the HDR image. Already applied to every lit colour.
    exposure: f32,
    // Radians.
    vertical_field_of_view: f32,
    // Pixels of the image drawn, which can be smaller than the one shown.
    resolution: vec2<f32>,
    // Above y = 0.
    camera_height_metres: f32,
    frame_index: u32,
    // How far the image is shifted, in pixels, from -0.5 to 0.5, x right and y down.
    jitter: vec2<f32>,
    has_haze: u32,
    // How lit the windows and the street lamps are, from 0 by day to 1.
    night_share: f32,
    camera_right: vec4<f32>,
    camera_up: vec4<f32>,
    camera_forward: vec4<f32>,
    // The position of the camera in the world, see `GridPosition` in frame_uniforms.rs.
    camera_cell: vec3<i32>,
    // Pixels drawn for each pixel shown, along one side of the image. Below 1, temporal anti-aliasing
    // enlarges the image.
    resolution_share: f32,
    camera_offset: vec3<f32>,
    // Metres that the ambient occlusion reaches near the camera: less in the driving cab.
    near_occlusion_radius: f32,
    weather: WeatherUniforms,
}

@group(0) @binding(0) var<uniform> frame: FrameUniforms;

const PI: f32 = 3.14159265;

// From a world position given as a `GridPosition`.
fn relative_to_camera(cell: vec3<i32>, offset: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(cell - frame.camera_cell) + (offset - frame.camera_offset);
}

// Distance along the camera axis, in metres. The depth is reversed: 0 is infinitely far.
fn linear_depth(depth: f32) -> f32 {
    let near_plane_distance = frame.view_projection[3].z;
    return near_plane_distance / max(depth, 1e-8);
}

// Not normalised: one metre along the camera axis. `pixel_uv` goes from the top left corner (0, 0)
// to the bottom right corner (1, 1) of the jittered image.
fn view_ray(pixel_uv: vec2<f32>) -> vec3<f32> {
    let steady_uv = pixel_uv - frame.jitter / frame.resolution;
    let half_height = tan(frame.vertical_field_of_view * 0.5);
    let half_width = half_height * frame.resolution.x / frame.resolution.y;
    return frame.camera_forward.xyz
        + frame.camera_right.xyz * (steady_uv.x * 2.0 - 1.0) * half_width
        + frame.camera_up.xyz * (1.0 - steady_uv.y * 2.0) * half_height;
}

fn camera_relative_position(pixel_uv: vec2<f32>, depth: f32) -> vec3<f32> {
    return view_ray(pixel_uv) * linear_depth(depth);
}

// Where a place of the image shown, from (0, 0) to (1, 1), is in the image drawn, in pixels. Temporal
// anti-aliasing removes the jitter from the first one, and can make it larger.
fn drawn_position(shown_uv: vec2<f32>) -> vec2<f32> {
    return shown_uv * frame.resolution + frame.jitter;
}

// Textures are read as finely as the image shown needs. To be added to their level of detail.
fn texture_level_bias() -> f32 {
    return log2(frame.resolution_share);
}

// Light of the sky or of a sunlit ground, where only a share of it arrives: after a few bounces on walls,
// it is grey.
fn greyed(color: vec3<f32>, share: f32, full_color_share: f32) -> vec3<f32> {
    let grey = vec3<f32>(dot(color, vec3<f32>(0.2126, 0.7152, 0.0722)));
    return mix(grey, color, smoothstep(0.0, full_color_share, share));
}

// Even noise from 0 to 1, different at each frame so that temporal anti-aliasing averages it.
// Pattern: Jimenez, 2014.
fn interleaved_gradient_noise(pixel: vec2<f32>) -> f32 {
    let shifted_pixel = pixel + 5.588238 * f32(frame.frame_index % 64u);
    return fract(52.9829189 * fract(dot(shifted_pixel, vec2<f32>(0.06711056, 0.00583715))));
}
