// Largest value the 16-bit image can hold.
const MAXIMUM_LIGHT: f32 = 65504.0;
const INFINITY_BITS: u32 = 0x7f800000u;

@group(0) @binding(0) var color_image: texture_2d<f32>;

// Tests the bits: a driver may assume that no float is invalid and remove a plain comparison.
@fragment
fn fragment_safety_net(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let light = textureLoad(color_image, vec2<i32>(position.xy), 0).rgb;
    let bits = bitcast<vec3<u32>>(light);
    let is_not_a_number = (bits & vec3<u32>(0x7fffffffu)) > vec3<u32>(INFINITY_BITS);
    if any(is_not_a_number) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return vec4<f32>(clamp(light, vec3<f32>(0.0), vec3<f32>(MAXIMUM_LIGHT)), 1.0);
}
