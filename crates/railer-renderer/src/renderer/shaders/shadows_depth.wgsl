// Draws the depth of the scene seen from the sun, for one cascade. Reversed: 1 is the nearest to the
// sun. Must be used alone.

struct CascadeProjection {
    view_projection: mat4x4<f32>,
    // The position of the camera in the world, see `GridPosition` in frame_uniforms.rs.
    camera_cell: vec3<i32>,
    camera_offset: vec3<f32>,
}

@group(0) @binding(0) var<uniform> cascade: CascadeProjection;

@vertex
fn vertex_shadow(
    @location(0) position: vec3<f32>,
    @location(1) transform_x: vec4<f32>,
    @location(2) transform_y: vec4<f32>,
    @location(3) transform_z: vec4<f32>,
    @location(4) cell: vec3<i32>,
) -> @builtin(position) vec4<f32> {
    let origin = vec3<f32>(transform_x.w, transform_y.w, transform_z.w);
    let camera_relative_origin =
        vec3<f32>(cell - cascade.camera_cell) + (origin - cascade.camera_offset);
    let camera_relative_position = vec4<f32>(position, 0.0)
        * mat3x4<f32>(transform_x, transform_y, transform_z)
        + camera_relative_origin;
    let clip_position = cascade.view_projection * vec4<f32>(camera_relative_position, 1.0);
    // What stands between the cascade and the sun is flattened on the cascade instead of being cut.
    return vec4<f32>(clip_position.xy, min(clip_position.z, 1.0), 1.0);
}
