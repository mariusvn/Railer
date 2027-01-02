// Shadows of the sun, for the shaders that light surfaces. Needs weather_model.wgsl. Must match
// shadows.rs.

// CASCADE_COUNT and SHADOW_MAP_SIZE come from the quality level.
const MOST_CASCADES: u32 = 4u;
// Share of a cascade, from its edges, over which it turns into the next one.
const CASCADE_BLEND: f32 = 0.1;
// Room for the filter at the edges.
const CASCADE_LIMIT: f32 = 1.0 - 8.0 / SHADOW_MAP_SIZE;
// A texel can be compared with a point one texel away in both directions, or 1.41 texels.
const NORMAL_OFFSET_TEXELS: f32 = 1.5;
const FIXED_OFFSET_METRES: f32 = 0.003;
// Limits the correction for surfaces almost parallel to the sunlight, where it goes to infinity.
const STEEPEST_SLOPE: f32 = 10.0;

struct ShadowCascade {
    // From positions relative to the camera to texture coordinates and depth.
    to_shadow: mat4x4<f32>,
    // Axes of the texture in the world, x right and y up, and the direction to the sun.
    right: vec3<f32>,
    size_metres: f32,
    up: vec3<f32>,
    depth_metres: f32,
    direction_to_sun: vec3<f32>,
    padding: f32,
}

struct ShadowUniforms {
    cascades: array<ShadowCascade, MOST_CASCADES>,
    is_enabled: u32,
    padding_0: u32,
    padding_1: u32,
    padding_2: u32,
}

@group(2) @binding(0) var<uniform> shadows: ShadowUniforms;
@group(2) @binding(1) var shadow_map: texture_depth_2d_array;
@group(2) @binding(2) var shadow_sampler: sampler_comparison;

fn compare_shadow_depth(
    cascade_index: u32,
    center: vec3<f32>,
    depth_slope: vec2<f32>,
    offset_texels: vec2<f32>,
) -> f32 {
    let offset = offset_texels / SHADOW_MAP_SIZE;
    // Follows the surface, so that it does not shadow itself however wide the filter is.
    let depth = center.z + dot(depth_slope, offset);
    return textureSampleCompareLevel(
        shadow_map,
        shadow_sampler,
        center.xy + offset,
        cascade_index,
        depth,
    );
}

// Share of light. The filter is a tent of 5 by 5 texels made of 9 bilinear comparisons, after
// Castano, "Shadow Mapping Summary", 2013. It has no noise, and does not depend on temporal
// anti-aliasing.
fn filter_shadow(cascade_index: u32, position: vec3<f32>, depth_slope: vec2<f32>) -> f32 {
    let texel_position = position.xy * SHADOW_MAP_SIZE;
    let corner = floor(texel_position + 0.5);
    let fraction = texel_position + 0.5 - corner;
    let first_weight = 4.0 - 3.0 * fraction;
    let last_weight = 1.0 + 3.0 * fraction;
    var weights = array<vec2<f32>, 3>(first_weight, vec2<f32>(7.0), last_weight);
    var offsets = array<vec2<f32>, 3>(
        (3.0 - 2.0 * fraction) / first_weight - 2.0 - fraction,
        (3.0 + fraction) / 7.0 - fraction,
        fraction / last_weight + 2.0 - fraction,
    );
    var light = 0.0;
    for (var row = 0u; row < 3u; row++) {
        for (var column = 0u; column < 3u; column++) {
            let offset = vec2<f32>(offsets[column].x, offsets[row].y);
            light += weights[column].x * weights[row].y
                * compare_shadow_depth(cascade_index, position, depth_slope, offset);
        }
    }
    return light / 144.0;
}

// Share of the sun that reaches a surface, from 0 to 1. The contact shadows are not included: they
// only belong to the opaque surface seen in a pixel, so the lighting pass applies them.
fn sun_visibility(
    camera_relative_position: vec3<f32>,
    normal: vec3<f32>,
    pixel: vec2<u32>,
) -> f32 {
    return cascade_visibility(camera_relative_position, normal)
        * weather_sun_share(camera_relative_position);
}

fn cascade_visibility(camera_relative_position: vec3<f32>, normal: vec3<f32>) -> f32 {
    if shadows.is_enabled == 0u {
        return 1.0;
    }

    var light = 0.0;
    var remaining_weight = 1.0;
    var last_covering = CASCADE_COUNT;
    for (var index = 0u; index < CASCADE_COUNT; index++) {
        // The first cascade that holds the point is the most detailed one, whatever its distance: a
        // distant cascade can be one image late after a quick turn.
        let normal_to_sun = dot(normal, shadows.cascades[index].direction_to_sun);
        if normal_to_sun <= 0.0 {
            return 0.0;
        }
        let size_metres = shadows.cascades[index].size_metres;
        let normal_offset = FIXED_OFFSET_METRES + NORMAL_OFFSET_TEXELS * size_metres / SHADOW_MAP_SIZE
            * sqrt(saturate(1.0 - normal_to_sun * normal_to_sun));
        let shadow_position = (shadows.cascades[index].to_shadow
            * vec4<f32>(camera_relative_position + normal * normal_offset, 1.0)).xyz;
        let distance_to_center = abs(shadow_position.xy - 0.5) * 2.0;
        let edge = max(distance_to_center.x, distance_to_center.y);
        if edge >= CASCADE_LIMIT || shadow_position.z <= 0.0 {
            continue;
        }

        let slope = vec2<f32>(
            -dot(normal, shadows.cascades[index].right),
            dot(normal, shadows.cascades[index].up),
        ) / max(normal_to_sun, 0.001);
        let depth_slope = clamp(slope, vec2<f32>(-STEEPEST_SLOPE), vec2<f32>(STEEPEST_SLOPE))
            * size_metres / shadows.cascades[index].depth_metres;
        let weight = remaining_weight * saturate((CASCADE_LIMIT - edge) / CASCADE_BLEND);
        light += weight * filter_shadow(index, shadow_position, depth_slope);
        remaining_weight -= weight;
        last_covering = index;
        if remaining_weight < 0.01 {
            break;
        }
    }
    // The edge of a cascade on the side of the camera: the next one is farther and does not hold this
    // point, which would look lit. It happens with a narrow field of view.
    if last_covering + 1u < CASCADE_COUNT && remaining_weight < 1.0 {
        return light / (1.0 - remaining_weight);
    }
    // Nothing casts a shadow beyond the last cascade.
    return light + remaining_weight;
}
