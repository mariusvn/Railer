// Drawn over the lit image: first the wires and rails less than one pixel wide, then glass.
// Colours are premultiplied by the opacity.

struct ThinOutput {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

// The haze hides the background too, so only the covered share is added.
fn premultiplied(
    color: vec3<f32>,
    opacity: f32,
    camera_relative_position: vec3<f32>,
    pixel: vec2<f32>,
) -> vec4<f32> {
    let seen_color = aerial_perspective(
        color,
        camera_relative_position,
        dark_air(camera_relative_position, pixel),
    );
    return vec4<f32>(seen_color * opacity, opacity);
}

// Blended rather than dithered: against a bright sky, the noise of a dithered wire is still
// visible after temporal anti-aliasing. The depth and the motion are written, so that it follows the
// wire and not the sky behind it.
@fragment
fn fragment_thin_mesh(fragment: MeshFragment) -> ThinOutput {
    let normal = normalize(fragment.normal);
    let roughness = filtered_roughness(fragment.material.y, normal);
    let texture_color =
        sample_base_color(
            fragment.texture_index & TEXTURE_PLACE_MASK,
            fragment.texture_coordinates,
        ).rgb;
    let light = reflect_light(
        fragment.camera_relative_position,
        normal,
        fragment.base_color.rgb * texture_color,
        fragment.material.x,
        roughness,
        sun_visibility(fragment.camera_relative_position, normal, vec2<u32>(fragment.position.xy)),
        1.0,
        surroundings_of_surface(
            fragment.camera_relative_position,
            normal,
            (fragment.surface.x & SURFACE_IS_IN_SALOON) != 0u,
        ),
    );
    if fragment.width_in_pixels >= 1.0 {
        discard;
    }
    let lamp_light = light_from_lamps(
        fragment.camera_relative_position,
        normal,
        fragment.base_color.rgb * texture_color,
        fragment.material.x,
        roughness,
        0.0,
        (fragment.surface.x & SURFACE_IS_IN_SALOON) != 0u,
        fragment.position.xy / frame.resolution,
    );
    var output: ThinOutput;
    output.color = premultiplied(
        light.diffuse + light.specular + lamp_light,
        fragment.width_in_pixels,
        fragment.camera_relative_position,
        fragment.position.xy,
    );
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}

@fragment
fn fragment_glass(
    fragment: MeshFragment,
    @builtin(front_facing) front_facing: bool,
) -> @location(0) vec4<f32> {
    let material = mesh_material(fragment);
    let normal = select(-material.normal, material.normal, front_facing);
    let base_color = material.base_color;
    let light = reflect_light(
        fragment.camera_relative_position,
        normal,
        base_color.rgb,
        material.metallic,
        material.roughness,
        sun_visibility(fragment.camera_relative_position, normal, vec2<u32>(fragment.position.xy)),
        material.visibility,
        surroundings_of_surface(
            fragment.camera_relative_position,
            normal,
            (fragment.surface.x & SURFACE_IS_IN_SALOON) != 0u,
        ),
    );
    // What is reflected does not go through the glass.
    let reflected = max(light.reflectance.r, max(light.reflectance.g, light.reflectance.b));
    let opacity = 1.0 - (1.0 - base_color.a) * (1.0 - reflected);
    let emitted = fragment.base_color.rgb * fragment.material.z * frame.exposure;
    let color = (light.diffuse * base_color.a + light.specular + emitted) / max(opacity, 0.001);
    return premultiplied(
        color,
        opacity,
        fragment.camera_relative_position,
        fragment.position.xy,
    );
}
