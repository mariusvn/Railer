// Adds the light of the lamps to the opaque surfaces.

@fragment
fn fragment_lamp_lighting(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let image_place = position.xy / frame.resolution;
    let depth = textureLoad(depth_image, pixel, 0);
    if depth <= 0.0 || all(lamps_around(image_place) == vec2<u32>(0u)) {
        discard;
    }
    let surface = read_surface(pixel, depth);
    // A lamp is a point: only half of what hides the sky around also hides it.
    let light = light_from_lamps(
        surface.position,
        surface.normal,
        surface.base_color,
        surface.metallic,
        surface.roughness,
        surface.transmission,
        surface.is_in_saloon,
        image_place,
    ) * mix(1.0, surface.ambient_occlusion, 0.5);
    return vec4<f32>(light * air_transmittance(surface.position), 0.0);
}
