// Fine relief of the models and of the static meshes. A tiling texture is projected on them along the
// axis of the node that they face most, so that they need no texture coordinates of their own. Must
// match model_surfaces.rs. Comes after mesh.wgsl.

// Linear colour, and height from 0 to 1 in the alpha.
@group(3) @binding(2) var surface_colors: texture_2d_array<f32>;
// Normal towards +u and +v from 0 to 1, then the roughness.
@group(3) @binding(3) var surface_details: texture_2d_array<f32>;
@group(3) @binding(4) var surface_sampler: sampler;

// Two projections are mixed where the normal is less than this far from the middle of their axes.
const PROJECTION_BLEND: f32 = 0.12;
const LARGEST_SURFACE_RELIEF: f32 = 2.0;
// Its rows go down each slope, whatever the direction of the roof.
const ROOF_TILES_LAYER: u32 = 18u;

// What the surface changes in a material.
struct SurfaceChange {
    // Rise of the relief per metre, in the world.
    gradient: vec3<f32>,
    color_factor: vec3<f32>,
    roughness_factor: f32,
}

struct SurfaceSample {
    color: vec3<f32>,
    roughness: f32,
    // Rise of the relief per metre, along each axis of the node.
    slope: vec3<f32>,
}

fn largest_axis(values: vec3<f32>) -> u32 {
    if values.x >= values.y && values.x >= values.z {
        return 0u;
    }
    return select(2u, 1u, values.y >= values.z);
}

// On vertical faces, u is level and v goes down, like in an image that is upright.
fn project_along(axis: u32, vector: vec3<f32>) -> vec2<f32> {
    if axis == 0u {
        return vec2<f32>(vector.z, -vector.y);
    }
    if axis == 1u {
        return vector.xz;
    }
    return vec2<f32>(vector.x, -vector.y);
}

// The slope along the two axes of the texture, in the axes of the node.
fn unproject_slope(axis: u32, slope: vec2<f32>) -> vec3<f32> {
    if axis == 0u {
        return vec3<f32>(0.0, -slope.y, slope.x);
    }
    if axis == 1u {
        return vec3<f32>(slope.x, 0.0, slope.y);
    }
    return vec3<f32>(slope.x, -slope.y, 0.0);
}

// The axis of the node, level, that is the nearest to the way down a slope.
fn downhill_axis(normal: vec3<f32>) -> vec2<f32> {
    if abs(normal.x) > abs(normal.z) {
        return vec2<f32>(sign(normal.x), 0.0);
    }
    return vec2<f32>(0.0, select(-1.0, 1.0, normal.z >= 0.0));
}

// Turns around the vertical, by quarters, so that the way down becomes +z.
fn turn_downhill(vector: vec3<f32>, downhill: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(
        vector.x * downhill.y - vector.z * downhill.x,
        vector.y,
        vector.x * downhill.x + vector.z * downhill.y,
    );
}

// The place and its changes from one pixel to the next are in repetitions of the texture.
fn sample_surface(
    layer: u32,
    axis: u32,
    place: vec3<f32>,
    change_x: vec3<f32>,
    change_y: vec3<f32>,
) -> SurfaceSample {
    let uv = project_along(axis, place);
    let uv_change_x = project_along(axis, change_x);
    let uv_change_y = project_along(axis, change_y);
    let color =
        textureSampleGrad(surface_colors, surface_sampler, uv, layer, uv_change_x, uv_change_y);
    let details =
        textureSampleGrad(surface_details, surface_sampler, uv, layer, uv_change_x, uv_change_y);
    // The middle of the 256 values is between two of them.
    let tilt = (details.xy * 255.0 - 128.0) / 127.0;
    let up = sqrt(max(1.0 - dot(tilt, tilt), 0.05));
    return SurfaceSample(color.rgb, details.z, unproject_slope(axis, -tilt / up));
}

// Turns what changes from one pixel to the next into a slope in the world, whatever the transform of the
// node and the direction of the texture, mirrored or not (Mikkelsen, 2010).
struct SurfaceAxes {
    x: vec3<f32>,
    y: vec3<f32>,
}

// `normal` is the outward normal of the mesh. To be called before any branch.
fn surface_axes(fragment: MeshFragment, normal: vec3<f32>) -> SurfaceAxes {
    let change_x = dpdx(fragment.camera_relative_position);
    let change_y = dpdy(fragment.camera_relative_position);
    let across_x = cross(change_y, normal);
    let across_y = cross(normal, change_x);
    let signed_area = dot(change_x, across_x);
    let scale = sign(signed_area) / max(abs(signed_area), 1e-14);
    return SurfaceAxes(across_x * scale, across_y * scale);
}

// Of a value along the surface, per metre. The changes are those from one pixel to the next.
fn gradient_of(axes: SurfaceAxes, change_x: f32, change_y: f32) -> vec3<f32> {
    return axes.x * change_x + axes.y * change_y;
}

// To be called before any branch. The smallest level of a
// texture is its average, and holds in its roughness the relief that can no longer be seen: from far
// away, the material is exactly the one of the model.
fn apply_surface(fragment: MeshFragment, axes: SurfaceAxes) -> SurfaceChange {
    var place = fragment.surface_position;
    var place_change_x = dpdx(place);
    var place_change_y = dpdy(place);

    let plain = SurfaceChange(vec3<f32>(0.0), vec3<f32>(1.0), 1.0);
    let layer_number = fragment.surface.x & 0xffu;
    if layer_number == 0u {
        return plain;
    }
    let layer = layer_number - 1u;
    var surface_normal = normalize(fragment.surface_normal);
    if layer == ROOF_TILES_LAYER {
        let downhill = downhill_axis(surface_normal);
        place = turn_downhill(place, downhill);
        place_change_x = turn_downhill(place_change_x, downhill);
        place_change_y = turn_downhill(place_change_y, downhill);
        surface_normal = turn_downhill(surface_normal, downhill);
    }
    let repetitions_per_metre = bitcast<f32>(fragment.surface.y);
    let change_x = place_change_x * repetitions_per_metre * frame.resolution_share;
    let change_y = place_change_y * repetitions_per_metre * frame.resolution_share;
    // The whole texture is in one pixel.
    if min(dot(change_x, change_x), dot(change_y, change_y)) > 1.0 {
        return plain;
    }

    place *= repetitions_per_metre;
    let facing = abs(surface_normal);
    let axis = largest_axis(facing);
    var other_facings = facing;
    other_facings[axis] = -1.0;
    let second_axis = largest_axis(other_facings);
    var sample = sample_surface(layer, axis, place, change_x, change_y);
    let second_share =
        0.5 - 0.5 * smoothstep(0.0, PROJECTION_BLEND, facing[axis] - facing[second_axis]);
    if second_share > 0.0 {
        let second = sample_surface(layer, second_axis, place, change_x, change_y);
        sample = SurfaceSample(
            mix(sample.color, second.color, second_share),
            mix(sample.roughness, second.roughness, second_share),
            mix(sample.slope, second.slope, second_share),
        );
    }

    let middle = vec2<f32>(0.5);
    let average_color = textureSampleLevel(surface_colors, surface_sampler, middle, layer, 16.0).rgb;
    let average_roughness =
        textureSampleLevel(surface_details, surface_sampler, middle, layer, 16.0).z;
    let strengths = unpack2x16unorm(fragment.surface.z);

    let slope = sample.slope * strengths.x * LARGEST_SURFACE_RELIEF;
    return SurfaceChange(
        gradient_of(axes, dot(slope, place_change_x), dot(slope, place_change_y)),
        mix(vec3<f32>(1.0), sample.color / max(average_color, vec3<f32>(0.001)), strengths.y),
        sample.roughness / max(average_roughness, 0.001),
    );
}
