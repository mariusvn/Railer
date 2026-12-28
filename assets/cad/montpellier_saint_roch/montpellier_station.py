"""Historic building of Montpellier Saint-Roch: the street front with its columns, the glazed storey above it, and
the arcade of the first platform. Sources: REFERENCES.md."""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from montpellier_site import CONCOURSE, DECK, PLATFORM, SOFFIT  # noqa: E402
from structure_shapes import (  # noqa: E402
    Structure, arc, arch_ring, arched, beam, box, dome, moulding, pipe, prism, turned, upright,
)
from lettering import LETTER_STROKES, LETTER_WIDTHS, ribbon  # noqa: E402

STONE, CARVED = "white_limestone", "carved_white_limestone"
START, END = CONCOURSE[0], 18.0
STREET = 0.45
FOOT = -0.6
MIDDLE = -26.6
# Every bay of the front, wings included, has this width.
BAY = 3.26
PORTICO = 12.1
# From the middle to the wings: one arch is left between them and the last column.
RECESS = 14.3
WING_BAYS = 9
# Planes across the building: wings, wall behind the columns, glazed storey, arcade of the platform.
WING, WALL, GLAZING, ARCADE, BACK = 0.3, -3.9, -7.0, -15.2, -20.9
COLUMNS = [MIDDLE + BAY * (index - 3.5) for index in range(8)]
COLUMN_LINE = 0.35
ENTABLATURE, CORNICE, ATTIC = 5.65, 6.85, 8.1
WING_TOP = 5.2
STOREY_TOP = 11.05
ARCH = (0.95, STREET, 4.65)
PLATFORM_ARCH = (1.05, PLATFORM, 4.75)
LETTER_STROKES = LETTER_STROKES | {
    "M": [[(0.05, 0), (0.05, 1)], [(0.05, 1), (0.45, 0.2)], [(0.45, 0.2), (0.85, 1)], [(0.85, 1), (0.85, 0)]],
    "P": [[(0.05, 0), (0.05, 1)], [(0.05, 0.96), (0.32, 0.96), *arc((0.32, 0.72), 0.24, 80, -80, 8), (0.32, 0.48), (0.05, 0.48)]],
    "L": [[(0.05, 0), (0.05, 1)], [(0.05, 0.04), (0.52, 0.04)]],
    "C": [[*arc((0.5, 0.5), 0.46, 48, 312, 16)]],
    "H": [[(0.05, 0), (0.05, 1)], [(0.7, 0), (0.7, 1)], [(0.05, 0.52), (0.7, 0.52)]],
    "-": [[(0.05, 0.45), (0.35, 0.45)]],
}
LETTER_WIDTHS = LETTER_WIDTHS | {"M": 0.9, "P": 0.6, "L": 0.55, "C": 0.9, "H": 0.75, "-": 0.4}


def course(structure, material, profile, start, end, plane, facing=1):
    """Moulding along the front. Profile: (outwards, height)."""
    structure.add(material, prism("x", [(plane + facing * out, height) for out, height in profile], (start, end)))


def returned(structure, material, profile, start, end, back, front):
    """The same with its two returns, around something that stands out of the wall."""
    path = [(start, back, 0), (start, front, 0), (end, front, 0), (end, back, 0)]
    structure.add(material, moulding(path, profile, (0, 0, 1)))


def entablature_profile(level):
    if level:
        return [(-0.6, ENTABLATURE), (0.05, ENTABLATURE), (0.05, CORNICE - 0.42), (0.5, CORNICE - 0.2), (0.55, CORNICE), (-0.6, CORNICE)]
    return [(-0.6, ENTABLATURE), (0.02, ENTABLATURE), (0.02, ENTABLATURE + 0.16), (0.05, ENTABLATURE + 0.17), (0.05, ENTABLATURE + 0.32), (0.09, ENTABLATURE + 0.33),
            (0.09, ENTABLATURE + 0.38), (0.02, ENTABLATURE + 0.39), (0.02, CORNICE - 0.4), (0.08, CORNICE - 0.38), (0.12, CORNICE - 0.32), (0.18, CORNICE - 0.3),
            (0.18, CORNICE - 0.22), (0.44, CORNICE - 0.2), (0.44, CORNICE - 0.1), (0.48, CORNICE - 0.08), (0.55, CORNICE), (-0.6, CORNICE)]  # fmt: skip


def frieze(structure, start, end, plane):
    """Triglyphs, two for each bay, and the small teeth under the cornice."""
    count = round((end - start) / (BAY / 2))
    for index in range(count):
        x = start + (index + 0.5) * (end - start) / count
        for shift in (-0.17, 0, 0.17):
            structure.add(CARVED, box((x + shift - 0.055, x + shift + 0.055), (plane, plane + 0.06), (ENTABLATURE + 0.39, CORNICE - 0.42)), plain=True)
        structure.add(CARVED, box((x - 0.24, x + 0.24), (plane, plane + 0.07), (ENTABLATURE + 0.24, ENTABLATURE + 0.31)), plain=True)
    teeth = round((end - start) / 0.36)
    for index in range(teeth):
        x = start + (index + 0.5) * (end - start) / teeth
        structure.add(CARVED, box((x - 0.1, x + 0.1), (plane + 0.1, plane + 0.24), (CORNICE - 0.3, CORNICE - 0.21)), plain=True)


def glazed_arch(structure, plane, facing, centre, opening, level, material="station_joinery"):
    half, sill, crown = opening
    steps = (10, 6, 4)[level]
    depth = 0.35
    pane = sorted((plane - facing * depth, plane - facing * (depth + 0.03)))
    structure.add("window_dark", prism("b", arched(centre, half, sill, crown, steps), pane), plain=True)
    if level:
        return
    bars = sorted((plane - facing * depth, plane - facing * (depth - 0.07)))
    structure.add(material, prism("b", arch_ring(centre, half - 0.07, sill, crown - 0.07, 0.07, steps), bars), plain=True)
    springing = crown - half
    for across, heights in (((centre - half, centre + half), (springing - 0.05, springing + 0.05)), ((centre - half, centre + half), (sill + 2.3, sill + 2.36)),
                            ((centre - 0.04, centre + 0.04), (sill, springing)), ((centre - half * 0.5 - 0.02, centre - half * 0.5 + 0.02), (sill, springing)),
                            ((centre + half * 0.5 - 0.02, centre + half * 0.5 + 0.02), (sill, springing)), ((centre - 0.025, centre + 0.025), (springing, crown - 0.05))):  # fmt: skip
        structure.add(material, box(across, bars, heights), plain=True)


def arcade(structure, plane, facing, start, end, heights, centres, opening, level, material):
    """Wall with round-headed openings, their raised frames and their windows."""
    half, sill, crown = opening
    steps = (10, 6, 4)[level]
    outline = [(start, heights[0]), (end, heights[0]), (end, heights[1]), (start, heights[1])]
    holes = [arched(centre, half, sill, crown, steps) for centre in centres] if level < 2 else []
    structure.add(material, prism("b", outline, sorted((plane, plane - facing * 0.5)), holes), plain=True)
    for centre in centres:
        if level == 2:
            structure.add("window_dark", prism("b", arched(centre, half, sill, crown, steps), sorted((plane, plane + facing * 0.02))))
            continue
        glazed_arch(structure, plane, facing, centre, opening, level)
        springing = crown - half
        frame = arch_ring(centre, half, springing, crown, 0.24, steps)
        structure.add(CARVED, prism("b", frame, sorted((plane - facing * 0.1, plane + facing * 0.07))), plain=True)
        if level == 0:
            structure.add(CARVED, prism("b", arch_ring(centre, half + 0.17, springing, crown + 0.17, 0.07, steps), sorted((plane, plane + facing * 0.11))), plain=True)
            for side in (-1, 1):
                near, far = sorted((centre + side * half, centre + side * (half + 0.42)))
                structure.add(CARVED, box((near, far), sorted((plane, plane + facing * 0.12)), (springing - 0.16, springing)))


def wing(structure, start, end, level):
    """Shop windows between pairs of pilasters, under a low roof."""
    first = (start + end - (WING_BAYS - 1) * BAY) / 2
    top = WING_TOP
    lintel = STREET + 3.25
    for index in range(WING_BAYS):
        centre = first + index * BAY
        left, right = centre - 0.95, centre + 0.95
        structure.add("window_dark", box((left, right), (WING - 0.42, WING - 0.38), (STREET, lintel)))
        structure.add(STONE, box((right, centre + BAY - 0.95) if index < WING_BAYS - 1 else (right, end), (WING - 0.7, WING), (FOOT, lintel)))
        if index == 0:
            structure.add(STONE, box((start, left), (WING - 0.7, WING), (FOOT, lintel)))
        if level == 2:
            continue
        for x in (left - 0.36, right + 0.36):
            structure.add(STONE, box((x - 0.24, x + 0.24), (WING, WING + 0.1), (STREET + 0.35, lintel - 0.25)))
            if level == 0:
                structure.add(CARVED, box((x - 0.29, x + 0.29), (WING, WING + 0.15), (FOOT, STREET + 0.35)), box((x - 0.29, x + 0.29), (WING, WING + 0.14), (lintel - 0.25, lintel - 0.16)),
                              box((x - 0.33, x + 0.33), (WING, WING + 0.18), (lintel - 0.16, lintel)))  # fmt: skip
        if level == 0:
            for x in (left + 0.03, centre - 0.32, centre + 0.32, right - 0.03):
                structure.add("station_joinery", box((x - 0.035, x + 0.035), (WING - 0.4, WING - 0.31), (STREET, lintel)), plain=True)
            for height in (STREET + 0.04, STREET + 1.05, STREET + 2.25, lintel - 0.04):
                structure.add("station_joinery", box((left, right), (WING - 0.4, WING - 0.32), (height - 0.035, height + 0.035)), plain=True)
    profile = [(-0.7, lintel), (0.06, lintel), (0.06, lintel + 0.28), (0.1, lintel + 0.3), (0.1, lintel + 0.36), (0.04, lintel + 0.38), (0.04, lintel + 0.95),
               (0.12, lintel + 1.0), (0.18, lintel + 1.1), (0.38, lintel + 1.14), (0.38, lintel + 1.26), (0.46, lintel + 1.34), (-0.7, top)]  # fmt: skip
    if level:
        profile = [(-0.7, lintel), (0.05, lintel), (0.05, lintel + 1.0), (0.4, lintel + 1.14), (0.44, lintel + 1.34), (-0.7, top)]
    course(structure, STONE, profile, start, end, WING)
    structure.add("zinc", prism("x", [(WING + 0.44, lintel + 1.33), (WING + 0.44, lintel + 1.36), (WALL, top + 0.1), (WALL, top - 0.1)], (start, end)))
    for x in (start, end):
        inner = sorted((x, x + (0.6 if x == start else -0.6)))
        structure.add(STONE, box(inner, (WALL, WING - 0.7), (FOOT, top)))


def column(structure, x, b, level):
    base, head = STREET, ENTABLATURE
    if level == 2:
        structure.add(STONE, upright(x, b, [(FOOT, 0.42), (head, 0.36)], 6))
        return
    sides = 24 if level == 0 else 10
    shaft = [(base + 0.42, 0.43), (base + 0.5, 0.415), (base + 1.9, 0.41), (head - 0.75, 0.355)]
    if level == 0:
        profile = [(base + 0.16, 0.52), (base + 0.22, 0.55), (base + 0.3, 0.55), (base + 0.35, 0.51), (base + 0.37, 0.47), *shaft, (head - 0.72, 0.39), (head - 0.66, 0.39),
                   (head - 0.64, 0.35), (head - 0.38, 0.35), (head - 0.34, 0.39), (head - 0.24, 0.47), (head - 0.21, 0.49)]  # fmt: skip
    else:
        profile = [(base + 0.16, 0.54), (base + 0.36, 0.5), *shaft[::3], (head - 0.36, 0.36), (head - 0.21, 0.49)]
    structure.add(STONE, upright(x, b, profile, sides), smooth=False, plain=True)
    structure.add(CARVED, box((x - 0.56, x + 0.56), (b - 0.56, b + 0.56), (FOOT, base + 0.16)), box((x - 0.52, x + 0.52), (b - 0.52, b + 0.52), (head - 0.21, head)))


def portico(structure, level):
    low, high = MIDDLE - PORTICO, MIDDLE + PORTICO
    front = COLUMN_LINE + 0.45
    for x in COLUMNS:
        column(structure, x, COLUMN_LINE, level)
    returned(structure, STONE, entablature_profile(level), low, high, WALL, front)
    structure.add(STONE, box((low + 0.4, high - 0.4), (WALL, front - 0.4), (CORNICE - 0.5, CORNICE - 0.05)))
    if level < 2:
        for x in COLUMNS:
            structure.add(STONE, box((x - 0.3, x + 0.3), (WALL, front - 0.5), (ENTABLATURE - 0.0, CORNICE - 0.5)))
    if level == 0:
        frieze(structure, low, high, front + 0.02)
        for x in (low, high):
            side = -1 if x == low else 1
            for index in range(3):
                b = -2.9 + index * 1.5
                for shift in (-0.17, 0, 0.17):
                    structure.add(CARVED, box(sorted((x + side * 0.02, x + side * 0.08)), (b + shift - 0.055, b + shift + 0.055), (ENTABLATURE + 0.39, CORNICE - 0.42)), plain=True)
        # Lanterns between the arches.
        for index in range(8):
            x = MIDDLE + BAY * (index - 3.5)
            structure.add("station_joinery", box((x - 0.09, x + 0.09), (WALL + 0.08, WALL + 0.26), (3.35, 3.8)), prism("x", [(WALL, 3.95), (WALL + 0.17, 3.95), (WALL + 0.26, 3.8), (WALL + 0.08, 3.8)], (x - 0.05, x + 0.05)))
    attic(structure, front - 0.25, low, high, level)


def attic(structure, plane, low, high, level):
    """Parapet, raised in the middle, with the clock on its own carved block."""
    structure.add(STONE, box((low + 0.2, high - 0.2), (plane - 0.7, plane), (CORNICE, ATTIC - 0.12)), box((low + 0.12, high - 0.12), (plane - 0.78, plane + 0.08), (ATTIC - 0.12, ATTIC)))
    structure.add(STONE, box((low + 0.2, low + 0.9), (WALL, plane - 0.7), (CORNICE, ATTIC - 0.12)), box((high - 0.9, high - 0.2), (WALL, plane - 0.7), (CORNICE, ATTIC - 0.12)))
    raised = 5.0
    half = [(raised, CORNICE), (raised, 8.55), (2.6, 8.55), (2.1, 8.45), (1.55, 8.6), (1.15, 9.0), (1.02, 9.5), (1.02, 10.1), (0.75, 10.25), (0.6, 10.45)]
    if level == 0:
        half = [(raised, CORNICE), (raised, 8.55), (2.75, 8.55), *arc((2.1, 8.98), 0.62, 235, 300, 5)[::-1], (1.5, 8.62), (1.25, 8.85), (1.1, 9.2), (1.02, 9.6), (1.02, 10.05), (1.1, 10.1),
                (1.1, 10.2), (0.8, 10.24), (0.66, 10.45)]  # fmt: skip
    if level == 2:
        half = [(raised, CORNICE), (raised, 8.55), (1.7, 8.55), (0.9, 9.6), (0.7, 10.9)]
    outline = [(MIDDLE + x, height) for x, height in half] + [(MIDDLE - x, height) for x, height in reversed(half)]
    structure.add(CARVED, prism("b", outline, (plane - 0.6, plane + 0.12)))
    clock = 9.25
    circle = lambda radius, count: arc((MIDDLE, clock), radius, 0, 360 * (1 - 1 / count), count - 1)
    sides = (32, 12, 6)[level]
    structure.add("clock_face", prism("b", circle(0.52, sides), (plane + 0.12, plane + 0.16)), plain=True)
    if level == 2:
        return
    structure.add(CARVED, prism("b", circle(0.72, sides), (plane + 0.1, plane + 0.2), [circle(0.53, sides)]), plain=True)
    # Crest above the clock.
    structure.add(CARVED, turned((MIDDLE, plane - 0.2, 10.4), (MIDDLE, plane - 0.2, 11.1), [(0, 0.5), (0.25, 0.36), (0.55, 0.42), (0.85, 0.3), (1, 0.08)], 12 if level == 0 else 6))
    for side in (-1, 1):
        for offset, size in ((raised - 0.15, 0.42), (raised - 2.0, 0.28)):
            x = MIDDLE + side * offset
            structure.add(CARVED, box((x - size, x + size), (plane - 0.62, plane + 0.22), (8.0 if size < 0.4 else CORNICE, 8.7)))
            structure.add(CARVED, prism("b", arc((x, 8.7), size * 0.9, 0, 180, 10 if level == 0 else 4), (plane - 0.4, plane + 0.15)))
    if level:
        return
    clock_details(structure, clock, plane + 0.16)
    for side in (-1, 1):
        # Scrolls beside the clock and fruit under them.
        spiral = [(MIDDLE + side * (1.62 + 0.42 * (1 - step / 26) * math.cos(step * 0.5)), plane + 0.14, 8.95 + 0.42 * (1 - step / 26) * math.sin(step * 0.5)) for step in range(23)]
        structure.add(CARVED, pipe(spiral, 0.055, 6))
        for shift, height, radius in ((0.98, 8.75, 0.16), (1.1, 8.55, 0.14), (0.85, 8.5, 0.15), (0.6, 8.35, 0.17), (0.3, 8.25, 0.18), (0.0, 8.22, 0.2)):
            structure.add(CARVED, dome((MIDDLE + side * shift, plane + 0.12, height), (0, 1, 0), radius, radius * 0.8, 8, 2))
        # Garlands, thicker in their middle, between the piers.
        for first, second in ((0.9, 3.0), (3.0, 4.85)):
            steps = 9
            for index in range(steps + 1):
                share = index / steps
                x = MIDDLE + side * (first + (second - first) * share)
                height = 8.35 - 0.75 * math.sin(math.pi * share) ** 0.8
                radius = 0.09 + 0.07 * math.sin(math.pi * share)
                structure.add(CARVED, dome((x, plane + 0.1, height), (0, 1, 0), radius, radius * 0.9, 7, 2))
        for index in range(7):
            angle = 15 + 25 * index
            x = MIDDLE + side * (raised - 0.15)
            inner, outer = (arc((x, 8.72), radius, angle, angle, 1)[0] for radius in (0.06, 0.4))
            structure.add(CARVED, turned((inner[0], plane + 0.15, inner[1]), (outer[0], plane + 0.15, outer[1]), [(0, 0.02), (0.7, 0.05), (1, 0.03)], 6))


def clock_details(structure, height, plane):
    middle = (MIDDLE, height)
    for minute in range(12):
        inner, outer = (arc(middle, radius, 30 * minute, 30 * minute, 1)[0] for radius in (0.4, 0.49))
        structure.add("painted_steel_dark", beam((inner[0], plane, inner[1]), (outer[0], plane, outer[1]), 0.03, 0.008), plain=True)
    for angle, length, width in ((62, 0.28, 0.045), (0, 0.42, 0.03)):
        tail, tip = (arc(middle, radius, angle, angle, 1)[0] for radius in (-0.08, length))
        structure.add("painted_steel_dark", beam((tail[0], plane + 0.03, tail[1]), (tip[0], plane + 0.03, tip[1]), width, 0.008), plain=True)


def main_wall(structure, level):
    """Wall behind the columns and above the wings, with the same entablature all along."""
    centres = [MIDDLE + BAY * (index - 4) for index in range(9)]
    low, high = MIDDLE - PORTICO, MIDDLE + PORTICO
    arcade(structure, WALL, 1, MIDDLE - RECESS, MIDDLE + RECESS, (FOOT, CORNICE), centres, ARCH, level, STONE)
    for start, end in ((START, low), (high, END)):
        wall = (start, MIDDLE - RECESS) if start == START else (MIDDLE + RECESS, end)
        structure.add(STONE, box(wall, (WALL - 0.5, WALL), (WING_TOP - 0.3, CORNICE)))
        course(structure, STONE, entablature_profile(level), start, end, WALL)
        structure.add(STONE, box((start, end), (WALL - 0.65, WALL - 0.05), (CORNICE, ATTIC + 0.1)), box((start, end), (WALL - 0.75, WALL + 0.05), (ATTIC + 0.1, ATTIC + 0.25)))
        if level == 0:
            frieze(structure, start, end, WALL + 0.02)
    structure.add("flat_roof_dark", box((START, END), (GLAZING - 0.5, WALL - 0.4), (CORNICE - 0.3, DECK)))


def storey(structure, level):
    """Glazed gallery above the old building, and the higher roof behind it."""
    count = round((END - START) / 1.63)
    glass = "window_dark" if level == 2 else "glass"
    structure.add(glass, box((START + 0.1, END - 0.1), (GLAZING - 0.03, GLAZING), (DECK, STOREY_TOP - 0.3)), plain=True)
    structure.add("station_joinery", box((START, END), (GLAZING - 0.1, GLAZING + 0.1), (DECK, DECK + 0.35)))
    structure.add("flat_roof_dark", box((START, END), (ARCADE, GLAZING + 0.25), (STOREY_TOP - 0.3, STOREY_TOP)))
    structure.add("interior_wall", box((START + 0.4, END - 0.4), (ARCADE, ARCADE + 0.2), (DECK, STOREY_TOP - 0.3)))
    structure.add("station_concrete", box((START, END), (BACK, ARCADE + 0.2), (STOREY_TOP + 0.55, STOREY_TOP + 0.95)))
    structure.add("window_dark", box((START + 0.2, END - 0.2), (BACK + 0.3, BACK + 0.4), (DECK, STOREY_TOP + 0.55)), box((START + 0.2, END - 0.2), (ARCADE, ARCADE + 0.1), (STOREY_TOP, STOREY_TOP + 0.55)))
    for x in (START, END - 0.12):
        structure.add("station_joinery", box((x, x + 0.12), (BACK, GLAZING), (DECK, STOREY_TOP - 0.3)))
    if level == 2:
        return
    for index in range(0, count + 1, 1 if level == 0 else 3):
        x = START + 0.05 + index * (END - START - 0.1) / count
        structure.add("station_joinery", box((x - 0.04, x + 0.04), (GLAZING - 0.05, GLAZING + 0.09), (DECK, STOREY_TOP - 0.3)), plain=True)
    structure.add("station_joinery", box((START, END), (GLAZING - 0.04, GLAZING + 0.07), (9.0, 9.08)), box((START, END), (GLAZING + 0.2, GLAZING + 0.32), (STOREY_TOP - 0.32, STOREY_TOP + 0.05)))
    if level == 0:
        name(structure)
        for x, b, half, height in ((-68, -11, 1.2, 0.9), (-60, -12.5, 2.0, 0.7), (-41, -11, 1.5, 0.5), (-27, -11, 1.5, 0.5), (8, -12, 1.0, 0.8)):
            structure.add("zinc", box((x - half, x + half), (b - 0.8, b + 0.8), (STOREY_TOP, STOREY_TOP + height)))


def name(structure):
    text, size = "GARE DE MONTPELLIER SAINT-ROCH", 0.62
    gap = 0.42
    length = sum(size * (LETTER_WIDTHS[letter] + gap) for letter in text)
    x, plane, base = MIDDLE - length / 2, GLAZING + 0.2, STOREY_TOP + 0.16
    structure.add("galvanised_steel", box((x, x + length), (plane - 0.03, plane), (base - 0.08, base - 0.04)), plain=True)
    for letter in text:
        if letter != " ":
            place = lambda across, up, left=x: (left + across * size, plane, base + up * size)
            structure.add("sign_letters", *ribbon(LETTER_STROKES[letter], place, (0, 1, 0), 0.035, 0.05), plain=True)
        x += size * (LETTER_WIDTHS[letter] + gap)


def platform_side(structure, level):
    count = round((END - START - 1.0) / BAY)
    first = (START + END) / 2 - BAY * (count - 1) / 2
    centres = [first + index * BAY for index in range(count)]
    arcade(structure, ARCADE, -1, START, END, (FOOT, SOFFIT), centres, PLATFORM_ARCH, level, "render_pale_cream")
    if level == 2:
        return
    for left, right in zip(centres, centres[1:]):
        middle = (left + right) / 2
        structure.add(CARVED, box((middle - 0.5, middle + 0.5), (ARCADE - 0.08, ARCADE), (FOOT, PLATFORM + 0.7)))
        if level == 0:
            structure.add(CARVED, box((middle - 0.5, middle + 0.5), (ARCADE - 0.11, ARCADE), (PLATFORM + 0.7, PLATFORM + 0.78)))
    profile = [(0, 5.35), (0.06, 5.35), (0.06, 5.5), (0.12, 5.55), (0.2, 5.62), (0.2, 5.75), (0, 5.8)]
    course(structure, CARVED, profile if level == 0 else [(0, 5.35), (0.18, 5.6), (0.18, 5.75), (0, 5.8)], START, END, ARCADE, -1)


def ends(structure):
    for x in (START, END):
        inner = sorted((x, x + (0.5 if x == START else -0.5)))
        structure.add(STONE, box(inner, (ARCADE, WALL - 0.5), (FOOT, DECK)))


def front(level):
    structure = Structure("montpellier_station", level)
    wing(structure, START, MIDDLE - RECESS, level)
    wing(structure, MIDDLE + RECESS, END, level)
    portico(structure, level)
    main_wall(structure, level)
    return structure


def rear(level):
    structure = Structure("station_upper_storey", level)
    storey(structure, level)
    ends(structure)
    return structure


def platform_arcade(level):
    structure = Structure("station_platform_arcade", level)
    platform_side(structure, level)
    return structure


def annex(level):
    """Low offices between the front and the Pont de Lattes: a flat roof, then a tiled one."""
    structure = Structure("station_annex", level)
    cream, near, far = "render_pale_cream", -4.6, -15.0
    structure.add(cream, box((-98.6, START), (far, near), (FOOT, 7.75)), box((-98.7, START), (far - 0.12, near + 0.12), (7.75, 8.0)))
    structure.add("flat_roof_dark", box((-98.4, START - 0.2), (far + 0.2, near - 0.2), (8.0, 8.02)))
    structure.add(cream, prism("x", [(far, FOOT), (near, FOOT), (near, 6.95), (-9.6, 8.35), (far, 6.95)], (-123.4, -98.6)))
    for eave in (far - 0.3, near + 0.3):
        structure.add("roof_tiles", prism("x", [(-9.6, 8.55), (eave, 6.98), (eave, 6.85), (-9.6, 8.4)], (-123.7, -98.7)))
    if level == 2:
        return structure
    for index in range(16):
        x = -121.4 + index * 3.2
        for base in (1.4, 4.7):
            for plane, side in ((near, 1), (far, -1)):
                structure.add("window_dark", box((x - 0.55, x + 0.55), sorted((plane, plane + side * 0.02)), (base, base + 1.7)))
                if level == 0:
                    outline = [(x - 0.72, base - 0.12), (x + 0.72, base - 0.12), (x + 0.72, base + 1.88), (x - 0.72, base + 1.88)]
                    hole = [(x - 0.55, base), (x + 0.55, base), (x + 0.55, base + 1.7), (x - 0.55, base + 1.7)]
                    structure.add(CARVED, prism("b", outline, sorted((plane, plane + side * 0.05)), [hole]), plain=True)
    structure.add(CARVED, box((-123.4, START), (near, near + 0.08), (4.0, 4.2)))
    return structure


def blind_arcade(level):
    """Stone wall with tall blind arches behind platform A, in the open air."""
    structure = Structure("station_blind_arcade", level)
    start, end, plane, top = -139.0, -89.6, -15.5, 6.75
    count = round((end - start) / 2.05)
    pitch = (end - start) / count
    centres = [start + (index + 0.5) * pitch for index in range(count)]
    arch = (0.52, PLATFORM + 0.05, 4.75)
    steps = 10 if level == 0 else 5
    outline = [(start, FOOT), (end, FOOT), (end, top), (start, top)]
    holes = [arched(centre, *arch, steps) for centre in centres] if level < 2 else ()
    structure.add(STONE, prism("b", outline, (plane, plane + 0.34), holes), plain=True)
    structure.add("window_dark", box((start, end), (plane + 0.34, plane + 0.4), (FOOT, 5.2)) if level < 2 else box((start, end), (plane - 0.01, plane), (PLATFORM + 0.4, 4.4)))
    if level:
        return structure
    for centre in centres:
        structure.add(CARVED, prism("b", arch_ring(centre, arch[0], arch[2] - arch[0], arch[2], 0.2, steps), (plane - 0.05, plane + 0.05)), plain=True)
        structure.add(CARVED, box((centre - pitch / 2 - 0.42, centre - pitch / 2 + 0.42), (plane - 0.09, plane), (FOOT, 1.0)), plain=True)
    structure.add(CARVED, box((start, end), (plane - 0.1, plane), (5.35, 5.6)), box((start, end), (plane - 0.14, plane + 0.34), (top, top + 0.14)))
    return structure


def station(level):
    return front(level).assembly(rear(level), platform_arcade(level), annex(level), blind_arcade(level))


MODELS = {"montpellier_station": station}
