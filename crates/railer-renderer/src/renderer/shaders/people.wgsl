// Persons: their mesh follows their bones. Comes after geometry.wgsl. Must match `PersonRecord` in
// people_drawer.rs and `SkinnedVertex` in people.rs.

struct PersonRecord {
    // Each column holds one row. To axes parallel to the world, from `cell`.
    transform: mat3x4<f32>,
    // In the previous image, from the same cell.
    previous_transform: mat3x4<f32>,
    base_color: vec4<f32>,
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
    fragment.width_in_pixels = 1.0;
    fragment.base_color = person_records[vertex.person].base_color;
    let texture_index = person_records[vertex.person].texture_index;
    // The painted details give the roughness of a body. A telephone has none, and shines.
    let roughness = select(0.18, 1.0, texture_index != 0u);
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
    fragment.surface = vec3<u32>(person_records[vertex.person].surface, 0u, 0u);
    return fragment;
}

// The hair is cut out of its texture, where the other materials keep their occlusion.
@fragment
fn fragment_person(
    fragment: MeshFragment,
    @builtin(front_facing) front_facing: bool,
) -> GeometryOutput {
    let output = mesh_output(fragment, front_facing);
    let color_index = fragment.texture_index & TEXTURE_PLACE_MASK;
    if sample_base_color(color_index, fragment.texture_coordinates).a < 0.5 {
        discard;
    }
    return output;
}
