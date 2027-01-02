"""Shapes shared by the parts of the saloons: curved sheets, cushions, the wall that follows the skin.

Every builder takes a level of detail. The sculpted model, which only the bakes see, is the same code with finer steps and
the small things that the texture shows.
"""

import math

from shapely.geometry import Point, Polygon, box

from ..bb26000.sheets import Sheet
from ..bb63500.surfaces import Face
from ..freight_wagons.inscriptions import Board
from ..shared.facets import FacetMesh, cross, dot, subtract
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import chamfered_box, loft, rounded_outline, smooth_path
from ..z27500.saloon_shapes import rounded
from .dimensions import *
from .saloon_layout import AISLE, LINING
from .skin import area, groove, heads, sheet, skin_place

# The lining seen from the room: `depth` goes into the wall.
INNER = Face(lambda s, t, depth=0: skin_place(s, t, LINING - depth), is_reversed=True)
# Finishes of the lean model that give a part fewer texels, see ENLARGED in freight_wagons/assemble.py.
HALF_DENSITY, HIDDEN = "tarpaulin_inside", "hidden_steel"


def is_sculpted():
    return not detail_shapes.is_lean


def coarse_finish(material, lean=HALF_DENSITY):
    return material if is_sculpted() else lean


def steps(level, lean=3, sculpted=8):
    return sculpted if is_sculpted() else lean if level == 0 else 1


def nothing():
    """A node needs something at each level: one triangle too small to be seen."""
    mesh = FacetMesh()
    mesh.polygon("regio_wall", [(0, 0, 1500), (2, 0, 1500), (0, 2, 1500)])
    return mesh


def surface(mesh, material, rings, eye, is_closed=False):
    """Skin between rings of as many points, seen from `eye`. `material` is a name, or a function of the strip and the ring."""
    quads, seen = [], 0
    for index, (first, second) in enumerate(zip(rings, rings[1:])):
        for strip in range(len(first) - (0 if is_closed else 1)):
            following = (strip + 1) % len(first)
            quad = [first[strip], first[following], second[following], second[strip]]
            seen += dot(cross(subtract(quad[2], quad[0]), subtract(quad[3], quad[1])), subtract(eye, quad[0]))
            quads.append((material(strip, index) if callable(material) else material, quad))
    for finish, quad in quads:
        mesh.patch(finish, quad if seen > 0 else quad[::-1])


def along_car(mesh, material, profile, s0, s1, eye):
    """Sheet with one (x, z) profile."""
    surface(mesh, material, [[(x, s, z) for x, z in profile] for s in (s0, s1)], eye)


def upright(mesh, material, shape, s, to_rear, paints=(), sculpted=None):
    """Flat wall across the car. `shape` is in (x, z)."""
    drawn = Sheet(material, shape) if not isinstance(shape, Sheet) else shape
    for paint, place in paints if is_sculpted() else ():
        drawn.paint(paint, place)
    drawn.build(mesh, lambda x, z: (x, s, z), reverse=to_rear)


def side_wall(mesh, material, shape, x, to_left, paints=()):
    """Flat wall along the car. `shape` is in (s, z), `to_left` when it is seen from larger x."""
    drawn = Sheet(material, shape)
    for paint, place in paints if is_sculpted() else ():
        drawn.paint(paint, place)
    drawn.build(mesh, lambda s, z: (x, s, z), reverse=not to_left)


def level_plate(mesh, material, shape, z, is_up, paints=()):
    """Flat floor or ceiling. `shape` is in (x, s)."""
    drawn = Sheet(material, shape)
    for paint, place in paints if is_sculpted() else ():
        drawn.paint(paint, place)
    drawn.build(mesh, lambda x, s: (x, s, z), reverse=not is_up)


def pillow_box(mesh, level, material, x_range, y_range, z_range, radius=20, axis="z"):
    """Block with round corners around one axis, and its two ends softened."""
    limits = {"x": x_range, "y": y_range, "z": z_range}
    first, second = {"z": ("x", "y"), "x": ("y", "z"), "y": ("x", "z")}[axis]
    low, high = sorted(limits[axis])
    rim = min(radius * 0.4, (high - low) * 0.3)
    place = {"z": lambda a, b, c: (a, b, c), "x": lambda a, b, c: (c, a, b), "y": lambda a, b, c: (a, c, b)}[axis]

    def ring(c, inset):
        (a0, a1), (b0, b1) = sorted(limits[first]), sorted(limits[second])
        return [place(a, b, c) for a, b in rounded_outline(a0 + inset, a1 - inset, b0 + inset, b1 - inset, radius, steps(level, 2, 8))]

    rings = [ring(low, rim), ring(low + rim, 0), ring(high - rim, 0), ring(high, rim)] if level == 0 else [ring(low, 0), ring(high, 0)]
    loft(mesh, material, rings)


def rail(mesh, level, points, radius, material="regio_rail", sides=8, bend=90):
    """Round handrail with bent corners."""
    if level:
        return
    path = rounded(points, bend, 8 if is_sculpted() else 3)
    detail_shapes.swept(mesh, material, path, [radius] * len(path), 16 if is_sculpted() else sides)


def curve(points):
    """Smooth line through (u, z) points, as a function from 0 to 1 that gives a place and the direction across it."""
    path = smooth_path([(a, b, 0) for a, b in points], 12)
    lengths = [0]
    for a, b in zip(path, path[1:]):
        lengths.append(lengths[-1] + math.dist(a, b))

    def at(share):
        target = min(max(share, 0), 1) * lengths[-1]
        index = next((k for k, value in enumerate(lengths[1:]) if value >= target - 1e-9), len(lengths) - 2)
        a, b = path[index], path[index + 1]
        part = (target - lengths[index]) / max(lengths[index + 1] - lengths[index], 1e-9)
        before, after = path[max(index - 1, 0)], path[min(index + 2, len(path) - 1)]
        size = math.dist(before, after)
        return (a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part), ((after[1] - before[1]) / size, -(after[0] - before[0]) / size)

    return at


def section(half, radius, side, bulge):
    """Cross-section of a cushion, from one side to the other: (x, how far it stands out). Its edges turn round."""
    flat = [0.02 * k for k in range(51)] if is_sculpted() else [1] if detail_shapes.is_coarse else [0.42, 0.95]
    turns = [90 * k / 10 for k in range(1, 11)] if is_sculpted() else [] if detail_shapes.is_coarse else [36, 72]
    inner = half - radius
    points = [(inner * share, bulge(inner * share / half)) for share in flat]
    edge = bulge(inner / half)
    points += [(inner + radius * math.sin(math.radians(turn)), edge - radius * (1 - math.cos(math.radians(turn)))) for turn in turns]
    points.append((half, edge - side))
    mirrored = [(-x, out) for x, out in points[::-1] if x]
    return mirrored + points


def shares(lean, sculpted=70):
    return [k / sculpted for k in range(sculpted + 1)] if is_sculpted() else [lean[0], lean[-1]] if detail_shapes.is_coarse else list(lean)


def dent(value, place, width):
    return math.exp(-(((value - place) / width) ** 2))


def sign(mesh, place, a, b, width, height, ink, words="", letters="regio_sign_white"):
    """Small plate with round corners and a word, only baked."""
    if is_sculpted():
        board = Board(mesh, place, letters)
        board.area(Polygon(rounded_outline(a, a + width, b, b + height, min(width, height) * 0.18, 4)), ink, 1.0)
        if words:
            board.text(a + width / 2, b + height * 0.28, height * 0.46, words, lift=1.8, is_centred=True)


def screws(mesh, place, points, radius=7):
    if is_sculpted():
        board = Board(mesh, place, "regio_steel")
        for a, b in points:
            board.area(Point(a, b).buffer(radius), lift=1.2)
            board.area(Point(a, b).buffer(radius * 0.45), "regio_slot", 1.8)


def panel_line(mesh, place, shape, width=4, ink="regio_joint"):
    """Joint around a hatch or a panel, only baked."""
    if is_sculpted():
        Board(mesh, place).area(shape.buffer(width / 2).difference(shape.buffer(-width / 2)), ink, 0.8)


__all__ = [name for name in globals() if not name.startswith("__")]
