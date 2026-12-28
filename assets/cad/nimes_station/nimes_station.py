"""Nîmes-Centre: front, train shed, platform canopies and buildings of the island. Sources: REFERENCES.md.

One frame for every model: `x` along the tracks towards Sète, `b` across them, positive towards the town, `h` above the
top of the rail. The side of the tracks is detailed, the side of the street has its outline, openings and mouldings.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "midi_line_stations")]
from faceted_pipe import pipe  # noqa: E402
from midi_shapes import Wall  # noqa: E402
from structure_document import publish  # noqa: E402
from structure_shapes import (  # noqa: E402
    APPEARANCES, ARRISES, Structure, arc, arch_ring, arched, box, dome, polyhedron, prism, round_bar, tile_row, upright,
)

APPEARANCES.update({
    "white_limestone": ("#CFC1A3", 0.0, 0.9),
    "carved_white_limestone": ("#CFC1A3", 0.0, 0.9),
    "weathered_stone": ("#A79F8F", 0.0, 0.95),
    "station_concrete": ("#B5AE9E", 0.0, 0.9),
    "soffit_concrete": ("#7F7565", 0.0, 0.92),
    "shed_roof_brown": ("#5C3B37", 0.0, 0.75),
    "station_joinery": ("#3B3E40", 0.1, 0.5),
    "render_pale_cream": ("#E3DAC4", 0.0, 0.92),
    "roof_membrane": ("#E6E7E4", 0.0, 0.6),
    "clay_tiles_orange": ("#C2744C", 0.0, 0.9),
    "clay_tile_pieces": ("#B86A45", 0.0, 0.9),
    "flat_roof_dark": ("#6E6A66", 0.0, 0.9),
    "canopy_cream": ("#D8CFB4", 0.0, 0.6),
    "roller_shutter": ("#C9CCCB", 0.2, 0.5),
    "window_dark": ("#2E363A", 0.0, 0.25),
})  # fmt: skip
ARRISES.update({"white_limestone": 0.014, "carved_white_limestone": 0.012, "station_concrete": 0.015, "render_pale_cream": 0.012})

STONE, CARVED, INNER, CONCRETE, SOFFIT = "white_limestone", "carved_white_limestone", "weathered_stone", "station_concrete", "soffit_concrete"
PLATFORM, STREET = 0.55, -7.2

# Front: 19 bays between two narrow blind ones.
START, END = -52.3, 48.8
BAY = 4.95
MIDDLE = (START + END) / 2
BAYS = [MIDDLE + BAY * index for index in range(-9, 10)]
END_BAYS = [START + 1.95, END - 1.95]
OUTER, INSIDE = 16.0, 14.6
COURSE = 0.6
WINDOW = (1.53, 2.15, 6.35)
CORNICE, BALUSTRADE = 8.75, 9.85

# Shed: six high shells between lower strips.
SHED = (-52.2, 48.7)
CHORD = (-12.0, 13.95)
SPRINGING = 7.35
HIGH_SHELLS = [(-42.6 + 14.2 * index, -32.0 + 14.2 * index) for index in range(6)]


def street_floor(structure, level):
    """Arcade on the street, with the gallery and its doors behind."""
    steps = (10, 6, 3)[level]
    half, crown, sill = 1.62, -0.72, STREET
    outline = [(START, STREET - 0.8), (END, STREET - 0.8), (END, COURSE), (START, COURSE)]
    openings = [arched(centre, half, sill, crown, steps) for centre in BAYS]
    if level == 2:
        structure.add(STONE, box((START, END), (11.5, OUTER), (STREET - 0.8, COURSE)))
        for hole in openings:
            structure.add("window_dark", prism("b", hole, (OUTER, OUTER + 0.02)))
        return
    structure.add(STONE, prism("b", outline, (OUTER - 0.95, OUTER + 0.08), openings), plain=True)
    structure.add(STONE, box((START, END), (11.5, 12.0), (STREET - 0.8, COURSE)))
    structure.add(STONE, box((START, END), (12.0, OUTER - 0.95), (-0.3, COURSE)))
    for x in (START, END):
        structure.add(STONE, box(sorted((x, x + (0.9 if x == START else -0.9))), (12.0, OUTER - 0.95), (STREET - 0.8, -0.3)))
    for centre in BAYS:
        structure.add("window_dark", prism("b", arched(centre, 1.25, sill, crown - 0.8, steps), (12.0, 12.05)), plain=True)
        structure.add(CARVED, prism("b", arch_ring(centre, half, crown - half, crown, 0.3, steps), (OUTER, OUTER + 0.16)), plain=True)
    for left in [BAYS[0] - BAY, *BAYS]:
        pier = left + BAY / 2
        structure.add(CARVED, box((pier - 0.92, pier + 0.92), (OUTER, OUTER + 0.17), (crown - half - 0.22, crown - half)))


def upper_floor(structure, level):
    """Wall with the large windows: cream on the street, grey on the side of the tracks."""
    steps = (14, 7, 3)[level]
    half, sill, crown = WINDOW
    middle = (OUTER + INSIDE) / 2
    windows = [centre for centre in BAYS if abs(centre - MIDDLE) > 0.1]
    outline = [(START, COURSE), (END, COURSE), (END, CORNICE - 0.9), (START, CORNICE - 0.9)]
    holes = [arched(centre, half, sill, crown, steps) for centre in windows] if level < 2 else []
    structure.add(STONE, prism("b", outline, (middle, OUTER), holes), plain=True)
    structure.add(INNER, prism("b", [(START, -0.35), (END, -0.35), (END, CORNICE - 0.9), (START, CORNICE - 0.9)], (INSIDE, middle), holes), plain=True)
    # Pilasters: single on the street, in pairs on the inside, with their bases and capitals.
    axes = [BAYS[0] - BAY / 2, *(centre + BAY / 2 for centre in BAYS)]
    for x in axes:
        structure.add(STONE, box((x - 0.48, x + 0.48), (OUTER, OUTER + 0.14), (COURSE, 7.0)))
        if level == 2:
            continue
        for low, high, reach in ((COURSE, COURSE + 0.55, 0.07), (6.72, 6.8, 0.05), (6.88, 7.02, 0.1)):
            structure.add(CARVED, box((x - 0.48 - reach, x + 0.48 + reach), (OUTER, OUTER + 0.14 + reach), (low, high)))
        for shift in (-0.42, 0.42):
            structure.add(INNER, box((x + shift - 0.3, x + shift + 0.3), (INSIDE - 0.28, INSIDE), (0.1, 6.75)))
            if level == 0:
                structure.add(INNER, box((x + shift - 0.37, x + shift + 0.37), (INSIDE - 0.36, INSIDE), (0.1, 0.75)), box((x + shift - 0.36, x + shift + 0.36), (INSIDE - 0.35, INSIDE), (6.75, 6.9)))
        if level == 0:
            structure.add(INNER, box((x - 0.8, x + 0.8), (INSIDE - 0.45, INSIDE), (6.9, SPRINGING)))
    for centre in windows:
        if level == 2:
            for b in ((INSIDE - 0.02, INSIDE), (OUTER, OUTER + 0.02)):
                structure.add("window_dark", prism("b", arched(centre, half, sill, crown, steps), b))
            continue
        structure.add("glass", prism("b", arched(centre, half, sill, crown, steps), (middle - 0.02, middle + 0.02)), plain=True)
        structure.add("station_joinery", box((centre - half, centre + half), (middle - 0.08, middle + 0.08), (4.72, 4.92)), plain=True)
        for face, out in ((OUTER, 1), (INSIDE, -1)):
            stone = CARVED if out > 0 else INNER
            structure.add(stone, prism("b", arch_ring(centre, half, crown - half, crown, 0.32, steps), sorted((face, face + out * 0.09))), plain=True)
            for side in (-1, 1):
                across = sorted((centre + side * half, centre + side * (half + 0.36)))
                structure.add(stone, box(across, sorted((face, face + out * 0.13)), (crown - half - 0.16, crown - half + 0.02)))
                if level == 0:
                    structure.add(stone, box(across, sorted((face, face + out * 0.06)), (sill, crown - half - 0.16)))
            structure.add(stone, box((centre - half - 0.08, centre + half + 0.08), sorted((face, face + out * 0.1)), (sill - 0.12, sill)))
        if level == 0:
            frame = arch_ring(centre, half - 0.07, sill, crown - 0.07, 0.07, steps)
            structure.add("station_joinery", prism("b", frame, (middle - 0.06, middle + 0.06)), plain=True)
    if level < 2:
        clock_bay(structure, level)
        for centre in END_BAYS:
            for face, out in ((OUTER, 1),):
                structure.add(CARVED, prism("b", arch_ring(centre, 0.7, 3.0, 5.6, 0.2, steps), sorted((face, face + out * 0.08))), plain=True)


def clock_bay(structure, level):
    wall = Wall(structure, "b", OUTER, 1, CARVED)
    structure.add(CARVED, prism("b", arch_ring(MIDDLE, 1.62, 2.1, 6.45, 0.34, wall.steps), (OUTER, OUTER + 0.1)), plain=True)
    sides = (28, 12)[level]
    circle = lambda radius: arc((MIDDLE, 4.85), radius, 0, 360 * (1 - 1 / sides), sides - 1)
    structure.add(CARVED, prism("b", circle(1.0), (OUTER, OUTER + 0.14), [circle(0.76)]), plain=True)
    wall.clock(MIDDLE, 4.85, 0.8, "painted_steel_dark", 0.04)
    wall.text("GARE DE NIMES", MIDDLE - 1.2, 1.05, 0.72, "sign_letters", 0.55, 0.05)
    structure.add("galvanised_steel", round_bar((MIDDLE - 7.8, OUTER + 0.55, 0.97), (MIDDLE + 5.6, OUTER + 0.55, 0.97), 0.05, 6))


def mouldings(structure, level):
    """String course, entablature, and the parapet with its six pediments."""
    course = lambda profile, across=(START - 0.05, END + 0.05): structure.add(CARVED, prism("x", [(OUTER + out, height) for out, height in profile], across), plain=True)
    if level == 2:
        course([(-0.1, 0.45), (0.35, 0.45), (0.35, 0.75), (-0.1, 0.75)])
        course([(-1.4, CORNICE - 0.9), (0.2, CORNICE - 0.9), (0.7, CORNICE), (-1.4, CORNICE)])
    else:
        course([(-0.1, 0.3), (0.12, 0.3), (0.16, 0.42), (0.34, 0.5), (0.36, 0.68), (-0.1, 0.78)])
        course([(-1.4, CORNICE - 0.92), (0.16, CORNICE - 0.92), (0.18, CORNICE - 0.55), (0.28, CORNICE - 0.48), (0.32, CORNICE - 0.34), (0.6, CORNICE - 0.28), (0.62, CORNICE - 0.12), (0.72, CORNICE), (-1.4, CORNICE)])
        # The same cornice returns on the inside, above the shells.
        structure.add(INNER, prism("x", [(INSIDE + 0.1, CORNICE - 0.4), (INSIDE - 0.18, CORNICE - 0.25), (INSIDE - 0.22, CORNICE), (INSIDE + 0.1, CORNICE)], (START, END)), plain=True)
    front, rear = OUTER - 0.1, OUTER - 0.55
    pediments = [((first - 0.5) * BAY + MIDDLE, (first + 1.5) * BAY + MIDDLE) for first in (-8, -5, -2, 1, 4, 7)]
    for left, right in pediments:
        centre, half, eave, top = (left + right) / 2, (right - left) / 2, BALUSTRADE + 0.35, 12.15
        outline = [(left, CORNICE), (right, CORNICE), (right, eave), (centre, top - 0.3), (left, eave)]
        structure.add(STONE, prism("b", outline, (rear - 0.35, front)), plain=True)
        if level == 2:
            continue
        for side in (-1, 1):
            foot = centre + side * (half + 0.25)
            coping = [(centre, top - 0.32), (foot, eave - 0.1), (foot, eave + 0.2), (centre, top)]
            structure.add(CARVED, prism("b", coping, (rear - 0.55, front + 0.28)), plain=True)
            # Upright block at each end.
            block = sorted((centre + side * (half - 0.05), centre + side * (half + 0.75)))
            structure.add(CARVED, box(block, (rear - 0.4, front + 0.1), (CORNICE, BALUSTRADE + 0.75)), box((block[0] - 0.1, block[1] + 0.1), (rear - 0.5, front + 0.2), (BALUSTRADE + 0.75, BALUSTRADE + 0.95)))
        structure.add(CARVED, prism("b", arch_ring(centre, 1.15, CORNICE + 0.35, CORNICE + 1.5, 0.22, (12, 6)[level]), (front, front + 0.1)), plain=True)
    edges = [START, *(edge for pair in pediments for edge in pair), END]
    for left, right in zip(edges[::2], edges[1::2]):
        left, right = left + (0 if left == START else 0.7), right - (0 if right == END else 0.7)
        for low, high, reach in ((CORNICE, CORNICE + 0.2, 0.0), (BALUSTRADE - 0.18, BALUSTRADE, 0.05)):
            structure.add(CARVED, box((left, right), (rear - reach, front + reach), (low, high)))
        if level == 2:
            structure.add(STONE, box((left, right), (rear + 0.1, front - 0.1), (CORNICE, BALUSTRADE)))
            continue
        count = round((right - left) / (0.3 if level == 0 else 0.9))
        for index in range(count):
            x = left + (index + 0.5) * (right - left) / count
            if level:
                structure.add(CARVED, box((x - 0.22, x + 0.22), (rear + 0.12, front - 0.12), (CORNICE + 0.2, BALUSTRADE - 0.18)), plain=True)
            else:
                b = (rear + front) / 2
                structure.add(CARVED, upright(x, b, [(CORNICE + 0.2, 0.07), (CORNICE + 0.42, 0.11), (CORNICE + 0.72, 0.05), (BALUSTRADE - 0.18, 0.07)], 6))


def station_front(level):
    structure = Structure("nimes_station_front", level)
    street_floor(structure, level)
    upper_floor(structure, level)
    mouldings(structure, level)
    # Walkway between track A and the wall, with its small posts and chains.
    structure.add(CONCRETE, box((START, END), (12.15, INSIDE), (-0.75, 0.1)))
    if level == 0:
        posts = [START + 2.0 + 3.0 * index for index in range(33)]
        for x in posts:
            structure.add("painted_steel_red", round_bar((x, 12.45, 0.1), (x, 12.45, 0.55), 0.03, 6))
            structure.add("painted_steel_white", round_bar((x, 12.45, 0.55), (x, 12.45, 1.05), 0.03, 6))
        for first, second in zip(posts, posts[1:]):
            line = [(first + (second - first) * share, 12.45, 0.95 - 0.28 * math.sin(math.pi * share)) for share in (0, 0.25, 0.5, 0.75, 1)]
            structure.add("painted_steel_red", pipe(line, 0.012, 3))
    # End walls, with a pilaster on each corner.
    for x, out in ((START, -1), (END, 1)):
        for b in (INSIDE + 0.25, OUTER - 0.25):
            structure.add(CARVED, box(sorted((x, x + out * 0.12)), (b - 0.28, b + 0.28), (COURSE, 7.0)))
    if level == 0:
        for index in (-7, -5, -3, -1, 1, 3, 5, 7):
            lantern(structure, MIDDLE + (index + 0.5 * (1 if index > 0 else -1)) * BAY)
    return structure


def lantern(structure, x):
    """Iron lantern under a curled bracket, on the street."""
    face = OUTER + 0.1
    line = [(x, face, -1.6), (x, face + 0.35, -1.2), (x, face + 0.7, -0.85), (x, face + 0.85, -1.05), (x, face + 0.75, -1.3)]
    structure.add("painted_steel_dark", pipe(line, 0.025, 5))
    structure.add("lamp_glass", upright(x, face + 0.75, [(-2.15, 0.12), (-1.6, 0.2)], 6))
    structure.add("painted_steel_dark", upright(x, face + 0.75, [(-1.6, 0.24), (-1.42, 0.12), (-1.3, 0.03)], 6), upright(x, face + 0.75, [(-2.25, 0.04), (-2.15, 0.14)], 6))


def shell_arc(crown, steps, lift=0.0):
    """Points (b, h) of a circle that rises from the springing to the crown, from the town to the island."""
    middle, half = sum(CHORD) / 2, (CHORD[1] - CHORD[0]) / 2
    rise = crown - SPRINGING
    radius = (half**2 + rise**2) / (2 * rise)
    reach = math.degrees(math.asin(half / radius))
    return arc((middle, crown - radius), radius + lift, 90 - reach, 90 + reach, steps)


def band(crown, steps, inner, outer):
    return shell_arc(crown, steps, inner) + shell_arc(crown, steps, outer)[::-1]


def train_shed(level):
    structure = Structure("nimes_train_shed", level)
    steps = (24, 12, 6)[level]
    low, high = 9.45, 10.75
    strips, place = [], SHED[0]
    for start, end in HIGH_SHELLS:
        strips.append((place, start))
        place = end
    strips.append((place, SHED[1]))
    for spans, crown in ((strips, low), (HIGH_SHELLS, high)):
        for span in spans:
            structure.add(SOFFIT, prism("x", band(crown, steps, 0.0, 0.12), span), plain=True)
            structure.add("shed_roof_brown", prism("x", band(crown, steps, 0.12, 0.17), (span[0] - (0.12 if crown == high else 0), span[1] + (0.12 if crown == high else 0))), plain=True)
    # Posts in the crescents between a high shell and the lower strips, which are open to the sky.
    for start, end in HIGH_SHELLS if level == 0 else ():
        for x in (start + 0.02, end - 0.08):
            lower, upper = shell_arc(low, steps, 0.17), shell_arc(high, steps, 0.0)
            for index in range(3, steps - 2, 3):
                structure.add("painted_steel_dark", box((x - 0.02, x + 0.08), (lower[index][0] - 0.03, lower[index][0] + 0.03), (lower[index][1], upper[index][1] + 0.03)), plain=True)
    if level == 2:
        structure.add(INNER, box(SHED, (CHORD[0] - 0.4, CHORD[0] + 0.4), (PLATFORM, SPRINGING)))
        island_side(structure, level)
        return structure
    # Ribs, each with its tie and hangers.
    ribs = [(SHED[0] + 0.15, low), (-47.4, low), (43.9, low), (SHED[1] - 0.15, low)]
    ribs += [(x, high) for start, end in HIGH_SHELLS for x in (start + 0.2, (start + end) / 2, end - 0.2)]
    for x, crown in ribs:
        structure.add(CONCRETE, prism("x", band(crown, steps, -0.32, 0.0), (x - 0.13, x + 0.13)), plain=True)
        structure.add("canopy_cream", prism("x", band(crown, steps, 0.16, 0.28), (x - 0.09, x + 0.09)), plain=True)
        structure.add("canopy_cream" if x in (ribs[0][0], ribs[3][0]) else CONCRETE, box((x - 0.11, x + 0.11), (CHORD[0] + 0.3, CHORD[1] - 0.2), (SPRINGING - 0.28, SPRINGING)))
        under = shell_arc(crown, 6, -0.32)
        for b, height in under[1:-1]:
            structure.add("painted_steel_dark", box((x - 0.03, x + 0.03), (b - 0.03, b + 0.03), (SPRINGING, height)), plain=True)
        # Haunches at both ends.
        for b, side in ((CHORD[0] + 0.3, 1), (CHORD[1] - 0.05, -1)):
            structure.add(CONCRETE, prism("x", [(b, SPRINGING - 1.0), (b + side * 0.9, SPRINGING - 0.28), (b, SPRINGING - 0.28)], (x - 0.11, x + 0.11)), plain=True)
    island_arcade(structure, level)
    island_side(structure, level)
    if level == 0:
        for index in range(9):
            x = SHED[0] + 6 + 11.2 * index
            for b in (-8.2, 5.7):
                structure.add("painted_steel_dark", round_bar((x, b, 5.2), (x, b, SPRINGING - 0.28), 0.015, 4), upright(x, b, [(4.98, 0.3), (5.12, 0.28), (5.26, 0.08)], 12))
                structure.add("lamp_glass", dome((x, b, 4.98), (0, 0, -1), 0.27, 0.16, 12))
    return structure


def island_arcade(structure, level):
    """Wall that carries the shells on the island: arches open towards Nîmes, glazed doors under the buildings."""
    face, steps = CHORD[0] + 0.35, (12, 6)[level]
    count = 21
    pitch = (SHED[1] - SHED[0]) / count
    centres = [SHED[0] + pitch * (index + 0.5) for index in range(count)]
    half, crown = 1.45, 5.0
    outline = [(SHED[0], -0.3), (SHED[1], -0.3), (SHED[1], SPRINGING + 0.25), (SHED[0], SPRINGING + 0.25)]
    structure.add(INNER, prism("b", outline, (face - 0.75, face), [arched(centre, half, PLATFORM, crown, steps) for centre in centres]), plain=True)
    for index, centre in enumerate(centres):
        structure.add(INNER, prism("b", arch_ring(centre, half, crown - half, crown, 0.28, steps), (face, face + 0.08)), plain=True)
        structure.add(INNER, box((centre + pitch / 2 - 0.4, centre + pitch / 2 + 0.4), (face, face + 0.16), (PLATFORM, SPRINGING - 0.9)) if index < count - 1 else box((SHED[1] - 0.4, SHED[1]), (face, face + 0.16), (PLATFORM, SPRINGING - 0.9)))
        if centre < -9:
            continue
        structure.add("window_dark", prism("b", arched(centre, half, PLATFORM, crown, steps), (face - 0.45, face - 0.4)), plain=True)
        if level == 0:
            for across, heights in (((centre - half, centre + half), (crown - half - 0.06, crown - half + 0.06)), ((centre - 0.05, centre + 0.05), (PLATFORM, crown - half)), ((centre - half, centre + half), (PLATFORM, PLATFORM + 0.35))):
                structure.add("station_joinery", box(across, (face - 0.42, face - 0.32), heights), plain=True)
            structure.add("station_joinery", prism("b", arch_ring(centre, half - 0.08, PLATFORM, crown - 0.08, 0.08, steps), (face - 0.42, face - 0.3)), plain=True)


def island_side(structure, level):
    """Behind the arcade: white membrane, two-storey cabin, low flat roofs and their canopy along track E."""
    back = CHORD[0] - 0.4
    membrane = [(back, 6.45), (-22.0, 4.75), (-22.0, 4.85), (back, 6.55)]
    structure.add("roof_membrane", prism("x", membrane, (SHED[0], -9.0)), plain=True)
    for x in (SHED[0] + 0.1, -41.4, -30.6, -19.8, -9.1) if level < 2 else ():
        structure.add("galvanised_steel", round_bar((x, -21.4, PLATFORM), (x, -21.4, 4.85), 0.09, 8), round_bar((x, -21.9, 4.8), (x, back, 6.5), 0.06, 6))
    structure.add("render_pale_cream", box((-9.0, 6.2), (-18.4, back), (PLATFORM, 10.1)), box((6.2, 46.0), (-18.4, back), (PLATFORM, 6.3)))
    structure.add("flat_roof_dark", box((-9.25, 6.45), (-18.65, back + 0.1), (10.1, 10.32)), box((6.2, 46.2), (-18.6, back + 0.1), (6.3, 6.45)))
    structure.add("canopy_cream", box((-9.0, 54.0), (-22.1, -18.4), (4.45, 4.7)))
    if level == 2:
        return
    cabin, low = Wall(structure, "b", -18.4, -1), Wall(structure, "b", -18.4, -1)
    for x in (-7.0, -4.6, 1.8, 4.2):
        cabin.slab("window_dark", (x - 0.55, x + 0.55), (7.6, 8.9), 0.02, plain=True)
    for index in range(9):
        x = 9.0 + index * 4.4
        low.slab("window_dark", (x - 0.8, x + 0.8), (PLATFORM + (0 if index % 3 == 0 else 1.0), 3.1), 0.02, plain=True)
    for index in range(11):
        x = -8.0 + 6.1 * index
        structure.add("galvanised_steel", box((x - 0.08, x + 0.08), (-21.4, -21.24), (PLATFORM, 4.45)))


def platform_canopy(name, start, end):
    """Flat canopy of thick concrete on two rows of square columns, over platform A/B."""

    def build(level):
        structure = Structure(name, level)
        near, far, top, middle = 2.6, 8.6, 4.3, 5.6
        # The edge is thick, the soffit rises a little towards the columns.
        section = [(near, top - 0.5), (near + 0.25, top - 0.56), (middle - 1.2, top - 0.3), (middle + 1.2, top - 0.3), (far - 0.25, top - 0.56), (far, top - 0.5), (far, top), (near, top)]
        structure.add(CONCRETE, prism("x", section, (start, end)), plain=True)
        count = round((end - start) / 5.0)
        pitch = (end - start) / count
        structure.add("flat_roof_dark", box((start + 0.2, end - 0.2), (near + 0.2, far - 0.2), (top - 0.05, top + 0.03)))
        if level == 2:
            for x in (start + pitch, (start + end) / 2, end - pitch):
                structure.add(CONCRETE, box((x - 0.2, x + 0.2), (middle - 1.2, middle + 1.2), (PLATFORM, top - 0.3)))
            return structure
        structure.add(CONCRETE, box((start, end), (middle - 0.12, middle + 0.12), (top, top + 0.22)))
        for index in range(count + 1):
            x = min(max(start + pitch * index, start + 0.12), end - 0.12)
            structure.add(CONCRETE, box((x - 0.1, x + 0.1), (near + 0.05, far - 0.05), (top, top + 0.18)))
        for index in range(count):
            x = start + pitch * (index + 0.5)
            for b in (middle - 1.05, middle + 1.05):
                structure.add(CONCRETE, box((x - 0.19, x + 0.19), (b - 0.17, b + 0.17), (PLATFORM - 0.05, top - 0.28)))
            if level:
                continue
            structure.add("painted_steel_dark", box((x + pitch / 2 - 0.012, x + pitch / 2 + 0.012), (middle - 1.2, middle + 1.2), (top - 0.31, top - 0.29)), plain=True)
            structure.add("canopy_cream", round_bar((x + 0.24, middle + 0.9, PLATFORM), (x + 0.24, middle + 0.9, top - 0.32), 0.045, 8))
            # Globe lamp half way between two columns.
            for b in (near + 0.95, far - 0.95):
                height = top - 0.72
                structure.add("painted_steel_dark", round_bar((x + pitch * 0.3, b, height), (x + pitch * 0.3, b, top - 0.42), 0.02, 5), upright(x + pitch * 0.3, b, [(height - 0.12, 0.2), (height, 0.18), (height + 0.08, 0.04)], 12))
                structure.add("lamp_glass", dome((x + pitch * 0.3, b, height - 0.12), (0, 0, -1), 0.19, 0.17, 12))
            if index % 3 == 1:
                # Blank screens back to back and a letter board, held by the columns.
                structure.add("sign_face_dark", box((x - 0.9, x + 0.9), (middle - 0.16, middle + 0.16), (2.95, 3.5)))
                structure.add("painted_steel_dark", round_bar((x - 0.5, middle, 3.5), (x - 0.5, middle, top - 0.3), 0.03, 6), round_bar((x + 0.5, middle, 3.5), (x + 0.5, middle, top - 0.3), 0.03, 6))
        stairs(structure, level, start + pitch * (count // 2) + 0.4, middle)
        return structure

    return build


def stairs(structure, level, x, b):
    """Kerb and railing around the stairs of the passage, whose hole is only a dark plate on the platform."""
    long, wide = 4.2, 0.85
    structure.add("window_dark", box((x, x + long), (b - wide + 0.12, b + wide - 0.12), (PLATFORM, PLATFORM + 0.02)), plain=True)
    for side in (-1, 1):
        structure.add(CONCRETE, box((x, x + long), sorted((b + side * wide, b + side * (wide - 0.12))), (PLATFORM, PLATFORM + 0.18)))
    structure.add(CONCRETE, box((x + long - 0.12, x + long), (b - wide, b + wide), (PLATFORM, PLATFORM + 0.18)))
    line = [(x, b - wide + 0.06), (x + long - 0.06, b - wide + 0.06), (x + long - 0.06, b + wide - 0.06), (x, b + wide - 0.06)]
    for (x0, b0), (x1, b1) in zip(line, line[1:]):
        for lift in (0.3, 0.95):
            structure.add("galvanised_steel", round_bar((x0, b0, PLATFORM + lift), (x1, b1, PLATFORM + lift), 0.025, 6))
        count = round(math.dist((x0, b0), (x1, b1)) / (0.16 if level == 0 else 1.0))
        for index in range(count + 1):
            px, pb = x0 + (x1 - x0) * index / count, b0 + (b1 - b0) * index / count
            structure.add("galvanised_steel", round_bar((px, pb, PLATFORM + 0.18), (px, pb, PLATFORM + 0.95), 0.012, 4))


def tiled_roof(structure, corners, eave, ridge, run, reach=0.55):
    """Four pitches over four corners given in turn; the first two are on the side of the main tracks."""
    centre = [sum(corner[axis] for corner in corners) / 4 for axis in (0, 1)]
    wide = [(x + math.copysign(reach, x - centre[0]), b + math.copysign(reach, b - centre[1])) for x, b in corners]
    low, under = [(*point, eave) for point in wide], [(*point, eave - 0.14) for point in wide]
    share = run / abs(wide[1][0] - wide[0][0])
    middle = lambda first, last: [(low[first][axis] + low[last][axis]) / 2 for axis in (0, 1)]
    left, right = middle(0, 3), middle(1, 2)
    along = lambda part: (left[0] + (right[0] - left[0]) * part, left[1] + (right[1] - left[1]) * part, ridge)
    first, last = along(share), along(1 - share)
    faces = [[low[0], low[1], last, first], [low[2], low[3], first, last], [low[1], low[2], last], [low[3], low[0], first], under]
    faces = [list(triangle) for face in faces[:2] for triangle in ((face[0], face[1], face[2]), (face[0], face[2], face[3]))] + faces[2:]
    faces += [[low[index], low[(index + 1) % 4], under[(index + 1) % 4], under[index]] for index in range(4)]
    structure.add("clay_tiles_orange", polyhedron(faces), plain=True)
    if structure.level == 0:
        for start, end in ((first, last), (low[0], first), (low[3], first), (low[1], last), (low[2], last)):
            structure.add("clay_tile_pieces", *tile_row(start, end, 0.13, 6))


def pavilion(structure, x_range, near, far, eave, bays, level):
    """White building with pilasters under a heavy cornice. `far` gives both ends of the back wall."""
    (x0, x1), foot = x_range, PLATFORM - 0.6
    corners = [(x0, near), (x1, near), (x1, far[1]), (x0, far[0])]
    structure.add("render_pale_cream", prism("h", corners, (foot, eave - 0.1)), plain=True)
    grown = lambda reach: [(x0 - reach, near + reach), (x1 + reach, near + reach), (x1 + reach, far[1] - reach), (x0 - reach, far[0] - reach)]
    for low, high, reach in ((eave - 1.25, eave - 1.1, 0.08), (eave - 0.55, eave - 0.32, 0.14), (eave - 0.32, eave - 0.12, 0.34)) if level < 2 else ((eave - 0.55, eave - 0.12, 0.3),):
        structure.add(CARVED, prism("h", grown(reach), (low, high)), plain=True)
    pitch = (x1 - x0) / bays
    for side in (1, -1):
        for index in range(bays):
            centre = x0 + pitch * (index + 0.5)
            share = (centre - x0) / (x1 - x0)
            face = near if side > 0 else far[0] + (far[1] - far[0]) * share
            wall = Wall(structure, "b", face, side, CARVED, "station_joinery")
            is_door = index % 3 == 1
            if level == 2 or side < 0:
                wall.slab("window_dark", (centre - 0.7, centre + 0.7), (PLATFORM + (0 if is_door else 0.9), 3.6), 0.2 if side < 0 else 0.03, 0.2, plain=True)
            else:
                wall.square_opening(centre, 0.72, PLATFORM + 0.02 if is_door else PLATFORM + 0.95, 3.6, "glass", 0.2, 0.07, 0 if is_door else 0.12, 0.08)
                wall.slab("window_dark", (centre - 0.7, centre + 0.7), (PLATFORM, 3.6), 0.012, plain=True)
            if side > 0 and level < 2:
                for x in (centre - pitch / 2, centre + pitch / 2) if index == 0 else (centre + pitch / 2,):
                    x = min(max(x, x0 + 0.32), x1 - 0.32)
                    wall.slab("render_pale_cream", (x - 0.3, x + 0.3), (foot, eave - 1.2), 0.1)
                    wall.slab(CARVED, (x - 0.36, x + 0.36), (foot, PLATFORM + 0.6), 0.16)


def bracket_canopy(structure, x_range, near, reach, height, count, level):
    """Light canopy on curved iron brackets, along the wall of a pavilion."""
    x0, x1 = x_range
    structure.add("zinc", prism("x", [(near, height + 0.55), (near + reach, height), (near + reach, height + 0.06), (near, height + 0.61)], (x0, x1)), plain=True)
    structure.add("canopy_cream", box((x0, x1), (near + reach - 0.05, near + reach + 0.02), (height - 0.16, height + 0.08)), plain=True)
    for index in range(count if level < 2 else 0):
        x = x0 + 0.3 + (x1 - x0 - 0.6) * index / (count - 1)
        structure.add("canopy_cream", box((x - 0.04, x + 0.04), (near, near + 0.09), (height - 1.5, height + 0.5)))
        line = [(x, near + 0.05 + (reach - 0.3) * (1 - math.cos(math.pi / 2 * step / 6)), height - 1.4 + 1.38 * math.sin(math.pi / 2 * step / 6)) for step in range(7)]
        structure.add("canopy_cream", pipe(line, 0.035, 6 if level == 0 else 4))
        structure.add("canopy_cream", prism("x", [(near, height + 0.44), (near + reach - 0.05, height - 0.08), (near + reach - 0.05, height), (near, height + 0.54)], (x - 0.03, x + 0.03)), plain=True)
        if level == 0:
            ring = arc((near + 0.42, height - 0.02), 0.27, 0, 330, 11)
            structure.add("canopy_cream", prism("x", ring, (x - 0.015, x + 0.015), [arc((near + 0.42, height - 0.02), 0.2, 0, 330, 11)]), plain=True)


def island_building_nimes_end(level):
    """White pavilion with an orange roof, and the signal cabin at the tip of the island."""
    structure = Structure("nimes_island_building_nimes_end", level)
    x_range, near, far = (-116.4, -69.6), -11.5, (-17.4, -21.3)
    pavilion(structure, x_range, near, far, 5.85, 12, level)
    tiled_roof(structure, [(x_range[0], near), (x_range[1], near), (x_range[1], far[1]), (x_range[0], far[0])], 5.85, 8.1, 5.0)
    bracket_canopy(structure, (x_range[0], -53.0), near + 0.05, 4.9, 4.35, 14, level)
    # Beyond the pavilion the canopy stands on posts.
    for x in (-66.0, -60.0, -54.5) if level < 2 else ():
        structure.add("galvanised_steel", box((x - 0.08, x + 0.08), (near - 0.03, near + 0.13), (PLATFORM - 0.05, 4.95)))
    cabin_x, cabin_b = (-141.6, -131.0), (-16.2, -10.4)
    structure.add("render_pale_cream", box(cabin_x, cabin_b, (PLATFORM - 0.6, 5.9)))
    structure.add("shed_roof_brown", box((cabin_x[0] - 0.35, cabin_x[1] + 0.35), (cabin_b[0] - 0.35, cabin_b[1] + 0.35), (5.9, 6.4)))
    if level < 2:
        front, end = Wall(structure, "b", cabin_b[1], 1, CARVED, "station_joinery"), Wall(structure, "x", cabin_x[0], -1, CARVED, "station_joinery")
        for wall, places in ((front, (-139.3, -136.3, -133.3)), (end, (-13.3,))):
            for place in places:
                wall.square_opening(place, 0.55, 4.1, 5.3, "glass", 0.08, 0.03, 0.08, 0)
                wall.slab("window_dark", (place - 0.53, place + 0.53), (4.12, 5.28), 0.012, plain=True)
        end.slab("roller_shutter", (-14.9, -11.7), (PLATFORM, 2.95), 0.03, plain=True)
        front.slab("roller_shutter", (-134.6, -133.6), (PLATFORM, 2.65), 0.03, plain=True)
        if level == 0:
            for index in range(1, 17):
                end.slab("window_dark", (-14.9, -11.7), (PLATFORM + 0.15 * index, PLATFORM + 0.15 * index + 0.012), 0.034, 0.0, plain=True)
    for face, slope in (("b", 1), ("x", -1)):
        if face == "b":
            outline = [(cabin_b[1], 3.55), (cabin_b[1] + 1.7, 3.1), (cabin_b[1] + 1.7, 3.2), (cabin_b[1], 3.65)]
            structure.add("clay_tiles_orange", prism("x", outline, (cabin_x[0] - 0.8, cabin_x[1])), plain=True)
        else:
            outline = [(cabin_x[0], 3.55), (cabin_x[0] - 0.8, 3.3), (cabin_x[0] - 0.8, 3.4), (cabin_x[0], 3.65)]
            structure.add("clay_tiles_orange", prism("b", outline, (cabin_b[0], cabin_b[1])), plain=True)
    return structure


def island_building_montpellier_end(level):
    """The long pavilion towards Montpellier, its lower neighbour under the same height of roof, and a flat annex."""
    structure = Structure("nimes_island_building_montpellier_end", level)
    pavilion(structure, (70.6, 116.4), -9.1, (-20.9, -20.9), 6.2, 12, level)
    tiled_roof(structure, [(70.6, -9.1), (116.4, -9.1), (116.4, -20.9), (70.6, -20.9)], 6.2, 8.25, 5.5)
    pavilion(structure, (52.6, 70.6), -11.4, (-17.0, -17.0), 6.0, 5, level)
    tiled_roof(structure, [(52.6, -11.4), (70.6, -11.4), (70.6, -17.0), (52.6, -17.0)], 6.0, 8.0, 3.0)
    structure.add("canopy_cream", box((51.0, 80.0), (-9.0, -4.4), (4.15, 4.4)))
    structure.add("canopy_cream", box((51.0, 70.6), (-11.3, -9.0), (4.15, 4.4)))
    structure.add("render_pale_cream", box((120.3, 139.6), (-16.4, -8.8), (PLATFORM - 0.6, 4.4)))
    structure.add("flat_roof_dark", box((120.0, 139.9), (-16.7, -8.5), (4.4, 4.65)))
    if level == 2:
        return structure
    for index in range(6):
        x = 52.5 + 5.3 * index
        structure.add("galvanised_steel", box((x - 0.08, x + 0.08), (-5.6, -5.44), (PLATFORM - 0.05, 4.15)))
    annex = Wall(structure, "b", -8.8, 1, CARVED, "station_joinery")
    for index, x in enumerate((122.6, 126.2, 129.9, 133.6, 137.2)):
        is_door = index % 2 == 1
        annex.square_opening(x, 0.5 if is_door else 0.75, PLATFORM + 0.02 if is_door else 1.75, 2.75, "joinery_grey" if is_door else "glass", 0.08, 0.03, 0 if is_door else 0.08, 0)
        if not is_door:
            annex.slab("window_dark", (x - 0.73, x + 0.73), (1.77, 2.73), 0.012, plain=True)
    return structure


MODELS = {
    "nimes_station_front": station_front,
    "nimes_train_shed": train_shed,
    "nimes_canopy_nimes_end": platform_canopy("nimes_canopy_nimes_end", -108.0, -53.0),
    "nimes_canopy_montpellier_end": platform_canopy("nimes_canopy_montpellier_end", 49.5, 79.0),
    "nimes_island_building_nimes_end": island_building_nimes_end,
    "nimes_island_building_montpellier_end": island_building_montpellier_end,
}

if __name__ == "__main__":
    publish(MODELS)
