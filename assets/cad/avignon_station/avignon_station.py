"""Avignon-Centre: passenger building, iron train shed and platform building. Sources and confidence: REFERENCES.md.

The three models share one frame: `x` 0 in the middle of the shed, growing eastwards, `b` 0 on the track side of the
passenger building, growing southwards through the shed to the platform building, `h` 0 on the platforms.
The town side of the passenger building is kept simple: it cannot be seen from a train.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station", "midi_line_stations")]
from midi_shapes import House, chimney, downpipe, gable_roof, gutter, hip_roof, sign_board  # noqa: E402
from structure_document import publish  # noqa: E402
from structure_shapes import APPEARANCES, ARRISES, Structure, arc, arched, beam, box, polyhedron, prism, round_bar, upright  # noqa: E402

APPEARANCES.update({
    "render_avignon": ("#DCBD74", 0.0, 0.92),
    "render_avignon_town": ("#CFC0A2", 0.0, 0.92),
    "render_avignon_foot": ("#BFC3C6", 0.0, 0.92),
    "avignon_stone": ("#D2C8B2", 0.0, 0.9),
    "roof_slates": ("#4B4D52", 0.0, 0.75),
    "shed_iron_brown": ("#5E3B33", 0.0, 0.6),
    "shed_roof_white": ("#C9CCCB", 0.1, 0.6),
    "shed_ceiling_brown": ("#8A7C6C", 0.0, 0.85),
})  # fmt: skip
ARRISES.update({"avignon_stone": 0.014})

STONE, IRON = "avignon_stone", "shed_iron_brown"
HALF, WIDTH, FOOT = 62.65, 28.2, -0.8
SPRING, CROWN = 8.7, 15.1
BAYS, PITCH = 16, 2 * HALF / 16
RADIUS = ((WIDTH / 2) ** 2 + (CROWN - SPRING) ** 2) / (2 * (CROWN - SPRING))
FAR = WIDTH + 12.6


def platform_wall(wall, side_name, level, top):
    """Two storeys under the shed: tall doors and windows below, small windows above, white frames."""
    wall.band("render_avignon_foot", (-HALF, HALF), (FOOT, 0.95), 0.05)
    wall.band(STONE, (-HALF, HALF), (5.05, 5.3), 0.08)
    for index in range(2 * BAYS):
        x = -HALF + PITCH / 2 * (index + 0.5)
        if index % 3 == 1:
            wall.square_opening(x, 0.72, 0.03, 3.35, "joinery_grey" if index % 2 else "glass", 0.2, 0.05, 0, 0.1)
        else:
            wall.square_opening(x, 0.68, 1.1, 3.35, "glass", 0.2, 0.05, 0.12, 0.08)
        wall.square_opening(x, 0.55, 6.05, 7.55, "glass" if index % 4 else "joinery_white", 0.18, 0.05, 0.12, 0.05)
    for end in (-1, 1):
        # Stone pier that ends the wall, higher than the roof.
        across = sorted((end * HALF, end * (HALF - 1.7)))
        wall.slab(STONE, across, (FOOT, SPRING + 1.5), 0.32, 0.4)
        wall.slab(STONE, (across[0] - 0.12, across[1] + 0.12), (SPRING + 1.5, SPRING + 1.85), 0.45, 0.55)
        wall.slab(STONE, (across[0] - 0.08, across[1] + 0.08), (4.95, 5.35), 0.4, 0.3)
        wall.slab(STONE, (across[0] - 0.06, across[1] + 0.06), (FOOT, 1.0), 0.42, 0.3)
    if level < 2:
        for x in (-41.0, -12.0, 14.0, 43.0):
            wall.slab("sign_face_dark", (x - 1.9, x + 1.9), (3.95, 4.45), 0.1, 0.02)
            if level == 0:
                wall.text("AVIGNON CENTRE", x, 4.09, 0.24, "sign_letters", 0.1, 0.05)


def avignon_passenger_building(level):
    structure = Structure("avignon_passenger_building", level)
    back, eave, ridge = -16.6, SPRING - 0.1, 11.9
    house = House(structure, "render_avignon", (-HALF, HALF), (back, 0.0), eave, None, FOOT, STONE, "joinery_grey")
    platform_wall(house.front, "north", level, eave)
    # Town side: rows of plain windows over a low modern annex, and the stone pavilion in the middle.
    middle, half = -1.5, 12.2
    for index in range(2 * BAYS):
        x = -HALF + PITCH / 2 * (index + 0.5)
        if abs(x - middle) > half + 0.9:
            house.back.square_opening(x, 0.6, 5.5, 7.2, "glass", 0.16, 0.04, 0.1, 0.05, bars=False)
    house.back.band(STONE, (-HALF, HALF), (eave - 0.45, eave), 0.12)
    for wall in (house.left, house.right):
        wall.band("render_avignon_foot", (back, 0.0), (FOOT, 0.95), 0.05)
        wall.band(STONE, (back, 0.0), (5.05, 5.3), 0.08)
        for b in (-12.4, -8.3, -4.2):
            wall.square_opening(b, 0.6, 5.9, 7.6, "glass", 0.18, 0.05, 0.12, 0.05)
            wall.square_opening(b, 0.65, 1.1, 3.4, "glass", 0.18, 0.05, 0.12, 0.05)
    house.build()
    for side in (-1, 1):
        near, far = middle + side * half, side * (HALF - 14.0)
        annex = sorted((near + side * 0.3, far + side * 6.0))
        structure.add("render_avignon_town", box(annex, (back - 5.0, back), (FOOT, 4.4)), plain=True)
        structure.add(STONE, box((annex[0] - 0.1, annex[1] + 0.1), (back - 5.25, back), (4.4, 4.75)))
        count = 9 if level < 2 else 0
        for index in range(count):
            x = annex[0] + (annex[1] - annex[0]) * (index + 0.5) / count
            structure.add("glass", box((x - 1.6, x + 1.6), (back - 5.04, back - 4.9), (0.5, 3.4)), plain=True)
        # Roof of the wing: tiles towards the shed, slates towards the town. Then the slate roof of the end pavilion.
        wing = sorted((near, far + side * 5.0))
        middle_b = -8.0
        structure.add("clay_tiles", prism("x", [(middle_b, ridge), (0.2, eave + 0.08), (0.2, eave - 0.06), (middle_b, ridge - 0.16)], wing), plain=True)
        structure.add("roof_slates", prism("x", [(middle_b, ridge), (back - 0.35, eave + 0.08), (back - 0.35, eave - 0.06), (middle_b, ridge - 0.16)], wing), plain=True)
        structure.add("zinc", prism("x", [(middle_b - 0.2, ridge - 0.03), (middle_b + 0.2, ridge - 0.03), (middle_b, ridge + 0.1)], wing), plain=True)
        low, high = sorted((far, side * (HALF + 0.25)))
        corners = [(low, back - 0.35, eave), (high, back - 0.35, eave), (high, 0.2, eave), (low, 0.2, eave)]
        knee = [(low + 1.3, back + 1.2, eave + 2.3), (high - 1.3, back + 1.2, eave + 2.3), (high - 1.3, -1.3, eave + 2.3), (low + 1.3, -1.3, eave + 2.3)]
        first, last = ((low + high) / 2, back + 7.0, eave + 3.7), ((low + high) / 2, -7.0, eave + 3.7)
        faces = [corners] + [[corners[index], corners[(index + 1) % 4], knee[(index + 1) % 4], knee[index]] for index in range(4)]
        faces += [[knee[0], knee[1], first], [knee[1], knee[2], last, first], [knee[2], knee[3], last], [knee[3], knee[0], first, last]]
        structure.add("roof_slates", polyhedron(faces, 25), plain=True)
        chimney(structure, side * 40.0, -9.5, ridge - 1.2, ridge + 1.3, (0.6, 0.35), "render_avignon_town", 0)
        chimney(structure, side * 24.0, -6.5, ridge - 1.2, ridge + 1.0, (0.6, 0.35), "render_avignon_town", 0)
    # Middle pavilion: five bays between pilasters, entablature, balustrade, clock.
    face, top = back - 0.9, 8.9
    structure.add(STONE, box((middle - half, middle + half), (face, back), (FOOT, top)), plain=True)
    structure.add(STONE, box((middle - half - 0.45, middle + half + 0.45), (face - 0.5, back), (top, top + 0.45)))
    structure.add(STONE, box((middle - half, middle + half), (face - 0.05, face + 0.4), (top + 0.45, top + 0.7)))
    structure.add(STONE, box((middle - half, middle + half), (face - 0.1, face + 0.45), (top + 1.35, top + 1.55)))
    for index in range(6):
        x = middle + (index - 2.5) * 4.55
        structure.add(STONE, box((x - 0.5, x + 0.5), (face - 0.22, face), (FOOT, top - 1.1)))
        structure.add(STONE, box((x - 0.45, x + 0.45), (face - 0.08, face + 0.42), (top + 0.7, top + 1.35)))
    structure.add(STONE, box((middle - half - 0.1, middle + half + 0.1), (face - 0.26, face), (top - 1.1, top - 0.85)))
    for index in range(5):
        x = middle + (index - 2) * 4.55
        for heights in ((0.0, 4.4), (5.1, 7.3)):
            structure.add("glass", box((x - 1.45, x + 1.45), (face - 0.03, face + 0.02), heights), plain=True)
        if level == 0:
            for step in range(9):
                place = x + (step - 4) * 0.4
                structure.add(STONE, box((place - 0.07, place + 0.07), (face + 0.1, face + 0.24), (top + 0.7, top + 1.35)), plain=True)
    structure.add(STONE, box((middle - 1.9, middle + 1.9), (face - 0.12, face + 0.8), (top + 1.55, top + 2.0)))
    structure.add(STONE, prism("b", arched(middle, 1.15, top + 2.0, top + 4.3, (12, 8, 4)[level]), (face, face + 0.7)))
    structure.add("clock_face", prism("b", arc((middle, top + 3.05), 0.72, 0, 337.5, 15), (face - 0.05, face + 0.05)), plain=True)
    hip_roof(structure, (middle - half - 0.05, middle + half + 0.05), (back + 0.35, 0.25), eave + 0.2, ridge + 0.35, -8.0, 7.0)
    return structure


# Train shed ----------------------------------------------------------------------------------------------------------


def curve(b, drop=0.0):
    """Height of the roof, or of a line this far under it."""
    return CROWN - RADIUS + math.sqrt((RADIUS - drop) ** 2 - (b - WIDTH / 2) ** 2)


def shell(structure, material, b_range, x_range, drop, thickness):
    count = max(1, round((b_range[1] - b_range[0]) / (1.2, 2.4, 5.0)[structure.level]))
    places = [b_range[0] + (b_range[1] - b_range[0]) * index / count for index in range(count + 1)]
    line = [(b, curve(b, drop)) for b in places] + [(b, curve(b, drop + thickness)) for b in reversed(places)]
    structure.add(material, prism("x", line, x_range), smooth=True)


def shed_truss(structure, x, is_end):
    """Curved lattice girder, with an iron leg down each wall."""
    level = structure.level
    count = (26, 12, 6)[level]
    places = [0.12 + (WIDTH - 0.24) * index / count for index in range(count + 1)]
    line = lambda b, drop: (x, b, curve(b, drop) if 0.4 < b < WIDTH - 0.4 else curve(0.4, drop) - 0.35)
    depth = 0.62
    if level == 2:
        for low, high in zip(places, places[1:]):
            structure.add(IRON, beam(line(low, 0.35), line(high, 0.35), 0.12, 0.4), plain=True)
        return
    for low, high in zip(places, places[1:]):
        for drop in (0.16, 0.16 + depth):
            structure.add(IRON, beam(line(low, drop), line(high, drop), 0.16 if not is_end else 0.24, 0.06), plain=True)
    if level == 0:
        for index, (low, high) in enumerate(zip(places, places[1:])):
            ends = (0.18, 0.14 + depth) if index % 2 else (0.14 + depth, 0.18)
            structure.add(IRON, beam(line(low, ends[0]), line(high, ends[1]), 0.05, 0.05), plain=True)
            structure.add(IRON, beam(line(low, 0.18), line(low, 0.14 + depth), 0.05, 0.05), plain=True)
    else:
        for low, high in zip(places, places[1:]):
            structure.add(IRON, beam(line(low, 0.45), line(high, 0.45), 0.03, depth - 0.1), plain=True)
    for side, wall in ((1, 0.0), (-1, WIDTH)):
        # Leg on the wall, curved into the girder, over a stone corbel.
        foot = 5.75
        reach = [(wall + side * 0.06, foot), (wall + side * 0.28, foot)] + [
            (wall + side * across, height) for across, height in ((0.34, 7.2), (0.55, 8.1), (1.15, 9.05), (2.1, curve(2.1, 0.75)))
        ]
        outline = reach + [(wall + side * 2.1, curve(2.1, 0.5)), (wall + side * 0.06, curve(0.4, 0.3) - 0.3)]
        structure.add(IRON, prism("x", outline, (x - 0.07, x + 0.07)), plain=True)
        structure.add(STONE, box((x - 0.28, x + 0.28), sorted((wall + side * 0.05, wall + side * 0.42)), (5.35, 5.75)))
    if is_end:
        tie = 11.4
        near = 14.1 - math.sqrt((RADIUS - 0.8) ** 2 - (tie - CROWN + RADIUS) ** 2)
        structure.add(IRON, beam((x, near, tie), (x, WIDTH - near, tie), 0.12, 0.2))
        for b in (near + 5.0, WIDTH / 2, WIDTH - near - 5.0):
            structure.add(IRON, beam((x, b, tie), (x, b, curve(b, 0.8)), 0.08, 0.08), plain=True)


def avignon_train_shed(level):
    structure = Structure("avignon_train_shed", level)
    edge = HALF + 0.25
    side_light, lantern = (4.2, 5.7), (WIDTH / 2 - 4.7, WIDTH / 2 + 4.7)
    long = 47.5
    mirrored = lambda span: (WIDTH - span[1], WIDTH - span[0])
    for flip in (lambda span: span, mirrored):
        for span in ((0.02, side_light[0]), (side_light[1], lantern[0])):
            shell(structure, "shed_roof_white", flip(span), (-edge, edge), 0.0, 0.05)
            shell(structure, "shed_ceiling_brown", flip(span), (-edge + 0.05, edge - 0.05), 0.055, 0.03)
        # Strip of glazed panels low on each side: six long panes, plain sheets between them.
        count = 13
        for index in range(count):
            x0, x1 = (-edge + 2 * edge * share / count for share in (index, index + 1))
            glazed = 0 < index < count - 1
            pane = (x0 + 1.0, x1 - 1.0) if glazed else (x0, x1)
            if glazed:
                shell(structure, "rooflight", flip(side_light), pane, 0.0, 0.03)
            for part in ((x0, pane[0]), (pane[1], x1)) if glazed else (pane,):
                shell(structure, "shed_roof_white", flip(side_light), part, 0.0, 0.05)
                shell(structure, "shed_ceiling_brown", flip(side_light), part, 0.055, 0.03)
    for part in ((-edge, -long), (long, edge)):
        shell(structure, "shed_roof_white", lantern, part, 0.0, 0.05)
        shell(structure, "shed_ceiling_brown", lantern, part, 0.055, 0.03)
    # Raised glazed lantern, on an upright curb.
    shell(structure, "rooflight", lantern, (-long, long), -0.75, 0.04)
    for b in lantern:
        structure.add(IRON, box((-long, long), (b - 0.05, b + 0.05), (curve(b) - 0.1, curve(b) + 0.72)))
    for x in (-long, long):
        steps = [lantern[0] + (lantern[1] - lantern[0]) * index / 6 for index in range(7)]
        structure.add("shed_roof_white", prism("x", [(b, curve(b, -0.7)) for b in steps] + [(b, curve(b, 0.02)) for b in reversed(steps)], (x - 0.03, x + 0.03)), plain=True)
    if level == 0:
        count = 72
        for index in range(1, count):
            x = -long + 2 * long * index / count
            steps = [lantern[0] + (lantern[1] - lantern[0]) * share / 4 for share in range(5)]
            for low, high in zip(steps, steps[1:]):
                structure.add(IRON, beam((x, low, curve(low, -0.68)), (x, high, curve(high, -0.68)), 0.04, 0.05), plain=True)
    places = [-HALF + 0.35 + (2 * HALF - 0.7) * index / BAYS for index in range(BAYS + 1)]
    for index, x in enumerate(places if level < 2 else places[::2]):
        shed_truss(structure, x, x in (places[0], places[-1]))
    count = {0: 14, 1: 7, 2: 0}[level]
    for index in range(1, count):
        b = WIDTH * index / count
        if lantern[0] + 0.3 < b < lantern[1] - 0.3 and level:
            continue
        height = curve(b, 0.1)
        structure.add(IRON, box((places[0], places[-1]), (b - 0.045, b + 0.045), (height - 0.15, height - 0.01)), plain=True)
    # Verges and gutters.
    for x in (-edge, edge):
        shell(structure, IRON, (0.02, WIDTH - 0.02), sorted((x, x + math.copysign(0.05, x))), -0.03, 0.42)
    return structure


# Platform building ---------------------------------------------------------------------------------------------------


def avignon_platform_building(level):
    """Long yellow building between the shed and the southern track, with an iron canopy on that side."""
    structure = Structure("avignon_platform_building", level)
    low_eave, high_eave, screen = 5.3, 8.55, SPRING - 0.1
    blocks = ((-HALF, -26.0, low_eave, 7.9), (-26.0, 14.0, high_eave, 11.4), (14.0, HALF, low_eave, 8.0))
    inner = WIDTH + 0.36
    # Wall under the shed, one piece from end to end.
    shed_side = House(structure, "render_avignon", (-HALF, HALF), (WIDTH, WIDTH + 0.8), screen, None, FOOT, STONE, "joinery_grey")
    platform_wall(shed_side.back, "south", level, screen)
    shed_side.back.finish("render_avignon", [(-HALF, FOOT), (HALF, FOOT), (HALF, screen), (-HALF, screen)])
    structure.add(STONE, box((-HALF, HALF), (WIDTH - 0.05, WIDTH + 0.5), (screen, screen + 0.12)))
    structure.add("window_dark", box((-HALF + 0.4, HALF - 0.4), (inner + 0.02, FAR - 0.4), (FOOT, low_eave - 0.3)), plain=True)
    structure.add("window_dark", box((-HALF + 0.4, HALF - 0.4), (WIDTH + 0.385, WIDTH + 0.46), (low_eave - 0.5, screen - 0.1)), plain=True)
    for start, end, eave, ridge in blocks:
        house = House(structure, "render_avignon", (start, end), (WIDTH + 0.4, FAR), eave, None, FOOT, STONE, "joinery_grey")
        wall = house.front
        wall.band("render_avignon_foot", (start, end), (FOOT, 0.95), 0.05)
        count = round((end - start) / 3.9)
        for index in range(count):
            x = start + (end - start) * (index + 0.5) / count
            if index % 3 == 1:
                wall.square_opening(x, 0.7, 0.03, 3.2, "joinery_grey" if index % 2 else "glass", 0.18, 0.05, 0, 0.08)
            else:
                wall.square_opening(x, 0.62, 1.1, 3.2, "glass", 0.18, 0.05, 0.12, 0.05)
            if eave > 7:
                wall.square_opening(x, 0.52, 6.1, 7.5, "joinery_white" if index % 2 else "glass", 0.16, 0.05, 0.1, 0.05)
        wall.finish("render_avignon", [(start, FOOT), (end, FOOT), (end, eave), (start, eave)])
        ends = []
        if start == -HALF or eave > 7:
            ends.append((house.left, -1))
        if end == HALF or eave > 7:
            ends.append((house.right, 1))
        for gable, _ in ends:
            low = FOOT if eave < 7 else low_eave - 0.4
            if eave < 7:
                gable.band("render_avignon_foot", (WIDTH + 0.45, FAR), (FOOT, 0.95), 0.05)
                for b in (WIDTH + 4.3, WIDTH + 8.6):
                    gable.square_opening(b, 0.62, 1.1, 3.2, "glass", 0.18, 0.05, 0.12, 0.05)
            gable.finish("render_avignon", [(WIDTH + 0.4, low), (FAR, low), (FAR, eave), (WIDTH + 0.4, eave)])
        hip_roof(structure, (start - (0.3 if start == -HALF else 0.0), end + (0.3 if end == HALF else 0.0)), (WIDTH + 0.52, FAR + 0.3), eave + 0.02, ridge, WIDTH + 6.4, 4.5, (start != -HALF and eave < 7, end != HALF and eave < 7))
        gutter(structure, (start, end), FAR + 0.3, eave, 1)
        chimney(structure, (start + end) / 2 + 3, WIDTH + 6.4, ridge - 0.5, ridge + 1.0, (0.55, 0.3), "render_avignon_town", 0)
        downpipe(structure, start + 0.9, FAR, eave, 1, 4.2)
    # Canopy: sheets on lattice girders, one row of columns.
    wall_b, column_b, edge_b = FAR + 0.02, FAR + 3.0, FAR + 4.3
    height = lambda b: 4.75 - 0.13 * (b - wall_b)
    for material, lift, thick in (("shed_roof_white", 0.0, 0.05), ("shed_ceiling_brown", -0.055, 0.03)):
        for near, far, glazed in ((wall_b, wall_b + 0.5, 0), (wall_b + 0.5, wall_b + 1.4, 1), (wall_b + 1.4, edge_b, 0)):
            if glazed and thick == 0.03:
                continue
            outline = [(near, height(near) + lift), (far, height(far) + lift), (far, height(far) + lift - thick), (near, height(near) + lift - thick)]
            structure.add("rooflight" if glazed else material, prism("x", outline, (-HALF + 0.05, HALF - 0.05)), plain=True)
    structure.add(IRON, box((-HALF, HALF), (edge_b - 0.03, edge_b + 0.03), (height(edge_b) - 0.42, height(edge_b) + 0.06)))
    structure.add(IRON, box((-HALF + 0.3, HALF - 0.3), (column_b - 0.07, column_b + 0.07), (height(column_b) - 0.5, height(column_b) - 0.38)))
    structure.add(IRON, box((-HALF + 0.3, HALF - 0.3), (column_b - 0.07, column_b + 0.07), (height(column_b) - 0.2, height(column_b) - 0.1)))
    places = [-HALF + 0.6 + (2 * HALF - 1.2) * index / BAYS for index in range(BAYS + 1)]
    for x in places:
        if level == 2:
            structure.add(IRON, box((x - 0.1, x + 0.1), (column_b - 0.1, column_b + 0.1), (-0.05, 4.0)), plain=True)
            continue
        profile = [(-0.05, 0.24), (0.28, 0.24), (0.34, 0.14), (1.0, 0.13), (1.05, 0.17), (1.12, 0.17), (1.18, 0.11), (3.35, 0.095), (3.42, 0.16), (3.55, 0.16), (3.6, 0.1), (height(column_b) - 0.45, 0.1)]
        structure.add(IRON, upright(x, column_b, profile, 10 if level == 0 else 6), smooth=level == 0)
        structure.add(IRON, beam((x, wall_b, height(wall_b) - 0.16), (x, edge_b - 0.05, height(edge_b) - 0.16), 0.07, 0.1), plain=True)
        structure.add(IRON, prism("x", [(wall_b, 3.5), (wall_b + 0.08, 3.5), (wall_b + 0.35, 4.15), (wall_b + 1.0, height(wall_b + 1.0) - 0.22), (wall_b, height(wall_b) - 0.22)], (x - 0.03, x + 0.03)), plain=True)
        steps = 6 if level == 0 else 3
        for direction in (-1, 1):
            rise = [(x + direction * (1.0 - math.cos(math.pi / 2 * step / steps)), 3.55 + 0.42 * math.sin(math.pi / 2 * step / steps)) for step in range(steps + 1)]
            if abs(x + direction) < HALF - 0.3:
                structure.add(IRON, prism("b", rise + [(x, 3.97)], (column_b - 0.025, column_b + 0.025)), plain=True)
        for direction, reach in ((-1, 1.1), (1, 1.1)):
            rise = [(column_b + direction * reach * (1.0 - math.cos(math.pi / 2 * step / steps)), 3.55 + (height(column_b + direction * reach) - 0.34 - 3.55) * math.sin(math.pi / 2 * step / steps)) for step in range(steps + 1)]
            structure.add(IRON, prism("x", rise + [(column_b + direction * reach, height(column_b + direction * reach) - 0.24), (column_b, height(column_b) - 0.24)], (x - 0.025, x + 0.025)), plain=True)
    if level == 0:
        # Zigzag between the two chords of the long girder.
        count = 180
        for index in range(count):
            x0, x1 = (-HALF + 0.3 + (2 * HALF - 0.6) * share / count for share in (index, index + 1))
            low, high = height(column_b) - 0.4, height(column_b) - 0.18
            ends = (low, high) if index % 2 else (high, low)
            structure.add(IRON, beam((x0, column_b, ends[0]), (x1, column_b, ends[1]), 0.04, 0.03, (0, 1, 0)), plain=True)
        for b in (wall_b + 0.45, wall_b + 1.45, wall_b + 2.4, wall_b + 3.6):
            structure.add(IRON, box((-HALF + 0.1, HALF - 0.1), (b - 0.03, b + 0.03), (height(b) - 0.16, height(b) - 0.08)), plain=True)
    return structure


MODELS = {
    "avignon_passenger_building": avignon_passenger_building,
    "avignon_train_shed": avignon_train_shed,
    "avignon_platform_building": avignon_platform_building,
}

if __name__ == "__main__":
    publish(MODELS)
