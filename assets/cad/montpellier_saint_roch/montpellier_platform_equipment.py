"""What stands on the platforms of Montpellier Saint-Roch, under the deck. Sources: REFERENCES.md."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from montpellier_site import CONCOURSE, DECK, ISLANDS, PLATFORM, ROOF, SOFFIT, STAIR_HALF_WIDTH, STAIRS  # noqa: E402
from montpellier_slab import COLUMN, PARTS, column_places  # noqa: E402
from structure_shapes import (  # noqa: E402
    Structure, arc, beam, box, i_section, pipe, prism, rivets, rolled, round_bar,
)
from lettering import LETTER_STROKES, ribbon  # noqa: E402

GREY, STEEL, WHITE = "cladding_grey", "galvanised_steel", "vault_white"
IRON = "painted_steel_light_grey"
LIFTS = ((66.0, -31.0), (66.0, ISLANDS[1]), (46.0, -15.4))
# Old iron canopy kept on the second island: middle of each column.
CANOPY = [-34.4 + 3.3 * index for index in range(6)]
LAMP_GROUPS = [-80.0 + 24.0 * index for index in range(10)]
LAMP_ROWS = (-30.6, ISLANDS[1], -18.6)
LAMP_OFFSETS = ((-3.6, 0.9), (-1.6, 1.6), (0.0,))
# Under the high end of the first flights: nothing, then a grey room. The others are yellow.
ROOMS = (None, "cladding_dark", *["pillar_yellow"] * 4)
# Letters that tell the passengers where their coach stops, from Nîmes to Sète.
POSITION_LETTERS = {"R": -86.3, "S": -61.0, "T": -24.0, "U": 14.0, "V": 74.0, "W": 107.0}
STROKES = LETTER_STROKES | {
    "U": [[(0.05, 1), (0.05, 0.36), *arc((0.36, 0.34), 0.31, 180, 360, 10), (0.67, 1)]],
    "V": [[(0, 1), (0.38, 0)], [(0.38, 0), (0.76, 1)]],
    "W": [[(0, 1), (0.27, 0)], [(0.27, 0), (0.53, 0.85)], [(0.53, 0.85), (0.79, 0)], [(0.79, 0), (1.06, 1)]],
}


def stairs(name, x_top, x_foot, row, room, level):
    """Two flights in a casing of grey metal sheet, beside a glazed volume that goes up through the deck."""
    structure = Structure(name, level)
    way = 1 if x_foot > x_top else -1
    low, high = row - STAIR_HALF_WIDTH, row + STAIR_HALF_WIDTH
    length = abs(x_foot - x_top)
    middle = (DECK + PLATFORM) / 2
    flight = (length - 1.3) / 2
    # Nosing line, from the top to the foot: (distance, height).
    line = [(0, DECK), (flight, middle), (flight + 1.3, middle), (length, PLATFORM)]
    place = lambda distance, height: (x_top + way * distance, height)
    under = [(0, DECK - 0.85), (flight - 0.25, middle - 0.85), (flight + 1.1, middle - 0.85), (length - 1.35, PLATFORM), (length + 0.25, PLATFORM)]
    casing = [place(distance, height + 0.12) for distance, height in line] + [place(length + 0.25, PLATFORM + 0.12)] + [place(*point) for point in reversed(under)]
    for b, side in ((low, -1), (high, 1)):
        structure.add(GREY, prism("b", casing, sorted((b, b + side * 0.07))))
        if level == 2:
            continue
        guard = [(distance, height + 1.05) for distance, height in line]
        structure.add("glass", prism("b", [place(*point) for point in guard] + [place(distance, height + 0.12) for distance, height in reversed(line)], sorted((b + side * 0.02, b + side * 0.035))), plain=True)
        structure.add(WHITE, pipe([(*place(distance, height)[:1], b, height) for distance, height in guard], 0.035, 8 if level == 0 else 4))
        if level == 0:
            for (d0, h0), (d1, h1) in zip(line, line[1:]):
                # Flanges along the casing, and posts of the guard.
                for lift in (0.1, -0.83):
                    structure.add(WHITE, beam((place(d0, 0)[0], b + side * 0.09, h0 + lift), (place(d1, 0)[0], b + side * 0.09, max(h1 + lift, PLATFORM)), 0.05, 0.06))
                posts = max(1, round((d1 - d0) / 1.3))
                for index in range(posts):
                    share = index / posts
                    x, height = place(d0 + (d1 - d0) * share, h0 + (h1 - h0) * share)
                    structure.add(WHITE, box((x - 0.025, x + 0.025), (b - 0.025, b + 0.025), (height, height + 1.05)), plain=True)
    # Closed underside, then the steps.
    soffit = [place(*point) for point in under[:4]]
    structure.add(GREY, prism("b", soffit + [(x, height + 0.05) for x, height in reversed(soffit)], (low, high)))
    count = 19 if level == 0 else 1
    outline = [place(0, DECK - 0.4), place(0, DECK)]
    for (d0, h0), (d1, h1) in zip(line, line[1:]):
        if h0 == h1:
            outline.append(place(d1, h1))
            continue
        for index in range(count):
            outline += [place(d0 + (d1 - d0) * (index + (1 if level == 0 else 0)) / count, h0 - (h0 - h1) * index / count), place(d0 + (d1 - d0) * (index + 1) / count, h0 - (h0 - h1) * (index + 1) / count)]
    outline += [place(length - 0.8, PLATFORM), place(flight + 1.1, middle - 0.4), place(flight, middle - 0.4)]
    kept = [point for index, point in enumerate(outline) if index == 0 or max(abs(a - b) for a, b in zip(point, outline[index - 1])) > 1e-4]
    structure.add("station_concrete", prism("b", kept, (low + 0.05, high - 0.05)), plain=True)
    glazed_volume(structure, x_top, x_foot, low if row > ISLANDS[1] else high, 1 if row > ISLANDS[1] else -1, level)
    if room:
        closed_end(structure, x_top, way, (low, high), room, level)
    if level == 0:
        # Hatched floor and tube railing at the foot.
        for index in range(6):
            x = x_foot + way * (0.5 + index * 0.18)
            structure.add("label_red" if index % 2 else "sign_letters", box((x - 0.06, x + 0.06), (low, high), (PLATFORM, PLATFORM + 0.006)), plain=True)
        for b in (low - 0.12, high + 0.12):
            for height in (0.5, 1.0):
                structure.add(WHITE, round_bar((x_foot + way * 0.9, b, PLATFORM + height), (x_foot - way * 1.6, b, PLATFORM + height), 0.025, 8))
            for x in (x_foot + way * 0.9, x_foot - way * 0.35, x_foot - way * 1.6):
                structure.add(WHITE, round_bar((x, b, PLATFORM), (x, b, PLATFORM + 1.0), 0.025, 8))
    return structure


def glazed_volume(structure, x_top, x_foot, b, side, level):
    """White frames and glass along one side of the stairs, from the platform to the ceiling and above the deck."""
    x0, x1 = sorted((x_top, x_foot))
    way = 1 if x_foot > x_top else -1
    plane = sorted((b - side * 0.12, b - side * 0.2))
    high_part = sorted((x_top, x_top + way * 7.0))
    for x_range, heights in (((x0, x1), (PLATFORM, SOFFIT - 0.05)), (high_part, (SOFFIT - 0.05, ROOF - 0.6))):
        structure.add("glass", box(x_range, (plane[0] + 0.03, plane[0] + 0.05), heights), plain=True)
        if level == 2:
            continue
        count = round((x_range[1] - x_range[0]) / (1.1 if level == 0 else 2.4))
        for index in range(count + 1):
            x = x_range[0] + index * (x_range[1] - x_range[0]) / count
            structure.add(WHITE, box((x - 0.035, x + 0.035), plane, heights))
        for height in (heights[0] + 0.04, heights[0] + 2.2, heights[1] - 0.04):
            structure.add(WHITE, box(x_range, plane, (height - 0.035, height + 0.035)))


def closed_end(structure, x_top, way, b_range, material, level):
    """Room with steel doors under the high end of the stairs."""
    slope = (DECK - PLATFORM) / 12.0
    face, back = x_top - way * 0.35, x_top + way * 4.6
    top = DECK - 0.9
    outline = [(face, PLATFORM), (back, PLATFORM), (back, top - 4.6 * slope - 0.3), (x_top, top), (face, top)]
    structure.add(material, prism("b", outline, (b_range[0] + 0.1, b_range[1] - 0.1)))
    if level == 0:
        structure.add("bare_steel", box(sorted((face, face - way * 0.03)), (b_range[0] + 0.45, b_range[1] - 0.45), (PLATFORM + 0.05, PLATFORM + 2.1)))
        structure.add("station_joinery", box(sorted((face - way * 0.03, face - way * 0.035)), (sum(b_range) / 2 - 0.01, sum(b_range) / 2 + 0.01), (PLATFORM + 0.05, PLATFORM + 2.1)), plain=True)


def lift(name, x, row, level):
    structure = Structure(name, level)
    half_x, half_b = 1.15, 1.05
    structure.add("window_dark" if level == 2 else "glass", box((x - half_x + 0.05, x + half_x - 0.05), (row - half_b + 0.05, row + half_b - 0.05), (PLATFORM, SOFFIT)), plain=True)
    if level == 2:
        return structure
    for side_x in (-1, 1):
        for side_b in (-1, 1):
            cx, cb = x + side_x * (half_x - 0.07), row + side_b * (half_b - 0.07)
            structure.add(GREY, box((cx - 0.08, cx + 0.08), (cb - 0.08, cb + 0.08), (PLATFORM, SOFFIT)))
    for height in (PLATFORM + 0.1, PLATFORM + 2.4, SOFFIT - 0.2):
        for side in (-1, 1):
            structure.add(GREY, box((x - half_x, x + half_x), sorted((row + side * half_b, row + side * (half_b - 0.1))), (height - 0.07, height + 0.07)))
            structure.add(GREY, box(sorted((x + side * half_x, x + side * (half_x - 0.1))), (row - half_b, row + half_b), (height - 0.07, height + 0.07)))
    if row == LIFTS[2][1]:
        # Line of blue light on the side of the tracks.
        for side in (-1, 1):
            structure.add("lift_blue_light", box((x + side * 0.95 - 0.02, x + side * 0.95 + 0.02), (row - half_b - 0.03, row - half_b), (PLATFORM + 0.1, SOFFIT - 0.6)))
    if level == 0:
        structure.add("bare_steel", box((x + half_x, x + half_x + 0.04), (row - 0.55, row + 0.55), (PLATFORM + 0.02, PLATFORM + 2.2)))
        structure.add("station_joinery", box((x + half_x + 0.03, x + half_x + 0.045), (row - 0.01, row + 0.01), (PLATFORM + 0.02, PLATFORM + 2.2)), plain=True)
        structure.add("bare_steel", box((x - 0.8, x + 0.8), (row - 0.75, row + 0.75), (PLATFORM + 2.3, PLATFORM + 2.4)), box((x - 0.8, x + 0.8), (row - 0.75, row + 0.75), (PLATFORM, PLATFORM + 0.1)))
        structure.add("interior_wall", box((x + half_x, x + half_x + 0.06), (row + 0.65, row + 0.78), (PLATFORM + 0.95, PLATFORM + 1.25)))
    return structure


def canopy(level):
    """Riveted columns and lattice girders of the former platform roof."""
    structure = Structure("iron_canopy", level)
    row = ISLANDS[1]
    low, high = 3.75, 4.75
    head = 4.9
    if level == 2:
        for x in CANOPY:
            structure.add(IRON, box((x - 0.15, x + 0.15), (row - 0.15, row + 0.15), (PLATFORM, head)))
        structure.add("steel_mesh", box((CANOPY[0], CANOPY[-1]), (row - 0.02, row + 0.02), (low, high)))
        return structure
    section = i_section(0.34, 0.34, 0.03, 0.025)
    for x in CANOPY:
        structure.add(IRON, rolled((x, row + 0.17, PLATFORM), (x, row + 0.17, head), section, (0, 1, 0)))
        if level == 0:
            structure.add(IRON, box((x - 0.28, x + 0.28), (row - 0.28, row + 0.28), (PLATFORM, PLATFORM + 0.03)))
            for side in (-1, 1):
                for face in (-1, 1):
                    structure.add(IRON, *rivets((x + face * 0.12, row + side * 0.171, PLATFORM + 0.2), (x + face * 0.12, row + side * 0.171, low), (0, side, 0), 0.2, 0.014))
        # Quarter-round brackets towards both tracks.
        for side in (-1, 1):
            curve = [(row + side * (0.17 + reach), height) for reach, height in arc((0.9, head - 0.95), 0.9, 180, 90, 6 if level == 0 else 2)]
            structure.add(IRON, prism("x", curve + [(row + side * 1.07, head), (row + side * 0.17, head)], (x - 0.012, x + 0.012)))
            structure.add(IRON, box((x - 0.06, x + 0.06), sorted((row + side * 0.17, row + side * 1.1)), (head, head + 0.03)))
    for first, second in zip(CANOPY, CANOPY[1:]):
        start, end = first + 0.17, second - 0.17
        for height in (low, high):
            structure.add(IRON, box((start, end), (row - 0.07, row + 0.07), (height - 0.05, height + 0.05)))
        structure.add(IRON, box((start, start + 0.08), (row - 0.05, row + 0.05), (low, high)), box((end - 0.08, end), (row - 0.05, row + 0.05), (low, high)))
        panels = 3
        for index in range(panels):
            x0, x1 = start + index * (end - start) / panels, start + (index + 1) * (end - start) / panels
            structure.add(IRON, beam((x0, row + 0.02, low), (x1, row + 0.02, high), 0.03, 0.09, (0, 1, 0)), beam((x0, row - 0.02, high), (x1, row - 0.02, low), 0.03, 0.09, (0, 1, 0)))
        if level == 0:
            for face in (-1, 1):
                for height in (low, high):
                    structure.add(IRON, *rivets((start, row + face * 0.071, height), (end, row + face * 0.071, height), (0, face, 0), 0.15, 0.013))
    structure.add("timber", box((CANOPY[0] - 0.6, CANOPY[-1] + 0.6), (row - 1.25, row - 1.1), (head - 0.05, head + 0.25)), box((CANOPY[0] - 0.6, CANOPY[-1] + 0.6), (row + 1.1, row + 1.25), (head - 0.05, head + 0.25)))
    return structure


def lamps(name, x, row, offsets, level):
    """Flat lamps on both sides of a row of pillars. One node for each group: the game lights each node once."""
    structure = Structure(name, level)
    for shift in (-7.5, 0.0, 7.5):
        for offset in offsets:
            cx, cb = x + shift, row + offset
            structure.add("lamp_housing", box((cx - 0.3, cx + 0.3), (cb - 0.17, cb + 0.17), (5.0, 5.12)))
            if level == 0:
                structure.add(STEEL, round_bar((cx, cb, 5.12), (cx, cb, SOFFIT), 0.015, 5))
            structure.add("covered_lamp", box((cx - 0.26, cx + 0.26), (cb - 0.13, cb + 0.13), (4.985, 5.0)), plain=True)
    return structure


def signs(level):
    """Brackets with dark panels on the pillars, orange clocks, and the position letters."""
    structure = Structure("hanging_signs", level)
    if level == 2:
        for x in POSITION_LETTERS.values():
            structure.add("sign_face_dark", *(box((x - 0.05, x + 0.05), (b - 0.42, b + 0.42), (3.15, 4.2)) for b in (-29.3, -18.9)))
        return structure
    places = [(row, x) for row in ISLANDS for _, start, end, *_ in PARTS for x in column_places(row, start, end) if x < CONCOURSE[1]]
    height = PLATFORM + 2.62
    for index, (row, x) in enumerate(places):
        if index % 3 == 1:
            face = x - COLUMN[0] - 0.1
            structure.add(STEEL, box((face - 0.05, face + 0.05), (row - 1.9, row + 2.1), (height - 0.06, height + 0.02)))
            for b in (row - 1.4, row + 1.45):
                structure.add("sign_face_dark", box((face - 0.05, face + 0.05), (b - 0.5, b + 0.5), (height + 0.02, height + 0.52)))
                if level == 0:
                    structure.add("station_joinery", beam((face, row + (0.62 if b > row else -0.62), height + 0.95), (face, b, height + 0.5), 0.05, 0.09))
        if index % 4 == 2:
            for b in (row - 1.0, row + 1.0):
                structure.add("station_joinery", box((x + 0.62, x + 0.76), (b - 0.42, b + 0.42), (3.05, 3.3)))
                # Dashes instead of an hour: it would be the wrong one.
                for shift in (-0.24, -0.1, 0.1, 0.24):
                    structure.add("clock_digits", box((x + 0.61, x + 0.77), (b + shift - 0.045, b + shift + 0.045), (3.16, 3.19)), plain=True)
    for letter, x in POSITION_LETTERS.items():
        for b in (-29.3, -18.9):
            structure.add("sign_face_dark", box((x - 0.05, x + 0.05), (b - 0.42, b + 0.42), (3.15, 4.2)))
            structure.add(STEEL, box((x - 0.05, x + 0.05), (b - 0.55, b - 0.42), (3.1, 4.25)), box((x - 0.04, x + 0.04), (b - 0.52, b - 0.45), (4.25, 5.0)))
            if level:
                continue
            for face in (-1, 1):
                point = lambda across, up, face=face, b=b, x=x: (x + face * 0.05, b - face * (across - 0.4) * 0.55, 3.45 + up * 0.5)
                structure.add("sign_letters", *ribbon(STROKES[letter], point, (face, 0, 0), 0.035, 0.004), plain=True)
    return structure


def equipment(level):
    nodes = [stairs(f"stairs_{index + 1}", *place, room, level) for index, (place, room) in enumerate(zip(STAIRS, ROOMS))]
    nodes += [lift(f"lift_{index + 1}", x, row, level) for index, (x, row) in enumerate(LIFTS)]
    nodes += [canopy(level), signs(level)]
    for number, (row, offsets) in enumerate(zip(LAMP_ROWS, LAMP_OFFSETS)):
        nodes += [lamps(f"lamps_{number + 1}_{index + 1}", x, row, offsets, level) for index, x in enumerate(LAMP_GROUPS)
                  if number < 2 or x > 18 or x < -71]  # fmt: skip
    return nodes[0].assembly(*nodes[1:])


MODELS = {"montpellier_platform_equipment": equipment}
