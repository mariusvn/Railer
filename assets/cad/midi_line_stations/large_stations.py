"""Passenger buildings of Agde, Béziers and Narbonne. Sources and confidence: REFERENCES.md.

`x` 0 in the middle of the central pavilion, `h` 0 on the platform. At Agde `b` 0 is under the ridge; at Béziers and
Narbonne it is the wall towards the tracks, which also carries the train shed. Tracks towards positive `b`.
"""

import math

from midi_shapes import Wall, chimney, downpipe, gutter, hip_roof, sign_board
from structure_document import publish
from structure_shapes import Structure, arc, beam, box, polyhedron, prism, round_bar, tile_row

STONE, CARVED = "pale_limestone", "carved_pale_limestone"
GROUND = -0.6


def rectangle(across, heights):
    return [(across[0], heights[0]), (across[1], heights[0]), (across[1], heights[1]), (across[0], heights[1])]


def core(structure, x_range, b_range, top):
    """Dark inside, seen through the glass."""
    structure.add("window_dark", box((x_range[0] + 0.45, x_range[1] - 0.45), (b_range[0] + 0.45, b_range[1] - 0.45), (GROUND, top)), plain=True)


def pilaster(wall, centre, half, top, proud=0.16, foot=1.05):
    """Flat stone strip with its pedestal and capital."""
    wall.slab(STONE, (centre - half, centre + half), (GROUND, top), proud)
    if wall.level == 2:
        return
    wall.slab(CARVED, (centre - half - 0.07, centre + half + 0.07), (GROUND, foot), proud + 0.08)
    wall.slab(CARVED, (centre - half - 0.06, centre + half + 0.06), (top - 0.34, top - 0.02), proud + 0.07)
    if wall.level == 0:
        wall.slab(CARVED, (centre - half - 0.1, centre + half + 0.1), (top - 0.12, top), proud + 0.11)
        wall.slab(CARVED, (centre - half - 0.03, centre + half + 0.03), (top - 0.62, top - 0.55), proud + 0.03)
        wall.slab(CARVED, (centre - half - 0.1, centre + half + 0.1), (foot, foot + 0.1), proud + 0.11)


def clock_turret(wall, base, width, clock_height, radius, hood, scroll, depth=0.9):
    """Attic of the clock: scrolls on both sides, dial, curved hood."""
    half = width / 2
    shoulder = clock_height + radius * 1.35
    steps = (10, 5, 2)[wall.level]
    curve = [(half + scroll * (1 - math.sin(math.pi / 2 * step / steps)), base + (shoulder - base) * 0.72 * (1 - math.cos(math.pi / 2 * step / steps))) for step in range(steps + 1)]
    side = [(half + scroll, base), *curve[1:], (half, shoulder)]
    wall.plate(CARVED, side + [(-across, height) for across, height in reversed(side)], 0.1, depth)
    wall.clock(0, clock_height, radius, CARVED, 0.13)
    reach = half + 0.32
    centre = (0, shoulder + hood - (reach**2 + hood**2) / (2 * hood))
    size = (reach**2 + hood**2) / (2 * hood)
    angle = math.degrees(math.asin(reach / size))
    outer = arc(centre, size, 90 - angle, 90 + angle, steps * 2)
    wall.plate(CARVED, outer, 0.4, depth + 0.1)
    if wall.level < 2:
        wall.slab(CARVED, (-reach, reach), (shoulder - 0.2, shoulder), 0.34, depth + 0.1)
    if wall.level == 0:
        inner = arc(centre, size - 0.18, 90 - angle * 0.86, 90 + angle * 0.86, steps * 2)
        wall.plate(CARVED, inner, 0.28, 0.1, plain=True)
        ring = arc((0, clock_height), radius * 1.18, 0, 350, 35)
        wall.plate(CARVED, ring, 0.125, 0.1, plain=True)
        for end in (-1, 1):
            # Rolled ends of the scrolls, and garlands beside the dial.
            wall.plate(CARVED, arc((end * (half + scroll * 0.78), base + 0.24), 0.24, 0, 340, 17), 0.2, depth, plain=True)
            wall.plate(CARVED, arc((end * (half * 0.86), clock_height - radius * 0.9), 0.1, 0, 330, 11), 0.2, 0.1, plain=True)
            wall.slab(CARVED, sorted((end * half * 0.76, end * half * 0.97)), (clock_height - radius * 0.7, shoulder - 0.25), 0.18, 0.1)


def curved_pediment(wall, centre, half, base, rise, depth=0.5):
    size = (half**2 + rise**2) / (2 * rise)
    angle = math.degrees(math.asin(half / size))
    steps = (18, 8, 4)[wall.level]
    middle = (centre, base + rise - size)
    wall.plate(CARVED, arc(middle, size, 90 - angle, 90 + angle, steps), 0.05, depth)
    if wall.level < 2:
        ring = arc(middle, size, 90 - angle, 90 + angle, steps) + arc(middle, size - 0.24, 90 + angle * 0.93, 90 - angle * 0.93, steps)
        wall.plate(CARVED, ring, 0.34, depth)


def carved_panel(wall, centre, base, width):
    """Garland of the frieze, simplified."""
    if wall.level:
        return
    for index in range(7):
        across = centre + (index - 3) * width / 7
        wall.plate(CARVED, arc((across, base + 0.05 * math.cos(index * 1.1)), 0.085, 0, 324, 9), 0.15, 0.1, plain=True)
    wall.slab(CARVED, (centre - width / 2, centre + width / 2), (base - 0.03, base + 0.03), 0.12, 0.1, plain=True)


def agde_station(level):
    """Long pink building of 13 bays: the same round-headed openings on both sides, hipped roof, clock on the street side."""
    structure = Structure("agde_station", level)
    half, depth, bay, top = 26.75, 4.85, 4.08, 6.35
    places = [bay * index for index in range(-6, 7)]
    hip_roof(structure, (-half - 0.5, half + 0.5), (-depth - 0.55, depth + 0.55), 7.1, 9.15, 0, 4.6)
    opening = (1.03, 0.02, 4.8, 0.42)
    for side in (-1, 1):
        wall = Wall(structure, "b", side * depth, side, CARVED, "joinery_blue")
        for x in places:
            # The middle bay is the way through.
            wall.round_opening(x, *opening, transoms=(2.35, 3.05), solid_to=0.95 if x else 0)
        wall.band(STONE, (-half, half), (GROUND, 0.95), 0.05)
        if level == 0:
            for first, second in zip(places, places[1:]):
                middle = (first + second) / 2
                wall.slab(STONE, (middle - 0.42, middle + 0.42), (0.28, 0.78), 0.085, plain=True)
        for end in (-1, 1):
            wall.slab(STONE, sorted((end * (half - 0.62), end * (half + 0.06))), (0.95, top), 0.06)
        wall.finish("render_pink", rectangle((-half, half), (GROUND, 7.0)))
        wall.slab(STONE, (-half - 0.05, half + 0.05), (5.72, 5.88), 0.06)
        wall.cornice(CARVED, (-half - 0.45, half + 0.45), top, 0.48, 0.62)
        gutter(structure, (-half - 0.5, half + 0.5), side * (depth + 0.55), 7.1, side)
        for x in (-18.36, -6.12, 6.12, 18.36):
            downpipe(structure, x, side * depth, 6.9, side)
        if side > 0:
            wall.text("AGDE", 0, 5.98, 0.3, "letters_dark", 0.02, 0.06)
            sign_board(wall, "AGDE", 8.16, 3.0, 1.3)
        else:
            clock_turret(wall, 6.95, 2.5, 7.75, 0.62, 0.62, 1.15, 0.6)
            wall.text("GARE D'AGDE", 0, 5.2, 0.4, "sign_letters", 0.12, 0.06)
            wall.slab("joinery_grey", (-3.3, 3.3), (5.09, 5.15), 0.14)
        if level == 0:
            for x in (-14.3, 14.3):
                structure.add("lamp_housing", beam(wall.point(x, 0.0, 5.3), wall.point(x, 0.7, 5.42), 0.06, 0.06), box((x - 0.12, x + 0.12), sorted((side * (depth + 0.6), side * (depth + 0.95))), (5.28, 5.4)))
    for end in (-1, 1):
        wall = Wall(structure, "x", end * half, end, CARVED, "joinery_blue")
        for b in (-2.2, 2.2):
            wall.round_opening(b, *opening, transoms=(2.35, 3.05))
        wall.band(STONE, (-depth, depth), (GROUND, 0.95), 0.05)
        for side in (-1, 1):
            wall.slab(STONE, sorted((side * (depth - 0.62), side * (depth + 0.06))), (0.95, top), 0.06)
        wall.finish("render_pink", rectangle((-depth, depth), (GROUND, 7.0)))
        outline = [(end * (half - 0.1), top), (end * (half + 0.12), top), (end * (half + 0.2), top + 0.24), (end * (half + 0.45), top + 0.42), (end * (half + 0.45), top + 0.62), (end * (half - 0.1), top + 0.62)]
        structure.add(CARVED, prism("b", outline, (-depth - 0.45, depth + 0.45)), plain=True)
    core(structure, (-half, half), (-depth, depth), 6.9)
    chimney(structure, -20.0, 1.2, 8.2, 9.75, (0.45, 0.3))
    return structure


def pavilion_front(structure, half, bay, front, back, opening, cornice, parapet, render, joinery, entrance):
    """Central block of seven bays: pilasters between the arches, frieze, cornice and parapet."""
    level = structure.level
    wall = Wall(structure, "b", front, -1, CARVED, joinery)
    for index in range(-3, 4):
        wall.round_opening(bay * index, *opening, proud=0.1, transoms=(2.75,), solid_to=0 if abs(index) <= entrance else 0.55)
    wall.band(STONE, (-half, half), (GROUND, 0.9), 0.06)
    wall.finish(render, rectangle((-half, half), (GROUND, parapet - 0.1)), 0.4)
    top = cornice - 0.75
    for index in range(8):
        pilaster(wall, bay * (index - 3.5), 0.4, top)
    wall.slab(STONE, (-half - 0.02, half + 0.02), (top, cornice), 0.14)
    wall.cornice(CARVED, (-half - 0.45, half + 0.45), cornice, 0.55, 0.5)
    wall.slab(STONE, (-half, half), (cornice + 0.5, parapet), 0.02, 0.4)
    wall.slab(CARVED, (-half - 0.08, half + 0.08), (parapet, parapet + 0.13), 0.12, 0.5)
    if level < 2:
        for index in range(8):
            wall.slab(CARVED, (bay * (index - 3.5) - 0.42, bay * (index - 3.5) + 0.42), (cornice + 0.5, parapet), 0.09, 0.4)
    for index in range(-3, 4):
        carved_panel(wall, bay * index, top + 0.4, 2.2 if index % 2 else 1.2)
    for end in (-1, 1):
        side = Wall(structure, "x", end * half, end, CARVED, joinery)
        across = (front, back)
        if back - front > 4:
            side.round_opening((front + back) / 2 - 0.1, *opening, proud=0.1, transoms=(2.75,), solid_to=0.55)
        side.band(STONE, across, (GROUND, 0.9), 0.06)
        side.finish(render, rectangle(across, (GROUND, parapet - 0.1)), 0.4)
        side.slab(STONE, (front - 0.02, front + 0.75), (GROUND, top), 0.14)
        side.slab(STONE, across, (top, cornice), 0.14)
        side.slab(CARVED, (front - 0.5, back), (cornice, cornice + 0.5), 0.5)
        side.slab(STONE, across, (cornice + 0.5, parapet), 0.02, 0.4)
        side.slab(CARVED, (front - 0.1, back), (parapet, parapet + 0.13), 0.12, 0.5)
    structure.add("zinc", box((-half + 0.3, half - 0.3), (front + 0.3, back), (cornice + 0.2, cornice + 0.45)), plain=True)
    core(structure, (-half, half), (front, back + 1.2), cornice)
    return wall


def beziers_station(level):
    """Pale stone pavilion with two curved pediments and the clock, between long wings of arches."""
    structure = Structure("beziers_station", level)
    half, rear, front, eave, ridge = 64.4, -0.05, -10.5, 7.05, 8.95
    pavilion, bay, pavilion_face = 16.0, 4.45, -13.2
    hip_roof(structure, (-half - 0.4, half + 0.4), (front - 0.5, rear + 0.05), eave, ridge, -5.3, 4.6)
    wing_bay = 4.15
    places = [pavilion + 2.3 + wing_bay * index for index in range(12)]
    wing_opening = (1.02, 0.02, 4.75, 0.38)
    for end in (-1, 1):
        wall = Wall(structure, "b", front, -1, CARVED, "joinery_grey")
        across = sorted((end * pavilion, end * half))
        for x in places:
            if x < half - 1.6:
                wall.round_opening(end * x, *wing_opening, transoms=(2.6,))
        wall.band(STONE, across, (GROUND, 0.9), 0.06)
        wall.finish("render_pink", rectangle(across, (GROUND, eave - 0.1)))
        # Pairs of pilasters at the end of the wings, a thin strip between the other bays.
        for index, x in enumerate(places[:-1]):
            middle = end * (x + wing_bay / 2)
            if middle * end < half - 1:
                pilaster(wall, middle, 0.36 if index > 7 else 0.2, 6.15, 0.13 if index > 7 else 0.07)
        pilaster(wall, end * (half - 0.45), 0.45, 6.15, 0.14)
        wall.slab(STONE, across, (6.15, 6.45), 0.1)
        wall.cornice(CARVED, sorted((end * pavilion, end * (half + 0.4))), 6.45, 0.45, 0.55)
        gutter(structure, across, front - 0.5, eave, -1)
        gable = Wall(structure, "x", end * half, end, CARVED, "joinery_grey")
        for b in (-7.4, -3.1):
            gable.round_opening(b, *wing_opening, transoms=(2.6,))
        gable.band(STONE, (front, rear), (GROUND, 0.9), 0.06)
        gable.finish("render_pink", rectangle((front, rear), (GROUND, eave - 0.1)))
        for b in (front + 0.4, rear - 0.4):
            pilaster(gable, b, 0.4, 6.15, 0.13)
        gable.slab(CARVED, (front - 0.4, rear + 0.05), (6.45, 6.98), 0.4)
    # Towards the tracks: one arch each 4.15 m, under the shed and beyond it.
    track = Wall(structure, "b", rear, 1, CARVED, "joinery_grey")
    for index in range(-15, 16):
        x = wing_bay * index
        track.round_opening(x, 1.0, 0.02, 4.6, 0.36, transoms=(2.6,), solid_to=0.7 if index % 4 else 0)
    track.band(STONE, (-half, half), (GROUND, 0.8), 0.05)
    track.finish("render_beziers", rectangle((-half, half), (GROUND, eave - 0.1)))
    track.slab(STONE, (-half, half), (5.45, 5.65), 0.08)
    track.slab(STONE, (-half, half), (6.45, 6.95), 0.12)
    if level == 0:
        for index in range(-15, 15):
            track.slab(STONE, (wing_bay * (index + 0.5) - 0.22, wing_bay * (index + 0.5) + 0.22), (0.8, 5.45), 0.05)
    sign_board(track, "BEZIERS", -10.37, 3.5, 1.7)
    sign_board(track, "BEZIERS", 26.97, 3.5, 1.7)
    core(structure, (-half, half), (front, rear), 6.8)
    wall = pavilion_front(structure, pavilion, bay, pavilion_face, front, (1.2, 0.02, 5.2, 0.42), 6.75, 7.95, STONE, "joinery_grey", 0)
    clock_turret(wall, 7.95, 2.7, 9.35, 0.78, 0.6, 1.1, 0.75)
    for end in (-1, 1):
        curved_pediment(wall, end * 2 * bay, 2.6, 7.25, 1.35, 0.4)
    wall.text("GARE DE BEZIERS", 0, 6.12, 0.46, "sign_letters", 0.15, 0.06)
    structure.add("clay_tiles", polyhedron([[(-pavilion + 0.4, front + 0.3, 8.0), (pavilion - 0.4, front + 0.3, 8.0), (pavilion - 0.4, -9.3, 7.5), (-pavilion + 0.4, -9.3, 7.5)],
                                            [(-pavilion + 0.4, front + 0.3, 8.0), (pavilion - 0.4, front + 0.3, 8.0), (pavilion - 0.4, front + 0.3, 7.0), (-pavilion + 0.4, front + 0.3, 7.0)],
                                            [(-pavilion + 0.4, -9.3, 7.5), (pavilion - 0.4, -9.3, 7.5), (pavilion - 0.4, -9.3, 7.0), (-pavilion + 0.4, -9.3, 7.0)],
                                            [(-pavilion + 0.4, front + 0.3, 7.0), (pavilion - 0.4, front + 0.3, 7.0), (pavilion - 0.4, -9.3, 7.0), (-pavilion + 0.4, -9.3, 7.0)],
                                            [(-pavilion + 0.4, front + 0.3, 8.0), (-pavilion + 0.4, -9.3, 7.5), (-pavilion + 0.4, -9.3, 7.0), (-pavilion + 0.4, front + 0.3, 7.0)],
                                            [(pavilion - 0.4, front + 0.3, 8.0), (pavilion - 0.4, -9.3, 7.5), (pavilion - 0.4, -9.3, 7.0), (pavilion - 0.4, front + 0.3, 7.0)]]), plain=True)  # fmt: skip
    chimney(structure, -48.0, -6.4, 8.0, 10.1, (0.5, 0.3))
    chimney(structure, -46.4, -2.6, 7.6, 9.9, (0.6, 0.35))
    chimney(structure, 46.0, -6.2, 8.0, 9.9, (0.45, 0.3))
    return structure


def end_wing_roof(structure, x_range, b_range, eave, ridge):
    """Two pitches with the ridge along `b`, hipped at the end towards the town. The other end runs into the main roof."""
    (x0, x1), (far, near) = x_range, b_range
    middle, top = (x0 + x1) / 2, far + (x1 - x0) / 2
    low = [(x0, far, eave), (x1, far, eave), (x1, near, eave), (x0, near, eave)]
    under = [(x, b, eave - 0.16) for x, b, _ in low]
    peak, end = (middle, top, ridge), (middle, near, ridge)
    faces = [[low[0], low[1], peak], [low[1], low[2], end, peak], [low[3], low[0], peak, end], [low[2], low[3], end], under]
    faces += [[low[index], low[(index + 1) % 4], under[(index + 1) % 4], under[index]] for index in range(4)]
    structure.add("clay_tiles", polyhedron(faces), plain=True)
    if structure.level == 0:
        for start, finish in ((peak, end), (low[0], peak), (low[1], peak)):
            structure.add("clay_tile_pieces", *tile_row((*start[:2], start[2] - 0.03), (*finish[:2], finish[2] - 0.03), 0.13, 6))


def chained_window(wall, centre, half, low, high, has_hood):
    """Window with long and short blocks, and on the ground floor a curved hood."""
    wall.square_opening(centre, half, low, high, "glass", 0.24, 0.06, 0.12 if low > 1 else 0, 0.06)
    if wall.level:
        return
    wall.chained(CARVED, centre, half + 0.24, (low + 0.05, high + 0.1), 0.42, 0.085, 0.17)
    wall.slab(CARVED, (centre - half - 0.42, centre + half + 0.42), (high + 0.36, high + 0.5), 0.17)
    if has_hood:
        rise, reach = 0.36, half + 0.42
        size = (reach**2 + rise**2) / (2 * rise)
        angle = math.degrees(math.asin(reach / size))
        wall.plate(CARVED, arc((centre, high + 0.5 + rise - size), size, 90 - angle, 90 + angle, 9), 0.13, 0.1)
    wall.slab(CARVED, (centre - 0.15, centre + 0.15), (high - 0.02, high + 0.4), 0.13)


def narbonne_station(level):
    """Stone pavilion of seven arches with a parapet and a clock turret, two-storey wings of ochre render."""
    structure = Structure("narbonne_station", level)
    left, right, rear, front, eave, ridge = -57.0, 74.6, -0.05, -10.9, 8.35, 10.15
    pavilion, bay, face, render = 16.9, 4.65, -15.5, "render_orange"
    end_wing = (61.9, 74.6, -28.0)
    hip_roof(structure, (left - 0.4, right + 0.4), (front - 0.5, rear + 0.05), eave, ridge, -5.6, 4.8)
    storeys = ((0.05, 2.75, True), (4.75, 6.65, False))
    for across in ((left, -pavilion), (pavilion, end_wing[0])):
        wall = Wall(structure, "b", front, -1, CARVED, "joinery_white")
        count = round((across[1] - across[0]) / 4.4)
        pitch = (across[1] - across[0]) / count
        for index in range(count):
            for low, high, has_hood in storeys:
                chained_window(wall, across[0] + pitch * (index + 0.5), 0.6, low, high, has_hood)
        wall.band(STONE, across, (GROUND, 0.75), 0.07)
        wall.finish(render, rectangle(across, (GROUND, eave - 0.1)))
        wall.slab(STONE, across, (4.0, 4.28), 0.12)
        wall.slab(STONE, across, (7.35, 7.6), 0.06)
        wall.cornice(CARVED, across, 7.65, 0.45, 0.6)
        gutter(structure, across, front - 0.5, eave, -1)
        for x in (across[0] + pitch, across[1] - pitch):
            downpipe(structure, x, front, 8.2, -1)
    gable = Wall(structure, "x", left, -1, CARVED, "joinery_white")
    for b in (-8.0, -3.0):
        for low, high, has_hood in storeys:
            chained_window(gable, b, 0.6, low, high, has_hood)
    gable.band(STONE, (front, rear), (GROUND, 0.75), 0.07)
    gable.finish(render, rectangle((front, rear), (GROUND, eave - 0.1)))
    gable.slab(STONE, (front, rear), (4.0, 4.28), 0.12)
    gable.slab(CARVED, (front - 0.4, rear + 0.05), (7.65, 8.25), 0.4)
    # Wing towards the town at the south end.
    (x0, x1, far) = end_wing
    end_wing_roof(structure, (x0 - 0.5, x1 + 0.42), (far - 0.5, -5.6), eave - 0.02, ridge - 0.02)
    for wall, across in ((Wall(structure, "x", x0, -1, CARVED, "joinery_white"), (far, front)), (Wall(structure, "x", x1, 1, CARVED, "joinery_white"), (far, rear)),
                         (Wall(structure, "b", far, -1, CARVED, "joinery_white"), (x0, x1))):  # fmt: skip
        count = round((across[1] - across[0]) / 4.3)
        pitch = (across[1] - across[0]) / count
        for index in range(count):
            for low, high, has_hood in storeys:
                chained_window(wall, across[0] + pitch * (index + 0.5), 0.6, low, high, has_hood)
        wall.band(STONE, across, (GROUND, 0.75), 0.07)
        wall.finish(render, rectangle(across, (GROUND, eave - 0.1)))
        wall.slab(STONE, across, (4.0, 4.28), 0.12)
        wall.slab(CARVED, (across[0] - 0.4, across[1] + 0.05), (7.65, 8.25), 0.4)
    core(structure, (x0, x1), (far, front + 1), 8.0)
    core(structure, (left, right), (front, rear), 8.0)
    # Towards the tracks: two storeys of windows, arches in the middle, pilasters that carry the shed.
    track = Wall(structure, "b", rear, 1, CARVED, "joinery_white")
    pitch = 4.65
    for index in range(-12, 16):
        x = pitch * index
        if abs(index) <= 4:
            track.round_opening(x, 1.15, 0.02, 5.2, 0.4, transoms=(2.75,), solid_to=0 if index % 2 else 0.6)
        else:
            for low, high, _ in storeys:
                chained_window(track, x, 0.6, low, high, False)
    track.band(STONE, (left, right), (GROUND, 0.75), 0.07)
    track.finish(render, rectangle((left, right), (GROUND, eave - 0.1)))
    track.slab(STONE, (left, right), (7.2, 8.2), 0.1)
    for index in range(-12, 16):
        x = pitch * (index + 0.5)
        if left < x < right:
            track.slab(STONE, (x - 0.3, x + 0.3), (GROUND, 7.2), 0.14)
            if level == 0:
                track.slab(CARVED, (x - 0.38, x + 0.38), (GROUND, 0.9), 0.2)
                track.slab(CARVED, (x - 0.36, x + 0.36), (6.85, 7.2), 0.22)
    for across in ((left, -4.5 * pitch), (4.5 * pitch, right)):
        track.slab(STONE, across, (4.0, 4.28), 0.1)
    sign_board(track, "NARBONNE", -6.975, 3.0, 1.9)
    sign_board(track, "NARBONNE", 34.875, 3.05, 1.9)
    # Glazed signal room over the platform.
    structure.add("concrete", box((24.0, 35.5), (0, 2.3), (4.35, 4.75)))
    structure.add("glass", box((24.1, 35.4), (0.05, 2.15), (4.75, 6.95)), plain=True)
    structure.add("window_dark", box((24.4, 35.1), (0.0, 1.85), (4.75, 6.9)), plain=True)
    structure.add("joinery_grey", box((23.95, 35.55), (0, 2.3), (6.95, 7.12)))
    for index in range(9 if level == 0 else 0):
        x = 24.1 + 11.3 * index / 8
        structure.add("joinery_grey", box((x - 0.04, x + 0.04), (2.1, 2.19), (4.75, 6.95)), plain=True)
    wall = pavilion_front(structure, pavilion, bay, face, front, (1.2, 0.02, 5.35, 0.45), 7.35, 8.95, render, "joinery_white", 1)
    clock_turret(wall, 9.05, 2.6, 10.85, 0.66, 0.55, 0.95, 0.9)
    if level == 0:
        for side in (-1, 1):
            structure.add("galvanised_steel", round_bar((side * 0.75, face + 0.5, 12.2), (side * 0.75, face + 0.5, 14.6), 0.03, 6))
    # Glass canopy on slanting arms, with the name in front.
    foot, tip, b_wall, b_tip = 3.75, 4.6, face - 0.1, face - 4.3
    structure.add("glass", prism("x", [(b_wall, foot), (b_tip, tip), (b_tip, tip + 0.03), (b_wall, foot + 0.03)], (-8.6, 8.6)), plain=True)
    for index in range(9 if level < 2 else 0):
        x = -8.6 + 17.2 * index / 8
        structure.add("joinery_grey", beam((x, b_wall, foot - 0.09), (x, b_tip, tip - 0.09), 0.08, 0.18))
        if level == 0:
            structure.add("joinery_grey", round_bar((x, b_wall, foot - 0.75), (x, (b_wall + b_tip) / 2, (foot + tip) / 2 - 0.18), 0.035, 6))
    for b, height in ((b_wall, foot), (b_tip, tip), ((b_wall + b_tip) / 2, (foot + tip) / 2)):
        structure.add("joinery_grey", box((-8.65, 8.65), (b - 0.05, b + 0.05), (height - 0.16, height - 0.02)))
    if level < 2:
        name = Wall(structure, "b", b_tip, -1)
        name.text("GARE DE NARBONNE", 0, tip + 0.12, 0.62, "sign_letters", 0.03, 0.07)
    # Low glazed addition beside the pavilion.
    x0, x1 = -45.0, -pavilion - 0.6
    structure.add("concrete", box((x0 - 0.2, x1 + 0.2), (face + 0.9, front), (3.2, 3.5)))
    structure.add("glass", box((x0, x1), (face + 1.1, face + 1.16), (0.35, 3.2)), plain=True)
    structure.add("joinery_grey", box((x0, x1), (face + 1.05, face + 1.2), (GROUND, 0.35)))
    for index in range(13 if level == 0 else 5 if level == 1 else 0):
        x = x0 + (x1 - x0) * index / (12 if level == 0 else 4)
        structure.add("joinery_grey", box((x - 0.05, x + 0.05), (face + 1.05, face + 1.2), (0.35, 3.2)), plain=True)
    for x in (-50, -30.5, 26, 42, 58):
        chimney(structure, x, -6.6, ridge - 0.8, ridge + 0.95, (0.55, 0.3))
    return structure


MODELS = {"agde_station": agde_station, "beziers_station": beziers_station, "narbonne_station": narbonne_station}

if __name__ == "__main__":
    publish(MODELS)
