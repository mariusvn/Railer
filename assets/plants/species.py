"""The plants of the coast between Vic-Mireval and Sète: sizes, shapes and colours.

Heights and shapes come from the photos listed in REFERENCES.md. Each variant returns a detailed
mesh and a light one. The order of the variants is the one used by the game.
"""

import numpy as np

import leaf_textures as textures
from leaf_textures import linear
from plant_geometry import (
    UP,
    Cards,
    Mesh,
    Skeleton,
    add_bark,
    add_cards,
    card_occlusion,
    grow,
    leaf_cards,
    normalized,
    sample_crown,
    wavy_line,
)

WOOD = linear(112, 88, 66)


def detailed_sides(radius):
    return 12 if radius > 0.15 else 8 if radius > 0.07 else 5 if radius > 0.03 else 3


def light_sides(radius):
    return 6 if radius > 0.12 else 4 if radius > 0.06 else 3


def build_tree(options, corners, random):
    """`stems` gives the lines of the trunk, `crown` its profile as (height, radius) pairs."""
    height = options["crown"][-1][0]
    attractors = sample_crown(
        options["crown"], options["attractors"], random, options.get("shell", 0.5), options.get("lumps", 0.25), options.get("lump_size", 1.5),
        options.get("thickness", 0.3),
    )
    attractors[:, :2] += options.get("crown_offset", (0, 0))
    step = options["step"]
    skeleton = grow(
        options["stems"](random), attractors, step, options.get("influence", 1e3), step * options.get("kill", 1.7), random,
        options.get("upward", 0.0), options.get("wander", 0.15),
    )
    skeleton.compute_radii(options.get("tip_radius", 0.008), options["trunk_radius"])
    cards = leaf_cards(skeleton, height, options["leaves"], random)
    detailed, light = Mesh(), Mesh()
    add_bark(detailed, skeleton, height, options.get("thinnest", 0.014), detailed_sides, random)
    add_cards(detailed, cards, corners, options["leaves"].get("segments", 1), options["leaves"].get("droop", 0.0))
    add_bark(light, skeleton, height, options.get("light_thinnest", 0.05), light_sides, random, skipped=3)
    share = options["leaves"].get("light_share", 0.17)
    add_cards(light, cards.reduced(share, 0.78 / share**0.5, random), corners)
    return detailed.joined(), light.joined()


def single_trunk(top, lean=(0.0, 0.0), wave=0.1, step=0.35):
    return lambda random: [wavy_line([0, 0, -0.3], [lean[0], lean[1], top], wave, step, random)]


def many_stems(count, height, opening, step, base=0.06):
    """Shrubs, and trees that divide at the ground."""

    def build(random):
        stems = []
        for index in range(count):
            angle = 2 * np.pi * (index + random.uniform(-0.3, 0.3)) / count
            side = np.array([np.cos(angle), np.sin(angle), 0])
            top = side * opening * random.uniform(0.6, 1.1) + UP * height * random.uniform(0.7, 1.1)
            stems.append(wavy_line(side * base - UP * 0.1, top, 0.04 * height, step, random))
        return stems

    return build


def stone_pine(variant, corners, random):
    leaves = {
        "count": (3000, 3600, 4200)[variant], "reach": 2, "length": 0.62, "aspect": 0.75, "spread": 0.55, "rise": 0.55,
        "occlusion_radius": 0.9, "occlusion": 1.3, "light_share": 0.17,
    }
    # Two young trees of the plantation of Sète, then a grown one with its flat crown.
    young = {
        "stems": single_trunk(3.7, (0.3, 0.1), 0.05), "trunk_radius": 0.16,
        "crown": [(3.3, 0.9), (4.0, 2.4), (4.9, 3.1), (6.2, 2.9), (7.2, 1.9), (7.8, 0.4)],
        "attractors": 1300, "step": 0.26, "shell": 0.93, "lumps": 0.35, "thickness": 0.32, "upward": 0.05, "leaves": leaves,
    }
    if variant == 0:
        return build_tree(young, corners, random)
    if variant == 1:
        return build_tree(
            young | {
                "stems": single_trunk(4.2, (-0.45, 0.3), 0.07), "trunk_radius": 0.2,
                "crown": [(4.0, 0.8), (4.7, 2.7), (5.8, 3.4), (7.2, 3.0), (8.3, 1.8), (8.8, 0.3)],
            },
            corners, random,
        )
    return build_tree(
        young | {
            "stems": single_trunk(5.8, (0.6, -0.3), 0.09, 0.45), "trunk_radius": 0.31,
            "crown": [(8.0, 2.4), (8.8, 4.6), (9.8, 5.3), (11.0, 4.6), (12.0, 2.8), (12.5, 0.5)],
            "attractors": 1900, "step": 0.36, "upward": 0.05, "leaves": leaves | {"length": 0.8, "rise": 0.8},
        },
        corners, random,
    )


def aleppo_pine(variant, corners, random):
    leaves = {
        "count": (3200, 3800, 3400)[variant], "reach": 2, "length": 0.62, "aspect": 0.75, "spread": 0.7, "rise": 0.35,
        "occlusion_radius": 0.9, "occlusion": 1.2, "light_share": 0.17,
    }
    crowns = (
        [(2.4, 1.2), (3.6, 2.9), (5.4, 3.3), (7.2, 2.7), (8.6, 1.5), (9.2, 0.3)],
        [(3.4, 1.4), (5.0, 3.1), (7.2, 3.6), (9.4, 3.0), (11.2, 1.8), (12.0, 0.3)],
        # Bent by the wind.
        [(3.2, 1.2), (4.4, 2.8), (6.0, 3.2), (7.4, 2.4), (8.4, 0.5)],
    )
    leans = ((-0.9, 0.2), (0.7, 0.6), (1.9, -0.4))
    tops = (7.0, 9.0, 6.2)
    return build_tree(
        {
            "stems": single_trunk(tops[variant], leans[variant], 0.28), "trunk_radius": (0.17, 0.22, 0.18)[variant],
            "crown": crowns[variant], "crown_offset": np.array(leans[variant]) * 0.8,
            "attractors": 1500, "step": 0.3, "shell": 0.6, "lumps": 0.55, "lump_size": 1.2, "wander": 0.2,
            "leaves": leaves,
        },
        corners, random,
    )


def cypress(variant, corners, random):
    height, radius = ((11.0, 0.85), (9.0, 1.7))[variant]
    # A column, or the wider form with spreading branches: both stand in the vineyards of Autignac.
    profile = (
        [(0.5, 0.45), (2.0, 0.8), (5.0, 1.0), (8.0, 0.75), (10.0, 0.35), (11.0, 0.05)],
        [(0.7, 0.8), (1.6, 1.0), (3.5, 0.85), (6.0, 0.5), (8.0, 0.22), (9.0, 0.03)],
    )[variant]
    return build_tree(
        {
            "stems": single_trunk(height * 0.94, (0.05, 0), 0.03), "trunk_radius": (0.15, 0.17)[variant],
            "crown": [(level, share * radius) for level, share in profile],
            "attractors": (2600, 2400)[variant], "step": 0.2, "shell": 0.3, "lumps": (0.06, 0.25)[variant], "lump_size": 0.7, "kill": 1.4,
            "influence": 2.2, "upward": (0.55, 0.05)[variant], "tip_radius": 0.006, "thinnest": 0.011,
            "leaves": {
                "count": (4000, 4400)[variant], "reach": 3, "length": (0.72, 0.78)[variant], "aspect": 0.72, "spread": 0.35,
                "rise": (1.5, 0.35)[variant], "occlusion_radius": 0.6, "occlusion": 1.3, "light_share": 0.16,
            },
        },
        corners, random,
    )


def plane(variant, corners, random):
    height = (15.0, 12.5)[variant]
    crown = (
        [(4.6, 2.2), (6.5, 5.0), (9.5, 5.8), (12.5, 4.5), (14.3, 2.4), (15.0, 0.4)],
        [(3.6, 2.0), (5.2, 4.6), (7.6, 5.2), (10.4, 4.0), (12.0, 1.8), (12.5, 0.4)],
    )[variant]
    return build_tree(
        {
            "stems": single_trunk((4.4, 3.4)[variant], (0.25, -0.1), 0.08, 0.5), "trunk_radius": (0.36, 0.3)[variant],
            "crown": crown, "attractors": 1700, "step": 0.45, "shell": 0.55, "lumps": 0.35, "lump_size": 2.0,
            "upward": 0.12, "wander": 0.18, "tip_radius": 0.01, "thinnest": 0.02, "light_thinnest": 0.07,
            "leaves": {
                "count": (4200, 3600)[variant], "reach": 3, "length": 0.95, "aspect": 0.75, "spread": 0.7, "rise": 0.1,
                "flat": 1.2, "droop": 0.12, "occlusion_radius": 1.3, "occlusion": 1.3, "light_share": 0.17,
            },
        },
        corners, random,
    )


def tamarisk(variant, corners, random):
    height = (3.8, 3.0)[variant]
    return build_tree(
        {
            "stems": many_stems((5, 7)[variant], height * 0.45, height * 0.22, 0.18), "trunk_radius": (0.075, 0.06)[variant],
            "crown": [(0.7, 0.9), (1.5, 1.7), (height * 0.65, 1.9), (height * 0.88, 1.2), (height, 0.3)],
            "attractors": 1100, "step": 0.19, "shell": 0.4, "lumps": 0.45, "lump_size": 0.7, "upward": 0.12,
            "wander": 0.25, "tip_radius": 0.005, "thinnest": 0.008, "light_thinnest": 0.03,
            "leaves": {
                "count": (2100, 1800)[variant], "reach": 3, "length": 0.55, "aspect": 0.75, "spread": 0.5, "rise": 0.25,
                "droop": 0.3, "segments": 1, "occlusion_radius": 0.55, "occlusion": 1.0, "light_share": 0.17,
            },
        },
        corners, random,
    )


def olive(variant, corners, random):
    height = (4.6, 4.0)[variant]
    stems = (single_trunk(1.3, (0.15, 0.1), 0.12, 0.2), many_stems(4, 1.1, 0.5, 0.2, 0.14))[variant]
    return build_tree(
        {
            "stems": stems, "trunk_radius": (0.2, 0.12)[variant],
            "crown": (
                [(1.2, 0.7), (1.8, 1.9), (2.9, 2.2), (3.9, 1.6), (4.6, 0.3)],
                # Not pruned: its leaves go down to the grass.
                [(0.4, 1.4), (1.0, 2.3), (2.1, 2.5), (3.2, 1.7), (4.0, 0.4)],
            )[variant],
            "attractors": 1500, "step": 0.21, "shell": 0.6, "lumps": 0.4, "lump_size": 0.8, "wander": 0.25,
            "tip_radius": 0.005, "thinnest": 0.009, "light_thinnest": 0.035,
            "leaves": {
                "count": (3300, 3700)[variant], "reach": 3, "length": 0.42, "aspect": 0.75, "spread": 0.6, "rise": 0.4,
                "occlusion_radius": 0.55, "occlusion": 1.2, "light_share": 0.16,
            },
        },
        corners, random,
    )


def low_shrub(height, radius, stems, count, card_length, light_share=0.16, rise=0.4, trunk=0.02):
    return lambda corners, random: build_tree(
        {
            "stems": many_stems(stems, height * 0.4, radius * 0.4, 0.1, 0.05), "trunk_radius": trunk,
            "crown": [(0.05, radius * 0.85), (height * 0.35, radius), (height * 0.75, radius * 0.75), (height, radius * 0.15)],
            "attractors": 420, "step": 0.11, "shell": 0.6, "lumps": 0.4, "lump_size": 0.35, "wander": 0.3,
            "tip_radius": 0.003, "thinnest": 0.006, "light_thinnest": 0.5,
            "leaves": {
                "count": count, "reach": 4, "length": card_length, "aspect": 0.75, "spread": 0.7, "rise": rise,
                "occlusion_radius": 0.3, "occlusion": 1.3, "light_share": light_share, "center_drop": height * 0.3, "up": 0.7,
            },
        },
        corners, random,
    )


def kermes_oak(variant, corners, random):
    shapes = ((0.85, 0.75, 7, 700, 0.24), (1.25, 0.95, 9, 1000, 0.26))
    return low_shrub(*shapes[variant])(corners, random)


def mastic(variant, corners, random):
    shapes = ((1.4, 1.1, 8, 850, 0.32), (2.0, 1.4, 9, 1150, 0.36))
    return low_shrub(*shapes[variant], trunk=0.035)(corners, random)


def glasswort(variant, corners, random):
    shapes = ((0.38, 0.45, 8, 170, 0.2), (0.5, 0.6, 9, 240, 0.23))
    return low_shrub(*shapes[variant], light_share=0.2, rise=1.0, trunk=0.012)(corners, random)


def vine(variant, corners, random):
    """One plant of a trained row, 1 m long, along the X axis."""
    height = (1.55, 1.4)[variant]
    trunk = wavy_line([0, 0, -0.1], [0.03, 0, 0.62], 0.05, 0.1, random)
    arms = [wavy_line(trunk[-1], [side * 0.5, 0, 0.68], 0.02, 0.1, random) for side in (-1, 1)]
    points, parents = list(trunk), [-1] + list(range(len(trunk) - 1))
    shoots = []
    for arm in arms:
        parent = len(trunk) - 1
        for index, point in enumerate(arm[1:]):
            points.append(point)
            parents.append(parent)
            parent = len(points) - 1
            shoots.append((point, parent))
    for start, parent in shoots:
        top = start + [random.normal(0, 0.06), random.normal(0, 0.12), (height - 0.72) * random.uniform(0.75, 1.1)]
        for point in wavy_line(start, top, 0.04, 0.12, random)[1:]:
            points.append(point)
            parents.append(parent)
            parent = len(points) - 1
    skeleton = Skeleton(np.array(points), np.array(parents))
    skeleton.compute_radii(0.0045, 0.035)
    options = {
        "count": (190, 150)[variant], "reach": 5, "length": 0.4, "aspect": 0.75, "spread": 0.75, "rise": 0.3, "flat": 0.6,
        "occlusion_radius": 0.35, "occlusion": 1.1, "lowest": 0.6,
    }
    cards = leaf_cards(skeleton, height, options, random)
    detailed, light = Mesh(), Mesh()
    add_bark(detailed, skeleton, height, 0.007, detailed_sides, random)
    add_cards(detailed, cards, corners, 1, 0.15)
    add_bark(light, skeleton, height, 0.028, light_sides, random, skipped=2)
    add_cards(light, cards.reduced(0.2, 1.65, random), corners)
    return detailed.joined(), light.joined()


def reed(variant, corners, random):
    """A clump one metre wide. Its cards stand up and bend with the wind."""
    count, height = ((22, 2.7), (18, 2.2))[variant]
    angles = random.uniform(0, 2 * np.pi, count)
    distances = 0.5 * np.sqrt(random.uniform(0, 1, count))
    origins = np.stack([np.cos(angles) * distances, np.sin(angles) * distances, np.full(count, -0.05)], 1)
    turns = np.pi * (np.arange(count) + random.uniform(0, 1, count)) / count * 3
    acrosses = np.stack([np.cos(turns), np.sin(turns), np.zeros(count)], 1)
    alongs = normalized(origins * [0.16, 0.16, 0] + random.normal(0, 0.05, (count, 3)) * [1, 1, 0] + UP)
    lengths = height * random.uniform(0.78, 1.1, count)
    cards = Cards(
        origins, alongs, acrosses, lengths, lengths * 0.1875, normalized(UP + origins * [0.9, 0.9, 0] + random.normal(0, 0.06, (count, 3))),
        random.integers(0, 4, count), card_occlusion(origins + UP * height * 0.5, 0.6, 0.35, 0.6), np.full(count, 0.55), random.uniform(0, 1, count),
    )
    detailed, light = Mesh(), Mesh()
    add_cards(detailed, cards, corners, 4, 0.06)
    add_cards(light, cards.reduced(0.32, 1.0, random), corners, 1)
    light.positions[0][:, :2] *= 1.25
    return detailed.joined(), light.joined()


def leaf_texture(draw, cell_height, bark, cells=(2, 2)):
    return {"draw": draw, "cell_height": cell_height, "bark": bark, "cells": cells}


def bark(kind, *colors, cells=None):
    return {"kind": kind, "colors": colors, "cells": cells}


# Name, function, number of variants, size of the impostor images, and texture.
SPECIES = [
    ("stone_pine", stone_pine, 3, 1024, leaf_texture(
        textures.pine(0.115, linear(112, 132, 66), WOOD, 7, 62, 0.75), 0.62,
        bark("plates", (158, 118, 92), (134, 108, 92), (62, 42, 34), cells=(13, 15)))),
    ("aleppo_pine", aleppo_pine, 3, 1024, leaf_texture(
        textures.pine(0.085, linear(130, 146, 70), linear(130, 118, 102), 9, 62, 0.35), 0.62,
        bark("plates", (166, 154, 140), (138, 118, 102), (84, 66, 56), cells=(17, 18)))),
    ("cypress", cypress, 2, 1024, leaf_texture(
        textures.cypress(linear(70, 86, 48), linear(92, 78, 54)), 0.5,
        bark("fibres", (128, 112, 96), (104, 84, 68), (62, 50, 42)))),
    ("plane", plane, 2, 1024, leaf_texture(
        textures.lobed(0.19, linear(94, 122, 56), linear(130, 120, 84), 17, 5, 0.42, 0.05), 0.85,
        bark("patches", (206, 194, 160), (150, 146, 112), (128, 114, 94)))),
    ("tamarisk", tamarisk, 2, 512, leaf_texture(
        textures.tamarisk(linear(116, 130, 92), linear(118, 88, 72)), 0.5,
        bark("fibres", (128, 106, 92), (98, 76, 66), (58, 46, 40)))),
    ("olive", olive, 2, 512, leaf_texture(
        textures.small_leaves(0.062, 0.013, [(linear(104, 118, 82), 0.62), (linear(166, 174, 150), 0.38)], linear(140, 132, 112), 8, 11), 0.42,
        bark("fibres", (142, 134, 122), (112, 102, 92), (62, 54, 48)))),
    ("kermes_oak", kermes_oak, 2, 512, leaf_texture(
        textures.small_leaves(0.024, 0.014, [(linear(84, 106, 46), 0.8), (linear(126, 134, 62), 0.2)], linear(136, 122, 104), 7, 6, 1.0, 0.16), 0.24,
        bark("fibres", (142, 134, 124), (118, 108, 98), (76, 68, 60)))),
    ("mastic", mastic, 2, 512, leaf_texture(
        textures.small_leaves(0.03, 0.011, [(linear(78, 104, 46), 0.86), (linear(140, 92, 52), 0.14)], linear(120, 82, 58), 8, 9), 0.3,
        bark("fibres", (128, 114, 100), (102, 88, 78), (64, 54, 48)))),
    ("vine", vine, 2, 512, leaf_texture(
        textures.lobed(0.15, linear(92, 124, 50), linear(134, 124, 70), 16, 5, 0.25, 0.09), 0.5,
        bark("fibres", (108, 88, 74), (80, 64, 54), (44, 36, 32)))),
    ("reed", reed, 2, 512, leaf_texture(
        textures.reed(linear(124, 138, 72), linear(196, 176, 126), linear(166, 146, 124)), 2.7,
        bark("fibres", (196, 176, 126), (170, 150, 104), (120, 104, 74)), cells=(4, 1))),
    ("glasswort", glasswort, 2, 512, leaf_texture(
        textures.glasswort(linear(126, 140, 68), linear(152, 88, 66), linear(140, 124, 104)), 0.22,
        bark("fibres", (142, 126, 108), (118, 102, 88), (76, 66, 58)))),
]
