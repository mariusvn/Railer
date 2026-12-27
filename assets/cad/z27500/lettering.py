"""Painted lettering and signs as thin facets: sharp at any distance and independent of the livery.

A glyph is a list of strokes on a grid 4 wide and 6 high. `place(s, z, depth)` puts a point on the
painted surface, as in car_body.py. `reading` is 1 when the text runs towards greater `s`, else -1:
the right side of a car is modelled as a mirrored left side.
"""

import math

LIFT = -1.5
GLYPHS = {
    "0": "10 30 41 45 36 16 05 01 10", "1": "04 26 20", "2": "05 16 36 45 44 00 40", "3": "05 16 36 45 44 33 13|33 42 41 30 10 01",
    "4": "30 36 02 42", "5": "46 06 03 33 42 41 30 10 01", "6": "45 36 16 05 01 10 30 41 42 33 13 02", "7": "06 46 10",
    "8": "13 04 05 16 36 45 44 33 13 02 01 10 30 41 42 33", "9": "01 10 30 41 45 36 16 05 04 13 33 44", "A": "00 26 40|12 32",
    "B": "00 06 36 45 44 33 03|33 42 41 30 00", "C": "41 30 10 01 05 16 36 45", "D": "00 06 26 45 41 20 00", "E": "40 00 06 46|03 33",
    "F": "00 06 46|03 33", "G": "45 36 16 05 01 10 30 41 43 23", "H": "00 06|40 46|03 43", "I": "20 26", "J": "01 10 30 41 46",
    "K": "00 06|46 03 40", "L": "06 00 40", "M": "00 06 23 46 40", "N": "00 06 40 46", "O": "10 30 41 45 36 16 05 01 10",
    "P": "00 06 36 45 44 33 03", "Q": "10 30 41 45 36 16 05 01 10|22 40", "R": "00 06 36 45 44 33 03|23 40", "S": "01 10 30 41 42 33 13 04 05 16 36 45",
    "T": "20 26|06 46", "U": "06 01 10 30 41 46", "V": "06 20 46", "W": "06 10 23 30 46", "X": "00 46|06 40", "Y": "06 23 46|23 20",
    "Z": "06 46 00 40", "-": "13 33", ".": "20 21", ",": "21 10", "/": "00 46", ":": "11 12|14 15", "(": "36 24 22 30", ")": "16 24 22 10",
    "m": "00 04|03 14 23 20|23 34 43 40", "t": "26 21 30 40|14 34", ">": "03 43|24 43 22", "<": "03 43|24 03 22", " ": "",
}  # fmt: skip


def strokes(character):
    for line in GLYPHS[character].split("|") if GLYPHS[character] else ():
        yield [(int(code[0]), int(code[1])) for code in line.split()]


def stroke(mesh, material, place, points, width):
    """Line of constant width along (s, z) points."""
    for (a, b), (c, d) in zip(points, points[1:]):
        length = math.hypot(c - a, d - b)
        if length < 1e-6:
            continue
        along, up = (c - a) / length * width / 2, (d - b) / length * width / 2
        a, b, c, d = a - along * 0.6, b - up * 0.6, c + along * 0.6, d + up * 0.6
        corners = [(a + up, b - along), (c + up, d - along), (c - up, d + along), (a - up, b + along)]
        mesh.patch(material, [place(s, z, LIFT) for s, z in corners])


def text_width(string, height):
    return (len(string) * 5.6 - 1.6) * height / 6


def text(mesh, place, s, z, height, string, material="marking_white", reading=1, weight=0.75, is_centred=True):
    """`s` is the middle of the text, or its first edge, and `z` its bottom."""
    unit = height / 6
    start = -text_width(string, height) / 2 if is_centred else 0
    for index, character in enumerate(string):
        for line in strokes(character):
            points = [(s + reading * (start + (index * 5.6 + x) * unit), z + y * unit) for x, y in line]
            stroke(mesh, material, place, points, weight * unit)


def filled(mesh, material, place, points, reading=1, origin=(0, 0)):
    corners = [place(origin[0] + reading * s, origin[1] + z, LIFT) for s, z in points]
    mesh.patch(material, corners if reading > 0 else corners[::-1])


def outline(mesh, place, first, last, low, high, width=4, material="marking_white"):
    points = [(first, low), (last, low), (last, high), (first, high), (first, low)]
    stroke(mesh, material, place, points, width)


def lifting_point(mesh, place, s, z, size=60, material="marking_white"):
    """Jacking point of the body: a bar on a triangle."""
    filled(mesh, material, place, [(-size / 2, size * 0.72), (size / 2, size * 0.72), (size / 2, size * 0.86), (-size / 2, size * 0.86)], 1, (s, z))
    filled(mesh, material, place, [(-size * 0.26, 0), (size * 0.26, 0), (0, size * 0.5)], 1, (s, z))


def air_spring_sign(mesh, place, s, z, size=70, material="marking_white"):
    """Place of an air spring behind the skirt."""
    for low in (0, 0.62):
        filled(mesh, material, place, [(-size / 2, low * size), (size / 2, low * size), (size / 2, (low + 0.09) * size), (-size / 2, (low + 0.09) * size)], 1, (s, z))
    for low in (0.13, 0.37):
        waist = [(-0.4, low), (0.4, low), (0.48, low + 0.1), (0.4, low + 0.2), (-0.4, low + 0.2), (-0.48, low + 0.1)]
        filled(mesh, material, place, [(a * size, b * size) for a, b in waist], 1, (s, z))


def electric_warning(mesh, place, s, z, size=110):
    """Yellow triangle with a black flash."""
    height = size * 0.87
    filled(mesh, "marking_dark", place, [(-size / 2, 0), (size / 2, 0), (0, height)], 1, (s, z))
    above = lambda along, up, depth: place(along, up, depth - 0.8)
    filled(mesh, "marking_yellow", above, [(-size * 0.4, size * 0.055), (size * 0.4, size * 0.055), (0, height * 0.88)], 1, (s, z))
    top = lambda along, up, depth: place(along, up, depth - 1.6)
    flash = [(0.03, 0.62), (-0.09, 0.36), (0.02, 0.4), (-0.05, 0.13)]
    stroke(mesh, "marking_dark", top, [(s + a * size, z + b * size) for a, b in flash], size * 0.045)
