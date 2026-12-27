"""Desk, front panels with their fixed instruments, document rest and the dash up to the windscreen."""

import math

from ..shared.facets import FacetMesh
from .cab_dials import PRINTS
from .cab_frame import CENTRE_JOINT, FLOOR, HUMP, OUTER_JOINT, OVERHEAD_EDGE, PANELS, RIDGE, hump_height, hump_stations, on_front
from .cab_shapes import bezel, cap, collar, disc, facing, fixed_button, gauge, knob, on_panel, prints, screw, square_frame

BY_NAME = {item.name: item for item in PRINTS}
# Windows of the two bar indicators, open through the right panel: (left, right, bottom, top).
BAR_WINDOW = (-129.5, -90.5, 56, 136)
# Edge of the desk top on the left half, from the middle to the end behind the outer panel.
DESK_EDGE = [(0, 379), (180, 379), (205, 374), (262, 364), (290, 367), (312, 380), (350, 430), (415, 510), (468, 560), (510, 584), (560, 590), (620, 580), (700, 556), (770, 540)]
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


def panel_sheets(level):
    mesh = FacetMesh()
    centre = PANELS["centre"]
    foot, top = CENTRE_JOINT
    outline = [foot, (-foot[0], *foot[1:]), (-top[0], *top[1:]), top]
    mesh.polygon("cab_panel", outline)
    left = [OUTER_JOINT[0], foot, top, *(on_front(x, hump_height(x), "left") for x in hump_stations(level)[1:])]
    sheet = FacetMesh()
    sheet.polygon("cab_panel", left)
    mesh.add(sheet)
    right = [PANELS["right"].onto((-x, s, z)) for x, s, z in left][::-1]
    first, last, bottom, high = BAR_WINDOW
    pieces = [clipped(right, 0, first, False), clipped(right, 0, last, True)]
    between = clipped(clipped(right, 0, first, True), 0, last, False)
    pieces += [clipped(between, 1, bottom, False), clipped(between, 1, high, True)]
    sheet = FacetMesh()
    for piece in pieces:
        sheet.polygon("cab_panel", [(u, v, 0) for u, v in piece])
    mesh.add(on_panel("right", sheet))
    outer = FacetMesh()
    low, high = (PANELS["outer_left"].local(point)[:2] for point in OUTER_JOINT)
    outer.polygon("cab_panel", [(u, v, 0) for u, v in (OUTER_FOOT, low, high, OUTER_HEAD)])
    outer = on_panel("outer_left", outer)
    return mesh.add(outer).add(outer.mirrored())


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
    fixed_button(mesh, -39, -96, "black_plastic", level)
    if not level:
        mesh.add(knob().mapped(lambda p: (32 + p[0], -97 + p[1], 1.5 + p[2])))
        for u, v in ((-249, 326), (-207, -136), (200, 130), (182, -139)):
            screw(mesh, u, v)
    return on_panel("left", mesh)


def centre_instruments(level):
    mesh = FacetMesh()
    square_frame(mesh, -36, 46, 150, 150, 130, 130, 14, 5)
    square_frame(mesh, 128, 45, 130, 146, 118, 132, 9, 7)
    kvb = BY_NAME["kvb"]
    square_frame(mesh, kvb.u, kvb.v, 202, 80, kvb.width, kvb.height, 10, kvb.lift)
    mesh.box("black_plastic", (-170, -140), (24, 54), (0, 10.9), without=("bottom",))
    if not level:
        collar(mesh, "black_plastic", 51, -55, [(6, 17), (12, 17), (15, 15.5), (15, 12.6), (10, 12.6)], 24)
        for x in (-63.5, -41.5, -18.5, 4.5, 60.5):
            u, v = kvb.u + x, kvb.v - 20
            for sides in (((-8.2, 8.2), (7.6, 8.2)), ((-8.2, 8.2), (-8.2, -7.6)), ((-8.2, -7.6), (-8.2, 8.2)), ((7.6, 8.2), (-8.2, 8.2))):
                (x0, x1), (y0, y1) = sides
                mesh.box("black_plastic", (u + x0, u + x1), (v + y0, v + y1), (6, 8.5), without=("bottom",))
        mesh.add(knob().mapped(lambda p: (139 - p[0], -78 - p[1], 1.5 + p[2])))
        for u, v in ((-217, 111), (223, 109), (-198, -94), (198, -97)):
            screw(mesh, u, v)
        for u, v in ((-98, -46), (87, -46)):
            screw(mesh, u, v, 10, 3.6)
    return on_panel("centre", mesh)


def bar_housing(level):
    first, last, bottom, top = BAR_WINDOW
    mesh = FacetMesh()
    if level:
        mesh.box("black_plastic", (first - 6, last + 6), (bottom - 20, top + 18), (0, 10), without=("bottom",))
        return mesh
    middle = (first + last) / 2
    for u0, u1, v0, v1 in (
        (first - 6, first, bottom - 20, top + 18), (last, last + 6, bottom - 20, top + 18), (first, last, bottom - 20, bottom), (first, last, top, top + 18),
        (middle - 2.5, middle + 2.5, bottom, top),
    ):  # fmt: skip
        mesh.box("black_plastic", (u0, u1), (v0, v1), (-14, 10), without=("bottom",))
    for v in (bottom - 11, top + 9):
        for u in (middle - 12, middle + 12):
            screw(mesh, u, v, 10, 4)
    return mesh


def handset(level):
    """Telephone of the radio on its rest, with a spiral cord."""
    mesh = FacetMesh()
    u0, u1 = 118, 190
    for v0, v1, height, shrink in ((120, 200, 58, 4), (54, 122, 40, 9), (-24, 56, 54, 4)):
        outline = [(u0 + shrink, 0), (u1 - shrink, 0), (u1 - shrink, height - 14), (u1 - shrink - 14, height), (u0 + shrink + 14, height), (u0 + shrink, height - 14)]
        mesh.prism("black_plastic", "y", outline, (v0, v1))
    if level:
        return mesh
    mesh.box("grey_plastic", (150, 157), (60, 116), (40, 41), without=("bottom",))
    mesh.turned("black_plastic", "z", (146, -48, 0), [(0, 0), (0, 20), (14, 20), (18, 14), (18, 0)], 16)
    path = [(146, -50, 22), (112, -92, 24), (108, -128, 20), (134, -138, 18), (162, -120, 20), (166, -78, 26), (150, -40, 30), (150, -20, 26)]
    points, turns, sides = [], 40, 6
    for index in range(turns * sides + 1):
        place = index / (turns * sides) * (len(path) - 1)
        segment = min(int(place), len(path) - 2)
        a, b = path[segment], path[segment + 1]
        centre = [p + (q - p) * (place - segment) for p, q in zip(a, b)]
        du, dv = b[0] - a[0], b[1] - a[1]
        length = math.hypot(du, dv)
        angle = math.tau * index / sides
        points.append((centre[0] - dv / length * 9 * math.cos(angle), centre[1] + du / length * 9 * math.cos(angle), centre[2] + 9 * math.sin(angle)))
    mesh.bar("rubber", points, 4.6, 4)
    return mesh


def right_instruments(level):
    mesh = bar_housing(level).add(handset(level))
    square_frame(mesh, -111, -18, 98, 98, 88, 88, 12, 5)
    radio = BY_NAME["radio"]
    square_frame(mesh, radio.u, radio.v, 166, 242, radio.width, radio.height, 9, radio.lift)
    fixed_button(mesh, -137, -99, "button_green", level)
    fixed_button(mesh, -62, -101, "button_red", level)
    fixed_button(mesh, -11, -60, "button_white", level, height=13)
    if not level:
        collar(mesh, "button_red", 72, 200, [(8, 17), (26, 17), (30, 14), (30, 11), (24, 11)], 24)
        disc(mesh, "grey_plastic", 72, 200, 24, 11, 20)
        collar(mesh, "bare_steel", 66, -98, [(0, 9), (12, 9)], 12)
        collar(mesh, "black_plastic", 66, -98, [(8, 12), (26, 11), (27, 9)], 16)
        disc(mesh, "black_plastic", 66, -98, 27, 9, 16)
        for u, v in ((-199, 130), (-172, -142), (200, -143)):
            screw(mesh, u, v)
        for u, v in ((-40, 214), (106, 214), (106, -10)):
            screw(mesh, u, v, 9, 4)
    return on_panel("right", mesh)


def air_vent(mesh, u, v, level):
    sides = 14 if level else 36
    collar(mesh, "black_plastic", u, v, [(0, 61), (8, 61), (13, 57), (13, 47), (4, 43), (-30, 40)], sides)
    disc(mesh, "roof_dark", u, v, -30, 40, sides)
    if level:
        return
    for index in range(-2, 3):
        low = v + index * 16
        half = math.sqrt(42**2 - (abs(index) * 16 + 4) ** 2)
        mesh.prism("black_plastic", "x", [(low + 5, -8), (low - 5, 8), (low - 3, 8), (low + 7, -8)], (u - half, u + half))


def door_handle(mesh, u, v):
    """Conical handle of the door closing switch, to the left of its axis."""
    collar(mesh, "bare_steel", u, v, [(0, 9), (14, 9)], 12)
    outline = [(12, 0), (8, 11), (-4, 14), (-30, 10), (-74, 4.5), (-78, 0), (-74, -4.5), (-30, -10), (-4, -14), (8, -11)]
    mesh.prism("black_gloss", "z", [(u + a, v + b) for a, b in outline], (14, 28))


def door_buttons(mesh, left, right, square, v, moving, level):
    for u in (left, right):
        if u == moving:
            bezel(mesh, u, v, level)
        else:
            fixed_button(mesh, u, v, "button_white", level)
    mesh.box("black_plastic", (square - 13, square + 13), (v - 13, v + 13), (0, 14), without=("bottom",))


SWITCH_ROWS = ((-76, (-88, -63, -38, -13, 12, 37)), (-140, (-84, -59, -34, 16, 41, 66)))


def switch_box(mesh, level):
    mesh.box("black_plastic", (-122, 108), (-163, -45), (0, 8), without=("bottom",))
    if level:
        return
    for v, places in SWITCH_ROWS:
        for u in places:
            square_frame(mesh, u, v, 21, 42, 15, 35, 9.6, 4)
            mesh.box("roof_dark", (u - 7.5, u + 7.5), (v - 17.5, v + 17.5), (3, 4.2), without=("bottom",))
            if (v, u) != (-76, -38):
                # The other switches stay in their usual position, down.
                lever = FacetMesh()
                lever.prism("grey_plastic", "x", [(-6, 4), (6, 4), (-7, 30), (-14, 28)], (-7, 7))
                mesh.add(lever.moved(u, v))
    for u, v in ((-9, -140), (91, -140)):
        mesh.box("grey_plastic", (u - 10, u + 10), (v - 20, v + 20), (8, 9.4), without=("bottom",))
    collar(mesh, "bare_steel", 70, -82, [(8, 12), (10, 12), (11, 10)], 20)
    disc(mesh, "bare_steel", 70, -82, 11, 10, 20)
    mesh.box("roof_dark", (68.5, 71.5), (-88, -76), (11, 11.4), without=("bottom",))
    for u, v in ((-114, -53), (100, -53), (100, -155), (-114, -155)):
        screw(mesh, u, v, 8, 3.6)


def outer_left_instruments(level):
    mesh = FacetMesh()
    air_vent(mesh, 116, 236, level)
    bezel(mesh, -33, 184, level)
    door_buttons(mesh, -103, 42, -30, -4, -103, level)
    fixed_button(mesh, -153, -14, "black_plastic", level)
    switch_box(mesh, level)
    if not level:
        door_handle(mesh, -4, 88)
        for u, v in ((186, 287), (-74, 122), (-73, 40), (112, -178), (-175, -172), (-250, 300)):
            screw(mesh, u, v)
    return on_panel("outer_left", mesh)


def outer_right_instruments(level):
    mesh = FacetMesh()
    air_vent(mesh, -108, 242, level)
    door_buttons(mesh, -5, 98, 46, 213, 98, level)
    square_frame(mesh, 47, 28, 318, 262, 228, 174, 14, 9)
    if not level:
        door_handle(mesh, 205, 279)
        for u, v in ((-198, 296), (148, 306), (150, 246), (286, 340), (-120, -180), (200, -180)):
            screw(mesh, u, v)
        for u, v in ((-104, 151), (198, 151), (198, -95), (-104, -95)):
            screw(mesh, u, v, 14, 5)
    return on_panel("outer_right", mesh)


def desk_top(level):
    mesh = FacetMesh()
    edge = mirror_line(DESK_EDGE if not level else DESK_EDGE[::2])
    foot, outer = CENTRE_JOINT[0], OUTER_JOINT[0]
    end = PANELS["outer_left"].place(*OUTER_FOOT)
    back = [(-end[0], end[1]), (-outer[0], outer[1]), (-foot[0], foot[1]), (foot[0], foot[1]), (outer[0], outer[1]), (end[0], end[1])]
    # Tucked a little under the panels.
    mesh.polygon("cab_desk", [(x, s, 0) for x, s in edge] + [(x, s - 3, 0) for x, s in back])
    roll = DESK_ROLL if not level else [DESK_ROLL[index] for index in (0, 4, 5, 7)]
    rows = [[(x, s, z) for x, s in outset(edge, distance)] for distance, z in roll]
    for upper, lower in zip(rows, rows[1:]):
        for k in range(len(edge) - 1):
            mesh.patch("cab_desk", [lower[k], lower[k + 1], upper[k + 1], upper[k]])
    return mesh


def desk_fittings(level):
    mesh = FacetMesh()
    # Slot of the brake handle, turned towards the driver.
    slot = FacetMesh()
    if level:
        slot.box("black_plastic", (-15, 15), (-64, 64), (0, 9), without=("bottom",))
    else:
        for x_range, y_range in (((-16, -8), (-66, 66)), ((8, 16), (-66, 66)), ((-8, 8), (-66, -52)), ((-8, 8), (52, 66))):
            slot.box("black_plastic", x_range, y_range, (0, 10), without=("bottom",))
        slot.box("roof_dark", (-8, 8), (-52, 52), (0, 1), without=("bottom",))
    turn = math.radians(22)
    slot = slot.mapped(lambda p: (-419 + p[0] * math.cos(turn) - p[1] * math.sin(turn), -225 + p[0] * math.sin(turn) + p[1] * math.cos(turn), p[2]))
    mesh.add(slot)
    mesh.turned("cab_desk", "z", (-527, -312, 0), [(0, 0), (0, 44), (6, 44), (8, 42), (8, 0)], 14 if level else 32)
    if not level:
        mesh.turned("button_white", "z", (-527, -312, 0), [(8, 0), (8, 25), (14, 24), (14, 0)], 24)
        for u, v in ((-318, -254), (-424, -398)):
            bezel(mesh, u, v, level, 18, 12)
            disc(mesh, "black_gloss", u, v, 3, 12, 16)
        bezel(mesh, 313, -261, level, 20, 14.5)
        mesh.turned("black_plastic", "z", (310, -140, 0), [(0, 0), (0, 27), (4, 26), (6, 22), (6, 0)], 24)
        mesh.box("black_plastic", (185, 214), (-104, -76), (0, 12), without=("bottom",))
        for side in (-1, 1):
            screw(mesh, -527 + side * 32, -312 + side * 12, 8, 4)
    return on_panel("desk", mesh)


def document_rest(level):
    """Raised box in the middle of the desk, with rounded edges."""
    mesh = FacetMesh()
    outline = [(-176, 0), (176, 0)]
    corner = [(0, 12), (3.5, 3.5), (12, 0)] if not level else [(0, 10), (10, 0)]
    section = [(176 - a, 62 - b) for a, b in corner]
    front, rear = 376, 26
    ring = [(176, 0), *section, *[(-x, z) for x, z in reversed(section)], (-176, 0)]
    shrink = lambda points, a, b: [(x - math.copysign(a if z > 45 else 0, x), z - (b if z > 45 else 0)) for x, z in points]
    rows = [(rear, ring), (front - 14, ring), (front - 4, shrink(ring, 1, 3.5)), (front, shrink(ring, 4, 13))]
    for (s0, first), (s1, second) in zip(rows, rows[1:]):
        for k in range(len(ring) - 1):
            a, b, c, d = first[k], first[k + 1], second[k + 1], second[k]
            mesh.patch("cab_desk", [(a[0], s0, a[1]), (d[0], s1, d[1]), (c[0], s1, c[1]), (b[0], s0, b[1])])
    mesh.polygon("cab_desk", [(x, front, z) for x, z in rows[-1][1]][::-1])
    mesh.polygon("cab_desk", [(x, rear, z) for x, z in ring])
    if not level:
        # Lever of the set speed on the left side, socket on the right side.
        mesh.box("black_plastic", (176, 206), (178, 196), (24, 42))
        mesh.turned("black_plastic", "x", (0, 330, 28), [(-176, 0), (-176, 18), (-179, 18), (-179, 0)], 16)
        frames = FacetMesh()
        for u in (-104, 96):
            square_frame(frames, u, 15, 34, 24, 27, 19, 2, 0.4)
        mesh.add(on_panel("rest_front", frames))
    return mesh


def keyboard(level):
    mesh = FacetMesh()
    mesh.box("grey_plastic", (-124, 124), (-68, 68), (-46, 6.6), without=("bottom",))
    if not level:
        for u, v in ((-114, -58), (114, -58), (-114, 58), (114, 58)):
            collar(mesh, "black_plastic", u, v, [(7, 7), (9, 6)], 12)
            disc(mesh, "black_plastic", u, v, 9, 6, 12)
    return on_panel("keyboard", mesh)


def pantograph_plate():
    item = BY_NAME["pantograph_plate"]
    foot, face = [(u, v, 0) for u, v, _ in item.corners(item.outline_points())], item.corners(item.outline_points())
    mesh = FacetMesh()
    for k in range(4):
        mesh.polygon("black_plastic", [foot[k], foot[(k + 1) % 4], face[(k + 1) % 4], face[k]])
    return on_panel("desk", mesh)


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
    rows = [
        row(lambda x, h: front(x, h, 0, 0)), row(lambda x, h: front(x, h, 2, 6)), row(lambda x, h: front(x, h, 8, 9)), row(lambda x, h: front(x, h, 20, 8)),
        ridge(-204, 16), ridge(-212, 4), ridge(-222, 0), ridge(-236, 1), ridge(-250, 12), ridge(-268, 40),
        ridge(-470, 0, 0.62), ridge(-820, 0, 0.25, 30), row(lambda x, h: (squeeze(x, 706), -1236, 0)),
    ]  # fmt: skip
    if level:
        rows = [rows[index] for index in (0, 2, 5, 7, 10, 11, 12)]
    mesh = FacetMesh()
    # Closes the corner between the end of the ridge, the outer panel and the overhead panel.
    end = HUMP[-1][0]
    corner = [OVERHEAD_EDGE[0], (690, -204, 421), front(end, HUMP[-1][1], 20, 8), (738, 4, 480)]
    for side in (1, -1):
        points = [(side * x, s, z) for x, s, z in corner]
        facing(mesh, "cab_dash", points, (0, 0, 2000))
    for index, (low, high) in enumerate(zip(rows, rows[1:])):
        material = "black_plastic" if index == 0 and not level else "cab_dash"
        for k in range(len(stations) - 1):
            mesh.patch(material, [low[k], low[k + 1], high[k + 1], high[k]])
    return mesh


def under_desk(level):
    """Cupboards below the wings and the space for the legs."""
    mesh = FacetMesh()
    edge = [(250, 330), (300, 352), (340, 440), (450, 556), (560, 570), (700, 536), (790, 524)]
    for side in (1, -1):
        for (x0, s0), (x1, s1) in zip(edge, edge[1:]):
            points = [(side * x0, s0, FLOOR), (side * x1, s1, FLOOR), (side * x1, s1, -30), (side * x0, s0, -30)]
            mesh.polygon("cab_cupboard", points if side < 0 else points[::-1])
        inner = [(side * 250, -60, FLOOR), (side * 250, 330, FLOOR), (side * 250, 330, UNDERSIDE), (side * 250, -60, UNDERSIDE)]
        mesh.polygon("cab_cupboard", inner if side < 0 else inner[::-1])
        if not level:
            # Handle of the cupboard door.
            mesh.box("black_plastic", sorted((side * 388, side * 430)), (518, 556), (-250, -140))
    mesh.polygon("cab_cupboard", [(250, -60, FLOOR), (-250, -60, FLOOR), (-250, -60, UNDERSIDE), (250, -60, UNDERSIDE)])
    mesh.polygon("cab_cupboard", [(250, -60, UNDERSIDE), (-250, -60, UNDERSIDE), (-250, 350, UNDERSIDE), (250, 350, UNDERSIDE)])
    # Footrest with the pedal of the vigilance system.
    mesh.prism("cab_floor", "x", [(-60, FLOOR), (330, FLOOR), (330, FLOOR + 90), (-60, FLOOR + 210)], (-248, 248))
    if not level:
        mesh.prism("bare_steel", "x", [(20, FLOOR + 186), (200, FLOOR + 130), (200, FLOOR + 150), (20, FLOOR + 206)], (-150, 150))
    return mesh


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
