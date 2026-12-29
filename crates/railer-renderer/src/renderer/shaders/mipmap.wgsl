// Average of four pixels of the larger level.
@group(0) @binding(0) var larger_level: texture_2d<f32>;

@fragment
fn fragment_mipmap(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let corner = vec2<i32>(position.xy) * 2;
    let last_pixel = vec2<i32>(textureDimensions(larger_level)) - 1;
    var sum = vec4<f32>(0.0);
    for (var index = 0; index < 4; index++) {
        let pixel = min(corner + vec2<i32>(index & 1, index >> 1u), last_pixel);
        sum += textureLoad(larger_level, pixel, 0);
    }
    return sum * 0.25;
}
