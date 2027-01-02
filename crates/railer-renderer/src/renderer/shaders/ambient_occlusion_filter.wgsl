// Smooths the half-resolution occlusion and brings it back to full resolution, without crossing
// edges. As wide as the pattern of `even_noise` in ambient_occlusion.wgsl, which it cancels.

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
    // Tighter in the driving cab, where a button stands a few centimetres in front of its panel.
    let largest_difference = distance * mix(0.02, 0.05, smoothstep(1.0, 5.0, distance)) + 0.005;
    let last_pixel = vec2<i32>(textureDimensions(occlusion_image)) - 1;
    let half_position = vec2<f32>(pixel) * 0.5;
    let first_pixel = vec2<i32>(floor(half_position)) - 2;

    var visibility = 0.0;
    var total_weight = 0.0;
    for (var row = 0; row < 5; row++) {
        for (var column = 0; column < 5; column++) {
            let sample_pixel = first_pixel + vec2<i32>(column, row);
            let sampled =
                textureLoad(occlusion_image, clamp(sample_pixel, vec2<i32>(0), last_pixel), 0).xy;
            let offsets = abs(vec2<f32>(sample_pixel) - half_position);
            // Four whole samples on each side, wherever the pixel is between them.
            let nearness = saturate(2.5 - offsets);
            let similarity = saturate(1.0 - abs(sampled.y - distance) / largest_difference);
            let weight = nearness.x * nearness.y * similarity + 0.00001;
            visibility += sampled.x * weight;
            total_weight += weight;
        }
    }
    return vec4<f32>(visibility / total_weight);
}
