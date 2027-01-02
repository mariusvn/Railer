"""Fixed desk: seven panels, shelf under the windscreen, table, housing of the wheel, box of switches, radio, heater."""

import math

from shapely.geometry import Polygon

from ..bb26000.cab_controls import lens
from ..bb26000.sheets import Sheet
from ..bb63500.surfaces import facing
from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import at_height, bezel, cap, collar, disc, gauge, inset, knob, plate, rounded, screw, sphere, square_frame, stack
from ..z27500.detail_shapes import chamfered_box, spindle, swept, tube
from .cab_controls import ball_lever, on, tumbler
from .cab_frame import *
from .cab_prints import PRINTS

BROWN, BLACK, DASH, STEEL = "desk_brown", "fascia_black", "dash_black", "switch_steel"
SIDES = (-1, 1)
UP = lambda z: lambda x, y: (x, y, z)
LOW = TABLE - 84


def panels(mesh, level):
    """Seven sheets, each held by its screws, with a dark joint between two."""
    for name in NAMES:
        outline, sheet = SHAPES[name], FacetMesh()
        if level:
            sheet.polygon(BLACK, at_height(outline, 0))
        else:
            edge = inset(outline, 1.8)
            stack(sheet, BLACK, [at_height(outline, -5), at_height(edge, 0)])
            sheet.polygon(BLACK, at_height(edge, 0))
            for u, v in inset(outline, 11):
                screw(sheet, u, v, 0, 3.6)
        mesh.add(on(name, sheet))
    for name in NAMES:
        # What shows between two panels.
        (u0, v0), (u1, v1), (u2, v2), (u3, v3) = SHAPES[name]
        behind = FacetMesh()
        behind.patch("joint_shadow", [(u0 - 9, v0 - 6, -6), (u1 + 9, v1 - 6, -6), (u2 + 9, v2, -6), (u3 - 9, v3, -6)])
        mesh.add(on(name, behind))


def shelf(mesh, level):
    """Top behind the panels up to the windscreen, with its black edge, and the cheeks at both ends."""
    z, left, right = PANEL_TOP, HALF_WIDTH - LINING, RIGHT_END
    glass = lambda x: -(windscreen(x, z) - 98)
    outline = [*TOPS, (right, TOPS[-1][1] - 30), (right, glass(right)), (0, glass(0)), (1240, glass(1240)), (left, -7520), (left, TOPS[0][1])]
    Sheet(DASH, Polygon(outline).buffer(0)).build(mesh, UP(z + 10))
    # Its front edge behind the panes, seen from outside.
    for a, b in ((1240, 0), (0, right)):
        facing(mesh, DASH, [(a, glass(a) + 2, z + 10), (b, glass(b) + 2, z + 10), (b, glass(b) + 2, 2590), (a, glass(a) + 2, 2590)], (0, -1, 0))
    normals = offset_line(TOPS, 1)
    section = [(0, -5), (11, -3), (15, 4), (12, 12), (-10, 14), (-10, 10)] if level == 0 else [(0, -5), (15, 2), (-10, 14)]
    rings = [[(x + (a - x) * out, y + (b - y) * out, z + up) for out, up in section] for (x, y), (a, b) in zip(TOPS, normals)]
    for low, high in zip(rings, rings[1:]):
        for k in range(len(section) - 1):
            mesh.patch(DASH, [low[k], high[k], high[k + 1], low[k + 1]])
    facing(mesh, DASH, rings[-1], (-1, 0, 0))
    # Cheek at the right end, seen from the second seat.
    (fx, fy), (tx, ty) = FEET[-1], TOPS[-1]
    foot, top = (fx - 1, fy - 2), (tx - 1, ty - 2)
    facing(mesh, BROWN, [(*foot, TABLE), (*top, z + 10), (right, top[1] - 28, z + 10)], (-1, 0.5, 0))
    facing(mesh, BROWN, [(*foot, TABLE), (right, top[1] - 28, z + 10), (right, top[1] - 28, TABLE)], (-1, 0.5, 0))
    facing(mesh, BROWN, [(right, top[1] - 28, TABLE), (right, top[1] - 28, z + 10), (right, glass(right), z + 10), (right, glass(right), TABLE)], (-1, 0, 0))
    # The sheet that closes the left corner.
    a, b = FEET[0], TOPS[0]
    mesh.patch(BLACK, [(left + 2, a[1] + 40, TABLE), (a[0] - 6, a[1] - 9, TABLE), (b[0] - 6, b[1] - 9, z + 11), (left + 2, b[1] + 8, z + 11)])


def table(mesh, level):
    """Top of the desk and its front edge, a hand high, rounded at the top."""
    outline = [*TABLE_EDGE, (RIGHT_END, TOPS[-1][1] - 40), *[(x, y - 12) for x, y in FEET[::-1]], (HALF_WIDTH - LINING, FEET[0][1] + 30), (HALF_WIDTH - LINING, TABLE_EDGE[0][1])]
    Sheet(BROWN, Polygon(outline).buffer(0)).build(mesh, UP(TABLE))
    edge = [(HALF_WIDTH - LINING, TABLE_EDGE[0][1]), *TABLE_EDGE[1:]]
    normals = offset_line(edge, 1)
    section = [(0, 0), (7, -2), (11, -7), (12, -14), (12, -80), (6, -84), (-60, -84)] if level == 0 else [(0, 0), (12, -10), (12, -84), (-60, -84)]
    rings = [[(x + (a - x) * out, y + (b - y) * out, TABLE + up) for out, up in section] for (x, y), (a, b) in zip(edge, normals)]
    for low, high in zip(rings, rings[1:]):
        for k in range(len(section) - 1):
            mesh.patch(BROWN, [low[k], low[k + 1], high[k + 1], high[k]])
    facing(mesh, BROWN, [(RIGHT_END, y, z) for y, z in ((-7460, TABLE), (-6857, TABLE), (-6849, TABLE - 2), (-6845, TABLE - 7), (-6844, TABLE - 14), (-6844, TABLE - 80), (-6850, LOW), (-7460, LOW))], (-1, 0, 0))
    if level:
        return
    # Joint between the wing of the brakes and the rest, and what stands on the front edge.
    chamfered_box(mesh, "brushed_steel", (1159, 1165), (FEET[1][1] + 20, -6812), (TABLE - 1, TABLE + 1.6), 0.5)
    for x, y, finish in ((1060, -6826, "gate_brown"), (150, -6858, "gate_brown")):
        spindle(mesh, finish, (x, y, TABLE - 40), (x, y + 14, TABLE - 40), [(0, 19), (8, 19), (13, 15)], 24)
        mesh.box("joint_shadow", (x - 14, x + 14), (y + 12, y + 14.2), (TABLE - 41.5, TABLE - 38.5))
    for x, y in (SANDING, SANDING_OFF):
        chamfered_box(mesh, "module_black", (x - 23, x + 23), (y - 2, y + 9), (TABLE - 74, TABLE - 12), 1)
        spindle(mesh, "chrome", (x, y + 8, TABLE - 50), (x, y + 18, TABLE - 50), [(0, 18), (7, 18), (10, 14)], 26)


def console(mesh, level):
    """Plinth on the table, round housing inside the wheel, and the document rest on it, which is empty."""
    steps = 6 if level == 0 else 2
    plinth = FacetMesh()
    rings = [at_height(rounded(width, depth, radius, steps, -DRIVER, 7066), w) for width, depth, radius, w in ((444, 340, 50, -1), (440, 336, 48, 7), (424, 320, 42, 11))]
    stack(plinth, BLACK, rings)
    plinth.polygon(BLACK, rings[-1])
    mesh.add(on("table", plinth))
    sides = 44 if level == 0 else 14
    housing = FacetMesh()
    collar(housing, BLACK, 0, 0, [(-140, 144), (-112, 160), (-80, 176), (-60, 187), (-38, 182), (-24, 168), (-18, 150)], sides)
    disc(housing, BLACK, 0, 0, -18, 150, sides)
    mesh.add(on("console", housing))
    # Document rest: a plain wedge on the housing, with the slot of the scale in front.
    steps = 3 if level == 0 else 1
    wedge, low = FacetMesh(), -92
    rings = [at_height(rounded(w_, h, r, steps, 0, v), w) for w_, h, r, v, w in ((210, 200, 20, 4, low), (236, 250, 16, -12, -16), (242, 272, 14, -14, -8), (242, 272, 14, -14, -2), (238, 268, 12, -14, 0))]
    stack(wedge, "module_black", rings)
    wedge.polygon("module_black", rings[-1])
    mesh.add(on("lid", wedge))
    if level:
        return
    # Catches beside the lid, as on the photo.
    for u, v in ((-154, 24), (150, 40), (118, -100)):
        part = FacetMesh()
        plate(part, "module_black", 46, 62, 8, -44, 6, u, v, 3)
        plate(part, "gate_brown" if u > 0 else "satin_plastic", 34, 14, 4, 6, 15, u, v - 8, 2)
        mesh.add(on("console", part))


def switch_box(mesh, level):
    """Slanted box below the wheel: two rows of tumblers around their names, a turned handle on the right."""
    half, low, high = 186, -84, 84
    part = FacetMesh()
    outline = [(-half, low), (half, low), (half, high), (-half, high)]
    edge = inset(outline, 3)
    stack(part, STEEL, [at_height(outline, -6), at_height(edge, 0)])
    part.polygon(STEEL, at_height(edge, 0))
    mesh.add(on("box", part))
    # Its sides, up to the edge of the table.
    corner = lambda u, v: PANELS["box"].place(u, v, -6)
    top = lambda u: (DRIVER - u, -6890, LOW + 6)
    back = lambda u: (DRIVER - u * 0.92, -7040, LOW - 110)
    mesh.patch(BLACK, [corner(-half, high), corner(half, high), top(half), top(-half)])
    mesh.patch(BLACK, [corner(half, low), corner(-half, low), back(-half), back(half)])
    for sign in SIDES:
        cheek = [corner(sign * half, low), corner(sign * half, high), top(sign * half), (DRIVER - sign * half, -7040, LOW + 6), back(sign * half)]
        mesh.patch("brushed_steel" if sign > 0 else BLACK, cheek if sign < 0 else cheek[::-1])
    if level:
        return
    part = FacetMesh()
    for row, v in enumerate(SWITCH_ROWS):
        for index in range(9):
            plate(part, "module_black", 15, 36, 1, 0, 1.2, SWITCH_FIRST + index * SWITCH_STEP, v, 1)
    for u in (SWITCH_FIRST - 22, SWITCH_FIRST + 8 * SWITCH_STEP + 22):
        collar(part, "screw_steel", u, 0, [(0, 9), (5, 9), (6, 7)], 20)
        disc(part, "screw_steel", u, 0, 6, 7, 20)
    for u, v in ((-174, 72), (174, 72), (-174, -72), (174, -72)):
        screw(part, u, v, 0, 4)
    for v in SWITCH_ROWS:
        plate(part, "module_black", 15, 34, 1, 0, 2, 120, v, 1)
        part.box("needle_white", (119, 121), (v - 10, v + 10), (2, 2.4), without=("bottom",))
    collar(part, "satin_plastic", 156, 24, [(0, 25), (4, 24), (4, 19)], 28)
    mesh.add(on("box", part))


def fixed(mesh, u, v, material, level, radius=11, height=8):
    bezel(mesh, u, v, level, radius + 6, radius + 0.5)
    mesh.add((lens(material, radius, height) if material.startswith("lens") else cap(material, level, radius, height)).moved(u, v))


def fittings(mesh, level):
    """What the panels carry and does not move."""
    parts = {name: FacetMesh() for name in NAMES}
    items = {item.name: item for item in PRINTS}
    for name, (_, _, radius) in GAUGES.items():
        gauge(parts["gauges"], items[f"gauge_{name}"], radius, level)
    # KVB with its settings below, then the box of the signals beside it.
    plate(parts["gauges"], "module_black", 196, 122, 4, 0, 3.6, -52, 250, 2)
    square_frame(parts["gauges"], *SIGNAL_BOX, 88, 98, 70, 78, 18, 7, "instrument_black", level, 5)
    gauge(parts["meters"], items["dial"], SPEED_DIAL[2], level)
    plate(parts["speed"], "module_black", 76, 76, 3, 0, 3.4, *CLOCK, 2)
    half = [(-76, -14), (-76, 20), (-66, 36), (66, 36), (76, 20), (76, -14), (52, -38), (-52, -38)]
    ring = [(u + DIGITS[0], v + DIGITS[1]) for u, v in half[::-1]]
    stack(parts["speed"], "module_black", [at_height(ring, 0), at_height(ring, 12), at_height(inset(ring, 3), 15.6)])
    parts["speed"].polygon("module_black", at_height(inset(ring, 3), 15.6))
    for column, row in ((0, 0), (1, 0), (2, 0), (1, 1), (2, 1)):
        square_frame(parts["meters"], STRIP_COLUMNS[column], STRIP_ROWS[row], 52, 114, 37, 94, 15, 4, "instrument_black", level, 2, glass=level == 0)
    plate(parts["screen"], "module_black", 130, 204, 6, 0, 10, *SCREEN, 3)
    if level:
        for name, part in parts.items():
            mesh.add(on(name, part))
        return
    kvb_fittings(parts["gauges"])
    for u, v in ((-110, 316), (104, 316)):
        parts["speed"].add(small_lamp().moved(u, v - 10))
    for u, v in ((-152, 150), (-40, 150), (-16, 306), (-16, 24), (154, 24)):
        screw(parts["meters"], u, v, 0, 4)
    plate(parts["meters"], "module_black", 52, 114, 2, 0, 2, STRIP_COLUMNS[0], STRIP_ROWS[1], 1)
    for u, v in ((-58, 100), (58, 100), (-58, 292), (58, 292)):
        screw(parts["screen"], u, v, 10, 4.4)
    collar(parts["screen"], "module_black", 60, 306, [(0, 20), (10, 19), (12, 14)], 28)
    wing(parts["wing"])
    switches(parts["switches"])
    handset(parts["switches"], parts["speakers"])
    for name, part in parts.items():
        mesh.add(on(name, part))


def small_lamp():
    """Reading lamp on its clip, at the top of a panel."""
    mesh = FacetMesh()
    mesh.box("module_black", (-20, 8), (-6, 6), (0, 12), without=("bottom",))
    spindle(mesh, "gloss_plastic", (6, 0, 14), (26, 0, 22), [(0, 10), (14, 12), (20, 10)], 24)
    return mesh


def kvb_fittings(mesh):
    for u, v in ((-142, 302), (38, 302), (-142, 198), (38, 198)):
        screw(mesh, u, v, 3.6, 4)
    x, y = KVB[0] + KVB_SIGNAL[0], KVB[1] + KVB_SIGNAL[1]
    collar(mesh, "satin_plastic", x, y, [(4, 19), (24, 18), (30, 16.6), (30, 14), (9, 11.4)], 32)
    for u in KVB_BUTTONS.values():
        plate(mesh, "satin_plastic", 18, 18, 1, 4, 5, KVB[0] + u, KVB[1] + KVB_ROW, 1)
    plate(mesh, "satin_plastic", 86, 24, 3, 4, 6.4, KVB[0] - 27.5, KVB[1] + 18, 2)
    # Lips around the wheels of the train data.
    for first, last in (("v1", "v2"), ("l", "l"), ("d1", "d3")):
        a, b = WHEELS[0] + DRUMS[first][0] - 7, WHEELS[0] + DRUMS[last][0] + 7
        for low, high in ((WHEELS[1] - 16, WHEELS[1] - 11), (WHEELS[1] + 3, WHEELS[1] + 8)):
            mesh.box("module_black", (a, b), (low, high), (4.6, 8), without=("bottom",))


def wing(mesh):
    """Panel beside the left wall. Its knobs are parts."""
    bezel(mesh, 52, 128, 0, 17, 11.5)
    for u, v in ((62, 300), (60, 190), (-70, 120), (64, 76)):
        screw(mesh, u, v, 0, 3.4)


def switches(mesh):
    """Right end: housings of the three isolating switches, and screws. What moves is a part."""
    for u, width in ((-58, 30), (-8, 46), (42, 30)):
        plate(mesh, "switch_plastic", width, 62, 12, 0, 5, u, 262, 4)
        for shift in (-9, 9) if width > 40 else (0,):
            plate(mesh, "joint_shadow", 9, 38, 2, 5, 5.4, u + shift, 262, 1)
    bezel(mesh, -30, 184, 0, 24, 18.5)
    for u, v in ((-84, 306), (84, 20), (-76, 20)):
        screw(mesh, u, v, 0, 4)


def handset(switch_panel, speaker_panel):
    """Rest of the telephone of the radio, and its curled cord."""
    plate(switch_panel, "module_black", 36, 150, 4, 0, 8, -91, 234, 2)
    plate(speaker_panel, "module_black", 20, 180, 4, 0, 14, 66, 226, 2)
    cord, turns = [], 11
    for k in range(turns * 9 + 1):
        t = k / (turns * 9)
        a = math.tau * turns * t
        cord.append((-96 + 34 * math.sin(math.pi * t) + 8 * math.cos(a), 150 - 96 * math.sin(math.pi * t) * (1 - 0.3 * t) + 8 * math.sin(a) * 0.6, 22 + 7 * math.sin(a)))
    swept(switch_panel, "gloss_plastic", cord, [2.2] * len(cord), 7)


def on_table(mesh, level):
    """Plates, rings and feet of what stands on the table. The levers and buttons are parts."""
    flat = FacetMesh()
    at = lambda place: (-place[0], -place[1])
    # Gate of the brake valve, plates of the reverser and of the set speed.
    gate = [(-58, -46), (34, -62), (58, 30), (-34, 62)]
    u, v = at(BRAKE)
    ring = [(u + a, v + b) for a, b in gate]
    stack(flat, "gate_brown", [at_height(ring, 0), at_height(inset(ring, 1.5), 4)])
    flat.polygon("gate_brown", at_height(inset(ring, 1.5), 4))
    plate(flat, "module_black", 98, 102, 5, 0, 2.6, *at(REVERSER), 3)
    plate(flat, "module_black", 176, 112, 8, 0, 2.6, -SET_SPEED[0], -SET_SPEED[1] + 2, 3)
    u, v = at(FEP_RESET)
    plate(flat, "module_black", 92, 218, 12, 0, 3, u, v + 70, 4)
    if level:
        mesh.add(on("table", flat))
        return
    plate(flat, "joint_shadow", 14, 58, 4, 4, 4.5, *at(BRAKE), 2)
    for place, radius in ((FEP_RESET, 15), (QUICK_FILL, 17), (OVERCHARGE_LAMP, 16), (LAMP_TEST, 14), (RELEASE, 18)):
        u, v = at(place)
        collar(flat, "chrome", u, v, [(0, radius + 9), (5, radius + 8), (9, radius + 2), (9, radius + 0.4), (1, radius + 0.4)], 32)
        disc(flat, "joint_shadow", u, v, 1, radius + 0.4, 24)
    collar(flat, "gate_brown", *at(REVERSER), [(2.6, 34), (11, 33), (15, 30), (15, 27.5), (4, 27)], 36)
    disc(flat, "joint_shadow", *at(REVERSER), 4, 27, 24)
    collar(flat, "brushed_steel", *at(EMERGENCY), [(0, 40), (5, 40), (7, 36), (7, 22)], 36)
    bezel(flat, *at(ACKNOWLEDGE), 0, 24, 17.5)
    for place in KEYS:
        collar(flat, "satin_plastic", *at(place), [(0, 27), (4, 26), (5, 20)], 30)
    collar(flat, "black_steel", *at(HORN), [(0, 24), (5, 24), (12, 17), (16, 4)], 28)
    collar(flat, "chrome", *at(OVERCHARGE), [(0, 14), (4, 14), (8, 9), (8, 2)], 24)
    plate(flat, "satin_plastic", 48, 34, 3, 3, 9, *at(FEP_ISOLATION), 2)
    collar(flat, "button_yellow", *at(DIRECT), [(0, 27), (6, 26), (10, 20)], 30)
    collar(flat, "chrome", *at(DIRECT), [(8, 23), (10, 20.5), (14, 16), (18, 4)], 30)
    # Foot of the lever of the set speed.
    collar(flat, "brushed_steel", *at(SET_SPEED), [(2, 36), (8, 35), (10, 26.4)], 32)
    mesh.add(on("table", flat))
    # Bag of the second person's side: the rail over the shelf.
    tube(mesh, "black_steel", [(40, -7420, PANEL_TOP + 10), (20, -7410, PANEL_TOP + 74), (-120, -7350, PANEL_TOP + 84), (-250, -7250, PANEL_TOP + 74), (-270, -7250, PANEL_TOP + 10)], 9, 14, 5)


def below(mesh, level):
    """Sheets under the table: the locker by the left wall, the foot well, the heater on the right, the footrest."""
    plain, front = "lining_cream_plain", -6960
    # Locker on the left, its door ajar on the photos: closed here.
    mesh.patch(plain, [(HALF_WIDTH - LINING, front, FLOOR), (1010, front, FLOOR), (1010, front, LOW), (HALF_WIDTH - LINING, front, LOW)])
    mesh.patch(plain, [(1010, front, FLOOR), (1010, -7560, FLOOR), (1010, -7560, LOW), (1010, front, LOW)])
    mesh.patch(plain, [(270, -7560, FLOOR), (270, front, FLOOR), (270, front, LOW), (270, -7560, LOW)])
    mesh.patch(plain, [(270, front, FLOOR), (RIGHT_END, front, FLOOR), (RIGHT_END, front, LOW), (270, front, LOW)])
    mesh.patch(plain, [(RIGHT_END, front, FLOOR), (RIGHT_END, -7460, FLOOR), (RIGHT_END, -7460, LOW), (RIGHT_END, front, LOW)])
    mesh.patch("bulkhead_cream", [(1010, -7560, FLOOR), (270, -7560, FLOOR), (270, -7560, LOW), (1010, -7560, LOW)])
    mesh.patch("louvre_shadow", [(1010, -7560, LOW - 2), (270, -7560, LOW - 2), (270, -6890, LOW - 2), (1010, -6890, LOW - 2)])
    # Underside of both wings of the table.
    for x0, x1, y in ((1010, HALF_WIDTH - LINING, -6862), (RIGHT_END, 270, -6880)):
        mesh.patch("louvre_shadow", [(x1, front - 10, LOW + 2), (x0, front - 10, LOW + 2), (x0, y, LOW + 2), (x1, y, LOW + 2)])
    footrest(mesh, level)
    if level:
        return
    chamfered_box(mesh, plain, (1050, 1340), (front - 2, front + 14), (FLOOR + 130, LOW - 60), 4)
    chamfered_box(mesh, "chrome", (1066, 1078), (front + 14, front + 26), (1960, 2050), 3)
    for z in (1760, 2180):
        spindle(mesh, "brushed_steel", (1346, front + 8, z), (1346, front + 8, z + 60), [(0, 7), (60, 7)], 14)
    for k in range(4):
        # Pipes of the brakes, in the corner of the foot well.
        x = 980 - k * 34
        tube(mesh, "pipe_steel", [(x, -7420 - 20 * k, LOW - 4), (x, -7420 - 20 * k, 1980), (x - 8, -7440 - 20 * k, 1700), (x - 8, -7440 - 20 * k, FLOOR)], 9 + 2 * (k % 2), 10, 3)
    heater(mesh)


def heater(mesh):
    """Grey box of the cab heating, hung under the right wing, with its knob and its handle."""
    (x0, x1), (y0, y1), (z0, z1) = HEATER
    chamfered_box(mesh, "box_grey", (x0, x1), (y0, y1), (z0, z1), 3)
    spindle(mesh, "switch_plastic", (110, y1, z1 - 84), (110, y1 + 3, z1 - 84), [(0, 38), (2.6, 38), (3, 36)], 32)
    for k in range(9):
        a = math.radians(-120 + 30 * k)
        chamfered_box(mesh, "cap_red" if k > 4 else "blind_blue", (110 + 30 * math.sin(a) - 3, 110 + 30 * math.sin(a) + 3), (y1 + 2.6, y1 + 3.6), (z1 - 84 + 30 * math.cos(a) - 3, z1 - 84 + 30 * math.cos(a) + 3), 0.2)
    chamfered_box(mesh, "module_black", (84, 136), (y1 - 1, y1 + 2), (z0 + 24, z0 + 92), 0.6)
    chamfered_box(mesh, "cab_paper", (80, 140), (y1 - 1, y1 + 1.2), (z1 - 32, z1 - 20), 0.3)


def footrest(mesh, level):
    """Slanted plate of chequered steel on its box, with both pedals of the vigilance device."""
    x0, x1 = 330, 950
    top, foot = (-7420, FLOOR + 250), (-7010, FLOOR + 60)
    mesh.patch("floor_chequer", [(x0, *foot), (x1, *foot), (x1, *top), (x0, *top)][::-1])
    mesh.patch("pedal_black", [(x0, foot[0], FLOOR), (x1, foot[0], FLOOR), (x1, *foot), (x0, *foot)][::-1])
    for x, sign in ((x0, -1), (x1, 1)):
        side = [(x, foot[0], FLOOR), (x, top[0], FLOOR), (x, *top), (x, *foot)]
        mesh.patch("pedal_black", side if sign < 0 else side[::-1])
    mesh.patch("pedal_black", [(x0, *top), (x1, *top), (x1, -7560, top[1]), (x0, -7560, top[1])][::-1])
    if level:
        return
    slope = math.atan2(top[1] - foot[1], foot[0] - top[0])
    for x in (500, 780):
        pedal = [(0, 10), (210, 30), (210, 42), (0, 22)]
        place = lambda a, b: (foot[0] - 60 - a * math.cos(slope) + b * math.sin(slope), foot[1] + 27 + a * math.sin(slope) + b * math.cos(slope))
        mesh.prism("pedal_black", "x", [place(a, b - 8) for a, b in pedal], (x - 62, x + 62))
        for k in range(7):
            mesh.prism("satin_plastic", "x", [place(a, b) for a, b in ((18 + k * 27, 15.4 + 2.6 * k), (32 + k * 27, 16.8 + 2.6 * k), (32 + k * 27, 20 + 2.6 * k), (18 + k * 27, 18.6 + 2.6 * k))], (x - 56, x + 56))


def printed(mesh, level):
    """Every printed face, with the edge of the plate that carries it."""
    for item in PRINTS:
        if level and item.name.startswith("label"):
            continue
        sheet = FacetMesh()
        face = item.corners(item.outline_points())
        sheet.polygon("cab_prints", face)
        if not level and item.outline != "round" and 1 <= item.lift <= 5:
            foot = [(u, v, 0) for u, v, _ in face]
            for index in range(len(face)):
                following = (index + 1) % len(face)
                sheet.polygon("module_black", [foot[index], foot[following], face[following], face[index]])
        mesh.add(on(item.panel, sheet))


def desk(level):
    mesh = FacetMesh()
    for build in (panels, shelf, table, console, switch_box, fittings, on_table, below, printed):
        build(mesh, level)
    return mesh
