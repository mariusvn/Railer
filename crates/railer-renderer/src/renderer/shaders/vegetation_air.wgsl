// The air that moves every plant: one field for the whole scene, with slow gusts, and the wake of the
// trains. Must match vegetation_drawer.rs. Nothing here may use `frame`, as the shadow maps do not
// have it.
//
// To be used after detail_focus.wgsl.

const MOST_VEHICLES: u32 = 8u;
// Metres after which the gusts repeat. The offsets of the uniforms are taken modulo this length.
const GUST_PERIOD: f32 = 1024.0;
const FULL_TURN: f32 = 6.2831853;
const GRASS_LEVEL_COUNT: u32 = 4u;

struct VehicleWake {
    // Relative to the camera.
    rear: vec3<f32>,
    // Metres per second, positive towards the front.
    speed: f32,
    front: vec3<f32>,
    padding: f32,
}

struct VegetationUniforms {
    // Horizontal, x and z. Its length is 1 for a strong wind, of 14 m/s.
    wind: vec2<f32>,
    // Position of the camera, and how far the gusts went, now and in the previous image.
    camera_offset: vec2<f32>,
    gust_travel: vec2<f32>,
    previous_gust_travel: vec2<f32>,
    // Seconds, and since the previous image. The time repeats after a whole number of oscillations.
    time: f32,
    elapsed: f32,
    // Turns distances into those that the ranges of the species are made for, with a field of view of 60
    // degrees and the high quality level: for the choice of a model, then for the last plants seen.
    model_zoom: f32,
    vehicle_count: u32,
    // Of the camera, since the previous image.
    camera_movement: vec3<f32>,
    visibility_zoom: f32,
    vehicles: array<VehicleWake, MOST_VEHICLES>,
    // Metres to which each level is dense, to which it is seen, from which it is seen, and segments of
    // its blades.
    grass_levels: array<vec4<f32>, GRASS_LEVEL_COUNT>,
    // What the season does: how much drier the grass is, how tall, the share of its flowers, then the leaves
    // of the plants that lose them, from 0, green, to 1, golden, and to 2, fallen.
    meadow: vec4<f32>,
    // Gives the distances from which models and grass are chosen.
    detail_metric: DetailMetric,
}

@group(1) @binding(0) var<uniform> vegetation: VegetationUniforms;
// Relative to the camera: corner and base of the tiles, or of the patches of grass.
@group(1) @binding(1) var<storage, read> origins: array<vec4<f32>>;

// From 0.1 to 1, in waves of 30 to 140 m that move with the wind.
fn gust_strength(world_position: vec2<f32>) -> f32 {
    let place = world_position * (FULL_TURN / GUST_PERIOD);
    let waves = sin(dot(place, vec2<f32>(7.0, 3.0)) + 1.3)
        + 0.7 * sin(dot(place, vec2<f32>(-5.0, 11.0)) + 4.0)
        + 0.5 * sin(dot(place, vec2<f32>(17.0, 13.0)))
        + 0.35 * sin(dot(place, vec2<f32>(-19.0, 23.0)) + 2.2);
    return 0.55 + 0.45 * waves / 2.55;
}

// How hard the trains push the air at a place, `seconds_ago`.
fn wake_push(position: vec3<f32>, seconds_ago: f32) -> vec2<f32> {
    var push = vec2<f32>(0.0);
    for (var index = 0u; index < vegetation.vehicle_count; index++) {
        let vehicle = vegetation.vehicles[index];
        let body = vehicle.front.xz - vehicle.rear.xz;
        let body_length = max(length(body), 0.1);
        let forward = body / body_length;
        let from_rear = position.xz - (vehicle.rear.xz - forward * vehicle.speed * seconds_ago);
        let along = dot(from_rear, forward);
        let nearest = clamp(along, 0.0, body_length);
        let offset = from_rear - forward * nearest;
        let sideways = from_rear - forward * along;
        // The air keeps moving behind the vehicle, and hardly moves ahead of it.
        let overrun = (along - nearest) * sign(vehicle.speed + 0.0001);
        let lengthwise = exp(-max(overrun, 0.0) / 2.0 - max(-overrun, 0.0) / 14.0);
        let gap = max(length(sideways) - 1.5, 0.0);
        let strength = abs(vehicle.speed) / 30.0 * exp(-gap / 3.0) * lengthwise;
        let outwards = offset / max(length(offset), 0.5);
        push += (forward * sign(vehicle.speed) * 0.8 + outwards * 0.5) * strength;
    }
    // Neighbouring vehicles share the same wake.
    return push / max(1.0, length(push) / 2.5);
}

// Wind and wake at the foot of a plant, 1 being a strong wind.
fn air_push(position: vec3<f32>, seconds_ago: f32, travel: vec2<f32>) -> vec2<f32> {
    let gust = gust_strength(position.xz + vegetation.camera_offset - travel);
    return vegetation.wind * gust + wake_push(position, seconds_ago);
}
