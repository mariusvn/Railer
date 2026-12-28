"""Stations between Baillargues and Nîmes: Lunel-Viel, Lunel, Gallargues, Vergèze, Milhaud, Saint-Césaire.
Sources and confidence: REFERENCES.md.

`h` 0 is the platform and the tracks are towards positive `b`. `x` 0 and `b` 0 are in the middle of the main block.
The side of the street only has its outline and its openings.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station", "midi_line_stations")]
from lettering import LETTER_STROKES, LETTER_WIDTHS  # noqa: E402
from faceted_pipe import pipe  # noqa: E402
from midi_shapes import House, Wall, chimney, downpipe, gable_roof, gutter, hip_roof, sign_board  # noqa: E402
from structure_document import publish  # noqa: E402
from structure_shapes import (  # noqa: E402
    APPEARANCES, ARRISES, Structure, arc, box, polyhedron, prism, round_bar, tile_row,
)

APPEARANCES.update({
    "white_limestone": ("#DAD2C0", 0.0, 0.9),
    "carved_white_limestone": ("#DAD2C0", 0.0, 0.9),
    "render_vergeze": ("#D0A052", 0.0, 0.92),
    "render_lunel": ("#E4D3AE", 0.0, 0.92),
    "render_lunel_viel": ("#A89A80", 0.0, 0.95),
    "render_gallargues": ("#C9BCA4", 0.0, 0.95),
    "render_milhaud": ("#CF8F74", 0.0, 0.92),
    "render_milhaud_low": ("#E3D5B0", 0.0, 0.92),
    "render_saint_cesaire": ("#DCCBA6", 0.0, 0.92),
    "station_concrete": ("#D9C9A0", 0.0, 0.9),
    "marquise_iron": ("#C9BE86", 0.0, 0.55),
    "rubble_stone": ("#A99E88", 0.0, 0.95),
    "shutter_blue": ("#A9CBD0", 0.0, 0.6),
    "roller_shutter": ("#D5D8D8", 0.1, 0.5),
    "window_brown": ("#8A4A2A", 0.0, 0.55),
    "sign_face_blue": ("#1F3F7F", 0.0, 0.4),
    "flat_roof_dark": ("#8C857B", 0.0, 0.9),
    "tunnel_shade": ("#1B1A18", 0.0, 1.0),
    "clay_tiles": ("#A9654A", 0.0, 0.9),
    "clay_tile_pieces": ("#A9654A", 0.0, 0.9),
    "brick": ("#9A4C38", 0.0, 0.9),
})  # fmt: skip
ARRISES.update({"white_limestone": 0.012, "carved_white_limestone": 0.012, "station_concrete": 0.02, "brick": 0.01})
LETTER_STROKES.setdefault("H", [[(0.05, 0), (0.05, 1)], [(0.7, 0), (0.7, 1)], [(0.05, 0.52), (0.7, 0.52)]])
LETTER_WIDTHS.setdefault("H", 0.75)

STONE = "carved_white_limestone"
GROUND = -0.7


def segmental(centre, half, low, high, rise, steps):
    """Outline of an opening whose head is a flat arc."""
    if rise <= 0:
        return [(centre - half, low), (centre + half, low), (centre + half, high), (centre - half, high)]
    radius = (half**2 + rise**2) / (2 * rise)
    reach = math.degrees(math.asin(half / radius))
    return [(centre - half, low), (centre + half, low), *arc((centre, high - radius), radius, 90 - reach, 90 + reach, steps)]


def opening(wall, centre, half, low, high, fill, rise=0.0, frame=0.2, proud=0.05, sill=0.1, ears=0.0, frame_material=STONE):
    """Opening under a flat arc. Fill: "glass" with its bars, or the material of a shutter, door or blind panel."""
    steps = (8, 4, 2)[wall.level]
    if wall.level == 2:
        wall.slab("window_dark" if fill == "glass" else fill, (centre - half, centre + half), (low, high), 0.03, 0.02)
        return
    hole = segmental(centre, half, low, high, rise, steps)
    wall.holes.append(hole)
    wall.gaps.append(((centre - half, centre + half), low, high))
    if frame:
        outer = segmental(centre, half + frame, low - sill, high + frame, rise * (1 + frame / half) if rise else 0, steps)
        if ears and wall.level == 0:
            drop = high - rise - 0.3
            right = [(centre + half + frame, low - sill), (centre + half + frame, drop), (centre + half + frame + ears, drop), (centre + half + frame + ears, outer[2][1])]
            left = [(centre - half - frame - ears, outer[-1][1]), (centre - half - frame - ears, drop), (centre - half - frame, drop)]
            outer = [outer[0], *right, *outer[3:-1], *left]
        if sill:
            wall.plate(frame_material, outer, proud, 0.3, [hole])
        else:
            wall.plate(frame_material, [outer[0], hole[0], *hole[:1:-1], hole[1], *outer[1:]], proud, 0.3)
    if fill != "glass":
        wall.plate(fill, hole, -0.14, 0.2, plain=True)
        if fill in ("roller_shutter", "sign_face_dark") and wall.level == 0:
            for index in range(1, int((high - low) / 0.18)):
                wall.slab("window_dark", (centre - half + 0.02, centre + half - 0.02), (low + 0.18 * index, low + 0.18 * index + 0.012), -0.136, 0.14, plain=True)
        return
    wall.plate("glass", hole, -0.17, 0.19, plain=True)
    joint = lambda across, heights: wall.slab(wall.joinery, across, heights, -0.11, 0.2, plain=True)
    joint((centre - 0.045, centre + 0.045), (low, high - rise * 0.05))
    for height in (low + 0.05, high - rise - 0.04, low + (high - low) * 0.62):
        joint((centre - half, centre + half), (height - 0.04, height + 0.04))
    if wall.level == 0:
        for side in (-1, 1):
            joint(sorted((centre + side * (half - 0.07), centre + side * half)), (low, high - rise))


def corners(wall, places, half, heights, material=STONE, course=0.42, proud=0.06):
    """Rusticated pilasters: stones of one width, with a joint between courses."""
    low, high = heights
    count = max(1, round((high - low) / course))
    step = (high - low) / count
    for place in places:
        if wall.level:
            wall.slab(material, (place - half, place + half), heights, proud)
            continue
        wall.slab(material, (place - half, place + half), heights, proud - 0.025, plain=True)
        for index in range(count):
            wall.slab(material, (place - half, place + half), (low + index * step + 0.012, low + (index + 1) * step - 0.012), proud)


def paired_brackets(wall, places, top, reach):
    """Pairs of small stone consoles under a wide cornice."""
    if wall.level:
        return
    for place in places:
        for shift in (-0.2, 0.2):
            side = "x" if wall.axis == "b" else "b"
            outline = [(wall.face, top - 0.42), (wall.face + wall.outwards * 0.1, top - 0.4), (wall.face + wall.outwards * reach * 0.55, top - 0.2), (wall.face + wall.outwards * reach, top - 0.14), (wall.face + wall.outwards * reach, top), (wall.face, top)]
            wall.structure.add(STONE, prism(side, outline, (place + shift - 0.07, place + shift + 0.07)), plain=True)


def walls_of(house):
    return ((house.front, house.x_range), (house.back, house.x_range), (house.left, house.b_range), (house.right, house.b_range))


# Lunel ---------------------------------------------------------------------------------------------------------------


def lunel_station(level):
    """Former goods hall turned into the station in 2009: long low hall under a hipped roof, canopy along track A."""
    structure = Structure("lunel_station", level)
    half, depth, eave, ridge = 41.0, 4.45, 5.55, 7.75
    house = House(structure, "render_lunel", (-half, half), (-depth, depth), eave - 0.1, None, GROUND, STONE, "joinery_grey")
    hip_roof(structure, (-half - 0.45, half + 0.45), (-depth - 0.45, depth + 0.45), eave, ridge, 0, 5.2)
    count = 16
    pitch = 2 * half / count
    for side in (-1, 1):
        wall = house.front if side > 0 else house.back
        for index in range(count):
            x = -half + pitch * (index + 0.5)
            opening(wall, x, 1.0, 3.75, 4.75, "glass", 0.24, 0.24, 0.06, 0.16)
            if side > 0 and index % 2 == 1:
                opening(wall, x, 1.05, 0.05, 2.75, "glass", 0.0, 0.16, 0.05, 0)
            elif side < 0 and index % 4 == 2:
                opening(wall, x, 1.05, 0.05, 2.75, "glass", 0.0, 0.0)
        if level == 0 and side > 0:
            for index in range(1, count):
                x = -half + pitch * index
                wall.slab(STONE, (x - 0.3, x + 0.3), (GROUND, eave - 0.55), 0.05)
        gutter(structure, (-half - 0.45, half + 0.45), side * (depth + 0.45), eave, side)
        for x in (-half + 0.2, -half / 3, half / 3, half - 0.2):
            downpipe(structure, x, side * depth, eave, side)
    for wall, (start, end) in walls_of(house):
        corners(wall, (start + 0.35, end - 0.35), 0.35, (GROUND, eave - 0.5))
        wall.band(STONE, (start - 0.05, end + 0.05), (GROUND, 0.35), 0.07)
        wall.cornice(STONE, (start - 0.1, end + 0.1), eave - 0.5, 0.3, 0.4)
    for wall in (house.left, house.right):
        opening(wall, 0, 1.3, 0.05, 3.2, "glass", 0.35, 0.26, 0.06, 0)
    house.build()
    chimney(structure, 17.4, -1.9, ridge - 1.2, ridge + 0.9, (0.35, 0.35), "render_lunel", 1)
    # Light canopy along the platform, on steel posts.
    start, end, edge = -half + 1.8, 28.0, depth + 3.7
    structure.add("zinc", prism("x", [(depth, 3.62), (edge, 3.42), (edge, 3.52), (depth, 3.74)], (start, end)), plain=True)
    structure.add("painted_steel_dark", box((start, end), (edge - 0.03, edge + 0.03), (3.32, 3.56)))
    for index in range(14 if level < 2 else 0):
        x = start + 0.4 + (end - start - 0.8) * index / 13
        structure.add("painted_steel_dark", box((x - 0.05, x + 0.05), (edge - 0.75, edge - 0.6), (GROUND, 3.45)), box((x - 0.04, x + 0.04), (depth, edge), (3.28, 3.44)))
    if level == 0:
        sign = Wall(structure, "b", edge + 0.03, 1)
        sign.slab("sign_face_dark", (-1.6, 1.6), (2.85, 3.3), 0.02, 0.04)
        sign.text("LUNEL", 0, 2.96, 0.23, "sign_letters", 0.02, 0.055)
    # Entrance porch on the forecourt.
    structure.add("render_white", box((-12.6, 0.2), (-depth - 2.9, -depth), (3.0, 3.35)))
    for x in (-12.3, -0.1):
        structure.add("painted_steel_dark", box((x - 0.08, x + 0.08), (-depth - 2.7, -depth - 2.54), (GROUND, 3.0)))
    return structure


def lunel_canopy(name, width):
    """Concrete canopy of an island, with the name of the station in raised letters on both ends."""

    def build(level):
        structure = Structure(name, level)
        half, side, top, thick = 14.0, width / 2, 3.45, 0.5
        section = [(-side, top - thick), (-side + 0.5, top - thick - 0.04), (0, top - 0.24), (side - 0.5, top - thick - 0.04), (side, top - thick), (side, top), (-side, top)]
        structure.add("station_concrete", prism("x", section, (-half, half)), plain=True)
        # Deeper beam across each end, which carries the letters.
        for end in (-1, 1):
            structure.add("station_concrete", box(sorted((end * half, end * (half - 0.3))), (-side, side), (top - thick - 0.02, top + 0.12)))
        rows = (-side + 1.25, side - 1.25)
        if level == 0:
            for b in (-side + 0.04, side - 0.04):
                structure.add("zinc", box((-half, half), (b - 0.05, b + 0.05), (top, top + 0.04)), plain=True)
        for x in (-12.4, -6.2, 0.0, 6.2, 12.4):
            for b in rows:
                thicker = 0.24 if abs(x) > 12 else 0.17
                structure.add("station_concrete", box((x - thicker, x + thicker), (b - 0.17, b + 0.17), (-0.05, top - 0.3)))
                for ring in (0.45, 0.6, 0.75) if level == 0 else ():
                    structure.add("painted_steel_dark", box((x - thicker - 0.025, x + thicker + 0.025), (b - 0.195, b + 0.195), (ring, ring + 0.05)), plain=True)
        if level == 2:
            return structure
        for end in (-1, 1):
            wall = Wall(structure, "x", end * half, end)
            low, high, reach = top - 0.4, top + 0.02, min(1.35, side - 0.5)
            for heights in ((low, low + 0.04), (high - 0.04, high)):
                wall.slab("render_pale_cream", (-reach, reach), heights, 0.04)
            for across in (-reach, reach - 0.04):
                wall.slab("render_pale_cream", (across, across + 0.04), (low, high), 0.04)
            if level == 0:
                wall.text("LUNEL", 0, low + 0.09, 0.24, "render_pale_cream", 0.05, 0.08)
        lunel_stairs(structure, level, rows)
        if level == 0:
            # Clock on two faces, hung under the end towards Nîmes, and direction boards.
            for facing in (-1, 1):
                clock = Wall(structure, "x", -9.6 + facing * 0.08, facing)
                clock.clock(rows[1], 2.55, 0.33)
            structure.add("painted_steel_dark", round_bar((-9.6, rows[1], 2.85), (-9.6, rows[1], 3.2), 0.02, 5))
            for x in (-7.6, 5.0):
                structure.add("sign_face_dark", box((x - 0.05, x + 0.05), (-0.8, 0.8), (2.35, 2.75)))
                for b in (-0.6, 0.6):
                    structure.add("painted_steel_dark", round_bar((x, b, 2.75), (x, b, 3.25), 0.015, 4))
        return structure

    return build


def lunel_stairs(structure, level, rows):
    """Railing around the stairs of the subway, whose hole is only a dark plate."""
    x0, x1, wide = -3.2, 3.6, max(0.8, min(1.05, rows[1] - 0.22))
    structure.add("tunnel_shade", box((x0, x1), (-wide + 0.1, wide - 0.1), (0, 0.02)), plain=True)
    for b in (-wide, wide):
        structure.add("concrete", box((x0, x1), (b - 0.08, b + 0.08), (0, 0.2)))
    structure.add("concrete", box((x1 - 0.16, x1), (-wide, wide), (0, 0.2)))
    for (ax, ab), (bx, bb) in (((x0, -wide), (x1 - 0.08, -wide)), ((x1 - 0.08, -wide), (x1 - 0.08, wide)), ((x1 - 0.08, wide), (x0, wide))):
        for lift in (0.3, 1.02):
            structure.add("marquise_iron", round_bar((ax, ab, lift), (bx, bb, lift), 0.028, 6))
        count = round(math.dist((ax, ab), (bx, bb)) / (0.14 if level == 0 else 0.9))
        for index in range(count + 1):
            x, b = ax + (bx - ax) * index / count, ab + (bb - ab) * index / count
            structure.add("marquise_iron", round_bar((x, b, 0.2), (x, b, 1.02), 0.012, 4))


# Vergèze-Codognan ----------------------------------------------------------------------------------------------------


def vergeze_station(level):
    """Bright ochre house with white rusticated corners, and its glazed marquise over the platform."""
    structure = Structure("vergeze_station", level)
    half, depth, split, eave, ridge = 9.4, 4.0, 4.15, 7.85, 9.95
    house = House(structure, "render_vergeze", (-half, half), (-depth, depth), eave - 0.1, None, GROUND, STONE, "joinery_white")
    hip_roof(structure, (-half - 0.6, half + 0.6), (-depth - 0.6, depth + 0.6), eave, ridge, 0, 4.0)
    pilasters = (-4.75, 4.75)
    for wall, (start, end) in walls_of(house):
        is_long = wall.axis == "b"
        corners(wall, (start + 0.42, end - 0.42), 0.42, (GROUND, eave - 0.95))
        if is_long:
            corners(wall, pilasters, 0.24, (GROUND, eave - 0.95))
        wall.band(STONE, (start - 0.04, end + 0.04), (split - 0.16, split + 0.1), 0.08)
        wall.slab(STONE, (start - 0.06, end + 0.06), (eave - 0.95, eave - 0.86), 0.08)
        wall.slab(STONE, (start - 0.55, end + 0.55), (eave - 0.22, eave - 0.1), 0.55)
        wall.slab(STONE, (start - 0.4, end + 0.4), (eave - 0.34, eave - 0.22), 0.4)
        places = (start + 0.42, *pilasters, 0.0, end - 0.42) if is_long else (start + 0.42, -1.75, 1.75, end - 0.42)
        paired_brackets(wall, places, eave - 0.34, 0.38)
    for side in (-1, 1):
        wall = house.front if side > 0 else house.back
        for x in (-7.05, 7.05):
            opening(wall, side * x, 0.5, 4.95, 6.35, "roller_shutter", 0, 0.2, 0.05, 0.14)
        for x in (-2.9, 0.0, 2.9):
            opening(wall, x, 0.5, 4.95 if x else 4.6, 6.35, "roller_shutter" if x else "render_vergeze", 0, 0.2, 0.05, 0.14)
        if side < 0:
            for x in (-7.05, -2.9, 0.0, 2.9, 7.05):
                opening(wall, x, 0.6, 0.05, 2.75, "joinery_grey", 0.18, 0.22, 0.05, 0)
        gutter(structure, (-half - 0.6, half + 0.6), side * (depth + 0.6), eave, side)
    front = house.front
    # From the end towards Nîmes: door, then door and two windows, then a window.
    for x, is_door in ((7.05, True), (2.9, True), (0.0, False), (-2.9, False), (-7.05, False)):
        opening(front, x, 0.62, 0.04 if is_door else 0.95, 2.75, "sign_face_dark" if is_door else "glass", 0.2, 0.26, 0.06, 0 if is_door else 0.12)
        if not is_door and level == 0:
            for index in range(9):
                place = x - 0.54 + index * 0.135
                structure.add("painted_steel_white", round_bar((place, depth + 0.02, 0.98), (place, depth + 0.02, 2.62), 0.012, 4))
            for height in (1.2, 1.85, 2.45):
                front.slab("painted_steel_white", (x - 0.6, x + 0.6), (height - 0.015, height + 0.015), 0.03, 0.0, plain=True)
    if level == 0:
        for x in (-7.05, -2.9, 2.9, 7.05):
            front.slab("painted_steel_dark", (x - 0.48, x + 0.48), (5.08, 5.1), 0.03, plain=True)
    for wall in (house.left, house.right):
        opening(wall, 0.25, 0.24, 5.5, 6.45, "render_vergeze", 0, 0.16, 0.04, 0.16)
        opening(wall, 1.9, 0.62, 0.05, 1.95, "render_vergeze", 0.18, 0.24, 0.05, 0)
        opening(wall, -1.9, 0.62, 0.05, 1.95, "joinery_white", 0.18, 0.24, 0.05, 0)
        wall.slab(STONE, (-1.45, 1.45), (eave - 0.95, eave - 0.45), 0.04)
    house.build()
    for x, b in ((-4.0, 0.3), (4.6, 0.3)):
        chimney(structure, x, b, ridge - 0.6, ridge + 0.75, (0.7, 0.32), "brick", 2)
    if level == 0:
        for b in (-2.75, 2.75):
            for x in (-half - 0.09, half + 0.09):
                structure.add("render_white", pipe([(x + math.copysign(0.4, x), b, eave - 0.1), (x, b, eave - 0.55), (x, b, 0.0)], 0.055, 8))
        house.right.slab("painted_steel_white", (2.6, 3.4), (2.05, 2.75), 0.32)
        front.slab("sign_face_dark", (-1.0, 0.75), (3.15, 3.5), 0.1)
        front.text("VERGEZE CODOGNAN", -0.12, 3.27, 0.11, "sign_letters", 0.1, 0.06)
        front.slab("sign_face_dark", (4.0, 4.6), (1.0, 1.9), 0.08)
    vergeze_marquise(structure, level, half, depth)
    return structure


def vergeze_marquise(structure, level, half, depth):
    """Glass roof on five cast brackets with rings, a little wider than the house."""
    start, end, reach, high, low = -half - 0.4, half - 0.2, 2.35, 4.0, 3.55
    iron = "marquise_iron"
    slope = lambda out: high + (low - high) * out / reach
    structure.add("glass", prism("x", [(depth + 0.05, high), (depth + reach, low), (depth + reach, low + 0.02), (depth + 0.05, high + 0.02)], (start, end)), plain=True)
    for out in (0.06, reach * 0.5, reach):
        structure.add(iron, box((start, end), (depth + out - 0.04, depth + out + 0.04), (slope(out) - 0.13, slope(out) - 0.005)))
    if level == 2:
        return
    count = 28 if level == 0 else 9
    for index in range(count + 1):
        x = start + (end - start) * index / count
        structure.add(iron, prism("x", [(depth + 0.05, high - 0.05), (depth + reach, low - 0.05), (depth + reach, low + 0.035), (depth + 0.05, high + 0.035)], (x - 0.015, x + 0.015)), plain=True)
    for x in (-8.9, -4.75, -1.45, 1.45, 4.75, 8.7):
        structure.add(iron, box((x - 0.04, x + 0.04), (depth, depth + 0.08), (2.15, high)))
        structure.add(iron, prism("x", [(depth + 0.05, high - 0.24), (depth + reach, low - 0.16), (depth + reach, low - 0.05), (depth + 0.05, high - 0.05)], (x - 0.03, x + 0.03)), plain=True)
        curve = [(x, depth + 0.06 + (reach - 0.45) * (1 - math.cos(math.pi / 2 * step / 7)), 2.2 + 1.4 * math.sin(math.pi / 2 * step / 7)) for step in range(8)]
        structure.add(iron, pipe(curve, 0.032, 6 if level == 0 else 4))
        if level == 0:
            for out, height, radius in ((0.42, 3.38, 0.3), (0.98, 3.56, 0.15), (1.32, 3.62, 0.08)):
                ring = arc((depth + out, height), radius, 0, 345, 15)
                structure.add(iron, prism("x", ring, (x - 0.018, x + 0.018), [arc((depth + out, height), radius - 0.045, 0, 345, 15)]), plain=True)


# Lunel-Viel ----------------------------------------------------------------------------------------------------------


def lunel_viel_station(level):
    """Small grey-ochre house of two bays with pale blue shutters. The left ground opening is a waiting room."""
    structure = Structure("lunel_viel_station", level)
    half, depth, eave, ridge = 4.95, 4.2, 7.7, 9.6
    house = House(structure, "render_lunel_viel", (-half, half), (-depth, depth), eave - 0.1, None, GROUND, "weathered_stone", "window_brown")
    hip_roof(structure, (-half - 0.65, half + 0.65), (-depth - 0.65, depth + 0.65), eave, ridge, 0, 3.9)
    places = (-2.3, 2.3)
    for wall, (start, end) in walls_of(house):
        for corner in (start + 0.24, end - 0.24):
            wall.slab("weathered_stone", (corner - 0.24, corner + 0.24), (0.5, eave - 0.6), 0.04)
            wall.slab("weathered_stone", (corner - 0.28, corner + 0.28), (GROUND, 0.5), 0.07)
        wall.band("weathered_stone", (start, end), (0.32, 0.5), 0.07)
        wall.band("rubble_stone", (start + 0.5, end - 0.5), (GROUND, 0.32), 0.04)
        wall.slab("weathered_stone", (start - 0.05, end + 0.05), (eave - 0.62, eave - 0.52), 0.12)
        wall.slab("weathered_stone", (start - 0.3, end + 0.3), (eave - 0.22, eave - 0.1), 0.35)
    for wall in (house.front, house.back):
        for x in places:
            opening(wall, x, 0.55, 4.4, 5.98, "glass", 0.16, 0.0, 0.03, 0)
            if level < 2:
                # Stone only over the head and under the sill.
                head = segmental(x, 0.8, 5.72, 6.27, 0.2, 6)
                wall.plate("weathered_stone", [(x - 0.8, 5.99), (x + 0.8, 5.99), *head[3:-1]], 0.04, 0.1)
                wall.slab("weathered_stone", (x - 0.65, x + 0.65), (4.28, 4.4), 0.09)
                for side in (-1, 1):
                    across = sorted((x + side * 0.56, x + side * 1.16))
                    wall.slab("shutter_blue", across, (4.36, 6.05), 0.09, -0.04, plain=True)
                    if level == 0:
                        for height in (4.6, 5.8):
                            wall.slab("shutter_blue", across, (height - 0.05, height + 0.05), 0.12, -0.08, plain=True)
                        low, high = (across[0], 4.68), (across[1], 5.72)
                        if side < 0:
                            low, high = (across[1], 4.68), (across[0], 5.72)
                        shift = 0.05 if side > 0 else -0.05
                        wall.plate("shutter_blue", [low, (low[0] + 2 * shift, low[1]), high, (high[0] - 2 * shift, high[1])], 0.12, -0.08, plain=True)
                if level == 0:
                    wall.railing(x, 0.52, 4.42, 0.28)
    front = house.front
    opening(front, -2.3, 0.73, 0.02, 3.0, "tunnel_shade", 0.18, 0.36, 0.06, 0, 0.1, STONE)
    opening(front, 2.3, 0.73, 0.02, 3.0, "render_pale", 0.18, 0.34, 0.06, 0, 0.1, "weathered_stone")
    for x in places:
        opening(house.back, x, 0.7, 0.02, 2.9, "joinery_grey", 0.18, 0.3, 0.05, 0, 0, "weathered_stone")
    for wall in (house.left, house.right):
        opening(wall, 0, 0.45, 4.5, 5.9, "shutter_blue", 0.14, 0.2, 0.04, 0.1, 0, "weathered_stone")
    if level < 2:
        # Fanlight and bench of the waiting room, name plates, notice board.
        for across, heights in (((-3.03, -1.57), (2.42, 2.5)), ((-2.34, -2.26), (2.5, 2.98))):
            front.slab("joinery_white", across, heights, -0.05, 0.12, plain=True)
        front.slab("joinery_white", (-2.65, -1.6), (0.45, 0.52), -0.1, 0.13, plain=True)
        sign_board(front, "LUNEL VIEL", 0, 2.6, 1.7, 0.42)
        front.slab("weathered_stone", (-1.05, 1.1), (3.62, 4.07), 0.03)
        front.slab("painted_steel_red", (-0.5, 0.3), (0.95, 2.1), 0.09, plain=True)
        front.slab("joinery_white", (-0.43, 0.23), (1.08, 2.03), 0.1, plain=True)
        front.slab("painted_steel_dark", (4.05, 4.5), (2.0, 2.72), 0.28)
    house.build()
    for side in (-1, 1):
        gutter(structure, (-half - 0.65, half + 0.65), side * (depth + 0.65), eave, side)
        for x in (-half + 0.05, half - 0.25):
            downpipe(structure, x, side * (depth + 0.05), eave, side)
    if level == 0:
        for x, side in ((-half + 0.35, -1), (half - 0.35, 1)):
            structure.add("galvanised_steel", pipe([(x, depth, 3.3), (x, depth + 0.4, 4.2), (x + side * 0.5, depth + 0.9, 4.45)], 0.03, 6))
            structure.add("lamp_housing", box((x + side * 0.35, x + side * 0.85), (depth + 0.75, depth + 1.05), (4.42, 4.54)))
    return structure


# Gallargues ----------------------------------------------------------------------------------------------------------


def gallargues_station(level):
    """Former station, narrow end to the tracks: hipped block, then a lower wing that runs away from the line."""
    structure = Structure("gallargues_station", level)
    half, depth, split, eave, ridge = 4.45, 8.5, 4.2, 8.25, 9.95
    house = House(structure, "render_gallargues", (-half, half), (-depth, depth), eave - 0.1, None, GROUND, STONE, "joinery_grey")
    # The hipped roof has its ridge along b: the shared one is along x, so this one is drawn here.
    gallargues_roof(structure, level, half + 0.6, depth + 0.6, eave, ridge)
    for wall, (start, end) in walls_of(house):
        corners(wall, (start + 0.42, end - 0.42), 0.42, (GROUND, eave - 0.95))
        wall.band(STONE, (start - 0.04, end + 0.04), (split - 0.16, split + 0.1), 0.08)
        wall.slab(STONE, (start - 0.06, end + 0.06), (eave - 0.95, eave - 0.84), 0.1)
        wall.slab(STONE, (start - 0.55, end + 0.55), (eave - 0.22, eave - 0.1), 0.55)
        wall.slab(STONE, (start - 0.4, end + 0.4), (eave - 0.34, eave - 0.22), 0.4)
        length = end - start
        paired_brackets(wall, [start + 0.5 + (length - 1.0) * index / 3 for index in range(4)], eave - 0.34, 0.38)
    front = house.front
    opening(front, 1.55, 0.42, 0.05, 2.2, "joinery_grey", 0.14, 0.14, 0.03, 0)
    opening(front, -0.55, 0.14, 5.6, 6.25, "window_dark", 0, 0.05, 0.02, 0.05)
    if level < 2:
        front.slab("sign_letters", (-1.75, 1.75), (6.75, 7.3), 0.05)
        front.text("GALLARGUES", 0, 6.86, 0.34, "painted_steel_red", 0.05, 0.075)
    for wall in (house.left, house.right):
        for b in (-5.6, -0.4, 4.6):
            opening(wall, b, 0.55, 5.0, 6.75, "window_dark" if b > 0 else "joinery_grey", 0, 0.2, 0.05, 0.14)
            opening(wall, b, 0.65, 0.05, 2.9, "joinery_grey", 0.18, 0.22, 0.05, 0)
    house.build()
    # Marquise that is left on the side of Sète.
    structure.add("marquise_iron", prism("b", [(-half, 4.0), (-half - 3.6, 3.5), (-half - 3.6, 3.6), (-half, 4.12)], (-depth, depth - 1.2)), plain=True)
    for index in range(5 if level < 2 else 0):
        b = -depth + 0.4 + index * 3.7
        structure.add("painted_steel_green", box((-half - 3.45, -half - 3.35), (b - 0.05, b + 0.05), (GROUND, 3.55)))
        if level == 0:
            ring = arc((-half - 0.5, 3.4), 0.36, 0, 345, 15)
            structure.add("painted_steel_green", prism("b", ring, (b - 0.02, b + 0.02), [arc((-half - 0.5, 3.4), 0.3, 0, 345, 15)]), plain=True)
            structure.add("painted_steel_green", pipe([(-half - 0.05, b, 2.3), (-half - 0.35, b, 2.95), (-half - 1.1, b, 3.4), (-half - 2.0, b, 3.62)], 0.03, 5))
    wing = House(structure, "render_gallargues", (-half + 0.4, half), (-depth - 21.0, -depth), 5.2, None, GROUND, STONE, "joinery_grey")
    wing.build()
    structure.add("clay_tiles", prism("b", [(-half - 0.1, 5.05), (half + 0.4, 5.05), (half + 0.4, 5.2), (0.2, 6.6), (-half - 0.1, 5.2)], (-depth - 21.4, -depth)), plain=True)
    for x, b in ((-1.6, 3.2), (1.5, 0.2), (0.4, -5.0)):
        chimney(structure, x, b, ridge - 0.9, ridge + 0.9, (0.35, 0.6), "brick", 2)
    if level == 0:
        for x in (-half + 1.05, half - 1.05):
            structure.add("zinc", pipe([(x, depth + 0.5, eave - 0.1), (x, depth + 0.1, eave - 0.6), (x, depth + 0.1, 0.1)], 0.055, 8))
    return structure


def gallargues_roof(structure, level, half, depth, eave, ridge):
    run = 4.3
    low = [(-half, -depth, eave), (half, -depth, eave), (half, depth, eave), (-half, depth, eave)]
    under = [(x, b, eave - 0.16) for x, b, _ in low]
    rear, front = (0, -depth + run, ridge), (0, depth - run, ridge)
    faces = [[low[1], low[2], front, rear], [low[3], low[0], rear, front], [low[2], low[3], front], [low[0], low[1], rear], under]
    faces += [[low[index], low[(index + 1) % 4], under[(index + 1) % 4], under[index]] for index in range(4)]
    structure.add("clay_tiles", polyhedron(faces), plain=True)
    if level == 0:
        for start, end in ((rear, front), (low[2], front), (low[3], front)):
            structure.add("clay_tile_pieces", *tile_row(start, end, 0.13, 6))


def gallargues_shelter(level):
    """Small moulded shelter with leaning sides, white outside, cream inside over a dark base."""
    structure = Structure("gallargues_shelter", level)
    half, back, front, top = 1.55, -1.0, 1.0, 2.3
    shape = [(-half, 0), (half, 0), (half + 0.12, top - 0.2), (half + 0.02, top), (-half - 0.02, top), (-half - 0.12, top - 0.2)]
    inside = [(-half + 0.42, 0.06), (half - 0.42, 0.06), (half - 0.26, top - 0.5), (half - 0.42, top - 0.28), (-half + 0.42, top - 0.28), (-half + 0.26, top - 0.5)]
    structure.add("render_white", prism("b", shape, (front - 0.16, front), [inside]))
    structure.add("concrete", box((-half - 0.1, half + 0.1), (back - 0.05, front + 0.05), (-0.5, -0.01)))
    structure.add("render_white", prism("b", shape, (back, back + 0.1)))
    for side in (-1, 1):
        structure.add("render_white", prism("b", [(side * (half - 0.09), 0), (side * half, 0), (side * (half + 0.12), top - 0.2), (side * (half + 0.03), top - 0.2)], (back + 0.1, front - 0.16)))
    structure.add("render_pale_cream", box((-half + 0.1, half - 0.1), (back + 0.1, back + 0.13), (0.8, top - 0.2)), plain=True)
    structure.add("tunnel_shade", box((-half + 0.1, half - 0.1), (back + 0.1, back + 0.14), (0.0, 0.8)), plain=True)
    structure.add("render_white", prism("x", [(back - 0.05, top - 0.12), (front + 0.28, top - 0.02), (front + 0.28, top + 0.07), (back - 0.05, top)], (-half - 0.2, half + 0.2)))
    if level == 2:
        return structure
    structure.add("tunnel_shade", box((-half + 0.15, half - 0.15), (back + 0.14, back + 0.55), (0.4, 0.46)))
    structure.add("window_dark", box((0.25, 0.95), (back + 0.12, back + 0.15), (1.2, 1.6)), plain=True)
    structure.add("sign_face_blue", box((-0.45, 0.65), (front + 0.2, front + 0.26), (top + 0.08, top + 0.42)))
    structure.add("joinery_white", box((-half - 0.13, -half - 0.09), (-0.35, 0.3), (1.2, 1.75)))
    return structure


# Milhaud -------------------------------------------------------------------------------------------------------------


def milhaud_station(level):
    """Closed pink house whose ground floor is walled up, with a cream annex towards Sète."""
    structure = Structure("milhaud_station", level)
    half, depth, eave, ridge, split = 6.0, 4.1, 6.55, 8.6, 3.1
    slope = (ridge - eave) / (depth + 0.45)
    top = eave + 0.45 * slope - 0.14
    house = House(structure, "render_milhaud", (-half, half), (-depth, depth), top, ridge - 0.17, GROUND, STONE, "roller_shutter")
    gable_roof(structure, (-half - 0.35, half + 0.35), (-depth - 0.45, depth + 0.45), (eave, eave), ridge, 0)
    bays = (-4.0, -0.1, 3.75)
    for side in (-1, 1):
        wall = house.front if side > 0 else house.back
        corners(wall, (-half + 0.36, half - 0.36), 0.36, (GROUND, top - 0.42))
        wall.slab("render_milhaud_low", (-half + 0.72, half - 0.72), (GROUND, split), 0.02, plain=True)
        for x in bays:
            opening(wall, x, 0.56, 4.0, 5.75, "roller_shutter", 0, 0.2, 0.05, 0.14)
            if level < 2:
                # Walled openings: a shallow line around the old doors.
                for across, heights in (((x - 0.66, x - 0.6), (0, 2.75)), ((x + 0.6, x + 0.66), (0, 2.75)), ((x - 0.66, x + 0.66), (2.69, 2.75))):
                    wall.slab("render_milhaud_low", across, heights, 0.05, plain=True)
            if level == 0 and side > 0:
                for index in range(8):
                    place = x - 0.5 + index * 0.143
                    structure.add("painted_steel_white", pipe([(place, depth + 0.03, 5.65), (place, depth + 0.09, 5.55), (place, depth + 0.09, 4.4), (place, depth + 0.17, 4.2), (place, depth + 0.03, 4.0)], 0.011, 4))
        wall.cornice(STONE, (-half - 0.12, half + 0.12), top - 0.42, 0.34, 0.42)
        gutter(structure, (-half - 0.35, half + 0.35), side * (depth + 0.45), eave, side)
        for x in (-half + 0.15, half - 0.15):
            downpipe(structure, x, side * depth, eave, side)
    for wall in (house.left, house.right):
        corners(wall, (-depth + 0.36, depth - 0.36), 0.36, (GROUND, top - 0.42))
        wall.slab(STONE, (-depth, depth), (top - 0.42, top - 0.02), 0.05)
        opening(wall, -1.2, 0.16, 4.75, 5.45, "window_dark", 0, 0.1, 0.03, 0.1)
        if level < 2:
            # Moulded verge with small blocks along both slopes.
            for side in (-1, 1):
                line = [(0, ridge - 0.2), (side * (depth + 0.4), eave - 0.05), (side * (depth + 0.4), eave - 0.3), (0, ridge - 0.46)]
                wall.plate(STONE, line, 0.16, 0.05, plain=True)
                for index in range(15 if level == 0 else 0):
                    share = (index + 0.5) / 15
                    b, height = side * depth * share, ridge - 0.5 - (ridge - eave) * share
                    wall.slab(STONE, (b - 0.07, b + 0.07), (height - 0.1, height + 0.06), 0.1, plain=True)
    house.front.slab("sign_face_blue", (-2.2, -1.2), (2.2, 2.75), 0.06)
    house.build()
    for x, b in ((-4.4, 0.0), (-1.7, 0.0), (half - 0.6, 0.0)):
        chimney(structure, x, b, ridge - 0.5, ridge + 0.8, (0.3 if x > 0 else 0.35, 0.75), "brick", 0)
    # Annex: cut corner towards the tracks and Sète, thick eave slab, corrugated sheet on the flat roof.
    cream, height = "render_milhaud_low", 3.35
    plan = lambda reach: [(half + 0.02, -3.0), (half + 7.4 + reach, -3.0), (half + 7.4 + reach, 2.4 + reach * 0.4), (half + 5.4 + reach * 0.4, 4.7 + reach), (half + 0.02, 4.7 + reach)]
    sharp = 30  # The corner is cut at 45 degrees.
    body = prism("h", plan(0), (GROUND, height))
    body.crease = sharp
    structure.add(cream, body, plain=True)
    for low, high, reach in ((0.62, 0.72, 0.04), (2.35, 2.52, 0.09), (height, height + 0.13, 0.08)) if level < 2 else ((height, height + 0.13, 0.08),):
        course = prism("h", plan(reach), (low, high))
        course.crease = sharp
        structure.add(cream, course, plain=True)
    structure.add("concrete", prism("h", [(half + 4.6, 4.95), (half + 7.7, 1.6), (half + 8.9, 2.8), (half + 5.9, 5.75)], (2.55, 2.68)), plain=True)
    structure.add("zinc", prism("b", [(half + 2.0, height + 0.13), (half + 7.2, height + 0.13), (half + 7.2, height + 0.2), (half + 2.0, height + 0.5)], (-2.8, 2.0)), plain=True)
    structure.add("window_dark", box((half + 7.38, half + 7.43), (0.1, 1.0), (0, 2.1)), plain=True)
    return structure


# Saint-Césaire -------------------------------------------------------------------------------------------------------


def saint_cesaire_station(level):
    """Tiled house between two flat-roofed wings, and the office that comes forward on the platform."""
    structure = Structure("saint_cesaire_station", level)
    cream = "render_saint_cesaire"
    half, depth, eave, ridge = 9.3, 3.3, 5.95, 7.15
    slope = (ridge - eave) / (depth + 0.3)
    top = eave + 0.3 * slope - 0.14
    house = House(structure, cream, (-half, half), (-depth, depth), top, ridge - 0.17, GROUND, STONE, "joinery_white")
    gable_roof(structure, (-half - 0.2, half + 0.2), (-depth - 0.3, depth + 0.3), (eave, eave), ridge, 0)
    for side in (-1, 1):
        wall = house.front if side > 0 else house.back
        for x in (-6.9, -2.3, 2.3, 6.9):
            opening(wall, x, 0.5, 3.75, 5.2, "roller_shutter", 0, 0.18, 0.04, 0.12, 0, "render_milhaud")
        for x in (-1.0, 2.3, 6.9) if side > 0 else (-6.9, -2.3, 2.3, 6.9):
            opening(wall, x, 0.6, 0.05, 2.5, "joinery_white" if x > 3 else "glass", 0, 0.16, 0.04, 0)
        gutter(structure, (-half - 0.2, half + 0.2), side * (depth + 0.3), eave, side)
        downpipe(structure, half - 0.2, side * depth, eave, side)
    house.build()

    def flat(x_range, b_range, height):
        block = House(structure, cream, x_range, b_range, height - 0.02, None, GROUND, cream, "joinery_white")
        structure.add(cream, box((x_range[0] - 0.12, x_range[1] + 0.12), (b_range[0] - 0.12, b_range[1] + 0.12), (height - 0.3, height)))
        structure.add("flat_roof_dark", box((x_range[0] + 0.1, x_range[1] - 0.1), (b_range[0] + 0.1, b_range[1] - 0.1), (height - 0.02, height + 0.02)), plain=True)
        return block

    # Waiting room towards Nîmes.
    room = flat((half + 0.01, half + 7.0), (-2.9, 2.6), 3.65)
    for x in (half + 1.8, half + 5.2):
        opening(room.front, x, 0.55, 0.05, 2.3, "glass", 0, 0.0)
    for x in (half + 3.5,):
        opening(room.back, x, 1.2, 1.0, 2.2, "glass", 0, 0.0)
    room.build()
    # Office in front of the house, under its own eave.
    office = flat((-half - 0.4, -half + 6.0), (depth + 0.01, depth + 3.9), 3.7)
    opening(office.front, -half + 4.3, 0.6, 0.95, 2.35, "glass", 0, 0.0)
    opening(office.front, -half + 1.3, 0.5, 0.05, 2.3, "joinery_grey", 0, 0.0)
    office.build()
    structure.add(cream, box((-half - 0.6, -half + 6.2), (depth + 3.9, depth + 4.75), (2.75, 2.95)))
    # Long service wing towards Sète.
    wing = flat((-half - 21.5, -half - 0.41), (-1.6, 6.3), 3.85)
    for index, x in enumerate((-half - 2.6, -half - 5.7, -half - 7.4, -half - 11.0, -half - 14.0, -half - 17.5, -half - 19.6)):
        if index in (1, 2, 5):
            opening(wing.front, x, 0.42, 0.05, 2.15, "joinery_white", 0, 0.0)
        else:
            for shift in (-0.85, 0, 0.85):
                opening(wing.front, x + shift, 0.34, 1.72, 2.4, "window_dark", 0, 0.0)
            wing.front.slab(cream, (x - 1.3, x + 1.3), (1.6, 1.7), 0.09)
        opening(wing.back, x, 0.6, 1.2, 2.3, "window_dark", 0, 0.0)
    wing.build()
    if level == 0:
        for x in (-half - 0.6, -half - 10.0):
            structure.add(cream, pipe([(x, 6.38, 3.55), (x, 6.38, 0.02)], 0.05, 8))
        for x in (-half - 9.2, half + 3.5):
            wing.front.slab("sign_face_dark", (x - 0.55, x + 0.55), (2.65, 3.05), 0.12) if x < 0 else room.front.slab("sign_face_dark", (x - 0.55, x + 0.55), (2.65, 3.05), 0.12)
        # Small awning over the door of the waiting room.
        structure.add("zinc", prism("x", [(2.6, 2.75), (3.6, 2.45), (3.6, 2.49), (2.6, 2.79)], (half + 1.0, half + 2.6)), plain=True)
    return structure


APPEARANCES["render_pale"] = ("#D6C8A8", 0.0, 0.92)
APPEARANCES["render_pale_cream"] = ("#E3D9A8", 0.0, 0.9)
MODELS = {
    "lunel_station": lunel_station,
    "lunel_canopy_wide": lunel_canopy("lunel_canopy_wide", 5.5),
    "lunel_canopy_narrow": lunel_canopy("lunel_canopy_narrow", 4.6),
    "vergeze_station": vergeze_station,
    "lunel_viel_station": lunel_viel_station,
    "gallargues_station": gallargues_station,
    "gallargues_shelter": gallargues_shelter,
    "milhaud_station": milhaud_station,
    "saint_cesaire_station": saint_cesaire_station,
}

if __name__ == "__main__":
    publish(MODELS)
