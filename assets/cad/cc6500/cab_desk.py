"""Desk of the driver: table with its slanted front, arc of panels, console of the wheel, side box, radio, right table."""

from shapely.geometry import Polygon

from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import at_height, bezel, body, cap, collar, disc, gauge, inset, pane, plate, screw, square_frame, stack
from ..z27500.detail_shapes import chamfered_box, resampled, rod, smooth_path, spindle, tube
from .cab_controls import FLAPS, figure, on, written
from .cab_frame import *
from .cab_prints import PRINTS, finish_of

BLACK, PANEL, STEEL, SHADOW = "desk_black", "panel_black", "polished_steel", "deep_shadow"
ITEMS = {item.name: item for item in PRINTS}
DESK_LOW = 2332


def facing_out(mesh, material, points, inside):
    """Flat outline seen from the side opposite to a point."""
    normal = cross(subtract(points[1], points[0]), subtract(points[2], points[0]))
    middle = [sum(axis) / len(points) for axis in zip(*points)]
    mesh.polygon(material, points if dot(normal, subtract(middle, inside)) > 0 else points[::-1])


def slab(mesh, material, outline, low, high):
    """Board from its plan (x, y), with its edges."""
    mesh.prism(material, "z", outline, (low, high))


def table(mesh, level):
    """Top of the desk, cut in its middle by the slanted strip of the switches, and the apron below it."""
    left, right = 1070, 124
    a, b = DRIVER + STRIP_LEFT, DRIVER - STRIP_RIGHT
    top = [(left, DESK_FRONT), (a, DESK_FRONT), (a - 34, -8215), (b + 34, -8215), (b, DESK_FRONT), (right, DESK_FRONT), (right, DESK_BACK), (left, DESK_BACK)]
    low = [(left, DESK_FRONT), (a, DESK_FRONT), (a - 34, -8128), (b + 34, -8128), (b, DESK_FRONT), (right, DESK_FRONT), (right, DESK_BACK), (left, DESK_BACK)]
    middle = (DRIVER, -8480, 2400)
    upper, lower = [(x, y, DESK) for x, y in top], [(x, y, DESK_LOW) for x, y in low]
    for outline, way in ((upper, 1), (lower, -1)):
        # Cut in convex pieces: the front edge is hollow.
        for piece in ((0, 1, 2, 7), (2, 3, 6, 7), (3, 4, 5, 6)):
            facing_out(mesh, BLACK, [outline[k] for k in piece], (DRIVER, -8480, 2400 - way))
    for k in range(8):
        j = (k + 1) % 8
        if k in (1, 3):
            # Cheeks between the apron and the slanted strip.
            facing_out(mesh, BLACK, [upper[k], upper[j], lower[j]] if k == 1 else [upper[k], upper[j], lower[k]], middle)
            facing_out(mesh, BLACK, [upper[k], lower[j], lower[k]] if k == 1 else [upper[j], lower[j], lower[k]], middle)
        else:
            facing_out(mesh, BLACK, [upper[k], upper[j], lower[j], lower[k]], middle)
    if level:
        return
    apron = FacetMesh()
    for u, _ in APRON_BUTTONS.values():
        plate(apron, PANEL, 46, 64, 4, -0.5, 2, u, 2414, 2)
        bezel(apron, u, 2400, 0, 19, 13)
    # Finger recess under the left part, and two blind screws.
    apron.box(SHADOW, (-1030, -960), (2352, 2372), (0.3, 1), without=("bottom",))
    for u in (-985, -240):
        screw(apron, u, 2442, 0, 6)
    mesh.add(on("apron", apron))


def switch_strip(mesh, level):
    strip = FacetMesh()
    middle = (STRIP_RIGHT - STRIP_LEFT) / 2
    plate(strip, PANEL, 358, 110, 3, -0.5, 2.4, middle, 0, 2)
    plate(strip, PANEL, 272, 28, 9, 2.2, 3.4, -26, 0, 3)
    if level == 0:
        taken = {*FLAPS.values(), (5, 1), (6, 1)}
        for row, v in enumerate(TUMBLER_ROWS):
            for k, u in enumerate(TUMBLERS):
                if (k, row) in taken:
                    plate(strip, SHADOW, 11, 36, 1, 2.2, 2.9, u, v, 1)
                else:
                    # Place without a switch.
                    plate(strip, "satin_plastic", 13, 36, 1, 2.2, 5, u, v, 1)
        for u in (-166, 206):
            for v in (-47, 47):
                screw(strip, u - 4 if u > 0 else u + 4, v, 2.4, 4)
        for u in (-155, -93.5, -26, 41.5, 103):
            screw(strip, u, 0, 3.4 if abs(u + 26) > 124 else 3.6, 3.4)
    mesh.add(on("switches", strip))


def boards(mesh, level):
    """Sheets of the instrument panels, the hood over them and its sides."""
    names = list(PANEL_SHAPES)
    tops = []
    for name in names:
        sheet = FacetMesh()
        corners = board_corners(name)
        edge = inset(corners, 1)
        stack(sheet, PANEL, [at_height(edge, -6), at_height(edge, 0)])
        sheet.polygon(PANEL, at_height(edge, 0))
        sheet.polygon(SHADOW, at_height(inset(corners, -4), -5))
        mesh.add(on(name, sheet))
        tops.append([PANELS[name].place(u, v - 2) for u, v in (corners[3], corners[2])])
    line_ = [tops[0][0], *(between(a[1], b[0]) for a, b in zip(tops, tops[1:])), tops[-1][1]]
    # Hood: from the wall, over the panels, to a round lip towards the driver. Its middle stands a little higher.
    stations = []
    for k, (a, b) in enumerate(zip(line_, line_[1:])):
        for j in range(4 if level == 0 else 1):
            stations.append(between(a, b, j / (4 if level == 0 else 1)))
    stations.append(line_[-1])
    first, last = stations[0][0], stations[-1][0]
    rings = []
    for x, y, z in stations:
        share = 1 - abs((x - (first + last) / 2) / ((first - last) / 2)) ** 2
        lift = 14 * share
        rings.append([(x, DESK_BACK + 4, 2672), (x, y - 20, z + 22 + lift), (x, y + 26, z + 26 + lift), (x, y + 38, z + 18 + lift), (x, y + 36, z + 8 + lift), (x, y + 24, z + 4 + lift), (x, y - 14, z - 2)])
    for low, high in zip(rings, rings[1:]):
        for k in range(6):
            mesh.patch(BLACK, [low[k], low[k + 1], high[k + 1], high[k]])
    for ring, way in ((rings[0], 1), (rings[-1], -1)):
        facing_out(mesh, BLACK, ring, (ring[0][0] - way * 100, -8600, 2650))
    # Sides of the housing, down to the table.
    for name, k, way in ((names[0], 0, 1), (names[-1], 1, -1)):
        corners = inset(board_corners(name), 2)
        foot, head = (PANELS[name].place(*corners[j], -3) for j in ((0, 3) if k == 0 else (1, 2)))
        low_back, high_back = (foot[0], DESK_BACK + 2, DESK - 2), (head[0], DESK_BACK + 2, 2671)
        foot = (foot[0], foot[1], DESK - 2)
        inside = (head[0] - way * 400, -8650, 2600)
        facing_out(mesh, BLACK, [foot, head, high_back], inside)
        facing_out(mesh, BLACK, [foot, high_back, low_back], inside)
    if level == 0:
        # Lamp of the hood, in its middle.
        x, y, z = between(line_[1], line_[2])
        chamfered_box(mesh, "ashtray_steel", (x - 27, x + 27), (y - 8, y + 47), (z + 30, z + 50), 4)
        for name in names[:-1]:
            half = PANEL_SHAPES[name][0] / 2
            sheet = FacetMesh()
            for u in (-half + 12, half - 12):
                for v in (12, PANEL_HEIGHT - 14):
                    screw(sheet, u, v, 0, 5)
            mesh.add(on(name, sheet))


def between(a, b, share=0.5):
    return tuple(p + (q - p) * share for p, q in zip(a, b))


def gauges(mesh, level):
    sheet = FacetMesh()
    x, y = KVB
    plate(sheet, PANEL, 182, 80, 3, 0, 3.6, x, y, 2)
    plate(sheet, PANEL, 196, 37, 2, 0, 4.4, *WHEELS, 2)
    for name, (_, _, radius) in GAUGES.items():
        gauge(sheet, ITEMS[f"gauge_{name}"], radius, level)
    square_frame(sheet, *SCREEN, 128, 104, 100, 76, 16, 4, "instrument_black", level, 8)
    pane(sheet, 100, 76, 4.2, *SCREEN, "screen_off")
    if level == 0:
        a, b = x + KVB_SIGNAL[0], y + KVB_SIGNAL[1]
        collar(sheet, "satin_plastic", a, b, [(4, 19), (24, 18), (30, 16.6), (30, 14), (9, 11.4)], 32)
        plate(sheet, "satin_plastic", 86, 24, 3, 4, 6.4, x - 27.5, y + 18, 2)
        for u in (-86, 86):
            for v in (-34, 34):
                screw(sheet, x + u, y + v, 3.6, 3)
    mesh.add(on("gauges", sheet))


def meters(mesh, level):
    """Five upright meters, side by side, under curved glasses."""
    sheet = FacetMesh()
    for index, u in enumerate(METERS):
        square_frame(sheet, u, METER_V, 48, 138, 32, METER_HEIGHT, 15, 4, "instrument_black", level, 3)
        if level == 0:
            for v in (-64, 64):
                screw(sheet, u, METER_V + v, 15, 3.4)
            # Curved glass: three strips.
            arc_ = [(-METER_HEIGHT / 2, 6), (-METER_HEIGHT / 4, 12.6), (METER_HEIGHT / 4, 12.6), (METER_HEIGHT / 2, 6)]
            for (v0, w0), (v1, w1) in zip(arc_, arc_[1:]):
                sheet.polygon("dial_glass", [(u - 15.8, METER_V + v0, w0), (u + 15.8, METER_V + v0, w0), (u + 15.8, METER_V + v1, w1), (u - 15.8, METER_V + v1, w1)])
    mesh.add(on("meters", sheet))


def notches(mesh, level):
    """Repeater of the notches: a large black disc with its little window, and the battery meter below."""
    sheet = FacetMesh()
    (u, v), sides = REPEATER, 56 if level == 0 else 14
    collar(sheet, PANEL, u, v, [(0, 82), (10, 82), (13, 79), (14, 75)], sides)
    window = [(-25, 118), (-31, 140), (-18, 149), (18, 149), (31, 140), (25, 118)]
    if level:
        disc(sheet, PANEL, u, v, 14, 75, sides)
    else:
        face = Polygon([(u + 75 * math.cos(math.tau * k / sides), v + 75 * math.sin(math.tau * k / sides)) for k in range(sides)])
        figure(sheet, PANEL, face.difference(Polygon(window)), 14)
    square_frame(sheet, 0, 62, 112, 52, 96, 36, 14, 6, "instrument_black", level, 3, glass=level == 0)
    if level == 0:
        rim = inset(window[::-1], -5)
        stack(sheet, PANEL, [at_height(rim, 14), at_height(rim, 17), at_height(window[::-1], 17), at_height(window[::-1], REPEATER_LIFT - 1)])
        # Mark of the notch that is read.
        sheet.polygon("sticker_red", [(-2.4, 118.5, REPEATER_LIFT + 0.6), (2.4, 118.5, REPEATER_LIFT + 0.6), (0, 123, REPEATER_LIFT + 0.6)])
        for k in range(6):
            a = math.tau * (k + 0.5) / 6
            screw(sheet, u + 74 * math.cos(a), v + 74 * math.sin(a), 13.6, 3.6)
        for s in (-1, 1):
            screw(sheet, s * 51, 62, 12.6, 3.4)
    mesh.add(on("notches", sheet))


def recorder(mesh, level):
    """Speed recorder: its own box, in front of the other panels."""
    sheet = FacetMesh()
    half, top = 95, PANEL_HEIGHT - 10
    outline = [(-half, 2), (half, 2), (half, top), (-half, top)]
    stack(sheet, PANEL, [at_height(outline, 0), at_height(outline, BOX_DEPTH - 4), at_height(inset(outline, 4), BOX_DEPTH)])
    sheet.polygon(PANEL, at_height(inset(outline, 4), BOX_DEPTH))
    u, v = SPEED_DIAL
    collar(sheet, "instrument_black", u, v, [(BOX_DEPTH, 88), (BOX_DEPTH + 9, 86), (BOX_DEPTH + 11, 82), (BOX_DEPTH + 11, 78), (BOX_DEPTH + 2, 75)], 56 if level == 0 else 16)
    if level == 0:
        disc(sheet, "dial_glass", u, v, BOX_DEPTH + 9, 78, 48)
        for s in (-1, 1):
            collar(sheet, "button_white", s * 78, top - 14, [(BOX_DEPTH, 9), (BOX_DEPTH + 2, 9), (BOX_DEPTH + 3, 7)], 24)
            disc(sheet, "button_white", s * 78, top - 14, BOX_DEPTH + 3, 7, 24)
        # Joint of the lower lid, its lock with the key and the slot of the paper.
        sheet.box("joint_shadow", (-half + 5, half - 5), (100, 101.6), (BOX_DEPTH + 0.1, BOX_DEPTH + 0.4), without=("bottom",))
        plate(sheet, "ashtray_steel", 52, 17, 8, BOX_DEPTH, BOX_DEPTH + 1.4, 0, 74, 5)
        collar(sheet, "brass", 0, 88, [(BOX_DEPTH, 8), (BOX_DEPTH + 8, 7), (BOX_DEPTH + 9, 4)], 18)
        body(sheet, "brass", [((0, 88, BOX_DEPTH + 8), (1.4, 0, 0), (0, 4, 0)), ((0, 88, BOX_DEPTH + 18), (1.4, 0, 0), (0, 4, 0)), ((0, 88, BOX_DEPTH + 20), (1.6, 0, 0), (0, 10, 0)), ((0, 88, BOX_DEPTH + 34), (1.6, 0, 0), (0, 10, 0)), ((0, 88, BOX_DEPTH + 36), (1, 0, 0), (0, 7, 0))], 12, 0.8)
    mesh.add(on("speed", sheet))
    if level == 0:
        # Wing nut on its right side.
        x, y, z = PANELS["speed"].place(half, 150, 20)
        out = PANELS["speed"].u
        far = tuple(p + 22 * d for p, d in zip((x, y, z), out))
        spindle(mesh, STEEL, (x, y, z), far, [(0, 8), (8, 8), (10, 4), (20, 4)], 14)
        rod(mesh, STEEL, (far[0], far[1] - 13, far[2] - 4), (far[0], far[1] + 13, far[2] + 4), 4, 10)


def console(mesh, level):
    """Round casting below the wheel with the scale of the notches, both side dials, and the lid of its head."""
    sheet = FacetMesh()
    sides = 80 if level == 0 else 16
    collar(sheet, BLACK, 0, 0, [(-62, 205), (-20, 200), (0, 197), (3.4, 194), (3.4, 188)], sides)
    disc(sheet, PANEL, 0, 0, 3.5, 189, sides)
    for v in (74, -26):
        # Blocks of both selectors on the right.
        collar(sheet, PANEL, 188, v, [(-40, 40), (18, 39), (21.4, 36), (21.4, 30)], 32 if level == 0 else 10)
        if level == 0:
            for s in (-1, 1):
                screw(sheet, 188 + s * 24, v - 27, 21.4, 3)
    if level == 0:
        plate(sheet, PANEL, 60, 150, 8, 2, 24, -168, 40, 3)
        plate(sheet, PANEL, 34, 30, 5, 23.6, 32, -178, 28, 3)
    else:
        plate(sheet, PANEL, 60, 150, 2, 2, 24, -168, 40, 1)
    mesh.add(on("console", sheet))
    lid = FacetMesh()
    half, length, thick = LID[0] / 2, LID[1], LID[2]
    outline = [(-half, -length / 2), (half, -length / 2), (half, length / 2), (-half, length / 2)]
    stack(lid, BLACK, [at_height(inset(outline, 2), -thick), at_height(outline, -thick + 3), at_height(outline, -2), at_height(inset(outline, 2.4), 0)])
    lid.polygon(BLACK, at_height(inset(outline, 2.4), 0))
    lid.polygon(BLACK, at_height(inset(outline, 2), -thick)[::-1])
    if level == 0:
        for u in (-half + 14, half - 14):
            for v in (-length / 2 + 14, length / 2 - 14):
                screw(lid, u, v, 0, 4.6)
        # Folded edge at the foot of the lid.
        lid.box(BLACK, (-half + 6, half - 6), (-length / 2 + 2.6, -length / 2 + 6), (-1, 9), without=("bottom",))
    mesh.add(on("lid", lid))
    # Foot of the lid, on the console.
    mesh.box(PANEL, (DRIVER - 96, DRIVER + 96), (-8520, -8310), (DESK + 4, 2545), without=("bottom", "top"))


def small_controls(mesh, level):
    """What stands on the desk of the driver and does not move."""
    if level:
        return
    sheet = FacetMesh()
    at = {name: (-x, ahead) for name, (x, ahead) in CONTROLS.items()}
    # Two dark plates let into the top.
    plate(sheet, PANEL, 92, 76, 3, -0.5, 1.4, *at["socket"], 2)
    plate(sheet, PANEL, 150, 150, 6, -0.5, 1.2, -258, 8418, 3)
    plate(sheet, PANEL, 62, 190, 4, -0.5, 0.6, -894, 8426, 3)
    u, v = at["surcharge"]
    collar(sheet, "chrome", u, v, [(0, 21), (6, 20), (8, 17)], 30)
    disc(sheet, SHADOW, u, v, 8, 17.2, 30)
    u, v = at["brake"]
    collar(sheet, "gloss_plastic", u, v, [(0, 24), (5, 23.5), (9, 21), (10, 17), (10, 15.4), (3, 15.4)], 32)
    disc(sheet, SHADOW, u, v, 3, 15.4, 24)
    u, v = at["screw_button"]
    collar(sheet, "chrome", u, v, [(0, 15), (4, 14), (6, 8), (5, 6.4)], 24)
    disc(sheet, SHADOW, u, v, 5, 6.5, 24)
    for name, radius in (("big_flow", 15), ("rearm", 15)):
        u, v = at[name]
        collar(sheet, "chrome", u, v, [(0, 24), (5, 23), (9, 19), (9, 16)], 32)
        disc(sheet, SHADOW, u, v, 2, radius + 1, 24)
    u, v = at["cut_out"]
    sheet.box("gloss_plastic", (u - 5, u + 5), (v - 12, v + 12), (1, 9), without=("bottom",))
    u, v = at["key_left"]
    collar(sheet, "brass", u, v, [(0, 17), (5, 16), (7, 14)], 26)
    disc(sheet, "ashtray_steel", u, v, 7, 14, 26)
    sheet.box(SHADOW, (u - 11, u + 11), (v - 1.4, v + 1.4), (7.1, 7.5), without=("bottom",))
    u, v = at["plug"]
    collar(sheet, "gloss_plastic", u, v, [(0, 17), (9, 16), (12, 13)], 24)
    disc(sheet, "satin_plastic", u, v, 12, 13, 24)
    u, v = at["alert"]
    collar(sheet, "gloss_plastic", u, v, [(1, 21), (12, 20), (14, 17)], 30)
    disc(sheet, SHADOW, u, v, 4, 17.1, 24)
    u, v = at["alert_off"]
    collar(sheet, "button_white", u, v, [(1, 23), (3, 22), (4, 19)], 30)
    disc(sheet, "button_white", u, v, 4, 19, 30)
    u, v = at["acknowledge"]
    collar(sheet, "brass", u, v, [(0, 20), (6, 19), (8, 17), (8, 14.6)], 30)
    # Slot of the brake of the locomotive, in the side box.
    u, v = -DIRECT_BRAKE[0], DIRECT_BRAKE[1]
    plate(sheet, "ashtray_steel", 30, 74, 2, 7.5, 9.2, u, v, 2)
    plate(sheet, SHADOW, 20, 62, 2, 9, 9.6, u, v, 1)
    mesh.add(on("desk", sheet))


def side_box(mesh, level):
    """Console on the left of the desk, and the black case behind it."""
    x0, x1, top = 1078, 1338, DESK + 8
    outline = [(x0, -8176), (x1, -8176), (x1 - 10, -8648), (x0, -8648)]
    slab(mesh, BLACK, outline, DESK_LOW + 18, top)
    case = [(-8640, top - 2), (-8640, 2694), (-8664, 2702), (-8790, 2702), (-8790, top - 2)]
    mesh.prism(BLACK, "x", case, (1092, 1316))
    if level:
        return
    sheet = FacetMesh()
    # Yellow quadrant of the loudness of the radio, and its knob.
    quadrant = [(36 * math.cos(math.pi * k / 12), 36 * math.sin(math.pi * k / 12)) for k in range(13)] + [(-20, 0), (20, 0)]
    for a, b in zip(quadrant[:12], quadrant[1:13]):
        sheet.polygon("button_yellow", [(20 + a[0], a[1], 0.6), (20 + b[0], b[1], 0.6), (20 + b[0] * 0.5, b[1] * 0.5, 0.6), (20 + a[0] * 0.5, a[1] * 0.5, 0.6)])
    for k in range(6):
        turn = math.radians(165 - 30 * k)
        figure(sheet, SHADOW, written(str(k + 1), 5, 0.02, 20 + 28 * math.cos(turn), 28 * math.sin(turn)), 0.9)
    for u in (-94, 100):
        screw(sheet, u, 96, 0, 5)
    mesh.add(on("side_box", sheet))
    for x in (1120, 1290):
        spindle(mesh, "screw_steel", (x, -8720, 2701), (x, -8720, 2710), [(0, 9), (6, 9), (9, 6)], 14)


def radio_box(mesh, level):
    """Radio, handset, and the switches of the lamps, on the right table."""
    sheet = FacetMesh()
    outline = [(-188, 0), (188, 0), (188, 236), (-188, 236)]
    stack(sheet, PANEL, [at_height(outline, -5), at_height(outline, 0)])
    sheet.polygon(PANEL, at_height(outline, 0))
    plate(sheet, "radio_face", 152, 212, 3, 0, 8.4, -106, 118, 2)
    if level == 0:
        for u, v in RADIO_KNOBS.values():
            collar(sheet, "gloss_plastic", u, v, [(8, 15), (11, 14), (11, 9)], 28)
        collar(sheet, "button_red", *RADIO_ALARM, [(8, 24), (13, 23), (13, 20), (8.6, 20)], 36)
        # Cradle and handset.
        plate(sheet, "satin_plastic", 62, 214, 6, 0, 20, 6, 118, 3)
        hand = lambda w, a, b: [((6, v, w_ + w), (a * s, 0, 0), (0, 0, b * s)) for v, w_, s in ((8, 14, 0.7), (16, 16, 1), (58, 16, 1.02), (72, 20, 0.8), (164, 20, 0.8), (178, 16, 1.02), (224, 14, 1.04), (236, 12, 0.72))]
        body(sheet, "satin_plastic", hand(26, 31, 24), 40, 0.55)
        # Three flaps in their steel frames, the selector and two round buttons.
        for u, width in zip(RADIO_FLAPS.values(), (24, 48, 24)):
            plate(sheet, "ashtray_steel", width, 40, 2, 0, 2.4, u, 164, 2)
            for shift in (-11, 11) if width > 30 else (0,):
                plate(sheet, SHADOW, 9, 26, 1, 2.2, 2.8, u + shift, 164, 1)
        for u, v in WIPER_BUTTONS.values():
            bezel(sheet, u, v, 0, 21, 16)
        for side, sign in ((-1, "+"), (1, "-")):
            figure(sheet, "needle_white", written(sign, 7, 0.02, WIPER_FLOW[0] + side * 19, WIPER_FLOW[1]), 0.6)
        for u in (-180, -36, 48, 182):
            for v in (10, 226):
                screw(sheet, u, v, 0 if abs(u) > 181 or u > 0 else 8.4, 3.6)
    mesh.add(on("radio", sheet))
    place = PANELS["radio"].place
    left, right = place(-188, 236, -5), place(188, 236, -5)
    low_left, low_right = place(-188, 0, -5), place(188, 0, -5)
    back = [(left[0], DESK_BACK + 3, 2640), (right[0], DESK_BACK + 3, 2640)]
    feet = [(low_left[0], DESK_BACK + 3, TABLE), (low_right[0], DESK_BACK + 3, TABLE)]
    inside = (left[0] / 2 + right[0] / 2, -8700, 2540)
    facing_out(mesh, PANEL, [left, right, back[1], back[0]], inside)
    facing_out(mesh, PANEL, [low_left, left, back[0], feet[0]], inside)
    facing_out(mesh, PANEL, [low_right, right, back[1], feet[1]], inside)
    if level == 0:
        # Curly cord from the foot of the handset.
        x, y, z = place(0, 6, 30)
        path = [(x, y, z), (x - 4, y + 34, TABLE + 26), (x - 40, y + 62, TABLE + 17), (x - 104, y + 52, TABLE + 17), (x - 116, y + 16, TABLE + 18), (x - 60, y + 4, TABLE + 17)]
        coil = []
        for k, (a, b, c) in enumerate(resampled(smooth_path(path, 10), 3.4)):
            turn = k * 1.05
            coil.append((a + 8 * math.cos(turn), b + 5 * math.sin(turn), c + 8 * math.sin(turn)))
        tube(mesh, "rubber_seal", coil, 2.6, 7, 1)


def right_table(mesh, level):
    """Long table on the right, its cupboard below, the plate of the pantographs, the racks for papers."""
    x0, x1 = 120, -1344
    top = [(x0, -8330), (-700, -8330), (x1, -8470), (x1, DESK_BACK), (x0, DESK_BACK)]
    slab(mesh, BLACK, top, TABLE - 42, TABLE)
    if level:
        mesh.box("cupboard_olive", (-690, 100), (-8790, -8400), (FLOOR, TABLE - 40), without=("top", "bottom"))
        return
    sheet = FacetMesh()
    u, v = -PANTOGRAPH[0], PANTOGRAPH[1]
    plate(sheet, BLACK, 262, 196, 4, -0.5, 2, u + 20, v + 14, 2)
    plate(sheet, PANEL, 178, 150, 12, 2, 14.6, u, v, 4)
    collar(sheet, "ashtray_steel", u, v, [(14.6, 21), (15.4, 20)], 30)
    for a in (-76, 76):
        for b in (-62, 62):
            screw(sheet, u + a, v + b, 14.6, 5)
    # Slot of the horn lever with its two screws.
    u, v = -HORN[0], HORN[1]
    plate(sheet, "ashtray_steel", 26, 52, 10, -0.5, 2, u, v, 5)
    plate(sheet, SHADOW, 15, 40, 7, 1.8, 2.5, u, v, 5)
    for b in (-38, 38):
        screw(sheet, u + 6, v + b, 0.2, 6)
    mesh.add(on("table", sheet))
    # Ash tray that hangs from the front edge.
    chamfered_box(mesh, "ashtray_steel", (26, 108), (-8328, -8266), (2352, 2436), 5)
    chamfered_box(mesh, "ashtray_steel", (22, 112), (-8332, -8258), (2434, 2446), 3)
    cupboard(mesh)
    rack(mesh)


def cupboard(mesh):
    """Heater below the right table, behind its expanded metal, and the switch of the heating."""
    face = -8392
    mesh.box("cupboard_olive", (-690, 96), (-8790, face), (FLOOR, TABLE - 44), without=("top", "bottom"))
    chamfered_box(mesh, "cupboard_olive", (-676, 82), (face, face + 14), (FLOOR + 62, 2360), 4)
    x0, x1, z0, z1 = -560, -60, 1640, 2250
    mesh.polygon(SHADOW, [(x1, face + 14.6, z0), (x0, face + 14.6, z0), (x0, face + 14.6, z1), (x1, face + 14.6, z1)])
    for k in range(26):
        for lean in (-1, 1):
            # Crossed wires of the mesh, cut at the edges of the opening.
            start = x0 - 320 + k * 44
            a, b = (start, z0), (start + 340, z1)
            if lean < 0:
                a, b = (b[0], z0), (a[0], z1)
            ends = clipped(a, b, x0, x1)
            if ends:
                (xa, za), (xb, zb) = ends
                y = face + 17 + lean
                mesh.closed("mesh_olive", flat_bar((xa, y, za), (xb, y, zb), 4, 2))
    for box in ((x0 - 14, x1 + 14, z0 - 14, z0 + 4), (x0 - 14, x1 + 14, z1 - 4, z1 + 14), (x0 - 14, x0 + 4, z0 + 2, z1 - 2), (x1 - 4, x1 + 14, z0 + 2, z1 - 2)):
        mesh.box("cupboard_olive", box[:2], (face + 13, face + 24), box[2:])
    tube(mesh, "cupboard_olive", [(-230, face + 14, 2300), (-232, face + 52, 2300), (-250, face + 56, 2300), (-390, face + 56, 2300), (-408, face + 52, 2300), (-410, face + 14, 2300)], 9, 12, 3)
    chamfered_box(mesh, "button_yellow", (-26, 64), (face + 14, face + 16), (2286, 2312), 0.6)


def clipped(a, b, x0, x1):
    """Part of a segment between two values of x."""
    (xa, za), (xb, zb) = a, b
    shares = sorted((((x0 - xa) / (xb - xa)), ((x1 - xa) / (xb - xa))))
    low, high = max(0, shares[0]), min(1, shares[1])
    if high - low < 0.02:
        return None
    return [(xa + (xb - xa) * s, za + (zb - za) * s) for s in (low, high)]


def flat_bar(a, b, width, depth):
    """Strip in an upright plane that faces the rear."""
    length = math.hypot(b[0] - a[0], b[2] - a[2])
    sx, sz = -(b[2] - a[2]) / length * width / 2, (b[0] - a[0]) / length * width / 2
    ring = lambda p: [(p[0] + sx, p[1] - depth / 2, p[2] + sz), (p[0] - sx, p[1] - depth / 2, p[2] - sz), (p[0] - sx, p[1] + depth / 2, p[2] - sz), (p[0] + sx, p[1] + depth / 2, p[2] + sz)]
    p, q = ring(a), ring(b)
    return [p[::-1], q, *([p[k], p[(k + 1) % 4], q[(k + 1) % 4], q[k]] for k in range(4))]


def rack(mesh):
    """Pigeonholes for the papers, leaning against the front wall on the right."""
    x0, x1 = -1290, -420
    foot, head = (-8600, TABLE + 4), (-8790, 2626)
    for x in (x0, -1076, -860, -640, x1 - 12):
        mesh.prism("cupboard_olive", "x", [foot, (foot[0] - 20, foot[1]), (head[0], head[1] - 26), (head[0], head[1] + 34), (foot[0] - 30, foot[1] + 62)], (x, x + 12))
    length = math.dist(foot, head)
    dy, dz = (head[0] - foot[0]) / length, (head[1] - foot[1]) / length
    for along in (6, 92, 178):
        y, z = foot[0] + dy * along, foot[1] + dz * along
        mesh.prism("cupboard_olive", "x", [(y, z), (y + 42, z + 40), (y + 38, z + 44), (y - 4, z + 4)], (x0 + 6, x1 - 6))
    mesh.prism("cupboard_olive", "x", [(foot[0] - 8, foot[1]), (foot[0] - 16, foot[1]), (head[0] - 6, head[1] + 8), (head[0] + 2, head[1] + 8)], (x0 + 4, x1 - 4))


def printed(mesh, level):
    """The printed faces, with the edge of those that stand out."""
    for item in PRINTS:
        if level and item.name.startswith("label"):
            continue
        sheet = FacetMesh()
        face = item.corners(item.outline_points())
        sheet.polygon(finish_of(item), face)
        if level == 0 and item.name.startswith("label"):
            foot = [(u, v, 0) for u, v, _ in face]
            for k in range(len(face)):
                j = (k + 1) % len(face)
                sheet.polygon("button_yellow", [foot[k], foot[j], face[j], face[k]])
        mesh.add(on(item.panel, sheet))


def desk(level):
    mesh = FacetMesh()
    table(mesh, level)
    switch_strip(mesh, level)
    boards(mesh, level)
    gauges(mesh, level)
    meters(mesh, level)
    notches(mesh, level)
    recorder(mesh, level)
    console(mesh, level)
    small_controls(mesh, level)
    side_box(mesh, level)
    radio_box(mesh, level)
    right_table(mesh, level)
    printed(mesh, level)
    return mesh

