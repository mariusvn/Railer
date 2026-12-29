// Vertex stage of the models and the static meshes. Must match `Vertex` and `DrawRecord`.

struct MeshVertex {
    @location(0) position: vec3<f32>,
    @location(1) transform_x: vec4<f32>,
    @location(2) transform_y: vec4<f32>,
    @location(3) transform_z: vec4<f32>,
    @location(4) normal: vec3<f32>,
    @location(5) texture_coordinates: vec2<f32>,
    // From the axis of a thin object, a wire or a rail, to this vertex.
    @location(6) axis_offset: vec3<f32>,
    // Half the width of the thin object. Zero for anything else.
    @location(7) half_width: f32,
    @location(8) previous_transform_x: vec4<f32>,
    @location(9) previous_transform_y: vec4<f32>,
    @location(10) previous_transform_z: vec4<f32>,
    @location(11) base_color: vec4<f32>,
    // Metallic, roughness, emitted luminance in cd/m2, light received from lamps in lux.
    @location(12) material: vec4<f32>,
    // The transforms start from the corner of this cube of the world.
    @location(13) cell: vec3<i32>,
    // Places of the colour and of the painted details, see `MaterialTextures::record`. Zero for those
    // that a material does not have.
    @location(14) texture_index: u32,
    // See `Surface::record` in model_surfaces.rs: the layer plus one and a flag, the repetitions per
    // metre, then the relief and the colour. Zeros without a surface. The 16 upper bits of the first
    // number are the place of the painted occlusion.
    @location(15) surface: vec3<u32>,
}

// The texture coordinates are metres on the surface, to the right and upwards.
const SURFACE_IS_MAPPED: u32 = 256u;
const SURFACE_IS_IN_SALOON: u32 = 512u;
const SURFACE_IS_HIGHLIGHTED: u32 = 1024u;
const TEXTURE_PLACE_BITS: u32 = 16u;
const TEXTURE_PLACE_MASK: u32 = 0xffffu;

struct MeshFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) camera_relative_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) texture_coordinates: vec2<f32>,
    // x, y and w clip coordinates.
    @location(3) previous_position: vec3<f32>,
    // Below 1, a thin object is drawn one pixel wide with this opacity.
    @location(4) width_in_pixels: f32,
    @location(5) @interpolate(flat) base_color: vec4<f32>,
    @location(6) @interpolate(flat) material: vec4<f32>,
    @location(7) @interpolate(flat) texture_index: u32,
    // 0 for the static meshes, which are never turned: platforms, buildings and track. Otherwise 1.
    @location(8) @interpolate(flat) is_model: u32,
    // In metres, in the axes of the node, which the surface follows.
    @location(9) surface_position: vec3<f32>,
    @location(10) surface_normal: vec3<f32>,
    @location(11) @interpolate(flat) surface: vec3<u32>,
}

// To positions relative to the camera. Each column of the result holds one row of the transform.
fn camera_relative_transform(
    cell: vec3<i32>,
    row_x: vec4<f32>,
    row_y: vec4<f32>,
    row_z: vec4<f32>,
) -> mat3x4<f32> {
    let origin = relative_to_camera(cell, vec3<f32>(row_x.w, row_y.w, row_z.w));
    return mat3x4<f32>(
        vec4<f32>(row_x.xyz, origin.x),
        vec4<f32>(row_y.xyz, origin.y),
        vec4<f32>(row_z.xyz, origin.z),
    );
}

@vertex
fn vertex_mesh(vertex: MeshVertex) -> MeshFragment {
    let transform = camera_relative_transform(
        vertex.cell,
        vertex.transform_x,
        vertex.transform_y,
        vertex.transform_z,
    );
    let previous_transform = camera_relative_transform(
        vertex.cell,
        vertex.previous_transform_x,
        vertex.previous_transform_y,
        vertex.previous_transform_z,
    );
    var position = vec4<f32>(vertex.position, 1.0) * transform;
    var previous_position = vec4<f32>(vertex.position, 1.0) * previous_transform;

    var width_in_pixels = 1.0;
    if vertex.half_width > 0.0 {
        let axis_offset = vec4<f32>(vertex.axis_offset, 0.0) * transform;
        let distance = max(dot(position - axis_offset, frame.camera_forward.xyz), 0.01);
        let pixel_size =
            2.0 * tan(frame.vertical_field_of_view * 0.5) * distance / frame.resolution.y;
        width_in_pixels = 2.0 * vertex.half_width / pixel_size;
        let widening = axis_offset * (max(1.0 / width_in_pixels, 1.0) - 1.0);
        position += widening;
        previous_position += widening;
    }

    // The cofactor matrix is the inverse transpose, up to a scale whose sign is the determinant's.
    let axis_x = vec3<f32>(vertex.transform_x.x, vertex.transform_y.x, vertex.transform_z.x);
    let axis_y = vec3<f32>(vertex.transform_x.y, vertex.transform_y.y, vertex.transform_z.y);
    let axis_z = vec3<f32>(vertex.transform_x.z, vertex.transform_y.z, vertex.transform_z.z);
    let cofactors = mat3x3<f32>(cross(axis_y, axis_z), cross(axis_z, axis_x), cross(axis_x, axis_y));
    let determinant_sign = sign(dot(axis_x, cofactors[0]));

    var fragment: MeshFragment;
    fragment.position = frame.jittered_view_projection * vec4<f32>(position, 1.0);
    fragment.camera_relative_position = position;
    fragment.normal = normalize(cofactors * vertex.normal) * determinant_sign;
    fragment.texture_coordinates = vertex.texture_coordinates;
    fragment.previous_position =
        (frame.previous_view_projection * vec4<f32>(previous_position, 1.0)).xyw;
    fragment.width_in_pixels = width_in_pixels;
    fragment.base_color = vertex.base_color;
    fragment.material = vertex.material;
    fragment.texture_index = vertex.texture_index;
    fragment.is_model = u32(any(vertex.transform_x.xyz != vec3<f32>(1.0, 0.0, 0.0))
        || any(vertex.transform_z.xyz != vec3<f32>(0.0, 0.0, 1.0)));

    let scale = vec3<f32>(length(axis_x), length(axis_y), length(axis_z));
    fragment.surface_position = vertex.position * scale;
    fragment.surface_normal = vertex.normal / scale;
    fragment.surface = vertex.surface;
    if (vertex.surface.x & SURFACE_IS_MAPPED) != 0u {
        fragment.surface_position = vec3<f32>(vertex.texture_coordinates, 0.0);
        fragment.surface_normal = vec3<f32>(0.0, 0.0, 1.0);
    }
    // Too thin for it.
    if vertex.half_width > 0.0 {
        fragment.surface = vec3<u32>(0u);
    }
    return fragment;
}

// Where the normal turns within a pixel, reflections would flicker: the roughness is raised by the
// variance of the normal instead (Tokuyoshi and Kaplanyan, 2021). To be called before any branch.
fn filtered_roughness(roughness: f32, normal: vec3<f32>) -> f32 {
    let pixel_variance = 0.15915494;
    let largest_increase = 0.18;
    let change_x = dpdx(normal);
    let change_y = dpdy(normal);
    let variance = pixel_variance * (dot(change_x, change_x) + dot(change_y, change_y));
    let alpha = roughness * roughness;
    let filtered_alpha_squared = saturate(alpha * alpha + min(2.0 * variance, largest_increase));
    return sqrt(sqrt(filtered_alpha_squared));
}
