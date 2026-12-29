// The map of the clouds, and how much sunlight the weather lets through. Only needs common.wgsl. Must
// match weather_uniforms.rs.

// Metres.
const CLOUD_HEIGHT: f32 = 1800.0;
const CLOUD_CELL_SIZE: f32 = 2000.0;
const CLOUD_MAP_MASK: i32 = 63;
// Optical depth of a cloud where the noise is 1 above the threshold.
const CLOUD_OPTICAL_DEPTH: f32 = 120.0;
const FOG_SCALE_HEIGHT: f32 = 150.0;
const LOWEST_SUN_SINE: f32 = 0.05;
// See DIFFUSION_LOSS in weather_uniforms.rs.
const DIFFUSION_LOSS: f32 = 0.1125;

// From 0 to 1, always the same for a corner of the map. PCG: Jarzynski and Olano, 2020.
fn cloud_corner(corner: vec2<i32>, octave: u32) -> f32 {
    let wrapped = vec2<u32>(corner & vec2<i32>(CLOUD_MAP_MASK));
    let state = (wrapped.x + 64u * wrapped.y + 4096u * octave) * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return f32((word >> 22u) ^ word) / 4294967295.0;
}

fn cloud_noise(place: vec2<f32>, octave: u32) -> f32 {
    let corner = vec2<i32>(floor(place));
    let f = fract(place);
    let share = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(
        mix(cloud_corner(corner, octave), cloud_corner(corner + vec2<i32>(1, 0), octave), share.x),
        mix(
            cloud_corner(corner + vec2<i32>(0, 1), octave),
            cloud_corner(corner + vec2<i32>(1, 1), octave),
            share.x,
        ),
        share.y,
    );
}

// Optical depth of the clouds on a vertical path, at a place of their map. Details smaller than
// `footprint`, in cells, are replaced by their average, otherwise distant clouds would flicker.
fn cloud_depth(place: vec2<f32>, octave_count: u32, footprint: f32) -> f32 {
    var octave_place = place;
    var octave_weight = 0.5;
    var octave_size = 1.0;
    var value = 0.0;
    var missing_weight = 1.0;
    for (var octave = 0u; octave < octave_count; octave++) {
        let weight = octave_weight * (1.0 - smoothstep(0.25, 1.0, footprint / octave_size));
        value += weight * cloud_noise(octave_place, octave);
        missing_weight -= weight;
        octave_weight *= 0.5;
        // Turns, and makes everything 2.236 times smaller. The integers keep the map periodic.
        octave_size /= 2.2360680;
        octave_place = vec2<f32>(
            2.0 * octave_place.x + octave_place.y,
            2.0 * octave_place.y - octave_place.x,
        );
    }
    value += missing_weight * 0.5;
    return max(value - frame.weather.cloud_threshold, 0.0) * CLOUD_OPTICAL_DEPTH;
}

// Share of the light that comes out below a layer, in any direction.
fn diffuse_transmission(optical_depth: f32) -> f32 {
    return 1.0 / (1.0 + DIFFUSION_LOSS * optical_depth);
}

// Share of the sunlight that reaches a point straight through the clouds and the fog.
fn weather_sun_share(camera_relative_position: vec3<f32>) -> f32 {
    let direction_to_sun = frame.direction_to_sun.xyz;
    let sun_sine = max(direction_to_sun.y, LOWEST_SUN_SINE);
    let height = frame.camera_height_metres + camera_relative_position.y;
    var optical_depth = frame.weather.fog_extinction * FOG_SCALE_HEIGHT
        * exp(-max(height, 0.0) / FOG_SCALE_HEIGHT) / sun_sine;
    let climb = CLOUD_HEIGHT - height;
    if frame.weather.cloud_threshold < 1.0 && climb > 0.0 {
        let offset = camera_relative_position.xz + direction_to_sun.xz / sun_sine * climb;
        // The edges of such high shadows are soft, so the smallest details are left out.
        optical_depth += cloud_depth(frame.weather.cloud_position + offset / CLOUD_CELL_SIZE, 3u, 0.0);
    }
    return exp(-optical_depth);
}
