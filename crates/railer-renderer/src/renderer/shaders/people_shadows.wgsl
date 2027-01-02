// Shadows of the persons. Comes after shadows_depth.wgsl, and must match people.wgsl.

struct PersonRecord {
    transform: mat3x4<f32>,
    previous_transform: mat3x4<f32>,
    base_color: vec4<f32>,
    outfit: vec4<f32>,
    cell: vec3<i32>,
    texture_index: u32,
    first_bone: u32,
    previous_first_bone: u32,
    surface: u32,
    lamp_illuminance: f32,
}

@group(1) @binding(0) var<storage, read> person_records: array<PersonRecord>;
@group(1) @binding(1) var<storage, read> person_bones: array<mat3x4<f32>>;

@vertex
fn vertex_person_shadow(
    @builtin(instance_index) person: u32,
    @location(0) position: vec3<f32>,
    @location(3) bones: vec4<u32>,
    @location(4) weights: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let first_bone = person_records[person].first_bone;
    let blended = person_bones[first_bone + bones.x] * weights.x
        + person_bones[first_bone + bones.y] * weights.y
        + person_bones[first_bone + bones.z] * weights.z
        + person_bones[first_bone + bones.w] * weights.w;
    let posed_position = vec4<f32>(position, 1.0) * blended;
    let transform = person_records[person].transform;
    return cascade_position(
        posed_position,
        transform[0],
        transform[1],
        transform[2],
        person_records[person].cell,
    );
}
