"""Cathedral Saint-Nazaire of Béziers with its cloister and the former bishops' palace. Sources: REFERENCES.md.

`x` along the nave, from the west front to the apse, `b` towards the river and the railway, `h` 0 on the square.
Seen from 500 m, always from the south: this side has the detail, the north side is simpler.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station")]
from structure_document import publish  # noqa: E402
from structure_shapes import APPEARANCES, ARRISES, Structure, arc, beam, box, polyhedron, prism, round_bar, swept, upright  # noqa: E402

APPEARANCES.update({
    "cathedral_stone": ("#BBA680", 0.0, 0.93),
    "cathedral_carved_stone": ("#C6B38E", 0.0, 0.92),
    "cathedral_roof_stone": ("#A89C86", 0.0, 0.95),
    "palace_render": ("#CDBB98", 0.0, 0.92),
    "clay_tiles": ("#B06A4A", 0.0, 0.9),
})  # fmt: skip
ARRISES.update({"cathedral_stone": 0.03})
STONE, CARVED, ROOF, DARK = "cathedral_stone", "cathedral_carved_stone", "cathedral_roof_stone", "window_dark"
GROUND, RIVER_GROUND = -2.5, -14.0


def pointed(centre, half, sill, crown, steps):
    """Outline of a pointed opening whose sides are arcs of 1.25 times its width."""
    size = half * 2.5
    rise = math.sqrt(size**2 - (size - half) ** 2)
    spring = crown - rise
    angle = math.degrees(math.acos((size - half) / size))
    right = arc((centre + half - size, spring), size, 0, angle, steps)
    left = [(2 * centre - x, h) for x, h in reversed(right[:-1])]
    return [(centre - half, sill), (centre + half, sill), *right, *left]


def opening(structure, axis, face, outwards, centre, half, sill, crown, frame=0.3, is_pointed=True, mullions=0):
    """Dark opening in a carved frame. `axis` is square with the wall."""
    level = structure.level
    steps = (7, 3, 1)[level]
    shape = lambda grow: pointed(centre, half + grow, sill - grow * 0.4, crown + grow * 1.2, steps) if is_pointed else [(centre - half - grow, sill - grow * 0.4), (centre + half + grow, sill - grow * 0.4), *arc((centre, crown - half), half + grow, 0, 180, steps * 2)]
    depth = lambda proud: sorted((face - outwards * 0.05, face + outwards * proud))
    if level < 2:
        structure.add(CARVED, prism(axis, shape(frame), depth(0.12)), plain=True)
    structure.add(DARK, prism(axis, shape(0), depth(0.16)), plain=True)
    if level == 0 and mullions:
        for index in range(1, mullions + 1):
            place = centre - half + 2 * half * index / (mullions + 1)
            ranges = {"b": ((place - 0.07, place + 0.07), depth(0.24)), "x": (depth(0.24), (place - 0.07, place + 0.07))}[axis]
            structure.add(CARVED, box(*ranges, (sill, crown - half * 0.9)), plain=True)
        for shift in (-0.45, 0.45):
            ring = arc((centre + shift * half, crown - half * 0.95), half * 0.42, 0, 324, 9)
            inner = arc((centre + shift * half, crown - half * 0.95), half * 0.28, 0, 324, 9)
            structure.add(CARVED, prism(axis, ring, depth(0.24), [inner]), plain=True)


def battlements(structure, x_range, b_range, foot, height=1.15, merlon=1.0, gap=0.75, wall=0.45, sides="nsew"):
    """Parapet with merlons around a rectangle."""
    (x0, x1), (b0, b1) = x_range, b_range
    runs = {"n": ((x0, x1), (b0, b0 + wall), 0), "s": ((x0, x1), (b1 - wall, b1), 0), "w": ((x0, x0 + wall), (b0, b1), 1), "e": ((x1 - wall, x1), (b0, b1), 1)}
    for side in sides:
        xs, bs, along = runs[side]
        structure.add(STONE, box(xs, bs, (foot, foot + 0.6)), plain=True)
        if structure.level == 2 or not height:
            continue
        low, high = (xs, bs)[along]
        count = max(2, round((high - low + gap) / (merlon + gap)))
        pitch = (high - low + gap) / count
        for index in range(count):
            span = (low + pitch * index, low + pitch * (index + 1) - gap)
            structure.add(STONE, box(span if along == 0 else xs, span if along else bs, (foot + 0.6, foot + 0.6 + height)), plain=True)


def tower_block(structure, x_range, b_range, foot, top, bands=()):
    structure.add(STONE, box(x_range, b_range, (foot, top)))
    if structure.level < 2:
        for height in bands:
            grown = lambda limits: (limits[0] - 0.18, limits[1] + 0.18)
            structure.add(CARVED, box(grown(x_range), grown(b_range), (height, height + 0.32)), plain=True)


def buttress(structure, x, b_wall, b_out, top, half=0.65, pinnacle=0.0):
    out = 1 if b_out > b_wall else -1
    reach = abs(b_out - b_wall)
    outline = [(b_wall, GROUND), (b_out, GROUND), (b_out, top * 0.45), (b_out - out * reach * 0.25, top * 0.5), (b_out - out * reach * 0.25, top * 0.82), (b_wall, top)]
    structure.add(STONE, prism("x", outline, (x - half, x + half)), plain=True)
    if pinnacle and structure.level < 2:
        middle = b_out - out * reach * 0.6
        structure.add(CARVED, box((x - 0.45, x + 0.45), (middle - 0.45, middle + 0.45), (top * 0.8, top * 0.8 + pinnacle * 0.5)), upright(x, middle, [(top * 0.8 + pinnacle * 0.5, 0.62), (top * 0.8 + pinnacle, 0.05)], 4), plain=True)


def west_front(structure):
    level = structure.level
    face = -29.3
    # Two uneven towers and the wall with the great rose between them.
    tower_block(structure, (face - 0.3, -23.0), (4.6, 12.6), GROUND, 36.2, (13.5, 21.5, 29.5))
    tower_block(structure, (face + 1.8, -22.4), (-12.6, -4.6), GROUND, 36.0, (13.5, 21.5, 29.5))
    battlements(structure, (face - 0.5, -26.6), (8.6, 12.8), 36.2, 1.2)
    structure.add(STONE, box((-26.9, -23.0), (4.6, 8.8), (36.2, 38.9)))
    structure.add(STONE, box((face + 1.8, -22.4), (-12.6, -8.4), (36.0, 38.0)))
    battlements(structure, (face + 1.6, -22.2), (-8.6, -4.4), 36.0, 1.2)
    structure.add(STONE, box((face + 1.4, -24.0), (-4.7, 4.7), (GROUND, 28.6)))
    battlements(structure, (face + 1.2, -24.6), (-4.7, 4.7), 28.6, 1.3, sides="we")
    wall = face + 1.4
    if level < 2:
        # Relieving arch, rose, carved gable and portal.
        steps = 14 if level == 0 else 6
        ring = arc((0, 22.6), 4.4, 12, 168, steps)
        inner = arc((0, 22.6), 3.9, 168, 12, steps)
        structure.add(CARVED, prism("x", ring + inner, (wall - 0.45, wall)), plain=True)
        sides = 28 if level == 0 else 14
        circle = lambda size: arc((0, 20.4), size, 0, 360 * (1 - 1 / sides), sides - 1)
        structure.add(CARVED, prism("x", circle(3.7), (wall - 0.25, wall), [circle(3.25)]), plain=True)
        structure.add(DARK, prism("x", circle(3.25), (wall - 0.06, wall)), plain=True)
        for index in range(12 if level == 0 else 0):
            angle = math.pi * index / 6
            reach = lambda size: (wall - 0.13, size * math.cos(angle), 20.4 + size * math.sin(angle))
            structure.add(CARVED, round_bar(reach(0.5), reach(3.3), 0.09, 5))
        structure.add(CARVED, prism("x", circle(0.6), (wall - 0.22, wall)), plain=True)
        structure.add(CARVED, prism("x", [(-3.2, 7.0), (3.2, 7.0), (0, 14.3)], (wall - 0.35, wall), [[(-2.4, 7.4), (2.4, 7.4), (0, 12.9)]]), plain=True)
        structure.add(CARVED, box((wall - 0.4, wall), (-3.6, 3.6), (14.6, 15.4)), plain=True)
        for tower_b, tower_x in ((8.6, face - 0.3), (-8.6, face + 1.8)):
            for height in (6.0, 11.0, 17.5, 24.0, 31.0):
                structure.add(DARK, box((tower_x - 0.03, tower_x + 0.1), (tower_b - 0.3, tower_b + 0.3), (height, height + 1.4)), plain=True)
                if level == 0:
                    structure.add(DARK, box((-27.6, -27.0), (12.55, 12.63), (height, height + 1.4)), plain=True)
    opening(structure, "x", wall, -1, 0, 2.0, -0.2, 7.4, 0.8)


def nave(structure):
    level = structure.level
    # Fortified western bays, then the taller-windowed eastern bays, under flat stone roofs.
    structure.add(STONE, box((-24.0, -7.0), (-9.0, 9.0), (GROUND, 26.8)))
    structure.add(ROOF, box((-24.0, -7.3), (-8.4, 8.4), (26.8, 27.2)), plain=True)
    structure.add(STONE, box((-7.0, 14.5), (-7.4, 9.4), (GROUND, 24.6)))
    structure.add(ROOF, prism("x", [(-7.0, 24.6), (9.0, 24.6), (1.0, 26.2)], (-7.0, 14.5)), plain=True)
    battlements(structure, (-24.0, -7.0), (-9.0, 9.0), 26.8, 1.1, sides="ns")
    for x, b, top in ((-8.0, 9.3, 33.2), (-7.4, -7.4, 34.2), (-16.2, 11.6, 27.6), (-16.0, -11.0, 27.4)):
        size = 1.75 if top > 30 else 1.2
        structure.add(STONE, upright(x, b, [(GROUND, size), (top - 1.6, size), (top - 1.5, size + 0.25), (top - 0.7, size + 0.25), (top - 0.6, size), (top, size * 0.98)], (10, 8, 6)[level]))
        if level == 0:
            for step in range(8):
                angle = math.pi * step / 4
                place = (x + (size + 0.1) * math.cos(angle), b + (size + 0.1) * math.sin(angle))
                structure.add(STONE, box((place[0] - 0.28, place[0] + 0.28), (place[1] - 0.28, place[1] + 0.28), (top - 0.3, top + 0.8)), plain=True)
    # Choir and apse: a half octagon with tall windows between buttresses, and a pierced parapet.
    apse = [(14.0, -6.8), (22.5, -6.4), (27.6, -2.6), (29.6, 2.4), (28.2, 7.6), (23.6, 10.8), (14.0, 11.0)]
    structure.add(STONE, swept([(*point, GROUND) for point in apse], (0, 0, 20.6 - GROUND)))
    peak = (18.5, 2.0, 23.4)
    rim = [(*point, 20.6) for point in apse]
    structure.add(ROOF, polyhedron([rim, *[[first, second, peak] for first, second in zip(rim, rim[1:] + rim[:1])]]), plain=True)
    for (x0, b0), (x1, b1) in zip(apse, apse[1:]):
        length = math.dist((x0, b0), (x1, b1))
        outward = ((b1 - b0) / length, -(x1 - x0) / length)
        corner = (x1, b1)
        structure.add(CARVED, beam((x0, b0, 21.4), (x1, b1, 21.4), 0.35, 1.5), plain=True)
        if level == 2:
            continue
        middle = ((x0 + x1) / 2, (b0 + b1) / 2)
        half = min(1.35, length * 0.27)
        outline = pointed(0, half, 7.0, 18.6, 5 if level == 0 else 2)
        along = ((x1 - x0) / length, (b1 - b0) / length)
        lift = lambda points, out: [(middle[0] + along[0] * a + outward[0] * out, middle[1] + along[1] * a + outward[1] * out, h) for a, h in points]
        structure.add(DARK, swept(lift(outline, -0.05), (outward[0] * 0.13, outward[1] * 0.13, 0)), plain=True)
        for shift in (-0.33, 0.33) if level == 0 else ():
            structure.add(CARVED, swept(lift([(shift * half - 0.07, 7.0), (shift * half + 0.07, 7.0), (shift * half + 0.07, 17.0), (shift * half - 0.07, 17.0)], 0), (outward[0] * 0.16, outward[1] * 0.16, 0)), plain=True)
        if corner != apse[-1]:
            away = math.atan2(corner[1] - 2.0, corner[0] - 18.5)
            tip = (corner[0] + 3.2 * math.cos(away), corner[1] + 3.2 * math.sin(away))
            for reach, top in ((1.0, 13.0), (0.6, 19.0)):
                end = (corner[0] + (tip[0] - corner[0]) * reach, corner[1] + (tip[1] - corner[1]) * reach)
                structure.add(STONE, beam((*corner, (GROUND + top) / 2), (*end, (GROUND + top) / 2), 1.1, top - GROUND), plain=True)
            place = (corner[0] + (tip[0] - corner[0]) * 0.35, corner[1] + (tip[1] - corner[1]) * 0.35)
            structure.add(CARVED, upright(*place, [(18.8, 0.6), (21.6, 0.6), (21.7, 0.75), (24.4, 0.06)], 4), plain=True)
    # Windows of the nave towards the south, above the chapels.
    for x in (-20.0, -12.0):
        opening(structure, "b", 9.0, 1, x, 1.0, 18.4, 25.2, 0.3)
    for x in (-2.0, 5.2, 11.4):
        opening(structure, "b", 9.4, 1, x, 1.25, 20.6 if x < 5 else 14.5, 23.8, 0.3, mullions=1)


def bell_tower(structure):
    """Square tower north of the choir: plain shaft, blind arcades, belfry with twin openings, iron cage."""
    level = structure.level
    xs, bs = (4.6, 18.4), (-18.2, -6.2)
    tower_block(structure, xs, bs, GROUND, 45.6, (12.0, 24.0, 33.6, 44.4))
    battlements(structure, (xs[0] - 0.1, xs[1] + 0.1), (bs[0] - 0.1, bs[1] + 0.1), 45.6, 0.0 if level else 0.35, 0.7, 0.35)
    structure.add(STONE, upright(xs[1] - 1.4, bs[1] - 1.0, [(38.2, 0.3), (40, 1.5), (49.2, 1.5), (49.3, 1.7), (50.0, 1.7), (50.1, 1.4)], (10, 8, 6)[level]))
    middle_x, middle_b = sum(xs) / 2, sum(bs) / 2
    for axis, face, out, centre in (("b", bs[1], 1, middle_x), ("b", bs[0], -1, middle_x), ("x", xs[0], -1, middle_b), ("x", xs[1], 1, middle_b)):
        for shift in (-2.3, 2.3):
            opening(structure, axis, face, out, centre + shift, 1.35, 36.2, 43.2, 0.35, is_pointed=False)
        opening(structure, axis, face, out, centre, 0.7, 14.5, 20.5, 0.25)
        if level == 0:
            # Blind arcade under the belfry, and the louvres of the bells.
            for index in range(11):
                place = centre + (index - 5) * 1.12
                ranges = lambda a, b: {"b": ((a, b), sorted((face, face + out * 0.16))), "x": (sorted((face, face + out * 0.16)), (a, b))}[axis]
                structure.add(CARVED, box(*ranges(place - 0.13, place + 0.13), (27.0, 33.6)), plain=True)
            for shift in (-2.3, 2.3):
                for row in range(7):
                    low = 36.6 + row * 0.75
                    depth = sorted((face + out * 0.1, face + out * 0.26))
                    span = (centre + shift - 1.3, centre + shift + 1.3)
                    structure.add("timber", box(*((span, depth) if axis == "b" else (depth, span)), (low, low + 0.14)), plain=True)
    if level < 2:
        posts = [(middle_x + 1.7 * math.cos(math.pi * step / 2 + 0.785), middle_b + 1.7 * math.sin(math.pi * step / 2 + 0.785)) for step in range(4)]
        for x, b in posts:
            structure.add("painted_steel_dark", round_bar((x, b, 45.6), (x, b, 49.4), 0.07, 5))
            structure.add("painted_steel_dark", round_bar((x, b, 49.4), (middle_x, middle_b, 52.0), 0.07, 5))
        for first, second in zip(posts, posts[1:] + posts[:1]):
            structure.add("painted_steel_dark", round_bar((*first, 49.4), (*second, 49.4), 0.06, 5))
        structure.add("painted_steel_dark", round_bar((middle_x, middle_b, 52.0), (middle_x, middle_b, 54.2), 0.05, 5))
        structure.add("bare_steel", upright(middle_x, middle_b, [(47.2, 0.75), (47.6, 0.6), (48.3, 0.42), (48.5, 0.15)], 10))


def chapels(structure):
    level = structure.level
    for xs, bs, top in (((-23.0, -10.4), (9.0, 21.6), 16.6), ((-9.8, 4.4), (9.4, 21.4), 18.8), ((-9.0, 4.6), (-19.4, -7.4), 19.6), ((-22.4, -9.2), (-18.8, -9.0), 4.8),
                        ((20.4, 34.6), (-18.0, -7.4), 8.3), ((18.0, 25.6), (-17.0, -6.6), 14.8)):  # fmt: skip
        structure.add(STONE, box(xs, bs, (GROUND, top)))
        structure.add(ROOF, box((xs[0] + 0.4, xs[1] - 0.4), (bs[0] + 0.4, bs[1] - 0.4), (top, top + 0.35)), plain=True)
        if level < 2:
            structure.add(CARVED, box((xs[0] - 0.2, xs[1] + 0.2), (bs[0] - 0.2, bs[1] + 0.2), (top - 0.45, top - 0.1)), plain=True)
    for x in (-22.0, -16.6, -11.4):
        buttress(structure, x, 21.6, 24.4, 15.6)
    for x in (-8.8, -2.6, 3.4):
        buttress(structure, x, 21.4, 23.8, 17.6, pinnacle=4.5)
    for x in (-19.4, -14.0):
        opening(structure, "b", 21.6, 1, x, 1.2, 8.6, 14.6, 0.3, mullions=1)
    for x in (-5.8, 0.4):
        opening(structure, "b", 21.4, 1, x, 1.3, 9.0, 16.2, 0.3, mullions=1)
    for x in (-5.6, 1.2):
        opening(structure, "b", -19.4, -1, x, 1.2, 6.0, 15.4, 0.3, mullions=1)


def hipped_block(structure, xs, bs, eave, ridge, foot, material="palace_render"):
    """Block with a hipped or gabled roof along its longer side."""
    structure.add(material, box(xs, bs, (foot, eave)), plain=True)
    (x0, x1), (b0, b1) = (xs[0] - 0.4, xs[1] + 0.4), (bs[0] - 0.4, bs[1] + 0.4)
    low = [(x0, b0, eave), (x1, b0, eave), (x1, b1, eave), (x0, b1, eave)]
    if x1 - x0 >= b1 - b0:
        run, middle = (b1 - b0) / 2, (b0 + b1) / 2
        first, last = (x0 + run, middle, ridge), (x1 - run - 0.01, middle, ridge)
        faces = [[low[0], low[1], last, first], [low[1], low[2], last], [low[2], low[3], first, last], [low[3], low[0], first], low]
    else:
        run, middle = (x1 - x0) / 2, (x0 + x1) / 2
        first, last = (middle, b0 + run, ridge), (middle, b1 - run - 0.01, ridge)
        faces = [[low[0], low[1], first], [low[1], low[2], last, first], [low[2], low[3], last], [low[3], low[0], first, last], low]
    structure.add("clay_tiles", polyhedron(faces), plain=True)


def cloister_and_palace(structure):
    level = structure.level
    # Galleries around the court, the south one over tall arches on the slope.
    outer, court = ((-28.0, 6.2), (24.4, 54.0)), ((-20.0, -1.6), (31.0, 47.2))
    for xs, bs in (((outer[0][0], outer[0][1]), (outer[1][0], court[1][0])), ((outer[0][0], outer[0][1]), (court[1][1], outer[1][1])),
                   ((outer[0][0], court[0][0]), court[1]), ((court[0][1], outer[0][1]), court[1])):  # fmt: skip
        structure.add(STONE, box(xs, bs, (RIVER_GROUND, 6.4)))
        structure.add(ROOF, box(xs, bs, (6.4, 6.75)), plain=True)
    structure.add(ROOF, box(court[0], court[1], (RIVER_GROUND, -1.9)), plain=True)
    for face, out, places in ((court[1][0], 1, (-17, -12.4, -7.8, -3.4)), (court[1][1], -1, (-17, -12.4, -7.8, -3.4))):
        for x in places:
            opening(structure, "b", face, out, x, 1.4, -1.6, 4.6, 0.3, mullions=1)
    face = outer[1][1]
    count = 7
    pitch = (outer[0][1] - outer[0][0]) / count
    for index in range(count + 1):
        x = outer[0][0] + pitch * index
        structure.add(STONE, prism("x", [(face, RIVER_GROUND), (face + 2.3, RIVER_GROUND), (face + 1.7, 1.0), (face, 4.6)], (max(outer[0][0], x - 0.75), min(outer[0][1], x + 0.75))), plain=True)
        if index < count:
            opening(structure, "b", face, 1, x + pitch / 2, 1.5, -8.6, 3.2, 0.35, is_pointed=False)
    # Palace: a wing along the cloister, the long front over the garden, the tower at its end.
    hipped_block(structure, (6.4, 15.6), (12.4, 46.6), 12.2, 13.9, RIVER_GROUND)
    hipped_block(structure, (6.4, 54.6), (33.0, 46.6), 12.4, 14.3, RIVER_GROUND)
    hipped_block(structure, (54.0, 66.2), (40.6, 53.2), 15.8, 17.6, RIVER_GROUND)
    hipped_block(structure, (20.0, 28.6), (13.4, 33.4), 6.0, 7.6, GROUND)
    if level == 2:
        return
    window = lambda xs, bs, heights: structure.add(DARK, box(xs, bs, heights), plain=True)
    for index in range(12):
        x = 9.4 + index * 3.85
        for low, high in ((-6.8, -4.6), (-1.8, 0.8), (3.0, 5.6), (8.2, 10.2)):
            if level == 0:
                structure.add(CARVED, box((x - 0.8, x + 0.8), (46.55, 46.68), (low - 0.25, high + 0.25)), plain=True)
            window((x - 0.52, x + 0.52), (46.5, 46.72), (low, high))
    for height in (-3.2, 1.8, 6.8) if level == 0 else ():
        structure.add(CARVED, box((6.3, 54.0), (46.5, 46.75), (height, height + 0.25)), plain=True)
    for x in (56.6, 60.1, 63.6):
        for low, high in ((-1.0, 1.6), (4.2, 6.8), (9.6, 12.2)):
            window((x - 0.55, x + 0.55), (53.1, 53.32), (low, high))
    for b in (43.5, 47.0, 50.5):
        for low, high in ((4.2, 6.8), (9.6, 12.2)):
            window((66.1, 66.32), (b - 0.55, b + 0.55), (low, high))
    # Terrace wall over the river side.
    structure.add(STONE, box((6.0, 54.0), (58.0, 59.2), (RIVER_GROUND - 4, -8.2)))


def beziers_cathedral(level):
    structure = Structure("beziers_cathedral", level)
    west_front(structure)
    nave(structure)
    bell_tower(structure)
    chapels(structure)
    cloister_and_palace(structure)
    return structure


MODELS = {"beziers_cathedral": beziers_cathedral}

if __name__ == "__main__":
    publish(MODELS)
