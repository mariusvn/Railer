"""Churches seen from far away: silhouette, heights and colours. Sources: REFERENCES.md.

`x` along the nave, from the tower to the choir, `b` to its right, `h` above the ground beside the tower.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import Structure, arc, box, polyhedron, prism, round_bar, swept, upright  # noqa: E402

STONE, PALE, TILES, OPENING, IRON = "weathered_stone", "limestone", "roof_tiles", "window_dark", "painted_steel_dark"


def battlements(structure, material, start, end, thickness, foot, height, merlon=1.0, gap=0.7):
    """Merlons on a wall between two points of its middle line, along x or b."""
    along = 0 if start[0] != end[0] else 1
    low, high = sorted((start[along], end[along]))
    count = max(1, round((high - low + gap) / (merlon + gap)))
    pitch = (high - low + gap) / count
    for index in range(count):
        span = (low + index * pitch, low + index * pitch + pitch - gap)
        across = (start[1 - along] - thickness / 2, start[1 - along] + thickness / 2)
        structure.add(material, box(*((span, across) if along == 0 else (across, span)), (foot, foot + height)), plain=True)


def gable(structure, x_range, b_range, eaves, ridge, ridge_b=None, wall=STONE):
    """Walls and a two-pitch roof whose ridge is along x."""
    (b0, b1), top = b_range, ridge_b if ridge_b is not None else sum(b_range) / 2
    left, right = eaves if isinstance(eaves, tuple) else (eaves, eaves)
    structure.add(wall, prism("x", [(b0, -1.5), (b1, -1.5), (b1, right), (top, ridge - 0.2), (b0, left)], x_range))
    for edge, height, side in ((b0, left, -1), (b1, right, 1)):
        slope = (ridge - height) / abs(edge - top)
        outline = [(top, ridge), (edge + side * 0.35, height - slope * 0.35), (edge + side * 0.35, height - slope * 0.35 + 0.2), (top, ridge + 0.2)]
        structure.add(TILES, prism("x", outline, (x_range[0] - 0.2, x_range[1] + 0.2)), plain=True)


def arched_opening(structure, axis, place, middle, width, foot, height, depth=0.08):
    """Dark opening with a round top, slightly in front of a wall square with `axis`."""
    steps = (8, 4, 2)[structure.level]
    outline = [(middle - width / 2, foot), (middle + width / 2, foot), *arc((middle, foot + height - width / 2), width / 2, 0, 180, steps)]
    structure.add(OPENING, prism(axis, outline, sorted((place, place + depth))), plain=True)


def frontignan_church(level):
    """Saint-Paul: square tower with battlements, turret and iron belfry, wide nave, tall block at the choir."""
    structure = Structure("frontignan_church", level)
    tower, top = ((-3.2, 5.0), (-3.3, 5.0)), 26.6
    structure.add(PALE, box(*tower, (-1.5, top)))
    if level < 2:
        for height in (15.6, 20.4, 24.9):
            structure.add(PALE, box(*(tuple(limit + side * 0.15 for limit, side in zip(limits, (-1, 1))) for limits in tower), (height, height + 0.25)))
        for foot, count, width in ((16.8, 2, 1.0), (21.4, 1, 1.2)):
            for index in range(count):
                shift = (index - (count - 1) / 2) * 1.9
                for place, depth in ((tower[0][0], -0.08), (tower[0][1], 0.08)):
                    arched_opening(structure, "x", place, 0.85 + shift, width, foot, 2.9, depth)
                for place, depth in ((tower[1][0], -0.08), (tower[1][1], 0.08)):
                    arched_opening(structure, "b", place, 0.9 + shift, width, foot, 2.9, depth)
    for b in (tower[1][0] + 0.25, tower[1][1] - 0.25):
        battlements(structure, PALE, (tower[0][0], b), (tower[0][1], b), 0.5, top, 1.3)
    for x in (tower[0][0] + 0.25, tower[0][1] - 0.25):
        battlements(structure, PALE, (x, tower[1][0]), (x, tower[1][1]), 0.5, top, 1.3)
    sides = (10, 8, 6)[level]
    structure.add(PALE, upright(3.6, -3.2, [(0, 1.45), (28.6, 1.45), (28.65, 1.6), (28.9, 1.6), (29.6, 1.1), (30.2, 0.2)], sides))
    if level < 2:
        for dx, db in ((-0.7, -0.7), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)):
            structure.add(IRON, round_bar((3.4 + dx, 3.6 + db, top), (3.4 + dx * 0.25, 3.6 + db * 0.25, 30.4), 0.05, 4), plain=True)
        structure.add(IRON, round_bar((3.4, 3.6, 30.2), (3.4, 3.6, 32.4), 0.05, 4), plain=True)
    gable(structure, (4.0, 37.0), (-5.0, 13.2), (10.9, 11.0), 15.6, 4.0)
    gable(structure, (28.5, 43.0), (-9.3, 6.6), (14.6, 14.6), 16.2, -1.5, PALE)
    structure.add(STONE, box((43.0, 49.5), (-9.0, 8.0), (-1.5, 8.4)))
    structure.add(TILES, box((42.8, 49.8), (-9.2, 8.2), (8.4, 8.7)), plain=True)
    structure.add(STONE, box((-4.6, 2.0), (6.0, 12.4), (-1.5, 7.3)))
    if level < 2:
        for x in (9, 14, 19, 24, 29):
            for b0, b1 in ((-6.2, -5.0), (13.2, 14.4)):
                structure.add(STONE, box((x - 0.6, x + 0.6), (b0, b1), (-1.5, 9.4)))
        for x in (11.5, 16.5, 21.5, 26.5):
            arched_opening(structure, "b", -5.0, x, 1.0, 4.0, 4.2, -0.08)
            arched_opening(structure, "b", 13.2, x, 1.0, 4.0, 4.2)
        for x in (32, 37):
            arched_opening(structure, "b", -9.3, x, 1.6, 5.0, 6.5, -0.08)
    return structure.assembly()


def vic_church(level):
    """Sainte-Léocadie: fortified nave between buttresses joined by arches, belfry at the west front."""
    structure = Structure("vic_church", level)
    walls, body = ((-1.6, 27.4), (-6.6, 4.8)), 14.2
    structure.add(STONE, box((walls[0][0] + 0.9, walls[0][1] - 0.9), (walls[1][0] + 0.9, walls[1][1] - 0.9), (-1.5, 13.4)))
    structure.add(TILES, prism("x", [(-5.6, 13.3), (3.8, 13.3), (-0.9, 14.7)], (0, 26.4)), plain=True)
    # Buttresses, and the wall they carry in front of the nave.
    places = [walls[0][0] + 0.6 + index * (walls[0][1] - walls[0][0] - 1.2) / 6 for index in range(7)]
    for b, outward in ((walls[1][0], -1), (walls[1][1], 1)):
        inner = sorted((b, b - outward * 1.0))
        for x in places:
            structure.add(STONE, box((x - 0.6, x + 0.6), inner, (-1.5, body)))
        for first, second in zip(places, places[1:]):
            span = (first + 0.6, second - 0.6)
            middle, radius = sum(span) / 2, (span[1] - span[0]) / 2
            steps = (10, 6, 3)[level]
            arch = [(middle + radius * math.cos(math.pi * step / steps), 9.6 + radius * math.sin(math.pi * step / steps)) for step in range(steps + 1)]
            structure.add(STONE, prism("b", [(span[0], body), *reversed(arch), (span[1], body)], inner))
        if level < 2:
            battlements(structure, STONE, (walls[0][0], b - outward * 0.35), (walls[0][1], b - outward * 0.35), 0.7, body, 0.9, 1.3, 0.8)
    for x in (walls[0][0] + 0.45, walls[0][1] - 0.45):
        structure.add(STONE, box((x - 0.45, x + 0.45), walls[1], (-1.5, body)))
        if level < 2:
            battlements(structure, STONE, (x, walls[1][0]), (x, walls[1][1]), 0.7, body, 0.9, 1.3, 0.8)
    # West front, with the clock turret and the bell wall behind it.
    front = -1.6
    structure.add(STONE, box((front - 1.7, front + 0.3), (0.6, 3.8), (-1.5, 17.4)))
    structure.add(PALE, prism("x", [(0.45, 17.4), (3.95, 17.4), (2.2, 18.3)], (front - 1.85, front + 0.45)))
    structure.add("clock_face", swept([(front - 1.72, 2.2 + 0.75 * math.cos(math.radians(step * 30)), 16.2 + 0.75 * math.sin(math.radians(step * 30))) for step in range(12)], (-0.05, 0, 0)), plain=True)
    for b0, b1, low, high in ((-3.4, -2.6, body, 19.4), (-0.2, 0.6, body, 19.4), (-3.4, 0.6, 18.6, 19.6)):
        structure.add(STONE, box((0.6, 1.7), (b0, b1), (low, high)))
    if level < 2:
        for dx in (-0.55, 0.55):
            for db in (-0.55, 0.55):
                structure.add(IRON, round_bar((front - 0.7 + dx, 2.2 + db, 17.6), (front - 0.7 + dx * 0.3, 2.2 + db * 0.3, 20.0), 0.04, 4), plain=True)
        structure.add(IRON, round_bar((front - 0.7, 2.2, 19.9), (front - 0.7, 2.2, 21.0), 0.04, 4), plain=True)
        arched_opening(structure, "x", front, -1.6, 1.7, 0.2, 4.4, -0.08)
        arched_opening(structure, "x", front, -1.6, 0.9, 8.6, 1.9, -0.08)
    choir = [(27.4, -5.4), (31.2, -4.6), (33.6, -1.0), (33.0, 2.0), (30.8, 3.8), (27.4, 4.2)]
    structure.add(STONE, swept([(*point, -1.5) for point in choir], (0, 0, 7.6)))
    middle = (28.0, -0.6, 7.2)
    rim = [(*point, 6.1) for point in choir]
    structure.add(TILES, polyhedron([rim, *[[first, second, middle] for first, second in zip(rim, rim[1:] + rim[:1])]]), plain=True)
    return structure.assembly()


MODELS = {"frontignan_church": frontignan_church, "vic_church": vic_church}
