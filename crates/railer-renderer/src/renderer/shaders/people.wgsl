// Persons: their mesh follows their bones. Comes after geometry.wgsl. Must match `PersonRecord` in
// people_drawer.rs and `SkinnedVertex` in people.rs.

// As in people.rs.
const HEAD: u32 = 5u;
const LEFT_HAND: u32 = 9u;
const RIGHT_HAND: u32 = 13u;

struct PersonRecord {
    // Each column holds one row. To axes parallel to the world, from `cell`.
    transform: mat3x4<f32>,
    // In the previous image, from the same cell.
    previous_transform: mat3x4<f32>,
    // Of an object without texture. For a body, x is the height of its waist in metres.
    base_color: vec4<f32>,
    // Of the clothes, above then below the waist: a turn of their hue in radians, and their brightness. For
    // an object, x is its roughness.
    outfit: vec4<f32>,
    cell: vec3<i32>,
    // As in `MeshVertex`.
    texture_index: u32,
    // Of the bones of this image, followed by those of the previous one.
    first_bone: u32,
    previous_first_bone: u32,
    surface: u32,
    // Lux.
    lamp_illuminance: f32,
}

@group(1) @binding(0) var<storage, read> person_records: array<PersonRecord>;
// Each column holds one row.
@group(1) @binding(1) var<storage, read> person_bones: array<mat3x4<f32>>;

struct PersonVertex {
    @builtin(instance_index) person: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) texture_coordinates: vec2<f32>,
    @location(3) bones: vec4<u32>,
    @location(4) weights: vec4<f32>,
}

fn blended_bones(first_bone: u32, bones: vec4<u32>, weights: vec4<f32>) -> mat3x4<f32> {
    return person_bones[first_bone + bones.x] * weights.x
        + person_bones[first_bone + bones.y] * weights.y
        + person_bones[first_bone + bones.z] * weights.z
        + person_bones[first_bone + bones.w] * weights.w;
}

@vertex
fn vertex_person(vertex: PersonVertex) -> MeshFragment {
    let cell = person_records[vertex.person].cell;
    let rows = person_records[vertex.person].transform;
    let previous_rows = person_records[vertex.person].previous_transform;
    let transform = camera_relative_transform(cell, rows[0], rows[1], rows[2]);
    let previous_transform =
        camera_relative_transform(cell, previous_rows[0], previous_rows[1], previous_rows[2]);

    let bones = blended_bones(
        person_records[vertex.person].first_bone,
        vertex.bones,
        vertex.weights,
    );
    let previous_bones = blended_bones(
        person_records[vertex.person].previous_first_bone,
        vertex.bones,
        vertex.weights,
    );
    let posed_position = vec4<f32>(vertex.position, 1.0) * bones;
    let previous_posed_position = vec4<f32>(vertex.position, 1.0) * previous_bones;
    let posed_normal = vec4<f32>(vertex.normal, 0.0) * bones;
    let position = vec4<f32>(posed_position, 1.0) * transform;
    let previous_position = vec4<f32>(previous_posed_position, 1.0) * previous_transform;

    var fragment: MeshFragment;
    fragment.position = frame.jittered_view_projection * vec4<f32>(position, 1.0);
    fragment.camera_relative_position = position;
    // Persons are never stretched.
    fragment.normal = normalize(vec4<f32>(posed_normal, 0.0) * transform);
    fragment.texture_coordinates = vertex.texture_coordinates;
    fragment.previous_position =
        (frame.previous_view_projection * vec4<f32>(previous_position, 1.0)).xyw;
    // Nobody wears gloves or a mask, whatever the colours of the texture look like.
    let is_bare = (vertex.bones == vec4<u32>(LEFT_HAND)) | (vertex.bones == vec4<u32>(RIGHT_HAND))
        | (vertex.bones == vec4<u32>(HEAD));
    let bare = dot(vertex.weights, select(vec4<f32>(0.0), vec4<f32>(1.0), is_bare));
    // No person is a thin object: how bare the skin is takes the place, since the rest is not interpolated.
    fragment.width_in_pixels = 2.0 + bare;
    // The colour of a painted body is in its texture: its outfit takes the place.
    fragment.base_color = select(
        person_records[vertex.person].base_color,
        person_records[vertex.person].outfit,
        person_records[vertex.person].texture_index != 0u,
    );
    let texture_index = person_records[vertex.person].texture_index;
    // The painted details give the roughness of a body.
    let roughness = select(person_records[vertex.person].outfit.x, 1.0, texture_index != 0u);
    fragment.material = vec4<f32>(
        0.0,
        roughness,
        0.0,
        person_records[vertex.person].lamp_illuminance,
    );
    fragment.texture_index = texture_index;
    fragment.is_model = 1u;
    fragment.surface_position = vertex.position;
    fragment.surface_normal = vertex.normal;
    let waist_height = person_records[vertex.person].base_color.x;
    fragment.surface = vec3<u32>(person_records[vertex.person].surface, bitcast<u32>(waist_height), 0u);
    return fragment;
}

// Keeps the brightness of a colour and turns its hue around the greys (Rodrigues).
fn turned_hue(color: vec3<f32>, angle: f32) -> vec3<f32> {
    let grey = vec3<f32>(0.57735);
    let turned = color * cos(angle)
        + cross(grey, color) * sin(angle)
        + grey * dot(grey, color) * (1.0 - cos(angle));
    let wanted = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    let reached = max(dot(max(turned, vec3<f32>(0.0)), vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-4);
    return max(turned, vec3<f32>(0.0)) * (wanted / reached);
}

// The hair is cut out of its texture, where the other materials keep their occlusion. The painted details
// tell where the clothes are, in place of what is metallic.
@fragment
fn fragment_person(
    input: MeshFragment,
    @builtin(front_facing) front_facing: bool,
) -> GeometryOutput {
    var fragment = input;
    let details_index = fragment.texture_index >> TEXTURE_PLACE_BITS;
    let outfit = input.base_color;
    if details_index != 0u {
        fragment.base_color = vec4<f32>(1.0);
    }
    var output = mesh_output(fragment, front_facing);
    let uv = fragment.texture_coordinates;
    let cloth = sample_painted(details_index, uv, dpdx(uv), dpdy(uv)).w
        * (1.0 - smoothstep(0.5, 0.8, input.width_in_pixels - 2.0));
    let color_index = fragment.texture_index & TEXTURE_PLACE_MASK;
    if sample_base_color(color_index, uv).a < 0.5 {
        discard;
    }
    if details_index != 0u {
        // In the pose of the file, a person stands.
        let waist_height = bitcast<f32>(fragment.surface.y);
        let is_upper = smoothstep(waist_height - 0.01, waist_height + 0.01, fragment.surface_position.y);
        let upper = turned_hue(output.base_color.rgb, outfit.x) * outfit.y;
        let lower = turned_hue(output.base_color.rgb, outfit.z) * outfit.w;
        // Shoes keep their colour.
        let is_shoe = 1.0 - smoothstep(0.11, 0.14, fragment.surface_position.y);
        let dressed = mix(mix(lower, upper, is_upper), output.base_color.rgb, is_shoe);
        output.base_color = vec4<f32>(
            mix(output.base_color.rgb, min(dressed, vec3<f32>(0.85)), cloth),
            output.base_color.a,
        );
    }
    return output;
}
