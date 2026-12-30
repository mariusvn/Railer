"""Roof between the cabs: wells of the pantographs, radiator block, high voltage equipment.

The front half carries the 25 kV pantograph, the rear one that of 1,500 V.
"""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolt, bolts, chamfered_box, rod, spindle, tube
from .locomotive_dimensions import *

SIDES = (-1, 1)
UP = (0, 0, 1)
WORKS, FLOOR, STEEL, METAL = "roof_works", "roof_floor", "roof_steel", "roof_metal"
BAYS = 6
SLATS = 13


def insulator(mesh, x, y, bottom, top, radius=92, sheds=None, material="porcelain", level=0):
    height = top - bottom
    sheds = sheds or max(2, round(height / 52))
    spindle(mesh, "galvanised", (x, y, bottom), (x, y, top), [(0, radius * 0.92), (12, radius * 0.92), (16, radius * 0.62), (30, radius * 0.6)], 16)
    if level:
        spindle(mesh, material, (x, y, bottom), (x, y, top), [(20, radius * 0.8), (height, radius * 0.7)], 10)
        return
    profile, pitch = [(26, radius * 0.5)], (height - 52) / sheds
    for index in range(sheds):
        z = 26 + index * pitch
        if detail_shapes.is_lean:
            profile += [(z + pitch * 0.14, radius * 0.52), (z + pitch * 0.38, radius)]
        else:
            profile += [(z + pitch * 0.12, radius * 0.52), (z + pitch * 0.3, radius), (z + pitch * 0.46, radius * 0.98), (z + pitch * 0.95, radius * 0.52)]
    spindle(mesh, material, (x, y, bottom), (x, y, top), [*profile, (height - 22, radius * 0.48)], 18)
    spindle(mesh, "galvanised", (x, y, bottom), (x, y, top), [(height - 26, radius * 0.56), (height - 4, radius * 0.56), (height, radius * 0.48)], 16)


def well(mesh, level):
    """Floor and edges of the well behind the front cab. Turned round for the rear one."""
    start, end = CAB_JOINT, -RADIATOR_END
    for side in SIDES:
        edge = half_width(ROOF_EDGE)
        section = [(edge, ROOF_EDGE), (WELL_HALF_WIDTH, WELL_EDGE), (WELL_HALF_WIDTH - 12, WELL_EDGE - 14), (WELL_HALF_WIDTH - 12, WELL_FLOOR)]
        for index, ((xa, za), (xb, zb)) in enumerate(zip(section, section[1:])):
            points = [(side * xa, start, za), (side * xa, end, za), (side * xb, end, zb), (side * xb, start, zb)]
            mesh.patch(METAL if index < 2 else WORKS, points if side > 0 else points[::-1])
    mesh.polygon(FLOOR, [(-WELL_HALF_WIDTH, start, WELL_FLOOR), (WELL_HALF_WIDTH, start, WELL_FLOOR), (WELL_HALF_WIDTH, end, WELL_FLOOR), (-WELL_HALF_WIDTH, end, WELL_FLOOR)])
    if level or detail_shapes.is_lean:
        return
    # Overlapping sheets, screws and drains of the floor.
    for x in (-690, -230, 230, 690):
        chamfered_box(mesh, FLOOR, (x - 16, x + 16), (start, end), (WELL_FLOOR - 2, WELL_FLOOR + 14), 5)
    for y in range(round(start) + 240, round(end), 620):
        mesh.box(FLOOR, (-985, 985), (y - 24, y + 24), (WELL_FLOOR, WELL_FLOOR + 7), without=("bottom",))
        bolts(mesh, "galvanised", [(x, y, WELL_FLOOR + 7) for x in (-900, -560, -400, -90, 90, 400, 560, 900)], UP, 22, 12)
    for side in SIDES:
        for y in range(round(start) + 130, round(end), 430):
            bolt(mesh, "galvanised", (side * (WELL_HALF_WIDTH + 60), y, WELL_EDGE - 14), (side * 0.24, 0, 1), 16, 6, washer=False)
        for y in range(round(start) + 300, round(end), 560):
            mesh.prism(WORKS, "y", [(side * 996, WELL_FLOOR), (side * 996, WELL_EDGE - 30), (side * 930, WELL_FLOOR)], (y - 5, y + 5))
    # Gangboard of expanded metal beside the cab.
    grid = (start + 40, start + 300)
    for index in range(12):
        x = -930 + index * 34
        mesh.box(STEEL, (x, x + 8), grid, (WELL_FLOOR + 60, WELL_FLOOR + 84), without=("bottom",))
    for index in range(8):
        y = grid[0] + index * 37
        mesh.box(STEEL, (-930, -548), (y, y + 6), (WELL_FLOOR + 60, WELL_FLOOR + 82), without=("bottom",))


def radiator(mesh, level):
    """Block over the machine room: slatted slopes on both sides, in six bays."""
    low, high = (half_width(ROOF_EDGE), ROOF_EDGE + 6), (RADIATOR_HALF_WIDTH, RADIATOR_TOP)
    run, rise = low[0] - high[0], high[1] - low[1]
    length = math.hypot(run, rise)
    first, last = -RADIATOR_END + 200, RADIATOR_END - 200
    at = lambda y, share, depth=0: (low[0] - run * share - depth * rise / length, y, low[1] + rise * share - depth * run / length)
    half = FacetMesh()
    if level == 2:
        half.patch("radiator_slat", [at(first, 0), at(last, 0), at(last, 1), at(first, 1)])
    else:
        half.patch("louvre_shadow", [at(first, 0, 74), at(last, 0, 74), at(last, 1, 74), at(first, 1, 74)])
        for index in range(BAYS + 1):
            y = first + (last - first) * index / BAYS
            box = [[at(y + a, share, d) for a, d in ((-9, 70), (9, 70), (9, -6), (-9, -6))] for share in (0.01, 0.99)]
            half.closed("roof_metal", [box[0][::-1], box[1], *([box[0][k], box[0][(k + 1) % 4], box[1][(k + 1) % 4], box[1][k]] for k in range(4))])
        for bay in range(BAYS):
            a, b = (first + (last - first) * (bay + k) / BAYS for k in (0, 1))
            for index in range(SLATS):
                share = (index + 0.35) / SLATS
                wave = 5 * math.sin(bay * 2.1 + index * 1.3) if level == 0 else 0
                stops = [a + 9, (a + b) / 2, b - 9] if level == 0 and not detail_shapes.is_lean else [a + 9, b - 9]
                for p, q in zip(stops, stops[1:]):
                    bend = lambda y: wave if a + 20 < y < b - 20 else 0
                    top = [at(p, share + 0.052, 2 + bend(p)), at(q, share + 0.052, 2 + bend(q))]
                    bottom = [at(p, share - 0.012, 58 + bend(p)), at(q, share - 0.012, 58 + bend(q))]
                    half.patch("radiator_slat", [top[0], bottom[0], bottom[1], top[1]])
                    half.patch("radiator_slat", [top[1], bottom[1], bottom[0], top[0]])
                    half.patch("radiator_slat", [at(p, share + 0.046, 0 + bend(p)), at(q, share + 0.046, 0 + bend(q)), top[1], top[0]])
    # Light frames at both ends, then their partitions.
    for sign in SIDES:
        inner, outer = sign * (RADIATOR_END - 200), sign * RADIATOR_END
        points = [at(inner, 0, -8), at(outer, 0, -8), at(outer - sign * 60, 1, -8), at(inner, 1, -8)]
        half.patch("roof_metal", points if sign > 0 else points[::-1])
        side_points = [at(inner, 0, -8), at(inner, 1, -8), at(inner, 1, 74), at(inner, 0, 74)]
        half.patch("roof_metal", side_points if sign > 0 else side_points[::-1])
        if level == 0:
            bolts(half, "galvanised", [at(sign * (RADIATOR_END - 30), share, -8) for share in (0.1, 0.5, 0.9)], (rise, 0, run), 17, 6, washer=False)
    mesh.add(half).add(half.mirrored())
    x, z = high
    mesh.polygon("roof_metal", [(-x, -RADIATOR_END + 60, z + 4), (x, -RADIATOR_END + 60, z + 4), (x, RADIATOR_END - 60, z + 4), (-x, RADIATOR_END - 60, z + 4)])
    for sign in SIDES:
        y = sign * RADIATOR_END
        wall = [(-low[0], y, low[1]), (-WELL_HALF_WIDTH, y, WELL_FLOOR), (WELL_HALF_WIDTH, y, WELL_FLOOR), (low[0], y, low[1]), (x, y - sign * 60, z + 4), (-x, y - sign * 60, z + 4)]
        mesh.patch("roof_works", wall if sign < 0 else wall[::-1])
        if level == 0:
            for px in (-420, 0, 420):
                chamfered_box(mesh, "roof_works", (px - 14, px + 14), sorted((y, y + sign * 22)), (WELL_FLOOR, 4080), 3)
    if level == 0 and not detail_shapes.is_lean:
        for index in range(BAYS + 1):
            y = first + (last - first) * index / BAYS
            chamfered_box(mesh, "roof_metal", (-x, x), (y - 20, y + 20), (z + 2, z + 12), 3)
            bolts(mesh, "galvanised", [(px, y, z + 12) for px in (-520, -170, 170, 520)], UP, 16, 6, washer=False)


def bus_bar(mesh, points, radius=17):
    tube(mesh, "roof_metal", points, radius, 12, 4)


def alternating_current(mesh, level):
    """Front well: main circuit breaker, surge arrester, transformer inlet."""
    z = WELL_FLOOR
    # Breaker: two horizontal porcelains in a frame, on an upright one.
    y = -2960
    insulator(mesh, 330, y, z, z + 330, 100, 6, level=level)
    chamfered_box(mesh, "motor_cast", (230, 430), (y - 90, y + 90), (z + 326, z + 470), 16)
    for shift in (-105, 105):
        start, end = (240, y + shift * 0.9, z + 300), (-260, y + shift * 0.9, z + 300)
        ribs = [(20, 50)]
        for index in range(6):
            a = 40 + index * 58
            ribs += [(a, 54), (a + 12, 98), (a + 24, 98), (a + 48, 54)]
        spindle(mesh, "porcelain", start, end, ribs if level == 0 else [(20, 80), (420, 80)], 18)
        spindle(mesh, "motor_cast", start, end, [(400, 96), (412, 104), (500, 104), (540, 88), (556, 50)], 20)
    if level == 0:
        chamfered_box(mesh, WORKS, (-190, 220), (y - 190, y - 172), (z + 190, z + 410), 5)
        bolts(mesh, "galvanised", [(x, y - 190, z + b) for x in (-160, 190) for b in (220, 380)], (0, -1, 0), 26, 14)
        for x in (276, 384):
            tube(mesh, "galvanised", [(x, y - 40, z + 460), (x, y - 40, z + 560), (x, y + 40, z + 560), (x, y + 40, z + 460)], 10, 8, 2)
        rod(mesh, "galvanised", (300, y - 60, z + 505), (300, y + 240, z + 520), 9, 8)
        rod(mesh, "galvanised", (330, y - 60, z + 495), (330, y + 240, z + 505), 9, 8)
    # Surge arrester and the box where the cable goes down.
    insulator(mesh, 640, -3560, z, z + 400, 90, 7, level=level)
    chamfered_box(mesh, WORKS, (430, 860), (-4620, -4090), (z, z + 250), 10)
    chamfered_box(mesh, METAL, (410, 880), (-4640, -4070), (z + 250, z + 266), 4)
    if level == 0:
        spots = [(x, y) for x in (435, 545, 645, 745, 855) for y in (-4615, -4095)] + [(x, y) for x in (435, 855) for y in (-4485, -4355, -4225)]
        bolts(mesh, "galvanised", [(x, y, z + 266) for x, y in spots], UP, 24, 14)
        spindle(mesh, METAL, (645, -4400, z + 264), (645, -4400, z + 284), [(0, 88), (12, 88), (20, 76)], 24)
        chamfered_box(mesh, "buffer_red", (560, 730), (-4240, -4140), (z + 266, z + 268.5), 1)
    spindle(mesh, "white_insulator", (640, -4080, z + 190), (640, -3860, z + 190), [(0, 60)] + [v for k in range(4) for v in ((16 + k * 44, 46), (26 + k * 44, 78), (38 + k * 44, 78), (52 + k * 44, 46))] + [(200, 40), (220, 40)], 16)
    bus_bar(mesh, [(640, -3870, z + 190), (640, -3760, z + 210), (640, -3640, z + 380), (640, -3560, z + 410)])
    bus_bar(mesh, [(640, -3560, z + 415), (560, -3380, z + 440), (420, -3160, z + 470), (330, -3040, z + 450)])
    # Disconnector of the pantograph on its three supports.
    for px, py in ((-640, -2860), (-640, -3300)):
        insulator(mesh, px, py, z, z + 340, 88, 6, level=level)
    chamfered_box(mesh, "roof_metal", (-680, -600), (-3340, -2820), (z + 340, z + 372), 6)
    bus_bar(mesh, [(-640, -3300, z + 372), (-640, -3700, z + 330), (-560, -4300, z + 260), (-500, -4600, z + 240)])
    bus_bar(mesh, [(-640, -2860, z + 372), (-480, -2780, z + 390), (-280, -2860, z + 330)])


def direct_current(mesh, level):
    """Rear well, for 1,500 V: spark gap on its eight-sided plate, spring drive, inlet. `y` counted as in the front well."""
    z = WELL_FLOOR
    plate = [(560 + 300 * math.cos(math.radians(22.5 + 45 * k)), -3520 + 300 * math.sin(math.radians(22.5 + 45 * k))) for k in range(8)]
    mesh.prism(METAL, "z", plate, (z, z + 34))
    insulator(mesh, 560, -3520, z + 34, z + 380, 82, 6, level=level)
    if level == 0:
        ring = [(560 + 262 * math.cos(math.radians(45 * k + 12)), -3520 + 262 * math.sin(math.radians(45 * k + 12))) for k in range(8)] + [(560 + 200 * math.cos(math.radians(60 * k)), -3520 + 200 * math.sin(math.radians(60 * k))) for k in range(6)]
        bolts(mesh, "galvanised", [(x, y, z + 34) for x, y in ring], UP, 30, 24)
        spindle(mesh, METAL, (560, -3520, z + 34), (560, -3520, z + 50), [(0, 150), (12, 150), (16, 120)], 24)
        tube(mesh, "galvanised", [(560, -3520, z + 392), (520, -3600, z + 410), (430, -3760, z + 408), (380, -3830, z + 330)], 13, 10, 4)
        tube(mesh, "rubber", [(700, -3640, z + 60), (820, -3760, z + 210), (840, -3850, z + 160), (840, -3860, z + 10)], 17, 10, 5)
    bus_bar(mesh, [(560, -3520, z + 385), (600, -3300, z + 330), (610, -3000, z + 330), (460, -2780, z + 400), (330, -2700, z + 420)], 21)
    # Breaker beside the radiators, with its horizontal porcelain.
    insulator(mesh, 330, -2760, z, z + 330, 104, 5, level=level)
    chamfered_box(mesh, "motor_cast", (220, 440), (-2880, -2650), (z + 330, z + 470), 14)
    for x in (-60, 130):
        ribs = [v for k in range(5) for v in ((20 + k * 60, 58), (32 + k * 60, 104), (46 + k * 60, 104), (70 + k * 60, 58))]
        spindle(mesh, "porcelain", (x, -2640, z + 270), (x, -3010, z + 270), ribs if level == 0 else [(20, 84), (320, 84)], 18)
    chamfered_box(mesh, "roof_metal", (-220, 230), (-3060, -3010), (z + 150, z + 390), 8)
    spindle(mesh, "motor_cast", (-60, -3050, z + 270), (-60, -3170, z + 270), [(0, 128), (14, 128), (18, 104), (96, 98), (116, 60)], 24)
    if level == 0:
        bolts(mesh, "galvanised", [(x, -3060, z + b) for x in (-190, 200) for b in (180, 360)], (0, -1, 0), 30, 18)
        for x in (270, 390):
            tube(mesh, "galvanised", [(x, -2840, z + 460), (x, -2840, z + 556), (x, -2690, z + 556), (x, -2690, z + 460)], 10, 8, 2)
    for px, py in ((-640, -2900), (-640, -4300)):
        insulator(mesh, px, py, z, z + 300, 88, 5, level=level)
    bus_bar(mesh, [(-640, -2900, z + 306), (-640, -3600, z + 320), (-640, -4300, z + 306), (-560, -4650, z + 230)], 21)
    # Closed box of the air drive, with a warning plate.
    chamfered_box(mesh, WORKS, (520, 800), (-4700, -4380), (z, z + 170), 10)


def equipment(level):
    """Fixed roof: everything but the arms of the pantographs."""
    from . import pantographs

    mesh = FacetMesh()
    front, rear = FacetMesh(), FacetMesh()
    for half in (front, rear):
        well(half, level)
    if level < 2:
        alternating_current(front, level)
        direct_current(rear, level)
        front.add(pantographs.base(level))
        rear.add(pantographs.base(level))
        for half in (front, rear):
            # Horn beside the hood, and air pipe along the edge.
            tube(half, "galvanised", [(-940, CAB_JOINT + 60, WELL_FLOOR + 40), (-945, -4600, WELL_FLOOR + 50), (-940, -2700, WELL_FLOOR + 40)], 13, 8, 2)
    radiator(mesh, level)
    return mesh.add(front).add(rear.half_turned())
