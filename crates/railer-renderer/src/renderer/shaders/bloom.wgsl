// Soft halo around bright lights: the image is halved several times, then enlarged back while adding
// each size to the next. After Jimenez, "Next Generation Post Processing in Call of Duty: Advanced
// Warfare", 2014.

@group(0) @binding(0) var bloom_sampler: sampler;
// The image read by the current step: larger than the output when halving, smaller when enlarging.
@group(0) @binding(1) var source_image: texture_2d<f32>;

struct BloomFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// One triangle that covers the whole image. The coordinates do not depend on the image sizes, which
// are not always exact halves.
@vertex
fn vertex_bloom(@builtin(vertex_index) vertex_index: u32) -> BloomFragment {
    let corner = vec2<f32>(f32((vertex_index << 1u) & 2u), f32(vertex_index & 2u));
    var fragment: BloomFragment;
    fragment.position = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    fragment.uv = vec2<f32>(corner.x, 1.0 - corner.y);
    return fragment;
}

fn read_source(uv: vec2<f32>, offset: vec2<f32>) -> vec3<f32> {
    let texel_size = 1.0 / vec2<f32>(textureDimensions(source_image));
    return textureSampleLevel(source_image, bloom_sampler, uv + offset * texel_size, 0.0).rgb;
}

// Average of 4 samples of 2 by 2 pixels, around a point.
struct Block {
    color: vec3<f32>,
    weight: f32,
}

// A pixel much brighter than its neighbours would make the halo flicker as it moves, so the first
// step gives less weight to bright blocks (Karis, 2013).
fn block(corners: vec3<f32>, is_first: bool) -> Block {
    let color = corners * 0.25;
    let luminance = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    return Block(color, select(1.0, 1.0 / (1.0 + luminance), is_first));
}

// 13 samples, grouped in 5 overlapping blocks. The middle one counts for half.
fn halve(uv: vec2<f32>, is_first: bool) -> vec3<f32> {
    let top_left = read_source(uv, vec2<f32>(-2.0, -2.0));
    let top = read_source(uv, vec2<f32>(0.0, -2.0));
    let top_right = read_source(uv, vec2<f32>(2.0, -2.0));
    let left = read_source(uv, vec2<f32>(-2.0, 0.0));
    let middle = read_source(uv, vec2<f32>(0.0, 0.0));
    let right = read_source(uv, vec2<f32>(2.0, 0.0));
    let bottom_left = read_source(uv, vec2<f32>(-2.0, 2.0));
    let bottom = read_source(uv, vec2<f32>(0.0, 2.0));
    let bottom_right = read_source(uv, vec2<f32>(2.0, 2.0));
    let inner = read_source(uv, vec2<f32>(-1.0, -1.0)) + read_source(uv, vec2<f32>(1.0, -1.0))
        + read_source(uv, vec2<f32>(-1.0, 1.0)) + read_source(uv, vec2<f32>(1.0, 1.0));

    var blocks = array<Block, 5>(
        block(inner, is_first),
        block(top_left + top + left + middle, is_first),
        block(top + top_right + middle + right, is_first),
        block(left + middle + bottom_left + bottom, is_first),
        block(middle + right + bottom + bottom_right, is_first),
    );
    var color = blocks[0].color * blocks[0].weight * 4.0;
    var total_weight = blocks[0].weight * 4.0;
    for (var index = 1u; index < 5u; index++) {
        color += blocks[index].color * blocks[index].weight;
        total_weight += blocks[index].weight;
    }
    return color / total_weight;
}

// 9 samples of a 3 by 3 tent.
fn enlarge(uv: vec2<f32>) -> vec3<f32> {
    let corners = read_source(uv, vec2<f32>(-1.0, -1.0)) + read_source(uv, vec2<f32>(1.0, -1.0))
        + read_source(uv, vec2<f32>(-1.0, 1.0)) + read_source(uv, vec2<f32>(1.0, 1.0));
    let sides = read_source(uv, vec2<f32>(0.0, -1.0)) + read_source(uv, vec2<f32>(-1.0, 0.0))
        + read_source(uv, vec2<f32>(1.0, 0.0)) + read_source(uv, vec2<f32>(0.0, 1.0));
    return (corners + sides * 2.0 + read_source(uv, vec2<f32>(0.0)) * 4.0) / 16.0;
}

@fragment
fn fragment_first_halving(fragment: BloomFragment) -> @location(0) vec4<f32> {
    return vec4<f32>(halve(fragment.uv, true), 1.0);
}

@fragment
fn fragment_halving(fragment: BloomFragment) -> @location(0) vec4<f32> {
    return vec4<f32>(halve(fragment.uv, false), 1.0);
}

// Blended with the image already in the output, by a constant share.
@fragment
fn fragment_enlarging(fragment: BloomFragment) -> @location(0) vec4<f32> {
    return vec4<f32>(enlarge(fragment.uv), 1.0);
}
