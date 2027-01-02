"""Leclerc tank and VAB, on the heavy flat wagon. Their front is towards -Y, their wheels on the origin. Dimensions:
REFERENCES.md. `camouflage` becomes three colours in painting.py."""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, loft, rod, spindle, tube
from .running_gear import SIDES

CAMO, TRACK, RUBBER = "camouflage", "track_steel", "hose_rubber"


def chock(mesh, side_range, y, height, direction):
    """Wooden wedge against a wheel or a track."""
    mesh.prism("deck_wood_pale", "x", [(y, 0), (y + direction * 420, 0), (y, height)], side_range)


def chain(mesh, start, end):
    rod(mesh, "dirty_steel", start, end, 14, 5)


def outline_ring(points, z):
    """Right half of an outline seen from above, from the front to the rear, closed with its mirror."""
    return [(x, y, z) for x, y in points] + [(-x, y, z) for x, y in points[::-1]]


def leclerc(level):
    mesh, is_lean = FacetMesh(), detail_shapes.is_lean
    # Hull between the tracks, then the wide upper part above them.
    hull = [(-3440, 1130), (-3330, 1000), (-2700, 500), (2950, 500), (3440, 950), (3440, 1540), (-1500, 1540)]
    mesh.prism(CAMO, "x", hull, (-1080, 1080))
    for side in SIDES:
        mesh.prism(CAMO, "x", [(-3440, 1130), (-3440, 1010), (3300, 1160), (3440, 1160), (3440, 1540), (-1500, 1540)], across(side, 1070, 1715))
        track(mesh, side, level)
        if level == 2:
            mesh.box(CAMO, across(side, 1715, 1800), (-3200, 3000), (560, 1480))
            continue
        # Heavy skirts at the front, light ones behind, and the rubber below.
        for y0, y1, outer in ((-3200, -2230, 1800), (-2210, -1240, 1800), (-1220, 480, 1775), (500, 2950, 1775)):
            mesh.box(CAMO, across(side, 1715, outer), (y0, y1), (760, 1490))
        mesh.box(RUBBER, across(side, 1745, 1765), (-3150, 2900), (540, 760), without=("top",))
        mesh.box(RUBBER, across(side, 1060, 1790), (-3520, -3400), (880, 1160))
        if level == 0:
            # Headlights, tow hooks and the exhaust grille.
            chamfered_box(mesh, CAMO, across(side, 1180, 1500), (-3120, -2960), (1180, 1360), 12)
            mesh.box("marking_white", across(side, 1380, 1480), (-3126, -3120), (1210, 1320))
            mesh.box("plate_orange", across(side, 1210, 1340), (-3126, -3120), (1220, 1310))
            chamfered_box(mesh, "wagon_black", across(side, 1180, 1700), (3000, 3452), (1180, 1530), 10)
            spindle(mesh, "dirty_steel", (side * 800, -3400, 980), (side * 800, -3520, 960), [(0, 50), (60, 50), (120, 30)], 8)
            chain(mesh, (side * 800, -3500, 960), (side * 1400, -4900, 20))
            chain(mesh, (side * 800, 3440, 900), (side * 1400, 4600, 20))
            chock(mesh, across(side, 1100, 1680), -2330, 330, -1)
            chock(mesh, across(side, 1100, 1680), 2420, 330, 1)
    turret(mesh, level)
    if not is_lean:
        for x in (-900, -300, 300, 900):
            mesh.box("wagon_black", (x - 240, x + 240), (2250, 3050), (1540, 1552), without=("bottom",))
        for side in SIDES:
            for y in (-2700, -1700, -800, 100, 900, 1750, 2550):
                bolts(mesh, CAMO, [(side * 1800 if y < -1240 else side * 1775, y + d, z) for d in (-300, 300) for z in (820, 1430)], (side, 0, 0), 34, 9)
            for z in (1130,):
                rod(mesh, CAMO, (side * 1776, 510, z), (side * 1776, 2940, z), 6, 6)
        mesh.box("plate_black", (-330, 150), (-3060, -3050), (860, 960))
    return mesh


def track(mesh, side, level):
    loop = [(-2050, 0), (2100, 0), (3060, 560), (3260, 830), (3060, 1100), (-2780, 1100), (-3090, 830), (-2980, 560)]
    if detail_shapes.is_lean or level:
        mesh.prism(TRACK, "x", loop if level < 2 else loop[::2], across(side, 1085, 1710))
    else:
        mesh.prism(TRACK, "x", [(y * 0.985, 20 + z * 0.965) for y, z in loop], across(side, 1100, 1695))
        for (ya, za), (yb, zb) in zip(loop, loop[1:] + loop[:1]):
            # Shoes, each with two rubber pads.
            length = math.dist((ya, za), (yb, zb))
            count = max(1, round(length / 155))
            dy, dz = (yb - ya) / length, (zb - za) / length
            for k in range(count):
                start, end = (k + 0.08) * length / count, (k + 0.92) * length / count
                for x0, x1, material in ((1085, 1710, TRACK), (1110, 1370, RUBBER), (1425, 1685, RUBBER)):
                    lift = 4 if material == RUBBER else 0
                    a = [(ya + dy * start + dz * d, za + dz * start - dy * d) for d in (-26, lift)]
                    b = [(ya + dy * end + dz * d, za + dz * end - dy * d) for d in (-26, lift)]
                    low, high = across(side, x0, x1)
                    loft(mesh, material, [[(low, *a[0]), (high, *a[0]), (high, *a[1]), (low, *a[1])], [(low, *b[0]), (high, *b[0]), (high, *b[1]), (low, *b[1])]])
    if level:
        return
    sides = 22 if detail_shapes.is_lean else 40
    for y, z, radius in (*((-1950 + 800 * k, 372, 350) for k in range(6)), (-2780, 800, 290), (2920, 810, 300)):
        profile = [(0, radius), (22, radius), (24, radius * 0.7), (4, radius * 0.62), (30, 90), (40, 80)]
        spindle(mesh, "wagon_black", (side * 1712, y, z), (side * 1812, y, z), profile, sides, is_open=True)


def turret(mesh, level):
    """Flat box with sloped cheeks, the sight of the gunner in front, that of the commander on the top."""
    plan = [(560, -1780), (1050, -1720), (1500, -700), (1500, 1500), (1180, 1900), (1180, 2560)]
    low = [(x * 0.84, y * 0.94 if y < 0 else y) for x, y in plan]
    top = [(x * 0.86 - 20, y * 0.9 if y < 0 else y - 20) for x, y in plan]
    if level == 2:
        plan, low, top = plan[::2], low[::2], top[::2]
    loft(mesh, CAMO, [outline_ring(points, z) for points, z in ((low, 1545), (plan, 1820), (plan, 2020), (top, 2300))])
    # Gun of 120 mm: mantlet, sleeve and barrel, 9.87 m from its mouth to the rear of the hull.
    sides = (12, 8, 6)[level] if detail_shapes.is_lean or level else 32
    spindle(mesh, CAMO, (0, -1500, 1950), (0, -6430, 2000), [(0, 190), (900, 165), (1500, 120), (3000, 118), (3010, 96), (4930, 92)], sides)
    if level == 2:
        return
    mesh.prism(CAMO, "x", [(-1600, 1680), (-2180, 1760), (-2180, 2130), (-1600, 2260)], (-330, 330))
    # Sights.
    chamfered_box(mesh, CAMO, (560, 1010), (-1620, -1000), (2230, 2480), 20)
    mesh.box("sight_glass", (620, 950), (-1628, -1620), (2280, 2430))
    spindle(mesh, CAMO, (-560, -350, 2280), (-560, -350, 2720), [(0, 330), (110, 300), (120, 215), (440, 205)], 14 if detail_shapes.is_lean else 32)
    mesh.box("sight_glass", (-660, -460), (-566, -545), (2460, 2640))
    if level:
        return
    for x, y in ((-560, 420), (620, 250)):
        spindle(mesh, CAMO, (x, y, 2285), (x, y, 2380), [(0, 350), (40, 350), (70, 310), (95, 300)], 14 if detail_shapes.is_lean else 32, is_open=True)
    chamfered_box(mesh, CAMO, (-1050, 1050), (1500, 2480), (2280, 2400), 20)
    mesh.box("wagon_black", (-1000, 1000), (2560, 2800), (1800, 2150))
    for side in SIDES:
        # Smoke launchers, aerials.
        mesh.prism(CAMO, "x", [(1480, 2050), (2050, 2050), (2050, 2290), (1480, 2240)], across(side, 1180, 1440))
        rod(mesh, "wagon_black", (side * 1050, 2250, 2390), (side * 1080, 2330, 3000), 9, 4)
        if not detail_shapes.is_lean:
            for k in range(5):
                spindle(mesh, "plate_black", (side * 1438, 1560 + k * 105, 2150), (side * 1446, 1560 + k * 105, 2152), [(0, 42), (8, 42)], 12)
    if not detail_shapes.is_lean:
        for side in SIDES:
            bolts(mesh, CAMO, [(side * 1500, y, z) for y in range(-600, 1500, 350) for z in (1850, 1990)], (side, 0, 0), 30, 8)
            mesh.box(CAMO, across(side, 1500, 1512), (-650, 400), (1835, 2005))


# ---------------------------------------------------------------- VAB
AXLES, TYRE = (-1375, 1615), 620


def vab(level):
    mesh = FacetMesh()
    # Sections from the front to the rear: height of the keel, of the widest line and of the roof.
    stations = [(-2990, 1440, 1520, 1600), (-2560, 950, 1560, 1770), (-2290, 690, 1560, 1880), (-2040, 600, 1560, 2190), (2950, 600, 1560, 2190), (3010, 1250, 1560, 1950)]
    rings = []
    for y, keel, widest, roof in stations:
        wide = 1180 if y < -2900 else 1245
        up = wide - (roof - widest) * 0.37
        rings.append([(-900, y, keel), (900, y, keel), (930, y, min(widest - 20, 1180)), (wide, y, widest), (up, y, roof), (-up, y, roof), (-wide, y, widest), (-930, y, min(widest - 20, 1180))])
    loft(mesh, CAMO, rings)
    sides = (32, 18, 8)[level] if detail_shapes.is_lean or level else 48
    for side in SIDES:
        for y in AXLES:
            tyre = [(0, TYRE - 40), (40, TYRE), (320, TYRE), (365, TYRE - 50), (372, 360)]
            if level == 2:
                tyre = [(0, TYRE), (365, TYRE)]
            spindle(mesh, RUBBER, (side * 880, y, TYRE), (side * 1252, y, TYRE), tyre, sides)
            if level < 2:
                spindle(mesh, CAMO, (side * 1240, y, TYRE), (side * 1340, y, TYRE), [(0, 372), (16, 366), (18, 180), (44, 160), (50, 70)], 20 if detail_shapes.is_lean else 48, is_open=True)
            if not detail_shapes.is_lean:
                for k in range(26):
                    angle = math.tau * k / 26
                    for x, turn in ((960, 0), (1130, 0.12)):
                        c, s = math.cos(angle + turn), math.sin(angle + turn)
                        centre = (side * x, y + (TYRE + 6) * c, TYRE + (TYRE + 6) * s)
                        loft(mesh, RUBBER, [[(centre[0] + a, centre[1] + r * c - t * s, centre[2] + r * s + t * c) for a, t in ((-80, -42), (80, -42), (80, 42), (-80, 42))] for r in (-14, 10)])
                bolts(mesh, "dirty_steel", [(side * 1257, y + 270 * math.cos(math.tau * k / 10), TYRE + 270 * math.sin(math.tau * k / 10)) for k in range(10)], (side, 0, 0), 34, 16)
            if level == 0:
                chock(mesh, across(side, 900, 1230), y - 560, 260, -1)
                chock(mesh, across(side, 900, 1230), y + 560, 260, 1)
        if level:
            continue
        # Box of tools between the wheels, mudguards, door and its window.
        chamfered_box(mesh, CAMO, across(side, 930, 1215), (-560, 800), (640, 1480), 16)
        lean = lambda height, out=0: side * (1245 - (height - 1560) * 0.37 + out)
        def leaf(material, y0, y1, z0, z1, out):
            face = [(lean(z0, out), y0, z0), (lean(z0, out), y1, z0), (lean(z1, out), y1, z1), (lean(z1, out), y0, z1)]
            mesh.patch(material, face if side > 0 else face[::-1])
        leaf("sight_glass", -1900, -1500, 1830, 2100, 6)
        for y0 in (620, 1430, 2230):
            leaf("plate_black", y0, y0 + 420, 1860, 2120, 5)
        if not detail_shapes.is_lean:
            leaf(CAMO, -1980, -1420, 1600, 2150, 3)
            for y0 in (590, 1400, 2200):
                leaf(CAMO, y0, y0 + 480, 1840, 2150, 9)
        screen = [(side * 90, -2285, 1905), (side * 1010, -2285, 1905), (side * 930, -2062, 2165), (side * 90, -2062, 2165)]
        lifted = [(x, y - 7, z + 6) for x, y, z in screen]
        mesh.patch("sight_glass", lifted if side > 0 else lifted[::-1])
        chamfered_box(mesh, CAMO, across(side, 620, 900), (-3040, -2960), (1470, 1590), 10)
        mesh.box("marking_white", across(side, 700, 820), (-3046, -3040), (1490, 1575))
        chain(mesh, (side * 760, -2700, 1000), (side * 1380, -3420, 20))
        chain(mesh, (side * 760, 2800, 1000), (side * 1380, 3420, 20))
        rod(mesh, "wagon_black", (side * 840, 2850, 2180), (side * 850, 2960, 2900), 8, 4)
    if level < 2:
        # Ring of the machine gun with its shield, hatches of the roof.
        spindle(mesh, CAMO, (-480, -1450, 2185), (-480, -1450, 2330), [(0, 430), (60, 430), (62, 380), (145, 370)], 12 if detail_shapes.is_lean else 32, is_open=True)
        for y0 in (200, 1350):
            mesh.box(CAMO, (-620, 620), (y0, y0 + 950), (2190, 2225), without=("bottom",))
    if level == 0:
        mesh.prism(CAMO, "y", [(-800, 2330), (-160, 2330), (-220, 2560), (-740, 2560)], (-1830, -1800))
        rod(mesh, "wagon_black", (-480, -1500, 2450), (-480, -2750, 2480), 20, 6)
        tube(mesh, CAMO, [(620, 2960, 1850), (980, 3080, 1700), (980, 3060, 1350)], 30, 6, 1)
        if not detail_shapes.is_lean:
            mesh.box("plate_black", (-700, 700), (-2960, -2955), (1120, 1250))
            bolts(mesh, CAMO, [(x, y, 2190) for x in (-800, 800) for y in range(-1900, 2900, 400)], (0, 0, 1), 26, 8)
    return mesh
