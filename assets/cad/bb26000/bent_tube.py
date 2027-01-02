"""Tubes bent like real ones: straight lengths joined by arcs."""

import math

from ..shared.facets import subtract, unit
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import roundness, swept


def bent_tube(mesh, material, corners, radius, bend=50, sides=10, fine_steps=None):
    steps = 2 if detail_shapes.is_coarse else fine_steps or (3 if detail_shapes.is_lean else 5)
    path = [tuple(corners[0])]
    for before, corner, after in zip(corners, corners[1:], corners[2:]):
        first, second = unit(subtract(before, corner)), unit(subtract(after, corner))
        reach = min(bend, 0.48 * math.dist(before, corner), 0.48 * math.dist(corner, after))
        start, end = (tuple(c + d * reach for c, d in zip(corner, direction)) for direction in (first, second))
        for k in range(steps + 1):
            t = k / steps
            path.append(tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in zip(start, corner, end)))
    path.append(tuple(corners[-1]))
    swept(mesh, material, path, [radius] * len(path), roundness(sides, 4))
