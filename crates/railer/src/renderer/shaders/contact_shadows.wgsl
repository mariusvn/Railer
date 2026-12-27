// Shadows of details too small for the cascades, found by following the ray to the sun in the depth
// image. Uses common.wgsl.

@group(1) @binding(0) var depth_image: texture_depth_2d;

const STEP_COUNT: u32 = 12u;
// Metres. The ray gets longer with the distance, since the cascades get coarser.
const SHORTEST_RAY: f32 = 0.15;
const LONGEST_RAY: f32 = 1.0;
const RAY_LENGTH_PER_METRE: f32 = 0.02;
const FADE_START: f32 = 100.0;
const FADE_END: f32 = 150.0;
// How much closer than the surface itself something must be to cast a shadow, as a share of depth.
const SURFACE_TOLERANCE: f32 = 0.0005;

fn read_depth(pixel: vec2<i32>) -> f32 {
    let last_pixel = vec2<i32>(textureDimensions(depth_image)) - 1;
    return textureLoad(depth_image, clamp(pixel, vec2<i32>(0), last_pixel), 0);
}

// Change of the depth from one pixel to the next, on the side that belongs to the same surface.
fn depth_step(pixel: vec2<i32>, depth: f32, direction: vec2<i32>) -> f32 {
    let before = depth - read_depth(pixel - direction);
    let after = read_depth(pixel + direction) - depth;
    return select(after, before, abs(before) < abs(after));
}

@fragment
fn fragment_contact_shadows(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let lit = vec4<f32>(1.0);
    let pixel = vec2<i32>(position.xy);
    let depth = read_depth(pixel);
    // The sky.
    if depth <= 0.0 {
        return lit;
    }
    let surface_distance = linear_depth(depth);
    if surface_distance > FADE_END {
        return lit;
    }

    let ray_length = clamp(surface_distance * RAY_LENGTH_PER_METRE, SHORTEST_RAY, LONGEST_RAY);
    let start = camera_relative_position(position.xy / frame.resolution, depth);
    let end = start + frame.direction_to_sun.xyz * ray_length;
    let end_clip = frame.jittered_view_projection * vec4<f32>(end, 1.0);
    // The ray goes behind the camera.
    if end_clip.w <= 0.01 {
        return lit;
    }
    let end_uv = end_clip.xy / end_clip.w * vec2<f32>(0.5, -0.5) + 0.5;
    let end_position = vec3<f32>(end_uv * frame.resolution, end_clip.z / end_clip.w);
    let ray = end_position - vec3<f32>(position.xy, depth);

    // Depth is linear in the image along a line or on a plane, so the surface can be extended exactly.
    let depth_slope = vec2<f32>(
        depth_step(pixel, depth, vec2<i32>(1, 0)),
        depth_step(pixel, depth, vec2<i32>(0, 1)),
    );
    // Without temporal anti-aliasing to average it, noise would only make the image shimmer.
    let has_temporal_accumulation = any(frame.jitter != vec2<f32>(0.0));
    let first_step = select(0.5, interleaved_gradient_noise(position.xy), has_temporal_accumulation);

    for (var index = 0u; index < STEP_COUNT; index++) {
        let share = (f32(index) + first_step) / f32(STEP_COUNT);
        let ray_position = vec3<f32>(position.xy, depth) + ray * share;
        let is_outside = any(ray_position.xy < vec2<f32>(0.0))
            || any(ray_position.xy >= frame.resolution);
        if is_outside {
            break;
        }
        let ray_pixel = vec2<i32>(ray_position.xy);
        if all(ray_pixel == pixel) {
            continue;
        }
        let scene_depth = read_depth(ray_pixel);
        let surface_depth = depth + dot(depth_slope, vec2<f32>(ray_pixel - pixel));
        let ray_distance = linear_depth(ray_position.z);
        // Farther behind the object than the ray is long, it more likely passes behind it.
        let behind = ray_distance - linear_depth(scene_depth);
        if scene_depth > surface_depth + depth * SURFACE_TOLERANCE && behind > 0.0
            && behind < ray_length {
            let shadow = saturate((1.0 - share) * 4.0)
                * (1.0 - smoothstep(FADE_START, FADE_END, surface_distance));
            return vec4<f32>(1.0 - shadow);
        }
    }
    return lit;
}
