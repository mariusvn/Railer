// Counts the pixels of the image per brightness. Must match exposure.rs.

const BIN_COUNT: u32 = 256u;
// Base-2 logarithms of luminances in cd/m2: from a moonless night to a white wall in the sun.
const LOWEST_LOG_LUMINANCE: f32 = -10.0;
const HIGHEST_LOG_LUMINANCE: f32 = 17.0;
// One pixel out of this many, in both directions.
const PIXEL_STRIDE: u32 = 2u;
// The counts are integers, so weights are multiplied by this.
const WEIGHT_SCALE: f32 = 64.0;

struct MeteringUniforms {
    // Centre and half size of an ellipse, from (0, 0) at the top left corner of the image to (1, 1).
    area_center: vec2<f32>,
    area_half_size: vec2<f32>,
    // Weight of the pixels far from the ellipse, which itself has a weight of 1.
    outside_weight: f32,
    // The one the image was drawn with, removed to find the luminances.
    exposure: f32,
    padding: vec2<f32>,
}

@group(0) @binding(0) var<uniform> metering: MeteringUniforms;
@group(0) @binding(1) var color_image: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> histogram: array<atomic<u32>, BIN_COUNT>;

@compute @workgroup_size(8, 8)
fn compute_histogram(@builtin(global_invocation_id) invocation: vec3<u32>) {
    let size = textureDimensions(color_image);
    let pixel = invocation.xy * PIXEL_STRIDE;
    if any(pixel >= size) {
        return;
    }
    let color = textureLoad(color_image, pixel, 0).rgb;
    let luminance = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722)) / metering.exposure;
    let log_luminance = log2(max(luminance, 1e-6));
    let position = (log_luminance - LOWEST_LOG_LUMINANCE)
        / (HIGHEST_LOG_LUMINANCE - LOWEST_LOG_LUMINANCE);
    let bin = u32(saturate(position) * f32(BIN_COUNT - 1u) + 0.5);

    let image_position = (vec2<f32>(pixel) + 0.5) / vec2<f32>(size);
    let from_center = length((image_position - metering.area_center) / metering.area_half_size);
    // Full weight inside, then fades until twice the size.
    let weight = mix(1.0, metering.outside_weight, smoothstep(1.0, 2.0, from_center));
    atomicAdd(&histogram[bin], u32(weight * WEIGHT_SCALE + 0.5));
}
