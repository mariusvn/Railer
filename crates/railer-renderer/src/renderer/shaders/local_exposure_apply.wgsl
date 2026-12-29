// Changes the exposure of each pixel by the brightness around it. See local_exposure.wgsl.

@group(0) @binding(3) var grid_sampler: sampler;

// Stops. The change approaches it without reaching it, so a dark night stays dark.
const LARGEST_CHANGE: f32 = 3.0;

// Never reverses two brightnesses, since the strengths do not go above 1.
fn exposure_change(brightness: f32) -> f32 {
    let strength = select(local_exposure.highlights, local_exposure.shadows, brightness < 0.0);
    let change = LARGEST_CHANGE * (1.0 - exp(-abs(brightness) * strength / LARGEST_CHANGE));
    return select(-change, change, brightness < 0.0);
}

@fragment
fn fragment_local_exposure(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let color = textureLoad(color_image, vec2<i32>(position.xy), 0).rgb;
    let brightness = brightness_of(color);
    let grid_size = vec3<f32>(textureDimensions(brightness_grid));
    let place = vec3<f32>(
        position.xy / f32(local_exposure.cell_size),
        bin_position(brightness),
    );
    let around = textureSampleLevel(brightness_grid, grid_sampler, place / grid_size, 0.0).xy;
    // A detail that the grid missed counts alone.
    let smallest_share = 0.0001;
    let average = (around.x + brightness * smallest_share) / (around.y + smallest_share);
    return vec4<f32>(color * exp2(exposure_change(average)), 1.0);
}
