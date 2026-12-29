// Temporal anti-aliasing: each image is shifted by a fraction of a pixel, and the average of the
// last ones is kept. The average can have more pixels than the images: then each of its pixels mostly
// counts the samples that fall inside it. When the sizes are the same, all of them do.

struct TemporalUniforms {
    // Share of the new image in the result.
    current_weight: f32,
    // Brings the old colours to the exposure of the new image.
    history_scale: f32,
    // Pixels of the image shown.
    output_size: vec2<f32>,
}

struct TemporalOutput {
    @location(0) color: vec4<f32>,
    // The same, kept for the next image while the next passes change the colour. Its alpha is the
    // average of the squared luma, which tells how much this pixel usually changes.
    @location(1) history: vec4<f32>,
    // For bloom: the average of the light itself. That of the compressed colours is steady to look
    // at, but a lamp of a few pixels goes from 20 to 10000 when one more image contains it, and its
    // halo would flash.
    @location(2) light: vec4<f32>,
}

@group(1) @binding(0) var color_image: texture_2d<f32>;
@group(1) @binding(1) var depth_image: texture_depth_2d;
@group(1) @binding(2) var motion_image: texture_2d<f32>;
@group(1) @binding(3) var history_color_image: texture_2d<f32>;
@group(1) @binding(4) var history_depth_image: texture_depth_2d;
@group(1) @binding(5) var history_sampler: sampler;
@group(1) @binding(6) var<uniform> temporal: TemporalUniforms;
@group(1) @binding(7) var history_light_image: texture_2d<f32>;

// Old colours are pulled within this many standard deviations of the new ones around them.
const CLIPPING_DEVIATIONS: f32 = 1.25;
// How fast a sample counts less, by the square of its distance to the pixel, in pixels shown.
const SAMPLE_FALLOFF: f32 = 16.0;
// How much further the usual changes of the pixel let them go, for luma then chroma.
const USUAL_CHANGE_SHARES = vec3<f32>(2.0, 0.5, 0.5);
// Exposed light. A white wall in the sun is about 1.
const LEAST_GLARE: f32 = 1.5;

// Averages are taken on compressed values, otherwise a single very bright pixel would flicker.
fn compress(color: vec3<f32>) -> vec3<f32> {
    return color / (1.0 + max(color.r, max(color.g, color.b)));
}

fn expand(color: vec3<f32>) -> vec3<f32> {
    return color / max(1.0 - max(color.r, max(color.g, color.b)), 0.00001);
}

fn temporal_output(
    compressed_color: vec3<f32>,
    squared_luma: f32,
    light: vec3<f32>,
) -> TemporalOutput {
    let color = expand(compressed_color);
    return TemporalOutput(
        vec4<f32>(color, 1.0),
        vec4<f32>(color, squared_luma),
        vec4<f32>(light, 1.0),
    );
}

fn to_luma_chroma(color: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(color, vec3<f32>(0.25, 0.5, 0.25)),
        dot(color, vec3<f32>(0.5, 0.0, -0.5)),
        dot(color, vec3<f32>(-0.25, 0.5, -0.25)),
    );
}

fn from_luma_chroma(color: vec3<f32>) -> vec3<f32> {
    let green_removed = color.x - color.z;
    return vec3<f32>(green_removed + color.y, color.x + color.z, green_removed - color.y);
}

// Catmull-Rom: sharper than a bilinear read, which would blur the history a little more each frame.
// The 16 weights are gathered in 9 bilinear reads, and the 4 small corners are left out.
fn sharp_history(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(history_color_image));
    let position = uv * size;
    let center = floor(position - 0.5) + 0.5;
    let f = position - center;
    let weight_0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let weight_1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let weight_2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let weight_3 = f * f * (-0.5 + 0.5 * f);
    let middle_weight = weight_1 + weight_2;
    let before = (center - 1.0) / size;
    let middle = (center + weight_2 / middle_weight) / size;
    let after = (center + 2.0) / size;

    let sum = history_at(vec2<f32>(middle.x, middle.y), middle_weight.x * middle_weight.y)
        + history_at(vec2<f32>(before.x, middle.y), weight_0.x * middle_weight.y)
        + history_at(vec2<f32>(after.x, middle.y), weight_3.x * middle_weight.y)
        + history_at(vec2<f32>(middle.x, before.y), middle_weight.x * weight_0.y)
        + history_at(vec2<f32>(middle.x, after.y), middle_weight.x * weight_3.y);
    return max(sum.rgb / sum.a, vec3<f32>(0.0));
}

fn history_at(uv: vec2<f32>, weight: f32) -> vec4<f32> {
    let color = textureSampleLevel(history_color_image, history_sampler, uv, 0.0).rgb;
    return vec4<f32>(compress(color * temporal.history_scale), 1.0) * weight;
}

// Distances seen around a place of the previous image: the farthest of the 4 nearest pixels, since
// the jitter moves the edges, then the nearest one among all those `sharp_history` reads.
fn previous_distances(history_uv: vec2<f32>) -> vec2<f32> {
    let size = vec2<i32>(textureDimensions(history_depth_image));
    let corner = vec2<i32>(floor(history_uv * vec2<f32>(size) - 0.5));
    var farthest_depth = 1.0;
    var nearest_depth = 0.0;
    for (var row = -1; row <= 2; row++) {
        for (var column = -1; column <= 2; column++) {
            let pixel = clamp(corner + vec2<i32>(column, row), vec2<i32>(0), size - 1);
            let depth = textureLoad(history_depth_image, pixel, 0);
            nearest_depth = max(nearest_depth, depth);
            if (row == 0 || row == 1) && (column == 0 || column == 1) {
                farthest_depth = min(farthest_depth, depth);
            }
        }
    }
    return vec2<f32>(linear_depth(farthest_depth), linear_depth(nearest_depth));
}

fn place_at(pixel: vec2<i32>) -> vec3<f32> {
    let clamped = clamp(pixel, vec2<i32>(0), vec2<i32>(frame.resolution) - 1);
    let uv = (vec2<f32>(clamped) + 0.5) / frame.resolution;
    return camera_relative_position(uv, max(textureLoad(depth_image, clamped, 0), 0.0000001));
}

// Length of surface seen through one pixel, in metres. Across an edge, the nearer side counts.
fn surface_per_pixel(pixel: vec2<i32>) -> f32 {
    let center = place_at(pixel);
    var largest = 0.0;
    for (var axis = 0; axis < 2; axis++) {
        let step = vec2<i32>(1 - axis, axis);
        largest = max(largest, min(
            distance(center, place_at(pixel + step)),
            distance(center, place_at(pixel - step)),
        ));
    }
    return largest;
}

// `offset` goes from the middle of the pixel shown to the sample, in pixels shown.
fn sample_weight(offset: vec2<f32>) -> f32 {
    let outside = max(abs(offset) - 0.5, vec2<f32>(0.0));
    return exp(-SAMPLE_FALLOFF * dot(outside, outside));
}

@fragment
fn fragment_temporal(@builtin(position) position: vec4<f32>) -> TemporalOutput {
    let place_in_drawn = drawn_position(position.xy / temporal.output_size);
    let last_pixel = vec2<i32>(frame.resolution) - 1;
    let pixel = clamp(vec2<i32>(floor(place_in_drawn)), vec2<i32>(0), last_pixel);

    var sum = vec3<f32>(0.0);
    var sum_of_squares = vec3<f32>(0.0);
    var nearest_depth = 0.0;
    var nearest_pixel = pixel;
    for (var row = -1; row <= 1; row++) {
        for (var column = -1; column <= 1; column++) {
            let neighbour = clamp(pixel + vec2<i32>(column, row), vec2<i32>(0), last_pixel);
            let color =
                to_luma_chroma(compress(textureLoad(color_image, neighbour, 0).rgb));
            sum += color;
            sum_of_squares += color * color;
            // The edge of a moving object moves with the object, not with the background.
            let depth = textureLoad(depth_image, neighbour, 0);
            if depth > nearest_depth {
                nearest_depth = depth;
                nearest_pixel = neighbour;
            }
        }
    }
    let current_light = textureLoad(color_image, pixel, 0).rgb;
    let current = to_luma_chroma(compress(current_light));
    // Where there is no past yet, the drawn pixels must not show as large squares.
    var first_color = current;
    if any(temporal.output_size != frame.resolution) {
        let first_uv = place_in_drawn / frame.resolution;
        let smooth_color = textureSampleLevel(color_image, history_sampler, first_uv, 0.0).rgb;
        first_color = to_luma_chroma(compress(smooth_color));
    }

    let nearest_uv = (vec2<f32>(nearest_pixel) + 0.5) / frame.resolution;
    var place = vec4<f32>(camera_relative_position(nearest_uv, nearest_depth), 1.0);
    if nearest_depth <= 0.0 {
        place = vec4<f32>(view_ray(nearest_uv), 0.0);
    }
    let previous_place = frame.previous_view_projection * place;
    var motion = textureLoad(motion_image, nearest_pixel, 0).xy;
    var expected_distance = previous_place.w;
    if nearest_depth <= 0.0 {
        // Nothing wrote the motion of the sky.
        let previous_uv = previous_place.xy / previous_place.w * vec2<f32>(0.5, -0.5) + 0.5;
        motion = nearest_uv - frame.jitter / frame.resolution - previous_uv;
        expected_distance = linear_depth(0.0);
    }

    let history_uv = position.xy / temporal.output_size - motion;
    if temporal.current_weight >= 1.0
        || previous_place.w <= 0.0
        || any(history_uv < vec2<f32>(0.0))
        || any(history_uv > vec2<f32>(1.0))
    {
        return temporal_output(
            from_luma_chroma(first_color),
            first_color.x * first_color.x,
            current_light,
        );
    }
    // Nearer than this, something else was in front in the previous image.
    let nearer_limit = expected_distance * 0.9 - 0.3;
    let old_distances = previous_distances(history_uv);
    let mean = sum / 9.0;
    if old_distances.x < nearer_limit {
        // Just uncovered: a single sample is grainy, so the pixels around help until there is a past.
        let first = mix(first_color, mean, 0.6);
        return temporal_output(
            max(from_luma_chroma(first), vec3<f32>(0.0)),
            first.x * first.x,
            current_light,
        );
    }

    let deviation = sqrt(max(sum_of_squares / 9.0 - mean * mean, vec3<f32>(0.0)));
    let old_color = to_luma_chroma(sharp_history(history_uv));
    // Details thinner than a pixel, such as distant sleepers, appear in one image and not in the
    // next. The pixels around do not show it, only the past does.
    var squared_luma = textureSampleLevel(history_color_image, history_sampler, history_uv, 0.0).a;
    if old_distances.y < nearer_limit {
        // A thin object, such as a mast, has just left: its passage is not a usual change, and would
        // leave a trail.
        squared_luma = 0.0;
    }
    // Near the camera nothing is that thin: a change there is a moving shadow, which must not trail.
    // Except lamps and glints, brighter than what a shadow usually crosses.
    let old_light = temporal.history_scale
        * textureSampleLevel(history_light_image, history_sampler, history_uv, 0.0).rgb;
    let glare = smoothstep(
        LEAST_GLARE,
        LEAST_GLARE * 2.0,
        max(old_light.r, max(old_light.g, old_light.b)),
    );
    let usual_change = sqrt(max(squared_luma - old_color.x * old_color.x, 0.0))
        * max(smoothstep(0.04, 0.12, surface_per_pixel(pixel)), glare);
    let largest_offset =
        max(deviation * CLIPPING_DEVIATIONS + usual_change * USUAL_CHANGE_SHARES, vec3<f32>(0.0001));
    let offset = old_color - mean;
    let excess = abs(offset) / largest_offset;
    let history = mean + offset / max(max(excess.x, max(excess.y, excess.z)), 1.0);

    let sample_offset =
        (vec2<f32>(pixel) + 0.5 - place_in_drawn) / frame.resolution * temporal.output_size;
    let current_weight = temporal.current_weight * sample_weight(sample_offset);
    let result = mix(history, current, current_weight);
    squared_luma = max(squared_luma, history.x * history.x);
    return temporal_output(
        max(from_luma_chroma(result), vec3<f32>(0.0)),
        mix(squared_luma, current.x * current.x, current_weight),
        mix(old_light, current_light, current_weight),
    );
}

// For screenshots: nothing moves between the images, so their plain average is exact.
@fragment
fn fragment_accumulation(@builtin(position) position: vec4<f32>) -> TemporalOutput {
    let pixel = vec2<i32>(position.xy);
    let current_light = textureLoad(color_image, pixel, 0).rgb;
    let old_light = textureLoad(history_light_image, pixel, 0).rgb;
    let history = compress(textureLoad(history_color_image, pixel, 0).rgb);
    return temporal_output(
        mix(history, compress(current_light), temporal.current_weight),
        0.0,
        mix(old_light, current_light, temporal.current_weight),
    );
}
