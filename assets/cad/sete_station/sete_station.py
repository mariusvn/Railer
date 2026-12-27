"""Passenger building of Sète station. Sources and confidence: REFERENCES.md.

`b` is measured from the middle of the main block, positive towards the forecourt. `h` 0 is the top of the rail.
"""

import math
from pathlib import Path

from cad import export, model

from structure_shapes import (
    Structure, arc, arch_ring, arched, box, polyhedron, prism, round_bar,
)  # fmt: skip

RAW_EXPORTS = Path(__file__).resolve().parents[3] / "build/cad"

FORECOURT, PLATFORM, FOUNDATION = 0.40, 0.55, -0.3
HALF_LENGTH = 48.8
REAR, FRONT, CENTRE_FRONT = -5.2, 5.1, 9.3
CENTRE_HALF_WIDTH = 11.85
WALL = 0.6
CORNICE_BOTTOM, CORNICE_TOP = 7.2, 7.7

WING_ARCHES = [13.9 + 3.95 * index for index in range(9)]
CENTRE_ARCHES = (-9.14, -4.9, 0, 4.9, 9.14)
PLATFORM_ARCHES = [3.928 * index for index in range(-12, 13)]
WING_PILASTERS = (35.63, 39.58, 43.53)
WING_PEDIMENT = 41.55
# (half width, sill, crown, width of the stone frame)
WING_OPENING = (1.02, FORECOURT, 5.35, 0.38)
CENTRE_OPENING = (1.10, FORECOURT, 5.60, 0.42)
PLATFORM_OPENING = (0.925, PLATFORM, 4.75, 0.37)

LETTER_STROKES = {
    "G": [(0.9, 0.85, 0.5, 1), (0.5, 1, 0.1, 0.75), (0.1, 0.75, 0.1, 0.25), (0.1, 0.25, 0.5, 0), (0.5, 0, 0.9, 0.15),
          (0.9, 0.15, 0.9, 0.48), (0.9, 0.48, 0.55, 0.48)],
    "A": [(0, 0, 0.5, 1), (0.5, 1, 1, 0), (0.2, 0.35, 0.8, 0.35)],
    "R": [(0.1, 0, 0.1, 1), (0.1, 1, 0.75, 0.95), (0.75, 0.95, 0.75, 0.5), (0.75, 0.5, 0.1, 0.48), (0.4, 0.48, 0.85, 0)],
    "E": [(0.1, 0, 0.1, 1), (0.1, 1, 0.7, 1), (0.1, 0.52, 0.65, 0.52), (0.1, 0, 0.7, 0)],
    "D": [(0.1, 0, 0.1, 1), (0.1, 1, 0.55, 0.97), (0.55, 0.97, 0.9, 0.5), (0.9, 0.5, 0.55, 0.03), (0.55, 0.03, 0.1, 0)],
    "S": [(0.75, 0.88, 0.45, 1), (0.45, 1, 0.15, 0.78), (0.15, 0.78, 0.75, 0.3), (0.75, 0.3, 0.45, 0),
          (0.45, 0, 0.1, 0.13)],
    "T": [(0.45, 0, 0.45, 1), (0.05, 1, 0.85, 1)],
}  # fmt: skip


class Facade:
    """A wall in the plane of `axis`, whose outer face looks along `outwards` (1 or -1)."""

    def __init__(self, structure, axis, face, outwards, level):
        self.structure, self.axis, self.face, self.outwards, self.level = structure, axis, face, outwards, level
        self.steps = (16, 5, 3)[level]

    def depth(self, proud, inwards):
        return sorted((self.face + self.outwards * proud, self.face - self.outwards * inwards))

    def slab(self, material, across, heights, proud, inwards=0.1):
        ranges = (across, self.depth(proud, inwards)) if self.axis == "b" else (self.depth(proud, inwards), across)
        self.structure.add(material, box(*ranges, heights))

    def plate(self, material, outline, proud, inwards, holes=()):
        self.structure.add(material, prism(self.axis, outline, self.depth(proud, inwards), holes))

    def wall(self, material, across, heights, openings, opening):
        """Wall with its openings, stone frames and joinery."""
        half_width, sill, crown, frame = opening
        outline = [(across[0], heights[0]), (across[1], heights[0]), (across[1], heights[1]), (across[0], heights[1])]
        overlap = frame - 0.05
        holes = [arched(centre, half_width + overlap, sill, crown + overlap, self.steps) for centre in openings]
        self.plate(material, outline, 0, WALL, holes if self.level < 2 else ())
        for centre in openings:
            if self.level == 2:
                self.plate("window_dark", arched(centre, half_width, sill, crown, self.steps), 0.03, 0.02)
                continue
            self.plate("grey_stone" if material == "render_ochre" else "limestone",
                       arch_ring(centre, half_width, sill, crown, frame, self.steps), 0.06, WALL - 0.03)  # fmt: skip
            self.window(centre, half_width, sill, crown)

    def window(self, centre, half_width, sill, crown):
        springing = crown - half_width
        recess = 0.38
        left, right = centre - half_width, centre + half_width
        bar = lambda across, heights, thickness=0.035: self.slab(
            "joinery", across, heights, -recess + thickness, recess + thickness
        )
        self.plate("glass", arched(centre, half_width, sill, crown, self.steps), -recess + 0.01, recess + 0.01)
        bar((left, right), (sill, sill + 1.05), 0.04)
        bar((left, right), (springing - 0.55, springing), 0.05)
        bar((centre - 0.07, centre + 0.07), (sill, springing), 0.05)
        if self.level:
            return
        frame = arch_ring(centre, half_width - 0.09, sill, crown - 0.09, 0.09, self.steps)
        self.plate("joinery", frame, -recess + 0.05, recess + 0.05)
        for offset in (-half_width / 2, half_width / 2):
            bar((centre + offset - 0.02, centre + offset + 0.02), (sill + 1.05, crown - 0.18))
        glazed = springing - 0.55 - sill - 1.05
        for share in (0.25, 0.5, 0.75):
            height = sill + 1.05 + share * glazed
            bar((left, right), (height - 0.02, height + 0.02))
        bar((left + 0.12, right - 0.12), (springing + 0.42, springing + 0.46))

    def plinth(self, across, openings, opening, top, material="limestone"):
        half_width, sill, _, frame = opening
        edges = [across[0]]
        for centre in openings:
            edges += [centre - half_width - frame, centre + half_width + frame]
        edges.append(across[1])
        for start, end in zip(edges[::2], edges[1::2]):
            self.slab(material, (start, end), (FOUNDATION, top), 0.05)

    def pilaster(self, centre, width, proud=0.13):
        self.slab("limestone", (centre - width / 2, centre + width / 2), (FOUNDATION, 6.35), proud)
        if self.level < 2:
            wide = width / 2 + 0.08
            self.slab("limestone", (centre - wide, centre + wide), (FOUNDATION, 1.35), proud + 0.08)
            self.slab("limestone", (centre - wide, centre + wide), (6.05, 6.3), proud + 0.1)

    def entablature(self, across, ends=0):
        """`ends` extends the mouldings past the ends of the wall, to turn the corners."""
        layers = [(6.35, 7.0, 0.09), (7.0, CORNICE_BOTTOM + 0.2, 0.24), (CORNICE_BOTTOM + 0.2, CORNICE_TOP, 0.45)]
        for bottom, top, proud in layers if self.level < 2 else [(6.35, 7.1, 0.09), (7.1, CORNICE_TOP, 0.45)]:
            self.slab("limestone", (across[0] - ends * proud, across[1] + ends * proud), (bottom, top), proud, WALL - 0.05)

    def segmental_pediment(self, centre, half_width, rise, base=CORNICE_TOP, band=0.36):
        radius = (half_width**2 + rise**2) / (2 * rise)
        half_angle = 57.2958 * math.asin(half_width / radius)
        middle = (centre, base + rise - radius)
        steps = (12, 6, 3)[self.level]
        outer = arc(middle, radius, 90 + half_angle, 90 - half_angle, steps)
        if self.level == 2:
            self.plate("limestone", outer, 0.45, 0.6)
            return
        inner = arc(middle, radius - band, 90 - half_angle * 0.93, 90 + half_angle * 0.93, steps)
        self.plate("limestone", outer + inner, 0.5, 0.9)
        self.plate("limestone", inner, 0.05, 0.6)


def word(structure, text, x, base, height, plane):
    for letter in text:
        if letter != " ":
            for x0, h0, x1, h1 in LETTER_STROKES[letter]:
                run, climb = (x1 - x0) * height * 0.8, (h1 - h0) * height
                length = (run**2 + climb**2) ** 0.5
                across = (-climb / length * 0.045, run / length * 0.045)
                start = (x + x0 * height * 0.8, base + h0 * height)
                end = (start[0] + run, start[1] + climb)
                outline = [(point[0] + sign * across[0], point[1] + sign * across[1])
                           for point, sign in ((start, 1), (end, 1), (end, -1), (start, -1))]  # fmt: skip
                structure.add("render_white", prism("b", outline, (plane, plane + 0.05)))
        x += height * (0.8 if letter == " " else 1.17)


def clock_attic(structure, facade, level):
    """Carved attic over the middle of the front: scrolls, clock and curved hood."""
    half = [(6.15, CORNICE_TOP), (6.15, 7.95), (5.45, 8.15), (4.6, 8.75), (3.9, 9.05), (3.15, 9.05), (3.1, 9.2),
            (2.35, 9.2), (2.3, 8.55), (1.7, 8.8), (1.3, 9.4), (1.15, 10.2), (1.2, 11.35)]  # fmt: skip
    if level == 2:
        half = [(6.15, CORNICE_TOP), (3.9, 9.05), (2.3, 9.0), (1.2, 9.6), (1.2, 11.05)]
    outline = half + [(-x, height) for x, height in reversed(half)]
    facade.plate("limestone", outline, -0.05, 0.75)
    facade.segmental_pediment(0, 1.97, 0.87, base=11.0, band=0.3)
    if level == 2:
        facade.plate("clock_face", arc((0, 9.93), 0.62, 0, 300, 5), 0.05, 0.1)
        return
    sides = 20 if level == 0 else 8
    circle = lambda x, height, radius, count=sides: arc((x, height), radius, 0, 360 * (1 - 1 / count), count - 1)
    facade.plate("limestone", circle(0, 9.93, 0.85), 0.05, 0.1)
    facade.plate("clock_face", circle(0, 9.93, 0.6), 0.1, 0.1)
    structure.add("limestone", *(box((x - 0.42, x + 0.42), (CENTRE_FRONT - 0.7, CENTRE_FRONT + 0.05), (9.15, 9.28)) for x in (-2.72, 2.72)))
    if level:
        return
    for side in (-1, 1):
        facade.plate("limestone", circle(side * 3.95, 8.6, 0.42, 12), 0.05, 0.1)
        facade.plate("limestone", circle(side * 3.95, 8.6, 0.22, 10), 0.12, 0.1)
        facade.plate("limestone", circle(side * 5.85, 8.05, 0.24, 10), 0.08, 0.7)
        facade.plate("limestone", circle(side * 2.72, 9.38, 0.26, 10), 0.0, 0.5)
        # Consoles that carry the hood, and the scrolls at their feet.
        facade.plate("limestone", [(side * x, height) for x, height in
                     [(0.95, 10.0), (1.35, 9.9), (1.6, 10.55), (1.6, 11.05), (1.0, 11.3)]], 0.22, 0.1)  # fmt: skip
        facade.plate("limestone", [(side * x, height) for x, height in
                     [(1.1, 8.45), (1.5, 8.6), (1.35, 9.35), (1.0, 9.35)]], 0.15, 0.1)  # fmt: skip
    for angle_hand, length in ((60, 0.3), (0, 0.45)):
        point = arc((0, 9.93), length, angle_hand, angle_hand, 1)[0]
        structure.add("painted_steel_dark", round_bar((0, CENTRE_FRONT + 0.12, 9.93), (point[0], CENTRE_FRONT + 0.12, point[1]), 0.022, 4))
    for hour in range(12):
        inner, outer = (arc((0, 9.93), radius, 30 * hour, 30 * hour, 1)[0] for radius in (0.46, 0.54))
        structure.add("painted_steel_dark", round_bar((inner[0], CENTRE_FRONT + 0.1, inner[1]), (outer[0], CENTRE_FRONT + 0.1, outer[1]), 0.018, 4))


def street_front(structure, level):
    centre = Facade(structure, "b", CENTRE_FRONT, 1, level)
    edge = (-CENTRE_HALF_WIDTH, CENTRE_HALF_WIDTH)
    centre.wall("limestone", edge, (FOUNDATION, CORNICE_BOTTOM), CENTRE_ARCHES, CENTRE_OPENING)
    centre.entablature(edge, ends=1)
    for x in (2.72, 7.03, 11.35):
        centre.pilaster(x, 0.8, 0.2)
        centre.pilaster(-x, 0.8, 0.2)
    for side in (-1, 1):
        centre.segmental_pediment(side * 9.25, 3.1, 1.2)
        flank = Facade(structure, "x", side * CENTRE_HALF_WIDTH, side, level)
        flank.wall("limestone", (FRONT - WALL, CENTRE_FRONT - 0.05), (FOUNDATION, CORNICE_BOTTOM), (), CENTRE_OPENING)
        flank.entablature((FRONT, CENTRE_FRONT - WALL + 0.05))
    clock_attic(structure, centre, level)
    structure.add("painted_steel_dark", round_bar((0, 8.7, 11.8), (0, 8.7, 17.6), 0.045, 5 if level == 0 else 3))
    if level == 0:
        centre.plinth(edge, CENTRE_ARCHES, CENTRE_OPENING, 1.0)
        word(structure, "GARE DE SETE", -6.2, 6.78, 0.56, CENTRE_FRONT + 0.5)
        structure.add("render_white", box((-6.3, 5.9), (CENTRE_FRONT + 0.48, CENTRE_FRONT + 0.54), (6.66, 6.71)))
        structure.add("grey_stone", box((-0.32, 0.32), (CENTRE_FRONT, CENTRE_FRONT + 0.2), (5.85, 6.6)))

    for side in (-1, 1):
        wing = Facade(structure, "b", FRONT, 1, level)
        across = sorted((side * CENTRE_HALF_WIDTH, side * HALF_LENGTH))
        arches = sorted(side * x for x in WING_ARCHES)
        wing.wall("render_cream", across, (FOUNDATION, CORNICE_BOTTOM), arches, WING_OPENING)
        wing.entablature(across, ends=1)
        for x in (*WING_PILASTERS, HALF_LENGTH - 0.42):
            wing.pilaster(side * x, 1.1 if x > 48 else 0.7)
        wing.segmental_pediment(side * WING_PEDIMENT, 2.95, 0.9)
        if level < 2:
            wing.plinth(across, arches, WING_OPENING, 0.95)
        if level == 0:
            for x in (19.83, 31.68):
                structure.add("zinc", round_bar((side * x, FRONT + 0.1, FORECOURT), (side * x, FRONT + 0.1, 6.9), 0.06))


def platform_front(structure, level):
    wall = Facade(structure, "b", REAR, -1, level)
    across = (-HALF_LENGTH, HALF_LENGTH)
    wall.wall("render_ochre", across, (FOUNDATION, 7.65), PLATFORM_ARCHES, PLATFORM_OPENING)
    layers = [(5.5, 7.65, 0.05), (5.5, 5.62, 0.1), (6.0, 6.08, 0.09), (6.55, 6.68, 0.14)]
    for bottom, top, proud in layers if level == 0 else layers[:1]:
        wall.slab("limestone", across, (bottom, top), proud)
    if level < 2:
        wall.plinth(across, PLATFORM_ARCHES, PLATFORM_OPENING, 1.25)
    for side in (-1, 1):
        wall.slab("limestone", sorted((side * (HALF_LENGTH - 0.9), side * HALF_LENGTH)), (FOUNDATION, 7.55), 0.1)


def end_walls(structure, level):
    for side in (-1, 1):
        wall = Facade(structure, "x", side * HALF_LENGTH, side, level)
        across = (REAR + 0.02, FRONT - 0.02)
        wall.wall("render_cream", across, (FOUNDATION, CORNICE_BOTTOM), (-0.05,), WING_OPENING)
        wall.entablature((REAR, FRONT - WALL + 0.05))
        for corner in (REAR + 0.45, FRONT - 0.45):
            wall.pilaster(corner, 0.9)
        if level < 2:
            wall.plinth(across, (-0.05,), WING_OPENING, 0.95)


def roofs(structure, level):
    front, rear, end, ridge = 4.6, REAR + 0.2, HALF_LENGTH + 0.1, 44.0
    eave, top = CORNICE_TOP - 0.02, 9.3
    corners = [(-end, rear, eave), (end, rear, eave), (end, front, eave), (-end, front, eave)]
    west, east = (-ridge, 0, top), (ridge, 0, top)
    structure.add("roof_tiles", polyhedron([
        corners, [corners[0], corners[1], east, west], [corners[2], corners[3], west, east],
        [corners[1], corners[2], east], [corners[3], corners[0], west],
    ]))  # fmt: skip
    # Roofs behind the raised centre: one behind the clock, one behind each curved pediment.
    middle = [(6.2, 7.6), (6.2, 7.85), (3.9, 8.7), (-3.9, 8.7), (-6.2, 7.85), (-6.2, 7.6)]
    structure.add("roof_tiles", prism("b", middle, (1.6, 8.6)))
    for side in (-1, 1):
        across = [(side * 6.3, 7.6), (side * 11.9, 7.6), (side * 11.9, 7.75), (side * 9.1, 8.6), (side * 6.3, 7.75)]
        structure.add("roof_tiles", prism("b", across, (2.5, 8.8)))
    # Flat zinc gutter on the cornice.
    if level == 0:
        for a, b in ((corners[0], west), (corners[1], east), (corners[2], east), (corners[3], west), (west, east)):
            structure.add("roof_tiles", round_bar(a, b, 0.11, 6))
        structure.add("limestone", prism("x", [(front, 7.7), (0, 9.6), (rear, 8.0), (rear, 7.6), (front, 7.6)], (0.1, 0.5)))
    if level < 2:
        for x, b, size, height in ((-30.7, -0.7, 0.5, 10.5), (-33.4, 0.7, 0.35, 10.2)):
            structure.add("render_grey", box((x - size, x + size), (b - 0.35, b + 0.35), (8.5, height)))
            structure.add("grey_stone", box((x - size - 0.08, x + size + 0.08), (b - 0.43, b + 0.43), (height, height + 0.1)))


def interior(structure):
    """Floor, ceiling and cross walls, seen through the windows."""
    inside = HALF_LENGTH - WALL
    depth = (REAR + WALL, FRONT - WALL)
    structure.add("grey_stone", box((-inside, inside), depth, (0.2, PLATFORM)))
    structure.add("render_white", box((-inside, inside), depth, (6.0, 6.2)))
    hall = (-CENTRE_HALF_WIDTH + WALL, CENTRE_HALF_WIDTH - WALL)
    structure.add("grey_stone", box(hall, (FRONT - WALL, CENTRE_FRONT - WALL), (0.2, PLATFORM)))
    structure.add("render_white", box(hall, (FRONT - WALL, CENTRE_FRONT - WALL), (6.0, 6.2)))
    for x in (-33.66, -15.9, 15.9, 27.75):
        structure.add("render_white", box((x - 0.1, x + 0.1), depth, (PLATFORM, 6.0)))


def building(level):
    structure = Structure("sete_station")
    street_front(structure, level)
    platform_front(structure, level)
    end_walls(structure, level)
    roofs(structure, level)
    if level < 2:
        interior(structure)
    return structure.assembly()


@model
def sete_station():
    shape = building(0)
    size = shape.bounding_box().size
    assert abs(size.X - 98.5e3) < 700, f"length is {size.X}, BD TOPO gives 98.5 m"
    return shape


@model
def sete_station_lod1():
    return building(1)


@model
def sete_station_lod2():
    return building(2)


if __name__ == "__main__":
    for detail in (sete_station, sete_station_lod1, sete_station_lod2):
        export(detail(), RAW_EXPORTS / f"{detail.__name__}.glb")
