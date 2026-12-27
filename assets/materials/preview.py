"""A lit picture of a material, to judge it without the game."""

import numpy as np
from PIL import Image
from scipy.ndimage import map_coordinates

VIEW = 480
# What the glTF would give: linear colour, metallic, roughness.
FINISHES = {
    "grained_plastic": ((0.045, 0.048, 0.055), 0.0, 0.55),
    "smooth_plastic": ((0.42, 0.42, 0.40), 0.0, 0.35),
    "rubber": ((0.025, 0.025, 0.025), 0.0, 0.85),
    "leather": ((0.035, 0.035, 0.04), 0.0, 0.5),
    "seat_fabric": ((0.05, 0.10, 0.30), 0.0, 0.95),
    "floor_vinyl": ((0.12, 0.14, 0.17), 0.0, 0.6),
    "floor_plate": ((0.42, 0.42, 0.42), 1.0, 0.42),
    "painted_metal": ((0.05, 0.16, 0.42), 0.0, 0.32),
    "brushed_metal": ((0.60, 0.59, 0.57), 1.0, 0.34),
    "cast_metal": ((0.09, 0.09, 0.095), 0.3, 0.7),
    "dirty_steel": ((0.075, 0.06, 0.05), 0.2, 0.75),
    "galvanised_steel": ((0.55, 0.57, 0.58), 1.0, 0.45),
    "perforated_sheet": ((0.50, 0.50, 0.48), 0.0, 0.42),
    "ribbed_sheet": ((0.42, 0.43, 0.43), 0.5, 0.5),
    "composite_panel": ((0.62, 0.63, 0.64), 0.0, 0.28),
    "limestone_blocks": ((0.52, 0.45, 0.34), 0.0, 0.88),
    "render_wall": ((0.60, 0.51, 0.38), 0.0, 0.9),
    "concrete_wall": ((0.36, 0.35, 0.32), 0.0, 0.8),
    "roof_tiles": ((0.42, 0.19, 0.10), 0.0, 0.86),
    "wood_planks": ((0.26, 0.15, 0.08), 0.0, 0.7),
    "brick_wall": ((0.34, 0.15, 0.10), 0.0, 0.86),
    "painted_wood": ((0.08, 0.22, 0.20), 0.0, 0.45),
    "carved_stone": ((0.55, 0.47, 0.35), 0.0, 0.9),
    "terracotta": ((0.40, 0.19, 0.11), 0.0, 0.9),
    "old_paint": ((0.17, 0.36, 0.38), 0.0, 0.55),
    "dirty_skylight": ((0.55, 0.50, 0.38), 0.0, 0.6),
    "patterned_velour": ((0.07, 0.06, 0.20), 0.0, 0.95),
    "speckled_laminate": ((0.42, 0.38, 0.33), 0.0, 0.4),
    "grooved_aluminium": ((0.62, 0.61, 0.58), 1.0, 0.38),
    "textured_paint": ((0.12, 0.16, 0.20), 0.0, 0.5),
    "coated_fabric": ((0.03, 0.03, 0.032), 0.0, 0.8),
    "bristles": ((0.05, 0.05, 0.052), 0.0, 0.45),
    "anodised_aluminium": ((0.62, 0.62, 0.61), 1.0, 0.35),
    "smudged_glass": ((0.015, 0.017, 0.018), 0.0, 0.12),
    "dusty_paint": ((0.17, 0.11, 0.065), 0.0, 0.82),
    "worn_steel": ((0.52, 0.51, 0.50), 1.0, 0.3),
    "wire_braid": ((0.75, 0.40, 0.24), 1.0, 0.45),
}


def unit(vector):
    return vector / np.linalg.norm(vector, axis=-1, keepdims=True)


def dot(first, second):
    return np.sum(first * second, axis=-1, keepdims=True)


def surroundings(direction, roughness):
    """Sky, ground, and a window whose reflection spreads with the roughness."""
    blur = 0.05 + 0.9 * roughness
    sky = np.clip(0.5 - 0.5 * direction[..., 1:2] / blur, 0.0, 1.0)
    window = np.clip(
        (dot(direction, unit(np.asarray((-0.55, -0.45, 0.70)))) - 1.0 + 0.10 + 0.3 * blur) / blur, 0.0, 1.0
    )
    return 0.10 + sky * np.asarray((0.40, 0.46, 0.55)) + 1.6 * window * window


def shade(color, metallic, roughness, normal, view, sun):
    light, halfway = unit(np.asarray(sun)), unit(unit(np.asarray(sun)) + view)
    facing_light = np.clip(dot(normal, light), 0.0, 1.0)
    facing_view = np.clip(dot(normal, view), 0.05, 1.0)
    alpha = np.clip(roughness, 0.05, 1.0) ** 4
    peak = np.clip(dot(normal, halfway), 0.0, 1.0) ** 2 * (alpha - 1.0) + 1.0
    base = 0.04 * (1.0 - metallic) + color * metallic
    mirror = base + (1.0 - base) * (1.0 - facing_view) ** 5 * (1.0 - 0.7 * roughness)
    highlight = alpha / (np.pi * peak**2) * mirror / (4.0 * facing_view * np.clip(facing_light, 0.1, 1.0) + 0.05)
    diffuse = color * (1.0 - metallic)
    sky_light = 0.30 - 0.14 * normal[..., 1:2]
    reflected = surroundings(2.0 * dot(normal, view) * normal - view, roughness)
    return (
        diffuse * (2.6 / np.pi * facing_light + 1.2 * sky_light)
        + 2.6 * highlight * facing_light
        + reflected * mirror
    )


def developed(linear, scale):
    side = len(linear) // scale
    linear = linear.reshape(side, scale, side, scale, 3).mean(axis=(1, 3))
    return Image.fromarray(
        np.round(255.0 * np.clip(1.0 - np.exp(-0.9 * linear), 0.0, 1.0) ** (1 / 2.2)).astype(np.uint8)
    )


def lit_preview(name, color_image, surface_image):
    """A third of a repetition, a whole one, a ball one repetition wide, then 3 x 3 repetitions."""
    color = (color_image[..., :3] / 255.0) ** 2.2
    tilt = (surface_image[..., :2] * 1.0 - 128.0) / 127.0
    roughness = surface_image[..., 2:] / 255.0
    metallic = 0.0
    if name in FINISHES:
        base, metallic, average_roughness = FINISHES[name]
        color = np.asarray(base) * color / color.mean(axis=(0, 1))
        roughness = np.clip(average_roughness * roughness / roughness.mean(), 0.0, 1.0)
    texture = np.concatenate([color, tilt, roughness], axis=-1)
    front = np.asarray((0.0, 0.0, 1.0))

    def seen(u, v, across, down, normal, sun):
        places = [(v % 1.0) * len(texture) - 0.5, (u % 1.0) * len(texture) - 0.5]
        texel = np.stack(
            [map_coordinates(layer, places, order=1, mode="grid-wrap") for layer in np.moveaxis(texture, 2, 0)], -1
        )
        up = np.sqrt(np.maximum(1.0 - dot(texel[..., 3:5], texel[..., 3:5]), 0.05))
        bent = unit(texel[..., 3:4] * across + texel[..., 4:5] * down + up * normal)
        return shade(texel[..., :3], metallic, texel[..., 5:6], bent, front, sun)

    axis = (np.arange(2 * VIEW) + 0.5) / (2 * VIEW)
    u, v = np.meshgrid(axis, axis)
    right, below = np.asarray((1.0, 0.0, 0.0)), np.asarray((0.0, 1.0, 0.0))
    low_sun = (-0.75, -0.55, 0.50)
    close = seen(u / 3.0, v / 3.0, right, below, front, low_sun)
    plane = seen(u, v, right, below, front, low_sun)
    x, y = 2.1 * u - 1.05, 2.1 * v - 1.05
    inside = x**2 + y**2 < 1.0
    normal = np.stack([x, y, np.sqrt(np.maximum(1.0 - x**2 - y**2, 0.0))], axis=-1)
    across = unit(np.cross(below, normal) + 1e-6)
    longitude, latitude = np.arctan2(x, normal[..., 2]), np.arcsin(np.clip(y, -1.0, 1.0))
    ball = seen(0.5 * longitude, 0.5 * latitude, across, np.cross(normal, across), normal, (-0.6, -0.6, 0.6))
    ball = np.where(inside[..., None], ball, 0.12)
    axis = (np.arange(6 * VIEW) + 0.5) / (6 * VIEW) * 3.0
    u, v = np.meshgrid(axis, axis)
    tiled = seen(u, v, right, below, front, (-0.6, -0.6, 0.6))
    picture = Image.new("RGB", (4 * VIEW, VIEW))
    for index, (linear, scale) in enumerate(((close, 2), (plane, 2), (ball, 2), (tiled, 6))):
        picture.paste(developed(linear, scale), (index * VIEW, 0))
    return picture
