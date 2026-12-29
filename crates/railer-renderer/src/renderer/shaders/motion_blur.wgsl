// Motion blur: each pixel becomes the average of what passes over it while the shutter is open.
// The largest motion around each tile tells how far to look, after McGuire et al., "A Reconstruction
// Filter for Plausible Motion Blur", 2012, and Jimenez, "Next Generation Post Processing in Call of
// Duty: Advanced Warfare", 2014.
//
// Two layers are kept apart, so that the sharp cab and the blurred landscape never mix: the surface
// of the pixel along its own motion, then the nearer surfaces that sweep over it.

struct MotionBlurUniforms {
    // From the motion between two images to the motion while the shutter is open.
    shutter_share: f32,
    // Pixels. Also the longest blur on each side of a pixel.
    tile_size: u32,
}

@group(1) @binding(0) var<uniform> motion_blur: MotionBlurUniforms;
@group(1) @binding(1) var color_image: texture_2d<f32>;
@group(1) @binding(2) var depth_image: texture_depth_2d;
@group(1) @binding(3) var motion_image: texture_2d<f32>;
// Written by `fragment_velocity`.
@group(1) @binding(4) var velocity_image: texture_2d<f32>;
// The largest motions, written by the previous step.
@group(1) @binding(5) var tile_image: texture_2d<f32>;

const SKY_DISTANCE: f32 = 60000.0;
// Pixels. A shorter blur is not visible.
const SMALLEST_RADIUS: f32 = 0.5;
const OWN_STEP_COUNT: i32 = 14;
const COVERING_STEP_COUNT: i32 = 8;
// Limits the noise of a slow surface next to a fast one, which few of the steps meet.
const LARGEST_COVERING_WEIGHT: f32 = 4.0;

// x and y: how far the surface moves on each side of the pixel while the shutter is open, in pixels.
// z: its distance along the camera axis, in metres.
@fragment
fn fragment_velocity(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    // The colour can have more pixels than the depth and the motion.
    let color_size = vec2<f32>(textureDimensions(color_image));
    let last_pixel = vec2<i32>(frame.resolution) - 1;
    let pixel = clamp(
        vec2<i32>(floor(drawn_position(position.xy / color_size))),
        vec2<i32>(0),
        last_pixel,
    );
    // The smoothed edge of an object holds some of its colour, and belongs to it.
    var nearest_depth = -1.0;
    var nearest_pixel = pixel;
    for (var row = -1; row <= 1; row++) {
        for (var column = -1; column <= 1; column++) {
            let neighbour = clamp(pixel + vec2<i32>(column, row), vec2<i32>(0), last_pixel);
            let depth = textureLoad(depth_image, neighbour, 0);
            if depth > nearest_depth {
                nearest_depth = depth;
                nearest_pixel = neighbour;
            }
        }
    }

    var motion = textureLoad(motion_image, nearest_pixel, 0).xy;
    if nearest_depth <= 0.0 {
        // Nothing wrote the motion of the sky.
        let uv = (vec2<f32>(nearest_pixel) + 0.5) / frame.resolution;
        let previous_place = frame.previous_view_projection * vec4<f32>(view_ray(uv), 0.0);
        let previous_uv =
            previous_place.xy / max(previous_place.w, 0.001) * vec2<f32>(0.5, -0.5) + 0.5;
        motion = uv - frame.jitter / frame.resolution - previous_uv;
    }
    var radius = motion * color_size * 0.5 * motion_blur.shutter_share;
    let radius_length = length(radius);
    // A point that was beside the camera can have an infinite motion.
    if !(radius_length < 1000000.0) {
        radius = vec2<f32>(0.0);
    } else {
        radius *= min(1.0, f32(motion_blur.tile_size) / max(radius_length, 0.001));
    }
    return vec4<f32>(radius, min(linear_depth(nearest_depth), SKY_DISTANCE), 0.0);
}

fn longest(first: vec2<f32>, second: vec2<f32>) -> vec2<f32> {
    return select(first, second, dot(second, second) > dot(first, first));
}

@fragment
fn fragment_row_tiles(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let place = vec2<i32>(position.xy);
    let tile_size = i32(motion_blur.tile_size);
    let start = place.x * tile_size;
    let end = min(start + tile_size, i32(textureDimensions(velocity_image).x));
    var largest = vec2<f32>(0.0);
    for (var column = start; column < end; column++) {
        largest = longest(largest, textureLoad(velocity_image, vec2<i32>(column, place.y), 0).xy);
    }
    return vec4<f32>(largest, 0.0, 0.0);
}

@fragment
fn fragment_tiles(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let place = vec2<i32>(position.xy);
    let tile_size = i32(motion_blur.tile_size);
    let start = place.y * tile_size;
    let end = min(start + tile_size, i32(textureDimensions(tile_image).y));
    var largest = vec2<f32>(0.0);
    for (var row = start; row < end; row++) {
        largest = longest(largest, textureLoad(tile_image, vec2<i32>(place.x, row), 0).xy);
    }
    return vec4<f32>(largest, 0.0, 0.0);
}

@fragment
fn fragment_neighbour_tiles(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let tile = vec2<i32>(position.xy);
    let last_tile = vec2<i32>(textureDimensions(tile_image)) - 1;
    var largest = vec2<f32>(0.0);
    for (var row = -1; row <= 1; row++) {
        for (var column = -1; column <= 1; column++) {
            let neighbour = clamp(tile + vec2<i32>(column, row), vec2<i32>(0), last_tile);
            largest = longest(largest, textureLoad(tile_image, neighbour, 0).xy);
        }
    }
    return vec4<f32>(largest, 0.0, 0.0);
}

// How much a surface is in front of another one. The slope of the ground does not count.
fn nearer_share(surface_distance: f32, reference_distance: f32) -> f32 {
    return smoothstep(0.1, 0.3, reference_distance / surface_distance - 1.0);
}

fn farther_share(surface_distance: f32, reference_distance: f32) -> f32 {
    return smoothstep(0.02, 0.1, surface_distance / reference_distance - 1.0);
}

// From -1 to 1, spread evenly. The noise hides the gaps between the steps.
fn step_place(index: i32, step_count: i32, noise: f32) -> f32 {
    return (f32(index) + noise) / f32(step_count) * 2.0 - 1.0;
}

fn is_in_image(pixel: vec2<i32>) -> bool {
    return all(pixel >= vec2<i32>(0)) && all(pixel < vec2<i32>(textureDimensions(color_image)));
}

@fragment
fn fragment_motion_blur(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let sharp_color = textureLoad(color_image, pixel, 0).rgb;
    let widest = textureLoad(tile_image, pixel / i32(motion_blur.tile_size), 0).xy;
    let widest_radius = length(widest);
    if widest_radius < SMALLEST_RADIUS {
        return vec4<f32>(sharp_color, 1.0);
    }
    let own = textureLoad(velocity_image, pixel, 0).xyz;
    let noise = interleaved_gradient_noise(position.xy);

    // The surface of this pixel, and what it uncovers behind it.
    let own_radius = length(own.xy);
    var own_sum = vec4<f32>(sharp_color, 1.0);
    if own_radius >= SMALLEST_RADIUS {
        for (var index = 0; index < OWN_STEP_COUNT; index++) {
            let step_offset = own.xy * step_place(index, OWN_STEP_COUNT, noise);
            let step_pixel = vec2<i32>(floor(position.xy + step_offset));
            if !is_in_image(step_pixel) {
                continue;
            }
            let surface = textureLoad(velocity_image, step_pixel, 0).xyz;
            // Something still at the same distance, such as a wheel on the rail, does not spread.
            let reach = abs(dot(surface.xy, own.xy)) / own_radius;
            let is_reached = select(0.0, 1.0, reach * 1.5 >= length(step_offset));
            let weight = (1.0 - nearer_share(surface.z, own.z))
                * max(farther_share(surface.z, own.z), is_reached);
            own_sum += vec4<f32>(textureLoad(color_image, step_pixel, 0).rgb, 1.0) * weight;
        }
    }
    let own_color = own_sum.rgb / own_sum.a;

    // The nearer surfaces that pass in front of it. The sum of the weights is the share of the time
    // they hide it.
    let direction = widest / widest_radius;
    var covering_sum = vec4<f32>(0.0);
    for (var index = 0; index < COVERING_STEP_COUNT; index++) {
        let step_distance = widest_radius * step_place(index, COVERING_STEP_COUNT, noise);
        let step_pixel = vec2<i32>(floor(position.xy + direction * step_distance));
        if !is_in_image(step_pixel) {
            continue;
        }
        let surface = textureLoad(velocity_image, step_pixel, 0).xyz;
        let reach = abs(dot(surface.xy, direction));
        let front_share = nearer_share(surface.z, own.z);
        if reach < max(abs(step_distance), SMALLEST_RADIUS) || front_share <= 0.0 {
            continue;
        }
        // A slower surface is only met by the steps within its reach, so each of them counts more.
        let weight = front_share * min(widest_radius / reach, LARGEST_COVERING_WEIGHT);
        covering_sum += vec4<f32>(textureLoad(color_image, step_pixel, 0).rgb, 1.0) * weight;
    }
    covering_sum /= f32(COVERING_STEP_COUNT);
    let coverage = min(covering_sum.a, 1.0);
    let covering_color = covering_sum.rgb / max(covering_sum.a, 0.0001);
    return vec4<f32>(mix(own_color, covering_color, coverage), 1.0);
}
