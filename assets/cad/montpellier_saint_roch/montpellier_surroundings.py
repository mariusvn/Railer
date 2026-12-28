"""Around the platforms of Montpellier Saint-Roch: raised walkway, car park and covered section of the line.
Sources: REFERENCES.md.

The car park belongs to a living practice: only its outline, height and colours are kept, with plain panels.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from montpellier_site import PLATFORM  # noqa: E402
from structure_shapes import Structure, add, arc, beam, box, loft, prism, round_bar, scale, unit  # noqa: E402

STEEL = "galvanised_steel"
# Middle line of the walkway, from the street to the slab, and its floor.
WALKWAY = [(-168.0, -18.4, 6.2), (-150.0, -17.6, 6.55), (-120.0, -17.7, 7.05), (-89.9, -17.9, 7.15)]
WALKWAY_HALF_WIDTH = 1.45

CAR_PARK = [(162.9, -11.7), (261.4, -12.2), (299.0, -21.6), (299.0, 0.0), (272.0, 4.8), (167.6, 5.5)]
CAR_PARK_GROUND, CAR_PARK_TOP, CAR_PARK_LEVELS = 0.25, 27.0, 8
RAMP_TOWER = (312.9, -16.0, 14.0)

# Covered section: place on the axis of V2, reach to the left and to the right of a driver who goes towards Sète,
# and top. Measured on the LiDAR every 12.5 m.
COVERED = [
    (-535.0, 194.5, 8.2, 4.6, 6.5), (-524.8, 180.4, 8.2, 4.6, 6.75), (-509.9, 160.3, 8.4, 4.6, 7.9), (-493.3, 141.7, 8.6, 4.6, 8.5), (-475.7, 123.9, 8.8, 4.6, 7.5),
    (-457.5, 106.7, 9.0, 4.5, 7.35), (-439.1, 89.9, 9.0, 4.4, 7.4), (-419.9, 73.8, 9.0, 4.2, 7.37), (-399.7, 59.0, 9.0, 4.2, 7.37), (-378.4, 46.1, 9.0, 4.2, 7.35), (-356.6, 33.8, 9.0, 4.2, 7.36),
    (-334.5, 22.0, 8.8, 4.3, 7.37), (-311.9, 11.5, 8.6, 4.6, 7.33), (-288.6, 2.4, 8.5, 5.0, 7.32), (-265.0, -6.0, 8.0, 5.0, 7.37), (-241.1, -13.2, 7.8, 5.0, 7.32),
    (-217.0, -20.0, 8.6, 6.0, 7.1), (-204.9, -22.7, 10.0, 6.4, 6.75), (-192.4, -23.4, 11.5, 6.4, 6.35), (-172.5, -23.8, 14.5, 6.4, 5.95),
]  # fmt: skip
CLEARANCE = 5.72
# Between these stations the ground is as low as the rails: the box stands above the streets.
ABOVE_STREET = (5, 16)


def walkway(level):
    structure = Structure("raised_walkway", level)
    rise = lambda point, height, side=0.0: (point[0], point[1] + side, point[2] + height)
    for start, end in zip(WALKWAY, WALKWAY[1:]):
        structure.add("deck_paving", beam(rise(start, -0.1), rise(end, -0.1), 2 * WALKWAY_HALF_WIDTH, 0.2, (0, 1, 0)))
        # Boards and tall bars on the side of the tracks, low panels and rails on the other one.
        track, town = -WALKWAY_HALF_WIDTH, WALKWAY_HALF_WIDTH
        structure.add("timber", beam(rise(start, 0.35, track), rise(end, 0.35, track), 0.06, 1.3, (0, 1, 0)))
        structure.add(STEEL, beam(rise(start, 0.35, town), rise(end, 0.35, town), 0.03, 0.8, (0, 1, 0)))
        structure.add(STEEL, beam(rise(start, 1.1, town), rise(end, 1.1, town), 0.05, 0.05, (0, 1, 0)), beam(rise(start, 2.15, track), rise(end, 2.15, track), 0.05, 0.05, (0, 1, 0)))
        if level == 2:
            continue
        length = math.dist(start, end)
        if level:
            structure.add("steel_mesh", beam(rise(start, 1.6, track), rise(end, 1.6, track), 0.01, 1.1, (0, 1, 0)))
        else:
            bars = round(length / 0.16)
            for index in range(bars):
                foot = add(start, scale(tuple(b - a for a, b in zip(start, end)), (index + 0.5) / bars))
                structure.add(STEEL, box((foot[0] - 0.02, foot[0] + 0.02), (foot[1] + track - 0.03, foot[1] + track + 0.03), (foot[2] + 0.9, foot[2] + 2.15)), plain=True)
        spans = max(1, round(length / 5.2))
        for index in range(spans):
            foot = add(start, scale(tuple(b - a for a, b in zip(start, end)), (index + 0.5) / spans))
            for side in (track, town):
                structure.add(STEEL, box((foot[0] - 0.07, foot[0] + 0.07), (foot[1] + side - 0.07, foot[1] + side + 0.07), (PLATFORM - 0.4, foot[2] - 0.15)))
            structure.add(STEEL, box((foot[0] - 0.05, foot[0] + 0.05), (foot[1] + track, foot[1] + town), (foot[2] - 0.45, foot[2] - 0.2)))
            # Lamp post bent over the walkway.
            top = foot[2] + 3.0
            structure.add(STEEL, box((foot[0] - 0.05, foot[0] + 0.05), (foot[1] + track - 0.1, foot[1] + track), (foot[2] - 0.2, top)), box((foot[0] - 0.05, foot[0] + 0.05), (foot[1] + track, foot[1] + track + 0.65), (top - 0.1, top)))
            if level == 0:
                structure.add("lamp_housing", round_bar((foot[0], foot[1] + track + 0.6, top - 0.5), (foot[0], foot[1] + track + 0.6, top - 0.1), 0.06, 8))
                for side in (-1, 1):
                    structure.add(STEEL, round_bar((foot[0], foot[1] + track, 3.6), (foot[0] + side * 1.7, foot[1] + track, foot[2] - 0.2), 0.035, 6))
    return structure


def car_park(level):
    structure = Structure("saint_roch_car_park", level)
    low, high = CAR_PARK_GROUND, CAR_PARK_TOP
    storey = (high - 1.0 - low - 3.4) / (CAR_PARK_LEVELS - 1)
    inside = [(164.1, -11.0), (261.2, -11.5), (299.0, -20.9), (299.0, -0.7), (271.9, 4.1), (168.4, 4.8)]
    x, b, radius = RAMP_TOWER
    circle = lambda reach, count: [(x + across, b + away) for across, away in arc((0, 0), reach, 0, 360 * (1 - 1 / count), count - 1)]
    if level == 2:
        structure.add("car_park_panel", prism("h", CAR_PARK, (low - 0.5, high)), prism("h", circle(radius, 10), (low - 0.5, high)))
        return structure
    sides = 36 if level == 0 else 16
    levels = [low + 3.4 + index * storey for index in range(CAR_PARK_LEVELS)]
    structure.add("window_dark", prism("h", [(178, -8.5), (296, -17.5), (296, -3.5), (178, 1.8)], (low, levels[-1] - 0.4)), prism("h", circle(radius - 3.5, sides // 2), (low, levels[-1] - 0.4)))
    for height in levels:
        structure.add("station_concrete", prism("h", inside, (height - 0.35, height)), prism("h", circle(radius - 0.35, sides), (height - 0.35, height)))
        # Solid guard of the open end.
        structure.add("car_park_panel", beam((163.6, -11.3, height + 0.5), (168.1, 5.0, height + 0.5), 0.15, 1.05, (1, 0, 0)))
    bays = 17 if level == 0 else 8
    for index in range(bays):
        place = 170 + 92 * (index + 0.5) / bays
        for away in (-10.6, 4.4):
            structure.add("station_concrete", box((place - 0.25, place + 0.25), (away - 0.25, away + 0.25), (low - 0.5, levels[-1])))
    # Long sides in plain panels of three shades, open between two storeys.
    shades = ("car_park_panel", "car_park_panel_pale", "car_park_panel_dark")
    for side, (first, *others) in enumerate((CAR_PARK[:3], CAR_PARK[:2:-1])):
        number, start = 0, first
        for end in others:
            length = math.dist(start, end)
            count = max(1, round(length / (5.8 if level == 0 else 14.5)))
            for index in range(count):
                left, right = (tuple(p + (q - p) * share for p, q in zip(start, end)) for share in (index / count, (index + 1) / count))
                for floor in range(CAR_PARK_LEVELS - 1):
                    middle = levels[floor] - 0.4 + storey * 0.48
                    structure.add(shades[1 if number % 7 == 3 and floor > number % 4 else 2 if (number // 4 + floor) % 5 == 2 else 0], beam((*left, middle), (*right, middle), 0.12, storey * 0.96))
                structure.add(shades[0], beam((*left, high - 0.8), (*right, high - 0.8), 0.12, 1.4))
                number += 1
            start = end
    rounds = 20 if level == 0 else 10
    corners = [(x + radius * math.cos(2 * math.pi * step / rounds), b + radius * math.sin(2 * math.pi * step / rounds)) for step in range(rounds + 1)]
    for index, (first, second) in enumerate(zip(corners, corners[1:])):
        if max(first[0], second[0]) < 299.5:
            continue
        for floor in range(CAR_PARK_LEVELS - 1):
            middle = levels[floor] - 0.4 + storey * 0.48
            structure.add(shades[1 if index % 6 == 2 else 0], beam((*first, middle), (*second, middle), 0.12, storey * 0.96))
        structure.add(shades[0], beam((*first, high - 0.8), (*second, high - 0.8), 0.12, 1.4))
    for index in range(11 if level == 0 else 0):
        # Solar roofs above the last floor.
        place = 187 + 7.6 * index
        slope = [(place - 3.2, high + 0.6), (place + 3.2, high + 1.0), (place + 3.2, high + 1.08), (place - 3.2, high + 0.68)]
        structure.add("flat_roof_dark", prism("b", slope, (-10, -4.5)), prism("b", slope, (-1, 4)))
    return structure


def directions():
    """Unit vectors to the right of the axis, at each station of the covered section."""
    result = []
    for index in range(len(COVERED)):
        before, after = COVERED[max(index - 1, 0)], COVERED[min(index + 1, len(COVERED) - 1)]
        along = unit((after[0] - before[0], after[1] - before[1], 0))
        result.append((-along[1], along[0], 0))
    return result


def ring(station, right, points):
    """Section of the covered box. Points: (reach to the right, height)."""
    return [(station[0] + right[0] * across, station[1] + right[1] * across, height) for across, height in points]


def covered_part(name, first, last, level):
    structure = Structure(name, level)
    normals = directions()
    chosen = range(first, last + 1) if level < 2 else sorted({*range(first, last + 1, 2), last})
    left_wall, right_wall, ceiling, surface, parapets = [], [], [], [], ([], [])
    for index in chosen:
        station, right = COVERED[index], normals[index]
        _, _, west, east, top = station
        head = max(top, CLEARANCE + 0.2)
        section = lambda x0, x1, h0, h1: ring(station, right, [(x0, h0), (x1, h0), (x1, h1), (x0, h1)])
        left_wall.append(section(-west, 0.6 - west, -0.8, head - 0.12))
        right_wall.append(section(east - 0.6, east, -0.8, head - 0.12))
        ceiling.append(section(0.55 - west, east - 0.55, CLEARANCE, head - 0.12))
        surface.append(section(-west, east, head - 0.12, head))
        for rings, edge in zip(parapets, (0.1 - west, east - 0.1)):
            rings.append(section(edge - 0.1, edge + 0.1, head, head + 0.5))
    structure.add("station_concrete", loft(left_wall), loft(right_wall))
    structure.add("soffit_concrete", loft(ceiling))
    structure.add("deck_paving", loft(surface))
    if ABOVE_STREET[0] <= first and last <= ABOVE_STREET[1]:
        for rings in parapets:
            structure.add("station_concrete", loft(rings))
            points = [tuple(sum(values) / 4 for values in zip(*corners)) for corners in rings]
            for start, end in zip(points, points[1:]) if level < 2 else ():
                structure.add(STEEL, beam(add(start, (0, 0, 0.75)), add(end, (0, 0, 0.75)), 0.05, 0.05))
                for index in range(8 if level == 0 else 0):
                    foot = tuple(p + (q - p) * (index + 0.5) / 8 for p, q in zip(start, end))
                    structure.add(STEEL, box((foot[0] - 0.025, foot[0] + 0.025), (foot[1] - 0.025, foot[1] + 0.025), (foot[2] + 0.2, foot[2] + 0.75)), plain=True)
    if level == 0:
        # Beams under the ceiling and pilasters along both walls.
        for index in range(first, last):
            for step in range(5):
                middle = tuple(p + (q - p) * (step + 0.5) / 5 for p, q in zip(COVERED[index], COVERED[index + 1]))
                left, right = ring(middle, normals[index], [(0.5 - middle[2], CLEARANCE + 0.05), (middle[3] - 0.5, CLEARANCE + 0.05)])
                structure.add("soffit_concrete", beam(left, right, 0.4, 0.14), plain=True)
                for reach in (0.72 - middle[2], middle[3] - 0.72):
                    structure.add("station_concrete", beam(*ring(middle, normals[index], [(reach, -0.6), (reach, CLEARANCE)]), 0.25, 0.45, normals[index]), plain=True)
    return structure


def portal(name, number, wall, openings, top, level, columns=()):
    """Face of the covered section. Wall and openings: reaches to the right of the axis."""
    structure = Structure(name, level)
    station, right = COVERED[number], directions()[number]
    outwards = scale((right[1], -right[0], 0), 1 if number else -1)
    pushed = lambda outline: loft([outline, [add(point, scale(outwards, 0.6)) for point in outline]])
    edges = [wall[0], *(value for opening in openings for value in opening), wall[1]]
    for low, high in zip(edges[::2], edges[1::2]):
        structure.add("station_concrete", pushed(ring(station, right, [(low, -0.8), (high, -0.8), (high, CLEARANCE), (low, CLEARANCE)])))
    structure.add("station_concrete", pushed(ring(station, right, [(wall[0], CLEARANCE), (wall[1], CLEARANCE), (wall[1], top), (wall[0], top)])))
    if level == 2:
        return structure
    left, end = (add(ring(station, right, [(reach, top)])[0], scale(outwards, 0.3)) for reach in wall)
    for height in (0.35, 0.7, 1.05):
        structure.add(STEEL, beam(add(left, (0, 0, height)), add(end, (0, 0, height)), 0.05, 0.05))
    count = round((wall[1] - wall[0]) / 2)
    for index in range(count + 1):
        foot = tuple(p + (q - p) * index / count for p, q in zip(left, end))
        structure.add(STEEL, box((foot[0] - 0.035, foot[0] + 0.035), (foot[1] - 0.035, foot[1] + 0.035), (top, top + 1.07)))
    for depth, reach in columns:
        foot = add(ring(station, right, [(reach, -0.6)])[0], scale(outwards, -depth))
        structure.add("station_concrete", beam(foot, (foot[0], foot[1], CLEARANCE), 0.7, 1.4, right))
    return structure


def covered_section(level):
    parts = [covered_part(f"covered_{index + 1}", *ends, level) for index, ends in enumerate(((0, 5), (5, 10), (10, 16), (16, 19)))]
    north = portal("covered_north_portal", 0, (-15.0, 12.0), [(-7.6, 4.0)], 7.0, level)
    south = portal("covered_south_portal", 19, (-27.0, 9.0), [(-13.6, -4.3), (-3.5, 5.9)], 6.6, level, [(6, -3.9), (12, -3.9)])
    return parts[0].assembly(*parts[1:], north, south)


MODELS = {"montpellier_walkway": walkway, "montpellier_car_park": car_park, "montpellier_covered_section": covered_section}
