// Second step of the fog: adds the cells from the camera to each slice.

@group(1) @binding(0) var scattering: texture_3d<f32>;
@group(1) @binding(1) var fog_output: texture_storage_3d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn accumulate_fog(@builtin(global_invocation_id) column: vec3<u32>) {
    if any(column.xy >= FOG_GRID_SIZE.xy) {
        return;
    }
    let image_place = (vec2<f32>(column.xy) + 0.5) / vec2<f32>(FOG_GRID_SIZE.xy);
    let ray_length = length(fog_ray(image_place));
    var light = vec3<f32>(0.0);
    var remaining = 1.0;
    // The first slice also stands for the air before the start of the grid.
    var slice_start = 0.0;
    for (var slice = 0u; slice < FOG_GRID_SIZE.z; slice++) {
        let slice_end = fog_axis_distance(f32(slice + 1u) / f32(FOG_GRID_SIZE.z));
        let cell = textureLoad(scattering, vec3<u32>(column.xy, slice), 0);
        let slice_transmittance = exp(-cell.a * (slice_end - slice_start) * ray_length);
        light += remaining * cell.rgb * (1.0 - slice_transmittance) / max(cell.a, 1e-9);
        remaining *= slice_transmittance;
        slice_start = slice_end;
        textureStore(fog_output, vec3<u32>(column.xy, slice), vec4<f32>(light, remaining));
    }
}
