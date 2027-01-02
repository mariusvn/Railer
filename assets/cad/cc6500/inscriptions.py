"""Numbers and small signs, only in the sculpted model. No monogram, no coat of arms: plain letters."""

from ..bb26000.markings import write
from .ends import NUMBER_PLATE
from .shell import *

NUMBER = "6530"
INK, YELLOW = "marking_black", "marking_yellow"


def reader(face, depth=0, lean=0.0, foot=0):
    """From the axes of somebody who reads from outside, letters leaning to the right if wanted."""
    sign = -1 if face.is_reversed else 1
    return lambda a, b, out: face.place(sign * (a + lean * (b - foot)), b, depth + out)


def text(mesh, face, first, foot, height, words, ink, lean=0.0, **more):
    """`first` is along the side as the reader goes."""
    write(mesh, reader(face, 0, lean, foot), first, foot, height, words, ink, rows=(), **more)


def on_body():
    """Each side reads the operator first, then the number beside the air intake."""
    mesh = FacetMesh()
    for side in SIDES:
        face = side_face(side, HALF_WIDTH)
        if side < 0:
            # The reader goes towards the nose: the intake is on this side.
            text(mesh, face, 3060, 1552, 176, f"CC-{NUMBER}", INK, 0.2, weight=0.03)
            text(mesh, face, 6830, 1206, 40, "NIMES", YELLOW, weight=0.02)
            frame_(mesh, face, 6800, 7060, 1190, 1262)
            spots = (4220, 6480)
        else:
            text(mesh, face, -4090, 1552, 176, "SNCF", INK, 0.2, weight=0.03)
            for row, words in enumerate(("V 97t", "M 67t", "V+E 147t")):
                text(mesh, face, -7220, 1462 - 62 * row, 34, words, YELLOW, weight=0.02)
            text(mesh, face, -7220, 1206, 74, "116t", YELLOW, weight=0.03)
            spots = (-6900, -5120)
        for a in spots:
            lifting_mark(mesh, face, a, 1200)
    return mesh


def frame_(mesh, face, a0, a1, b0, b1, size=5):
    sign = -1 if face.is_reversed else 1
    outer = line(sign * a0, sign * a1, b0, b1)
    face.sheet(mesh, YELLOW, outer.difference(outer.buffer(-size, join_style="mitre")), depth=-1)


def lifting_mark(mesh, face, a, b):
    """Small triangle under a bar: a place for the jack."""
    sign = -1 if face.is_reversed else 1
    face.sheet(mesh, YELLOW, Polygon([(sign * (a - 28), b), (sign * (a + 12), b), (sign * (a - 8), b + 34)]), depth=-1)
    face.sheet(mesh, YELLOW, Polygon([(sign * (a - 20), b + 44), (sign * (a + 96), b + 14), (sign * (a + 99), b + 24), (sign * (a - 17), b + 54)]), depth=-1)


def on_cab():
    mesh = FacetMesh()
    for side in SIDES:
        face = body_face(side)
        first = 8930 if side < 0 else -9060
        text(mesh, face, first, 1034, 26, "EXTREMITE", YELLOW, weight=0.03)
        lifting_mark(mesh, face, 9010 if side < 0 else -9100, 1246)
    return mesh


def on_end():
    mesh = FacetMesh()
    x0, x1, z0, z1 = NUMBER_PLATE
    spaced = front_face(-9648)
    step = 112
    for k, digit in enumerate(NUMBER):
        write(mesh, lambda a, b, out: spaced.place(a, b, out - 2.2), (k - 1.5) * step, (z0 + z1) / 2 - 47, 94, digit, "plate_rim", is_centred=True, weight=0.03, rows=())
    return mesh


def cab_number(number):
    """The digit of a cab, on both sides."""
    mesh = FacetMesh()
    for side in SIDES:
        write(mesh, reader(body_face(side, 1.5)), 8296 if side < 0 else -8296, 1584, 118, number, "number_dark", is_centred=True, weight=0.02, rows=())
    return mesh
