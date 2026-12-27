// Of a window lit from inside, as a surface under a strong lamp: the glass itself stays dark.
const LIT_WINDOW_COLOR = vec3<f32>(0.045, 0.033, 0.018);

fn mesh_output(fragment: MeshFragment, front_facing: bool) -> GeometryOutput {
    let outward_normal = normalize(fragment.normal);
    let surface = apply_surface(fragment, outward_normal);
    let roughness =
        filtered_roughness(fragment.material.y * surface.roughness_factor, surface.normal);
    let texture_color =
        sample_base_color(fragment.texture_index, fragment.texture_coordinates).rgb;
    let emitted_luminance = fragment.material.z;
    let lamp_illuminance = fragment.material.w;
    var added_luminance = lamp_illuminance / PI;
    var flags = select(0u, FLAG_LIT_BY_LAMPS, lamp_illuminance > 0.0);
    if emitted_luminance > 0.0 {
        added_luminance = emitted_luminance;
        flags = FLAG_EMISSIVE;
    }
    var base_color = fragment.base_color.rgb * texture_color * surface.color_factor;
    // Below zero, only lit at night.
    if emitted_luminance < 0.0 && frame.night_share > 0.0 {
        added_luminance = -emitted_luminance * frame.night_share;
        base_color = mix(base_color, LIT_WINDOW_COLOR, frame.night_share);
        flags = FLAG_LIT_BY_LAMPS;
    }
    // Puddles stay in place: they would slide on the roof of a train.
    flags |= fragment.is_model * FLAG_NO_PUDDLE;
    flags |= select(0u, FLAG_IN_SALOON, (fragment.surface.x & SURFACE_IS_IN_SALOON) != 0u);

    var output: GeometryOutput;
    output.base_color = vec4<f32>(base_color, 0.0);
    output.normal = encode_normal(select(-surface.normal, surface.normal, front_facing));
    output.material = vec4<f32>(
        roughness,
        fragment.material.x,
        encode_luminance(added_luminance),
        f32(flags) / 255.0,
    );
    output.motion = motion_from(fragment.position.xy, fragment.previous_position);
    return output;
}

@fragment
fn fragment_mesh(
    fragment: MeshFragment,
    @builtin(front_facing) front_facing: bool,
) -> GeometryOutput {
    return mesh_output(fragment, front_facing);
}

// The part that is less than one pixel wide is drawn by the transparent pass.
@fragment
fn fragment_thin_mesh(
    fragment: MeshFragment,
    @builtin(front_facing) front_facing: bool,
) -> GeometryOutput {
    let output = mesh_output(fragment, front_facing);
    if fragment.width_in_pixels < 1.0 {
        discard;
    }
    return output;
}
