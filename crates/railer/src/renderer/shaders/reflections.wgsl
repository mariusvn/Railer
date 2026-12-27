// Shared by the two steps of the reflections. Everything depends on the roughness in the geometry
// buffer: a surface that becomes wet and smooth there reflects the scene without anything else.

// Fades out between them.
const SMOOTH_ROUGHNESS: f32 = 0.3;
const LARGEST_ROUGHNESS: f32 = 0.5;

// The pixel of the full image that stands for one of the half-size image: each of the four in turn,
// so that temporal anti-aliasing sees all of them.
fn traced_pixel(half_size_pixel: vec2<i32>) -> vec2<i32> {
    let turn = frame.frame_index % 4u;
    let offset = vec2<i32>(i32(turn & 1u), i32((turn & 1u) ^ (turn >> 1u)));
    let last_pixel = vec2<i32>(frame.resolution) - 1;
    return clamp(half_size_pixel * 2 + offset, vec2<i32>(0), last_pixel);
}

fn reflected_ray(direction: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    var ray = reflect(direction, normal);
    if normal.y > 0.9 {
        // A ripple can send the ray under the water, where there is nothing to see.
        ray.y = max(abs(ray.y), 0.005);
    }
    return normalize(ray);
}
