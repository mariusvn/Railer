// Base colour of the materials, bound for each bucket of draws. See texture_array.wgsl.
@group(3) @binding(0) var base_color_texture: texture_2d<f32>;
@group(3) @binding(1) var base_color_sampler: sampler;

fn sample_base_color(texture_index: u32, texture_coordinates: vec2<f32>) -> vec4<f32> {
    return textureSampleBias(
        base_color_texture,
        base_color_sampler,
        texture_coordinates,
        texture_level_bias(),
    );
}

