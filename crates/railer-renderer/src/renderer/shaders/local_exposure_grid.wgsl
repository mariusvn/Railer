// Fills the grid of the local exposure. See local_exposure.wgsl.

@group(0) @binding(3) var written_grid: texture_storage_3d<rgba16float, write>;

// Pixels read in a cell, in each direction.
const READS_PER_SIDE: u32 = 16u;

@compute @workgroup_size(8, 8)
fn fill_grid(@builtin(global_invocation_id) invocation: vec3<u32>) {
    let cell = invocation.xy;
    if any(cell >= textureDimensions(written_grid).xy) {
        return;
    }
    let image_size = textureDimensions(color_image);
    var bins: array<vec2<f32>, BIN_COUNT>;
    for (var row = 0u; row < READS_PER_SIDE; row++) {
        for (var column = 0u; column < READS_PER_SIDE; column++) {
            let place = (vec2<f32>(f32(column), f32(row)) + 0.5) / f32(READS_PER_SIDE);
            let pixel = vec2<u32>((vec2<f32>(cell) + place) * f32(local_exposure.cell_size));
            if any(pixel >= image_size) {
                continue;
            }
            let brightness = brightness_of(textureLoad(color_image, pixel, 0).rgb);
            // Shared between the two nearest bins, otherwise a slow change would show steps.
            let position = max(bin_position(brightness) - 0.5, 0.0);
            let lower_bin = min(u32(position), BIN_COUNT - 1u);
            let upper_bin = min(lower_bin + 1u, BIN_COUNT - 1u);
            let upper_share = min(position - f32(lower_bin), 1.0);
            bins[lower_bin] += vec2<f32>(brightness, 1.0) * (1.0 - upper_share);
            bins[upper_bin] += vec2<f32>(brightness, 1.0) * upper_share;
        }
    }
    for (var bin = 0u; bin < BIN_COUNT; bin++) {
        let average = bins[bin] / f32(READS_PER_SIDE * READS_PER_SIDE);
        textureStore(written_grid, vec3<u32>(cell, bin), vec4<f32>(average, 0.0, 0.0));
    }
}

@compute @workgroup_size(4, 4, 4)
fn blur_grid(@builtin(global_invocation_id) invocation: vec3<u32>) {
    let grid_size = vec3<i32>(textureDimensions(written_grid));
    let place = vec3<i32>(invocation);
    if any(place >= grid_size) {
        return;
    }
    var sum = vec2<f32>(0.0);
    for (var index = 0; index < 27; index++) {
        let offset = vec3<i32>(index % 3, index / 3 % 3, index / 9) - 1;
        let neighbour = place + offset;
        if any(neighbour < vec3<i32>(0)) || any(neighbour >= grid_size) {
            continue;
        }
        let weights = vec3<f32>(2 - abs(offset)) / 4.0;
        sum += textureLoad(brightness_grid, neighbour, 0).xy * weights.x * weights.y * weights.z;
    }
    textureStore(written_grid, invocation, vec4<f32>(sum, 0.0, 0.0));
}
