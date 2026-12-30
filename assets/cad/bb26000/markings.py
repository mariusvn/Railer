"""Numbers and small texts of the locomotive, cut from the outlines of a font: sharp at any distance."""

from functools import lru_cache
from pathlib import Path

import shapely
from shapely.geometry import Polygon

from ..shared.facets import FacetMesh
from .locomotive_dimensions import *
from .sheets import ROWS, Sheet, polygons_of

FONT = Path("C:/Windows/Fonts/arial.ttf")
NUMBER = "26165"
LIFT = -1.2


@lru_cache(maxsize=None)
def font():
    from fontTools.ttLib import TTFont

    return TTFont(FONT)


def flattened(commands, steps=5):
    """Closed outlines of a glyph."""
    outlines, current = [], []
    for name, points in commands:
        if name == "moveTo":
            current = [points[0]]
        elif name == "lineTo":
            current.append(points[0])
        elif name == "qCurveTo":
            start = current[-1]
            controls = list(points[:-1])
            ends = [tuple((a + b) / 2 for a, b in zip(p, q)) for p, q in zip(controls, controls[1:])] + [points[-1]]
            for control, end in zip(controls, ends):
                current += [tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in zip(start, control, end)) for t in (k / steps for k in range(1, steps + 1))]
                start = end
        elif name == "closePath":
            outlines.append(current)
    return outlines


@lru_cache(maxsize=None)
def words(string, height, weight=0.0):
    """Outline of a text, from its first edge and its foot. `height` is that of a capital."""
    from fontTools.pens.recordingPen import DecomposingRecordingPen

    glyphs, names = font().getGlyphSet(), font().getBestCmap()
    scale = height / font()["OS/2"].sCapHeight
    result, position = Polygon(), 0
    for character in string:
        glyph = glyphs[names[ord(character)]]
        pen = DecomposingRecordingPen(glyphs)
        glyph.draw(pen)
        shape = Polygon()
        for outline in flattened(pen.value):
            shape = shape.symmetric_difference(Polygon([((x + position) * scale, y * scale) for x, y in outline]).buffer(0))
        result = result.union(shape)
        position += glyph.width
    return (result.buffer(weight * height) if weight else result), position * scale


def write(mesh, place, first, foot, height, string, material="number_dark", is_centred=False, weight=0.0, rows=ROWS):
    shape, width = words(string, height, weight)
    shape = shapely.affinity.translate(shape, first - (width / 2 if is_centred else 0), foot)
    for polygon in polygons_of(shape):
        Sheet(material, polygon).build(mesh, lambda a, b: place(a, b, LIFT), rows)


def end_markings():
    """Numbers of the locomotive, the same at both ends."""
    mesh = FacetMesh()
    write(mesh, front, 0, 1642, 116, NUMBER, "marking_white", is_centred=True, weight=0.012, rows=())
    left, right = FacetMesh(), FacetMesh()
    # On the left side a text runs towards the rear, on the right one towards the front.
    turned = lambda a, b, depth: side(-a, b, depth)
    write(left, side, -7060, 1345, 195, f"1{NUMBER}", weight=0.01)
    write(right, turned, 6300, 1345, 195, f"1{NUMBER}", weight=0.01)
    mesh.add(left)
    mesh.add(right.mapped(lambda p: (-p[0], p[1], p[2])))
    return mesh


def cab_number(number):
    """The only marking that is not baked: both ends share their texture."""
    left, right = FacetMesh(), FacetMesh()
    write(left, side, -7360, 1150, 130, number)
    write(right, lambda a, b, depth: side(-a, b, depth), 7270, 1150, 130, number)
    return left.add(right.mapped(lambda p: (-p[0], p[1], p[2])))


def side_markings():
    """Maker's plate of both sides, masses and brake data of the left one."""
    mesh = FacetMesh()
    for index in range(2):
        half = FacetMesh()
        plate = Sheet("gutter_aluminium", [(-157, 1218), (157, 1218), (157, 1380), (-157, 1380)])
        plate.build(half, lambda y, z: side(y, z, -4))
        for a, b in (((-157, 1380), (157, 1380)), ((157, 1218), (-157, 1218))):
            half.patch("gutter_aluminium", [side(*a, 0), side(*a, -4), side(*b, -4), side(*b, 0)])
        write(half, lambda y, z, depth: side(y, z, depth - 4), 0, 1300, 22, "TRACTION 5600 kW", is_centred=True)
        write(half, lambda y, z, depth: side(y, z, depth - 4), 0, 1250, 16, "BOGIES A UN MOTEUR", is_centred=True)
        if index == 0:
            for row, string in enumerate(("V  111 t", "M  58 t", "V+E 111 t")):
                write(half, side, -1650, 1500 - row * 58, 32, string)
            write(half, side, -1650, 1290, 52, "90 t", weight=0.01)
        mesh.add(half if index == 0 else half.half_turned())
    return mesh
