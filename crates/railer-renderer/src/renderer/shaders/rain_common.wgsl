// Shared by the passes of the rain. Must match renderer/rain.rs. To be used after common.wgsl.

// A window of the cab. All the directions are in axes parallel to the world.
struct WindowPane {
    // From the camera.
    corner: vec3<f32>,
    // Metres.
    width: f32,
    // Unit vectors. Their cross product points outside.
    across: vec3<f32>,
    height: f32,
    up: vec3<f32>,
    padding: f32,
}

struct RainUniforms {
    // From positions relative to the camera to the axes of the leading body: X left, Y up, Z forward.
    body_x: vec4<f32>,
    body_y: vec4<f32>,
    body_z: vec4<f32>,
    // The windscreen, then the side windows.
    panes: array<WindowPane, 3>,
    // Of the pattern of the falling drops, in boxes.
    drop_offset: vec3<f32>,
    // From 0 to 1, like the wetness.
    amount: f32,
    // Path of a drop while the shutter is open, seen from the camera, in metres.
    streak: vec3<f32>,
    wetness: f32,
    // See `WiperPath` in rain.rs.
    wiper_corner: vec2<f32>,
    wiper_across: vec2<f32>,
    wiper_up: vec2<f32>,
    blade_start: vec2<f32>,
    blade_end: vec2<f32>,
    wiper_sweep: f32,
    seconds: f32,
    // Metres per second and metres, positive upwards. Then metres along `side_directions`.
    climb_speed: f32,
    climb_distance: f32,
    side_distance: f32,
    is_in_cab: u32,
    // Where the drops go on both side windows, towards `across` and `up`.
    side_directions: vec4<f32>,
    // For 64 slices of the sweep of the wiper.
    seconds_since_wiped: array<vec4<f32>, 16>,
}

@group(2) @binding(0) var<uniform> rain: RainUniforms;

// Metres, in the axes of the body. Wide enough for any cab: nothing else is seen in this box.
const CAB_HALF_WIDTH: f32 = 1.5;
const CAB_FLOOR: f32 = 1.0;
const CAB_CEILING: f32 = 4.1;

// Whether a place is behind the windscreen, where everything is dry.
fn is_in_cab(camera_relative_position: vec3<f32>) -> bool {
    if rain.is_in_cab == 0u {
        return false;
    }
    let position = vec4<f32>(camera_relative_position, 1.0);
    let height = dot(rain.body_y, position);
    let windscreen = rain.panes[0];
    let outward = cross(windscreen.across, windscreen.up);
    return abs(dot(rain.body_x, position)) < CAB_HALF_WIDTH
        && height > CAB_FLOOR
        && height < CAB_CEILING
        && dot(rain.body_z, position) > 0.0
        && dot(camera_relative_position - windscreen.corner, outward) < 0.0;
}

// Height of a pixel of the shown image, one metre away.
fn pixel_angle() -> f32 {
    return 2.0 * tan(frame.vertical_field_of_view * 0.5) / frame.resolution.y * frame.resolution_share;
}

// Four numbers from 0 to 1. PCG: Jarzynski and Olano, 2020.
fn rain_random(seed: vec4<u32>) -> vec4<f32> {
    var state = seed * 1664525u + 1013904223u;
    state += state.yzxy * state.wxyz;
    state ^= state >> vec4<u32>(16u);
    state += state.yzxy * state.wxyz;
    return vec4<f32>(state >> vec4<u32>(8u)) / 16777216.0;
}
