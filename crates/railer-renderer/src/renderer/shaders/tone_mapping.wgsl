// AgX, from the constants published by its author, Troy Sobotka: colours are mixed a little so
// that saturated light fades to white, then an S-shaped curve is applied to their logarithm.

@group(0) @binding(0) var color_image: texture_2d<f32>;

// From linear Rec. 709 to the AgX working colours, and its inverse. One column per line.
const AGX_INSET = mat3x3<f32>(
    vec3<f32>(0.842479062, 0.0423282423, 0.0423756549),
    vec3<f32>(0.0784336, 0.878468636, 0.0784336),
    vec3<f32>(0.0792237451, 0.0791661275, 0.879142974),
);
const AGX_OUTSET = mat3x3<f32>(
    vec3<f32>(1.19687901, -0.0528968518, -0.0529716355),
    vec3<f32>(-0.0980208811, 1.15190313, -0.0980434501),
    vec3<f32>(-0.0990297441, -0.0989611768, 1.15107367),
);

// The curve covers 10 stops below middle grey (0.18) and 6.5 above.
const LOWEST_STOP: f32 = -12.4739312;
const STOP_COUNT: f32 = 16.5;
const MIDDLE_GREY_INPUT: f32 = 10.0 / 16.5;
const MIDDLE_GREY_OUTPUT: f32 = 0.5;
const SLOPE: f32 = 2.0;
const TOE_POWER: f32 = 3.0;
const SHOULDER_POWER: f32 = 3.25;
// Chosen so that the curve goes exactly through (0, 0) and (1, 1):
// a / ((a / 0.5)^power - 1)^(1 / power), where a is SLOPE times the distance to middle grey.
const TOE_SCALE: f32 = 0.512277382;
const SHOULDER_SCALE: f32 = 0.541464156;
const DISPLAY_GAMMA: f32 = 2.2;

fn agx_curve(input: vec3<f32>) -> vec3<f32> {
    let is_shoulder = input >= vec3<f32>(MIDDLE_GREY_INPUT);
    let power = select(vec3<f32>(TOE_POWER), vec3<f32>(SHOULDER_POWER), is_shoulder);
    let scale = select(vec3<f32>(TOE_SCALE), vec3<f32>(SHOULDER_SCALE), is_shoulder);
    let straight = SLOPE * abs(input - vec3<f32>(MIDDLE_GREY_INPUT)) / scale;
    let bent = scale * straight / pow(1.0 + pow(straight, power), 1.0 / power);
    return MIDDLE_GREY_OUTPUT + select(-bent, bent, is_shoulder);
}

fn agx(light: vec3<f32>) -> vec3<f32> {
    let mixed = max(AGX_INSET * light, vec3<f32>(1e-10));
    let stops = saturate((log2(mixed) - LOWEST_STOP) / STOP_COUNT);
    let displayed = AGX_OUTSET * agx_curve(stops);
    return pow(max(displayed, vec3<f32>(0.0)), vec3<f32>(DISPLAY_GAMMA));
}

fn encode_srgb(linear: vec3<f32>) -> vec3<f32> {
    return select(
        1.055 * pow(linear, vec3<f32>(1.0 / 2.4)) - 0.055,
        12.92 * linear,
        linear <= vec3<f32>(0.0031308),
    );
}

// Noise of one 8-bit step hides the bands in slow gradients. Pattern: Jimenez, 2014.
fn write_to_display(color: vec3<f32>, pixel_position: vec2<f32>) -> vec4<f32> {
    let noise = fract(52.9829189 * fract(dot(pixel_position, vec2<f32>(0.06711056, 0.00583715))));
    return vec4<f32>(encode_srgb(saturate(color)) + (noise - 0.5) / 255.0, 1.0);
}

@fragment
fn fragment_agx(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let light = textureLoad(color_image, vec2<i32>(position.xy), 0).rgb;
    return write_to_display(agx(light), position.xy);
}

@fragment
fn fragment_clamp(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let light = textureLoad(color_image, vec2<i32>(position.xy), 0).rgb;
    return write_to_display(light, position.xy);
}
