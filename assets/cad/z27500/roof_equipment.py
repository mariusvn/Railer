"""Tanks, compressors, brake resistors, air conditioning and cables of the roof, in full detail.

The shapes of the tanks, of the compressors and of the hoods come from photos of a roof. The places
along the cars are estimated, see roof.py.
"""

import math

from .detail_shapes import bolt, bolts, chamfered_box, coil_spring, corrugated_hose, rod, spindle, tube
from .train_dimensions import *

DARK, METAL, STEEL = "roof_dark", "roof_metal", "roof_steel"
SIDES = (-1, 1)
UP = (0, 0, 1)


def simple_hood(mesh, start, end, top, half=1010, chamfer=230, material=METAL):
    outline = [(-half, ROOF_DECK), (half, ROOF_DECK), (half, top - 170), (half - chamfer, top), (chamfer - half, top), (-half, top - 170)]
    mesh.prism(material, "y", outline, (start, end))


def fan(mesh, s, top, radius=430):
    """Extractor: collar with its fixing lugs, round wire guard, blades below."""
    collar = [(top - 2, radius), (top + 50, radius), (top + 56, radius - 6), (top + 50, radius - 14), (top - 2, radius - 14)]
    mesh.turned(METAL, "z", (0, s, 0), collar, 32)
    turns = [2 * math.pi * k / 32 for k in range(32)]
    mesh.patch(DARK, [((radius - 14) * math.cos(t), s + (radius - 14) * math.sin(t), top + 1) for t in turns])
    for index in range(7):
        first = 2 * math.pi * index / 7
        corners = ((80, 0, 30), (radius - 40, 0.12, 34), (radius - 40, 0.62, 10), (80, 0.75, 6))
        mesh.patch(STEEL, [(r * math.cos(first + turn), s + r * math.sin(first + turn), top + z) for r, turn, z in corners])
    spindle(mesh, STEEL, (0, s, top), (0, s, top + 40), [(0, 92), (34, 92), (40, 80)], 18, is_open=True)
    for ring in range(1, 8):
        r = 60 + ring * (radius - 74) / 7
        mesh.turned("roof_grille", "z", (0, s, 0), [(top + 50, r - 3), (top + 56, r), (top + 50, r + 3)], 20)
    for index in range(8):
        a, b = math.cos(math.pi * index / 4), math.sin(math.pi * index / 4)
        rod(mesh, "roof_grille", (62 * a, s + 62 * b, top + 47), ((radius - 6) * a, s + (radius - 6) * b, top + 47), 4, 4)
        bolt(mesh, "galvanised", (radius * a, s + radius * b, top + 28), (a, b, 0), 18, 9, washer=False)
    spindle(mesh, METAL, (0, s, top + 44), (0, s, top + 60), [(0, 66), (12, 66), (16, 60)], 18)


def side_grille(mesh, side, first, last, half, top, chamfer):
    """Screwed frame with bars on the slope of a hood."""
    slope = math.hypot(chamfer, 170)
    outwards = (side * 170 / slope, 0, chamfer / slope)

    def point(y, share, lift):
        x, z = half - chamfer * share, top - 170 + 170 * share
        return side * x + outwards[0] * lift, y, z + outwards[2] * lift

    def quad(material, start, end, low, high, lift, second_lift=None):
        second_lift = lift if second_lift is None else second_lift
        corners = [point(start, low, lift), point(end, low, lift), point(end, high, second_lift), point(start, high, second_lift)]
        mesh.patch(material, corners if side > 0 else corners[::-1])

    quad("body_seam", first, last, 0.14, 0.86, 1)
    for start, end, low, high in ((first - 24, last + 24, 0.05, 0.14), (first - 24, last + 24, 0.86, 0.95), (first - 24, first, 0.14, 0.86), (last, last + 24, 0.14, 0.86)):
        quad(METAL, start, end, low, high, 6)
        quad(METAL, start, end, low - 0.004, low, 0, 6)
    count = round((last - first) / 46)
    for index in range(1, count):
        y = first + (last - first) * index / count
        quad("roof_grille", y - 5, y + 5, 0.14, 0.86, 5)
    for share in (0.38, 0.62):
        quad("roof_grille", first, last, share - 0.02, share + 0.02, 4)
    for y in (first - 12, last + 12):
        for share in (0.09, 0.91):
            bolt(mesh, "galvanised", point(y, share, 5), outwards, 14, 7, washer=False)


def hood(mesh, start, end, top, grilles=(), fans=(), half=1010, chamfer=230):
    """Air conditioning unit: folded sheets with overlapping joints, screws, covers and eye bolts."""
    simple_hood(mesh, start, end, top, half, chamfer)
    count = max(2, round((end - start) / 1400))
    section = [(half + 5, ROOF_DECK + 40), (half + 5, top - 168), (half - chamfer + 2, top + 5), (chamfer - half - 2, top + 5), (-half - 5, top - 168), (-half - 5, ROOF_DECK + 40)]
    for index in range(count + 1):
        y = start + (end - start) * index / count
        first, last = max(start - 3, y - 26), min(end + 3, y + 26)
        for (x0, z0), (x1, z1) in zip(section, section[1:]):
            mesh.patch(METAL, [(x0, first, z0), (x0, last, z0), (x1, last, z1), (x1, first, z1)])
        if all(abs(y - other) > 470 for other in fans):
            bolts(mesh, "galvanised", [(x, min(max(y, start + 14), end - 14), top + 4) for x in range(-700, 701, 350)], UP, 15, 7, washer=False)
        for side in SIDES:
            chamfered_box(mesh, STEEL, sorted((side * half, side * (half + 46))), (y - 34, y + 34), (ROOF_DECK, ROOF_DECK + 60), 6)
    for side in SIDES:
        screws = round((end - start) / 260)
        bolts(mesh, "galvanised", [(side * (half - chamfer - 30), start + 100 + index * 260, top) for index in range(screws)], UP, 15, 7, washer=False)
        for first, last in grilles:
            side_grille(mesh, side, first, last, half, top, chamfer)
        for y in (start + 160, end - 160):
            eye_bolt(mesh, "galvanised", side * (half - chamfer - 90), y, top, 26, 7)
    for y in fans:
        fan(mesh, y, top)
    # Access covers between the fans.
    for index in range(count):
        y = start + (end - start) * (index + 0.5) / count
        if any(abs(y - other) < 780 for other in fans):
            continue
        chamfered_box(mesh, METAL, (-420, 420), (y - 300, y + 300), (top, top + 12), 5)
        bolts(mesh, "galvanised", [(x, y + shift, top + 12) for x in (-380, 0, 380) for shift in (-270, 270)], UP, 16, 8)
        for x in (-160, 160):
            tube(mesh, "galvanised", [(x - 50, y, top + 10), (x - 46, y, top + 34), (x + 46, y, top + 34), (x + 50, y, top + 10)], 6, 6, 2)


def eye_bolt(mesh, material, x, y, base, radius, thickness):
    ring = [(x, y + radius * math.cos(math.radians(a)), base + thickness + radius * 1.4 * math.sin(math.radians(a))) for a in range(0, 181, 30)]
    tube(mesh, material, ring, thickness, 7, 1)


def brake_resistor(mesh, start, end):
    """Cage of braking resistors, the tallest equipment of a motor car: strips behind wires."""
    low, top, half, slope = 3560, TOP_HEIGHT - 17, 880, 130
    length = end - start
    for x in (-half, -half / 3, half / 3, half):
        line = [(x, start, low), (x, start + slope, top), (x, end - slope, top), (x, end, low)]
        for a, b in zip(line, line[1:]):
            rod(mesh, STEEL, a, b, 17, 4)
    for share in (0, 1 / 3, 2 / 3, 1):
        y = start + slope + share * (length - 2 * slope)
        rod(mesh, STEEL, (-half, y, top), (half, y, top), 14, 4)
        for side in SIDES:
            rod(mesh, STEEL, (side * half, start + share * length, low), (side * half, y, top), 15, 4)
    for side in SIDES:
        rod(mesh, STEEL, (side * half, start, low), (side * half, end, low), 22, 4)
        for index in range(3):
            pitch = (length - 2 * slope) / 3
            rod(mesh, STEEL, (side * half, start + slope + index * pitch, low), (side * half, start + slope + (index + 1) * pitch, top), 9, 4)
        for index in range(9):
            z = low + 36 + index * 44
            inset = slope * (z - low) / (top - low)
            rod(mesh, "roof_grille", (side * (half + 8), start + inset, z), (side * (half + 8), end - inset, z), 4, 3)
    for index in range(18):
        x = -half + 60 + index * (2 * half - 120) / 17
        rod(mesh, "roof_grille", (x, start + slope, top + 10), (x, end - slope, top + 10), 4, 3)
    # Banks of resistor strips on insulating rods.
    for row in range(3):
        y0 = start + 170 + row * (length - 340) / 3
        y1 = y0 + (length - 340) / 3 - 60
        for index in range(17):
            x = -800 + index * 100
            mesh.box("resistor_strip", (x - 3, x + 3), (y0, y1), (low + 70, top - 46), without=("bottom",))
        for y in (y0 + 30, y1 - 30):
            rod(mesh, "insulator_brown", (-830, y, low + 110), (830, y, low + 110), 20, 8)
        for x in (-805, 805):
            mesh.box("copper_bar", (x - 5, x + 5), (y0, y1), (top - 76, top - 46))
    chamfered_box(mesh, STEEL, (-half, half), (start + 20, end - 20), (low - 24, low + 6), 6)
    for x in (-820, 0, 820):
        for y in (start + 90, end - 90):
            spindle(mesh, "insulator_brown", (x, y, ROOF_DECK), (x, y, low), [(0, 34), (24, 34), (30, 56), (44, 36), (62, 56), (76, 36), (94, 56), (108, 34), (140, 34)], 12)


def reservoir(mesh, start, end, x, radius):
    """Air tank with dished ends, weld seams, straps and drain cock."""
    z = ROOF_DECK + radius + 40
    length = end - start
    ends = [(0, radius * 0.4), (radius * 0.12, radius * 0.74), (radius * 0.28, radius * 0.92), (radius * 0.46, radius)]
    spindle(mesh, STEEL, (x, start, z), (x, end, z), ends + [(length - along, r) for along, r in reversed(ends)], 28)
    for y in (start + radius * 0.5, (start + end) / 2, end - radius * 0.5):
        spindle(mesh, STEEL, (x, y - 7, z), (x, y + 7, z), [(0, radius), (4, radius + 5), (10, radius + 5), (14, radius)], 28)
    for y in (start + 330, end - 330):
        spindle(mesh, "galvanised", (x, y - 26, z), (x, y + 26, z), [(0, radius + 5), (52, radius + 5)], 28)
        for side in SIDES:
            foot = [(x + side * (radius + 60), ROOF_DECK), (x + side * (radius + 50), ROOF_DECK + 90), (x + side * (radius + 8), z), (x + side * (radius - 14), z), (x + side * radius * 0.5, ROOF_DECK)]
            mesh.prism(STEEL, "y", foot, (y - 8, y + 8))
            chamfered_box(mesh, STEEL, sorted((x + side * radius * 0.45, x + side * (radius + 90))), (y - 45, y + 45), (ROOF_DECK, ROOF_DECK + 14), 4)
            bolt(mesh, "galvanised", (x + side * (radius + 70), y, ROOF_DECK + 14), UP, 26, 15)
    tube(mesh, STEEL, [(x, end - 10, z), (x + 20, end + 90, z), (x + 90, end + 190, z - radius * 0.8), (x + 180, end + 330, ROOF_DECK + 40)], 20, 9, 4)
    spindle(mesh, "brass", (x, end - 14, z), (x, end + 30, z), [(0, 32), (28, 32), (30, 24), (44, 24)], 6)


def compressor(mesh, x, y, side):
    """Two-cylinder compressor with cooling fins, its motor and its fan cowl. The motor is on `side`."""
    z = ROOF_DECK + 40
    chamfered_box(mesh, "motor_cast", (x - 120, x + 120), (y - 130, y + 130), (z, z + 150), 18)
    for lean in (-62, 62):
        top, bottom = (x + lean * 1.9, y, z + 420), (x + lean, y, z + 140)
        length = math.dist(top, bottom)
        fins = [(0, 58)]
        for index in range(6):
            a = 24 + index * (length - 70) / 6
            fins += [(a, 58), (a, 88), (a + 13, 88), (a + 13, 58)]
        spindle(mesh, DARK, bottom, top, [*fins, (length - 34, 62), (length - 34, 84), (length, 84), (length + 4, 70)], 12)
        bolts(mesh, "galvanised", [(top[0] + a, y + b, top[2] + 2) for a, b in ((-47, -47), (47, -47), (47, 47), (-47, 47))], UP, 18, 12, washer=False)
    motor = [(0, 90), (10, 112), (20, 112)]
    for rib in range(5):
        a = 30 + rib * 45
        motor += [(a, 104), (a, 118), (a + 20, 118), (a + 20, 104)]
    motor += [(262, 112), (264, 122), (330, 122), (342, 108)]
    height = z + 110
    spindle(mesh, "motor_cast", (x, y + side * 130, height), (x, y + side * 480, height), motor, 16)
    for ring in (28, 52, 76, 98):
        spindle(mesh, DARK, (x, y + side * 471, height), (x, y + side * 480, height), [(0, ring - 3), (6, ring), (7, ring - 3)], 16)
    chamfered_box(mesh, "motor_cast", (x - 50, x + 50), sorted((y + side * 200, y + side * 300)), (z + 216, z + 270), 8)
    corrugated_hose(mesh, "conduit", [(x + 118, y, z + 440), (x + 210, y + side * 60, z + 460), (x + 250, y + side * 180, z + 300), (x + 220, y + side * 260, z + 110)], 30, 34, 8)
    spindle(mesh, "marking_yellow", (x - 118, y + 20, z + 420), (x - 118, y + 20, z + 500), [(0, 24), (20, 24), (24, 42), (70, 42), (78, 34)], 14)
    corrugated_hose(mesh, "steel_braid", [(x - 100, y - side * 60, z + 180), (x - 190, y - side * 140, z + 160), (x - 260, y - side * 120, z + 60)], 17, 26, 7, depth=0.05)


def compressor_group(mesh, start):
    """Rack of compressed air: compressors, drying towers, valves, small auxiliary compressor."""
    z = ROOF_DECK
    for y in (start + 60, start + 560, start + 940):
        mesh.box(STEEL, (-880, 880), (y - 40, y + 40), (z, z + 12), without=("bottom",))
        mesh.box(STEEL, (-880, 880), (y - 5, y + 5), (z + 10, z + 60))
        bolts(mesh, "galvanised", [(x, y + 24, z + 12) for x in (-840, -280, 280, 840)], UP, 24, 14)
    compressor(mesh, -560, start + 260, 1)
    compressor(mesh, 560, start + 660, -1)
    for x in (-130, 100):
        spindle(mesh, STEEL, (x, start + 260, z + 60), (x, start + 260, z + 480), [(0, 102), (6, 108), (360, 108), (382, 98), (398, 70), (414, 40), (420, 24)], 24)
        spindle(mesh, "galvanised", (x, start + 260, z + 180), (x, start + 260, z + 200), [(0, 111), (20, 111)], 24)
        chamfered_box(mesh, "marking_white", (x - 34, x + 34), (start + 149, start + 153), (z + 250, z + 340), 1)
        spindle(mesh, "marking_yellow" if x < 0 else DARK, (x, start + 260, z + 470), (x, start + 260, z + 510), [(0, 38), (30, 38), (40, 24)], 14)
    chamfered_box(mesh, "motor_cast", (-230, 210), (start + 150, start + 370), (z + 60, z + 130), 10)
    for index in range(6):
        x = -190 + index * 76
        chamfered_box(mesh, DARK, (x - 24, x + 24), (start + 90, start + 150), (z + 66, z + 150), 6)
        spindle(mesh, "brass", (x, start + 92, z + 100), (x, start + 66, z + 100), [(0, 14), (14, 14), (16, 9), (26, 9)], 6)
        tube(mesh, "conduit", [(x, start + 68, z + 100), (x + 10, start + 20, z + 60), (x + 30, start - 60, z + 26)], 9, 6, 3)
    for x in (-250, 232):
        tube(mesh, "label_red", [(x, start + 160, z + 140), (x + 10, start + 130, z + 190), (x + 40, start + 120, z + 210)], 8, 6, 3)
    chamfered_box(mesh, METAL, (300, 480), (start + 60, start + 150), (z + 60, z + 330), 8)
    chamfered_box(mesh, "marking_yellow", (350, 430), (start + 57.5, start + 60.5), (z + 190, z + 270), 1)
    # Copper cooling coil and the auxiliary compressor of the pantograph.
    y, x = start + 800, -330
    coil_spring(mesh, "copper_bar", (x, y), z + 70, z + 190, 74, 8, 5, 6, 14)
    spindle(mesh, METAL, (x + 160, y + 40, z + 130), (x + 520, y + 40, z + 130), [(0, 40), (16, 70), (344, 70), (360, 40)], 18)
    spindle(mesh, "motor_cast", (x + 170, y - 120, z + 90), (x + 466, y - 120, z + 90), [(0, 60), (8, 72), (200, 72), (210, 50), (290, 50), (296, 40)], 18)
    for points in (
        [(-130, start + 260, z + 490), (-60, start + 330, z + 520), (60, start + 400, z + 470), (200, start + 560, z + 430), (440, start + 660, z + 470)],
        [(100, start + 260, z + 490), (150, start + 340, z + 510), (40, start + 520, z + 380), (-260, start + 640, z + 280)],
        [(-740, start + 100, z + 70), (-820, start + 400, z + 50), (-800, start + 900, z + 60), (-600, start + 1040, z + 40)],
    ):  # fmt: skip
        tube(mesh, "galvanised", points, 13, 8, 5)


def cable_tray(mesh, start, end, x_positions):
    """Cables laid on the deck, clamped every so often."""
    for index, x in enumerate(x_positions):
        wave = [(x + 9 * math.sin(k * 1.7 + index), start + (end - start) * k / 8, ROOF_DECK + 26) for k in range(9)]
        tube(mesh, "conduit", wave, 17 + 3 * (index % 3), 5, 1)
    low, high = min(x_positions) - 34, max(x_positions) + 34
    for y in range(round(start) + 200, round(end) - 60, 700):
        chamfered_box(mesh, "galvanised", (low, high), (y - 14, y + 14), (ROOF_DECK + 40, ROOF_DECK + 50), 3)
        bolts(mesh, "galvanised", [(low + 10, y, ROOF_DECK + 50), (high - 10, y, ROOF_DECK + 50)], UP, 16, 8, washer=False)


def jumper_cables(mesh, end, direction):
    """Cables that cross to the next car in open loops, with their sockets on the end of the roof."""
    y = lambda reach: end + direction * reach
    chamfered_box(mesh, STEEL, (-620, 620), sorted((y(-60), y(-30))), (ROOF_DECK, ROOF_DECK + 170), 6)
    for index in range(8):
        x = -525 + index * 150
        spindle(mesh, METAL, (x, y(-34), ROOF_DECK + 100), (x, y(40), ROOF_DECK + 100), [(0, 48), (16, 48), (18, 36), (50, 36), (54, 30), (74, 30)], 12)
        path = [(x, y(20), ROOF_DECK + 100), (x + 8, y(90), ROOF_DECK + 120), (x + 14, y(170), ROOF_DECK + 230), (x + 16, y(HALF_GANGWAY + 6), ROOF_DECK + 262)]
        corrugated_hose(mesh, "conduit", path, 25, 34, 7)
        tube(mesh, "conduit", [(x, y(-60), ROOF_DECK + 100), (x, y(-150), ROOF_DECK + 80), (x * 0.9, y(-330), ROOF_DECK + 26)], 22, 6, 3)


def lifting_eyes(mesh, positions):
    for y in positions:
        for x in (-1080, 1080):
            chamfered_box(mesh, STEEL, (x - 45, x + 45), (y - 60, y + 60), (ROOF_DECK, ROOF_DECK + 18), 5)
            eye_bolt(mesh, "marking_yellow", x, y, ROOF_DECK + 8, 34, 10)


def high_voltage(mesh):
    """Circuit breaker, surge arrester and bus bar between the pantograph and the traction circuits."""
    z = ROOF_DECK
    for x_range, y_range, height in (((-900, -250), (2300, 3300), 330), ((220, 850), (2200, 3000), 250)):
        chamfered_box(mesh, METAL, x_range, y_range, (z, z + height), 14)
        chamfered_box(mesh, METAL, (x_range[0] - 16, x_range[1] + 16), (y_range[0] - 16, y_range[1] + 16), (z + height - 26, z + height - 10), 5)
        middle = sum(x_range) / 2, sum(y_range) / 2
        bolts(mesh, "galvanised", [(middle[0] + a, middle[1] + b, z + height) for a in (-280, 0, 280) for b in (-360, 0, 360)], UP, 18, 9)
    supports = ((-575, 2560, z + 330, 3860), (-575, 3040, z + 330, 3860), (0, 3360, z, 3790), (0, 4300, z, 3790), (0, 5250, z, 3790), (535, 2420, z + 250, 3790), (535, 2780, z + 250, 3790))
    for x, y, bottom, top in supports:
        insulator(mesh, x, y, top, bottom)
        spindle(mesh, "copper_bar", (x, y, top - 2), (x, y, top + 38), [(0, 30), (24, 30), (30, 18), (40, 18)], 10)
    tube(mesh, "copper_bar", [(-575, 2560, 3885), (-575, 3040, 3885), (-300, 3300, 3850), (0, 3360, 3815), (0, 4300, 3815), (0, 5250, 3815), (0, 5700, 3700), (60, 6050, 3560)], 15, 10, 3)
    tube(mesh, "copper_braid", [(535, 2780, 3812), (420, 3050, 3830), (200, 3250, 3790), (0, 3360, 3815)], 11, 8, 4)
    tube(mesh, "copper_braid", [(535, 2780, 3812), (560, 2600, 3850), (535, 2420, 3812)], 11, 8, 4)
    # Surge arrester with its counter.
    insulator(mesh, 520, 3500, 3830, z, 9)
    spindle(mesh, METAL, (520, 3500, 3826), (520, 3500, 3850), [(0, 40), (18, 40), (24, 30)], 14)
    tube(mesh, "copper_braid", [(520, 3500, 3850), (380, 3440, 3870), (180, 3380, 3830), (0, 3360, 3815)], 9, 7, 4)
    chamfered_box(mesh, STEEL, (620, 740), (3440, 3560), (z, z + 110), 8)
    # Air pipe of the pantograph, with its cock.
    tube(mesh, "galvanised", [(-300, 3340, z + 40), (-420, 3800, z + 30), (-420, 5600, z + 30), (-300, 6300, z + 60)], 11, 7, 3)
    chamfered_box(mesh, "label_red", (-460, -380), (3900, 3924), (z + 44, z + 56), 4)
    for y in (4200, 4900, 5500):
        chamfered_box(mesh, "galvanised", (-450, -390), (y - 12, y + 12), (z, z + 46), 4)


def insulator(mesh, x, y, top, bottom=ROOF_DECK, count=None):
    """Brown porcelain with sheds, between two metal caps."""
    height = top - bottom
    count = count or max(2, round(height / 62))
    spindle(mesh, "galvanised", (x, y, bottom), (x, y, top), [(0, 62), (12, 62), (16, 50), (30, 50)], 12)
    spindle(mesh, "galvanised", (x, y, bottom), (x, y, top), [(height - 22, 46), (height - 4, 46), (height, 40)], 12)
    profile, pitch = [(26, 40)], (height - 48) / count
    for index in range(count):
        z = 26 + index * pitch
        profile += [(z + pitch * 0.2, 42), (z + pitch * 0.34, 84), (z + pitch * 0.5, 80), (z + pitch * 0.92, 42)]
    spindle(mesh, "insulator_brown", (x, y, bottom), (x, y, top), [*profile, (height - 20, 40)], 12)
