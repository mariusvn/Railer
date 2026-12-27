"""Fittings of the front of a motor car: lamps, gaskets, joints, wiper, coupler recess, roof cap.

`y` is the distance from the coupler face. Halves are modelled on the left side, then mirrored.
"""

import math

from ..shared.facets import cross, subtract, unit
from .body_shape import PANEL_HALF_WIDTH, corner_depth, front_edge, front_panel, nose_half_width
from .detail_shapes import bolt, chamfered_box, corrugated_hose, rod, rounded_outline, shifted, spindle, tube
from .exterior import horizontal_seam, rounded_moulding, window_frame
from .lettering import stroke, text
from .train_dimensions import *


def on_nose(s, z, depth=0):
    """Side of the nose at a distance from the coupler face, round corner included."""
    share = (s - front_edge(z)) / corner_depth(z)
    turn = math.acos(1 - min(max(share, 0), 1))
    x = PANEL_HALF_WIDTH + (nose_half_width(z) - PANEL_HALF_WIDTH) * math.sin(turn)
    return x - depth * math.sin(turn), s + depth * math.cos(turn), z


def on_panel(x, z, depth=0):
    """Front panel, `depth` behind its skin."""
    step = 5
    dy = front_edge(z + step) - front_edge(z - step)
    length = math.hypot(dy, 2 * step)
    a, b, c = front_panel(z, x)
    return a, b + depth * 2 * step / length, c - depth * dy / length




def lamp(mesh, surface, centre, lens_position, border, housing, fill, is_tail):
    """Deep round bowl, screwed bezel, and either a mirror with its bulb or a set of red diodes."""
    x, z = centre
    sides = 32
    circle = [(math.cos(2 * math.pi * k / sides), math.sin(2 * math.pi * k / sides)) for k in range(sides)]
    rim = [surface(x + 152 * c, z + 152 * d) for c, d in circle]
    fill(mesh, housing, border, rim, centre)

    def ring(radius, y):
        return [(x + radius * c, y, z + radius * d) for c, d in circle]

    def joined(material, first, second):
        for index in range(sides):
            following = (index + 1) % sides
            mesh.patch(material, [first[index], first[following], second[following], second[index]])

    lip = [tuple(a + (b - a) * 0.05 for a, b in zip(p, q)) for p, q in zip(rim, ring(136, lens_position))]
    joined(housing, rim, lip)
    joined("lamp_bowl", lip, ring(136, lens_position))
    front = lens_position - 12
    for material, outer, inner in (
        ("window_gasket", (136, lens_position), (128, lens_position - 2)), ("gutter_aluminium", (128, lens_position - 2), (126, front)),
        ("gutter_aluminium", (126, front), (112, front)), ("gutter_aluminium", (112, front), (108, front + 8)),
    ):  # fmt: skip
        joined(material, ring(*outer), ring(*inner))
    for index in range(6):
        turn = 2 * math.pi * (index + 0.5) / 6
        spindle(mesh, "galvanised", (x + 119 * math.cos(turn), front + 1, z + 119 * math.sin(turn)), (x + 119 * math.cos(turn), front - 3, z + 119 * math.sin(turn)), [(0, 5), (4, 4)], 6, is_open=True)
    if is_tail:
        mesh.patch("tail_light", ring(108, front + 8))
        for row in range(-4, 5):
            for column in range(-4, 5):
                a, b = (column + 0.5 * (row % 2)) * 23, row * 20
                if math.hypot(a, b) > 96:
                    continue
                base = [(x + a + 9 * math.cos(t), front + 7.6, z + b + 9 * math.sin(t)) for t in (math.pi * k / 3 for k in range(6))]
                for k in range(6):
                    mesh.polygon("tail_light", [base[k], base[(k + 1) % 6], (x + a, front + 4, z + b)])
        return
    dish = [(108, front + 8), (100, front + 22), (78, front + 42), (48, front + 54), (22, front + 58)]
    rings = []
    for radius, y in dish:
        # Flutes: every other point is a little deeper.
        rings.append([(x + radius * c, y + (0 if k % 2 or radius > 105 else 5), z + radius * d) for k, (c, d) in enumerate(circle)])
    for first, second in zip(rings, rings[1:]):
        joined("lamp_reflector", first, second)
    mesh.patch("headlight", rings[-1])
    spindle(mesh, "headlight", (x, front + 58, z), (x, front + 10, z), [(0, 13), (30, 13), (40, 10), (46, 4)], 12, is_open=True)


def nose_angle_at(s, z):
    """Turn of the round corner in degrees at a distance from the coupler face. Past the corner it
    goes on at one degree every 12 mm, so that lines have even steps everywhere."""
    share = (s - front_edge(z)) / corner_depth(z)
    if share > 1:
        return 90 + (share - 1) * corner_depth(z) / 12
    return math.degrees(math.acos(1 - max(share, 0)))


def turned_place(angle, z):
    """Point of the nose and the direction out of it."""
    turn = math.radians(min(angle, 90))
    s = front_edge(z) + corner_depth(z) * (1 - math.cos(turn)) + max(angle - 90, 0) * 12
    x = PANEL_HALF_WIDTH + (nose_half_width(z) - PANEL_HALF_WIDTH) * math.sin(turn)
    return (x, s, z), (math.sin(turn), -math.cos(turn), 0)


def ribbon(mesh, material, places, width, lift=2):
    """Flat strip of constant width along (point, direction outwards) places."""
    rows = []
    for index, (point, outwards) in enumerate(places):
        before, after = places[max(index - 1, 0)][0], places[min(index + 1, len(places) - 1)][0]
        sideways = unit(cross(outwards, unit(subtract(after, before))))
        middle = shifted(point, outwards, lift)
        rows.append((shifted(middle, sideways, -width / 2), shifted(middle, sideways, width / 2)))
    for (a, b), (c, d) in zip(rows, rows[1:]):
        mesh.patch(material, [a, c, d, b])


def seam(mesh, points, width=6):
    """Joint along (s, z) points of the nose, cut finely enough to follow it."""
    places = [turned_place(nose_angle_at(*points[0]), points[0][1])]
    for (first, low), (last, high) in zip(points, points[1:]):
        a, b = nose_angle_at(first, low), nose_angle_at(last, high)
        count = max(1, round(abs(b - a) / 6), round(abs(high - low) / 80))
        for k in range(1, count + 1):
            z = low + (high - low) * k / count
            is_on_side = min(a, b) > 30
            angle = nose_angle_at(first + (last - first) * k / count, z) if is_on_side else a + (b - a) * k / count
            places.append(turned_place(angle, z))
    ribbon(mesh, "body_seam", places, width)


def panel_line(mesh, points, width, place):
    """Joint along (x, z) points of the front panel or of the roof cap."""
    dense = [points[0]]
    for first, second in zip(points, points[1:]):
        count = max(1, round(math.dist(first, second) / 90))
        dense += [tuple(a + (b - a) * k / count for a, b in zip(first, second)) for k in range(1, count + 1)]
    stroke(mesh, "body_seam", place, dense, width)


def nose_screw(mesh, s, z, size=9, place=on_nose):
    outer, inner = place(s, z, -2.5), place(s, z, 2)
    spindle(mesh, "galvanised", inner, outer, [(0, size), (3.2, size), (4.5, size * 0.75)], 8, is_open=True)


def lamp_housing_edge():
    """Almond-shaped joint around the headlamp, from the front panel to its point on the side."""
    points = []
    for z in range(1490, 1893, 18):
        share = abs((z - 1690) / 200)
        points.append((front_edge(z) + 1010 * math.sqrt(max(0, 1 - share**1.7)), z))
    return points


def half_nose_details(mesh):
    seam(mesh, lamp_housing_edge(), 7)
    seam(mesh, [(front_edge(z), z) for z in range(1480, 3921, 60)], 5)
    seam(mesh, [(front_edge(1342), 1342), (900, 1342), (2000, 1336), (3550, 1330)], 13)
    seam(mesh, [(front_edge(1478), 1478), (700, 1480), (1000, 1490)], 6)
    seam(mesh, [(2000, 1330), (1980, 1100), (1950, 930), (1850, 640), (1700, 420), (1640, 300)], 11)
    seam(mesh, [(2920, 1326), (2900, 940)], 8)
    for s, z in ((620, 1290), (900, 1290), (1300, 1290), (1880, 1290), (1870, 960), (1700, 560), (2060, 1290), (2500, 1290), (2060, 960), (1960, 640), (2840, 1290), (2820, 980), (2980, 1290), (3480, 1290), (3480, 980), (1480, 1690), (1380, 1420), (2100, 1420), (3000, 1420)):  # fmt: skip
        nose_screw(mesh, s, z)
    # Slots of the lifting eyes, in their frames.
    for s, z, height in ((980, 1420, 92), (1650, 1240, 120)):
        points = [on_nose(s + a, z + b, -2.4) for a, b in ((-28, -height / 2), (28, -height / 2), (28, height / 2), (-28, height / 2))]
        mesh.patch("galvanised", points)
        mesh.patch("body_seam", [on_nose(s + a, z + b, -3.4) for a, b in ((-8, -height / 2 + 12), (8, -height / 2 + 12), (8, height / 2 - 10), (-8, height / 2 - 10))])
    # Round hole of the jack, and the hatch of the brake isolating cock.
    s, z = 2480, 810
    outer, inner = [[on_nose(s + r * math.cos(math.pi * k / 12), z + r * math.sin(math.pi * k / 12), d) for k in range(24)] for r, d in ((56, -2), (44, -4))]
    for k in range(24):
        mesh.patch("galvanised", [outer[k], outer[(k + 1) % 24], inner[(k + 1) % 24], inner[k]])
    mesh.patch("body_seam", inner)
    hatch = [(2060, 560), (2300, 560), (2300, 800), (2060, 800), (2060, 560)]
    seam(mesh, hatch, 5)
    text(mesh, on_nose, 2180, 720, 24, "ISOLEMENT", "marking_white")
    text(mesh, on_nose, 2180, 684, 24, "FREIN", "marking_white")
    nose_screw(mesh, 2180, 592, 13)
    # Cab window: frame, drip rail, and the removable panel below it.
    window_frame(mesh, CAB_WINDOW, 1, on_nose, (46, 46, 46), has_slots=False)
    first, last, low, high = CAB_WINDOW
    x = nose_half_width(high + 74)
    mesh.prism("window_frame", "y", [(x - 6, high + 58), (x + 26, high + 54), (x + 28, high + 62), (x + 4, high + 78), (x - 8, high + 80)], (first - 80, last + 80))
    panel = [(first - 40, 1500), (last + 40, 1500), (last + 40, low - 54), (first - 40, low - 54), (first - 40, 1500)]
    seam(mesh, panel, 6)
    for s in (first - 10, (first + last) / 2, last + 10):
        for z in (1530, 1960, 2360):
            nose_screw(mesh, s, z, 8)
    for s, low, high in ((2250, 1400, 1720), (3330, 1400, 1700)):
        seam(mesh, [(s - 130, low + 80), (s + 130, low + 80), (s + 130, high), (s - 130, high), (s - 130, low + 80)], 5)
        nose_screw(mesh, s, low + 112, 12)
    # Bracket that holds the edge of the front panel.
    chamfered_box(mesh, "gutter_aluminium", (716, 792), (356, 372), (1386, 1474), 6)
    bolt(mesh, "galvanised", (752, 356, 1428), (0, -1, 0), 34, 16)
    # Edge of the skirt around the coupler.
    edge = [(PANEL_HALF_WIDTH - 2, front_edge(z) + 4, z) for z in (430, 520, 640, 780, 930, 1100, 1300, 1468)]
    tube(mesh, "window_gasket", edge, 7, 6, 2)


def panel_details(mesh):
    """On the front panel, both halves."""
    across_panel = lambda s, z, depth=0: on_panel(s, z, depth)
    line = lambda points, width: panel_line(mesh, points, width, across_panel)
    line([(-798, 1862), (798, 1862)], 8)
    line([(-798, 2015), (798, 2015)], 15)
    for x in (-250, 250):
        line([(x, 2024), (x, 2338)], 7)
    line([(-798, 2342), (798, 2342)], 7)
    for x in (-215, 215, -770, 770, -285, 285):
        for z in (2052, 2310):
            nose_screw(mesh, x, z, 9, across_panel)
    for x in (-760, 760, -380, 380):
        nose_screw(mesh, x, 1500, 9, across_panel)
    # Empty oval badge and a data plate.
    oval = [(112 * math.cos(t), 1936 + 46 * math.sin(t)) for t in (2 * math.pi * k / 28 for k in range(29))]
    stroke(mesh, "gutter_aluminium", lambda s, z, depth: on_panel(s, z, -3), oval, 9)
    plate = [(-660, 1908), (-540, 1908), (-540, 1968), (-660, 1968)]
    mesh.patch("gutter_aluminium", [on_panel(x, z, -3) for x, z in plate])
    for x in (-648, -552):
        for z in (1918, 1958):
            nose_screw(mesh, x, z, 6, lambda s, up, depth=0: on_panel(s, up, depth - 3))
    # Rubber and trim around the windscreen.
    for half_width, low, high, radius, material, lift in ((772, 2368, 3486, 11, "window_gasket", -1), (704, 2388, 3440, 5, "window_gasket", 1)):
        outline = [(-half_width, low), (half_width, low), (half_width, high), (-half_width, high), (-half_width, low)]
        for (a, b), (c, d) in zip(outline, outline[1:]):
            count = 10
            tube(mesh, material, [on_panel(a + (c - a) * k / count, b + (d - b) * k / count, lift) for k in range(count + 1)], radius, 6, 1)
    # Brow that sends the rain to the sides.
    brow = [on_panel(x, 3520 - 14 * (x / 790) ** 2, -10) for x in range(-790, 791, 158)]
    tube(mesh, "window_frame", brow, 17, 8, 1)
    # Lower lip of the panel.
    for first, last in ((-790, 0), (0, 790)):
        points = [on_panel(x, 1476, 0) for x in (first, (first + last) / 2, last)]
        back = [(x, y + 60, z - 6) for x, y, z in points]
        for k in range(2):
            mesh.patch("gutter_aluminium", [points[k + 1], points[k], back[k], back[k + 1]])
    # Washer jets.
    for x in (-120, 120):
        chamfered_box(mesh, "window_gasket", (x - 14, x + 14), (on_panel(x, 2362)[1] - 14, on_panel(x, 2362)[1] + 6), (2358, 2374), 4)


def cap_height(x, y):
    """Height of the roof cap: the front panel up to its end, then level."""
    low, high = 3500, 3935
    for _ in range(24):
        middle = (low + high) / 2
        low, high = (middle, high) if on_panel(x, middle)[1] < y else (low, middle)
    return on_panel(x, low)[2]


def cap_details(mesh):
    """Roof cap: antennas, whistle, lifting points, joint in front of the shroud."""
    base = cap_height(-234, 2675)
    fin = [(2560, base), (2790, base + 14), (2768, base + 62), (2716, base + 70), (2660, base + 54)]
    mesh.prism("window_gasket", "x", fin, (-246, -222))
    chamfered_box(mesh, "roof_metal", (-276, -192), (2550, 2800), (base - 24, base + 10), 6)
    base = cap_height(180, 2450)
    spindle(mesh, "roof_metal", (180, 2450, base - 14), (180, 2450, base + 60), [(0, 74), (24, 74), (26, 52), (40, 52), (42, 66), (62, 60), (68, 30)], 20)
    base = cap_height(-60, 3180)
    chamfered_box(mesh, "marking_white", (-110, -10), (3120, 3240), (base - 6, base + 22), 9)
    for x in (-560, 560):
        for y in (2560, 3400):
            top = cap_height(x, y)
            spindle(mesh, "galvanised", (x, y, top - 8), (x, y, top + 5), [(0, 30), (11, 30), (13, 26)], 14, is_open=True)
            spindle(mesh, "body_seam", (x, y, top + 4), (x, y, top + 6), [(0, 15), (2, 15)], 10, is_open=True)
    panel_line(mesh, [(-780, 3080), (780, 3080)], 6, lambda x, y, depth=0: (x, y, cap_height(x, y) - depth))
    # Two horns on the shroud, turned to the front.
    for x, length in ((330, 330), (440, 260)):
        bell = [(0, 62), (6, 64), (30, 44), (80, 26), (length - 60, 14), (length - 56, 32), (length, 32)]
        spindle(mesh, "roof_metal", (x, 3420, 3978), (x, 3420 + length, 3978), [(d, r * 0.62) for d, r in bell], 16)
        chamfered_box(mesh, "roof_equipment", (x - 20, x + 20), (3420 + length * 0.55, 3420 + length * 0.55 + 40), (3930, 3966), 4)


def recess_details(mesh, end):
    """Steelwork, cables and pipes seen around the coupler."""
    for y, z in ((560, 1360), (900, 1290)):
        chamfered_box(mesh, "underframe_grey", (-636, 636), (y, y + 26), (z, z + 60), 5)
        chamfered_box(mesh, "underframe_grey", (-636, 636), (y + 20, y + 80), (z, z + 10), 3)
        for x in (-520, -260, 260, 520):
            bolt(mesh, "galvanised", (x, y, z + 32), (0, -1, 0), 24, 14)
    chamfered_box(mesh, "underframe_grey", (-630, 630), (end - 130, end - 6), (880, 960), 10)
    chamfered_box(mesh, "underframe_grey", (-210, 210), (end - 220, end - 100), (840, 1190), 16)
    for x in (-180, 180):
        for z in (880, 960, 1080, 1150):
            bolt(mesh, "galvanised", (x, end - 220, z), (0, -1, 0), 32, 20)
    for side in (-1, 1):
        for y in (1080, 1400):
            chamfered_box(mesh, "underframe_grey", sorted((side * 600, side * 640)), (y, y + 24), (430, 1170), 4)
        chamfered_box(mesh, "underframe_grey", sorted((side * 430, side * 620)), (end - 260, end - 20), (1000, 1180), 10)
        for index in range(4):
            x = side * (300 + 42 * index)
            tube(mesh, "conduit", [(x, end - 8, 1130 - 26 * index), (x, end - 260, 1120 - 30 * index), (x + side * 60, end - 460, 1040 - 40 * index), (x + side * 90, end - 330, 820 - 30 * index), (x + side * 60, end - 8, 700)], 15, 7, 4)
        spindle(mesh, "dirty_steel", (side * 470, end - 420, 560), (side * 470, end - 30, 560), [(0, 40), (16, 70), (370, 70), (388, 40)], 16)
        rod(mesh, "galvanised", (side * 600, 700, 1210), (side * 600, end - 10, 1210), 13, 8)
        chamfered_box(mesh, "marking_white", sorted((side * 634, side * 638)), (820, 960), (1010, 1120), 1)


WIPER_PARK = ((-400, 2405), (-392, 2620), (-384, 2835), (-376, 3050))


def wiper_parts(mesh, on_glass):
    """Two arms like a parallelogram, a jointed blade carrier, its rubber and the washer hoses.
    Local origin: the pivot. `on_glass(x, z, lift)` is a point in front of the windscreen."""
    foot = lambda x, z, lift: on_glass(x, z + 2285, lift)
    chamfered_box(mesh, "wiper_arm", (-74, 74), (-6, 26), (-60, 52), 12)
    for x, z in ((0, 0), (52, -14)):
        spindle(mesh, "gutter_aluminium", (x, 14, z), (x, -52, z), [(0, 32), (14, 32), (20, 24), (58, 24), (66, 14)], 16)
        bolt(mesh, "galvanised", (x, -50, z), (0, -1, 0), 26, 12)
    head = on_glass(-392, 2742, 62)
    for (x, z), offset, radius in (((0, 0), 0, 11), ((52, -14), 46, 9)):
        elbow = on_glass(-176 + offset, 2545, 66)
        tip = shifted(head, (1, 0, 0.35), offset * 0.72)
        path = [(x, -40, z), tuple((a + b) / 2 for a, b in zip((x, -40, z), elbow)), elbow, tip]
        tube(mesh, "wiper_arm", path, radius, 8, 4)
        spindle(mesh, "wiper_arm", (x, -40, z), path[1], [(-10, 21), (60, 19), (150, 13)], 10)
        spindle(mesh, "galvanised", shifted(tip, (0, 1, -0.5), 16), shifted(tip, (0, -1, 0.5), 16), [(0, 11), (36, 11)], 10)
    start, end = foot(-60, 90, 44), on_glass(-150, 2500, 58)
    spindle(mesh, "spring_steel", start, end, [(6 * k, 9 if k % 2 else 6) for k in range(int(math.dist(start, end) / 6))], 7)
    chamfer = [on_glass(-400 + 20 * k / 3, 2470 + 460 * k / 3, 46) for k in range(4)]
    tube(mesh, "wiper_arm", chamfer, 9, 6, 2)
    blade = [on_glass(x, z, 30) for x, z in WIPER_PARK]
    tube(mesh, "wiper_arm", blade, 9, 6, 3)
    rubber = [on_glass(x, z, 14) for x, z in WIPER_PARK]
    tube(mesh, "rubber", rubber, 8, 4, 3)
    for share in (0.12, 0.38, 0.62, 0.88):
        z = 2405 + 645 * share
        x = -400 + 24 * share
        spindle(mesh, "wiper_arm", on_glass(x, z, 22), on_glass(x, z, 48), [(0, 12), (26, 9)], 8)
    for shift, end_z in ((14, 2600), (-16, 2880)):
        hose = [foot(30, 20, 30), on_glass(-120 + shift, 2470, 84), on_glass(-250 + shift, 2640, 104), on_glass(-340 + shift, 2720, 90), on_glass(-388, end_z, 40)]
        tube(mesh, "rubber", hose, 4, 5, 4)
