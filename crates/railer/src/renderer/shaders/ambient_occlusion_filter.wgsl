// Smooths the half-resolution occlusion and brings it back to full resolution, without crossing
// edges. Temporal anti-aliasing removes the noise that remains.

@group(1) @binding(0) var depth_image: texture_depth_2d;
// Visibility, and distance along the camera axis.
@group(1) @binding(1) var occlusion_image: texture_2d<f32>;

@fragment
fn fragment_filter(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let depth = textureLoad(depth_image, pixel, 0);
    if depth <= 0.0 {
        return vec4<f32>(1.0);
    }
    let distance = linear_depth(depth);
    let largest_difference = 0.05 * distance + 0.02;
    let last_pixel = vec2<i32>(textureDimensions(occlusion_image)) - 1;
    let half_position = vec2<f32>(pixel) * 0.5;
    let first_pixel = vec2<i32>(floor(half_position)) - 1;

    var visibility = 0.0;
    var total_weight = 0.0;
    for (var row = 0; row < 4; row++) {
        for (var column = 0; column < 4; column++) {
            let sample_pixel = first_pixel + vec2<i32>(column, row);
            let sampled =
                textureLoad(occlusion_image, clamp(sample_pixel, vec2<i32>(0), last_pixel), 0).xy;
            let offsets = abs(vec2<f32>(sample_pixel) - half_position);
            let nearness = saturate(1.0 - offsets * 0.45);
            let similarity = saturate(1.0 - abs(sampled.y - distance) / largest_difference);
            let weight = nearness.x * nearness.y * similarity + 0.00001;
            visibility += sampled.x * weight;
            total_weight += weight;
        }
    }
    return vec4<f32>(visibility / total_weight);
}
