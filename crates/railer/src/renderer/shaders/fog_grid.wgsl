// The fog in front of the camera, in a grid aligned with the view, after Wronski, "Volumetric Fog",
// 2014. It only holds the droplets of the fog: the haze is that of atmosphere.wgsl. Must match
// volumetric_fog.rs.

const FOG_GRID_SIZE = vec3<u32>(160u, 90u, 64u);
// Metres along the camera axis. Each slice is thicker than the previous one by the same factor.
const FOG_START: f32 = 0.5;
const FOG_END: f32 = 1000.0;

// From 0 at the start to 1 at the end.
fn fog_slice_share(axis_distance: f32) -> f32 {
    return log2(max(axis_distance, 0.001) / FOG_START) / log2(FOG_END / FOG_START);
}

fn fog_axis_distance(slice_share: f32) -> f32 {
    return FOG_START * pow(FOG_END / FOG_START, slice_share);
}

// Seen from the camera, and without the shift of temporal anti-aliasing. Not normalised, as
// `view_ray`.
fn fog_ray(image_place: vec2<f32>) -> vec3<f32> {
    return view_ray(image_place + frame.jitter / frame.resolution);
}
