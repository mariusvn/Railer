// Local exposure. The image is averaged in a coarse grid of cells and brightness levels (a bilateral
// grid: Chen, Paris and Durand, 2007). A window frame and the landscape behind it fall in different
// levels, so the average of one never includes the other, and there is no halo between them.

struct LocalExposureUniforms {
    // How strongly the parts darker, then brighter than middle grey are brought back to it.
    shadows: f32,
    highlights: f32,
    // Pixels.
    cell_size: u32,
    // Stops that the player added to the exposure.
    compensation: f32,
}

@group(0) @binding(0) var<uniform> local_exposure: LocalExposureUniforms;
@group(0) @binding(1) var color_image: texture_2d<f32>;
// x: sum of the brightness of the pixels. y: how many they are, as a share of the cell.
@group(0) @binding(2) var brightness_grid: texture_3d<f32>;

// Must match local_exposure.rs.
const BIN_COUNT: u32 = 16u;
const MIDDLE_GREY: f32 = 0.18;
// In stops from middle grey.
const LOWEST_BRIGHTNESS: f32 = -14.0;
// Details that differ by less keep their contrast.
const STOPS_PER_BIN: f32 = 1.5;

fn brightness_of(color: vec3<f32>) -> f32 {
    let luminance = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
    let highest_brightness = LOWEST_BRIGHTNESS + STOPS_PER_BIN * f32(BIN_COUNT);
    let brightness = log2(max(luminance, 1e-8) / MIDDLE_GREY) - local_exposure.compensation;
    return clamp(brightness, LOWEST_BRIGHTNESS, highest_brightness);
}

// From 0 to the number of bins. The middle of a bin is at a half.
fn bin_position(brightness: f32) -> f32 {
    return (brightness - LOWEST_BRIGHTNESS) / STOPS_PER_BIN;
}
