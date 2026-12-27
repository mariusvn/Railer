"""Frontignan station: building on two levels, retaining wall with the clock, second building. Sources: REFERENCES.md.

`x` runs along the platforms towards Sète from the middle of the upper building, `b` across them, positive towards
the town, `h` from the top of the rail. The street is 4.8 m below the platforms.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from lettering import LETTER_STROKES, LETTER_WIDTHS, ribbon  # noqa: E402
from structure_shapes import (  # noqa: E402
    APPEARANCES, ARRISES, Solid, Structure, arc, beam, box, dome, moulding, pipe, polyhedron, prism, rivet, round_bar, swept,
    tile_ends, tile_row, turned, upright,
)  # fmt: skip

APPEARANCES.update({
    "render_pale_cream": ("#D9CDB2", 0.0, 0.92),
    "rubble_stone": ("#857C70", 0.0, 0.95),
    "pink_limestone": ("#C2A78E", 0.0, 0.92),
    "painted_iron_ochre": ("#B0934A", 0.0, 0.7),
    "joinery_brown": ("#43332A", 0.0, 0.65),
    "glazing_dark": ("#20282C", 0.0, 0.12),
    "sheet_pale": ("#B5B3AA", 0.1, 0.7),
    "sign_plaque": ("#46464B", 0.0, 0.7),
    "clock_dark": ("#1C2433", 0.0, 0.3),
    "clock_yellow": ("#D8CC52", 0.0, 0.5),
})  # fmt: skip
ARRISES.update({
    "render_pale_cream": 0.01, "rubble_stone": 0.02, "pink_limestone": 0.012, "painted_iron_ochre": 0.004, "joinery_brown": 0.006,
})  # fmt: skip
CREAM, STONE, MASONRY = "render_pale_cream", "carved_weathered_stone", "weathered_stone"
JOINERY, GLAZING = "joinery_brown", "glazing_dark"

# PLATFORM is the paving at the foot of the wall, a little lower than the edge of the platform.
STREET, PLATFORM, FLAT_ROOF = -4.55, 0.12, -0.2
PARAPET, GARDEN_PARAPET = 1.05, 0.8
FOUNDATION = STREET - 0.4
HALF_LENGTH, HALF_DEPTH = 12.15, 4.15
EAVE, RIDGE = 3.85, 5.25
BAYS = [-9.5 + 3.8 * index for index in range(6)]
TOWN_WINDOWS = (-10.4, -6.4, -2.35, 1.75, 5.7, 9.5)
BRACKETS = [-11.5 + 3.8 * index for index in range(6)]
CANOPY = (-11.7, 7.85)

# Street front: from the corner of the garden wall, around the rounded corner, to the south end.
CORNER_CENTRE, CORNER_RADII = (-5.7, 4.9), (6.6, 7.5)
SOUTH_END = 12.5
ARCH_CROWN = -1.35
STREET_ARCHES = (-1.9, 2.2, 6.3, 10.4)

GARDEN_WALL, CLOCK_X = 5.3, -22.0
GARDEN_WALL_START = -29.6


class Plane:
    """Vertical plane of a wall. `along` is horizontal, and the outside is on its left, seen from above with x, b."""

    def __init__(self, structure, origin, along):
        length = math.hypot(*along)
        self.structure, self.origin = structure, origin
        self.along = (along[0] / length, along[1] / length)
        self.outside = (-self.along[1], self.along[0])

    def point(self, across, height, proud=0):
        return tuple(self.origin[i] + self.along[i] * across + self.outside[i] * proud for i in (0, 1)) + (height,)

    def plate(self, material, outline, proud, inwards, holes=()):
        direction = tuple(-side * (proud + inwards) for side in self.outside) + (0,)
        lift = lambda points: [self.point(*point, proud) for point in points]
        self.structure.add(material, swept(lift(outline), direction, [lift(hole) for hole in holes]))

    def slab(self, material, across, heights, proud, inwards=0.05):
        (left, right), (low, high) = across, heights
        self.plate(material, [(left, low), (right, low), (right, high), (left, high)], proud, inwards)

    def word(self, material, text, centre, base, height, width, proud, thickness=0.025, depth=0.03):
        gap = 0.3
        squeeze = width / (height * (sum(LETTER_WIDTHS[letter] + gap for letter in text) - gap))
        left = centre - width / 2
        for letter in text:
            place = lambda across, up, left=left: self.point(left + across * height * squeeze, base + up * height, proud)
            self.structure.add(material, *ribbon(LETTER_STROKES[letter], place, (*self.outside, 0), thickness, depth))
            left += (LETTER_WIDTHS[letter] + gap) * height * squeeze


def basket_arch(centre, half_width, sill, crown, rise, steps):
    """Outline of an opening with a flattened arch, from the left foot around the head to the right foot."""
    angles = [math.pi * (1 - step / steps) for step in range(steps + 1)]
    head = [(centre + half_width * math.cos(angle), crown - rise + rise * math.sin(angle)) for angle in angles]
    return [(centre - half_width, sill), *head, (centre + half_width, sill)]


class StreetFront:
    """The lower front, measured along its foot from the garden wall."""

    def __init__(self, structure, level):
        self.structure, self.level = structure, level
        (cx, cb), (rx, rb) = CORNER_CENTRE, CORNER_RADII
        count = 90
        self.foot = [(cx - rx * math.cos(math.pi / 2 * i / count), cb + rb * math.sin(math.pi / 2 * i / count)) for i in range(count + 1)]
        self.lengths = [0]
        for start, end in zip(self.foot, self.foot[1:]):
            self.lengths.append(self.lengths[-1] + math.dist(start, end))
        self.curve = self.lengths[-1]
        self.end = self.curve + SOUTH_END - cx

    def at_x(self, x):
        return self.curve + x - CORNER_CENTRE[0]

    def point(self, along, height, proud=0):
        if along >= self.curve:
            return (CORNER_CENTRE[0] + along - self.curve, self.foot[-1][1] + proud, height)
        index = max(i for i, length in enumerate(self.lengths[:-1]) if length <= along + 1e-9)
        start, end = self.foot[index], self.foot[index + 1]
        share = (along - self.lengths[index]) / (self.lengths[index + 1] - self.lengths[index])
        x, b = (start[i] + share * (end[i] - start[i]) for i in (0, 1))
        normal = ((x - CORNER_CENTRE[0]) / CORNER_RADII[0] ** 2, (b - CORNER_CENTRE[1]) / CORNER_RADII[1] ** 2)
        size = math.hypot(*normal)
        return (x + normal[0] / size * proud, b + normal[1] / size * proud, height)

    def strip(self, material, heights, proud, inwards, openings=(), extent=None):
        """Wall or moulding that follows the front. Openings: outlines of `basket_arch`, standing on the bottom."""
        low, high = heights
        first, last = extent or (0, self.end)
        steps = (32, 10, 4)[self.level]
        curve = [self.curve * step / steps for step in range(steps + 1)]
        free = lambda along: all(not outline[0][0] - 0.15 < along < outline[-1][0] + 0.15 for outline in openings)
        samples = [(along, low) for along in {first, last, *(c for c in curve if first < c < last)} if free(along)]
        samples = sorted(samples)
        for outline in openings:
            index = sum(along < outline[0][0] for along, _ in samples)
            samples[index:index] = outline
        levels = {}
        for along, height in samples:
            levels.setdefault(round(along, 6), []).append(height)
        outer, inner = (lambda along, height, offset=offset: self.point(along, height, offset) for offset in (proud, -inwards))
        faces = []
        for (s0, h0), (s1, h1) in zip(samples, samples[1:]):
            if abs(s0 - s1) < 1e-9:
                faces.append([outer(s0, h0), outer(s0, h1), inner(s0, h1), inner(s0, h0)])
                continue
            right = [(s1, h) for h in sorted(levels[round(s1, 6)]) if h > h1 + 1e-6]
            left = [(s0, h) for h in sorted(levels[round(s0, 6)], reverse=True) if h > h0 + 1e-6]
            side = [(s0, h0), (s1, h1), *right, (s1, high), (s0, high), *left]
            faces += [[outer(*point) for point in side], [inner(*point) for point in side]]
            faces += [[outer(s0, h0), outer(s1, h1), inner(s1, h1)], [outer(s0, h0), inner(s1, h1), inner(s0, h0)]]
            faces.append([outer(s0, high), outer(s1, high), inner(s1, high), inner(s0, high)])
        for along in (samples[0][0], samples[-1][0]):
            faces.append([outer(along, low), inner(along, low), inner(along, high), outer(along, high)])
        self.structure.add(material, polyhedron(faces))


def joinery(plane, half_width, sill, crown, rise, level, transom=2.35):
    """Glazed timber doors that fill an opening. The middle of the opening is at 0 on the plane."""
    steps = (20, 8, 4)[level]
    outline = basket_arch(0, half_width, sill, crown, rise, steps)
    plane.plate(GLAZING, outline, 0, 0.02)
    if level == 2:
        return
    bar = lambda across, heights, thickness=0.05: plane.slab(JOINERY, across, heights, thickness, 0)
    top = sill + transom
    bar((-half_width, half_width), (top - 0.08, top + 0.08), 0.07)
    bar((-0.07, 0.07), (sill, crown - 0.05), 0.06)
    bar((-half_width, half_width), (sill, sill + 0.55))
    if level == 1:
        return
    inner = basket_arch(0, half_width - 0.1, sill + 0.05, crown - 0.1, rise - 0.05, steps)
    plane.plate(JOINERY, outline, 0.05, 0, [inner])
    for x in (-half_width / 2, half_width / 2):
        bar((x - 0.05, x + 0.05), (sill, crown - 0.22))
    for x in (-0.75, -0.25, 0.25, 0.75):
        bar((x * half_width - 0.018, x * half_width + 0.018), (sill + 0.55, top), 0.03)
    for share in (0.33, 0.67):
        height = sill + 0.55 + share * (top - sill - 0.55)
        bar((-half_width, half_width), (height - 0.018, height + 0.018), 0.03)
    # Rails and raised panels at the foot of the doors, hinges and handles.
    for side in (-1, 1):
        for share in (0.28, 0.72):
            middle = side * half_width * share
            reach = half_width * 0.16
            bar((middle - reach, middle + reach), (sill + 0.12, sill + 0.45), 0.07)
        bar(sorted((side * half_width, side * 0.07)), (sill + 0.5, sill + 0.58), 0.075)
        for height in (sill + 0.25, sill + 1.2, top - 0.25):
            plane.slab("bare_steel", sorted((side * (half_width - 0.1), side * (half_width - 0.13))), (height, height + 0.1), 0.08, 0)
        handle = [plane.point(side * 0.1, sill + rise, proud) for rise, proud in ((1.0, 0.06), (1.02, 0.11), (1.2, 0.11), (1.22, 0.06))]
        plane.structure.add("bare_steel", pipe(handle, 0.01, 6))


def wall_lamp(structure, foot, ahead):
    """Small street lamp on a bracket. `ahead` is one metre in front of `foot`."""
    out = tuple(b - a for a, b in zip(foot, ahead))
    at = lambda reach, rise: (foot[0] + out[0] * reach, foot[1] + out[1] * reach, foot[2] + rise)
    structure.add("lamp_housing", pipe([at(0, 0), at(0.25, 0.08), at(0.5, 0.1)], 0.02, 8), turned(at(0.42, 0.08), at(0.78, 0.13), [(0, 0.03), (0.2, 0.08), (0.7, 0.09), (1, 0.04)], 12))
    structure.add("lamp_glass", dome(at(0.62, 0.05), (0, 0, -1), 0.07, 0.05, 12, 2))


def lower_building(structure, level):
    front = StreetFront(structure, level)
    steps = (20, 8, 4)[level]
    # (middle, half width, crown above the street): side door, main door and first bay on the curve, then the bays.
    openings = [(1.75, 0.65, 2.75), (4.75, 1.25, 3.0), (front.curve - 2.1, 1.45, 3.2)]
    openings += [(front.at_x(x), 1.45, 3.2) for x in STREET_ARCHES]
    outlines = [basket_arch(middle, half, STREET, STREET + crown, half * 0.72, steps) for middle, half, crown in openings]
    front.strip(CREAM, (STREET, FLAT_ROOF - 0.25), 0, 0.45, outlines if level < 2 else ())
    front.strip(CREAM, (FOUNDATION, STREET), 0, 0.45)
    for middle, half, crown in openings:
        start, end = front.point(middle - half, 0), front.point(middle + half, 0)
        centre = tuple((start[i] + end[i]) / 2 for i in (0, 1))
        plane = Plane(structure, centre, (end[0] - start[0], end[1] - start[1]))
        recess = -0.3 if level < 2 else 0.12
        plane.origin = plane.point(0, 0, recess)[:2]
        joinery(plane, half, STREET + 0.2, STREET + crown, half * 0.72, level, 2.2)
        plane.slab("concrete", (-half - 0.1, half + 0.1), (STREET - 0.05, STREET + 0.2), 0.32 if level < 2 else 0, 0.05)
    courses = (((FLAT_ROOF - 0.25, FLAT_ROOF - 0.12), 0.12), ((FLAT_ROOF - 0.12, FLAT_ROOF + 0.02), 0.25))
    if level == 0:
        courses = (((FLAT_ROOF - 0.34, FLAT_ROOF - 0.25), 0.04), ((FLAT_ROOF - 0.25, FLAT_ROOF - 0.19), 0.09), ((FLAT_ROOF - 0.19, FLAT_ROOF - 0.12), 0.15),
                   ((FLAT_ROOF - 0.12, FLAT_ROOF - 0.02), 0.25), ((FLAT_ROOF - 0.02, FLAT_ROOF + 0.02), 0.28))  # fmt: skip
        edges = [0, *(outline[end][0] for outline in outlines for end in (0, -1)), front.end]
        for start, end in zip(edges[::2], edges[1::2]):
            front.strip(CREAM, (STREET, STREET + 0.4), 0.035, 0.1, extent=(start, end))
    for heights, proud in courses:
        front.strip(CREAM, heights, proud if level < 2 else 0.2, 0.45)
    front.strip(CREAM, (FLAT_ROOF + 0.02, PARAPET - 0.1), 0, 0.25)
    front.strip(CREAM, (PARAPET - 0.1, PARAPET), 0.05 if level < 2 else 0, 0.3)
    if level == 0:
        for start, end in ((6.2, 9.3), (9.6, 12.6), (12.9, 16.6), (17.0, 20.6), (21.0, 24.6), (25.0, front.end - 0.3)):
            front.strip(CREAM, (FLAT_ROOF + 0.18, PARAPET - 0.22), 0.03, 0.05, extent=(start, end))
        for x in (-3.95, 8.35):
            line = [(x, 12.62, FLAT_ROOF - 0.12), (x, 12.6, FLAT_ROOF - 0.35), (x, 12.48, FLAT_ROOF - 0.6), (x, 12.48, STREET)]
            structure.add("zinc", pipe(line, 0.055, 10))
            for height in (STREET + 0.3, STREET + 1.8, STREET + 3.2):
                structure.add("galvanised_steel", upright(x, 12.48, [(height, 0.062), (height + 0.03, 0.062)], 10))
        for along in (front.curve - 4.1, front.at_x(0.2), front.at_x(8.0)):
            wall_lamp(structure, front.point(along, FLAT_ROOF - 0.75), front.point(along, FLAT_ROOF - 0.75, 1))
    # Flat roof, south wall and the back of the parapet.
    count = (14, 7, 4)[level]
    edge = [front.point(front.curve * step / count, FLAT_ROOF - 0.2, -0.2) for step in range(count + 1)]
    edge += [(SOUTH_END - 0.2, 12.2, FLAT_ROOF - 0.2), (SOUTH_END - 0.2, 4.0, FLAT_ROOF - 0.2), (-12.1, 4.0, FLAT_ROOF - 0.2)]
    structure.add("concrete", swept(edge, (0, 0, 0.2)))
    south = Plane(structure, (SOUTH_END, 0), (0, -1))
    south.slab(CREAM, (-12.35, -HALF_DEPTH), (FOUNDATION, PARAPET), 0, 0.3)
    south.slab(CREAM, (-HALF_DEPTH - 0.02, HALF_DEPTH), (FOUNDATION, 0.1), 0, 0.5)


def gable_roof(structure, x_range, half_depth, eave, ridge, middle=0.0, material="roof_tiles", ribs=False):
    """Two slopes 0.1 m thick. `eave` and `ridge` are the heights of their top."""
    left, right = middle - half_depth, middle + half_depth
    top = [(left, eave), (middle, ridge), (right, eave)]
    structure.add(material, prism("x", top + [(b, height - 0.1) for b, height in reversed(top)], x_range))
    if ribs:
        slope = (ridge - eave) / half_depth
        for side in (-1, 1):
            structure.add("ridge_tiles", *tile_ends(x_range, (middle + side * (half_depth + 0.03), eave - 0.02), slope, side))
        structure.add("ridge_tiles", *tile_row((x_range[0], middle, ridge + 0.01), (x_range[1], middle, ridge + 0.01), 0.12))


def bay(plane, centre, kind, level):
    """Bay of the platform side: flattened arch in a raised surround."""
    half, crown = 0.7, PLATFORM + 2.4
    steps = (14, 6, 3)[level]
    outline = basket_arch(centre, half, PLATFORM - 0.05, crown, 0.17, steps)
    if level == 2:
        plane.plate(GLAZING if kind == "glass" else "sheet_pale", outline, 0.03, 0)
        return
    outer = basket_arch(centre, half + 0.24, PLATFORM - 0.05, crown + 0.24, 0.26, steps)
    plane.plate(CREAM, outer[:1] + outer[1:-1] + outer[-1:] + outline[::-1], 0.05, 0.3)
    if kind == "glass":
        plane.plate(GLAZING, outline, -0.2, 0.22)
        if level == 0:
            plane.slab("painted_steel_dark", (centre - 0.03, centre + 0.03), (PLATFORM, crown - 0.02), -0.17, 0.2)
            plane.slab("painted_steel_dark", (centre - half, centre + half), (crown - 0.2, crown - 0.13), -0.17, 0.2)
            for height in (1.1, 1.55):
                plane.slab("sheet_pale", (centre - half, centre + half), (height, height + 0.03), -0.18, 0.2)
            for side in (-1, 1):
                post = centre + side * (half + 0.06)
                plane.slab("painted_steel_dark", (post - 0.05, post + 0.05), (PLATFORM - 0.05, PLATFORM + 0.7), 0.16, 0)
        return
    plane.plate("sheet_pale", outline, -0.18, 0.2)
    if level == 0:
        plane.slab(CREAM, (centre - 0.03, centre + 0.03), (PLATFORM, crown - 0.02), -0.15, 0.2)
        for height in (PLATFORM + 0.75, PLATFORM + 1.95):
            plane.slab(CREAM, (centre - half, centre + half), (height, height + 0.09), -0.15, 0.2)
        for side in (-1, 1):
            for low, high in ((PLATFORM + 0.12, PLATFORM + 0.66), (PLATFORM + 0.94, PLATFORM + 1.86)):
                plane.slab("sheet_pale", sorted((centre + side * 0.12, centre + side * 0.58)), (low, high), -0.165, 0.2)
        grip = [plane.point(centre + 0.07, height, proud) for height, proud in ((1.12, -0.16), (1.14, -0.1), (1.32, -0.1), (1.34, -0.16))]
        plane.structure.add("bare_steel", pipe(grip, 0.01, 6))
    if level == 0:
        # Stone step and drip moulding.
        plane.slab("concrete", (centre - half - 0.2, centre + half + 0.2), (PLATFORM - 0.12, PLATFORM + 0.02), 0.3, 0.3)


def upper_building(structure, level):
    platform = Plane(structure, (0, -HALF_DEPTH), (-1, 0))
    town = Plane(structure, (0, HALF_DEPTH), (1, 0))
    north = Plane(structure, (-HALF_LENGTH, 0), (0, 1))
    south = Plane(structure, (HALF_LENGTH, 0), (0, -1))
    outline = [(-HALF_LENGTH, -0.4), (HALF_LENGTH, -0.4), (HALF_LENGTH, EAVE - 0.05), (-HALF_LENGTH, EAVE - 0.05)]
    holes = [basket_arch(-x, 0.8, PLATFORM - 0.05, PLATFORM + 2.5, 0.2, (14, 6, 3)[level]) for x in BAYS]
    platform.plate(CREAM, outline, 0, 0.4, holes if level < 2 else ())
    town.plate(CREAM, outline, 0, 0.4)
    reach = HALF_DEPTH + 0.35
    slope = (RIDGE - EAVE) / reach
    side = HALF_DEPTH - 0.02
    peak = [(-side, -0.4), (side, -0.4), (side, EAVE - 0.05), (0, RIDGE - 0.08), (-side, EAVE - 0.05)]
    for index, x in enumerate(BAYS):
        bay(platform, -x, "glass" if index == 0 else "door", level)
    for gable in (north, south):
        gable.plate(CREAM, peak, 0, 0.4)
    # Cornice, then the raking cornice of the gables.
    for plane in (platform, town):
        plane.slab(CREAM, (-HALF_LENGTH - 0.25, HALF_LENGTH + 0.25), (EAVE - 0.38, EAVE - 0.02), 0.3)
        if level == 0:
            plane.slab(CREAM, (-HALF_LENGTH - 0.12, HALF_LENGTH + 0.12), (EAVE - 0.55, EAVE - 0.38), 0.14)
            plane.slab("zinc", (-HALF_LENGTH - 0.26, HALF_LENGTH + 0.26), (EAVE - 0.02, EAVE + 0.05), 0.4, 0)
    for gable in (north, south):
        if level < 2:
            edge = lambda across, drop: RIDGE - slope * abs(across) - drop
            end = reach - 0.02
            outer = [(-end, edge(end, 0.08)), (0, edge(0, 0.08)), (end, edge(end, 0.08))]
            inner = [(end, edge(end, 0.4)), (0, edge(0, 0.4)), (-end, edge(end, 0.4))]
            gable.plate(CREAM, outer + inner, 0.25, 0)
    gable_roof(structure, (-HALF_LENGTH - 0.28, -11.2), reach, EAVE, RIDGE, material="roof_sheet")
    gable_roof(structure, (-11.2, HALF_LENGTH + 0.28), reach, EAVE + 0.05, RIDGE + 0.05, ribs=level == 0)
    if level < 2:
        structure.add("render_grey", box((6.5, 7.1), (-1.3, -0.8), (4.6, 5.65)))
        structure.add("concrete", box((6.42, 7.18), (-1.38, -0.72), (5.65, 5.75)))
    if level:
        return
    for side in (-1, 1):
        structure.add("ridge_tiles", *tile_row((-11.2, side * 4.5, EAVE + 0.06), (-11.2, 0, RIDGE + 0.05), 0.09))
        structure.add("ridge_tiles", *tile_row((HALF_LENGTH + 0.2, side * 4.5, EAVE + 0.06), (HALF_LENGTH + 0.2, 0, RIDGE + 0.05), 0.09))
    structure.add("zinc", box((6.36, 7.24), (-1.44, -0.66), (4.75, 5.05)))
    for x in (6.65, 6.95):
        structure.add("ridge_tiles", upright(x, -1.05, [(5.75, 0.12), (5.8, 0.11), (6.05, 0.09), (6.07, 0.115), (6.12, 0.115), (6.12, 0.08), (5.95, 0.075)], 12))
    for x, b in ((-11.75, -2.3), (-4.4, -1.5), (2.6, -1.6)):
        top = RIDGE + slope * b + 0.28
        structure.add("brick", box((x - 0.11, x + 0.11), (b - 0.11, b + 0.11), (top - 0.5, top)))
    # Small windows above the lower roof: one glazed, the others walled up.
    for x in TOWN_WINDOWS:
        frame = [(x - 0.6, 1.85), (x + 0.6, 1.85), (x + 0.6, 2.9), (x - 0.6, 2.9)]
        inner = [(x - 0.55, 1.9), (x + 0.55, 1.9), (x + 0.55, 2.85), (x - 0.55, 2.85)]
        town.plate(CREAM, frame, 0.04, 0, [inner])
        if x == TOWN_WINDOWS[1]:
            town.plate(GLAZING, inner, 0.01, 0)
            for bar in (-0.27, 0, 0.27):
                town.slab("zinc", (x + bar - 0.02, x + bar + 0.02), (1.9, 2.85), 0.03, 0)
            town.slab("zinc", (x - 0.55, x + 0.55), (2.35, 2.39), 0.03, 0)
    for plane in (platform,):
        edges = [-HALF_LENGTH - 0.03, *(x + side * 0.96 for x in BAYS for side in (-1, 1)), HALF_LENGTH + 0.03]
        for start, end in zip(edges[::2], edges[1::2]):
            plane.slab(CREAM, (start, end), (-0.35, PLATFORM + 0.45), 0.05, 0)
        for side in (-1, 1):
            plane.slab(CREAM, sorted((side * (HALF_LENGTH - 0.4), side * (HALF_LENGTH + 0.03))), (PLATFORM + 0.45, EAVE - 0.55), 0.04, 0)
    for gable in (north, south):
        for side in (-1, 1):
            gable.slab(CREAM, sorted((side * (HALF_DEPTH - 0.4), side * (HALF_DEPTH + 0.03))), (-0.35, EAVE - 0.4), 0.04, 0)
    centre, half, tall = 0.0, 1.3, 0.34
    corners = [(-half, -tall + 0.12), (-half + 0.12, -tall + 0.12), (-half + 0.12, -tall), (half - 0.12, -tall),
               (half - 0.12, -tall + 0.12), (half, -tall + 0.12), (half, tall - 0.12), (half - 0.12, tall - 0.12),
               (half - 0.12, tall), (-half + 0.12, tall), (-half + 0.12, tall - 0.12), (-half, tall - 0.12)]  # fmt: skip
    north.plate("sign_plaque", [(centre + x, 3.45 + height) for x, height in corners], 0.05, 0)
    north.word("painted_iron_ochre", "FRONTIGNAN", centre, 3.24, 0.42, 2.25, 0.05, 0.022)


def platform_canopy(structure, level):
    """Ribbed sheet on wrought-iron brackets."""
    iron = "painted_iron_ochre"
    wall, edge = -HALF_DEPTH, -6.72
    top = lambda b: 3.0 + 0.07 * (b - wall) / (wall - edge)
    if level:
        structure.add("sheet_pale", prism("x", [(wall, top(wall)), (edge, top(edge)), (edge, top(edge) - 0.035), (wall, top(wall) - 0.035)], CANOPY))
    if level < 2:
        structure.add(iron, box(CANOPY, (edge + 0.08, edge + 0.14), (2.77, 2.9)))
    if level == 0:
        # Ribbed sheet, as from above and from below.
        count = 50
        pitch = (CANOPY[1] - CANOPY[0]) / count
        line = [(CANOPY[0] + pitch * (index + share), rise) for index in range(count) for share, rise in ((0, 0), (0.62, 0), (0.7, 0.05), (0.92, 0.05))]
        line.append((CANOPY[1], 0))
        outline = [(x, edge, top(edge) + rise) for x, rise in line] + [(x, edge, top(edge) + rise - 0.012) for x, rise in reversed(line)]
        structure.add("sheet_pale", swept(outline, (0, wall - edge, top(wall) - top(edge))))
        # Gutter along the front edge, with its pipe at the end.
        centre = (edge - 0.05, top(edge) - 0.06)
        structure.add("zinc", prism("x", arc(centre, 0.07, 180, 360, 8) + arc(centre, 0.06, 360, 180, 8), CANOPY))
        structure.add("zinc", pipe([(CANOPY[1] - 0.1, edge - 0.05, centre[1] - 0.06), (CANOPY[1] - 0.1, edge + 0.1, 2.75), (CANOPY[1] - 0.1, wall - 0.1, 2.5), (CANOPY[1] - 0.1, wall - 0.08, 0.2)], 0.04, 10))
        for b in (-4.75, -6.1):
            structure.add(iron, box(CANOPY, (b - 0.03, b + 0.03), (2.88, 2.97)))
        structure.add(iron, box(CANOPY, (-5.5, -5.42), (2.82, 2.93)))
    for x in BRACKETS:
        across = (x - 0.035, x + 0.035)
        plate = lambda outline, holes=(), across=across: structure.add(iron, prism("x", outline, across, holes))
        steps = (18, 6, 3)[level]
        quarter = [(wall - 1.98 * (1 - math.sin(angle)), 1.05 + 1.5 * math.cos(angle) ** 0.9)
                   for angle in (math.pi / 2 * step / steps for step in range(steps + 1))]  # fmt: skip
        quarter[-1] = (wall - 0.03, 1.05)
        if level == 2:
            plate([(wall, 1.0), (wall, 2.8), (edge + 0.2, 2.8), (edge + 0.4, 2.6), quarter[1]])
            continue
        if level == 0:
            tee = [(-0.01, -0.035), (0.005, -0.035), (0.005, -0.008), (0.05, -0.008), (0.05, 0.008), (0.005, 0.008), (0.005, 0.035), (-0.01, 0.035)]
            structure.add(iron, moulding([(x, *point) for point in reversed(quarter)], tee, (-1, 0, 0)))
        else:
            for start, end in zip(quarter, quarter[1:]):
                structure.add(iron, beam((x, *start), (x, *end), 0.07, 0.05))
        plate([(wall, 1.0), (wall - 0.1, 1.0), (wall - 0.1, 2.9), (wall, 2.9)])
        plate([(wall, 2.55), (edge + 0.45, 2.55), (edge + 0.45, 2.61), (wall, 2.61)])
        plate([(wall, 2.8), (edge + 0.12, 2.8), (edge + 0.12, 2.88), (wall, 2.88)])
        if level == 1:
            continue
        for index in range(10):
            b = wall - 0.2 - 0.215 * index
            plate([(b, 2.61), (b - 0.06, 2.61), (b - 0.06, 2.8), (b, 2.8)])
        for b, height, radius in ((-0.4, 2.22, 0.3), (-0.86, 2.4, 0.14), (-0.25, 1.77, 0.14), (-0.18, 1.5, 0.08)):
            count = 20 if radius > 0.2 else 12
            circle = lambda size: arc((wall + b, height), size, 0, 360 * (1 - 1 / count), count - 1)
            plate(circle(radius), [circle(radius - 0.045)])
        for side in (-1, 1):
            face = x + side * 0.035
            for b, height in ((-0.05, 1.15), (-0.05, 1.6), (-0.05, 2.05), (-0.05, 2.5), (-0.05, 2.84), (-0.6, 2.58), (-1.2, 2.58), (-1.8, 2.58), (-0.6, 2.84), (-1.2, 2.84), (-1.8, 2.84), (-2.3, 2.84)):
                structure.add(iron, rivet((face, wall + b, height), (side, 0, 0), 0.016))


def garden_wall(structure, level):
    wall = Plane(structure, (CLOCK_X, GARDEN_WALL), (1, 0))
    across = (GARDEN_WALL_START - CLOCK_X, -11.9 - CLOCK_X)
    steps = (20, 8, 3)[level]
    arches = [basket_arch(centre, half, STREET - 0.05, ARCH_CROWN + 0.1, rise, steps)
              for centre, half, rise in ((-3.35, 1.6, 0.85), (0, 0.72, 0.68), (3.2, 1.6, 0.85), (7.2, 1.6, 0.85))]  # fmt: skip
    outline = [(across[0], FOUNDATION), (across[1], FOUNDATION), (across[1], FLAT_ROOF - 0.25), (across[0], FLAT_ROOF - 0.25)]
    wall.plate(MASONRY, outline, 0, 0.55, arches if level < 2 else ())
    if level < 2:
        wall.slab("rubble_stone", (-5.2, 9.0), (FOUNDATION, ARCH_CROWN + 0.15), -0.25, 0.6)
    else:
        for arch in arches:
            wall.plate("rubble_stone", arch, 0.03, 0)
    ends = (across[0] - 0.02, across[1] + 0.02)
    wall.slab(STONE, ends, (FLAT_ROOF - 0.25, FLAT_ROOF - 0.01), 0.2, 0.5)
    wall.slab(STONE, ends, (FLAT_ROOF - 0.01, GARDEN_PARAPET - 0.1), 0, 0.35)
    wall.slab(STONE, ends, (GARDEN_PARAPET - 0.1, GARDEN_PARAPET), 0.05, 0.42)
    if level == 0:
        for start, end in ((-7.4, -4.6), (-4.3, -1.7), (1.7, 5.0), (5.3, 8.9)):
            wall.slab(STONE, (start, end), (FLAT_ROOF + 0.15, GARDEN_PARAPET - 0.22), 0.03, 0)
        wall.slab(STONE, ends, (FLAT_ROOF - 0.32, FLAT_ROOF - 0.25), 0.07, 0.3)
        wall.slab(STONE, ends, (FLAT_ROOF - 0.05, FLAT_ROOF), 0.24, 0.3)
        paving(structure, wall, arches)
        for x in (-5.9, 5.2):
            centre = [wall.point(x, 0.3, proud) for proud in (0, 0.1, 0.112)]
            structure.add("loudspeaker", turned(centre[0], centre[1], [(0, 0.15), (0.7, 0.17), (1, 0.16)], 20))
            structure.add("loudspeaker_mesh", dome(centre[1], (0, 1, 0), 0.14, 0.02, 20, 2))


def paving(structure, wall, arches):
    """Six-sided rough stones that fill the arches."""
    size = 0.27
    for arch in arches:
        left, right, crown = arch[0][0], arch[-1][0], max(height for _, height in arch)
        for row in range(math.ceil((crown - STREET) / (1.5 * size)) + 1):
            for column in range(math.ceil((right - left) / (3**0.5 * size)) + 1):
                x, height = left + (column + 0.5 * (row % 2)) * 3**0.5 * size, STREET + 1.5 * size * row
                if height > crown + size:
                    continue
                corners = [math.pi / 3 * step for step in range(6)]
                ring = lambda radius, proud: [wall.point(x + radius * math.sin(angle), height + radius * math.cos(angle), proud) for angle in corners]
                proud = -0.24 + 0.012 * ((3 * row + 5 * column) % 4)
                front, rear = ring(size * 0.88, proud), ring(size * 0.97, proud - 0.05)
                # Only the front shows: the stones are set in the wall.
                sides = [[[rear[step - 1], rear[step], front[step], front[step - 1]]] for step in range(6)]
                structure.add("rubble_stone", Solid([[front], *sides]))


def clock_turret(structure, level):
    material = "pink_limestone"
    front = Plane(structure, (CLOCK_X, GARDEN_WALL + 0.15), (1, 0))
    rear = Plane(structure, (CLOCK_X, GARDEN_WALL - 0.75), (-1, 0))
    front.slab(material, (-1.32, 1.32), (FLAT_ROOF - 0.03, 0.85), 0.2, 0.9)
    front.plate(material, [(-1.18, 0.85), (1.18, 0.85), (1.18, 2.8), (-1.18, 2.8)], 0, 0.9)
    steps = (24, 10, 4)[level]
    pediment = arc((0, 2.6), 0.98, 20, 160, steps)
    front.plate(material, [(1.05, 2.6), *pediment, (-1.05, 2.6)], 0.02, 0.92)
    # Hood: two short horizontal ends and the curve between them.
    outer, inner = arc((0, 2.6), 1.06, 22, 158, steps), arc((0, 2.6), 0.88, 158, 22, steps)
    hood = [(1.4, 2.68), (1.4, 2.95), (1.12, 3.03), *outer, (-1.12, 3.03), (-1.4, 2.95), (-1.4, 2.68), *inner]
    front.plate(STONE, hood, 0.2, 1.1)
    front.plate(STONE, [(-0.24, 3.2), (0.24, 3.2), (0.27, 3.76), (-0.27, 3.76)], 0.26, 1.16)
    sides = (40, 14, 8)[level]
    circle = lambda radius: arc((0, 2.53), radius, 0, 360 * (1 - 1 / sides), sides - 1)
    front.plate("clock_dark", circle(0.44), 0.06, 0)
    if level == 2:
        return
    front.slab(STONE, (-1.42, 1.42), (0.75, 0.87), 0.26, 1.05)
    front.slab(STONE, (-1.45, 1.45), (FLAT_ROOF - 0.2, FLAT_ROOF - 0.02), 0.32, 0.85)
    front.plate(material, circle(0.64), 0.04, 0, [circle(0.44)])
    front.plate("carved_limestone", [(-0.68, 0.98), (0.68, 0.98), (0.68, 1.95), (0.45, 1.86), (0, 1.8), (-0.45, 1.86), (-0.68, 1.95)], 0.03, 0)
    rear.plate("carved_limestone", basket_arch(0, 0.6, 0.98, 2.95, 0.6, 8), 0.03, 0)
    if level:
        return
    for plane in (front, rear):
        for side in (-1, 1):
            plane.slab(material, sorted((side * 0.78, side * 1.18)), (0.87, 2.35), 0.06, 0)
            plane.slab(material, sorted((side * 0.74, side * 1.24)), (2.35, 2.48), 0.1, 0)
            plane.slab(material, sorted((side * 0.74, side * 1.22)), (0.87, 1.05), 0.1, 0)
    for side in (-1, 1):
        foot = [(1.18, 0.8), (1.5, 0.8), (1.5, 1.12), (1.36, 1.14), (1.18, 1.35)]
        front.plate(STONE, [(side * x, height) for x, height in foot], -0.1, 0.75)
        across = [(0.28, FLAT_ROOF - 0.2), (0.0, FLAT_ROOF - 0.2), (0.0, -0.95), (0.12, -0.9), (0.26, -0.6)]
        bracket = [(CLOCK_X + side * 0.95 - 0.16, GARDEN_WALL + b, height) for b, height in across]
        structure.add(STONE, swept(bracket, (0.32, 0, 0)))
    front.plate("joinery_brown", circle(0.5), 0.09, 0, [circle(0.43)])
    ring = [front.point(*point, 0.04) for point in arc((0, 2.53), 0.57, 0, 360, 40)]
    structure.add(material, moulding(ring, [(-0.05, -0.02), (-0.05, 0.03), (0.0, 0.05), (0.05, 0.03), (0.05, -0.02)], (0, 1, 0)))
    for hour in range(12):
        near, far = (arc((0, 2.53), radius, 30 * hour, 30 * hour, 1)[0] for radius in (0.31, 0.4))
        structure.add("clock_yellow", round_bar(front.point(*near, 0.065), front.point(*far, 0.065), 0.012, 4))
    for angle, length, width in ((52, 0.36, 0.018), (112, 0.24, 0.026)):
        tip = arc((0, 2.53), length, angle, angle, 1)[0]
        structure.add("clock_yellow", round_bar(front.point(0, 2.53, 0.075), front.point(*tip, 0.075), width, 4))
    front.word(STONE, "FRONTIGNAN", 0, 0.15, 0.32, 2.35, 0.2, 0.018, 0.02)


def second_building(structure, level):
    """Small building north of the garden, with barred windows."""
    (start, end), (rear, front), eave, ridge, middle = (-39.4, -28.7), (-4.45, 3.95), 3.6, 5.2, -0.25
    base = -0.5
    outline = [(rear, base), (front, base), (front, eave), (middle, ridge - 0.08), (rear, eave)]
    structure.add(CREAM, prism("x", outline, (start, end)))
    gable_roof(structure, (start - 0.1, end + 0.1), middle - rear + 0.3, eave + 0.05, ridge + 0.1, middle, ribs=level == 0)
    track = Plane(structure, (end, rear), (-1, 0))
    for across in (1.9, 4.2, 6.5, 8.8):
        track.slab(GLAZING, (across - 0.33, across + 0.33), (0.7, 2.7), 0.015, 0)
        if level < 2:
            track.slab(CREAM, (across - 0.42, across + 0.42), (0.6, 0.7), 0.08, 0)
        if level == 0:
            for bar in (-0.24, -0.08, 0.08, 0.24):
                structure.add("painted_iron_ochre", round_bar(track.point(across + bar, 0.7, 0.07), track.point(across + bar, 2.7, 0.07), 0.013, 4))
            for height in (0.95, 2.45):
                structure.add("painted_iron_ochre", round_bar(track.point(across - 0.33, height, 0.07), track.point(across + 0.33, height, 0.07), 0.013, 4))
    if level == 0:
        structure.add("sheet_pale", round_bar((start - 0.1, rear - 0.36, eave - 0.02), (end + 0.1, rear - 0.36, eave - 0.02), 0.07, 12))
        structure.add("sheet_pale", round_bar((end - 0.12, rear - 0.07, 0.2), (end - 0.12, rear - 0.07, eave - 0.1), 0.05, 12))
        gable = Plane(structure, (end, middle), (0, -1))
        slope = (ridge - eave) / (middle - rear)
        reach = middle - rear + 0.2
        edge = lambda across, drop: ridge - slope * abs(across) - drop
        gable.plate(STONE, [(-reach, edge(reach, 0.02)), (0, edge(0, 0.02)), (reach, edge(reach, 0.02)),
                            (reach, edge(reach, 0.25)), (0, edge(0, 0.25)), (-reach, edge(reach, 0.25))], 0.08, 0)  # fmt: skip


def station(level):
    structure = Structure("frontignan_station", level)
    for part in (lower_building, upper_building, platform_canopy, garden_wall, clock_turret, second_building):
        part(structure, level)
    return structure.assembly()


MODELS = {"frontignan_station": station}
