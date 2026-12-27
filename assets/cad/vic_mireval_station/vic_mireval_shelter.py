"""Platform shelter of Vic-Mireval, for each side of the line. Sources: REFERENCES.md.

`x` runs along the platform, `b` across it, positive towards the track, `h` from the top of the rail. Seen from the
track, `x` grows to the right. The shelter of the other platform is the same one mirrored.
"""

import math
import sys
from pathlib import Path

from cad import export, model

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, Structure, box, prism, round_bar, swept  # noqa: E402

RAW_EXPORTS = Path(__file__).resolve().parents[3] / "build/cad"
APPEARANCES.update({
    "render_off_white": ("#D8D0BE", 0.0, 0.92),
    "joint_shadow": ("#6E685E", 0.0, 0.95),
    "clay_tiles": ("#A67C5C", 0.0, 0.9),
    "sign_face": ("#1D2A44", 0.0, 0.5),
    "poster_frame": ("#3A2A2C", 0.0, 0.6),
    "poster_blank": ("#DAD9D3", 0.0, 0.6),
    "seat_beige": ("#CFC9B8", 0.0, 0.5),
})  # fmt: skip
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
    structure = Structure("vic_mireval_shelter" if mirror == 1 else "vic_mireval_shelter_left")
    span = lambda *x: sorted(mirror * value for value in x)
    block = lambda material, x, b, h: structure.add(material, box(span(*x), b, h))
    inside = HALF_LENGTH - PILLAR

    for side in (-1, 1):
        for front in (-1, 1):
            block(WALL, sorted((side * inside, side * HALF_LENGTH)), sorted((front * (HALF_DEPTH - PILLAR), front * HALF_DEPTH)), (FOOT, EAVE))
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

    for side in (-1, 1):
        for front in (-1, 1):
            for index in range(1, 9):
                height = FLOOR + 0.31 * index
                if height < LINTEL + 0.02:
                    block("joint_shadow", sorted((side * (inside - 0.003), side * (HALF_LENGTH + 0.003))),
                          sorted((front * (HALF_DEPTH - PILLAR - 0.003), front * (HALF_DEPTH + 0.003))), (height - 0.008, height + 0.008))  # fmt: skip
    coping = (LOW_WALL, LOW_WALL + 0.05)
    block(WALL, (-inside, ENTRY + 0.02), (HALF_DEPTH - THICKNESS - 0.02, HALF_DEPTH + 0.02), coping)
    for side in (-1, 1):
        block(WALL, sorted((side * (HALF_LENGTH - THICKNESS - 0.02), side * (HALF_LENGTH + 0.01))), middle, coping)
        lamp = [(mirror * side * (HALF_LENGTH + reach), 0, EAVE + height) for reach, height in ((0, 0.22), (0.3, 0.2), (0.24, 0.3), (0, 0.34))]
        structure.add("zinc", swept([(x, -0.09, height) for x, _, height in lamp], (0, 0.18, 0)))
    # Row of single seats, the poster and the direction sign, on the back wall.
    back = -HALF_DEPTH + THICKNESS
    structure.add("seat_beige", round_bar((mirror * -1.5, back + 0.32, FLOOR + 0.36), (mirror * 1.95, back + 0.32, FLOOR + 0.36), 0.03, 4))
    for index in range(6):
        x = -1.2 + 0.6 * index
        seat = [(back + 0.55, FLOOR + 0.40), (back + 0.58, FLOOR + 0.44), (back + 0.2, FLOOR + 0.46), (back + 0.1, FLOOR + 0.75), (back + 0.06, FLOOR + 0.75), (back + 0.15, FLOOR + 0.41)]
        structure.add("seat_beige", prism("x", seat, span(x - 0.21, x + 0.21)))
    for x in (-1.4, 1.85):
        block("seat_beige", (x - 0.025, x + 0.025), (back + 0.29, back + 0.35), (FLOOR, FLOOR + 0.36))
    block("poster_frame", (-1.95, -1.2), (back, back + 0.05), (FLOOR + 0.95, FLOOR + 2.1))
    block("poster_blank", (-1.89, -1.26), (back + 0.05, back + 0.055), (FLOOR + 1.08, FLOOR + 2.04))
    block("sign_face", (-0.35, 0.8), (back, back + 0.03), (FLOOR + 2.0, FLOOR + 2.24))
    return structure.assembly()


def roof(structure, level):
    """Canal tiles: overlapping rows of half-round tiles on a sloping bed."""
    top = RIDGE - 0.02
    bed = [(-ROOF_HALF_DEPTH, EAVE), (0, top), (ROOF_HALF_DEPTH, EAVE), (ROOF_HALF_DEPTH, EAVE + 0.05), (0, top + 0.05), (-ROOF_HALF_DEPTH, EAVE + 0.05)]
    if level == 2:
        bed = [*bed[:3], (ROOF_HALF_DEPTH, EAVE + 0.12), (0, top + 0.13), (-ROOF_HALF_DEPTH, EAVE + 0.12)]
    structure.add(TILES, prism("x", bed, (-ROOF_HALF_LENGTH, ROOF_HALF_LENGTH)))
    if level == 2:
        return
    columns, rows = 22, 4 if level == 0 else 1
    pitch = 2 * ROOF_HALF_LENGTH / columns
    radius = pitch * 0.46
    slope = (top - EAVE) / ROOF_HALF_DEPTH
    for side in (-1, 1):
        for column in range(columns):
            x = -ROOF_HALF_LENGTH + pitch * (column + 0.5)
            for row in range(rows):
                far, near = (ROOF_HALF_DEPTH + 0.03) * (1 - row / rows), ROOF_HALF_DEPTH * (1 - (row + 1) / rows)
                foot = lambda b: EAVE + 0.04 + (ROOF_HALF_DEPTH - b) * slope
                lift = 0.045 if rows > 1 else 0
                section = [(x + radius * math.cos(angle), side * far, foot(far) + lift + radius * math.sin(angle))
                           for angle in (math.radians(degrees) for degrees in (0, 60, 120, 180))]  # fmt: skip
                structure.add(TILES, swept(section, (0, side * (near - far), foot(near) - foot(far) - lift)))
    ridge = [(radius * math.cos(math.radians(a)) * 1.2, top + 0.03 + 0.13 * math.sin(math.radians(a))) for a in (0, 45, 90, 135, 180)]
    structure.add(TILES, prism("x", ridge, (-ROOF_HALF_LENGTH, ROOF_HALF_LENGTH)))
    if level == 0:
        # Double row of small tiles under the eaves.
        for side in (-1, 1):
            structure.add(TILES, box((-ROOF_HALF_LENGTH + 0.04, ROOF_HALF_LENGTH - 0.04), sorted((side * 1.6, side * 1.74)), (EAVE - 0.05, EAVE)))


@model
def vic_mireval_shelter():
    return shelter(0)


@model
def vic_mireval_shelter_lod1():
    return shelter(1)


@model
def vic_mireval_shelter_lod2():
    return shelter(2)


@model
def vic_mireval_shelter_left():
    return shelter(0, -1)


@model
def vic_mireval_shelter_left_lod1():
    return shelter(1, -1)


@model
def vic_mireval_shelter_left_lod2():
    return shelter(2, -1)


if __name__ == "__main__":
    for detail in (vic_mireval_shelter, vic_mireval_shelter_lod1, vic_mireval_shelter_lod2,
                   vic_mireval_shelter_left, vic_mireval_shelter_left_lod1, vic_mireval_shelter_left_lod2):  # fmt: skip
        export(detail(), RAW_EXPORTS / f"{detail.__name__}.glb")
