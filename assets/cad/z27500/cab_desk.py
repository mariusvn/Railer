"""Desk, front panels with their fixed instruments, document rest and the dash up to the windscreen."""

import math

from ..shared.facets import FacetMesh
from .body_shape import smooth
from .cab_dials import PRINTS
from .cab_frame import (
    CENTRE_JOINT, DESK_EDGE, FLOOR, HUMP, KVB, KVB_BUTTON_ROW, KVB_BUTTONS, KVB_CAP_TOP, KVB_LAMPS, KVB_SIGNAL, OUTER_JOINT, OVERHEAD_EDGE, PANELS, RIDGE,
    Panel, hump_height, hump_stations, on_front,
)  # fmt: skip
from .cab_shapes import (
    along_panel, at_height, bezel, body, cap, collar, curve, disc, facing, fixed_button, frame, gauge, knob, louvres, on_panel, pane, panel_plate, plate,
    prints, quad, rounded, screw, slab, socket_screw, sphere, square_frame, stack, tilted,
)  # fmt: skip

BY_NAME = {item.name: item for item in PRINTS}
# Windows of the two bar indicators, open through the right panel: (left, right, bottom, top).
BAR_WINDOW = (-129.5, -90.5, 56, 136)
DESK_ROLL = [(0, 0), (7, -1.5), (14, -6), (19, -14), (20, -24), (20, -56), (15, -62), (-40, -62)]
UNDERSIDE = -62


def mirror_line(points):
    """A line given on the left half, continued on the right one."""
    half = [point for point in points if point[0] > 0]
    middle = [point for point in points if point[0] == 0]
    return half[::-1] + middle + [(-x, *rest) for x, *rest in half]


def outset(points, distance):
    """Moves a line of (x, s) towards the driver, along the mean of the neighbouring normals."""
    moved = []
    for index, point in enumerate(points):
        before, after = points[max(index - 1, 0)], points[min(index + 1, len(points) - 1)]
        dx, ds = after[0] - before[0], after[1] - before[1]
        length = math.hypot(dx, ds)
        moved.append((point[0] + distance * ds / length, point[1] - distance * dx / length))
    return moved


def clipped(points, axis, limit, keep_above):
    """Part of an outline on one side of a line of the panel."""
    result = []
    for start, end in zip(points, points[1:] + points[:1]):
        inside = (start[axis] >= limit) == keep_above or start[axis] == limit
        if inside:
            result.append(start)
        if (start[axis] - limit) * (end[axis] - limit) < 0:
            share = (limit - start[axis]) / (end[axis] - start[axis])
            result.append(tuple(a + (b - a) * share for a, b in zip(start, end)))
    return result


# Middle of the round air outlets on the outer panels.
AIR_VENTS = {"outer_left": (116, 236), "outer_right": (-108, 242)}
# Lower edge of the sheet of the centre panel. Below it the skin of the desk rises in a cove.
CENTRE_FOOT = -119


def cove():
    """Joins the desk to the centre panel, between the two side panels."""
    mesh = FacetMesh()
    side, centre = PANELS["left"], PANELS["centre"]
    low = centre.place(0, CENTRE_FOOT + 1, -2)
    profile = [(38, 0.3), (24, 1.2), (12, 4.5), (3, 11), (-2, 20), low[1:]]
    rows = []
    for s, z in profile:
        x = side.origin[0] - (side.w[1] * (s - side.origin[1]) + side.w[2] * (z - side.origin[2])) / side.w[0]
        joint = side.origin[1] - (side.w[0] * (CENTRE_JOINT[0][0] - side.origin[0]) + side.w[2] * (z - side.origin[2])) / side.w[1]
        # Behind the joint, it goes on out of sight.
        x = x if s > joint + 3 else 245
        rows.append([(x, s, z), (-x, s, z)])
    for first, second in zip(rows, rows[1:]):
        quad(mesh, "desk_skin", [first[0], first[1], second[1], second[0]])
    return mesh


def panel_sheets(level):
    mesh = FacetMesh()
    foot, top = CENTRE_JOINT
    centre = FacetMesh()
    outline = [PANELS["centre"].onto(point) for point in (foot, (-foot[0], *foot[1:]), (-top[0], *top[1:]), top)]
    if not level:
        outline = clipped(outline, 1, CENTRE_FOOT, True)
        mesh.add(cove())
    panel_plate(centre, outline, level)
    mesh.add(on_panel("centre", centre))
    left = [PANELS["left"].onto(point) for point in (OUTER_JOINT[0], foot, top, *(on_front(x, hump_height(x), "left") for x in hump_stations(level)[1:]))]
    sheet = FacetMesh()
    panel_plate(sheet, left, level)
    mesh.add(on_panel("left", sheet))
    right = [(-u, v) for u, v in left][::-1]
    first, last, bottom, high = BAR_WINDOW
    # Cut at a corner of the curve: a new corner beside one would spoil the bevel there.
    middle = min((u for u, v in right if v > high), key=lambda u: abs(u - (first + last) / 2))
    pieces = around_hole(right, middle, [(middle, bottom), (first, bottom), (first, high), (middle, high)], [(middle, high), (last, high), (last, bottom), (middle, bottom)])
    sheet = FacetMesh()
    panel_plate(sheet, right, level, pieces=pieces)
    mesh.add(on_panel("right", sheet))
    low, high = (PANELS["outer_left"].onto(point) for point in OUTER_JOINT)
    outline = [OUTER_FOOT, low, high, OUTER_HEAD]
    for name, side in (("outer_left", outline), ("outer_right", [(-u, v) for u, v in outline[::-1]])):
        sheet = FacetMesh()
        u, v = AIR_VENTS[name]
        half = lambda start: [(u + 47 * math.cos(start - math.pi * k / 20), v + 47 * math.sin(start - math.pi * k / 20)) for k in range(21)]
        panel_plate(sheet, side, level, pieces=None if level else around_hole(side, u, half(-math.pi / 2), half(math.pi / 2)))
        mesh.add(on_panel(name, sheet))
    return mesh


def around_hole(outline, u, left_side, right_side):
    """The outline in two pieces, cut upright at u through a hole.

    The left side of the hole is given upwards, its right side downwards, both from the cut to the cut.
    """
    pieces = []
    for keep_right, side in ((False, left_side), (True, right_side)):
        piece = clipped(outline, 0, u, keep_right)
        cut = next(k for k in range(len(piece)) if abs(piece[k][0] - u) < 1e-6 and abs(piece[(k + 1) % len(piece)][0] - u) < 1e-6)
        pieces.append(piece[: cut + 1] + side + piece[cut + 1 :])
    return pieces


def foot_of_outer_panel(u):
    """v of the desk level on the outer panel."""
    panel = PANELS["outer_left"]
    return u, -panel.origin[2] / panel.v[2]


OUTER_FOOT = foot_of_outer_panel(-215)
OUTER_HEAD = (-316, 366)


def left_instruments(level):
    mesh = FacetMesh()
    for name, radius in (("main_reservoir", 48.5), ("brake_pipe", 60.5), ("brake_cylinder", 44)):
        gauge(mesh, BY_NAME[name], radius, level)
    fixed_button(mesh, -161, -94, "button_blue", level)
    fixed_button(mesh, -39, -96, "satin_plastic", level)
    if not level:
        mesh.add(knob().mapped(lambda p: (32 + p[0], -97 + p[1], 1.5 + p[2])))
        for u, v in ((-249, 326), (-207, -136), (200, 130), (182, -139)):
            screw(mesh, u, v)
        clip(mesh, BY_NAME["memo"])
    return on_panel("left", mesh)


def clip(mesh, item):
    """Spring clip at the head of a sheet of paper."""
    head = FacetMesh()
    top = item.height / 2
    plate(head, "brushed_steel", 64, 15, 3, 0, 2.2, 0, top - 2)
    head.turned("brushed_steel", "x", (0, top + 3, 3.2), [(-26, 0), (-26, 2.6), (26, 2.6), (26, 0)], 12)
    plate(head, "brushed_steel", 46, 9, 2, 2.2, 3.4, 0, top - 5)
    for side in (-1, 1):
        socket_screw(head, side * 28, top - 2, 2.2, 2.2)
    mesh.add(tilted(head, item.u, item.v, item.angle))


def centre_instruments(level):
    mesh = FacetMesh()
    square_frame(mesh, -36, 46, 150, 150, 130, 130, 14, 5, level=level, glass=True)
    square_frame(mesh, 128, 45, 130, 146, 118, 132, 10, 7, level=level, glass=True)
    kvb = BY_NAME["kvb"]
    square_frame(mesh, kvb.u, kvb.v, 202, 80, kvb.width, kvb.height, 10, kvb.lift, level=level)
    if level:
        mesh.box("satin_plastic", (-170, -140), (24, 54), (0, 10.9), without=("bottom",))
        return on_panel("centre", mesh)
    frame(mesh, "satin_plastic", [(34, 34, 0), (34, 34, 7), (32, 32, 9.5), (28.4, 28.4, 9.5), (28.4, 28.4, 8)], 3, 2, -155, 39)
    stack(mesh, "satin_plastic", [at_height(rounded(27.4, 27.4, 0.4, 2, -155, 39), w) for w in (8, 11)])
    # Hood of the signal lamp, with its milled ring.
    u, v = KVB[0] + KVB_SIGNAL[0], KVB[1] + KVB_SIGNAL[1]
    collar(mesh, "satin_plastic", u, v, [(6, 18.4), (9, 18.4), (9.6, 17.4), (14, 17), (15.6, 15.8), (15.6, 13.6), (14.4, 12.8), (6, 11.4), (6, 10.6)], 40)
    for k in range(20):
        bump = FacetMesh()
        bump.box("satin_plastic", (17, 18), (-0.9, 0.9), (9.4, 13.6), without=("bottom", "right"))
        mesh.add(tilted(bump, u, v, 18 * k))
    for x, y in KVB_LAMPS.values():
        collar(mesh, "satin_plastic", KVB[0] + x, KVB[1] + y, [(6, 3.9), (6.5, 3.8), (6.6, 3.4), (6.1, 3.1)], 24)
    for name, x in KVB_BUTTONS.items():
        u, v = KVB[0] + x, KVB[1] + KVB_BUTTON_ROW
        frame(mesh, "satin_plastic", [(20, 20, 6), (20, 20, 8.2), (19.2, 19.2, 8.8), (16.8, 16.8, 8.8), (16.6, 16.6, 6)], 0.8, 2, u, v)
        if name != "FC":
            mesh.add(kvb_cap().moved(u, v, KVB_CAP_TOP))
    mesh.add(knob().mapped(lambda p: (139 - p[0], -78 - p[1], 1.5 + p[2])))
    for u, v in ((-217, 111), (223, 109), (-198, -94), (198, -97)):
        screw(mesh, u, v)
    for u, v in ((-98, -46), (91, -46)):
        socket_screw(mesh, u, v, 10, 3.6, "screw_steel")
    # Clips on both sides of the indicator box.
    for side in (-1, 1):
        plate(mesh, "satin_plastic", 5, 12, 1, 0, 6, 128 + side * 67, 45)
    return on_panel("centre", mesh)


def kvb_cap():
    """Clear rim of a lit button, 16 mm wide. Its origin is on its face."""
    mesh = FacetMesh()
    frame(mesh, "kvb_cap", [(16, 16, -5), (16, 16, -0.4), (15.4, 15.4, 0.1), (14.4, 14.4, 0.1), (14, 14, 0)], 1.4, 3)
    return mesh


def bar_housing(level):
    first, last, bottom, top = BAR_WINDOW
    mesh = FacetMesh()
    if level:
        mesh.box("satin_plastic", (first - 6, last + 6), (bottom - 20, top + 18), (0, 10), without=("bottom",))
        return mesh
    middle = (first + last) / 2
    for u0, u1, v0, v1 in (
        (first - 6, first, bottom - 20, top + 18), (last, last + 6, bottom - 20, top + 18), (first, last, bottom - 20, bottom), (first, last, top, top + 18),
        (middle - 2.5, middle + 2.5, bottom, top),
    ):  # fmt: skip
        mesh.box("satin_plastic", (u0, u1), (v0, v1), (-14, 10), without=("bottom",))
    for u in ((first + middle) / 2 - 1.2, (last + middle) / 2 + 1.2):
        pane(mesh, 17, top - bottom, 8.4, u, (bottom + top) / 2)
    for v in (bottom - 11, top + 9):
        for u in (middle - 12, middle + 12):
            screw(mesh, u, v, 10, 4)
    return mesh


# Outline of the telephone: (v, middle, half width, thickness), from the mouthpiece to the earpiece.
HANDSET = [
    (-26, 154, 25, 16), (-24, 154, 30, 30), (-16, 154, 33, 42), (4, 154, 34, 50), (34, 154, 34, 52), (50, 154, 33, 49), (57, 154, 30, 40), (62, 153, 27, 35),
    (90, 153, 26, 34), (118, 153, 27, 35), (124, 154, 30, 42), (130, 154, 33, 52), (150, 154, 34, 58), (180, 154, 34, 58), (196, 154, 33, 52), (203, 154, 30, 40), (205, 154, 24, 26),
]  # fmt: skip


def handset(level):
    """Telephone of the radio on its rest, with a spiral cord."""
    mesh = FacetMesh()
    sections = HANDSET if not level else HANDSET[1:-1:4]
    body(mesh, "moulded_plastic", [((u, v, thick / 2 + 3), (half, 0, 0), (0, 0, thick / 2)) for v, u, half, thick in sections], 8 if level else 28, 0.42)
    if level:
        return mesh
    plate(mesh, "satin_plastic", 60, 214, 10, 0, 9, 154, 90)
    # Hand recess with its light strip.
    plate(mesh, "joint_shadow", 20, 58, 3, 34, 37.4, 165, 90)
    plate(mesh, "switch_plastic", 6, 46, 1.5, 37, 38.6, 164, 90)
    for k in range(7):
        for j in range(3):
            disc(mesh, "joint_shadow", 143 + j * 7, 158 + k * 5, 61.05, 1.3, 8)
    # Cord: grommet, then turns around a line that hangs under the telephone.
    mesh.turned("rubber_seal", "z", (146, -48, 0), [(0, 0), (0, 22), (5, 22), (8, 18), (16, 16), (20, 11), (20, 0)], 24)
    line = curve([(146, -50, 24), (124, -72, 27), (108, -104, 26), (112, -130, 24), (132, -140, 22), (152, -128, 23), (163, -96, 27), (158, -58, 32), (152, -34, 30), (151, -22, 28)], 8)
    lengths = [0]
    for a, b in zip(line, line[1:]):
        lengths.append(lengths[-1] + math.dist(a, b))
    turns, steps, points = 46, 9, []
    for index in range(turns * steps + 1):
        place = lengths[-1] * index / (turns * steps)
        segment = min(max(k for k, value in enumerate(lengths) if value <= place), len(line) - 2)
        share = (place - lengths[segment]) / (lengths[segment + 1] - lengths[segment])
        a, b = line[segment], line[segment + 1]
        centre = [p + (q - p) * share for p, q in zip(a, b)]
        du, dv = b[0] - a[0], b[1] - a[1]
        length, angle = math.hypot(du, dv), math.tau * index / steps
        points.append((centre[0] - dv / length * 9 * math.cos(angle), centre[1] + du / length * 9 * math.cos(angle), centre[2] + 9 * math.sin(angle)))
    mesh.bar("cable_sheath", points, 4.2, 6)
    return mesh


def right_instruments(level):
    mesh = bar_housing(level).add(handset(level))
    square_frame(mesh, -111, -18, 98, 98, 88, 88, 12, 5, level=level, glass=True)
    radio = BY_NAME["radio"]
    square_frame(mesh, radio.u, radio.v, 166, 242, radio.width, radio.height, 9, radio.lift, level=level)
    fixed_button(mesh, -137, -99, "button_green", level)
    fixed_button(mesh, -62, -101, "button_red", level)
    fixed_button(mesh, -11, -60, "button_white", level, height=13)
    if not level:
        frame(mesh, "satin_plastic", [(113, 143, 8), (113, 143, 9.6), (111.6, 141.6, 10), (108.6, 138.6, 10), (108, 138, 8)], 3, 3, 41, 82)
        pane(mesh, 108.4, 138.4, 9.2, 41, 82)
        # Alarm button of the radio, under its ring, with a seal on a yellow tag.
        collar(mesh, "button_red", 72, 200, [(8, 19), (12, 19), (14, 16.6), (18, 16.6), (22, 18.4), (28, 18.4), (30.6, 17), (31, 14.6), (28, 12.4), (25, 11.6)], 36)
        disc(mesh, "label_plate", 72, 200, 25, 11.6, 28)
        mesh.add(tilted(tag(), 92, 192, -28))
        # Dimmer of the reading lamp.
        collar(mesh, "brass", 66, -98, [(0, 10), (2.4, 10), (2.6, 8), (7, 8), (7.2, 6), (12, 6)], 6)
        profile = [(11, 7), (11.4, 9), (30, 8.4), (31.6, 7.4), (32, 5.6)]
        collar(mesh, "satin_plastic", 66, -98, profile, 24)
        disc(mesh, "satin_plastic", 66, -98, 32, 5.6, 24)
        for u, v in ((-199, 130), (-172, -142), (200, -143)):
            screw(mesh, u, v)
        for u, v in ((-40, 214), (106, 214), (106, -10), (-40, -10)):
            screw(mesh, u, v, 9, 4)
    return on_panel("right", mesh)


def tag():
    mesh = FacetMesh()
    plate(mesh, "button_yellow", 20, 9, 2, 9, 10.6, 14, 0)
    mesh.bar("button_yellow", [(-8, 0, 21), (0, 0, 16), (6, 0, 10.6)], 1.4, 6)
    collar(mesh, "brass", 24, 0, [(10.6, 3), (14, 3), (14.6, 2)], 12)
    disc(mesh, "brass", 24, 0, 14.6, 2, 12)
    return mesh


def air_vent(mesh, u, v, level):
    """Round outlet: a fixed ring, and a turning one with slanted, rounded blades."""
    if level:
        collar(mesh, "satin_plastic", u, v, [(0, 61), (8, 61), (13, 57), (13, 47), (4, 43), (-30, 40)], 14)
        disc(mesh, "joint_shadow", u, v, -30, 40, 14)
        return
    sides = 56
    collar(mesh, "satin_plastic", u, v, [(0, 61.5), (4, 61.5), (8, 60.4), (11.4, 58), (13, 54.6), (12.6, 51.6), (10.6, 49.6), (8, 49)], sides)
    collar(mesh, "joint_shadow", u, v, [(8, 49), (7, 48.4)], sides)
    collar(mesh, "satin_plastic", u, v, [(7, 48.4), (9.4, 47.8), (10, 46.6), (9, 45), (2, 43.4), (-30, 41)], sides)
    disc(mesh, "joint_shadow", u, v, -30, 41, sides)
    dome = lambda a, b, reach: math.sqrt(max(0, 1 - (a * a + b * b) / 44**2)) * reach
    stations = 14
    blades = FacetMesh()
    for index in range(4):
        low = -31 + index * 19.5
        half = math.sqrt(43**2 - max(abs(low), abs(low + 6)) ** 2)
        rings = []
        for k in range(stations + 1):
            a = half * math.sin(math.pi / 2 * (2 * k / stations - 1))
            lift = dome(a, low, 13)
            rings.append([(a, low, lift - 4), (a, low + 2, lift - 3.2), (a, low + 9, lift - 24), (a, low + 6.6, lift - 25)])
        faces = [rings[0], rings[-1][::-1]]
        for first, second in zip(rings, rings[1:]):
            for j in range(4):
                c = [first[j], second[j], second[(j + 1) % 4], first[(j + 1) % 4]]
                faces += [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
        blades.closed("satin_plastic", faces)
    mesh.add(tilted(blades, u, v, 24))


def door_handle(mesh, u, v):
    """Conical handle of the door closing switch, to the left of its axis."""
    collar(mesh, "chrome", u, v, [(1.5, 13), (4, 13), (5, 12), (5, 9), (15, 9)], 32)
    # (distance along the handle, half width, half thickness, middle of the thickness)
    stations = [(14, 3, 3, 21), (12.6, 8, 5, 21), (8, 12.4, 7, 21.4), (0, 14.6, 8.4, 22), (-10, 13.8, 8.2, 22.4), (-26, 10.4, 7, 23), (-48, 7.4, 5.4, 24), (-68, 5.4, 4, 24.6), (-76, 4, 3, 24.8), (-79, 1.6, 1.4, 24.8)]
    body(mesh, "gloss_plastic", [((u + a, v, w), (0, half, 0), (0, 0, thick)) for a, half, thick, w in stations], 24)
    disc(mesh, "chrome", u, v, 30.6, 3, 14)


def door_buttons(mesh, left, right, square, v, moving, level):
    for u in (left, right):
        if u == moving:
            bezel(mesh, u, v, level)
        else:
            fixed_button(mesh, u, v, "button_white", level)
    if level:
        mesh.box("satin_plastic", (square - 13, square + 13), (v - 13, v + 13), (0, 14), without=("bottom",))
        return
    frame(mesh, "satin_plastic", [(31, 31, 0), (31, 31, 4), (29, 29, 6), (26.6, 26.6, 6), (26.6, 26.6, 1)], 3, 3, square, v)
    plate(mesh, "moulded_plastic", 25.4, 25.4, 2.4, 1, 14, square, v)


SWITCH_ROWS = ((-76, (-88, -63, -38, -13, 12, 37)), (-140, (-84, -59, -34, 16, 41, 66)))


def flip_switch(mesh, u, v, lean):
    """Rocking lever with two ridges, towards the top (1) or the bottom (-1)."""
    lever = FacetMesh()
    outline = [(-8, 3), (8, 3), (4, 12), (-3, 20), (-7, 27), (-9.5, 30.5), (-13.5, 30), (-14, 26), (-11.5, 18)]
    lever.prism("switch_plastic", "x", [(lean * -a, b) for a, b in outline], (-6.8, 6.8))
    for a, b in ((-4.6, 23), (-6.4, 26)):
        lever.box("switch_plastic", (-6.8, 6.8), (lean * -a - 0.7, lean * -a + 0.7), (b, b + 1.6), without=("bottom",))
    mesh.add(lever.moved(u, v))


def switch_box(mesh, level):
    if level:
        mesh.box("satin_plastic", (-122, 108), (-163, -45), (0, 8), without=("bottom",))
        return
    frame(mesh, "satin_plastic", [(230, 118, 0), (230, 118, 6.6), (228, 116, 8)], 4, 3, -7, -104)
    mesh.polygon("satin_plastic", at_height(rounded(228, 116, 3, 3, -7, -104), 8))
    for v, places in SWITCH_ROWS:
        for u in places:
            frame(mesh, "satin_plastic", [(22, 43, 8), (22, 43, 9.4), (21, 42, 10.2), (16.6, 37.6, 10.2), (15.6, 36.6, 8.3)], 2.4, 2, u, v)
            pane(mesh, 15.6, 36.6, 8.3, u, v, "joint_shadow")
            if (v, u) != (-76, -38):
                flip_switch(mesh, u, v, -1)
            # Ribs of the guard between two levers.
            for side in (-1, 1):
                mesh.box("satin_plastic", (u + side * 9.4 - 0.8, u + side * 9.4 + 0.8), (v - 14, v + 14), (10, 15), without=("bottom",))
    for u, v in ((-9, -140), (91, -140)):
        plate(mesh, "switch_plastic", 20, 40, 1.6, 8, 9.6, u, v)
    # Key switch: a barrel in a milled ring.
    collar(mesh, "chrome", 70, -82, [(8, 14), (9.6, 14), (10.4, 13), (10.4, 10.4)], 36)
    collar(mesh, "brass", 70, -82, [(10.4, 10.4), (11.6, 10), (12.2, 9)], 30)
    disc(mesh, "brass", 70, -82, 12.2, 9, 30)
    disc(mesh, "joint_shadow", 70, -79.6, 12.35, 2.6, 14)
    mesh.box("joint_shadow", (68.9, 71.1), (-88, -79), (12.2, 12.35), without=("bottom",))
    for u, v in ((-114, -53), (100, -53), (100, -155), (-114, -155)):
        screw(mesh, u, v, 8, 3.6, "brass")


def outer_left_instruments(level):
    mesh = FacetMesh()
    air_vent(mesh, *AIR_VENTS["outer_left"], level)
    bezel(mesh, -33, 184, level)
    door_buttons(mesh, -103, 42, -30, -4, -103, level)
    fixed_button(mesh, -153, -14, "satin_plastic", level)
    switch_box(mesh, level)
    if not level:
        door_handle(mesh, -4, 88)
        for u, v in ((186, 287), (-74, 122), (-73, 40), (112, -178), (-175, -172), (-250, 300)):
            screw(mesh, u, v)
    return on_panel("outer_left", mesh)


def outer_right_instruments(level):
    mesh = FacetMesh()
    air_vent(mesh, *AIR_VENTS["outer_right"], level)
    door_buttons(mesh, -5, 98, 46, 213, 98, level)
    if level:
        square_frame(mesh, 47, 28, 318, 262, 228, 174, 14, 9, level=1)
        return on_panel("outer_right", mesh)
    # Front of the information screen: a thick moulded frame, then a slope down to the glass.
    rings = [(318, 262, 0), (318, 262, 9), (316, 260, 12), (311, 255, 14), (250, 196, 14), (246, 192, 13), (232, 178, 9.6), (228, 174, 9)]
    frame(mesh, "moulded_plastic", rings, 7, 4, 47, 28)
    for index in range(5):
        plate(mesh, "satin_plastic", 16, 7, 2, 14, 15.6, 47 - 60 + index * 30, 28 - 113)
    disc(mesh, "lamp_unused", 47 + 112, 28 - 113, 14.2, 2, 12)
    door_handle(mesh, 205, 279)
    for u, v in ((-198, 296), (148, 306), (150, 246), (286, 340), (-120, -180), (200, -180)):
        screw(mesh, u, v)
    for u, v in ((-104, 151), (198, 151), (198, -95), (-104, -95)):
        screw(mesh, u, v, 14, 5)
    return on_panel("outer_right", mesh)


def desk_top(level):
    mesh = FacetMesh()
    if level:
        edge = mirror_line(DESK_EDGE[::2])
    else:
        edge = mirror_line([(x, smooth(DESK_EDGE, x)) for x in (0, 90, *range(150, 331, 9), *range(340, 560, 14), *range(560, 771, 30))])
    foot, outer = CENTRE_JOINT[0], OUTER_JOINT[0]
    end = PANELS["outer_left"].place(*OUTER_FOOT)
    back = [(-end[0], end[1]), (-outer[0], outer[1]), (-foot[0], foot[1]), (foot[0], foot[1]), (outer[0], outer[1]), (end[0], end[1])]
    # Tucked under the panels.
    mesh.polygon("desk_skin", [(x, s, 0) for x, s in edge] + [(x, s - 9, 0) for x, s in back])
    if level:
        roll = [DESK_ROLL[index] for index in (0, 4, 5, 7)]
    else:
        arc = [(20 * math.sin(math.pi / 2 * k / 7), -20 + 20 * math.cos(math.pi / 2 * k / 7)) for k in range(8)]
        roll = [*arc, (20, -52), (18.4, -58), (14, -62), (-40, -62)]
    rows = [[(x, s, z) for x, s in outset(edge, distance)] for distance, z in roll]
    for upper, lower in zip(rows, rows[1:]):
        for k in range(len(edge) - 1):
            mesh.patch("desk_skin", [lower[k], lower[k + 1], upper[k + 1], upper[k]])
    return mesh


def desk_fittings(level):
    mesh = FacetMesh()
    # Slot of the brake handle, turned towards the driver.
    slot = FacetMesh()
    if level:
        slot.box("satin_plastic", (-15, 15), (-64, 64), (0, 9), without=("bottom",))
    else:
        rings = [(34, 136, 0), (34, 136, 2), (32, 134, 3), (30, 128, 3.2), (27, 122, 11), (25, 119, 12.4), (15, 106, 12.4), (14, 104, 11), (14, 104, 1)]
        frame(slot, "satin_plastic", rings, 5, 4)
        pane(slot, 14, 104, 1, material="joint_shadow")
        # Two rows of bristles that close the slot around the handle.
        for side in (-1, 1):
            for k in range(52):
                y = -51 + k * 2
                slot.polygon("slot_brush", [(side * 7, y - side * 0.8, 10), (side * 7, y + side * 0.8, 10), (side * 0.3, y + side * 0.5, 7.6)])
        for y in (-61, 61):
            socket_screw(slot, 0, y, 4, 2.6)
    mesh.add(tilted(slot, -419, -225, 22))
    if level:
        mesh.turned("desk_skin", "z", (-527, -312, 0), [(0, 0), (0, 44), (6, 44), (8, 42), (8, 0)], 14)
        return on_panel("desk", mesh)
    mesh.turned("desk_skin", "z", (-527, -312, 0), [(0, 0), (0, 45), (4.6, 45), (6.6, 44), (7.6, 42), (7.6, 0)], 56)
    mesh.turned("button_white", "z", (-527, -312, 0), [(7.6, 0), (7.6, 26), (13, 25.4), (15, 23.6), (15, 0)], 40)
    for side in (-1, 1):
        screw(mesh, -527 + side * 33, -312 + side * 13, 7.6, 4.6)
    for u, v in ((-318, -254), (-424, -398)):
        fixed_button(mesh, u, v, "gloss_plastic", 0, 13, 3)
    bezel(mesh, 313, -261, 0, 20, 14.5)
    mesh.turned("satin_plastic", "z", (310, -140, 0), [(0, 0), (0, 29), (2.4, 29), (4, 27.6), (5.6, 23), (5.6, 0)], 40)
    # Bearing of the reverser.
    body(mesh, "satin_plastic", [((199, -90, w), (half, 0, 0), (0, half * 0.9, 0)) for w, half in ((0, 18), (6, 18), (12, 16), (16, 12), (17, 8))], 20, 0.5)
    item = BY_NAME["pantograph_plate"]
    for x, y in ((-58, 78), (58, 78), (58, -78), (-58, -78)):
        u, v, w = item.corners([(x, y)])[0]
        socket_screw(mesh, u, v, w - 1, 3.4)
    # Ring around the pantograph knob, with a notch every 30 degrees.
    u, v = 424.4, -253.1
    collar(mesh, "satin_plastic", u, v, [(6, 38), (8, 38), (9, 37), (9, 35)], 40)
    return on_panel("desk", mesh)


def document_rest(level):
    """Raised box in the middle of the desk, with rounded edges."""
    mesh = FacetMesh()
    outline_steps = 2 if level else 7
    turn = [math.pi / 2 * k / (outline_steps - 1) for k in range(outline_steps)]
    corner = [(13 * (1 - math.cos(a)), 13 * (1 - math.sin(a))) for a in turn]
    section = [(176 - a, 62 - b) for a, b in corner]
    front, rear = 376, 26
    ring = [(176, 0), *section, *[(-x, z) for x, z in reversed(section)], (-176, 0)]

    def shrink(distance):
        """The section, `distance` lower at the top and narrower at the sides."""
        return [(math.copysign(abs(x) - distance * 0.3, x), z - distance if z > 45 else z) for x, z in ring]

    rows = [(rear, shrink(8)), (rear + 2, shrink(3)), (rear + 8, ring), (front - 14, ring)]
    rows += [(front - 14 + 14 * math.sin(a), shrink(14 * (1 - math.cos(a)))) for a in turn[1:]]
    if level:
        rows = [rows[2], rows[3], rows[-1]]
    for (s0, first), (s1, second) in zip(rows, rows[1:]):
        for k in range(len(ring) - 1):
            a, b, c, d = first[k], first[k + 1], second[k + 1], second[k]
            mesh.patch("desk_skin", [(a[0], s0, a[1]), (d[0], s1, d[1]), (c[0], s1, c[1]), (b[0], s0, b[1])])
    mesh.polygon("desk_skin", [(x, rows[-1][0], z) for x, z in rows[-1][1]][::-1])
    mesh.polygon("desk_skin", [(x, rows[0][0], z) for x, z in rows[0][1]])
    if level:
        return mesh
    # Joint between the box and the desk.
    mesh.box("joint_shadow", (-176.6, 176.6), (rear - 0.6, front + 0.6), (0, 1.6), without=("bottom", "top"))
    # Lever of the set speed on the left side: a wheel in its bearing.
    body(mesh, "satin_plastic", [((x, 187, 32), (0, half, 0), (0, 0, half)) for x, half in ((174, 13), (180, 13), (182, 11), (192, 11), (194, 13), (204, 13), (206, 11))], 24, 0.8)
    # Socket with a flap, and the lock of the lid, on the right side.
    flap = FacetMesh()
    frame(flap, "satin_plastic", [(52, 38, 0), (52, 38, 2.4), (50, 36, 3.4), (46, 32, 3.4), (45, 31, 2)], 9, 4)
    flap.polygon("moulded_plastic", at_height(rounded(45, 31, 6, 4), 2))
    flap.box("moulded_plastic", (-14, 14), (9, 12), (2, 4), without=("bottom",))
    mesh.add(flap.mapped(lambda p: (-176 - p[2], 316 - p[0], 32 + p[1])))
    lock = FacetMesh()
    screw(lock, 0, 0, 0, 5)
    mesh.add(lock.mapped(lambda p: (-176 - p[2], 358 - p[0], 14 + p[1])))
    frames = FacetMesh()
    for u in (-104, 96):
        frame(frames, "satin_plastic", [(36, 26, 0), (36, 26, 1.6), (34.6, 24.6, 2.4), (28.4, 20.4, 2.4), (27.4, 19.4, 0.4)], 2.4, 3, u, 15)
        pane(frames, 27.4, 19.4, 0.4, u, 15, "joint_shadow")
    mesh.add(on_panel("rest_front", frames))
    papers = FacetMesh()
    clip(papers, BY_NAME["timetable"])
    return mesh.add(on_panel("rest", papers))


def keyboard(level):
    mesh = FacetMesh()
    if level:
        mesh.box("keyboard_shell", (-124, 124), (-68, 68), (-46, 6.6), without=("bottom",))
        return on_panel("keyboard", mesh)
    frame(mesh, "keyboard_shell", [(252, 140, -46), (252, 140, 3), (250, 138, 5.6), (246, 134, 6.6)], 10, 5)
    mesh.polygon("keyboard_shell", at_height(rounded(246, 134, 7, 5), 6.6))
    for u, v in ((-114, -58), (114, -58), (-114, 58), (114, 58)):
        plate(mesh, "keyboard_shell", 26, 24, 8, 6.6, 8.6, u * 1.005, v * 1.01, 4)
        socket_screw(mesh, u, v, 8.6, 7.2)
    # Rubber foot between the box and the desk, and its cable.
    frame(mesh, "rubber_seal", [(258, 146, -47), (258, 146, -30), (252, 140, -28)], 12, 5)
    return on_panel("keyboard", mesh)


def pantograph_plate():
    item = BY_NAME["pantograph_plate"]
    mesh = FacetMesh()
    plate(mesh, "black_steel", item.width + 1.6, item.height + 1.6, 3, 0, item.lift - 0.2)
    return on_panel("desk", tilted(mesh, item.u, item.v, item.angle))


def dash(level):
    """From the upper edge of the panels, over the ridge, down to the foot of the windscreen."""
    stations = hump_stations(level)
    stations = [*stations[::-1], 120, 0, -120, *(-x for x in stations)]

    def squeeze(x, limit):
        return x if abs(x) <= 500 else math.copysign(500 + (abs(x) - 500) * (limit - 500) / (HUMP[-1][0] - 500), x)

    def row(change):
        return [change(x, hump_height(x)) for x in stations]

    def ridge(s, drop, share=1.0, base=0.0):
        return row(lambda x, h: (squeeze(x, 690 if s > RIDGE - 60 else 708), s, share * (305 + 0.776 * (h - 290)) + base - drop))

    front = lambda x, h, back, up: (x, on_front(x, h)[1] - back, h + up)
    lip = ((0, 0), (1, 3.4), (3.4, 6.4), (7, 8.4), (11, 9), (20, 8)) if not level else ((0, 0), (8, 9))
    rows = [row(lambda x, h, back=back, up=up: front(x, h, back, up)) for back, up in lip]
    crest = ((-204, 16), (-208, 9), (-213, 3.6), (-219, 0.8), (-227, 0), (-235, 0.8), (-242, 4), (-250, 12), (-258, 23), (-268, 40))
    rows += [ridge(s, drop) for s, drop in (crest if not level else (crest[2], crest[5], crest[9]))]
    rows += [ridge(-470, 0, 0.62), ridge(-820, 0, 0.25, 30), row(lambda x, h: (squeeze(x, 706), -1236, 0))]
    mesh = FacetMesh()
    # Closes the corner between the end of the ridge, the outer panel and the overhead panel.
    end = HUMP[-1][0]
    corner = [OVERHEAD_EDGE[0], (690, -204, 421), front(end, HUMP[-1][1], 20, 8), (738, 4, 480)]
    for side in (1, -1):
        points = [(side * x, s, z) for x, s, z in corner]
        facing(mesh, "dash_skin", points, (0, 0, 2000))
    for index, (low, high) in enumerate(zip(rows, rows[1:])):
        for k in range(len(stations) - 1):
            mesh.patch("dash_skin", [low[k], low[k + 1], high[k + 1], high[k]])
    if not level:
        # Oval socket in the middle of the dash, and the plugs of its fixing screws.
        height = lambda x: hump_height(x) + 8.4
        for x, s, across, along in ((0, -165, 13, 7), (430, -120, 7, 7), (-430, -120, 7, 7)):
            z = height(x) + (0 if x == 0 else 1)
            body(mesh, "satin_plastic", [((x, s, z - 6), (across, 0, 0), (0, along, 0)), ((x, s, z + 1.4), (across, 0, 0), (0, along, 0)), ((x, s, z + 2.4), (across * 0.7, 0, 0), (0, along * 0.7, 0))], 24)
    return mesh


# Front of the cupboards on the left half: (x, s), from the leg space to the wall.
CUPBOARD_FRONT = [(250, 330), (300, 352), (455, 560), (560, 570), (790, 524)]


def upright(start, end, z):
    """Upright panel between two points of the floor, its origin in the middle at height z."""
    (x0, s0), (x1, s1) = start, end
    normal = (s1 - s0, x0 - x1, 0)
    if normal[1] < 0:
        normal = tuple(-value for value in normal)
    return Panel(((x0 + x1) / 2, (s0 + s1) / 2, z), normal)


def on(panel, mesh):
    return mesh.mapped(lambda point: panel.place(*point))


def cupboard_door(width, height, latch_side):
    """Door that stands 14 mm out, with a black latch and two hinges."""
    mesh = FacetMesh()
    outline = rounded(width + 8, height + 8, 12)
    mesh.polygon("joint_shadow", at_height(outline, 0.6))
    plate(mesh, "cupboard_paint", width, height, 9, 0.6, 14)
    u = latch_side * (width / 2 - 34)
    frame(mesh, "satin_plastic", [(44, 128, 14), (44, 128, 17), (42, 126, 19), (34, 118, 19), (31, 115, 11)], 8, 4, u, 60)
    pane(mesh, 31, 115, 11, u, 60, "joint_shadow")
    body(mesh, "satin_plastic", [((u, 60 + v, 17), (13, 0, 0), (0, 0, half)) for v, half in ((-34, 2), (-32, 5), (-10, 6.5), (16, 6.5), (36, 4), (39, 2))], 16, 0.6)
    for v in (-height / 2 + 70, height / 2 - 70):
        x = -latch_side * (width / 2 + 3)
        mesh.turned("brushed_steel", "y", (x, 0, 8), [(v - 28, 0), (v - 28, 5), (v + 28, 5), (v + 28, 0)], 12)
    for v in (-height / 2 + 16, height / 2 - 16):
        for side in (-1, 1):
            screw(mesh, side * (width / 2 - 16), v, 14, 3.6)
    return mesh


def document_pocket():
    """Bin of the documents, as beside the breakers on the photo: a leaning front with papers behind it."""
    mesh = FacetMesh()
    profile = [(-150, 0), (-150, 26), (-144, 32), (110, 74), (110, 70), (-140, 27), (-140, 0)]
    mesh.prism("cupboard_paint", "x", profile, (-96, 96))
    for side in (-1, 1):
        cheek = [(-150, 0), (-150, 26), (-144, 32), (110, 74), (110, 0)]
        mesh.prism("cupboard_paint", "x", cheek, sorted((side * 96, side * 99)))
    for index, (width, height, lean, turn) in enumerate(((168, 236, 20, -2), (150, 250, 27, 2.5), (160, 262, 35, -1), (148, 226, 44, 3))):
        sheet = FacetMesh()
        for page in range(2):
            sheet.box("cab_paper", (-width / 2 + page, width / 2 - page), (-height / 2, height / 2 + page * 2), (page * 2.4, page * 2.4 + 1.8))
        slope = lambda p, k=lean: (p[0], p[1] + 4, 4 + p[2] + k * (0.45 + (p[1] + 125) / 250 * 0.6))
        mesh.add(tilted(sheet, 0, 0, turn).mapped(slope))
    for u in (-80, 80):
        screw(mesh, u, -120, 36.4, 4)
    return mesh


def leg_space(level):
    """Footrest, pedal, heater, cover of the wiper motor and the cables behind the legs."""
    mesh = FacetMesh()
    mesh.prism("cab_floor_plate", "x", [(-60, FLOOR), (330, FLOOR), (330, FLOOR + 90), (-60, FLOOR + 210)], (-248, 248))
    if level:
        return mesh
    slope = math.atan2(120, 390)
    rest = Panel((0, 135, FLOOR + 150), (0, math.sin(slope), math.cos(slope)), (0, -1, 0.3))
    pads = FacetMesh()
    for index in range(7):
        plate(pads, "rubber_seal", 96, 9, 2, 0, 4, -192, -130 + index * 42, 2)
        plate(pads, "rubber_seal", 96, 9, 2, 0, 4, 192, -130 + index * 42, 2)
    # Pedal of the vigilance system, on its axis.
    plate(pads, "pedal_steel", 262, 196, 10, 22, 27, 0, 20)
    for index in range(8):
        plate(pads, "rubber_seal", 236, 10, 3, 27, 31, 0, -58 + index * 22.4, 2)
    pads.turned("black_steel", "x", (0, -84, 16), [(-150, 0), (-150, 9), (150, 9), (150, 0)], 14)
    for side in (-1, 1):
        pads.box("black_steel", (side * 146 - 6, side * 146 + 6), (-104, -64), (0, 28), without=("bottom",))
    mesh.add(on(rest, pads))
    rear = Panel((0, -60, -470), (0, 1, 0))
    wall = FacetMesh()
    frame(wall, "cupboard_paint", [(420, 170, 0), (420, 170, 12), (416, 166, 15), (396, 146, 15), (394, 144, 2)], 8, 3, 0, -150)
    louvres(wall, "cupboard_paint", 394, 144, 9, 12, 0, -150, 10)
    # Cover of the wiper motor, held by four screws.
    frame(wall, "moulded_plastic", [(250, 170, 0), (250, 170, 70), (236, 156, 92), (190, 120, 100)], 16, 5, 60, 270)
    wall.polygon("moulded_plastic", at_height(rounded(190, 120, 0.4, 5, 60, 270), 100))
    for u in (-52, 172):
        for v in (192, 348):
            plate(wall, "moulded_plastic", 24, 20, 5, 0, 5, u, v, 3)
            socket_screw(wall, u + math.copysign(6, u - 60), v, 5, 4)
    # Cables and pipes, held by collars.
    for index, (diameter, material) in enumerate(((13, "cable_sheath"), (9, "cable_sheath"), (16, "cable_sheath"), (12, "pipe_steel"), (15, "pipe_steel"))):
        u = -226 + index * 21
        points = curve([(u, -400, 14), (u, -200, 14), (u + 4, 0, 14), (u, 180, 16), (u + 8, 300, 22), (u + 10, 405, 40)], 4)
        wall.bar(material, points, diameter, 10)
    for v in (-300, -40, 160):
        plate(wall, "brushed_steel", 122, 14, 3, 20, 23, -184, v, 2)
        for u in (-242, -126):
            screw(wall, u, v, 23, 3.4)
            wall.box("brushed_steel", (u - 5, u + 5), (v - 6, v + 6), (0, 20), without=("bottom", "top"))
    return mesh.add(on(rear, wall))


def under_desk(level):
    """Cupboards below the wings and the space for the legs."""
    mesh = FacetMesh()
    for side in (1, -1):
        for (x0, s0), (x1, s1) in zip(CUPBOARD_FRONT, CUPBOARD_FRONT[1:]):
            points = [(side * x0, s0, FLOOR), (side * x1, s1, FLOOR), (side * x1, s1, -30), (side * x0, s0, -30)]
            mesh.polygon("cupboard_paint", points if side < 0 else points[::-1])
        inner = [(side * 250, -60, FLOOR), (side * 250, 330, FLOOR), (side * 250, 330, UNDERSIDE), (side * 250, -60, UNDERSIDE)]
        mesh.polygon("cupboard_paint", inner if side < 0 else inner[::-1])
        if not level:
            places = [(side * x, s) for x, s in CUPBOARD_FRONT]
            mesh.add(on(upright(places[1], places[2], -480), cupboard_door(214, 700, side)))
            wide = upright(places[3], places[4], -480)
            mesh.add(on(wide, cupboard_door(196, 700, -side) if side > 0 else document_pocket()))
            # Skirting.
            for start, end in zip(places[1:], places[2:]):
                strip = FacetMesh()
                length = math.dist(start, end)
                strip.box("rubber_seal", (-length / 2 - 2, length / 2 + 2), (0, 60), (0, 5), without=("bottom",))
                mesh.add(on(upright(start, end, FLOOR), strip))
    mesh.polygon("cupboard_paint", [(250, -60, FLOOR), (-250, -60, FLOOR), (-250, -60, UNDERSIDE), (250, -60, UNDERSIDE)])
    mesh.polygon("cupboard_paint", [(250, -60, UNDERSIDE), (-250, -60, UNDERSIDE), (-250, 350, UNDERSIDE), (250, 350, UNDERSIDE)])
    return mesh.add(leg_space(level))


def desk(level):
    mesh = panel_sheets(level)
    for part in (left_instruments, centre_instruments, right_instruments, outer_left_instruments, outer_right_instruments):
        mesh.add(part(level))
    for part in (desk_top, desk_fittings, document_rest, keyboard, dash, under_desk):
        mesh.add(part(level))
    mesh.add(pantograph_plate())
    for panel in ("left", "centre", "right", "outer_left", "outer_right", "desk", "rest", "rest_front", "keyboard"):
        mesh.add(prints(panel, level))
    return mesh
