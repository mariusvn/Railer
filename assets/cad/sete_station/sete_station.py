"""Passenger building of Sète station. Sources and confidence: REFERENCES.md.

`b` is measured from the middle of the main block, positive towards the forecourt. `h` 0 is the top of the rail.
"""

import math

from lettering import DIGIT_STROKES, LETTER_STROKES, LETTER_WIDTHS, ribbon
from sete_mouldings import (
    base_profile, capital_profile, cornice_profile, entablature_profile, frame_profile, pediment_profile, plinth_profile,
)  # fmt: skip
from structure_shapes import (
    Structure, arc, arch_moulding, arch_ring, arched, beam, box, dome, moulding, pipe, polyhedron, prism, round_bar,
    tile_ends, tile_row, turned, upright, wall_moulding,
)  # fmt: skip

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

class Facade:
    """A wall in the plane of `axis`, whose outer face looks along `outwards` (1 or -1)."""

    def __init__(self, structure, axis, face, outwards, level):
        self.structure, self.axis, self.face, self.outwards, self.level = structure, axis, face, outwards, level
        self.steps = (16, 8, 3)[level]

    def depth(self, proud, inwards):
        return sorted((self.face + self.outwards * proud, self.face - self.outwards * inwards))

    def slab(self, material, across, heights, proud, inwards=0.1, plain=False):
        ranges = (across, self.depth(proud, inwards)) if self.axis == "b" else (self.depth(proud, inwards), across)
        self.structure.add(material, box(*ranges, heights), plain=plain)

    def plate(self, material, outline, proud, inwards, holes=(), plain=False):
        self.structure.add(material, prism(self.axis, outline, self.depth(proud, inwards), holes), plain=plain)

    def course(self, material, profile, across):
        """Horizontal moulding along the wall. Profile: (outwards, height)."""
        outline = [(self.face + self.outwards * out, height) for out, height in profile]
        self.structure.add(material, prism("x" if self.axis == "b" else "b", outline, across), plain=True)

    def trim(self, material, path, profile, proud=0.0):
        """Moulding along a line drawn on the wall."""
        self.structure.add(material, wall_moulding(self.axis, self.face + self.outwards * proud, self.outwards, path, profile))

    def wrapped(self, material, centre, half_width, proud, profile):
        """Horizontal moulding around the three free sides of a pilaster. Profile: (outwards, height)."""
        path = [(centre - half_width, -0.05), (centre - half_width, proud), (centre + half_width, proud), (centre + half_width, -0.05)]
        point = lambda across, out: (across, self.face + self.outwards * out, 0) if self.axis == "b" else (self.face + self.outwards * out, across, 0)
        path = [point(*place) for place in path]
        if (self.axis == "b") == (self.outwards < 0):
            path.reverse()
        self.structure.add(material, moulding(path, profile, (0, 0, 1)))

    def wall(self, material, across, heights, openings, opening):
        """Wall with its openings, stone frames and joinery."""
        half_width, sill, crown, frame = opening
        outline = [(across[0], heights[0]), (across[1], heights[0]), (across[1], heights[1]), (across[0], heights[1])]
        overlap = frame - 0.05
        holes = [arched(centre, half_width + overlap, sill, crown + overlap, self.steps) for centre in openings]
        self.plate(material, outline, 0, WALL, holes if self.level < 2 else (), plain=True)
        for centre in openings:
            if self.level == 2:
                self.plate("window_dark", arched(centre, half_width, sill, crown, self.steps), 0.03, 0.02)
                continue
            stone = "carved_grey_stone" if material == "render_ochre" else "carved_limestone"
            self.plate(stone, arch_ring(centre, half_width, sill, crown, frame, self.steps), 0.045, WALL - 0.03)
            if self.level == 0:
                shape = (centre, half_width, sill, crown)
                line = arch_moulding(self.axis, self.face + self.outwards * 0.04, self.outwards, shape, frame_profile(frame), self.steps)
                self.structure.add(stone, line)
                for side in (-1, 1):
                    near, far = sorted((centre + side * (half_width + 0.19), centre + side * (half_width + frame + 0.02)))
                    self.slab(stone, (near, far), (crown - half_width - 0.1, crown - half_width + 0.08), 0.115)
            self.window(centre, half_width, sill, crown)

    def window(self, centre, half_width, sill, crown):
        """Glazed doors under a panelled band and a fanlight."""
        springing = crown - half_width
        recess = 0.38
        left, right = centre - half_width, centre + half_width

        def bar(across, heights, proud=0.035, plain=False):
            self.slab("joinery", across, heights, proud - recess, recess + 0.035, plain)

        self.plate("glass", arched(centre, half_width, sill, crown, self.steps), -recess + 0.01, recess + 0.01)
        kick, band = sill + 1.05, springing - 0.55
        bar((left, right), (sill, kick), 0.03)
        bar((left, right), (band, springing), 0.04)
        bar((centre - 0.07, centre + 0.07), (sill, band), 0.05)
        if self.level:
            return
        frame = arch_ring(centre, half_width - 0.07, sill, crown - 0.07, 0.07, self.steps)
        self.plate("joinery", frame, -recess + 0.055, recess + 0.04)
        transom = kick + 0.75 * (band - kick)
        for height, half in ((transom, 0.045), (springing + 0.012, 0.03), (band - 0.012, 0.03), (kick - 0.01, 0.03)):
            bar((left, right), (height - half, height + half), 0.065)
        for side in (-1, 1):
            middle = centre + side * half_width / 2
            bar((middle - 0.017, middle + 0.017), (kick, band), 0.025, plain=True)
            bar((middle - 0.017, middle + 0.017), (springing, crown - half_width * 0.14), 0.025, plain=True)
            # Panels of the doors, and the panel of the band above them.
            for shift in (0.27, 0.73):
                across = (centre + side * half_width * (shift + 0.02) - 0.165, centre + side * half_width * (shift + 0.02) + 0.165)
                self.slab("joinery", across, (sill + 0.2, kick - 0.12), 0.05 - recess, recess)
                self.slab("joinery", (across[0] + 0.05, across[1] - 0.05), (sill + 0.25, kick - 0.17), 0.062 - recess, recess)
            for hinge in (0.35, 1.5, 2.6):
                edge = centre + side * (half_width - 0.075)
                self.slab("painted_steel_dark", (edge - 0.012, edge + 0.012), (sill + hinge, sill + hinge + 0.12), 0.07 - recess, recess, plain=True)
        self.slab("joinery", (left + 0.13, right - 0.13), (band + 0.1, springing - 0.08), 0.052 - recess, recess)
        bar((centre - 0.017, centre + 0.017), (springing, crown - 0.08), 0.025, plain=True)
        for share in (0.25, 0.5):
            height = kick + share * (band - kick)
            bar((left, right), (height - 0.015, height + 0.015), 0.025, plain=True)
        bar((left + 0.1, right - 0.1), (springing + half_width * 0.45 - 0.017, springing + half_width * 0.45 + 0.017), 0.025, plain=True)
        for side in (-1, 1):
            handle = [(centre + side * 0.1, sill + 1.15), (centre + side * 0.1, sill + 1.45)]
            ends = [self.point(across, 0.09 - recess, height) for across, height in handle]
            self.structure.add("bare_steel", round_bar(*ends, 0.012, 6))

    def point(self, across, proud, height):
        plane = self.face + self.outwards * proud
        return (across, plane, height) if self.axis == "b" else (plane, across, height)

    def plinth(self, across, openings, opening, top):
        half_width, sill, _, frame = opening
        edges = [across[0]]
        for centre in openings:
            edges += [centre - half_width - frame, centre + half_width + frame]
        edges.append(across[1])
        for start, end in zip(edges[::2], edges[1::2]):
            if self.level:
                self.slab("carved_limestone", (start, end), (FOUNDATION, top), 0.05)
            else:
                self.course("carved_limestone", plinth_profile(FOUNDATION, top), (start, end))

    def pilaster(self, centre, width, proud=0.13):
        half = width / 2
        self.slab("limestone", (centre - half, centre + half), (FOUNDATION, 6.35), proud)
        if self.level == 0:
            self.wrapped("carved_limestone", centre, half, proud, base_profile(FOUNDATION, 1.4))
            self.wrapped("carved_limestone", centre, half, proud, capital_profile(6.05))
            # The entablature steps forward over each pilaster.
            self.slab("carved_limestone", (centre - half, centre + half), (6.352, 7.0), proud - 0.02)
        elif self.level == 1:
            self.slab("carved_limestone", (centre - half - 0.08, centre + half + 0.08), (FOUNDATION, 1.35), proud + 0.08)
            self.slab("carved_limestone", (centre - half - 0.08, centre + half + 0.08), (6.05, 6.3), proud + 0.1)

    def segmental_pediment(self, centre, half_width, rise, base=CORNICE_TOP):
        radius = (half_width**2 + rise**2) / (2 * rise)
        half_angle = 57.2958 * math.asin(half_width / radius)
        middle = (centre, base + rise - radius)
        steps = (20, 8, 3)[self.level]
        outer = arc(middle, radius, 90 + half_angle, 90 - half_angle, steps)
        if self.level == 2:
            self.plate("carved_limestone", outer, 0.45, 0.6)
            return
        inner = arc(middle, radius - 0.34, 90 - half_angle * 0.95, 90 + half_angle * 0.95, steps)
        self.plate("carved_limestone", inner, 0.05, 0.6)
        if self.level:
            band = arc(middle, radius - 0.36, 90 - half_angle * 0.93, 90 + half_angle * 0.93, steps)
            self.plate("carved_limestone", outer + band, 0.5, 0.9)
            return
        # The curve runs into the cornice at both ends.
        path = arc(middle, radius, 90 - half_angle - 1.2, 90 + half_angle + 1.2, steps)
        self.trim("carved_limestone", path, pediment_profile())
        self.course("carved_limestone", [(-0.1, base - 0.01), (0.2, base - 0.01), (0.2, base + 0.05), (0.14, base + 0.09), (0.08, base + 0.11), (-0.1, base + 0.11)],
                    (centre - half_width * 0.93, centre + half_width * 0.93))  # fmt: skip


def word(structure, text, x, base, height, plane):
    for letter in text:
        if letter != " ":
            place = lambda across, up, left=x: (left + across * height, plane, base + up * height)
            structure.add("sign_letters", *ribbon(LETTER_STROKES[letter], place, (0, 1, 0), 0.04, 0.05))
        x += height * (LETTER_WIDTHS[letter] + 0.27)


def clock_attic(structure, facade, level):
    """Carved attic over the middle of the front: scrolls, clock and curved hood."""
    half = [(6.15, CORNICE_TOP), (6.15, 7.95), (5.45, 8.15), (4.6, 8.75), (3.9, 9.05), (3.15, 9.05), (3.1, 9.2),
            (2.35, 9.2), (2.3, 8.55), (1.7, 8.8), (1.3, 9.4), (1.15, 10.2), (1.2, 11.35)]  # fmt: skip
    if level == 0:
        half = [(6.2, CORNICE_TOP), (6.2, 7.98), (5.95, 7.98), (5.6, 8.1), (5.2, 8.36), (4.95, 8.62), (4.82, 8.84), (4.62, 8.84),
                *arc((3.95, 8.42), 0.78, 32, 148, 10), (3.2, 8.86), (3.2, 8.95), (2.52, 8.95), (2.52, 8.86), (2.0, 8.9), (1.7, 9.02), (1.45, 9.25),
                (1.25, 9.65), (1.15, 10.2), (1.2, 11.35)]  # fmt: skip
    if level == 2:
        half = [(6.15, CORNICE_TOP), (3.9, 9.05), (2.3, 9.0), (1.2, 9.6), (1.2, 11.05)]
    outline = half + [(-x, height) for x, height in reversed(half)]
    facade.plate("carved_limestone", outline, -0.05, 0.75)
    facade.segmental_pediment(0, 1.97, 0.87, base=11.0)
    if level == 2:
        facade.plate("clock_face", arc((0, 9.93), 0.62, 0, 300, 5), 0.05, 0.1)
        return
    circle = lambda x, height, radius, count: arc((x, height), radius, 0, 360 * (1 - 1 / count), count - 1)
    sides = 36 if level == 0 else 10
    facade.plate("carved_limestone", circle(0, 9.93, 0.85, sides), 0.02, 0.1, plain=True)
    facade.plate("clock_face", circle(0, 9.93, 0.6, sides), 0.08, 0.1)
    if level:
        structure.add("carved_limestone", *(box((x - 0.42, x + 0.42), (CENTRE_FRONT - 0.7, CENTRE_FRONT + 0.05), (8.6, 9.28)) for x in (-2.86, 2.86)))
        return
    clock(structure, facade, circle)
    front = CENTRE_FRONT
    for side in (-1, 1):
        # Coping that follows the scrolls.
        path = [(side * x, height) for x, height in half[1:21]]
        facade.trim("carved_limestone", path if side > 0 else path[::-1], [(-0.1, -0.76), (-0.1, 0.0), (-0.06, 0.05), (0.0, 0.05), (0.03, 0.02), (0.03, -0.76)], -0.05)
        pedestal(structure, facade, side * 2.86)
        spiral(structure, (side * 3.98, 8.42), 0.55, front - 0.04, side, 2.2)
        spiral(structure, (side * 6.05, 8.2), 0.25, front - 0.04, -side, 1.4)
        facade.plate("carved_limestone", circle(side * 6.05, 8.2, 0.29, 18), -0.02, 0.7)
        structure.add("carved_limestone", dome((side * 3.98, front - 0.04, 8.42), (0, 1, 0), 0.12, 0.09, 10, 2), dome((side * 6.05, front - 0.02, 8.2), (0, 1, 0), 0.09, 0.07, 10, 2))
        acanthus(structure, side, front - 0.05)
        # Consoles that carry the hood.
        shape = [(0.0, 9.72), (0.12, 9.78), (0.16, 9.95), (0.13, 10.2), (0.2, 10.5), (0.34, 10.72), (0.4, 10.9), (-0.1, 10.9), (-0.1, 9.72)]
        for near, far in ((0.98, 1.1), (1.13, 1.27), (1.3, 1.42)):
            structure.add("carved_limestone", prism("x", [(front - 0.05 + out, height) for out, height in shape], sorted((side * near, side * far))), plain=True)
        facade.slab("carved_limestone", sorted((side * 0.86, side * 1.62)), (10.9, 11.0), 0.42, 0.1)
        facade.slab("carved_limestone", sorted((side * 0.8, side * 1.75)), (11.0, 11.08), 0.48, 0.1)
        # Fruit hanging under the consoles.
        for height, radius in ((9.62, 0.07), (9.5, 0.09), (9.36, 0.075), (9.22, 0.11), (9.08, 0.14), (8.95, 0.12), (8.83, 0.07)):
            structure.add("carved_limestone", dome((side * 1.2, front - 0.06, height), (0, 1, 0), radius, radius * 0.9, 9, 2))
        figure(structure, side, front - 0.25)


def clock(structure, facade, circle):
    middle = (0, 9.93)
    plane = CENTRE_FRONT + 0.08
    ring = lambda radius: circle(0, 9.93, radius, 36)
    facade.plate("painted_steel_dark", ring(0.635), 0.12, 0.05, [ring(0.6)])
    bead = arc(middle, 0.7, 0, 360, 36)
    facade.trim("carved_limestone", bead, [(-0.05, -0.05), (-0.05, 0.05), (-0.02, 0.09), (0.02, 0.09), (0.05, 0.05), (0.05, -0.05)], 0.02)
    facade.trim("carved_limestone", arc(middle, 1.0, -28, 208, 28), [(-0.06, -0.1), (-0.06, 0.03), (0.0, 0.06), (0.05, 0.03), (0.05, -0.1)], -0.03)
    for index in range(36):
        angle = 10 * index
        inner, outer = (arc(middle, radius, angle, angle, 1)[0] for radius in (0.77, 0.86))
        structure.add("carved_limestone", beam((inner[0], plane - 0.03, inner[1]), (outer[0], plane - 0.03, outer[1]), 0.06, 0.09), plain=True)
    for hour in range(1, 13):
        text, size = str(hour), 0.105
        x, height = arc(middle, 0.475, 90 - 30 * hour, 90 - 30 * hour, 1)[0]
        for position, digit in enumerate(text):
            left = x + (position - len(text) / 2) * size * 0.72
            place = lambda across, up, left=left: (left + across * size, plane, height + (up - 0.5) * size)
            structure.add("painted_steel_dark", *ribbon(DIGIT_STROKES[digit], place, (0, 1, 0), 0.007, 0.004), plain=True)
    for minute in range(60):
        inner, outer = (arc(middle, radius, 6 * minute, 6 * minute, 1)[0] for radius in (0.555 if minute % 5 else 0.54, 0.575))
        structure.add("painted_steel_dark", beam((inner[0], plane, inner[1]), (outer[0], plane, outer[1]), 0.008 if minute % 5 else 0.016, 0.006), plain=True)
    for angle, length, width in ((60, 0.3, 0.04), (0, 0.47, 0.028)):
        tail, tip = (arc(middle, radius, angle, angle, 1)[0] for radius in (-0.1, length))
        structure.add("painted_steel_dark", beam((tail[0], plane + 0.03, tail[1]), (tip[0], plane + 0.03, tip[1]), width, 0.008), plain=True)
    structure.add("painted_steel_dark", round_bar((0, plane, 9.93), (0, plane + 0.05, 9.93), 0.03, 10))


def spiral(structure, centre, radius, plane, hand, turns):
    steps = round(16 * turns)
    points = []
    for step in range(steps + 1):
        size = radius * (1 - 0.8 * step / steps)
        angle = math.pi / 2 + hand * 2 * math.pi * turns * step / steps
        points.append((centre[0] + size * math.cos(angle), plane, centre[1] + size * math.sin(angle)))
    structure.add("carved_limestone", pipe(points, 0.045, 6))


def pedestal(structure, facade, x):
    """Short pier between the scrolls and the clock, with a shell on top."""
    front = CENTRE_FRONT
    structure.add("carved_limestone", box((x - 0.33, x + 0.33), (front - 0.7, front + 0.06), (CORNICE_TOP, 8.9)))
    facade.wrapped("carved_limestone", x, 0.33, 0.06, [(-0.05, 8.72), (0.02, 8.74), (0.05, 8.78), (0.09, 8.84), (0.09, 8.95), (0.05, 8.98), (-0.05, 8.98)])
    facade.wrapped("carved_limestone", x, 0.33, 0.06, [(-0.05, CORNICE_TOP), (0.06, CORNICE_TOP), (0.06, 7.86), (0.0, 7.93), (-0.05, 7.93)])
    facade.plate("carved_limestone", arc((x, 8.97), 0.3, 0, 180, 12), 0.05, 0.6)
    for index in range(7):
        angle = 15 + 25 * index
        inner, outer = (arc((x, 8.99), radius, angle, angle, 1)[0] for radius in (0.05, 0.27))
        structure.add("carved_limestone", turned((inner[0], front + 0.05, inner[1]), (outer[0], front + 0.05, outer[1]), [(0, 0.012), (0.7, 0.032), (1, 0.02)], 6))


def acanthus(structure, side, plane):
    """Leaves that fill the slope beside the large scroll."""
    for x, height, angle, size in ((4.62, 8.1, 150, 0.36), (4.75, 8.35, 115, 0.34), (5.05, 8.0, 160, 0.34), (5.3, 8.1, 125, 0.26), (4.5, 8.68, 90, 0.22), (3.4, 8.05, 200, 0.26)):
        direction = math.radians(angle)
        tip = (side * (x + size * math.cos(direction)), plane + 0.03, height + size * math.sin(direction))
        structure.add("carved_limestone", turned((side * x, plane, height), tip, [(0, 0.02), (0.3, 0.075), (0.65, 0.06), (1, 0.01)], 6))


def figure(structure, side, plane):
    """Child with raised arms on each side of the clock, simplified."""
    at = lambda x, height, forward=0.0: (side * x, plane + forward, height)
    stone = "carved_limestone"
    structure.add(stone, turned(at(1.5, 9.35), at(1.62, 10.15), [(0, 0.05), (0.2, 0.13), (0.45, 0.12), (0.7, 0.14), (0.9, 0.11), (1, 0.05)], 10))
    structure.add(stone, turned(at(1.62, 10.12), at(1.66, 10.44), [(0, 0.05), (0.25, 0.06), (0.45, 0.1), (0.7, 0.11), (0.9, 0.075), (1, 0.02)], 10))
    structure.add(stone, pipe([at(1.7, 10.05, 0.05), at(1.92, 9.95, 0.08), at(2.03, 10.12, 0.08), at(1.9, 10.28, 0.08)], 0.045, 7))
    structure.add(stone, pipe([at(1.54, 10.08, 0.06), at(1.42, 10.28, 0.1), at(1.36, 10.5, 0.1)], 0.045, 7))


def coat_of_arms(structure):
    front = CENTRE_FRONT
    shield = [(0.0, 5.95), (0.12, 6.0), (0.22, 6.12), (0.24, 6.5), (0.0, 6.47), (-0.24, 6.5), (-0.22, 6.12), (-0.12, 6.0)]
    structure.add("carved_weathered_stone", prism("b", [(x * 1.35, 6.24 + (height - 6.24) * 1.25) for x, height in shield], (front, front + 0.1)))
    structure.add("carved_weathered_stone", prism("b", shield, (front + 0.1, front + 0.15)))
    for x in (-0.2, -0.1, 0.0, 0.1, 0.2):
        structure.add("carved_weathered_stone", box((x - 0.045, x + 0.045), (front, front + 0.16), (6.56, 6.72 if abs(x) in (0.0, 0.2) else 6.67)))
    structure.add("carved_weathered_stone", box((-0.27, 0.27), (front, front + 0.17), (6.52, 6.58)))
    for side in (-1, 1):
        structure.add("carved_weathered_stone", pipe([(side * 0.3, front + 0.08, height) for height in (5.95, 6.1)] + [(side * 0.36, front + 0.08, 6.3), (side * 0.29, front + 0.08, 6.5)], 0.045, 7))
    structure.add("carved_weathered_stone", dome((0, front + 0.15, 6.25), (0, 1, 0), 0.1, 0.04, 10, 2))


def flagpole(structure):
    foot, top = (0, 8.7, 11.8), (0, 8.7, 17.6)
    structure.add("painted_steel_dark", turned(foot, top, [(0, 0.055), (0.12, 0.055), (0.125, 0.045), (0.99, 0.025), (1, 0.04)], 8))
    structure.add("painted_steel_dark", dome((0, 8.7, 17.6), (0, 0, 1), 0.05, 0.05, 8, 2))
    for x, b in ((-0.55, 9.1), (0.55, 9.1), (0, 8.1)):
        structure.add("painted_steel_dark", round_bar((x, b, 11.7), (0, 8.7, 12.65), 0.016, 6))


def street_front(structure, level):
    centre = Facade(structure, "b", CENTRE_FRONT, 1, level)
    edge = (-CENTRE_HALF_WIDTH, CENTRE_HALF_WIDTH)
    centre.wall("limestone", edge, (FOUNDATION, CORNICE_BOTTOM), CENTRE_ARCHES, CENTRE_OPENING)
    for x in (2.72, 7.03, 11.35):
        centre.pilaster(x, 0.8, 0.2)
        centre.pilaster(-x, 0.8, 0.2)
    for side in (-1, 1):
        centre.segmental_pediment(side * 9.25, 3.1, 1.2)
        flank = Facade(structure, "x", side * CENTRE_HALF_WIDTH, side, level)
        flank.wall("limestone", (FRONT - WALL, CENTRE_FRONT - 0.05), (FOUNDATION, CORNICE_BOTTOM), (), CENTRE_OPENING)
    clock_attic(structure, centre, level)
    if level:
        structure.add("painted_steel_dark", round_bar((0, 8.7, 11.8), (0, 8.7, 17.6), 0.045, 3))
    else:
        flagpole(structure)
        coat_of_arms(structure)
        centre.plinth(edge, CENTRE_ARCHES, CENTRE_OPENING, 1.0)
        word(structure, "GARE DE SETE", -6.2, 6.78, 0.56, CENTRE_FRONT + 0.5)
        structure.add("galvanised_steel", round_bar((-6.35, CENTRE_FRONT + 0.52, 6.7), (6.6, CENTRE_FRONT + 0.52, 6.7), 0.045, 12))
        for x in (-5.3, -2.95, -0.6, 1.75, 4.1, 6.2):
            structure.add("galvanised_steel", box((x - 0.05, x + 0.05), (CENTRE_FRONT, CENTRE_FRONT + 0.5), (6.6, 6.66)))
        # Raised lines around the middle bay.
        for side in (-1, 1):
            path = [(side * 2.2, 1.45), (side * 2.2, 5.95), (side * 0.45, 5.95)]
            line = [(-0.03, -0.05), (-0.03, 0.025), (0.0, 0.04), (0.03, 0.025), (0.03, -0.05)]
            centre.trim("carved_limestone", path if side > 0 else path[::-1], line)
            for x in (side * 2.72, side * 7.03, side * 11.35):
                panel = [(x + across, height) for across, height in ((0.28, 1.6), (0.28, 5.9), (-0.28, 5.9), (-0.28, 1.6), (0.28, 1.6))]
                centre.trim("carved_limestone", panel, [(-0.015, -0.05), (-0.015, 0.012), (0.015, 0.012), (0.015, -0.05)], 0.2)

    for side in (-1, 1):
        wing = Facade(structure, "b", FRONT, 1, level)
        across = sorted((side * CENTRE_HALF_WIDTH, side * HALF_LENGTH))
        arches = sorted(side * x for x in WING_ARCHES)
        wing.wall("render_cream", across, (FOUNDATION, CORNICE_BOTTOM), arches, WING_OPENING)
        for x in (*WING_PILASTERS, HALF_LENGTH - 0.55):
            wing.pilaster(side * x, 1.1 if x > 48 else 0.7)
        wing.segmental_pediment(side * WING_PEDIMENT, 2.95, 0.9)
        if level < 2:
            wing.plinth(across, arches, WING_OPENING, 0.95)
        if level == 0:
            for x in (19.83, 31.68):
                downpipe(structure, side * x)
    entablature(structure, level)


def downpipe(structure, x):
    line = [(x, FRONT + 0.42, 7.18), (x, FRONT + 0.3, 6.9), (x, FRONT + 0.11, 6.55), (x, FRONT + 0.11, 1.1), (x, FRONT + 0.19, 0.95), (x, FRONT + 0.19, 0.5), (x, FRONT + 0.32, 0.42)]
    structure.add("zinc", pipe(line, 0.05, 10))
    structure.add("zinc", upright(x, FRONT + 0.42, [(7.15, 0.06), (7.2, 0.1), (7.36, 0.12)], 10))
    for height in (1.5, 3.2, 4.9, 6.3):
        structure.add("galvanised_steel", upright(x, FRONT + 0.11, [(height, 0.058), (height + 0.03, 0.058)], 10), box((x - 0.01, x + 0.01), (FRONT, FRONT + 0.1), (height, height + 0.03)))


def entablature(structure, level):
    """Cornice around the street front and both ends, in one piece, and the zinc on top of it."""
    line = [(-HALF_LENGTH, REAR), (-HALF_LENGTH, FRONT), (-CENTRE_HALF_WIDTH, FRONT), (-CENTRE_HALF_WIDTH, CENTRE_FRONT),
            (CENTRE_HALF_WIDTH, CENTRE_FRONT), (CENTRE_HALF_WIDTH, FRONT), (HALF_LENGTH, FRONT), (HALF_LENGTH, REAR)]  # fmt: skip
    path = [(x, b, 0) for x, b in line]
    plain = [(-0.5, 6.35), (0.09, 6.35), (0.09, 7.0), (0.24, 7.1), (0.45, 7.4), (0.45, CORNICE_TOP), (-0.5, CORNICE_TOP)]
    if level == 2:
        plain = [(-0.5, 6.35), (0.09, 6.35), (0.09, 7.1), (0.45, 7.1), (0.45, CORNICE_TOP), (-0.5, CORNICE_TOP)]
    structure.add("carved_limestone", moulding(path, cornice_profile(6.35, CORNICE_TOP) if level == 0 else plain, (0, 0, 1)))
    if level:
        return
    lip = [(-0.45, CORNICE_TOP - 0.01), (0.53, CORNICE_TOP - 0.01), (0.53, CORNICE_TOP - 0.03), (0.545, CORNICE_TOP - 0.03), (0.545, CORNICE_TOP + 0.01), (-0.45, CORNICE_TOP + 0.05)]
    for part in (path[:3], path[5:]):
        structure.add("zinc", moulding(part, lip, (0, 0, 1)))
    # Standing gutter in front of the tiles.
    for side in (-1, 1):
        ends = sorted((side * (CENTRE_HALF_WIDTH + 0.05), side * (HALF_LENGTH - 0.3)))
        trough = [(4.72, 7.72), (4.98, 7.72), (5.0, 7.93), (5.02, 7.93), (5.03, 7.95), (4.99, 7.95), (4.96, 7.74), (4.74, 7.74), (4.74, 7.9), (4.72, 7.9)]
        structure.add("zinc", prism("x", trough, ends))


def platform_front(structure, level):
    wall = Facade(structure, "b", REAR, -1, level)
    across = (-HALF_LENGTH, HALF_LENGTH)
    wall.wall("render_ochre", across, (FOUNDATION, 7.65), PLATFORM_ARCHES, PLATFORM_OPENING)
    if level:
        wall.slab("carved_limestone", across, (5.5, 7.65), 0.05)
    else:
        wall.course("carved_limestone", entablature_profile(5.5, 7.65), across)
    if level < 2:
        wall.plinth(across, PLATFORM_ARCHES, PLATFORM_OPENING, 1.25)
    for side in (-1, 1):
        pier = sorted((side * (HALF_LENGTH - 0.9), side * HALF_LENGTH))
        if level:
            wall.slab("carved_limestone", pier, (FOUNDATION, 7.55), 0.1)
            continue
        for index in range(16):
            low = FOUNDATION + 0.49 * index
            wall.slab("carved_limestone", (pier[0] + 0.12 * (index % 2) * (side > 0), pier[1] - 0.12 * (index % 2) * (side < 0)), (low, min(low + 0.49, 7.55)), 0.115)


def end_walls(structure, level):
    for side in (-1, 1):
        wall = Facade(structure, "x", side * HALF_LENGTH, side, level)
        across = (REAR + 0.02, FRONT - 0.02)
        wall.wall("render_cream", across, (FOUNDATION, CORNICE_BOTTOM), (-0.05,), WING_OPENING)
        for corner in (REAR + 0.45, FRONT - 0.45):
            wall.pilaster(corner, 0.9)
        if level < 2:
            wall.plinth(across, (-0.05,), WING_OPENING, 0.95)
        if level == 0:
            wall.slab("lamp_housing", (-0.13, 0.03), (6.0, 6.12), 0.2)
            structure.add("lamp_glass", dome((side * (HALF_LENGTH + 0.2), -0.05, 6.02), (side * 0.6, 0, -0.8), 0.12, 0.08, 12, 2))


def roofs(structure, level):
    front, rear, end, ridge = 4.75, REAR + 0.2, HALF_LENGTH + 0.1, 44.0
    eave, top = CORNICE_TOP + 0.2, 9.3
    corners = [(-end, rear, eave), (end, rear, eave), (end, front, eave), (-end, front, eave)]
    feet = [(x, b, CORNICE_TOP - 0.02) for x, b, _ in corners]
    west, east = (-ridge, 0, top), (ridge, 0, top)
    structure.add("roof_tiles", polyhedron([
        feet, [corners[0], corners[1], east, west], [corners[2], corners[3], west, east],
        [corners[1], corners[2], east], [corners[3], corners[0], west],
        *([feet[index], feet[index - 1], corners[index - 1], corners[index]] for index in range(4)),
    ]))  # fmt: skip
    # Roofs behind the raised centre: one behind the clock, one behind each curved pediment.
    middle = [(6.2, 7.6), (6.2, 7.85), (3.9, 8.7), (-3.9, 8.7), (-6.2, 7.85), (-6.2, 7.6)]
    structure.add("roof_tiles", prism("b", middle, (1.6, 8.6)))
    for side in (-1, 1):
        across = [(side * 6.3, 7.6), (side * 11.9, 7.6), (side * 11.9, 7.75), (side * 9.1, 8.6), (side * 6.3, 7.75)]
        structure.add("roof_tiles", prism("b", across, (2.5, 8.8)))
    if level == 0:
        for start, stop in ((corners[0], west), (corners[1], east), (corners[2], east), (corners[3], west), (west, east)):
            structure.add("ridge_tiles", *tile_row(start, stop, 0.12))
        for x in (-9.1, 9.1):
            structure.add("ridge_tiles", *tile_row((x, 2.6, 8.6), (x, 8.8, 8.6), 0.11))
        slope = (top - eave) / front
        for side in (-1, 1):
            across = sorted((side * CENTRE_HALF_WIDTH, side * (end - 0.2)))
            structure.add("ridge_tiles", *tile_ends(across, (front + 0.03, eave - 0.03), slope, 1))
        structure.add("carved_limestone", prism("x", [(front, 7.7), (0, 9.6), (rear, 8.0), (rear, 7.6), (front, 7.6)], (0.1, 0.5)))
    if level < 2:
        for x, b, size, height in ((-30.7, -0.7, 0.5, 10.5), (-33.4, 0.7, 0.35, 10.2)):
            structure.add("render_grey", box((x - size, x + size), (b - 0.35, b + 0.35), (8.5, height)))
            structure.add("carved_grey_stone", box((x - size - 0.08, x + size + 0.08), (b - 0.43, b + 0.43), (height, height + 0.1)))
            if level == 0:
                chimney(structure, x, b, size, height, top)


def chimney(structure, x, b, size, height, ridge):
    foot = ridge - abs(b) * 0.29
    structure.add("zinc", box((x - size - 0.06, x + size + 0.06), (b - 0.41, b + 0.41), (foot - 0.3, foot + 0.22)))
    structure.add("render_grey", box((x - size - 0.04, x + size + 0.04), (b - 0.39, b + 0.39), (height - 0.22, height - 0.12)))
    count = 3 if size > 0.4 else 2
    for index in range(count):
        centre = x + (index - (count - 1) / 2) * 0.3
        pot = [(height + 0.08, 0.13), (height + 0.14, 0.12), (height + 0.42, 0.1), (height + 0.44, 0.125), (height + 0.5, 0.125), (height + 0.5, 0.09), (height + 0.3, 0.085)]
        structure.add("ridge_tiles", upright(centre, b, pot, 12))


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
    structure = Structure("sete_station", level)
    street_front(structure, level)
    platform_front(structure, level)
    end_walls(structure, level)
    roofs(structure, level)
    if level < 2:
        interior(structure)
    start, end = structure.extent("x")
    assert abs(end - start - 98.5) < 0.7, f"length is {end - start}, BD TOPO gives 98.5 m"
    return structure.assembly()


MODELS = {"sete_station": building}
