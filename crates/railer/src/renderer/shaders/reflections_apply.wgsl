// Second step of the reflections: puts what the rays found in place of the sky that lighting.wgsl
// reflected there. The result is added to the image, and can be negative.

@group(2) @binding(5) var reflection_image: texture_2d<f32>;

@fragment
fn fragment_reflections(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let depth = textureLoad(depth_image, pixel, 0);
    if depth <= 0.0 {
        discard;
    }
    let surface = read_surface(pixel, depth);
    // Wet leaves keep the sky of lighting.wgsl, which also knows their shade.
    if surface.roughness >= LARGEST_ROUGHNESS || surface.transmission > 0.0 {
        discard;
    }

    // Only from the same surface. The rougher it is, the wider the reflection.
    let surface_distance = linear_depth(depth);
    let width = mix(1.0, 3.0, surface.roughness / LARGEST_ROUGHNESS);
    let last_half_pixel = vec2<i32>(textureDimensions(reflection_image)) - 1;
    var found = vec4<f32>(0.0);
    var total_weight = 0.0;
    for (var row = -1; row <= 1; row++) {
        for (var column = -1; column <= 1; column++) {
            let half_pixel =
                clamp(pixel / 2 + vec2<i32>(column, row), vec2<i32>(0), last_half_pixel);
            let traced = traced_pixel(half_pixel);
            let offset = vec2<f32>(traced - pixel) / width;
            let traced_distance = linear_depth(textureLoad(depth_image, traced, 0));
            let depth_change = abs(traced_distance - surface_distance) / (surface_distance * 0.05);
            let normal = decode_normal(textureLoad(normal_image, traced, 0).xy);
            let weight = exp(-0.5 * dot(offset, offset) - depth_change)
                * pow(saturate(dot(normal, surface.normal)), 8.0);
            found += textureLoad(reflection_image, half_pixel, 0) * weight;
            total_weight += weight;
        }
    }
    if found.a <= 0.0 {
        discard;
    }
    found /= max(total_weight, 0.0001);

    let direction = normalize(surface.position);
    let roughness = clamp(surface.roughness, 0.05, 1.0);
    let normal_dot_camera = clamp(dot(surface.normal, -direction), 0.0001, 1.0);
    let specular_color = mix(vec3<f32>(0.04), surface.base_color, surface.metallic);
    let reflectance =
        environment_reflectance(specular_color, environment_terms(roughness, normal_dot_camera));
<<<<<<< HEAD
    let around =
        surroundings_of_surface(surface.position, surface.normal, surface.is_in_saloon);
    let sky = reflected_surroundings(
        surface.position,
        reflect(direction, surface.normal),
        normal_dot_camera,
        roughness,
        surface.ambient_occlusion,
        around,
        walls_light(surface.position, around),
    );
=======
    let reflected_direction = reflect(direction, surface.normal);
    let sky_visible = surface.ambient_visibility
        * surroundings_towards(reflected_direction, surroundings(surface.position, surface.normal));
    let sky = sky_reflection(reflected_direction, roughness)
        * reflection_visibility(normal_dot_camera, sky_visible, roughness);
>>>>>>> look_surfaces
    let change = reflectance * (found.rgb - sky * found.a);
    return vec4<f32>(change * air_transmittance(surface.position), 0.0);
}
