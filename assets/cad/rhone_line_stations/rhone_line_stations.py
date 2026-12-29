"""Stations between Nîmes and Avignon, open and closed. Sources and confidence: REFERENCES.md.

`x` 0 and `b` 0 in the middle of the main block, `h` 0 on the platform. Tracks towards positive `b`. The tracks pass on
both sides of Tarascon, whose curved hall is at positive `b`. Walls that no train passes are kept simple.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station", "midi_line_stations")]
from lettering import LETTER_STROKES, LETTER_WIDTHS, ribbon  # noqa: E402
from midi_shapes import House, chimney, downpipe, gable_roof, gutter, hip_roof, sign_board  # noqa: E402
from structure_document import publish  # noqa: E402
from structure_shapes import APPEARANCES, ARRISES, Structure, arc, arched, beam, box, prism, round_bar  # noqa: E402

APPEARANCES.update({
    "render_tarascon": ("#CDB897", 0.0, 0.92),
    "render_tarascon_white": ("#E2DFD6", 0.0, 0.9),
    "tarascon_band": ("#D9CDB6", 0.0, 0.9),
    "letters_blue": ("#2F5E8E", 0.1, 0.5),
    "render_beaucaire": ("#D5C69C", 0.0, 0.92),
    "render_jonquieres": ("#D8C49C", 0.0, 0.92),
    "render_graveson": ("#C9B58F", 0.0, 0.93),
    "render_barbentane": ("#D9D1BF", 0.0, 0.93),
    "carved_plm_stone": ("#CDC1A6", 0.0, 0.92),
    "rubble_stone": ("#A89B82", 0.0, 0.95),
    "shelter_concrete": ("#C4BCAB", 0.0, 0.92),
    "terracotta_panel": ("#BE7C5C", 0.0, 0.85),
    "timber_pale": ("#B58F62", 0.0, 0.8),
    "canopy_white": ("#D8DAD8", 0.1, 0.5),
    "screen_grey": ("#A9ADAF", 0.1, 0.6),
})  # fmt: skip
ARRISES.update({"carved_plm_stone": 0.012, "tarascon_band": 0.01, "shelter_concrete": 0.012})

FOOT = -0.6
PLM = "carved_plm_stone"


# Tarascon ------------------------------------------------------------------------------------------------------------

HALL_X, HALL_RADIUS, HALL_B = -0.5, 5.6, 14.4


def hall_plan(grow, steps, start=6.0):
    """Curved hall seen from above: two straight sides and half a circle."""
    size = HALL_RADIUS + grow
    return [(HALL_X + size, start), *arc((HALL_X, HALL_B), size, 0, 180, steps), (HALL_X - size, start)]


def on_hall(structure, material, angles, heights, proud, inwards=0.25):
    """Piece of wall that follows the curve. Angles in degrees, 90 in front."""
    first, last = angles
    steps = max(1, round((last - first) / (8 if structure.level == 0 else 20)))
    outer = arc((HALL_X, HALL_B), HALL_RADIUS + proud, first, last, steps)
    inner = arc((HALL_X, HALL_B), HALL_RADIUS - inwards, last, first, steps)
    structure.add(material, prism("h", outer + inner, heights), plain=True)


def tarascon_station(level):
    """Two storeys under a hipped roof, with the curved hall of 1950 towards the main line."""
    structure = Structure("tarascon_station", level)
    half, depth, eave, ridge = 14.15, 6.25, 10.1, 12.6
    house = House(structure, "render_tarascon", (-half, half), (-depth, depth), eave, None, FOOT, "tarascon_band", "joinery_white")
    front = house.front
    for x in (-11.9, -7.1, -2.3, 2.5, 6.1, 11.1):
        front.square_opening(x, 0.48, 6.95, 8.55, "timber" if x != 6.1 else "glass", 0.13, 0.04, 0.1, 0.0, bars=False)
    front.band("render_tarascon_white", (3.0, 9.2), (0.36, 6.7), 0.05)
    front.square_opening(6.4, 1.15, 1.05, 2.95, "glass", 0.12, 0.08, 0.1, 0.0)
    front.square_opening(11.4, 0.95, 1.05, 2.6, "glass", 0.12, 0.05, 0.1, 0.0)
    front.band("tarascon_band", (-half, half), (FOOT, 0.35), 0.06)
    if level == 0:
        for index in range(17):
            x = 5.35 + 2.1 * index / 16
            structure.add("painted_steel_white", round_bar((x, depth + 0.1, 1.1), (x, depth + 0.1, 2.9), 0.012, 4))
    back = house.back
    for x in (-12.1, -8.1, -4.0, 0.0, 4.0, 8.1, 12.1):
        back.square_opening(x, 0.55, 6.6, 8.5, "glass", 0.16, 0.05, 0.12, 0.05)
    for x in (11.4, -12.2):
        back.square_opening(x, 0.6, 1.0, 3.0, "glass", 0.16, 0.05, 0.12, 0.05)
    back.band("tarascon_band", (-half, half), (FOOT, 0.35), 0.06)
    for wall in (house.left, house.right):
        for b in (-3.4, 0.0, 3.4):
            wall.square_opening(b, 0.5, 6.9, 8.5, "glass", 0.13, 0.04, 0.1, 0.0)
        wall.square_opening(0.0, 0.7, 0.05, 2.9, "joinery_grey", 0.15, 0.05, 0, 0.05)
        wall.band("tarascon_band", (-depth, depth), (FOOT, 0.35), 0.06)
    house.build()
    # Cornice with its row of dentils, all around.
    for low, high, out in ((eave - 0.55, eave - 0.4, 0.08), (eave - 0.12, eave + 0.02, 0.42)):
        structure.add("tarascon_band", box((-half - out, half + out), (-depth - out, depth + out), (low, high)), plain=True)
    if level == 0:
        for side in (-1, 1):
            for index in range(58):
                x = -half + 0.25 + 0.485 * index
                structure.add("tarascon_band", box((x - 0.1, x + 0.1), sorted((side * depth, side * (depth + 0.3))), (eave - 0.38, eave - 0.12)), plain=True)
            for index in range(25):
                b = -depth + 0.3 + 0.485 * index
                structure.add("tarascon_band", box(sorted((side * half, side * (half + 0.3))), (b - 0.1, b + 0.1), (eave - 0.38, eave - 0.12)), plain=True)
    hip_roof(structure, (-half - 0.55, half + 0.55), (-depth - 0.55, depth + 0.55), eave + 0.2, ridge, 0, 6.6)
    chimney(structure, -2.6, 0.6, ridge - 0.6, ridge + 1.1, (0.35, 0.35), "render_tarascon", 0)
    chimney(structure, 1.8, 0.2, ridge - 0.5, ridge + 0.7, (0.3, 0.3), "tarascon_band", 0)
    for side in (-1, 1):
        gutter(structure, (-half - 0.55, half + 0.55), side * (depth + 0.55), eave + 0.2, side)
        downpipe(structure, half - 0.3, side * depth, eave, side)
        downpipe(structure, -half + 0.3, side * depth, eave, side)
    # Curved hall: plinth, middle band, tall parapet with the name.
    steps = (32, 14, 6)[level]
    top = 5.9
    structure.add("render_tarascon", prism("h", hall_plan(0, steps), (FOOT, top)), smooth=True)
    structure.add("tarascon_band", prism("h", hall_plan(0.1, steps), (top, top + 0.14)), smooth=True)
    structure.add("tarascon_band", prism("h", hall_plan(0.09, steps), (FOOT, 0.4)), smooth=True)
    if level < 2:
        structure.add("tarascon_band", prism("h", hall_plan(0.16, steps), (3.05, 3.3)), smooth=True)
        structure.add("tarascon_band", prism("h", hall_plan(0.06, steps), (0.95, 1.1)), smooth=True)
        structure.add("tarascon_band", prism("h", hall_plan(0.06, steps), (2.72, 2.82)), smooth=True)
    # Shutter in the middle, barred window on its left, doors on the sides.
    for angles, heights, material in (((66, 84), (-0.02, 3.0), "roller_shutter"), ((104, 124), (1.1, 2.72), "window_dark"), ((26, 38), (1.1, 2.72), "window_dark"), ((152, 166), (0.02, 2.72), "joinery_grey")):
        on_hall(structure, material, angles, heights, 0.1 if material != "window_dark" else 0.03)
        if level < 2 and material == "window_dark":
            count = 13 if level == 0 else 4
            for index in range(count):
                angle = math.radians(angles[0] + (angles[1] - angles[0]) * index / (count - 1))
                size = HALL_RADIUS + 0.09
                place = (HALL_X + size * math.cos(angle), HALL_B + size * math.sin(angle))
                structure.add("painted_steel_white", round_bar((*place, heights[0]), (*place, heights[1]), 0.016, 4))
        if material == "roller_shutter" and level == 0:
            for row in range(14):
                on_hall(structure, material, (angles[0] + 0.4, angles[1] - 0.4), (0.12 + row * 0.2, 0.24 + row * 0.2), 0.125)
        if material == "roller_shutter":
            on_hall(structure, "render_tarascon_white", (angles[0] - 1.5, angles[1] + 1.5), (3.02, 3.42), 0.34)
    if level < 2:
        words, height = "TARASCON", 1.05
        size = HALL_RADIUS + 0.09
        gap = 0.4 * height
        total = sum(height * LETTER_WIDTHS[letter] + gap for letter in words) - gap
        along = -total / 2
        for letter in words:
            middle = math.radians(93) - (along + height * LETTER_WIDTHS[letter] / 2) / size
            facing, right = (math.cos(middle), math.sin(middle), 0), (math.sin(middle), -math.cos(middle), 0)
            left = -height * LETTER_WIDTHS[letter] / 2
            place = lambda across, up: (HALL_X + facing[0] * size + right[0] * (left + across * height), HALL_B + facing[1] * size + right[1] * (left + across * height), 4.1 + up * height)
            structure.add("letters_blue", *ribbon(LETTER_STROKES[letter], place, facing, 0.095, 0.14), plain=True)
            along += height * LETTER_WIDTHS[letter] + gap
    # Low wing towards the line of Nîmes, with five arched bays.
    annex = House(structure, "render_tarascon", (-9.6, 8.8), (-10.4, -depth), 5.3, None, FOOT, "tarascon_band", "joinery_white")
    for index in range(5):
        annex.back.round_opening(-7.8 + 3.7 * index, 0.85, 0.03 if index in (1, 3) else 0.95, 3.45, 0.3, 0.06, (2.3,), 0, index in (1, 3))
    annex.back.band("tarascon_band", (-9.6, 8.8), (FOOT, 0.35), 0.05)
    for wall in (annex.back, annex.left, annex.right):
        across = (-9.6, 8.8) if wall is annex.back else (-10.4, -depth)
        wall.finish("render_tarascon", [(across[0], FOOT), (across[1], FOOT), (across[1], 5.3), (across[0], 5.3)])
    structure.add("window_dark", box((-9.2, 8.4), (-10.0, -depth - 0.02), (FOOT, 5.0)), plain=True)
    structure.add("tarascon_band", box((-9.85, 9.05), (-10.65, -depth + 0.02), (5.3, 5.55)))
    return structure


def tarascon_platform_shelter(level):
    """Concrete shelter of the platform towards Nîmes: five deep piers and a closed end."""
    structure = Structure("tarascon_platform_shelter", level)
    half, depth, top, stone = 6.75, 1.95, 3.35, "shelter_concrete"
    structure.add(stone, box((-half - 0.1, half + 0.1), (-depth - 0.1, depth + 0.3), (top, top + 0.24)))
    structure.add(stone, box((-half, half), (-depth, -depth + 0.25), (FOOT, top)), plain=True)
    structure.add(stone, box((3.2, half), (-depth + 0.25, depth), (FOOT, top)), plain=True)
    structure.add(stone, box((-half, 3.2), (depth - 0.3, depth), (top - 0.4, top)))
    for index in range(6):
        x = -half + 0.18 + index * (half + 2.9) / 5
        structure.add(stone, box((x - 0.18, x + 0.18), (depth - 1.0, depth), (FOOT, top - 0.4)))
    structure.add(stone, box((-half, -half + 0.2), (-depth + 0.25, depth - 1.0), (FOOT, top)), plain=True)
    structure.add(stone, box((-half, -half + 0.2), (depth - 1.0, depth - 0.3), (top - 0.4, top)), plain=True)
    structure.add("timber", box((-6.2, 2.9), (-depth + 0.25, -depth + 0.7), (0.4, 0.47)))
    structure.add("joinery_grey", box((half - 0.03, half + 0.03), (-0.5, 0.5), (0.0, 2.1)), plain=True)
    if level < 2:
        structure.add("zinc", round_bar((3.4, depth + 0.07, 0.0), (3.4, depth + 0.07, top), 0.045, 6))
        for x in (-6.0, -2.0, 2.0):
            structure.add(stone, box((x - 0.12, x + 0.12), (-depth + 0.3, -depth + 0.62), (0.0, 0.4)), plain=True)
    return structure


def tarascon_tiled_shelter(level):
    """Waiting room of the southern platform: plastered piers, large panes, tiled roof."""
    structure = Structure("tarascon_tiled_shelter", level)
    half, depth, eave, ridge, wall = 4.75, 2.6, 3.1, 4.2, "render_tarascon_white"
    gable_roof(structure, (-half - 0.3, half + 0.3), (-depth - 0.4, depth + 0.4), (eave + 0.06, eave + 0.06), ridge, 0)
    structure.add(wall, prism("x", [(-depth, eave - 0.45), (depth, eave - 0.45), (depth, eave + 0.02), (0, ridge - 0.2), (-depth, eave + 0.02)], (-half, half)), plain=True)
    structure.add(wall, box((-half, half), (-depth, -depth + 0.25), (FOOT, eave - 0.45)), plain=True)
    structure.add(wall, box((half - 0.25, half), (-depth + 0.25, depth), (FOOT, eave - 0.45)), plain=True)
    for x in (-half + 0.2, -1.6, half - 0.35):
        structure.add(wall, box((x - 0.2, x + 0.2), (depth - 0.4, depth), (FOOT, eave - 0.45)))
    structure.add(wall, box((-1.4, half - 0.55), (depth - 0.32, depth - 0.02), (FOOT, 0.55)), plain=True)
    structure.add("glass", box((-1.4, half - 0.55), (depth - 0.2, depth - 0.16), (0.55, eave - 0.45)), plain=True)
    structure.add("glass", box((-1.42, -1.38), (-depth + 0.25, depth - 0.4), (0.55, eave - 0.45)), plain=True)
    structure.add(wall, box((-1.5, -1.3), (-depth + 0.25, depth - 0.4), (FOOT, 0.55)), plain=True)
    if level < 2:
        for index in range(1, 4):
            x = -1.4 + (half + 0.85) * index / 4
            structure.add("joinery_white", box((x - 0.035, x + 0.035), (depth - 0.24, depth - 0.12), (0.55, eave - 0.45)), plain=True)
        for height in (1.2, 1.9):
            structure.add("joinery_white", box((-1.4, half - 0.55), (depth - 0.235, depth - 0.125), (height - 0.035, height + 0.035)), plain=True)
        structure.add("timber", box((-0.9, 3.6), (depth + 0.05, depth + 0.45), (0.42, 0.5)))
        for x in (-0.6, 1.35, 3.3):
            structure.add("shelter_concrete", box((x - 0.1, x + 0.1), (depth + 0.02, depth + 0.4), (-0.1, 0.42)), plain=True)
        structure.add("timber", box((-half + 0.4, -1.7), (-depth + 0.25, -depth + 0.65), (0.42, 0.5)))
    return structure


# Beaucaire -----------------------------------------------------------------------------------------------------------


def beaucaire_station(level):
    """Closed building on top of the embankment, over a basement with a passage. Flat fronts, blocked segmental bays."""
    structure = Structure("beaucaire_station", level)
    half, depth, eave, ground = 13.3, 4.45, 4.55, -6.7
    house = House(structure, "render_beaucaire", (-half, half), (-depth, depth), eave, None, FOOT, "tarascon_band", "joinery_grey")
    head = lambda centre, wide, low, spring, rise: [(centre - wide, low), (centre + wide, low), *arc((centre, spring + rise - (wide**2 + rise**2) / (2 * rise)), (wide**2 + rise**2) / (2 * rise), 90 - math.degrees(math.asin(2 * wide * rise / (wide**2 + rise**2))), 90 + math.degrees(math.asin(2 * wide * rise / (wide**2 + rise**2))), (10, 5, 2)[level])]

    def blocked(wall, centre, wide, low, spring, rise, fill="render_beaucaire"):
        outline = head(centre, wide, low, spring, rise)
        if level == 2:
            return
        wall.holes.append(outline)
        wall.gaps.append(((centre - wide, centre + wide), low, spring + rise))
        wall.plate(fill, outline, -0.12, 0.35, plain=True)
        grown = head(centre, wide + 0.16, low, spring + 0.08, rise + 0.06)
        wall.plate("tarascon_band", [outline[0], *outline[:1:-1], outline[1], grown[1], *grown[2:], grown[0]][1:], 0.04, 0.2, plain=True)

    for index in range(7):
        x = -11.1 + 3.7 * index
        blocked(house.front, x, 0.85, 0.05, 2.5, 0.3, "joinery_grey" if index in (1, 4) else "render_beaucaire")
        house.back.square_opening(x, 0.55, 1.0, 2.7, "joinery_grey" if index % 2 else "render_beaucaire", 0.12, 0.04, 0.1, 0.0, bars=False)
    for wall in (house.left, house.right):
        blocked(wall, 0.0, 2.55, 0.35, 2.15, 0.65)
    for wall in (house.front, house.back):
        wall.band("tarascon_band", (-half, half), (FOOT, 0.3), 0.08)
        wall.band("tarascon_band", (-half, half), (3.35, 3.5), 0.06)
    for wall in (house.left, house.right):
        wall.band("tarascon_band", (-depth, depth), (3.35, 3.5), 0.06)
        for b in (-depth + 0.35, depth - 0.35):
            wall.slab("tarascon_band", (b - 0.35, b + 0.35), (FOOT, eave - 0.05), 0.05)
        if level < 2:
            wall.slab("sign_face_dark", (0.9, 3.4), (3.62, 4.1), 0.08, 0.02)
            wall.text("BEAUCAIRE", 2.15, 3.76, 0.22, "sign_letters", 0.08, 0.05)
    house.build()
    structure.add("tarascon_band", box((-half - 0.18, half + 0.18), (-depth - 0.18, depth + 0.18), (eave, eave + 0.18)))
    hip_roof(structure, (-half - 0.05, half + 0.05), (-depth - 0.05, depth + 0.05), eave + 0.34, eave + 1.2, 0, 4.4)
    for x in (-half + 0.8, half - 0.8):
        for b in (-3.2, 3.2):
            structure.add("render_beaucaire", box((x - 0.3, x + 0.3), (b - 0.3, b + 0.3), (eave + 0.2, eave + 1.5)))
            structure.add("clay_tiles", box((x - 0.42, x + 0.42), (b - 0.42, b + 0.42), (eave + 1.72, eave + 1.82)))
            for corner in (-1, 1):
                structure.add("render_beaucaire", box(sorted((x + corner * 0.3, x + corner * 0.18)), (b - 0.3, b + 0.3), (eave + 1.5, eave + 1.72)), plain=True)
    # Basement: only the face towards the town and both ends come out of the embankment.
    wide = 2.6
    passage = [(-half, ground), (-wide, ground), *arc((0, ground + 2.9), wide, 180, 0, (12, 6, 3)[level]), (wide, ground), (half, ground), (half, FOOT), (-half, FOOT)]
    structure.add("rubble_stone", prism("b", passage, (-depth - 0.15, depth - 1.0)), plain=True)
    structure.add("window_dark", box((-wide - 0.4, wide + 0.4), (depth - 1.0, depth - 0.9), (ground, FOOT - 0.5)), plain=True)
    structure.add("tarascon_band", box((-half - 0.1, half + 0.1), (-depth - 0.3, -depth + 0.1), (FOOT - 0.02, FOOT + 0.25)))
    return structure


def beaucaire_shelter(level):
    """What is left of the building towards the town: the stone basement, a wall, and a concrete shelter on it."""
    structure = Structure("beaucaire_shelter", level)
    half, back, ground, stone = 13.4, -6.6, -6.7, "shelter_concrete"
    # `b` 0 is the front of the shelter.
    structure.add("rubble_stone", box((-half, half), (back - 0.6, back), (ground, 0.0)), plain=True)
    for side in (-1, 1):
        structure.add("rubble_stone", box(sorted((side * half, side * (half - 0.6))), (back, 2.0), (ground, 0.0)), plain=True)
        structure.add(stone, box(sorted((side * half, side * (half - 0.25))), (back + 0.05, -0.5), (0.0, 1.85)), plain=True)
    structure.add(stone, box((-half, half), (back - 0.2, back + 0.05), (0.0, 1.85)), plain=True)
    structure.add("tarascon_band", box((-half - 0.05, half + 0.05), (back - 0.28, back + 0.13), (1.85, 1.95)))
    wide, deep, top = 2.95, 4.2, 2.6
    for side in (-1, 1):
        structure.add(stone, box(sorted((side * wide, side * (wide - 0.22))), (-deep, 0.0), (-0.1, top)), plain=True)
        structure.add(stone, box(sorted((side * (wide - 0.22), side * 1.55)), (-0.22, 0.0), (-0.1, top)), plain=True)
    structure.add(stone, box((-wide + 0.22, wide - 0.22), (-deep, -deep + 0.22), (-0.1, top)), plain=True)
    structure.add(stone, box((-1.55, 1.55), (-0.22, 0.0), (top - 0.3, top)), plain=True)
    structure.add(stone, box((-wide - 0.3, wide + 0.3), (-deep - 0.15, 0.45), (top, top + 0.16)))
    if level < 2:
        structure.add("sign_face_dark", box((-1.2, 0.4), (0.0, 0.05), (top - 0.28, top - 0.02)), plain=True)
        structure.add("timber", box((-2.4, 2.4), (-deep + 0.22, -deep + 0.62), (0.42, 0.5)))
        for x in (-2.0, 0.0, 2.0):
            structure.add(stone, box((x - 0.1, x + 0.1), (-deep + 0.24, -deep + 0.58), (0.0, 0.42)), plain=True)
    return structure


# Jonquières-Saint-Vincent --------------------------------------------------------------------------------------------


def jonquieres_station(level):
    """House of 1870, two storeys, half hidden by trees."""
    structure = Structure("jonquieres_station", level)
    half, depth, eave, ridge = 5.75, 4.4, 7.5, 8.9
    top = eave - 0.02
    house = House(structure, "render_jonquieres", (-half, half), (-depth, depth), top, None, FOOT, PLM, "joinery_white")
    for wall, detailed in ((house.front, True), (house.back, False)):
        for x in (-3.7, 0.0, 3.7):
            wall.square_opening(x, 0.6, 0.05, 2.95, "joinery_white" if x else "joinery_grey", 0.2, 0.06, 0, 0.08)
            wall.square_opening(x, 0.55, 4.55, 6.35, "joinery_white" if detailed else "glass", 0.18, 0.06, 0.12, 0.06)
        wall.band(PLM, (-half, half), (3.85, 4.05), 0.06)
        wall.band(PLM, (-half, half), (FOOT, 0.4), 0.07)
        wall.cornice(PLM, (-half - 0.15, half + 0.15), top - 0.42, 0.34, 0.42)
        for end in (-1, 1):
            wall.chained(PLM, end * (half - 0.25), 0.27, (0.4, top - 0.45), 0.42, 0.05, 0.2)
    for wall in (house.left, house.right):
        wall.square_opening(0, 0.5, 4.55, 6.3, "joinery_white", 0.18, 0.06, 0.12, 0.06)
        wall.band(PLM, (-depth, depth), (3.85, 4.05), 0.06)
        wall.band(PLM, (-depth, depth), (FOOT, 0.4), 0.07)
        wall.cornice(PLM, (-depth, depth), top - 0.42, 0.34, 0.42)
    house.front.slab("sign_face_dark", (-1.3, 1.3), (3.2, 3.62), 0.12, 0.02)
    house.build()
    hip_roof(structure, (-half - 0.45, half + 0.45), (-depth - 0.45, depth + 0.45), eave + 0.16, ridge, 0, 4.2)
    chimney(structure, -2.5, 0.3, ridge - 0.7, ridge + 0.8, (0.45, 0.28), "render_jonquieres", 1)
    chimney(structure, 3.0, 0.3, ridge - 0.7, ridge + 0.8, (0.45, 0.28), "render_jonquieres", 1)
    gutter(structure, (-half - 0.45, half + 0.45), depth + 0.45, eave + 0.16, 1)
    downpipe(structure, half - 0.65, depth, eave, 1)
    return structure


def jonquieres_goods_shed(level):
    """Small shed on the other platform, with its gable and white fascia towards Nîmes and a lean-to behind."""
    structure = Structure("jonquieres_goods_shed", level)
    half, depth, eave, ridge = 5.6, 2.6, 3.4, 4.75
    slope = (ridge - eave) / (depth + 0.4)
    top = eave + 0.4 * slope - 0.16
    shed = House(structure, "render_jonquieres", (-half, half), (-depth, depth), top, ridge - 0.19, FOOT, PLM, "joinery_white")
    shed.front.square_opening(-1.9, 1.2, 0.05, 2.65, "timber", 0.16, 0.05, 0, 0.06)
    shed.front.square_opening(2.6, 0.5, 1.2, 2.4, "joinery_white", 0.14, 0.05, 0.1, 0.04)
    for wall in (shed.left, shed.right):
        wall.square_opening(0, 0.65, 0.05, 2.35, "joinery_white", 0.16, 0.05, 0, 0.06)
        wall.slab(PLM, (-depth, depth), (2.95, 3.12), 0.09)
        for b in (-depth + 0.25, depth - 0.25):
            wall.slab(PLM, (b - 0.25, b + 0.25), (FOOT, 2.95), 0.05)
    shed.build()
    gable_roof(structure, (-half - 0.35, half + 0.35), (-depth - 0.4, depth + 0.4), (eave, eave), ridge, 0)
    for x in (-half - 0.36, half + 0.31):
        for side in (-1, 1):
            structure.add("joinery_white", prism("x", [(0, ridge - 0.03), (side * (depth + 0.4), eave - 0.03), (side * (depth + 0.4), eave - 0.3), (0, ridge - 0.3)], (x, x + 0.05)), plain=True)
    structure.add("render_jonquieres", prism("x", [(-depth, FOOT), (-depth - 2.3, FOOT), (-depth - 2.3, 2.0), (-depth, 2.75)], (-half + 1.2, half - 3.0)), plain=True)
    structure.add("clay_tiles", prism("x", [(-depth, 2.95), (-depth - 2.55, 2.12), (-depth - 2.55, 2.0), (-depth, 2.8)], (-half + 1.0, half - 2.8)), plain=True)
    return structure


# Graveson-Maillane ---------------------------------------------------------------------------------------------------


def graveson_station(level):
    """Abandoned PLM house: a deep middle block between two narrow wings, all at the same height, windows walled up."""
    structure = Structure("graveson_station", level)
    half, depth, wing, wing_depth, eave, ridge = 5.05, 5.1, 8.55, 3.05, 7.55, 8.65
    wall_name, top = "render_graveson", eave - 0.02
    middle = House(structure, wall_name, (-half, half), (-depth, depth), top, None, FOOT, PLM, "joinery_grey")

    def window(wall, x, fill, half_width=0.52):
        wall.square_opening(x, half_width, 4.75, 6.4, fill, 0.2, 0.05, 0.14, 0.08, bars=False)

    def courses(wall, across, corners):
        wall.band(PLM, across, (3.75, 3.98), 0.07)
        wall.band(PLM, across, (FOOT, 0.45), 0.08)
        wall.cornice(PLM, (across[0] - 0.12, across[1] + 0.12), top - 0.4, 0.36, 0.4)
        for x in corners:
            wall.slab(PLM, (x - 0.3, x + 0.3), (0.45, 3.75), 0.05)
            wall.slab(PLM, (x - 0.3, x + 0.3), (3.98, top - 0.4), 0.05)

    window(middle.front, -2.3, "glass")
    window(middle.front, 2.3, "window_dark")
    for x in (-2.3, 2.3):
        middle.front.square_opening(x, 0.62, 0.05, 2.7, wall_name, 0.2, 0.05, 0, 0.08)
        window(middle.back, x, wall_name)
        middle.back.round_opening(x, 0.68, 0.05, 3.05, 0.22, 0.05, (), 0, False)
        if level < 2:
            middle.back.plate(wall_name, arched(x, 0.68, 0.05, 3.05, middle.back.steps), -0.12, 0.2, plain=True)
    for wall in (middle.front, middle.back):
        courses(wall, (-half, half), (-half + 0.3, half - 0.3))
    for wall in (middle.left, middle.right):
        wall.cornice(PLM, (-depth, depth), top - 0.4, 0.36, 0.4)
        wall.band(PLM, (-depth, depth), (3.75, 3.98), 0.07)
    if level == 0:
        middle.front.slab("painted_steel_light_grey", (0.55, 1.35), (2.75, 3.35), 0.35)
        middle.front.slab("painted_steel_light_grey", (3.3, 4.0), (2.75, 3.3), 0.35)
    middle.build()
    for side in (-1, 1):
        block = House(structure, wall_name, sorted((side * (half - 0.05), side * wing)), (-wing_depth, wing_depth), top, None, FOOT, PLM, "joinery_grey")
        x = side * (half + wing) / 2
        for wall in (block.front, block.back):
            window(wall, x, wall_name)
            if wall is block.front:
                wall.square_opening(x, 0.6, 1.5, 2.4, "glass" if side < 0 else wall_name, 0.16, 0.05, 0.12, 0.05)
            else:
                wall.square_opening(x, 0.6, 0.05, 2.8, wall_name, 0.2, 0.05, 0, 0.08)
            courses(wall, sorted((side * (half - 0.05), side * wing)), (side * (wing - 0.3),))
        end = block.right if side > 0 else block.left
        window(end, 0.0, "window_dark" if side < 0 else wall_name)
        end.square_opening(0.0, 0.6, 0.05, 2.8, wall_name, 0.2, 0.05, 0, 0.08)
        courses(end, (-wing_depth, wing_depth), (-wing_depth + 0.3, wing_depth - 0.3))
        block.build()
        near = side * half
        gable_roof(structure, sorted((near, side * (wing + 0.42))), (-wing_depth - 0.42, wing_depth + 0.42), (eave + 0.1, eave + 0.1), ridge - 0.25, 0)
        downpipe(structure, near + side * 0.12, wing_depth, eave, 1)
    hip_roof(structure, (-half - 0.42, half + 0.42), (-depth - 0.42, depth + 0.42), eave + 0.1, ridge + 0.1, 0, 5.4)
    chimney(structure, 3.4, 0.6, ridge - 0.6, ridge + 0.75, (0.3, 0.3), "brick", 0)
    return structure


# Barbentane-Rognonas -------------------------------------------------------------------------------------------------


def barbentane_station(level):
    """Abandoned PLM building: pedimented middle, two storeys on both sides of it, low gabled ends."""
    structure = Structure("barbentane_station", level)
    wall_name = "render_barbentane"
    half, depth, bay, bay_depth, eave = 7.5, 4.3, 2.6, 5.7, 8.4
    far, low_eave, low_ridge = 11.7, 3.75, 5.3
    top = eave - 0.02
    main = House(structure, wall_name, (-half, half), (-depth, depth), top, None, FOOT, PLM, "joinery_grey")

    def window(wall, x, fill="joinery_grey"):
        wall.square_opening(x, 0.5, 5.1, 6.9, fill, 0.18, 0.06, 0.14, 0.08)

    def courses(wall, across):
        wall.band(PLM, across, (4.0, 4.22), 0.07)
        wall.band(PLM, across, (FOOT, 0.45), 0.08)
        wall.cornice(PLM, (across[0] - 0.1, across[1] + 0.1), top - 0.4, 0.36, 0.4)

    for wall in (main.front, main.back):
        for x in (-5.1, 5.1):
            window(wall, x)
            wall.square_opening(x, 0.75, 0.05, 3.0, wall_name, 0.2, 0.06, 0, 0.08)
        courses(wall, (-half, half))
        for end in (-1, 1):
            wall.slab(PLM, sorted((end * half, end * (half - 0.55))), (4.22, top - 0.4), 0.05)
    for wall in (main.left, main.right):
        window(wall, 0.0)
        courses(wall, (-depth, depth))
    main.build()
    # Middle: a pediment on each side, over a door and a window.
    peak = eave + 1.05
    for side in (-1, 1):
        face = House(structure, wall_name, (-bay, bay), sorted((side * (depth - 0.1), side * bay_depth)), top, None, FOOT, PLM, "joinery_grey")
        wall = face.front if side > 0 else face.back
        window(wall, 0.0)
        wall.square_opening(0.0, 0.8, 0.05, 3.1, wall_name if side > 0 else "joinery_grey", 0.22, 0.06, 0, 0.1)
        wall.band(PLM, (-bay, bay), (4.0, 4.22), 0.07)
        wall.band(PLM, (-bay, bay), (FOOT, 0.45), 0.08)
        wall.cornice(PLM, (-bay - 0.1, bay + 0.1), top - 0.4, 0.36, 0.4)
        for end in (-1, 1):
            wall.slab(PLM, sorted((end * bay, end * (bay - 0.5))), (0.45, 4.0), 0.05)
            wall.slab(PLM, sorted((end * bay, end * (bay - 0.5))), (4.22, top - 0.4), 0.05)
        if level < 2:
            wall.slab("sign_face_dark" if level else "joinery_blue", (-1.35, 1.35), (3.4, 3.8), 0.12, 0.02)
        for part, across in ((face.left, "left"), (face.right, "right")):
            span = sorted((side * (depth - 0.1), side * bay_depth))
            part.cornice(PLM, span, top - 0.4, 0.36, 0.4)
            part.finish(wall_name, [(span[0], FOOT), (span[1], FOOT), (span[1], top), (span[0], top)])
        wall.finish(wall_name, [(-bay, FOOT), (bay, FOOT), (bay, top), (-bay, top)])
        structure.add(wall_name, prism("b", [(-bay - 0.2, eave), (bay + 0.2, eave), (0, peak + 0.02)], sorted((side * 2.0, side * (bay_depth - 0.05)))), plain=True)
        for end in (-1, 1):
            # Sloping cornices of the pediment, and its tiles behind them.
            raking = [(end * (bay + 0.42), eave - 0.02), (0, peak + 0.05), (0, peak + 0.33), (end * (bay + 0.42), eave + 0.26)]
            structure.add(PLM, prism("b", raking, sorted((side * (bay_depth - 0.3), side * (bay_depth + 0.36)))), plain=True)
            tiles = [(end * (bay + 0.4), eave + 0.02), (0, peak + 0.05), (0, peak + 0.2), (end * (bay + 0.4), eave + 0.16)]
            structure.add("clay_tiles", prism("b", tiles, sorted((side * 1.5, side * (bay_depth - 0.31)))), plain=True)
    hip_roof(structure, (-half - 0.42, half + 0.42), (-depth - 0.42, depth + 0.42), eave + 0.12, eave + 1.55, 0, 4.6)
    # Attic with its chimneys on the ridge.
    structure.add(wall_name, box((-3.4, 3.4), (-0.85, 0.85), (eave + 0.9, eave + 1.95)))
    structure.add(PLM, box((-3.55, 3.55), (-1.0, 1.0), (eave + 1.95, eave + 2.1)))
    if level < 2:
        for x in (-2.6, -1.6, -0.2, 2.4):
            structure.add("clay_tile_pieces", round_bar((x, 0, eave + 2.1), (x, 0, eave + 2.75), 0.13, 8))
    chimney(structure, 6.2, 1.0, eave + 0.3, eave + 2.0, (0.35, 0.35), wall_name, 0)
    # Low ends, whose gables face the platforms.
    for side in (-1, 1):
        block = House(structure, wall_name, sorted((side * (half - 0.05), side * far)), (-depth, depth), low_eave, None, FOOT, PLM, "joinery_grey")
        middle = side * (half + far) / 2
        for wall in (block.front, block.back):
            wall.square_opening(middle, 0.7, 0.05, 2.75, wall_name, 0.2, 0.05, 0, 0.08)
            wall.band(PLM, sorted((side * half, side * far)), (FOOT, 0.45), 0.08)
        end = block.right if side > 0 else block.left
        for b in (-2.1, 2.1):
            end.square_opening(b, 0.55, 1.0, 2.7, wall_name, 0.18, 0.05, 0.12, 0.06)
        end.band(PLM, (-depth, depth), (FOOT, 0.45), 0.08)
        block.build()
        # The gable is on the end wall: its ridge runs along `x`.
        inner = side * (half - 0.05)
        structure.add(wall_name, prism("x", [(-depth, low_eave), (depth, low_eave), (0, low_ridge - 0.12)], sorted((inner, side * far))), plain=True)
        gable_roof(structure, sorted((inner + side * 0.1, side * (far + 0.25))), (-depth - 0.35, depth + 0.35), (low_eave + 0.04, low_eave + 0.04), low_ridge, 0)
        for slope in (-1, 1):
            raking = [(0, low_ridge - 0.12), (slope * (depth + 0.38), low_eave - 0.1), (slope * (depth + 0.38), low_eave - 0.38), (0, low_ridge - 0.42)]
            structure.add(PLM, prism("x", raking, sorted((side * (far - 0.02), side * (far + 0.2)))), plain=True)
    return structure


# Nîmes-Pont-du-Gard --------------------------------------------------------------------------------------------------


def pont_du_gard_station(level):
    """Glazed hall under a wide white roof, and a long terracotta wing beside the lower platform.

    `x` grows towards Nîmes, `b` 0 is the edge of the roof on the track side. The square side is plain."""
    structure = Structure("pont_du_gard_station", level)
    half, back, top = 26.5, -38.7, 13.6
    structure.add("canopy_white", box((-half, half), (back, 0.0), (top - 0.45, top)), plain=True)
    structure.add("timber_pale", box((-half + 0.4, half - 0.4), (back + 0.4, -0.4), (top - 0.62, top - 0.45)), plain=True)
    # Laminated beams under the roof, on timber columns.
    count = {0: 18, 1: 9, 2: 0}[level]
    for index in range(count):
        x = -half + 1.5 + (2 * half - 3.0) * index / (count - 1)
        structure.add("timber_pale", box((x - 0.1, x + 0.1), (back + 0.6, -0.6), (top - 1.25, top - 0.62)), plain=True)
    columns = [-half + 3.4 + (2 * half - 6.8) * index / 5 for index in range(6)]
    for x in columns:
        for b in (-3.0, -14.0, -25.0, back + 3.0) if level < 2 else (-3.0, back + 3.0):
            structure.add("timber_pale", box((x - 0.19, x + 0.19), (b - 0.19, b + 0.19), (FOOT, top - 0.62)))
    # Glazed walls, on a terracotta base towards the track.
    x_glass, front, rear = half - 4.2, -4.0, back + 4.0
    structure.add("terracotta_panel", box((-x_glass, x_glass), (front - 0.3, front), (FOOT, 3.4)), plain=True)
    structure.add("glass", box((-x_glass, x_glass), (front - 0.17, front - 0.13), (3.4, top - 0.62)), plain=True)
    structure.add("glass", box((-x_glass, x_glass), (rear + 0.13, rear + 0.17), (FOOT, top - 0.62)), plain=True)
    for side in (-1, 1):
        structure.add("glass", box(sorted((side * x_glass, side * (x_glass - 0.04))), (rear + 0.17, front - 0.3), (FOOT, top - 0.62)), plain=True)
    count = {0: 24, 1: 12, 2: 0}[level]
    for index in range(count + 1 if count else 0):
        x = -x_glass + 0.06 + (2 * x_glass - 0.12) * index / count
        structure.add("painted_steel_white", box((x - 0.04, x + 0.04), (front - 0.24, front - 0.04), (3.4, top - 0.62)), plain=True)
        if index % 2 == 0:
            structure.add("painted_steel_white", box((x - 0.04, x + 0.04), (rear + 0.05, rear + 0.24), (FOOT, top - 0.62)), plain=True)
    for height in (6.4, 9.6) if level < 2 else ():
        structure.add("painted_steel_white", box((-x_glass, x_glass), (front - 0.26, front - 0.02), (height - 0.06, height + 0.06)), plain=True)
    # Floors one sees through the glass.
    structure.add("concrete", box((-x_glass + 0.1, x_glass - 0.1), (-16.0, front - 0.32), (6.2, 6.6)), plain=True)
    structure.add("concrete", box((-x_glass + 0.1, x_glass - 0.1), (rear + 0.3, front - 0.32), (FOOT, 1.6)), plain=True)
    structure.add("screen_grey", box((4.0, 18.0), (-24.0, -18.0), (1.6, 5.6)), plain=True)
    # Long wing: storey-high terracotta panels, small square windows, parapet.
    x0, x1, wing, height = half - 0.02, half + 45.0, -9.2, 7.0
    windows = [x0 + 3.0 + 2.6 * index for index in range(16)]
    outline = [(x0, FOOT), (x1, FOOT), (x1, height), (x0, height)]
    hole = lambda x, low, size: [(x - size, low), (x + size, low), (x + size, low + 2 * size), (x - size, low + 2 * size)]
    holes = [hole(x, 4.55, 0.42) for x in windows] + [hole(x, 1.3, 0.42) for index, x in enumerate(windows) if index % 3]
    structure.add("terracotta_panel", prism("b", outline, (-0.4, 0.0), holes if level < 2 else ()), plain=True)
    structure.add("window_dark", box((x0 + 0.3, x1 - 0.3), (wing + 0.45, -0.42), (FOOT, height - 0.5)), plain=True)
    structure.add("terracotta_panel", box((x0, x1), (wing, wing + 0.4), (FOOT, height)), plain=True)
    structure.add("terracotta_panel", box((x1 - 0.4, x1), (wing + 0.4, -0.4), (FOOT, height)), plain=True)
    structure.add("concrete", box((x0, x1), (wing + 0.4, -0.4), (height - 0.5, height - 0.35)), plain=True)
    structure.add("painted_steel_light_grey", box((x0, x1 + 0.05), (-0.5, 0.06), (height, height + 0.08)), plain=True)
    structure.add("painted_steel_light_grey", box((x0, x1 + 0.05), (wing - 0.06, wing + 0.5), (height, height + 0.08)), plain=True)
    if level == 0:
        # Joints between the panels, every 0.9 m of height.
        for row in range(1, 8):
            low = FOOT + row * 0.92
            # The joint at the height of the upper windows stops beside them.
            cuts = zip([x0, *(x + 0.44 for x in windows)], [*(x - 0.44 for x in windows), x1]) if row == 6 else [(x0, x1)]
            for start, end in cuts:
                structure.add("painted_steel_dark", box((start, end), (-0.05, 0.006), (low - 0.008, low + 0.008)), plain=True)
        for x in windows:
            structure.add("painted_steel_light_grey", box((x - 0.47, x + 0.47), (-0.2, 0.05), (4.47, 4.54)), plain=True)
    return structure


def pont_du_gard_footbridge(level):
    """White steel footbridge from the hall to the far platform: solid screens, thin roof on posts, glazed lift.

    `b` 0 is the edge of the roof of the hall, growing across the tracks. The far end is open, towards the car park."""
    structure = Structure("pont_du_gard_footbridge", level)
    white, roofed, far, half = "painted_steel_white", 23.5, 52.0, 2.3
    start, floor = -4.2, 6.55
    structure.add("concrete", box((-half + 0.1, half - 0.1), (start, far), (floor - 0.18, floor)), plain=True)
    structure.add("steel_mesh" if level == 0 else white, box((-half + 0.3, half - 0.3), (start, far), (floor - 0.62, floor - 0.58)), plain=True)
    for side in (-1, 1):
        structure.add(white, box(sorted((side * half, side * (half - 0.28))), (start, far), (floor - 0.75, floor + 0.12)))
        # Grey screens in white frames along the roofed part.
        structure.add("screen_grey", box(sorted((side * (half - 0.12), side * (half - 0.16))), (start, roofed), (floor + 0.2, floor + 1.35)), plain=True)
        structure.add(white, box(sorted((side * (half - 0.06), side * (half - 0.22))), (start, roofed), (floor + 1.35, floor + 1.45)), plain=True)
        posts = 9 if level < 2 else 3
        for index in range(posts):
            b = start + 0.15 + (roofed - start - 0.3) * index / (posts - 1)
            structure.add(white, box(sorted((side * (half - 0.04), side * (half - 0.2))), (b - 0.08, b + 0.08), (floor + 0.12, floor + 2.95)), plain=True)
        # Open part: railing only.
        for height in (0.35, 0.7, 1.1):
            structure.add(white, box(sorted((side * (half - 0.1), side * (half - 0.16))), (roofed, far), (floor + height - 0.025, floor + height + 0.025)), plain=True)
        count = {0: 19, 1: 7, 2: 0}[level]
        for index in range(count):
            b = roofed + 0.2 + (far - roofed - 0.3) * index / (count - 1)
            structure.add(white, box(sorted((side * (half - 0.08), side * (half - 0.18))), (b - 0.035, b + 0.035), (floor + 0.12, floor + 1.12)), plain=True)
    structure.add("canopy_white", box((-half - 0.55, half + 0.55), (start, roofed + 0.6), (floor + 2.95, floor + 3.12)), plain=True)
    structure.add("timber_pale", box((-half - 0.4, half + 0.4), (start + 0.1, roofed + 0.5), (floor + 2.9, floor + 2.95)), plain=True)
    for b in (1.2, 17.6, 23.0, 33.0, 43.0):
        for side in (-1, 1):
            structure.add(white, round_bar((side * (half - 0.45), b, FOOT - 0.4), (side * (half - 0.45), b, floor - 0.62), 0.16, (14, 8, 4)[level]))
        structure.add(white, box((-half + 0.2, half - 0.2), (b - 0.14, b + 0.14), (floor - 0.95, floor - 0.62)), plain=True)
    # Lift of the far platform, beside the bridge.
    x0, x1, b0, b1, high = half + 0.05, half + 2.45, 18.6, 21.0, floor + 3.6
    structure.add("glass", box((x0 + 0.05, x1 - 0.05), (b0 + 0.05, b1 - 0.05), (FOOT, high - 0.2)), plain=True)
    structure.add("screen_grey", box((x0 + 0.45, x1 - 0.45), (b0 + 0.45, b1 - 0.45), (0.02, 2.4)), plain=True)
    structure.add("canopy_white", box((x0 - 0.15, x1 + 0.15), (b0 - 0.15, b1 + 0.15), (high - 0.2, high)))
    for x in (x0, x1):
        for b in (b0, b1):
            structure.add(white, box((x - 0.09, x + 0.09), (b - 0.09, b + 0.09), (FOOT, high - 0.2)), plain=True)
    for index in range(1, 8 if level == 0 else 4 if level == 1 else 1):
        height = FOOT + (high - FOOT) * index / (8 if level == 0 else 4)
        for b in (b0, b1):
            structure.add(white, box((x0 + 0.09, x1 - 0.09), (b - 0.05, b + 0.05), (height - 0.05, height + 0.05)), plain=True)
        structure.add(white, box((x1 - 0.05, x1 + 0.05), (b0 + 0.09, b1 - 0.09), (height - 0.05, height + 0.05)), plain=True)
    # Stairs along the far platform, towards Nîmes.
    steps = {0: 38, 1: 12, 2: 1}[level]
    for index in range(steps):
        share, after = index / steps, (index + 1) / steps
        x = x1 + 1.6 + 12.4 * share
        if level < 2:
            structure.add("concrete", box((x, x + 12.4 / steps + 0.02), (b0 + 0.2, b0 + 2.2), (floor * (1 - after) - 0.06, floor * (1 - after))), plain=True)
    structure.add("concrete", box((half - 0.05, x1 + 1.6), (b1 + 0.2, b1 + 2.4), (floor - 0.18, floor)), plain=True)
    structure.add("concrete", box((x1 + 0.2, x1 + 1.62), (b0 + 0.2, b1 + 0.2), (floor - 0.18, floor)), plain=True)
    for b in (b0 + 0.12, b0 + 2.28):
        structure.add(white, beam((x1 + 1.6, b, floor - 0.2), (x1 + 14.0, b, -0.2), 0.08, 0.36), plain=True)
        structure.add(white, beam((x1 + 1.6, b, floor + 1.0), (x1 + 14.0, b, 1.0), 0.05, 0.05), plain=True)
        for index in range(9 if level == 0 else 0):
            share = index / 8
            x, height = x1 + 1.6 + 12.4 * share, floor * (1 - share)
            structure.add(white, box((x - 0.025, x + 0.025), (b - 0.02, b + 0.02), (height, height + 1.0)), plain=True)
    return structure


MODELS = {
    name: globals()[name]
    for name in (
        "tarascon_station", "tarascon_platform_shelter", "tarascon_tiled_shelter", "beaucaire_station", "beaucaire_shelter", "jonquieres_station",
        "jonquieres_goods_shed", "graveson_station", "barbentane_station", "pont_du_gard_station", "pont_du_gard_footbridge",
    )
}  # fmt: skip
APPEARANCES.update({"roller_shutter": ("#8F9A9E", 0.2, 0.6)})

if __name__ == "__main__":
    publish(MODELS)
