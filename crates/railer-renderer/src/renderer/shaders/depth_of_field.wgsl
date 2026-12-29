// Depth of field: a point out of focus becomes a disc, whose size comes from the lens. Each pixel
// gathers the discs that reach it, after Jimenez, "Next Generation Post Processing in Call of Duty:
// Advanced Warfare", 2014, and Abadie, "A Life of a Bokeh", 2018.
//
// What is nearer than the focus and what is behind it are blurred apart, at half size. A sharp surface
// belongs to neither blur, so it leaves no halo around itself. A blurred one that is near spreads over
// what is behind it, and what it hides is filled with what is seen around it.
//
// Radii are in pixels of the image shown, positive behind the focus and negative in front of it.

struct DepthOfFieldUniforms {
    // Metres, along the camera axis.
    focus_distance: f32,
    // Of the disc of a point infinitely far.
    radius_at_infinity: f32,
    largest_radius: f32,
    // Texels of the half-size images. Not less than the reach of the largest disc.
    tile_size: u32,
    // From (0, 0) to (1, 1), for `fragment_distance`.
    measured_place: vec2<f32>,
    sample_count: u32,
}

@group(1) @binding(0) var<uniform> lens: DepthOfFieldUniforms;
@group(1) @binding(1) var color_image: texture_2d<f32>;
@group(1) @binding(2) var depth_image: texture_depth_2d;
// The radius of each pixel.
@group(1) @binding(3) var circle_image: texture_2d<f32>;
// What is not nearer than the focus: its colour, then its radius, or HIDDEN.
@group(1) @binding(4) var background_image: texture_2d<f32>;
// What is nearer: its colour, premultiplied by the share of the texel that it covers.
@group(1) @binding(5) var near_image: texture_2d<f32>;
// Its radius, without the sign.
@group(1) @binding(6) var near_radius_image: texture_2d<f32>;
// The largest one of each tile and of those around it.
@group(1) @binding(7) var tile_image: texture_2d<f32>;

const HIDDEN: f32 = -1.0;
// A smaller disc is not visible.
const SMALLEST_RADIUS: f32 = 0.5;
// Between both, the sharp and the blurred images are mixed.
const FULLY_BLURRED_RADIUS: f32 = 1.5;
// Where a sharp surface meets a blurred one behind it, only the second one counts in the blur.
const SHARP_WEIGHT: f32 = 0.0001;
// Spreads the samples evenly in a disc (Vogel, 1979).
const GOLDEN_ANGLE: f32 = 2.39996323;
const RING_COUNT: u32 = 8u;

fn blurred_share(radius: f32) -> f32 {
    return smoothstep(SMALLEST_RADIUS, FULLY_BLURRED_RADIUS, radius);
}

// How much of a texel at this distance is inside a disc.
fn share_in_disc(radius: f32, distance: f32) -> f32 {
    return saturate((radius - distance) * 0.5 + 0.5);
}

// The light of a point spreads over its whole disc.
fn disc_weight(radius: f32) -> f32 {
    return 1.0 / max(radius * radius, 1.0);
}

fn disc_place(index: u32) -> vec2<f32> {
    let angle = f32(index) * GOLDEN_ANGLE;
    return sqrt((f32(index) + 0.5) / f32(lens.sample_count)) * vec2<f32>(cos(angle), sin(angle));
}

// `offset` is in pixels, and the texels of the half-size images are twice as large.
fn texel_beside(texel: vec2<i32>, offset: vec2<f32>) -> vec2<i32> {
    let last_texel = vec2<i32>(textureDimensions(background_image)) - 1;
    return clamp(texel + vec2<i32>(round(offset * 0.5)), vec2<i32>(0), last_texel);
}

// The smoothed edge of an object, or a wire, holds some of its colour and belongs to it.
fn nearest_depth_around(shown_uv: vec2<f32>) -> f32 {
    let last_pixel = vec2<i32>(textureDimensions(depth_image)) - 1;
    let pixel = vec2<i32>(floor(drawn_position(shown_uv)));
    var nearest_depth = 0.0;
    for (var row = -1; row <= 1; row++) {
        for (var column = -1; column <= 1; column++) {
            let neighbour = clamp(pixel + vec2<i32>(column, row), vec2<i32>(0), last_pixel);
            nearest_depth = max(nearest_depth, textureLoad(depth_image, neighbour, 0));
        }
    }
    return nearest_depth;
}

@fragment
fn fragment_circles(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let shown_uv = position.xy / vec2<f32>(textureDimensions(color_image));
    let distance = linear_depth(nearest_depth_around(shown_uv));
    let radius = lens.radius_at_infinity * (1.0 - lens.focus_distance / distance);
    return vec4<f32>(clamp(radius, -lens.largest_radius, lens.largest_radius), 0.0, 0.0, 0.0);
}

// Metres along the camera axis, at the place asked for.
@fragment
fn fragment_distance() -> @location(0) vec4<f32> {
    return vec4<f32>(linear_depth(nearest_depth_around(lens.measured_place)), 0.0, 0.0, 0.0);
}

struct Layers {
    @location(0) background: vec4<f32>,
    @location(1) near: vec4<f32>,
    @location(2) near_radius: vec4<f32>,
}

@fragment
fn fragment_split(@builtin(position) position: vec4<f32>) -> Layers {
    let first_pixel = vec2<i32>(position.xy) * 2;
    let last_pixel = vec2<i32>(textureDimensions(color_image)) - 1;
    var background = vec4<f32>(0.0);
    var background_weight = 0.0;
    var near = vec4<f32>(0.0);
    var near_radius = 0.0;
    for (var index = 0; index < 4; index++) {
        let pixel = min(first_pixel + vec2<i32>(index % 2, index / 2), last_pixel);
        let color = textureLoad(color_image, pixel, 0).rgb;
        let radius = textureLoad(circle_image, pixel, 0).x;
        let near_share = blurred_share(-radius);
        near += vec4<f32>(color, 1.0) * near_share * 0.25;
        near_radius = max(near_radius, -radius);
        let weight = (1.0 - near_share) * (SHARP_WEIGHT + blurred_share(radius));
        background += vec4<f32>(color, max(radius, 0.0)) * weight;
        background_weight += weight;
    }
    var layers: Layers;
    layers.background = vec4<f32>(near.rgb / max(near.a, 0.0001), HIDDEN);
    if background_weight > 0.0 {
        layers.background = background / background_weight;
    }
    layers.near = near;
    layers.near_radius = vec4<f32>(near_radius, 0.0, 0.0, 0.0);
    return layers;
}

@fragment
fn fragment_tiles(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let tile = vec2<i32>(position.xy);
    let tile_size = i32(lens.tile_size);
    let image_size = vec2<i32>(textureDimensions(near_radius_image));
    let start = max((tile - 1) * tile_size, vec2<i32>(0));
    let end = min((tile + 2) * tile_size, image_size);
    var largest = 0.0;
    for (var row = start.y; row < end.y; row++) {
        for (var column = start.x; column < end.x; column++) {
            let radius = textureLoad(near_radius_image, vec2<i32>(column, row), 0).x;
            largest = max(largest, radius);
        }
    }
    return vec4<f32>(largest, 0.0, 0.0, 0.0);
}

struct Blurred {
    // Its colour, then how far it was gathered.
    @location(0) background: vec4<f32>,
    // Premultiplied by the opacity.
    @location(1) near: vec4<f32>,
}

fn largest_near_radius(texel: vec2<i32>) -> f32 {
    return textureLoad(tile_image, texel / i32(lens.tile_size), 0).x;
}

fn gather_background(texel: vec2<i32>, near_radius: f32) -> vec4<f32> {
    let own = textureLoad(background_image, texel, 0);
    let is_hidden = own.a < 0.0;
    let radius = select(own.a, near_radius, is_hidden);
    if radius < SMALLEST_RADIUS {
        return vec4<f32>(own.rgb, max(own.a, 0.0));
    }
    var sum = vec4<f32>(0.0);
    if !is_hidden {
        sum = vec4<f32>(own.rgb, 1.0) * disc_weight(own.a);
    }
    for (var index = 0u; index < lens.sample_count; index++) {
        let offset = disc_place(index) * (radius + 1.0);
        let surface = textureLoad(background_image, texel_beside(texel, offset), 0);
        if surface.a < 0.0 {
            continue;
        }
        var weight = 1.0;
        if !is_hidden {
            weight = share_in_disc(surface.a, length(offset)) * disc_weight(surface.a);
        }
        sum += vec4<f32>(surface.rgb, 1.0) * weight;
    }
    if sum.a <= 0.0 {
        return vec4<f32>(own.rgb, radius);
    }
    return vec4<f32>(sum.rgb / sum.a, radius);
}

fn gather_near(texel: vec2<i32>, largest_radius: f32) -> vec4<f32> {
    if largest_radius < SMALLEST_RADIUS {
        return vec4<f32>(0.0);
    }
    let reach = largest_radius + 1.0;
    var sum = vec4<f32>(0.0);
    for (var index = 0u; index < lens.sample_count; index++) {
        let offset = disc_place(index) * reach;
        let place = texel_beside(texel, offset);
        let radius = textureLoad(near_radius_image, place, 0).x;
        let weight = share_in_disc(radius, length(offset)) * disc_weight(radius);
        sum += textureLoad(near_image, place, 0) * weight;
    }
    // Each sample stands for this share of the area of a disc of one pixel.
    sum *= reach * reach / f32(lens.sample_count);
    return sum / max(sum.a, 1.0);
}

@fragment
fn fragment_gather(@builtin(position) position: vec4<f32>) -> Blurred {
    let texel = vec2<i32>(position.xy);
    let near_radius = largest_near_radius(texel);
    return Blurred(gather_background(texel, near_radius), gather_near(texel, near_radius));
}

fn ring_offset(index: u32, radius: f32) -> vec2<f32> {
    let angle = f32(index) * 2.0 * PI / f32(RING_COUNT);
    // The part of the disc around each sample has this radius, and its points are at 0.7 of it on
    // average.
    return vec2<f32>(cos(angle), sin(angle)) * 0.7 * radius / sqrt(f32(lens.sample_count));
}

// Fills the gaps between the samples of the previous step.
@fragment
fn fragment_fill_gaps(@builtin(position) position: vec4<f32>) -> Blurred {
    let texel = vec2<i32>(position.xy);
    let near_radius = largest_near_radius(texel);
    let own = textureLoad(background_image, texel, 0);
    var background = vec4<f32>(own.rgb, 1.0);
    var near = textureLoad(near_image, texel, 0);
    for (var index = 0u; index < RING_COUNT; index++) {
        let offset = ring_offset(index, own.a);
        let surface = textureLoad(background_image, texel_beside(texel, offset), 0);
        background += vec4<f32>(surface.rgb, 1.0) * share_in_disc(surface.a, length(offset));
        near += textureLoad(near_image, texel_beside(texel, ring_offset(index, near_radius)), 0);
    }
    return Blurred(
        vec4<f32>(background.rgb / background.a, own.a),
        near / f32(RING_COUNT + 1u),
    );
}

@fragment
fn fragment_composite(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let sharp_color = textureLoad(color_image, pixel, 0).rgb;
    let radius = textureLoad(circle_image, pixel, 0).x;

    let place = position.xy * 0.5 - 0.5;
    let corner = floor(place);
    let shares = place - corner;
    let last_texel = vec2<i32>(textureDimensions(background_image)) - 1;
    var background = vec4<f32>(0.0);
    var near = vec4<f32>(0.0);
    for (var index = 0; index < 4; index++) {
        let step = vec2<i32>(index % 2, index / 2);
        let texel = clamp(vec2<i32>(corner) + step, vec2<i32>(0), last_texel);
        let step_shares = select(1.0 - shares, shares, step == vec2<i32>(1));
        let share = step_shares.x * step_shares.y;
        let surface = textureLoad(background_image, texel, 0);
        background +=
            vec4<f32>(surface.rgb, 1.0) * share * (SHARP_WEIGHT + blurred_share(surface.a));
        near += textureLoad(near_image, texel, 0) * share;
    }
    let behind = mix(sharp_color, background.rgb / background.a, blurred_share(abs(radius)));
    return vec4<f32>(behind * (1.0 - near.a) + near.rgb, 1.0);
}
