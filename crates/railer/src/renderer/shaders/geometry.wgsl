@group(1) @binding(0) var base_color_texture: texture_2d<f32>;
@group(1) @binding(1) var base_color_sampler: sampler;

fn mesh_output(fragment: MeshFragment, front_facing: bool) -> GeometryOutput {
    let outward_normal = normalize(fragment.normal);
    let roughness = filtered_roughness(fragment.material.y, outward_normal);
    let texture_color =
        textureSample(base_color_texture, base_color_sampler, fragment.texture_coordinates).rgb;
    let emitted_luminance = fragment.material.z;
    let lamp_illuminance = fragment.material.w;
    var added_luminance = lamp_illuminance / PI;
    var flags = select(0u, FLAG_LIT_BY_LAMPS, lamp_illuminance > 0.0);
    if emitted_luminance > 0.0 {
        added_luminance = emitted_luminance;
        flags = FLAG_EMISSIVE;
    }

    var output: GeometryOutput;
    output.base_color = vec4<f32>(fragment.base_color.rgb * texture_color, 0.0);
    output.normal = encode_normal(select(-outward_normal, outward_normal, front_facing));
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
