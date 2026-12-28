"""Buildings and shelters of the small stations around Montpellier: Baillargues, Saint-Aunès, Villeneuve-lès-Maguelone.
Sources: REFERENCES.md.

Every model stands on the ground, `h` 0, and its front looks at the track, towards positive `b`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import (  # noqa: E402
    APPEARANCES, ARRISES, Structure, box, pipe, prism, round_bar, tile_ends, tile_row, turned,
)

APPEARANCES.update({
    "render_beige": ("#D9C3A6", 0.0, 0.92),
    "white_limestone": ("#DEDAD0", 0.0, 0.9),
    "carved_white_limestone": ("#DEDAD0", 0.0, 0.9),
    "rubble_stone": ("#B5A88F", 0.0, 0.95),
    "brick": ("#A5553C", 0.0, 0.9),
    "clay_tiles": ("#9A6248", 0.0, 0.9),
    "clay_tile_pieces": ("#9A6248", 0.0, 0.9),
    "blind_door": ("#CFC4AE", 0.0, 0.8),
    "window_bars_red": ("#6E2F28", 0.1, 0.6),
    "shelter_metal": ("#B9BAB5", 0.2, 0.5),
    "shelter_soffit": ("#7A6152", 0.0, 0.8),
    "furniture_dark": ("#33383B", 0.2, 0.55),
    "sign_face_dark": ("#22272C", 0.0, 0.4),
    "wall_render_ochre": ("#C9AF87", 0.0, 0.95),
    "wall_render_white": ("#E4E0D6", 0.0, 0.92),
})  # fmt: skip
ARRISES.update({"white_limestone": 0.012, "wall_render_ochre": 0.03, "wall_render_white": 0.02, "brick": 0.01})


def baillargues_shelter(level):
    """Long metal shelter: a wall of posts and panels at the back, one closed end, and a roof held in front."""
    structure = Structure("baillargues_shelter", level)
    left, right, back, front = -6.65, 6.65, -1.75, 1.85
    metal = "shelter_metal"
    slope = lambda b: 3.85 + (b - back) * 0.11
    # Base down to the ground, which falls away behind the left platform. Just under the paving, to stay out of it.
    structure.add("concrete", box((left - 0.1, right + 0.1), (back - 0.25, front), (-3.0, -0.015)))
    structure.add(metal, prism("x", [(back - 0.1, slope(back)), (front, slope(front)), (front, slope(front) + 0.3), (back - 0.1, slope(back) + 0.42)], (left, right)))
    structure.add("shelter_soffit", prism("x", [(back, slope(back) - 0.02), (front - 0.08, slope(front) - 0.02), (front - 0.08, slope(front) + 0.02), (back, slope(back) + 0.02)], (left + 0.08, right - 0.08)))
    structure.add(metal, prism("x", [(back, 0), (0.55, 0), (0.55, slope(0.55)), (back, slope(back))], (left, left + 0.16)))
    if level == 2:
        structure.add("glass", box((left, right), (back, back + 0.03), (0.1, 3.8)))
        return structure
    bays = 9
    for index in range(bays + 1):
        x = left + 0.1 + index * (right - left - 0.2) / bays
        structure.add(metal, box((x - 0.05, x + 0.05), (back, back + 0.16), (0, 3.86)))
    for height in (0.12, 1.35, 2.6, 3.78):
        structure.add(metal, box((left, right), (back + 0.02, back + 0.1), (height - 0.035, height + 0.035)))
    third = left + 0.1 + 2 * (right - left - 0.2) / bays
    structure.add("steel_mesh", box((left + 0.1, third), (back + 0.05, back + 0.06), (0.15, 3.75)))
    structure.add("glass", box((third, right - 0.1), (back + 0.05, back + 0.065), (0.15, 3.75)), plain=True)
    # Benches along the back, and the hanging screen.
    for centre in (-2.6, 1.4):
        structure.add("furniture_dark", box((centre - 1.0, centre + 1.0), (back + 0.35, back + 0.8), (0.42, 0.47)), box((centre - 1.0, centre + 1.0), (back + 0.3, back + 0.35), (0.5, 0.9)))
        for x in (centre - 0.8, centre + 0.8):
            structure.add("furniture_dark", box((x - 0.04, x + 0.04), (back + 0.35, back + 0.75), (0, 0.42)))
    structure.add("sign_face_dark", box((-1.75, -0.55), (-0.1, 0.1), (2.55, 3.1)))
    structure.add(metal, round_bar((-1.15, 0, 3.1), (-1.15, 0, 4.05), 0.03, 10))
    if level == 0:
        # Joints of the clad roof edge and of the end wall.
        for index in range(1, 6):
            x = left + index * (right - left) / 6
            structure.add("furniture_dark", box((x - 0.006, x + 0.006), (front - 0.001, front + 0.003), (slope(front) + 0.01, slope(front) + 0.29)), plain=True)
        for height in (1.3, 2.6):
            structure.add("furniture_dark", box((left - 0.003, left + 0.001), (back, 0.55), (height - 0.006, height + 0.006)), plain=True)
        structure.add("zinc", pipe([(right - 0.15, back - 0.12, 3.95), (right - 0.15, back - 0.12, 0.0)], 0.045, 10))
    return structure


def saint_aunes_shelter(level):
    """Small box of perforated metal in a frame of square tubes."""
    structure = Structure("saint_aunes_shelter", level)
    left, right, back, front, top = -1.95, 1.95, -0.85, 0.85, 2.3
    metal = "galvanised_steel"
    structure.add(metal, prism("x", [(back - 0.1, top + 0.06), (front + 0.15, top - 0.04), (front + 0.15, top + 0.02), (back - 0.1, top + 0.12)], (left - 0.08, right + 0.08)))
    structure.add("steel_mesh", box((left, right), (back, back + 0.01), (0.08, top)), box((left, left + 0.01), (back, front), (0.08, top)), box((right - 0.01, right), (back, front), (0.08, top)))
    if level == 2:
        return structure
    for x in (left, right):
        for b in (back, front):
            structure.add(metal, box((x - 0.035, x + 0.035), (b - 0.035, b + 0.035), (0, top)))
        for height in (0.1, 0.65, 1.2, 1.75):
            structure.add(metal, box((x - 0.02, x + 0.02), (back, front), (height - 0.02, height + 0.02)))
    for height in (0.1, 0.65, 1.2, 1.75, top - 0.05):
        structure.add(metal, box((left, right), (back - 0.02, back + 0.02), (height - 0.02, height + 0.02)))
    structure.add(metal, box((-0.03, 0.03), (back - 0.03, back + 0.03), (0, top)))
    structure.add("sign_face_dark", box((0.4, 1.25), (back + 0.03, back + 0.09), (0.75, 1.75)))
    structure.add("furniture_dark", box((-1.5, 0.1), (back + 0.2, back + 0.6), (0.43, 0.48)))
    return structure


def saint_aunes_wall(level):
    """Wall under the road along the end of the right platform, with sloping buttresses, and steps up to the road."""
    structure = Structure("saint_aunes_wall", level)
    left, right, top, road = -9.5, 9.5, 2.1, 1.5
    structure.add("wall_render_ochre", prism("x", [(-1.0, -0.6), (0.3, -0.6), (-0.3, top), (-0.75, top), (-0.75, road - 0.1), (-1.0, road - 0.1)], (left, right)))
    structure.add("rubble_stone", box((left - 0.05, right + 0.05), (-0.85, -0.2), (top, top + 0.16)))
    for index in range(10 if level < 2 else 0):
        x = left + 1.0 + index * (right - left - 2.0) / 9
        structure.add("wall_render_white", prism("x", [(-0.5, -0.6), (0.75, -0.6), (0.62, 0), (-0.15, top - 0.3), (-0.5, top - 0.3)], (x - 0.2, x + 0.2)))
    # Steps at the end towards Sète, between two low walls.
    foot, head = -0.4, -3.2
    for x in (left - 0.35, left - 3.2):
        structure.add("wall_render_white", prism("x", [(head, -0.6), (foot + 0.4, -0.6), (foot + 0.4, 0.8), (head, road + 0.8)], (x, x + 0.35)))
    steps = 9 if level == 0 else 4
    outline = [(head - 0.4, -0.6), (foot, -0.6)]
    for index in range(steps):
        outline += [(foot + (head - foot) * index / steps, (index + 1) * road / steps), (foot + (head - foot) * (index + 1) / steps, (index + 1) * road / steps)]
    outline.append((head - 0.4, road))
    structure.add("rubble_stone", prism("x", outline, (left - 2.85, left - 0.35)), plain=True)
    return structure


HALF_LENGTH, HALF_DEPTH = 6.2, 4.25
EAVE, RIDGE = 7.55, 8.95
OPENINGS = (-4.0, 0.0, 4.0)


def framed_opening(structure, x, plane, side, low, high, half, material, level):
    faces = lambda near, far: sorted((plane + side * near, plane + side * far))
    if level == 2:
        structure.add(material, box((x - half, x + half), faces(0, 0.02), (low, high)))
        return
    outline = [(x - half - 0.24, low - 0.18), (x + half + 0.24, low - 0.18), (x + half + 0.24, high + 0.26), (x - half - 0.24, high + 0.26)]
    hole = [(x - half, low), (x + half, low), (x + half, high), (x - half, high)]
    structure.add("carved_white_limestone", prism("b", outline, faces(-0.05, 0.07), [hole]))
    structure.add(material, box((x - half, x + half), faces(-0.05, 0.015), (low, high)))


def corners(structure, end, side, level):
    """Long and short blocks on a corner of the building."""
    blocks = 18 if level == 0 else 1
    height = 6.52 / blocks
    for index in range(blocks):
        along, across = (0.42, 0.42) if level else (0.42, 0.62) if index % 2 else (0.62, 0.42)
        heights = (0.1 + index * height + 0.008, 0.1 + (index + 1) * height - 0.008)
        structure.add("white_limestone", box(sorted((end * (HALF_LENGTH - along), end * (HALF_LENGTH + 0.05))), sorted((side * (HALF_DEPTH - across), side * (HALF_DEPTH + 0.05))), heights))


def villeneuve_station(level):
    """Closed station building: rendered walls, white corners, three bays on the track, brick chimneys."""
    structure = Structure("villeneuve_station", level)
    slope = (RIDGE - EAVE) / (HALF_DEPTH + 0.45)
    line = lambda b: RIDGE - 0.22 - abs(b) * slope
    structure.add("render_beige", prism("x", [(-HALF_DEPTH, -0.5), (HALF_DEPTH, -0.5), (HALF_DEPTH, line(HALF_DEPTH)), (0, line(0)), (-HALF_DEPTH, line(HALF_DEPTH))], (-HALF_LENGTH, HALF_LENGTH)))
    for side in (-1, 1):
        eave, plane = side * (HALF_DEPTH + 0.45), side * HALF_DEPTH
        structure.add("clay_tiles", prism("x", [(0, RIDGE), (eave, EAVE), (eave, EAVE - 0.13), (0, RIDGE - 0.15)], (-HALF_LENGTH - 0.4, HALF_LENGTH + 0.4)))
        # Upper windows with their red bars, blind doors under them.
        for x in OPENINGS:
            framed_opening(structure, x, plane, side, 4.65, 6.35, 0.5, "window_dark", level)
            framed_opening(structure, x, plane, side, 0.12, 2.75, 0.55, "blind_door", level)
            for index in range(5 if level == 0 else 0):
                place = x - 0.4 + index * 0.2
                structure.add("window_bars_red", round_bar((place, plane + side * 0.05, 4.65), (place, plane + side * 0.05, 6.35), 0.014, 5))
            for height in (4.95, 5.5, 6.05) if level == 0 else ():
                structure.add("window_bars_red", box((x - 0.5, x + 0.5), sorted((plane + side * 0.03, plane + side * 0.05)), (height - 0.012, height + 0.012)), plain=True)
        structure.add("carved_white_limestone", box((-HALF_LENGTH - 0.1, HALF_LENGTH + 0.1), sorted((side * (HALF_DEPTH - 0.1), side * (HALF_DEPTH + 0.16))), (line(HALF_DEPTH) - 0.32, line(HALF_DEPTH) - 0.04)))
    for end in (-1, 1):
        plane = end * HALF_LENGTH
        faces = lambda near, far: sorted((plane + end * near, plane + end * far))
        structure.add("carved_white_limestone", box(faces(-0.1, 0.06), (-HALF_DEPTH, HALF_DEPTH), (6.62, 6.92)))
        for side in (-1, 1):
            far = HALF_DEPTH + 0.3
            rake = [(0, line(0) + 0.02), (side * far, line(far) + 0.02), (side * far, line(far) - 0.24), (0, line(0) - 0.24)]
            structure.add("carved_white_limestone", prism("x", rake, faces(-0.1, 0.16)))
            for index in range(16 if level == 0 else 0):
                b = side * (0.2 + index * 0.27)
                structure.add("carved_white_limestone", box(faces(0.16, 0.28), (b - 0.07, b + 0.07), (line(b) - 0.16, line(b))), plain=True)
            corners(structure, end, side, level)
        structure.add("window_dark", box(faces(0, 0.02), (-0.22, 0.22), (5.2, 6.1)) if end > 0 else box(faces(0, 0.02), (1.6, 2.7), (0.1, 2.5)))
    structure.add("rubble_stone", box((-HALF_LENGTH - 0.05, HALF_LENGTH + 0.05), (-HALF_DEPTH - 0.05, HALF_DEPTH + 0.05), (-0.5, 0.1)))
    for x, half, top in ((5.2, 0.62, 10.35), (-0.4, 0.42, 9.95), (-4.9, 0.45, 9.9)):
        structure.add("brick", box((x - half, x + half), (-0.35, 0.35), (RIDGE - 0.6, top)))
        if level < 2:
            structure.add("brick", box((x - half - 0.07, x + half + 0.07), (-0.42, 0.42), (top - 0.22, top - 0.08)))
    if level == 0:
        structure.add("ridge_tiles", *tile_row((-HALF_LENGTH - 0.4, 0, RIDGE - 0.02), (HALF_LENGTH + 0.4, 0, RIDGE - 0.02), 0.13, 8))
        for side in (-1, 1):
            structure.add("clay_tile_pieces", *tile_ends((-HALF_LENGTH - 0.4, HALF_LENGTH + 0.4), (side * (HALF_DEPTH + 0.5), EAVE - 0.03), slope, side))
            for x in (-HALF_LENGTH + 0.75, HALF_LENGTH - 0.75):
                structure.add("zinc", pipe([(x, side * (HALF_DEPTH + 0.4), EAVE - 0.15), (x, side * (HALF_DEPTH + 0.1), 7.0), (x, side * (HALF_DEPTH + 0.1), 0.1)], 0.05, 10))
        structure.add("galvanised_steel", turned((-0.4, 0.1, 9.95), (-0.4, 0.1, 10.9), [(0, 0.08), (0.8, 0.08), (0.82, 0.13), (1, 0.1)], 10))
    return structure


MODELS = {
    "baillargues_shelter": baillargues_shelter,
    "saint_aunes_shelter": saint_aunes_shelter,
    "saint_aunes_wall": saint_aunes_wall,
    "villeneuve_station": villeneuve_station,
}
