// Trees, shrubs and other plants: models near the camera, and impostors farther, which are images of
// the plant seen from 64 directions. Must match vegetation_drawer.rs, vegetation/placement.rs and
// assets/plants/impostors.py.
//
// To be used after common.wgsl, geometry_buffer.wgsl, detail_focus.wgsl and vegetation_air.wgsl.

const TILE_SIZE: f32 = 1000.0;
const HEIGHT_STEPS: f32 = 64.0;
// Along one side of the images of an impostor.
const VIEWS_PER_SIDE: f32 = 8.0;
// Where the bark ends in the textures of the leaves.
const BARK_EDGE: f32 = 0.25;
const OPACITY_LIMIT: f32 = 0.5;
const LEAF_ROUGHNESS: f32 = 0.85;
// Share of the sunlight on the back of the leaves that goes through them.
const LEAF_TRANSMISSION: f32 = 0.4;
// Per metre from the outside of the crown: how fast the leaves hide the sky from one another.
const CROWN_DENSITY: f32 = 0.35;
const DEEPEST_CROWN_SHADE: f32 = 0.5;
// Each level of detail takes the place of the previous one over this last share of its range.
const FADE_SHARE: f32 = 0.2;
// Of the leaves in winter, near the camera, then of their images, where the rest stands for the twigs.
const FALLEN_SHARE: f32 = 0.985;
const FALLEN_IMAGE_SHARE: f32 = 0.7;
// In the shadow of a plant, from its middle to its side.
const FALLEN_SPOTS: f32 = 40.0;
// Metres between a leaf and the shadow it casts on its own plant.
const SHADOW_DEPTH_OFFSET: f32 = 0.35;

struct Variant {
    center_height: f32,
    frame_radius: f32,
    crown_radius: f32,
    // Metres that the top moves in a strong wind.
    flexibility: f32,
    // Metres to which each level of detail is drawn: detailed, light, impostor.
    ranges: vec3<f32>,
    leaves_layer: u32,
    // Place of its images in the textures.
    impostor_corner: vec2<f32>,
    impostor_size: f32,
    impostor_layer: u32,
    // Metres from the foot to the middle of the leaves, then half of their height and of their width.
    leaves_middle: f32,
    leaves_half_height: f32,
    leaves_radius: f32,
    // Changes the colours of its textures.
    brightness: f32,
    // 1 for a plant that loses its leaves.
    deciduous: f32,
    padding_1: f32,
    padding_2: f32,
    padding_3: f32,
}

// Shares its place with `frame`, which the shadow maps do not use.
@group(0) @binding(0) var<uniform> plant_shadow_projection: mat4x4<f32>;
@group(1) @binding(2) var<storage, read> variants: array<Variant>;
@group(1) @binding(3) var leaves_texture: texture_2d_array<f32>;
@group(1) @binding(4) var impostor_color: texture_2d_array<f32>;
@group(1) @binding(5) var impostor_relief: texture_2d_array<f32>;
@group(1) @binding(6) var plant_sampler: sampler;

struct Plant {
    // Of its foot, relative to the camera.
    position: vec3<f32>,
    // Cosine and sine of its heading.
    turn: vec2<f32>,
    scale: f32,
    rank: f32,
    // From 0 to 1.
    tint: f32,
    variant: u32,
}

fn unpack_plant(instance: vec4<u32>) -> Plant {
    let steps = vec2<f32>(f32(instance.x & 0xffffu), f32(instance.x >> 16u));
    let horizontal = (steps + 0.5) / 65536.0 * TILE_SIZE;
    let height = f32(instance.y & 0xffffu) / HEIGHT_STEPS;
    let heading = f32(instance.z & 0xffu) / 256.0 * FULL_TURN;

    var plant: Plant;
    plant.position = origins[instance.w].xyz + vec3<f32>(horizontal.x, height, horizontal.y);
    plant.turn = vec2<f32>(cos(heading), sin(heading));
    plant.scale = 0.5 + f32((instance.z >> 8u) & 0xffu) / 255.0;
    plant.rank = f32(instance.y >> 24u) / 255.0;
    plant.tint = f32((instance.z >> 16u) & 0xffu) / 255.0;
    plant.variant = (instance.y >> 16u) & 0xffu;
    return plant;
}

// From the axes of the plant to those of the world.
fn turned(vector: vec3<f32>, turn: vec2<f32>) -> vec3<f32> {
    return vec3<f32>(
        vector.x * turn.x + vector.z * turn.y,
        vector.y,
        vector.z * turn.x - vector.x * turn.y,
    );
}

fn turned_back(vector: vec3<f32>, turn: vec2<f32>) -> vec3<f32> {
    return turned(vector, vec2<f32>(turn.x, -turn.y));
}

// How far the light model replaced the detailed one, then the impostor the light model, and how much
// of the plant is left. Same as `Fades` in vegetation_drawer.rs.
fn plant_fades(plant: Plant, ranges: vec3<f32>) -> vec3<f32> {
    let metres = length(plant.position);
    let model_metres =
        detail_distance(plant.position, vegetation.detail_metric) * vegetation.model_zoom;
    let replaced = saturate((model_metres / ranges.xy - (1.0 - FADE_SHARE)) / FADE_SHARE);
    let wanted_share = saturate(2.2 * (1.0 - metres * vegetation.visibility_zoom / ranges.z));
    let kept = saturate((wanted_share * 1.125 - plant.rank) * 8.0);
    return vec3<f32>(replaced, kept);
}

fn tint_color(tint: f32) -> vec3<f32> {
    let change = tint * 2.0 - 1.0;
    return vec3<f32>(1.0 + 0.16 * change, 1.0 + 0.1 * change, 1.0 - 0.05 * change);
}

// From 0 to 2, as in `vegetation.meadow`, for one plant: they do not all turn on the same day.
fn leaf_fall(plant: Plant, variant: Variant) -> f32 {
    let season = vegetation.meadow.w;
    let own_day = 0.35 * (plant.tint - 0.5) * saturate(season) * saturate(2.0 - season);
    return max(season + own_day, 0.0) * variant.deciduous;
}

// How much a colour is that of a leaf and not of the bark.
fn leaf_share(color: vec3<f32>) -> f32 {
    return saturate(5.0 * (color.g - max(color.r, color.b)) / max(color.g, 0.001));
}

fn season_color(color: vec3<f32>, tint: f32, fall: f32) -> vec3<f32> {
    let light = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    let golden = light * mix(vec3<f32>(2.3, 1.35, 0.2), vec3<f32>(2.2, 1.05, 0.28), tint);
    let dead = light * vec3<f32>(1.35, 0.95, 0.65);
    let turned_color = mix(golden, dead, saturate(fall - 1.0));
    return mix(color, turned_color, saturate(fall) * leaf_share(color));
}

// Movement of the trunk at a height given as a share of that of the plant.
fn trunk_sway(plant: Plant, flexibility: f32, height_share: f32, push: vec2<f32>, time: f32) -> vec2<f32> {
    let phase = plant.tint * FULL_TURN;
    let rocking = 0.75 + 0.25 * sin(time * 1.5 + phase) + 0.1 * sin(time * 3.25 + phase * 2.0);
    return push * rocking * flexibility * plant.scale * height_share * height_share;
}

// How much darker the light of the sky is among the leaves than outside of them. `offset` goes from the
// middle of the leaves, in metres for a scale of 1. The models and the impostors must use the same
// shade, or plants would change when one takes the place of the other.
fn crown_shade(offset: vec3<f32>, half_height: f32, radius: f32) -> f32 {
    let place = vec2<f32>(length(offset.xz) / radius, offset.y / half_height);
    let depth = saturate(1.0 - length(place)) * min(radius, half_height);
    return min(1.0 - exp(-CROWN_DENSITY * depth), DEEPEST_CROWN_SHADE);
}

struct PlantVertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) texture_coordinates: vec2<f32>,
    // Sway of the branch, flutter of the leaf, phase, and occlusion of the foliage.
    @location(3) movement: vec4<f32>,
}

// `offset` goes from the foot of the plant to the vertex, in the axes of the world.
fn vertex_sway(
    plant: Plant,
    variant: Variant,
    offset: vec3<f32>,
    normal: vec3<f32>,
    movement: vec4<f32>,
    push: vec2<f32>,
    time: f32,
) -> vec3<f32> {
    let height = 2.0 * variant.center_height * plant.scale;
    let trunk = trunk_sway(plant, variant.flexibility, max(offset.y, 0.0) / height, push, time);
    // Smooth in space, so that the leaves stay on their branch.
    let wave = dot(offset, vec3<f32>(1.1, 0.7, 0.9)) + plant.tint * FULL_TURN;
    let strength = length(push);
    let branch = strength * movement.x * variant.flexibility * 0.3
        * vec3<f32>(sin(time * 2.25 + wave), 0.5 * sin(time * 2.875 + wave * 1.3), cos(time * 2.0 + wave));
    let leaf = normal * (strength * movement.y * 0.025
        * sin(time * 8.5 + movement.z * FULL_TURN + wave * 3.0));
    return vec3<f32>(trunk.x, 0.0, trunk.y) + branch + leaf;
}

struct PlantFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) texture_coordinates: vec2<f32>,
    // x, y and w clip coordinates.
    @location(2) previous_position: vec3<f32>,
    // Occlusion of the foliage with the brightness of the species, then shade of the crown.
    @location(3) occlusion_and_shade: vec2<f32>,
    @location(4) @interpolate(flat) tint: f32,
    // Kept where the noise is between these two values.
    @location(5) @interpolate(flat) kept: vec2<f32>,
    @location(6) @interpolate(flat) layer: u32,
    // Different on each piece, so that those behind fill the gaps of those in front.
    @location(7) @interpolate(flat) noise_shift: f32,
    @location(8) @interpolate(flat) fall: f32,
}

fn place_plant_vertex(vertex: PlantVertex, index: u32, instance: vec4<u32>, is_light: bool) -> PlantFragment {
    let plant = unpack_plant(instance);
    let variant = variants[plant.variant];
    let fades = plant_fades(plant, variant.ranges);
    let offset = turned(vertex.position, plant.turn) * plant.scale;
    let normal = turned(vertex.normal, plant.turn);
    let push = air_push(plant.position, 0.0, vegetation.gust_travel);
    let previous_push =
        air_push(plant.position, vegetation.elapsed, vegetation.previous_gust_travel);
    let sway = vertex_sway(plant, variant, offset, normal, vertex.movement, push, vegetation.time);
    let previous_sway = vertex_sway(
        plant,
        variant,
        offset,
        normal,
        vertex.movement,
        previous_push,
        vegetation.time - vegetation.elapsed,
    );
    let steady_position = plant.position + offset;

    var fragment: PlantFragment;
    fragment.position = frame.jittered_view_projection * vec4<f32>(steady_position + sway, 1.0);
    fragment.normal = normal;
    fragment.texture_coordinates = vertex.texture_coordinates;
    fragment.previous_position =
        (frame.previous_view_projection * vec4<f32>(steady_position + previous_sway, 1.0)).xyw;
    let from_leaves_middle = vertex.position - vec3<f32>(0.0, variant.leaves_middle, 0.0);
    fragment.occlusion_and_shade = vec2<f32>(
        vertex.movement.w * variant.brightness,
        crown_shade(from_leaves_middle, variant.leaves_half_height, variant.leaves_radius),
    );
    fragment.tint = plant.tint;
    fragment.kept = select(vec2<f32>(fades.x, 1.0), vec2<f32>(fades.y, fades.x), is_light);
    fragment.layer = variant.leaves_layer;
    fragment.noise_shift = fract(f32(index % 4096u) * 0.61803399 + plant.tint);
    fragment.fall = leaf_fall(plant, variant);
    return fragment;
}

@vertex
fn vertex_detailed_plant(
    vertex: PlantVertex,
    @builtin(vertex_index) index: u32,
    @location(4) instance: vec4<u32>,
) -> PlantFragment {
    return place_plant_vertex(vertex, index, instance, false);
}

@vertex
fn vertex_light_plant(
    vertex: PlantVertex,
    @builtin(vertex_index) index: u32,
    @location(4) instance: vec4<u32>,
) -> PlantFragment {
    return place_plant_vertex(vertex, index, instance, true);
}

@fragment
fn fragment_plant(fragment: PlantFragment) -> GeometryOutput {
    let surface = textureSampleBias(
        leaves_texture,
        plant_sampler,
        fragment.texture_coordinates,
        fragment.layer,
        texture_level_bias(),
    );
    let noise = interleaved_gradient_noise(fragment.position.xy);
    // From far away a texel holds several needles and the gaps between them: a fixed limit would
    // turn them into one flat patch.
    let texels = fwidth(fragment.texture_coordinates)
        * vec2<f32>(textureDimensions(leaves_texture)) * frame.resolution_share;
    let limit = mix(
        OPACITY_LIMIT,
        fract(noise + fragment.noise_shift),
        saturate(max(texels.x, texels.y) - 1.0),
    );
    if surface.a <= limit || noise < fragment.kept.x || noise >= fragment.kept.y {
        discard;
    }
    let is_leaf = fragment.texture_coordinates.x > BARK_EDGE;
    // Whole pieces of the foliage fall, and a few stay all winter.
    if is_leaf && fragment.noise_shift < (fragment.fall - 1.0) * FALLEN_SHARE {
        discard;
    }
    // The normals are those of the crown, not of the flat pieces that hold the leaves. They must not
    // be turned towards the camera: half of the pieces would be lit from the wrong side.
    var output: GeometryOutput;
    output.base_color = vec4<f32>(
        season_color(surface.rgb, fragment.tint, fragment.fall) * fragment.occlusion_and_shade.x
            * tint_color(fragment.tint),
        select(0.0, LEAF_TRANSMISSION, is_leaf),
    );
    output.normal = encode_normal(normalize(fragment.normal));
    output.material =
        vec4<f32>(LEAF_ROUGHNESS, select(0.0, fragment.occlusion_and_shade.y, is_leaf), 0.0, 0.0);
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}

// The three views around a direction, and what is needed to find a point of the plant in them.
struct ImpostorViews {
    // Column and row of each view.
    first: vec2<f32>,
    second: vec2<f32>,
    third: vec2<f32>,
    weights: vec3<f32>,
}

// Right, up and towards the viewer, in the axes of the plant.
fn view_axes(view: vec2<f32>) -> mat3x3<f32> {
    let place = view / (VIEWS_PER_SIDE - 1.0) * 2.0 - 1.0;
    let horizontal = vec2<f32>(place.x + place.y, place.x - place.y) * 0.5;
    let direction = normalize(
        vec3<f32>(horizontal.x, 1.0 - abs(horizontal.x) - abs(horizontal.y), horizontal.y),
    );
    let right = normalize(vec3<f32>(direction.z, 0.0, -direction.x));
    return mat3x3<f32>(right, cross(direction, right), direction);
}

// `direction` goes from the plant to the viewer.
fn choose_views(direction: vec3<f32>) -> ImpostorViews {
    // There is no view from below the horizon.
    let above = vec3<f32>(direction.x, max(direction.y, 0.0), direction.z);
    let flattened = above / max(abs(above.x) + above.y + abs(above.z), 0.0001);
    let place = vec2<f32>(flattened.x + flattened.z, flattened.x - flattened.z) * 0.5 + 0.5;
    let grid_place = saturate(place) * (VIEWS_PER_SIDE - 1.0);
    let corner = min(floor(grid_place), vec2<f32>(VIEWS_PER_SIDE - 2.0));
    let progress = grid_place - corner;
    let is_right = progress.x > progress.y;

    var views: ImpostorViews;
    views.first = corner;
    views.second = corner + select(vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), is_right);
    views.third = corner + 1.0;
    let larger = max(progress.x, progress.y);
    let smaller = min(progress.x, progress.y);
    views.weights = vec3<f32>(1.0 - larger, larger - smaller, smaller);
    return views;
}

// Where the line that goes from `point` to the viewer crosses the middle plane of a view, then how
// this place moves for a height of 1 above the plane. In shares of the radius of the images.
fn project_on_view(view: vec2<f32>, point: vec3<f32>, to_viewer: vec3<f32>) -> vec4<f32> {
    let axes = view_axes(view);
    let local_point = point * axes;
    let local_direction = to_viewer * axes;
    let slope = local_direction.xy / max(local_direction.z, 0.2);
    return vec4<f32>(local_point.xy - slope * local_point.z, slope);
}

// Corner of the rectangle that holds a plant seen from a direction, from its centre and in its axes,
// as a share of the radius of the images.
fn impostor_corner_at(
    vertex_index: u32,
    variant: Variant,
    to_viewer: vec3<f32>,
) -> vec3<f32> {
    let corner = vec2<f32>(f32(vertex_index & 1u), f32(vertex_index >> 1u)) * 2.0 - 1.0;
    let is_from_above = abs(to_viewer.y) > 0.999;
    let sideways = select(
        vec3<f32>(to_viewer.z, 0.0, -to_viewer.x),
        vec3<f32>(1.0, 0.0, 0.0),
        is_from_above,
    );
    let right = normalize(sideways);
    let up = cross(to_viewer, right);
    // Only as large as needed: a cypress is much narrower than the sphere around it.
    let steepness = abs(to_viewer.y);
    let flatness = sqrt(max(1.0 - steepness * steepness, 0.0));
    let half_width = variant.crown_radius;
    let half_height = variant.center_height * flatness + variant.crown_radius * steepness;
    let size = vec2<f32>(half_width, half_height) * 1.04 / variant.frame_radius;
    return right * corner.x * size.x + up * corner.y * size.y;
}

fn impostor_coordinates(place: vec2<f32>, view: vec2<f32>, corner: vec2<f32>, size: f32) -> vec2<f32> {
    let limited = clamp(place, vec2<f32>(-0.97), vec2<f32>(0.97));
    let in_view = vec2<f32>(limited.x, -limited.y) * 0.5 + 0.5;
    return corner + (view + in_view) / VIEWS_PER_SIDE * size;
}

struct ImpostorFragment {
    @builtin(position) position: vec4<f32>,
    // Relative to the camera, on the plane that faces it.
    @location(0) plane_position: vec3<f32>,
    // Place in the first two views, then in the third one.
    @location(1) places: vec4<f32>,
    @location(2) third_place: vec2<f32>,
    // From the steady plant to where the wind pushes it, in the previous image minus this one.
    @location(3) previous_sway: vec2<f32>,
    @location(4) @interpolate(flat) slopes: vec4<f32>,
    // Slope of the third view, then the cosine and sine of the heading.
    @location(5) @interpolate(flat) third_slope_and_turn: vec4<f32>,
    @location(6) @interpolate(flat) views: vec4<f32>,
    @location(7) @interpolate(flat) third_view: vec2<f32>,
    @location(8) @interpolate(flat) weights: vec3<f32>,
    // To the camera, as long as the radius of the images.
    @location(9) @interpolate(flat) to_camera: vec3<f32>,
    // Corner of its images, their size, and their layer.
    @location(10) @interpolate(flat) images: vec4<f32>,
    // Its tint, the noise up to which it is drawn, and the fall of its leaves.
    @location(11) @interpolate(flat) tint_and_kept: vec3<f32>,
    // From the middle of the leaves, in the size of the model. The axes do not matter: they only turn
    // around the trunk.
    @location(12) from_leaves_middle: vec3<f32>,
    // Half of the height and of the width of the leaves, then the scale of the plant and the brightness
    // of the species.
    @location(13) @interpolate(flat) size_and_brightness: vec4<f32>,
}

// Out of every image.
const NOWHERE = vec4<f32>(0.0, 0.0, -1.0, 1.0);

@vertex
fn vertex_impostor(
    @builtin(vertex_index) vertex_index: u32,
    @location(4) instance: vec4<u32>,
) -> ImpostorFragment {
    let plant = unpack_plant(instance);
    let variant = variants[plant.variant];
    let fades = plant_fades(plant, variant.ranges);
    let center = plant.position + vec3<f32>(0.0, variant.center_height * plant.scale, 0.0);
    let to_camera = normalize(-center);
    let to_viewer = turned_back(to_camera, plant.turn);
    let corner = impostor_corner_at(vertex_index, variant, to_viewer);
    let views = choose_views(to_viewer);
    let first = project_on_view(views.first, corner, to_viewer);
    let second = project_on_view(views.second, corner, to_viewer);
    let third = project_on_view(views.third, corner, to_viewer);

    let radius = variant.frame_radius * plant.scale;
    let height_share =
        saturate(0.5 + corner.y * variant.frame_radius / (2.0 * variant.center_height));
    let sway = trunk_sway(
        plant,
        variant.flexibility,
        height_share,
        air_push(plant.position, 0.0, vegetation.gust_travel),
        vegetation.time,
    );
    let previous_sway = trunk_sway(
        plant,
        variant.flexibility,
        height_share,
        air_push(plant.position, vegetation.elapsed, vegetation.previous_gust_travel),
        vegetation.time - vegetation.elapsed,
    );
    let plane_position =
        center + turned(corner, plant.turn) * radius + vec3<f32>(sway.x, 0.0, sway.y);

    var fragment: ImpostorFragment;
    fragment.position = frame.jittered_view_projection * vec4<f32>(plane_position, 1.0);
    if fades.y * fades.z <= 0.0 {
        fragment.position = NOWHERE;
    }
    fragment.plane_position = plane_position;
    fragment.places = vec4<f32>(first.xy, second.xy);
    fragment.third_place = third.xy;
    fragment.previous_sway = previous_sway - sway;
    fragment.slopes = vec4<f32>(first.zw, second.zw);
    fragment.third_slope_and_turn = vec4<f32>(third.zw, plant.turn);
    fragment.views = vec4<f32>(views.first, views.second);
    fragment.third_view = views.third;
    fragment.weights = views.weights;
    fragment.to_camera = to_camera * radius;
    fragment.images =
        vec4<f32>(variant.impostor_corner, variant.impostor_size, f32(variant.impostor_layer));
    fragment.tint_and_kept =
        vec3<f32>(plant.tint, fades.y * fades.z, leaf_fall(plant, variant));
    fragment.from_leaves_middle = turned(corner, plant.turn) * variant.frame_radius
        + vec3<f32>(0.0, variant.center_height - variant.leaves_middle, 0.0);
    fragment.size_and_brightness = vec4<f32>(
        variant.leaves_half_height,
        variant.leaves_radius,
        plant.scale,
        variant.brightness,
    );
    return fragment;
}

struct ImpostorOutput {
    @location(0) base_color: vec4<f32>,
    @location(1) normal: vec2<f32>,
    @location(2) material: vec4<f32>,
    @location(3) motion: vec2<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fragment_impostor(fragment: ImpostorFragment) -> ImpostorOutput {
    let noise = interleaved_gradient_noise(fragment.position.xy);
    let layer = u32(fragment.images.w + 0.5);
    let to_texture = fragment.images.z * 0.5 / VIEWS_PER_SIDE * frame.resolution_share;
    let gradient_x = dpdx(fragment.places.xy) * to_texture;
    let gradient_y = dpdy(fragment.places.xy) * to_texture;

    var places = array<vec2<f32>, 3>(fragment.places.xy, fragment.places.zw, fragment.third_place);
    var slopes =
        array<vec2<f32>, 3>(fragment.slopes.xy, fragment.slopes.zw, fragment.third_slope_and_turn.xy);
    var views = array<vec2<f32>, 3>(fragment.views.xy, fragment.views.zw, fragment.third_view);
    var weights = fragment.weights;
    var color = vec3<f32>(0.0);
    var normal = vec3<f32>(0.0);
    var height = 0.0;
    var opacity = 0.0;
    for (var index = 0u; index < 3u; index++) {
        let relief_coordinates = impostor_coordinates(
            places[index],
            views[index],
            fragment.images.xy,
            fragment.images.z,
        );
        let relief = textureSampleGrad(
            impostor_relief,
            plant_sampler,
            relief_coordinates,
            layer,
            gradient_x,
            gradient_y,
        );
        // What stands above the middle plane is seen a little further along the line of sight.
        let relief_height = relief.a * 2.0 - 1.0;
        let color_coordinates = impostor_coordinates(
            places[index] + slopes[index] * relief_height,
            views[index],
            fragment.images.xy,
            fragment.images.z,
        );
        let surface = textureSampleGrad(
            impostor_color,
            plant_sampler,
            color_coordinates,
            layer,
            gradient_x,
            gradient_y,
        );
        let weight = weights[index] * surface.a;
        color += surface.rgb * weight;
        normal += (relief.rgb * 2.0 - 1.0) * weight;
        height += relief_height * weight;
        opacity += weight;
    }
    if opacity < OPACITY_LIMIT || noise >= fragment.tint_and_kept.y {
        discard;
    }

    let fall = fragment.tint_and_kept.z;
    let steady_color = color / opacity;
    // Another noise than the one of the fades.
    if fract(noise + 0.37) < (fall - 1.0) * FALLEN_IMAGE_SHARE * leaf_share(steady_color) {
        discard;
    }

    let towards_camera = fragment.to_camera * (height / opacity);
    let position = fragment.plane_position + towards_camera;
    let clip_position = frame.jittered_view_projection * vec4<f32>(position, 1.0);
    let previous_position = position
        + vec3<f32>(fragment.previous_sway.x, 0.0, fragment.previous_sway.y);
    let world_normal = turned(normal + vec3<f32>(0.0, 0.0001, 0.0), fragment.third_slope_and_turn.zw);

    var output: ImpostorOutput;
    let leaves_size = fragment.size_and_brightness;
    output.base_color = vec4<f32>(
        season_color(steady_color, fragment.tint_and_kept.x, fall)
            * tint_color(fragment.tint_and_kept.x) * leaves_size.w,
        LEAF_TRANSMISSION,
    );
    output.normal = encode_normal(normalize(world_normal));
    let shade = crown_shade(
        fragment.from_leaves_middle + towards_camera / leaves_size.z,
        leaves_size.x,
        leaves_size.y,
    );
    output.material = vec4<f32>(LEAF_ROUGHNESS, shade, 0.0, 0.0);
    output.motion = motion_from(
        fragment.position.xy,
        (frame.previous_view_projection * vec4<f32>(previous_position, 1.0)).xyw,
    );
    output.depth = clip_position.z / clip_position.w;
    return output;
}

struct ImpostorShadowFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) place: vec2<f32>,
    @location(1) @interpolate(flat) slope: vec2<f32>,
    @location(2) @interpolate(flat) view: vec2<f32>,
    @location(3) @interpolate(flat) images: vec4<f32>,
    // Depth on the plane that faces the sun, then its change at the top of the images.
    @location(4) depth: f32,
    @location(5) @interpolate(flat) depth_of_radius: f32,
    @location(6) @interpolate(flat) fall: f32,
}

// Every plant casts the shadow of its impostor, near ones included: its images are about as sharp as
// the shadow maps.
@vertex
fn vertex_impostor_shadow(
    @builtin(vertex_index) vertex_index: u32,
    @location(4) instance: vec4<u32>,
) -> ImpostorShadowFragment {
    let plant = unpack_plant(instance);
    let variant = variants[plant.variant];
    let fades = plant_fades(plant, variant.ranges);
    let depth_axis = vec3<f32>(
        plant_shadow_projection[0].z,
        plant_shadow_projection[1].z,
        plant_shadow_projection[2].z,
    );
    let to_sun = normalize(depth_axis);
    let to_viewer = turned_back(to_sun, plant.turn);
    let corner = impostor_corner_at(vertex_index, variant, to_viewer);
    let views = choose_views(to_viewer);
    let is_first = views.weights.x >= max(views.weights.y, views.weights.z);
    let other_view = select(views.third, views.second, views.weights.y >= views.weights.z);
    let view = select(other_view, views.first, is_first);
    let projected = project_on_view(view, corner, to_viewer);

    let radius = variant.frame_radius * plant.scale;
    let height_share =
        saturate(0.5 + corner.y * variant.frame_radius / (2.0 * variant.center_height));
    let sway = trunk_sway(
        plant,
        variant.flexibility,
        height_share,
        air_push(plant.position, 0.0, vegetation.gust_travel),
        vegetation.time,
    );
    let position = plant.position
        + vec3<f32>(sway.x, variant.center_height * plant.scale, sway.y)
        + turned(corner, plant.turn) * radius;
    let clip_position = plant_shadow_projection * vec4<f32>(position, 1.0);
    let depth_per_metre = length(depth_axis);

    var fragment: ImpostorShadowFragment;
    // The fragments write their own depth.
    fragment.position = vec4<f32>(clip_position.xy, 0.5, 1.0);
    if fades.z < 0.5 {
        fragment.position = NOWHERE;
    }
    fragment.place = projected.xy;
    fragment.slope = projected.zw;
    fragment.view = view;
    fragment.images =
        vec4<f32>(variant.impostor_corner, variant.impostor_size, f32(variant.impostor_layer));
    let offset = min(SHADOW_DEPTH_OFFSET, radius * 0.25);
    fragment.depth = clip_position.z - offset * depth_per_metre;
    fragment.depth_of_radius = radius * depth_per_metre;
    fragment.fall = leaf_fall(plant, variant);
    return fragment;
}

@fragment
fn fragment_impostor_shadow(fragment: ImpostorShadowFragment) -> @builtin(frag_depth) f32 {
    let layer = u32(fragment.images.w + 0.5);
    let to_texture = fragment.images.z * 0.5 / VIEWS_PER_SIDE;
    let gradient_x = dpdx(fragment.place) * to_texture;
    let gradient_y = dpdy(fragment.place) * to_texture;
    let relief = textureSampleGrad(
        impostor_relief,
        plant_sampler,
        impostor_coordinates(fragment.place, fragment.view, fragment.images.xy, fragment.images.z),
        layer,
        gradient_x,
        gradient_y,
    );
    let height = relief.a * 2.0 - 1.0;
    let place = fragment.place + fragment.slope * height;
    let surface = textureSampleGrad(
        impostor_color,
        plant_sampler,
        impostor_coordinates(place, fragment.view, fragment.images.xy, fragment.images.z),
        layer,
        gradient_x,
        gradient_y,
    );
    if surface.a < OPACITY_LIMIT {
        discard;
    }
    if fragment.fall > 1.0 {
        // Fixed to the plant, or the shadow would shimmer.
        let spot = floor(fragment.place * FALLEN_SPOTS);
        let noise = fract(sin(dot(spot, vec2<f32>(12.9898, 78.233))) * 43758.547);
        let color = surface.rgb / surface.a;
        if noise < (fragment.fall - 1.0) * FALLEN_SHARE * leaf_share(color) {
            discard;
        }
    }
    // Same limit as in shadows_depth.wgsl.
    return clamp(fragment.depth + height * fragment.depth_of_radius, 0.0, 1.0);
}
