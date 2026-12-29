// What the geometry pass stores for each pixel: 128 bits, plus the depth.

struct GeometryOutput {
    // Colour of the emitted light for an emissive material. The fourth channel is the
    // share of light that goes through, 0 for everything but plants.
    @location(0) base_color: vec4<f32>,
    // Octahedral.
    @location(1) normal: vec2<f32>,
    // Roughness, metallic (for leaves, the shade of those around them), added luminance on a logarithmic scale, flags.
    @location(2) material: vec4<f32>,
    // From the previous image to this one, as a share of its size, without the jitter.
    @location(3) motion: vec2<f32>,
}

// The surface emits light and reflects like black glass.
const FLAG_EMISSIVE: u32 = 1u;
// The added luminance is that of a white surface under the lamps.
const FLAG_LIT_BY_LAMPS: u32 = 2u;
// Inside a coach, whose windows let a part of the light in.
const FLAG_IN_SALOON: u32 = 4u;
// Water runs through it, or off it. Only read when it rains.
const FLAG_NO_PUDDLE: u32 = 128u;
// The four bits before the last flag hold the ambient occlusion painted on a material, from 0 for none.
const OCCLUSION_SHIFT: u32 = 3u;
const LARGEST_OCCLUSION: u32 = 15u;
const LUMINANCE_STOPS: f32 = 20.0;

fn encode_normal(normal: vec3<f32>) -> vec2<f32> {
    let projected = normal.xy / (abs(normal.x) + abs(normal.y) + abs(normal.z));
    let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), projected >= vec2<f32>(0.0));
    let folded = (1.0 - abs(projected.yx)) * signs;
    return select(folded, projected, normal.z >= 0.0);
}

fn decode_normal(encoded: vec2<f32>) -> vec3<f32> {
    let height = 1.0 - abs(encoded.x) - abs(encoded.y);
    let fold = max(-height, 0.0);
    let signs = select(vec2<f32>(-1.0), vec2<f32>(1.0), encoded >= vec2<f32>(0.0));
    return normalize(vec3<f32>(encoded - signs * fold, height));
}

// `noise` goes from 0 to 1 and hides the steps.
fn occlusion_flags(visibility: f32, noise: f32) -> u32 {
    let occlusion = u32(saturate(1.0 - visibility) * f32(LARGEST_OCCLUSION) + noise);
    return min(occlusion, LARGEST_OCCLUSION) << OCCLUSION_SHIFT;
}

// Share of the light coming from everywhere that the painted occlusion leaves.
fn painted_visibility(flags: u32) -> f32 {
    return 1.0 - f32((flags >> OCCLUSION_SHIFT) & LARGEST_OCCLUSION) / f32(LARGEST_OCCLUSION);
}

// From cd/m2, with steps of less than 6 %.
fn encode_luminance(luminance: f32) -> f32 {
    return log2(1.0 + luminance) / LUMINANCE_STOPS;
}

fn decode_luminance(encoded: f32) -> f32 {
    return exp2(encoded * LUMINANCE_STOPS) - 1.0;
}

// `pixel_position` is the built-in position of the fragment, `previous_position` the x, y and w
// clip coordinates in the previous image.
fn motion_from(pixel_position: vec2<f32>, previous_position: vec3<f32>) -> vec2<f32> {
    let steady_uv = (pixel_position - frame.jitter) / frame.resolution;
    let previous_uv = previous_position.xy / previous_position.z * vec2<f32>(0.5, -0.5) + 0.5;
    return steady_uv - previous_uv;
}
