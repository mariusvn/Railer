// Colour mood, applied to the light just before tone mapping, which then fades strong colours to
// white as usual.

struct ColorGradingUniforms {
    balance: vec3<f32>,
    contrast: f32,
    saturation: f32,
}

@group(0) @binding(0) var color_image: texture_2d<f32>;
@group(0) @binding(1) var<uniform> grading: ColorGradingUniforms;

const MIDDLE_GREY: f32 = 0.18;
// Largest value the 16-bit image can hold.
const MAXIMUM_LIGHT: f32 = 65504.0;

@fragment
fn fragment_color_grading(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let light = textureLoad(color_image, vec2<i32>(position.xy), 0).rgb * grading.balance;
    let luminance = dot(light, vec3<f32>(0.2126, 0.7152, 0.0722));
    let saturated = max(mix(vec3<f32>(luminance), light, grading.saturation), vec3<f32>(0.0));
    // Turns around middle grey, and keeps the hue.
    let contrast_gain = pow(max(luminance, 1e-6) / MIDDLE_GREY, grading.contrast - 1.0);
    return vec4<f32>(min(saturated * contrast_gain, vec3<f32>(MAXIMUM_LIGHT)), 1.0);
}
