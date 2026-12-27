"""Platform shelter of Vic-Mireval, for each side of the line. Sources: REFERENCES.md.

`x` runs along the platform, `b` across it, positive towards the track, `h` from the top of the rail. Seen from the
track, `x` grows to the right. The shelter of the other platform is the same one mirrored.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, ARRISES, Structure, arc, box, dome, loft, pipe, prism, round_bar, swept  # noqa: E402

APPEARANCES.update({
    "render_off_white": ("#D8D0BE", 0.0, 0.92),
    "clay_tile_pieces": ("#A67C5C", 0.0, 0.9),
    "clay_tile_pieces_pale": ("#B8926F", 0.0, 0.9),
    "clay_tile_pieces_dark": ("#8A6048", 0.0, 0.9),
    "clay_tiles": ("#A67C5C", 0.0, 0.9),
    "sign_face": ("#1D2A44", 0.0, 0.5),
    "poster_frame": ("#3A2A2C", 0.0, 0.6),
    "poster_blank": ("#DAD9D3", 0.0, 0.6),
    "seat_beige": ("#CFC9B8", 0.0, 0.5),
})  # fmt: skip
ARRISES.update({"render_off_white": 0.014, "seat_beige": 0.012, "poster_frame": 0.006})
WALL, TILES = "render_off_white", "clay_tiles"

FLOOR, FOOT = 0.45, 0.0
HALF_LENGTH, HALF_DEPTH = 2.68, 1.65
PILLAR, THICKNESS = 0.52, 0.22
LINTEL, EAVE, RIDGE = FLOOR + 2.48, FLOOR + 2.88, FLOOR + 3.75
LOW_WALL, ENTRY = FLOOR + 0.6, 0.8
ROOF_HALF_LENGTH, ROOF_HALF_DEPTH = 2.76, 1.8
SIGN = ((-0.78, 0.98), (FLOOR + 2.53, FLOOR + 2.83))


def shelter(level, mirror=1):
    """`mirror` is 1 with the way in on the right, seen from the track, -1 with it on the left."""
    structure = Structure("vic_mireval_shelter" if mirror == 1 else "vic_mireval_shelter_left", level)
    span = lambda *x: sorted(mirror * value for value in x)
    block = lambda material, x, b, h: structure.add(material, box(span(*x), b, h))
    inside = HALF_LENGTH - PILLAR

    for side in (-1, 1):
        for front in (-1, 1):
            plan = sorted((side * inside, side * HALF_LENGTH)), sorted((front * (HALF_DEPTH - PILLAR), front * HALF_DEPTH))
            if level:
                block(WALL, *plan, (FOOT, EAVE))
                continue
            # Courses of moulded blocks, whose cut edges make the joints.
            heights = [FOOT, *(FLOOR + 0.31 * index for index in range(1, 9)), EAVE]
            for low, high in zip(heights, heights[1:]):
                block(WALL, *plan, (low, high))
        end = sorted((side * (HALF_LENGTH - THICKNESS), side * (HALF_LENGTH - 0.01)))
        middle = (-HALF_DEPTH + PILLAR, HALF_DEPTH - PILLAR)
        block(WALL, end, middle, (FOOT, LOW_WALL))
        gable = [(middle[0], LINTEL), (middle[1], LINTEL), (middle[1], EAVE), (HALF_DEPTH - 0.02, EAVE), (0, RIDGE - 0.05), (-HALF_DEPTH + 0.02, EAVE), (middle[0], EAVE)]
        structure.add(WALL, prism("x", gable, span(*end)))
    block(WALL, (-inside, inside), (-HALF_DEPTH, -HALF_DEPTH + THICKNESS), (FOOT, EAVE))
    block(WALL, (-inside, inside), (HALF_DEPTH - THICKNESS, HALF_DEPTH), (LINTEL, EAVE))
    block(WALL, (-inside, ENTRY), (HALF_DEPTH - THICKNESS, HALF_DEPTH), (FOOT, LOW_WALL))
    block("sign_face", SIGN[0], (HALF_DEPTH, HALF_DEPTH + 0.04), SIGN[1])
    if level < 2:
        block("concrete", (-HALF_LENGTH + 0.1, HALF_LENGTH - 0.1), (-HALF_DEPTH + 0.1, HALF_DEPTH - 0.02), (FOOT, FLOOR))
        block("render_white", (-inside, inside), (-HALF_DEPTH + THICKNESS, HALF_DEPTH - THICKNESS), (EAVE - 0.06, EAVE))
    roof(structure, level)
    if level:
        return structure.assembly()

    coping = (LOW_WALL, LOW_WALL + 0.05)
    block(WALL, (-inside, ENTRY + 0.02), (HALF_DEPTH - THICKNESS - 0.02, HALF_DEPTH + 0.02), coping)
    for side in (-1, 1):
        block(WALL, sorted((side * (HALF_LENGTH - THICKNESS - 0.02), side * (HALF_LENGTH + 0.01))), middle, coping)
        at = lambda reach, b, height, side=side: (mirror * side * (HALF_LENGTH + reach), b, EAVE + height)
        structure.add("zinc", pipe([at(0, 0, 0.24), at(0.12, 0, 0.27), at(0.2, 0, 0.27)], 0.018, 8))
        lamp = [at(reach, -0.09, height) for reach, height in ((0.12, 0.23), (0.36, 0.2), (0.4, 0.23), (0.33, 0.3), (0.16, 0.32), (0.12, 0.3))]
        structure.add("zinc", swept(lamp, (0, 0.18, 0)))
        structure.add("lamp_glass", swept([at(reach, -0.07, height) for reach, height in ((0.15, 0.215), (0.34, 0.19), (0.35, 0.205), (0.15, 0.235))], (0, 0.14, 0)))
    # Row of single seats, the poster and the direction sign, on the back wall.
    back = -HALF_DEPTH + THICKNESS
    structure.add("seat_beige", round_bar((mirror * -1.5, back + 0.32, FLOOR + 0.36), (mirror * 1.95, back + 0.32, FLOOR + 0.36), 0.03, 12))
    for index in range(6):
        x = -1.2 + 0.6 * index
        # Moulded shell: a dished seat that turns up into the back.
        top = [(0.6, 0.415), (0.585, 0.44), (0.54, 0.448), (0.44, 0.432), (0.32, 0.425), (0.24, 0.44), (0.19, 0.48), (0.155, 0.56), (0.13, 0.68), (0.11, 0.76)]
        under = [(0.085, 0.755), (0.1, 0.67), (0.125, 0.55), (0.16, 0.455), (0.22, 0.41), (0.32, 0.395), (0.44, 0.402), (0.54, 0.418), (0.58, 0.405)]
        structure.add("seat_beige", prism("x", [(back + out, FLOOR + height) for out, height in top + under], span(x - 0.21, x + 0.21)))
        structure.add("bare_steel", *(round_bar((mirror * (x + shift), back + 0.32, FLOOR + 0.375), (mirror * (x + shift), back + 0.32, FLOOR + 0.42), 0.012, 6) for shift in (-0.1, 0.1)))
    for x in (-1.4, 1.85):
        block("seat_beige", (x - 0.025, x + 0.025), (back + 0.29, back + 0.35), (FLOOR, FLOOR + 0.36))
    block("poster_frame", (-1.95, -1.2), (back, back + 0.05), (FLOOR + 0.95, FLOOR + 2.1))
    for low, high, across in ((1.05, 1.075, (-1.95, -1.2)), (2.045, 2.07, (-1.95, -1.2)), (1.05, 2.07, (-1.92, -1.895)), (1.05, 2.07, (-1.255, -1.23))):
        block("poster_frame", across, (back + 0.05, back + 0.065), (FLOOR + low, FLOOR + high))
    block("poster_blank", (-1.89, -1.26), (back + 0.05, back + 0.055), (FLOOR + 1.08, FLOOR + 2.04))
    block("sign_face", (-0.35, 0.8), (back, back + 0.03), (FLOOR + 2.0, FLOOR + 2.24))
    fittings(structure, back, block, mirror)
    return structure.assembly()


def fittings(structure, back, block, mirror):
    """Loudspeaker, light and cable under the ceiling, litter bin and kerb of the way in."""
    front = HALF_DEPTH - THICKNESS
    block("speaker_box", (1.55, 1.85), (front - 0.2, front - 0.02), (FLOOR + 2.3, FLOOR + 2.52))
    centre = (mirror * 1.7, front - 0.2, FLOOR + 2.41)
    structure.add("loudspeaker_mesh", dome(centre, (0, -1, 0), 0.08, 0.02, 16, 2))
    ceiling = EAVE - 0.06
    block("lamp_housing", (-0.5, 0.5), (-0.06, 0.06), (ceiling - 0.05, ceiling))
    structure.add("lamp_glass", round_bar((mirror * -0.47, 0, ceiling - 0.06), (mirror * 0.47, 0, ceiling - 0.06), 0.035, 12))
    cable = [(0.5, 0, ceiling - 0.02), (1.7, 0, ceiling - 0.02), (1.7, front - 0.1, ceiling - 0.02), (1.7, front - 0.1, FLOOR + 2.5)]
    structure.add("lamp_housing", pipe([(mirror * x, b, height) for x, b, height in cable], 0.01, 6))
    block("concrete", (ENTRY + 0.02, HALF_LENGTH - PILLAR - 0.02), (HALF_DEPTH - 0.04, HALF_DEPTH + 0.35), (FOOT, FLOOR - 0.03))


def roof(structure, level):
    """Canal tiles: overlapping rows of half-round tiles on a sloping bed."""
    top = RIDGE - 0.02
    bed = [(-ROOF_HALF_DEPTH, EAVE), (0, top), (ROOF_HALF_DEPTH, EAVE), (ROOF_HALF_DEPTH, EAVE + 0.05), (0, top + 0.05), (-ROOF_HALF_DEPTH, EAVE + 0.05)]
    if level == 2:
        bed = [*bed[:3], (ROOF_HALF_DEPTH, EAVE + 0.12), (0, top + 0.13), (-ROOF_HALF_DEPTH, EAVE + 0.12)]
    structure.add(TILES, prism("x", bed, (-ROOF_HALF_LENGTH, ROOF_HALF_LENGTH)))
    if level == 2:
        return
    columns, rows = 22, 5 if level == 0 else 1
    pitch = 2 * ROOF_HALF_LENGTH / columns
    radius = pitch * 0.46
    slope = (top - EAVE) / ROOF_HALF_DEPTH
    fine = level == 0
    pieces = "clay_tile_pieces"
    for side in (-1, 1):
        foot = lambda b: EAVE + 0.04 + (ROOF_HALF_DEPTH - b) * slope
        for column in range(columns):
            x = -ROOF_HALF_LENGTH + pitch * (column + 0.5)
            for row in range(rows):
                far, near = (ROOF_HALF_DEPTH + 0.05) * (1 - row / rows), ROOF_HALF_DEPTH * (1 - (row + 1) / rows)
                lift = 0.045 if rows > 1 else 0
                # Hand-made tiles never line up exactly.
                slip = 0.012 * ((7 * column + 5 * row) % 5 - 2) if fine else 0
                ends = ((far + slip, foot(far) + lift, radius), (near - 0.03, foot(near) + 0.005, radius * 0.86))
                # The tiles were not fired alike.
                shade = ("", "_pale", "", "_dark", "")[(7 * column + 3 * row + column // 3) % 5] if fine else ""
                structure.add(pieces + shade, tile(x, side, ends, fine))
            if fine and column:
                gap = x - pitch / 2
                ends = ((ROOF_HALF_DEPTH + 0.09, foot(ROOF_HALF_DEPTH + 0.09) + 0.075, radius * 0.9), (0, foot(0) + 0.075, radius * 0.9))
                structure.add(pieces, tile(gap, side, ends, fine, hollow_up=True))
        if fine:
            # Two rows of small tiles set in mortar under the eaves.
            for index in range(2 * columns):
                x = -ROOF_HALF_LENGTH + pitch / 2 * (index + 0.5)
                for row, (reach, height) in enumerate(((ROOF_HALF_DEPTH - 0.02, EAVE + 0.005), (ROOF_HALF_DEPTH - 0.09, EAVE - 0.045))):
                    if abs(x) < ROOF_HALF_LENGTH - 0.1:
                        ends = ((reach, height - 0.045, pitch * 0.23), (reach - 0.2, height - 0.045, pitch * 0.23))
                        structure.add(pieces, tile(x + row * pitch / 4, side, ends, False))
            structure.add(WALL, box((-ROOF_HALF_LENGTH + 0.05, ROOF_HALF_LENGTH - 0.05), sorted((side * 1.55, side * 1.68)), (EAVE - 0.085, EAVE)))
    if fine:
        count = 13
        step = 2 * ROOF_HALF_LENGTH / count
        for index in range(count):
            start = -ROOF_HALF_LENGTH + step * index
            ring = lambda x, size: [(x, size * math.cos(angle), top + 0.05 + size * math.sin(angle)) for angle in (math.pi * k / 8 for k in range(9))]
            structure.add(pieces, loft([ring(start, 0.115), ring(start + step + 0.04, 0.135)]))
    else:
        ridge = [(radius * math.cos(math.radians(a)) * 1.2, top + 0.03 + 0.13 * math.sin(math.radians(a))) for a in (0, 45, 90, 135, 180)]
        structure.add(pieces, prism("x", ridge, (-ROOF_HALF_LENGTH, ROOF_HALF_LENGTH)))


def tile(x, side, ends, fine, hollow_up=False):
    """Half-round tile between two (b, h, radius) ends. With its thickness when `fine`."""
    steps, thickness = (7, 0.014) if fine else (4, 0)
    turn = -1 if hollow_up else 1

    def ring(b, height, radius):
        outer = [(x + radius * across, side * b, height + turn * radius * rise) for across, rise in arc((0, 0), 1, 0, 180, steps)]
        if not thickness:
            return outer
        inner = radius - thickness
        return outer + [(x + inner * across, side * b, height + turn * inner * rise) for across, rise in arc((0, 0), 1, 180, 0, steps)]

    return loft([ring(*end) for end in ends])


MODELS = {
    "vic_mireval_shelter": shelter,
    "vic_mireval_shelter_left": lambda level: shelter(level, -1),
}
