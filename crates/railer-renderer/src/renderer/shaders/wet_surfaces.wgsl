// Water on everything the rain reaches, in the geometry buffer, before any light. Water fills the
// pores of rough materials, which become darker and smoother, and lies in puddles where they are flat.
// After Lagarde, "Water drop 3b, physically based wet surfaces", 2013.

@group(2) @binding(1) var base_color_image: texture_2d<f32>;
@group(2) @binding(2) var normal_image: texture_2d<f32>;
@group(2) @binding(3) var material_image: texture_2d<f32>;
@group(2) @binding(4) var depth_image: texture_depth_2d;

struct WetSurface {
    @location(0) base_color: vec4<f32>,
    @location(1) normal: vec2<f32>,
    @location(2) material: vec4<f32>,
}

// Share of the light that a soaked porous material still sends back.
const SOAKED_BRIGHTNESS: f32 = 0.5;
const PLANT_POROSITY: f32 = 0.3;
// Roughness of soaked surfaces: smooth ones under a film of water, then porous ones, whose bumps stay.
const FILM_ROUGHNESS: f32 = 0.12;
const SOAKED_ROUGHNESS: f32 = 0.42;
// Far away, one pixel holds bumps of every size.
const DISTANT_ROUGHNESS: f32 = 0.75;
const DISTANT_START: f32 = 60.0;
const DISTANT_END: f32 = 500.0;
const PUDDLE_BRIGHTNESS: f32 = 0.6;

// Noise from 0 to 1 at a place of the world, which starts again every 256 m.
fn puddle_lattice(place: vec2<f32>, cell_size: f32, seed: u32) -> f32 {
    let position = place / cell_size;
    let cell = vec2<i32>(floor(position));
    let last_cell = i32(256.0 / cell_size) - 1;
    let progress = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(position));
    var corners: array<f32, 4>;
    for (var index = 0; index < 4; index++) {
        let corner = vec2<u32>((cell + vec2<i32>(index & 1, index >> 1u)) & vec2<i32>(last_cell));
        corners[index] = rain_random(vec4<u32>(corner, seed, 0u)).x;
    }
    return mix(
        mix(corners[0], corners[1], progress.x),
        mix(corners[2], corners[3], progress.x),
        progress.y,
    );
}

@fragment
fn fragment_wet_surfaces(@builtin(position) position: vec4<f32>) -> WetSurface {
    let pixel = vec2<i32>(position.xy);
    var surface = WetSurface(
        textureLoad(base_color_image, pixel, 0),
        textureLoad(normal_image, pixel, 0).xy,
        textureLoad(material_image, pixel, 0),
    );
    let depth = textureLoad(depth_image, pixel, 0);
    let flags = u32(surface.material.w * 255.0 + 0.5);
    if depth <= 0.0 || (flags & FLAG_EMISSIVE) != 0u {
        return surface;
    }
    let place = camera_relative_position(position.xy / frame.resolution, depth);
    if is_in_cab(place) {
        return surface;
    }
    let normal = decode_normal(surface.normal);
    let exposed = rain_exposure(place, normal);
    // Water runs off walls, and hardly reaches what faces down.
    let film = rain.wetness * exposed * smoothstep(-0.6, 0.4, normal.y);
    if film <= 0.0 {
        return surface;
    }

    let color = surface.base_color.rgb;
    let roughness = surface.material.x;
    let is_plant = surface.base_color.a > 0.0;
    // Distant meadows and crowns are only a colour of the ground.
    let greenness = color.g / max(max(color.r, color.b), 0.001);
    let green_share = smoothstep(1.02, 1.12, greenness);
    let ground_porosity = smoothstep(0.45, 0.85, roughness) * (1.0 - surface.material.y);
    let porosity = select(
        mix(ground_porosity, min(ground_porosity, PLANT_POROSITY), green_share),
        PLANT_POROSITY,
        is_plant,
    );
    let distance = length(place);
    let distant_share = smoothstep(DISTANT_START, DISTANT_END, distance);
    let bumps = max(ground_porosity, f32(is_plant));
    let wet_roughness =
        mix(FILM_ROUGHNESS, mix(SOAKED_ROUGHNESS, DISTANT_ROUGHNESS, distant_share), bumps);
    var wet_color = color * mix(1.0, SOAKED_BRIGHTNESS, film * porosity);
    var new_roughness = mix(roughness, min(roughness, wet_roughness), film);
    var new_normal = normal;

    let water_level = smoothstep(0.35, 1.0, rain.wetness) * smoothstep(0.5, 0.9, exposed);
    if water_level > 0.0 && !is_plant && (flags & FLAG_NO_PUDDLE) == 0u {
        let world_place = vec2<f32>(frame.camera_cell.xz & vec2<i32>(255))
            + frame.camera_offset.xz + place.xz;
        let hollows = 0.7 * puddle_lattice(world_place, 4.0, 1u)
            + 0.3 * puddle_lattice(world_place, 1.0, 2u);
        // Seen from afar, their edges are lost within a pixel.
        let footprint =
            distance * pixel_angle() / max(abs(dot(normal, place)) / max(distance, 0.001), 0.05);
        let softness = clamp(0.03 + 0.1 * footprint, 0.03, 0.4);
        let edge = mix(1.0, 0.6, water_level);
        let puddle = smoothstep(edge - softness, edge + softness, hollows)
            * saturate(water_level * 4.0)
            * smoothstep(0.9, 0.98, normal.y)
            * ground_porosity * (1.0 - green_share);
        wet_color *= mix(1.0, PUDDLE_BRIGHTNESS, puddle);
        // Falling drops trouble them.
        new_roughness = mix(new_roughness, 0.04 + 0.08 * rain.amount, puddle);
        new_normal = normalize(mix(normal, vec3<f32>(0.0, 1.0, 0.0), puddle));
    }

    surface.base_color = vec4<f32>(wet_color, surface.base_color.a);
    surface.normal = encode_normal(new_normal);
    surface.material.x = new_roughness;
    return surface;
}
