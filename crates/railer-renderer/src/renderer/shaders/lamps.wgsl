// The lamps near each part of the image. To be used after common.wgsl, atmosphere_model.wgsl,
// weather_light.wgsl and cab_space.wgsl. Must match lamps.rs.

const LARGEST_LAMP_COUNT: u32 = 64u;
const LAMP_TILES = vec2<u32>(32u, 16u);
const LAMP_TILE_LIST_LENGTH: u32 = 256u;
// Metres. Closer, the lamp is not a point any more.
const LAMP_RADIUS: f32 = 0.3;
// The reflection of a point would be too small and too bright on a smoother surface.
const LAMP_LOWEST_ROUGHNESS: f32 = 0.15;

// Of the lamps outside of a coach, through its windows.
const LAMP_SHARE_IN_SALOON: f32 = 0.15;
// In a cab, metres on each side of a beam for each metre.
const LAMP_SPREAD: f32 = 0.04;

struct Lamp {
    position: vec3<f32>,
    // Metres. Nothing is lit beyond.
    range: f32,
    direction: vec3<f32>,
    // Cosine of the angle between the axis and the edge of the beam.
    outer_cosine: f32,
    // Candelas on the axis.
    intensity: vec3<f32>,
    // How much the light gathers around the axis.
    focus: f32,
}

struct LampList {
    lamps: array<Lamp, LARGEST_LAMP_COUNT>,
    tile_lamps: array<vec4<u32>, LAMP_TILE_LIST_LENGTH>,
    count: u32,
}

@group(1) @binding(9) var<uniform> lamp_list: LampList;

struct ReceivedLight {
    direction_to_lamp: vec3<f32>,
    // Exposed, on a surface facing the lamp.
    illuminance: vec3<f32>,
}

// One bit per lamp. `image_place` goes from the top left corner (0, 0) to (1, 1).
fn lamps_around(image_place: vec2<f32>) -> vec2<u32> {
    if lamp_list.count == 0u {
        return vec2<u32>(0u);
    }
    let tile = min(vec2<u32>(saturate(image_place) * vec2<f32>(LAMP_TILES)), LAMP_TILES - 1u);
    let index = tile.y * LAMP_TILES.x + tile.x;
    let pair = lamp_list.tile_lamps[index / 2u];
    return select(pair.xy, pair.zw, (index & 1u) == 1u);
}

fn light_received(index: u32, camera_relative_position: vec3<f32>) -> ReceivedLight {
    let lamp = lamp_list.lamps[index];
    let to_lamp = lamp.position - camera_relative_position;
    let metres = max(length(to_lamp), 0.001);
    let direction_to_lamp = to_lamp / metres;
    let from_axis = dot(-direction_to_lamp, lamp.direction);
    let beam = pow(saturate((from_axis - lamp.outer_cosine) / (1.0 - lamp.outer_cosine)), lamp.focus);
    let reach = metres / lamp.range;
    let fade = saturate(1.0 - reach * reach * reach * reach);
    let illuminance = lamp.intensity * beam * fade * fade
        / max(metres * metres, LAMP_RADIUS * LAMP_RADIUS)
        * exp(-frame.weather.fog_extinction * metres);
    return ReceivedLight(direction_to_lamp, illuminance * frame.exposure);
}

// Share of the light that the roof and the walls around a place let in. The lamps of the cab itself are
// not stopped.
fn lamp_share_in_cab(place: vec3<f32>, lamp: vec3<f32>, direction_to_lamp: vec3<f32>) -> f32 {
    if is_inside_cab(lamp) {
        return 1.0;
    }
    return share_through_windows(place, direction_to_lamp, LAMP_SPREAD) * CAB_GLASS_TRANSMISSION;
}

// `transmission` is that of leaves, zero for anything else.
fn light_from_lamps(
    camera_relative_position: vec3<f32>,
    normal: vec3<f32>,
    base_color: vec3<f32>,
    metallic: f32,
    roughness: f32,
    transmission: f32,
    is_in_saloon: bool,
    image_place: vec2<f32>,
) -> vec3<f32> {
    var words = lamps_around(image_place);
    if all(words == vec2<u32>(0u)) {
        return vec3<f32>(0.0);
    }
    let direction_to_camera = normalize(-camera_relative_position);
    let normal_dot_camera = clamp(dot(normal, direction_to_camera), 0.0001, 1.0);
    let diffuse_color = base_color * (1.0 - metallic);
    let specular_color = mix(vec3<f32>(0.04), base_color, metallic);
    let alpha = pow(max(roughness, LAMP_LOWEST_ROUGHNESS), 2.0);
    let alpha_squared = alpha * alpha;
    let camera_term =
        sqrt(normal_dot_camera * normal_dot_camera * (1.0 - alpha_squared) + alpha_squared);

    let is_in_cab = is_inside_cab(camera_relative_position);
    let saloon_share = select(1.0, LAMP_SHARE_IN_SALOON, is_in_saloon && !is_in_cab);
    var result = vec3<f32>(0.0);
    for (var word = 0u; word < 2u; word++) {
        var remaining = words[word];
        while remaining != 0u {
            let index = word * 32u + firstTrailingBit(remaining);
            var received = light_received(index, camera_relative_position);
            remaining &= remaining - 1u;
            received.illuminance *= saloon_share;
            if is_in_cab {
                received.illuminance *= lamp_share_in_cab(
                    camera_relative_position,
                    lamp_list.lamps[index].position,
                    received.direction_to_lamp,
                );
            }
            let normal_dot_lamp = dot(normal, received.direction_to_lamp);
            let through_leaves = transmission * saturate((0.35 - normal_dot_lamp) / 1.35);
            result += base_color / PI * received.illuminance * through_leaves;
            if normal_dot_lamp <= 0.0 {
                continue;
            }
            let half_direction = normalize(direction_to_camera + received.direction_to_lamp);
            let normal_dot_half = saturate(dot(normal, half_direction));
            let base = normal_dot_half * normal_dot_half * (alpha_squared - 1.0) + 1.0;
            let distribution = alpha_squared / (PI * base * base);
            let lamp_term =
                sqrt(normal_dot_lamp * normal_dot_lamp * (1.0 - alpha_squared) + alpha_squared);
            let shadowing =
                0.5 / (normal_dot_lamp * camera_term + normal_dot_camera * lamp_term);
            let facing = saturate(dot(direction_to_camera, half_direction));
            let fresnel = specular_color + (1.0 - specular_color) * pow(1.0 - facing, 5.0);
            let reflected =
                diffuse_color / PI * (1.0 - fresnel) + distribution * shadowing * fresnel;
            result += reflected * received.illuminance * normal_dot_lamp;
        }
    }
    return result;
}

// Luminance of a thick fog under the lamps. `direction` goes away from the camera.
fn fog_light_from_lamps(
    camera_relative_position: vec3<f32>,
    direction: vec3<f32>,
    image_place: vec2<f32>,
) -> vec3<f32> {
    var words = lamps_around(image_place);
    var result = vec3<f32>(0.0);
    for (var word = 0u; word < 2u; word++) {
        var remaining = words[word];
        while remaining != 0u {
            let received =
                light_received(word * 32u + firstTrailingBit(remaining), camera_relative_position);
            remaining &= remaining - 1u;
            result += received.illuminance * fog_phase(dot(direction, received.direction_to_lamp));
        }
    }
    return result;
}
