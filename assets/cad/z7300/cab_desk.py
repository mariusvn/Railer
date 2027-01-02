"""Desk: three panels below their hood, the table with its edge, the box of the switches, the housing in the wheel."""

from shapely.geometry import Polygon

from ..bb26000.bent_tube import bent_tube
from ..bb26000.sheets import Sheet, polygons_of
from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import at_height, bezel, collar, disc, gauge, inset, plate, rounded, screw, square_frame, stack
from ..z27500.detail_shapes import chamfered_box, spindle, tube
from .cab_controls import on, star_knob
from .cab_frame import *
from .dimensions import SCALE
from .cab_prints import PRINTS

DESK, PANEL, HOOD_PAINT, BLUE = "desk_black", "panel_black", "hood_grey", "cab_blue"
RIGHT_END = (RIGHT_HINGE - RIGHT_WIDTH * math.cos(RIGHT_TURN), PANEL_FOOT[0] + RIGHT_WIDTH * math.sin(-RIGHT_TURN))
LEFT_END = (LEFT_HINGE + LEFT_WIDTH * math.cos(LEFT_TURN), PANEL_FOOT[0] + LEFT_WIDTH * math.sin(LEFT_TURN))
WALL = side_lining(TABLE)


def facing(mesh, material, points, direction):
    """Flat outline, seen from the side it is told to look at."""
    normal = [0, 0, 0]
    for a, b in zip(points, points[1:] + points[:1]):
        normal = [n + c for n, c in zip(normal, cross(a, b))]
    mesh.patch(material, points if dot(normal, direction) > 0 else points[::-1])


def at(x, s, z):
    return x, place(s), z


def upper_edge():
    """Ends and joints of the top of the panels, from left to right: (x, s)."""
    left, right = PANELS["left"], PANELS["right"]
    a, b = left.place(-LEFT_WIDTH / 2 + 18, PANEL_HEIGHT), right.place(RIGHT_WIDTH / 2 - 30, PANEL_HEIGHT)
    unplace = lambda y: (y - place(0)) / SCALE
    return [(a[0], unplace(a[1])), (mitre(LEFT_HINGE, LEFT_TURN), PANEL_TOP[0]), (mitre(RIGHT_HINGE, RIGHT_TURN), PANEL_TOP[0]), (b[0], unplace(b[1]))]


def lower_edge():
    return [LEFT_END, (LEFT_HINGE, PANEL_FOOT[0]), (RIGHT_HINGE, PANEL_FOOT[0]), RIGHT_END]


def panels(mesh, level):
    """The three sheets, each with a dark joint and its screws."""
    top, foot = upper_edge(), lower_edge()
    for k, name in enumerate(("left", "main", "right")):
        corners = [at(*foot[k], PANEL_FOOT[1]), at(*foot[k + 1], PANEL_FOOT[1]), at(*top[k + 1], PANEL_TOP[1]), at(*top[k], PANEL_TOP[1])]
        outline = [PANELS[name].onto(point) for point in corners]
        sheet = FacetMesh()
        # Dark behind the joints, down below the table.
        sheet.polygon("joint_shadow", at_height(inset(outline, -16), -6))
        if level:
            sheet.polygon(PANEL, at_height(outline, 0))
        else:
            edge = inset(outline, 1.6)
            stack(sheet, PANEL, [at_height(outline, -4), at_height(edge, 0)])
            sheet.polygon(PANEL, at_height(edge, 0))
            for share in (0.06, 0.5, 0.94):
                for a, b, lift in ((outline[0], outline[1], 9), (outline[3], outline[2], -12)):
                    u = a[0] + (b[0] - a[0]) * share
                    screw(sheet, u, a[1] + lift, 0, 3.6)
        mesh.add(on(name, sheet))
    # Closed end of the right panel, towards the second seat, just under its cut edge.
    (x0, s0), (x1, s1) = foot[3], top[3]
    near = [tuple(a - 4 * b for a, b in zip(point, PANELS["right"].w)) for point in (at(x0, s0, PANEL_FOOT[1] - 14), at(x1, s1, PANEL_TOP[1]))]
    facing(mesh, PANEL, [*near, at(x1 - 20, 430, PANEL_TOP[1]), at(x0 - 20, 430, PANEL_FOOT[1] - 14)], (-1, 0, 0))


def hood(mesh, level):
    """Shelf below the windscreens, which hangs over the panels."""
    top = upper_edge()
    towards = [(0.34, 0.94), (0.12, 1), (-0.12, 1), (-0.34, 0.94)]
    lip = [(x + a * 30, s + b * 58) for (x, s), (a, b) in zip(top, towards)]
    lip[0] = (side_lining(HOOD) + 4, lip[0][1] + 24)
    back = (front_lining(HOOD) - place(0)) / SCALE - 12
    end = (-1330, 560)
    outline = [*lip, (lip[3][0] - 8, 560), end, (-1330, back), (1342, back)]
    shape = Polygon([(x, place(s)) for x, s in outline]).buffer(0)
    Sheet(HOOD_PAINT, shape).build(mesh, lambda x, y: (x, y, HOOD))
    edge = [*lip, outline[4], end]
    for (x0, s0), (x1, s1) in zip(edge, edge[1:]):
        # The end beyond the right panel looks at the second seat.
        look = (-1, 0, 0) if abs(s1 - s0) > abs(x1 - x0) else (0, 1, 0)
        facing(mesh, HOOD_PAINT, [at(x0, s0, HOOD), at(x1, s1, HOOD), at(x1, s1, HOOD - 20), at(x0, s0, HOOD - 20)], look)
    # Underside, which closes the panels.
    Sheet(PANEL, shape).build(mesh, lambda x, y: (x, y, HOOD - 20), reverse=True)
    if level:
        return
    for x, s in ((900, 520), (520, 520), (140, 520), (-500, 500), (-1000, 500)):
        spindle(mesh, "screw_steel", at(x, s, HOOD - 2), at(x, s, HOOD + 4), [(0, 7), (4, 7), (6, 4)], 14)
    # Small lamps of the desk, tucked behind the edge so that they hide nothing of the KVB from the seat.
    for x in (1010, 420):
        spindle(mesh, "satin_plastic", at(x, 684, HOOD - 24.5), at(x - 120, 684, HOOD - 24.5), [(0, 3.5), (2, 4.5), (118, 4.5), (120, 3.5)], 20)


def table_outline():
    left, right = lower_edge()[0], lower_edge()[3]
    return [(WALL, left[1]), left, (LEFT_HINGE, PANEL_FOOT[0]), (RIGHT_HINGE, PANEL_FOOT[0]), right, (right[0] - 20, 430), (right[0] - 20, right[1] + 250), (RIGHT_HINGE - 70, TABLE_EDGE), (WALL - 210, TABLE_EDGE), (WALL, TABLE_EDGE + 120)]


def table(mesh, level):
    """Top of the desk and its deep front edge. The box of the switches comes out of it below the wheel."""
    outline = table_outline()
    shape = Polygon([(x, place(s)) for x, s in outline]).buffer(0)
    Sheet(DESK, shape).build(mesh, lambda x, y: (x, y, TABLE))
    edge = outline[6:]
    path = [(outline[6][0], outline[5][1]), *edge]
    for (x0, s0), (x1, s1) in zip(path, path[1:]):
        look = (-1, 0, 0) if x0 == x1 else (0, 1, 0)
        spans = [((x0, s0), (x1, s1))]
        if s0 == s1 == TABLE_EDGE:
            # The box hides the middle of the edge.
            spans = [((x0, s0), (DRIVER - BOX_HALF[0], s0)), ((DRIVER + BOX_HALF[0], s0), (x1, s1))]
        for (a, b), (c, d) in spans:
            facing(mesh, DESK, [at(a, b, TABLE), at(c, d, TABLE), at(c, d, FASCIA_FOOT), at(a, b, FASCIA_FOOT)], look)
    Sheet(DESK, shape).build(mesh, lambda x, y: (x, y, FASCIA_FOOT), reverse=True)
    # Joints between the three parts of the top.
    if level == 0:
        for x0, x1 in ((LEFT_HINGE, LEFT_HINGE), (RIGHT_HINGE, RIGHT_HINGE)):
            mesh.box("joint_shadow", (x0 - 1.4, x1 + 1.4), (place(PANEL_FOOT[0] + 4), place(TABLE_EDGE + 1)), (TABLE - 1, TABLE + 0.5), without=("bottom",))


def switch_box(mesh, level):
    """Slanted box: its plate of switches, both slanted cheeks, its foot."""
    (s0, z0), (s1, z1) = BOX_TOP, BOX_FOOT
    w0, w1 = BOX_HALF
    face = [at(DRIVER + w0, s0, z0), at(DRIVER - w0, s0, z0), at(DRIVER - w1, s1, z1), at(DRIVER + w1, s1, z1)]
    facing(mesh, DESK, face, (0, 1, 1))
    # What shows of the edge of the table above the box.
    facing(mesh, DESK, [at(DRIVER + w0, TABLE_EDGE, TABLE), at(DRIVER - w0, TABLE_EDGE, TABLE), at(DRIVER - w0, TABLE_EDGE, z0 - 6), at(DRIVER + w0, TABLE_EDGE, z0 - 6)], (0, 1, 0))
    low = 1996
    facing(mesh, DESK, [face[3], face[2], at(DRIVER - w1, s1 - 8, low), at(DRIVER + w1, s1 - 8, low)], (0, 1, 0))
    for way in (-1, 1):
        # A triangle from the edge of the table down to the foot of the box.
        outer, inner = DRIVER + way * (w0 + 96), DRIVER + way * w1
        corners = [at(DRIVER + way * w0, s0, z0), at(inner, s1, z1), at(inner, s1 - 8, low), at(outer, TABLE_EDGE, FASCIA_FOOT - 2), at(outer, TABLE_EDGE, TABLE - 4)]
        for a, b in ((1, 2), (2, 3), (3, 4)):
            facing(mesh, DESK, [corners[0], corners[a], corners[b]], (way, 1, 0.1))
    facing(mesh, DESK, [at(DRIVER + w1, s1 - 8, low), at(DRIVER - w1, s1 - 8, low), at(DRIVER - w0 - 96, TABLE_EDGE - 60, FASCIA_FOOT - 2), at(DRIVER + w0 + 96, TABLE_EDGE - 60, FASCIA_FOOT - 2)], (0, 0.4, -1))
    sheet = FacetMesh()
    plate(sheet, "satin_plastic", 436, SWITCH_BOX_HEIGHT - 26, 4, 0, 3, 8, 0, 2)
    if level == 0:
        for u in (-200, 214):
            for v in (-1, 1):
                screw(sheet, u, v * (SWITCH_BOX_HEIGHT / 2 - 24), 3, 4)
        for row in (0, 1):
            for column in range(9):
                u, v = switch_place(column, row)
                sheet.box("joint_shadow", (u - 7.5, u + 7.5), (v - 17, v + 17), (2.5, 3.3), without=("bottom",))
        # Socket of the key, at the right end.
        collar(sheet, "brass", 196, 0, [(3, 19), (9, 19), (11, 16), (11, 11), (4, 10)], 32)
        disc(sheet, "joint_shadow", 196, 0, 4, 10, 24)
    mesh.add(on("switches", sheet))


# Dial below the arrow of the wheel, counter-clockwise, in the axes of the console.
SECTOR = [(r * math.sin(math.radians(a)), -r * math.cos(math.radians(a))) for r, turn in ((172, 1), (116, -1)) for a in (turn * (-46 + 92 * k / 14) for k in range(15))]


def housing(mesh, level):
    """Column of the wheel, its dial, and the box with its plain slanted lid."""
    steps = 6 if level == 0 else 2
    # Base plate on the table.
    base = [[at(DRIVER - u, 975 - v, z) for u, v in rounded(400 - 2 * k, 300 - 2 * k, 46, steps)] for z, k in ((TABLE - 1, 0), (TABLE + 6, 0), (TABLE + 10, 4))]
    stack(mesh, DESK, base)
    mesh.polygon(DESK, base[-1])
    column = FacetMesh()
    rings = [at_height(rounded(w, h, 60, steps, 0, 6), z) for w, h, z in ((250, 220, -150), (236, 206, -86), (236, 206, -8), (228, 198, -2))]
    stack(column, DESK, rings)
    column.polygon(DESK, rings[-1])
    # Dial: a sheet in the shape of a sector below the arrow.
    stack(column, "satin_plastic", [at_height(SECTOR, -5), at_height(SECTOR, 3)])
    mesh.add(on("console", column))
    lid = FacetMesh()
    plate(lid, PANEL, 262, 250, 5, -66, 2, steps=2)
    lid.box("joint_shadow", (-96, 96), (-126, -124.6), (-34, -20))
    mesh.add(on("lid", lid))
    if level:
        return
    # Knobs on the right of the housing, half hidden by the wheel.
    side = FacetMesh()
    for u, v in POINTERS.values():
        collar(side, "black_steel", u, v, [(-30, 24), (-2, 24), (0, 21)], 28)
        disc(side, "black_steel", u, v, 0, 21, 28)
    plate(side, "satin_plastic", 40, 34, 4, -30, 2, 140, 4, 2)
    mesh.add(on("console", side))


def framed_strip(sheet, u, v, level):
    """Upright instrument with its curved glass."""
    square_frame(sheet, u, v, 68, 136, 38, 106, 18, 5, "instrument_black", level, 5)


def main_fittings(mesh, level):
    items = {item.name: item for item in PRINTS}
    sheet = FacetMesh()
    plate(sheet, "instrument_black", 200, 92, 5, 0, 3.6, *KVB, 2)
    u = KVB[0] + KVB_BUTTONS["FC"]
    sheet.box("kvb_cap", (u - 7.6, u + 7.6), (KVB[1] + KVB_ROW - 7.6, KVB[1] + KVB_ROW + 7.6), (4, 5), without=("bottom",))
    plate(sheet, "satin_plastic", 86, 24, 3, 4, 6.4, KVB[0] - 27.5, KVB[1] + 18, 2)
    u, v = KVB[0] + KVB_SIGNAL[0], KVB[1] + KVB_SIGNAL[1]
    collar(sheet, "satin_plastic", u, v, [(4, 20), (26, 19), (32, 17), (32, 13), (20, 12)], 32 if level == 0 else 10)
    disc(sheet, "chrome", u, v, 20, 12, 24)
    square_frame(sheet, *INDICATORS, 124, 98, 102, 76, 12, 5, "instrument_black", level, 8)
    for name, (a, b, radius) in GAUGES.items():
        gauge(sheet, items[f"gauge_{name}"], radius, level)
        collar(sheet, "chrome", a, b, [(5.7, radius - 2.4), (9, radius - 3), (14.4, radius - 6), (14.4, radius - 8.4), (13.7, radius - 9)], 56 if level == 0 else 12)
    square_frame(sheet, *CLOCK, 82, 82, 70, 70, 13, 4, "instrument_black", level, 6, glass=level == 0)
    square_frame(sheet, SPEED[0], SPEED[1], 178, 78, SPEED_WINDOW[0] + 4, SPEED_WINDOW[1] + 22, 14, 5, "instrument_black", level, 4)
    square_frame(sheet, *SIGNAL, 72, 72, 46, 46, 12, 5, "instrument_black", level, 9)
    sheet.polygon("lens_white", at_height(rounded(46, 46, 2, 1, *SIGNAL), 5.2))
    for a, b in STRIPS.values():
        framed_strip(sheet, a, b, level)
    square_frame(sheet, *BATTERY, 120, 66, 94, 42, 18, 5, "instrument_black", level, 5)
    if level == 0:
        # Yellow sector behind the volume knob.
        fan = [(0, 0), *((26 * math.cos(math.radians(a)), 26 * math.sin(math.radians(a))) for a in range(-10, 191, 20))]
        sheet.polygon("plate_yellow", [(VOLUME[0] + a, VOLUME[1] + b, 0.8) for a, b in fan])
        for a, b in ((-94, 42), (94, 42), (-94, -40), (94, -40)):
            screw(sheet, KVB[0] + a, KVB[1] + b, 3.6, 3.4)
    mesh.add(on("main", sheet))


def left_fittings(mesh, level):
    sheet = FacetMesh()
    for name in ("overcharge", "neutral_lamp"):
        bezel(sheet, *LEFT[name], level, 22, 16.5)
    u, v = LEFT["isolate"]
    plate(sheet, "satin_plastic", 54, 54, 4, 0, 6, u, v, 2)
    u2, v2 = LEFT["neutral"]
    plate(sheet, "satin_plastic", 56, 58, 3, 0, 3, u2, v2, 2)
    if level == 0:
        for shift in (-14, 14):
            sheet.box("joint_shadow", (u2 + shift - 7.5, u2 + shift + 7.5), (v2 - 17, v2 + 17), (2.5, 3.3), without=("bottom",))
        for a, b in ((-22, 22), (22, 22), (-22, -22), (22, -22)):
            screw(sheet, u + a, v + b, 6, 2.6)
    mesh.add(on("left", sheet))


def door_box(mesh, level):
    """Both boxes on the shelf, in the left corner: the buttons of the doors, and the test of the lamps above."""
    sheet = FacetMesh()
    width, height = DOOR_BOX
    plate(sheet, PANEL, width, height, 3, -130, 0)
    plate(sheet, PANEL, width, 74, 3, -130, -6, 0, LAMP_TEST + 9)
    if level == 0:
        for u, v, w in ((DOOR_BUTTONS["left"], DOOR_ROW, 0), (DOOR_BUTTONS["right"], DOOR_ROW, 0), (0, LAMP_TEST, -6)):
            collar(sheet, "satin_plastic", u, v, [(w, 23), (3, 22.4), (3, 19.6), (w, 19.6)], 32)
    mesh.add(on("doors", sheet))


def right_fittings(mesh, level):
    """Ground to train radio and its handset, then the lamps and the knobs at the end."""
    sheet = FacetMesh()
    u, v = RADIO
    plate(sheet, "radio_white", 140, 254, 5, 0, 3, u, v, 2)
    if level == 0:
        for height, _, kind in RADIO_BUTTONS.values():
            if kind == "cap":
                collar(sheet, "satin_plastic", u + RADIO_COLUMN, v + height, [(3, 13), (6, 13), (7, 11)], 22)
    if level == 0:
        for a in (-62, 62):
            for b in (-119, 119):
                screw(sheet, u + a, v + b, 3, 3.6, "black_steel")
    # Handset in its cradle, and its curled cord.
    a, b = HANDSET
    plate(sheet, "satin_plastic", 64, 236, 12, 0, 14, a, b, 3)
    for end in (-88, 88):
        rings = [at_height(rounded(w, h, r, 4, a, b + end), z) for w, h, r, z in ((48, 54, 16, 14), (54, 60, 20, 30), (54, 60, 20, 46), (44, 50, 18, 56))]
        stack(sheet, "gloss_plastic", rings)
        sheet.polygon("gloss_plastic", rings[-1])
    tube(sheet, "gloss_plastic", [(a, b - 84, 40), (a, b - 50, 58), (a, b + 50, 58), (a, b + 84, 40)], 17, 18, 8)
    if level == 0:
        coil = [(a + 34 + k * 0.5 + 9 * math.cos(k * 0.95), b - 118 - 9 * math.sin(k * 0.95) - 12 * math.sin(k / 34), 20 + 0.05 * k) for k in range(100)]
        tube(sheet, "rubber_seal", coil, 3, 8, 1)
        for name in ("white", "green"):
            u1, v1 = RIGHT_LAMPS[name]
            collar(sheet, "chrome", u1, v1, [(0, 21), (6, 20), (9, 17), (9, 14.5)], 32)
        u1, v1 = RIGHT_LAMPS["heater"]
        plate(sheet, "satin_plastic", 58, 58, 4, 0, 2, u1, v1, 2)
        u1, v1 = RIGHT_LAMPS["wipers"]
        plate(sheet, "satin_plastic", 62, 62, 4, 0, 1.6, u1, v1, 2)
    mesh.add(on("right", sheet))


def table_fittings(mesh, level):
    sheet = FacetMesh()
    u, v = EMERGENCY
    collar(sheet, "brushed_steel", u, v, [(0, 27), (4, 27), (6, 23), (10, 21)], 32 if level == 0 else 10)
    u, v = DIRECT
    plate(sheet, "satin_plastic", 46, 120, 3, 0, 2, u, v, 2)
    sheet.box("joint_shadow", (u - 12, u + 12), (v - 46, v + 46), (1.9, 2.4), without=("bottom",))
    u, v = ACKNOWLEDGE
    bezel(sheet, u, v, level, 24, 17.5)
    u, v = BRAKE_LEVER
    collar(sheet, "brass", u, v, [(0, 25), (6, 25), (9, 21), (12, 19)], 32 if level == 0 else 10)
    disc(sheet, "joint_shadow", u, v, 8, 19, 24)
    u, v = HORN
    plate(sheet, "satin_plastic", 108, 108, 3, 0, 3, u, v, 2)
    collar(sheet, "black_steel", u, v, [(3, 30), (6, 28), (7, 12)], 28 if level == 0 else 10)
    if level == 0:
        for a in (-45, 45):
            for b in (-45, 45):
                screw(sheet, u + a, v + b, 3, 3.4)
        for place_ in (TEST, ALARM):
            collar(sheet, "chrome", *place_, [(0, 20), (7, 19), (12, 15), (12, 13)], 32)
        collar(sheet, "chrome", *SCREW, [(0, 17), (3, 16), (4, 9), (2, 5)], 24)
        disc(sheet, "joint_shadow", *SCREW, 2, 5, 12)
    mesh.add(on("table", sheet))
    face = FacetMesh()
    for u in (-SANDING, SANDING):
        collar(face, "brass", u, 4, [(0, 21), (6, 20), (8, 17), (6, 15)], 32 if level == 0 else 10)
    mesh.add(on("fascia", face))


def below(mesh, level):
    """Blue cupboards on both sides of the knees, the rests for the feet and their two pedals."""
    back = 560
    for x0, x1, s1 in ((1060, side_lining(1800) + 4, 1090), (-1346, 236, 1010)):
        outer = [at(x0, s1, FLOOR), at(x1, s1, FLOOR), at(x1, s1, FASCIA_FOOT), at(x0, s1, FASCIA_FOOT)]
        facing(mesh, BLUE, outer, (0, 1, 0))
        inner = x0 if x0 > 0 else x1
        facing(mesh, BLUE, [at(inner, back, FLOOR), at(inner, s1, FLOOR), at(inner, s1, FASCIA_FOOT), at(inner, back, FASCIA_FOOT)], (-1 if x0 > 0 else 1, 0, 0))
    facing(mesh, BLUE, [at(236, back, FLOOR), at(1060, back, FLOOR), at(1060, back, FASCIA_FOOT), at(236, back, FASCIA_FOOT)], (0, 1, 0))
    # Lower table on the side of the second person, with its edge.
    left = RIGHT_END[0] - 20
    mesh.box(DESK, (-1346, left), (place(430), place(1040)), (2040, 2078))
    facing(mesh, PANEL, [at(-1346, 430, 2078), at(left, 430, 2078), at(left, 430, HOOD - 20), at(-1346, 430, HOOD - 20)], (0, 1, 0))
    for shift in (-128, 128):
        x = DRIVER + shift
        profile = [(620, FLOOR), (1010, FLOOR), (1010, FLOOR + 14), (742, FLOOR + 214), (742, FLOOR + 262), (620, FLOOR + 262)]
        mesh.prism("pedal_black", "x", [(place(s), z) for s, z in profile], (x - 74, x + 74))
        if level == 0:
            facing(mesh, "rubber_seal", [at(x - 62, 1000, FLOOR + 27), at(x + 62, 1000, FLOOR + 27), at(x + 62, 752, FLOOR + 212), at(x - 62, 752, FLOOR + 212)], (0, 1, 1))
            bent_tube(mesh, "satin_aluminium", [at(x - 84, 1012, FLOOR + 10), at(x - 84, 760, FLOOR + 250), at(x + 84, 760, FLOOR + 250), at(x + 84, 1012, FLOOR + 10)], 9, 40, 10)
    if level:
        return
    chamfered_box(mesh, "cab_grey", (DRIVER - 34, DRIVER + 34), (place(640), place(820)), (FLOOR, FLOOR + 130), 8)
    for x0, x1, s1 in ((1080, 1310, 1090), (-1320, -860, 1010), (-840, -380, 1010), (-360, 220, 1010)):
        # Doors of the cupboards: a joint, two hinges and a lock.
        y = place(s1)
        for a, b, c, d in ((x0, x1, FLOOR + 70, FLOOR + 72), (x0, x1, FASCIA_FOOT - 46, FASCIA_FOOT - 44), (x0, x0 + 2, FLOOR + 70, FASCIA_FOOT - 44), (x1 - 2, x1, FLOOR + 70, FASCIA_FOOT - 44)):
            mesh.box("joint_shadow", (a, b), (y, y + 0.8), (c, d), without=("front",))
        spindle(mesh, "satin_aluminium", (x0 + 32, y, 1800), (x0 + 32, y + 9, 1800), [(0, 13), (6, 13), (9, 9)], 24)
    # Ventilated corner of the right cupboard, a lever and a bell under the table, as on the photo.
    for row in range(6):
        for column in range(5):
            mesh.box("joint_shadow", (-330 + column * 34, -308 + column * 34), (place(1010), place(1010) + 0.9), (1610 + row * 30, 1630 + row * 30), without=("front",))
    mesh.box("joint_shadow", (126, 154), (place(1010), place(1010) + 0.9), (1910, 1992), without=("front",))
    spindle(mesh, "brass", at(330, 900, FASCIA_FOOT - 2), at(330, 900, FASCIA_FOOT - 46), [(0, 12), (12, 12), (14, 52), (30, 48), (42, 20)], 32)


def printed(mesh, level):
    """Every printed face, with the edge of the plate that carries it and its two screws."""
    for item in PRINTS:
        # The buttons of the KVB carry their own.
        if item.name in ("kvb_val", "kvb_mv", "kvb_test", "kvb_sf"):
            continue
        if level and item.name.startswith("label"):
            continue
        sheet = FacetMesh()
        face = item.corners(item.outline_points())
        if item.name == "sector":
            for polygon in polygons_of(Polygon(SECTOR).buffer(0)):
                Sheet("cab_prints", polygon).build(sheet, lambda u, v: (u, v, item.lift))
            mesh.add(on(item.panel, sheet))
            continue
        sheet.polygon("cab_prints", face)
        if not level and item.outline != "round" and item.name.startswith("label"):
            foot = [(u, v, 0) for u, v, _ in face]
            for index in range(len(face)):
                following = (index + 1) % len(face)
                sheet.polygon("plate_yellow", [foot[index], foot[following], face[following], face[index]])
            for side in (-1, 1):
                u, v, w = item.corners([(side * (item.width / 2 - 3), 0)])[0]
                collar(sheet, "screw_steel", u, v, [(w, 1.5), (w + 0.6, 1.2)], 7)
                disc(sheet, "screw_steel", u, v, w + 0.6, 1.2, 7)
        mesh.add(on(item.panel, sheet))


def desk(level):
    mesh = FacetMesh()
    for part in (panels, hood, table, switch_box, housing, main_fittings, left_fittings, door_box, right_fittings, table_fittings, below, printed):
        part(mesh, level)
    return mesh

