"""What stands on the platforms of Montpellier Saint-Roch, under the deck. Sources: REFERENCES.md."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from montpellier_site import DECK, ISLANDS, PLATFORM, SOFFIT  # noqa: E402
from structure_shapes import (  # noqa: E402
    Structure, arc, beam, box, i_section, prism, rivets, rolled, round_bar,
)

GREY, STEEL = "cladding_grey", "galvanised_steel"
IRON = "painted_steel_light_grey"
HOUSING_HALF_WIDTH = 1.55
# Top and foot of the stairs of each island. The passengers go down towards Sète, except at the last ones.
STAIRS = ((5.0, 20.5), (73.0, 88.5), (-55.0, -39.5))
LIFTS = ((60.0, ISLANDS[0]), (60.0, ISLANDS[1]), (62.0, -16.2))
# Old iron canopy kept on the first island: middle of each column.
CANOPY = [-31.0 + 3.6 * index for index in range(6)]
LAMP_GROUPS = [-80.0 + 24.0 * index for index in range(10)]
LAMP_ROWS = (ISLANDS[0], ISLANDS[1], -18.6)


def stairs(name, x_top, x_foot, row, level):
    """Stairs and escalator in a clad housing. Its glazed top reaches the ceiling."""
    structure = Structure(name, level)
    half = HOUSING_HALF_WIDTH
    low, high = row - half, row + half
    slope = (DECK - PLATFORM) / (x_foot - x_top)
    line = lambda x, lift=0.0: min(DECK, max(PLATFORM, DECK - (x - x_top) * slope)) + lift
    reach = lambda height: x_top + (DECK - height) / slope
    # Lined sides: a band along the slope, closed panels below it, glass above.
    foot = x_foot + 0.35
    band = [(x_top - 0.6, line(x_top) - 0.75), (reach(PLATFORM + 0.75), PLATFORM), (foot, PLATFORM), (foot, line(foot, 1.05)), (reach(SOFFIT - 1.05), SOFFIT), (x_top - 0.6, SOFFIT)]
    below = [(x_top - 0.6, PLATFORM), (reach(PLATFORM + 0.75), PLATFORM), (x_top - 0.6, line(x_top) - 0.75)]
    above = [(reach(SOFFIT - 1.05) + 0.05, SOFFIT), (foot - 0.1, line(foot, 1.05)), (foot - 0.1, SOFFIT)]
    for b, side in ((low, -1), (high, 1)):
        outer = sorted((b, b + side * 0.09))
        structure.add(GREY, prism("b", band, outer))
        structure.add("station_concrete", prism("b", below, sorted((b, b + side * 0.05))))
        if level < 2:
            structure.add("glass", prism("b", above, sorted((b + side * 0.03, b + side * 0.05))), plain=True)
            count = 6 if level == 0 else 2
            for index in range(1, count + 1):
                x = reach(SOFFIT - 1.05) + (foot - reach(SOFFIT - 1.05)) * index / count
                structure.add(GREY, box((x - 0.05, x + 0.05), outer, (line(x, 1.0), SOFFIT)))
            structure.add(GREY, box((reach(SOFFIT - 1.05), foot), outer, (SOFFIT - 0.12, SOFFIT)))
    # Cupboard under the high end, as on the photos.
    structure.add(GREY, box((x_top - 0.9, x_top - 0.6), (low, high), (PLATFORM, SOFFIT)))
    if level == 0:
        structure.add("bare_steel", box((x_top - 0.94, x_top - 0.9), (row - 1.0, row + 1.0), (PLATFORM + 0.08, PLATFORM + 2.15)))
        structure.add("station_joinery", box((x_top - 0.95, x_top - 0.94), (row - 0.01, row + 0.01), (PLATFORM + 0.08, PLATFORM + 2.15)), plain=True)
        for b, side in ((low, -1), (high, 1)):
            for index in range(1, 4):
                height = PLATFORM + 0.75 + index * 1.1
                structure.add("station_joinery", box((x_top - 0.6, reach(height + 0.75) - 0.02), sorted((b + side * 0.045, b + side * 0.056)), (height - 0.008, height + 0.008)), plain=True)
            structure.add("bare_steel", beam((x_top, b - side * 0.12, DECK + 0.95), (x_foot, b - side * 0.12, PLATFORM + 0.95), 0.045, 0.045))
    steps = round((DECK - PLATFORM) / 0.17) if level == 0 else 10 if level == 1 else 0
    middle = row + 0.1
    going, rise = (x_foot - x_top) / max(steps, 1), (DECK - PLATFORM) / max(steps, 1)
    if level == 2:
        structure.add("escalator_steps", prism("b", [(x_top, DECK), (x_foot, PLATFORM), (x_foot - 0.6, PLATFORM), (x_top, DECK - 0.3)], (low, high)))
        return structure
    outline = [(x_top, DECK - 0.4)]
    for index in range(steps):
        x, height = x_top + index * going, DECK - index * rise
        outline += [(x, height - 0.001), (x + going, height - 0.001)]
    outline += [(x_foot, PLATFORM), (x_foot - 0.8, PLATFORM)]
    profile = [outline[0]] + [point for index, point in enumerate(outline[1:]) if index == 0 or point != outline[index]]
    structure.add("station_concrete", prism("b", profile, (middle + 0.12, high)), plain=True)
    structure.add("escalator_steps", prism("b", profile, (low + 0.25, middle - 0.12)), plain=True)
    for b in (low + 0.19, middle):
        structure.add("bare_steel", prism("b", [(x_top, DECK - 0.4), (x_foot - 0.8, PLATFORM), (x_foot + 0.5, PLATFORM), (x_foot + 0.5, PLATFORM + 0.3), (x_top, DECK + 0.3)], (b - 0.07, b + 0.07)))
        structure.add("glass", prism("b", [(x_top, DECK + 0.3), (x_foot + 0.4, PLATFORM + 0.3), (x_foot + 0.4, PLATFORM + 0.95), (x_top, DECK + 0.95)], (b - 0.01, b + 0.01)), plain=True)
        structure.add("rubber", beam((x_top, b, DECK + 1.0), (x_foot + 0.5, b, PLATFORM + 1.0), 0.09, 0.07))
    # Hatched floor in front of the first step.
    for index in range(5 if level == 0 else 0):
        structure.add("label_red" if index % 2 else "sign_letters", box((x_foot + 0.6 + index * 0.2, x_foot + 0.72 + index * 0.2), (low, high), (PLATFORM, PLATFORM + 0.006)), plain=True)
    return structure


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
    if level == 0:
        structure.add("bare_steel", box((x + half_x, x + half_x + 0.04), (row - 0.55, row + 0.55), (PLATFORM + 0.02, PLATFORM + 2.2)))
        structure.add("station_joinery", box((x + half_x + 0.03, x + half_x + 0.045), (row - 0.01, row + 0.01), (PLATFORM + 0.02, PLATFORM + 2.2)), plain=True)
        structure.add("bare_steel", box((x - 0.8, x + 0.8), (row - 0.75, row + 0.75), (PLATFORM + 2.3, PLATFORM + 2.4)), box((x - 0.8, x + 0.8), (row - 0.75, row + 0.75), (PLATFORM, PLATFORM + 0.1)))
        structure.add("interior_wall", box((x + half_x, x + half_x + 0.06), (row + 0.65, row + 0.78), (PLATFORM + 0.95, PLATFORM + 1.25)))
    return structure


def canopy(level):
    """Riveted columns and lattice girders of the former platform roof."""
    structure = Structure("iron_canopy", level)
    row = ISLANDS[0]
    low, high = 3.75, 4.85
    head = 5.0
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


def lamps(name, x, row, level):
    """Flat lamps on both sides of a row of columns. One node for each group: the game lights each node once."""
    structure = Structure(name, level)
    offsets = (-1.7, 1.7) if row != LAMP_ROWS[2] else (-0.9,)
    for shift in (-7.5, 0.0, 7.5):
        for offset in offsets:
            cx, cb = x + shift, row + offset
            if level == 0:
                structure.add("lamp_housing", box((cx - 0.3, cx + 0.3), (cb - 0.17, cb + 0.17), (5.0, 5.12)))
                structure.add(STEEL, round_bar((cx, cb, 5.12), (cx, cb, SOFFIT), 0.015, 5))
            else:
                structure.add("lamp_housing", box((cx - 0.3, cx + 0.3), (cb - 0.17, cb + 0.17), (5.0, 5.12)))
            structure.add("lamp_glass", box((cx - 0.26, cx + 0.26), (cb - 0.13, cb + 0.13), (4.985, 5.0)), plain=True)
    return structure


def signs(level):
    """Hanging panels, without any text."""
    structure = Structure("hanging_signs", level)
    for row in ISLANDS:
        for x in (-63, -36.5, 24.5, 56, 92, 118):
            structure.add("sign_face_dark", box((x - 0.06, x + 0.06), (row - 1.25, row + 1.25), (3.35, 3.85)))
            if level == 0:
                structure.add("cladding_grey", box((x - 0.07, x + 0.07), (row - 1.3, row + 1.3), (3.85, 3.9)))
                for side in (-1, 1):
                    structure.add(STEEL, round_bar((x, row + side * 1.0, 3.9), (x, row + side * 1.0, 5.2), 0.02, 6))
    return structure


def equipment(level):
    nodes = []
    for island, row in enumerate(ISLANDS):
        for index, (x_top, x_foot) in enumerate(STAIRS):
            nodes.append(stairs(f"stairs_{island + 1}_{index + 1}", x_top, x_foot, row, level))
    nodes += [lift(f"lift_{index + 1}", x, row, level) for index, (x, row) in enumerate(LIFTS)]
    nodes.append(canopy(level))
    nodes.append(signs(level))
    for number, row in enumerate(LAMP_ROWS):
        nodes += [lamps(f"lamps_{number + 1}_{index + 1}", x, row, level) for index, x in enumerate(LAMP_GROUPS)
                  if number < 2 or x > 18 or x < -71]  # fmt: skip
    return nodes[0].assembly(*nodes[1:])


MODELS = {"montpellier_platform_equipment": equipment}
