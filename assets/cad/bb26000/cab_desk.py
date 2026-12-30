"""Fixed desk: arc of seven panels, dash, table, console of the wheel, boxes below the wings."""

import math

from shapely.geometry import Polygon

from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import at_height, bezel, cap, collar, disc, gauge, inset, plate, rounded, screw, square_frame, stack
from ..z27500.detail_shapes import spindle, tube
from .cab_controls import direct_brake, flap, lens, on
from .cab_frame import *
from .cab_prints import PRINTS
from .sheets import Sheet

GREY, DARK, EDGE = "desk_blue_grey", "fascia_dark", "dash_edge"
UP = lambda z: lambda x, y: (x, y, z)


def corner(name, side, v, w=0):
    """Point of an edge of a panel. `side` is -1 on its left, 1 on its right."""
    _, foot, top = PANEL_SHAPES[name]
    return PANELS[name].place(side * (foot + (top - foot) * v / PANEL_HEIGHT) / 2, v, w)


def fascia_panels(mesh, level):
    names = list(PANEL_SHAPES)
    for name in names:
        _, foot, top = PANEL_SHAPES[name]
        outline = [(-foot / 2, 0), (foot / 2, 0), (top / 2, PANEL_HEIGHT), (-top / 2, PANEL_HEIGHT)]
        sheet = FacetMesh()
        if level:
            sheet.polygon(DARK, at_height(outline, 0))
        else:
            edge = inset(outline, 1.6)
            stack(sheet, DARK, [at_height(outline, -4), at_height(edge, 0)])
            sheet.polygon(DARK, at_height(edge, 0))
            for u, v in ((0, 10), (0, PANEL_HEIGHT - 9)):
                screw(sheet, u, v, 0, 3.6, "brass")
        mesh.add(on(name, sheet))
    # Grey posts between the panels, a little behind them, then the returns at both ends.
    for left, right in zip(names, names[1:]):
        mesh.patch(GREY, [corner(left, 1, -6, -5), corner(right, -1, -6, -5), corner(right, -1, PANEL_HEIGHT, -5), corner(left, 1, PANEL_HEIGHT, -5)])
    first, last = names[0], names[-1]
    wall = lambda y, z: side_lining(y, z)
    a, b = corner(first, -1, -6, -5), corner(first, -1, PANEL_HEIGHT, -5)
    mesh.patch(GREY, [wall(a[1] + 60, a[2]), a, b, wall(b[1] + 40, b[2])])
    a, b = corner(last, 1, -6, -5), corner(last, 1, PANEL_HEIGHT, -5)
    foot, top = (a[0] - 190, a[1] + 26, a[2]), (b[0] - 40, b[1] + 14, b[2])
    mesh.patch(GREY, [a, foot, top, b])
    # Its other side, seen from the seat of the second person.
    mesh.patch(GREY, [foot, (foot[0] - 30, -7900, foot[2]), (top[0] - 30, -7900, top[2]), top])


def arc_line(v, w):
    """Line along the tops or the feet of the panels, from left to right."""
    return [corner(name, side, v, w) for name in PANEL_SHAPES for side in (-1, 1)]


def dash(mesh, level):
    """Shelf below the windscreen, with a thick black edge that hangs over the panels."""
    line = arc_line(PANEL_HEIGHT, 0)
    z = line[0][2]
    front = [(front_width(z) - 52, corner_front(z) + 112), (-(front_width(z) - 52), corner_front(z) + 112)]
    rear = (half_width(z) - 76, corner_rear(z) + 64)
    left, right = (half_width(z) - 76, rear[1] + 60), (-1268, -7700)
    outline = [left, *((x, y) for x, y, _ in line), (line[-1][0] - 50, line[-1][1] + 14), (line[-1][0] - 70, -7700), right, front[1], front[0], rear]
    Sheet("dash_grey", outline).build(mesh, UP(z + 16))
    edge = [(left[0], left[1] + 4, z), *line, (line[-1][0] - 44, line[-1][1] + 16, z)]
    # Edge: a rounded strip along the arc, 26 mm towards the driver.
    centre = (DRIVER, CENTRE_Y)

    def ring(point):
        dx, dy = centre[0] - point[0], centre[1] - point[1]
        length = math.hypot(dx, dy)
        out = (dx / length, dy / length)
        profile = [(-14, 17), (4, 18), (18, 14), (26, 5), (26, -6), (19, -13), (4, -14)] if not level else [(-14, 17), (18, 14), (26, -6), (4, -14)]
        return [(point[0] + out[0] * a, point[1] + out[1] * a, z + b) for a, b in profile]

    rings = [ring(point) for point in edge]
    for low, high in zip(rings, rings[1:]):
        for k in range(len(low) - 1):
            mesh.patch(EDGE, [low[k], high[k], high[k + 1], low[k + 1]][::-1])
    mesh.patch(EDGE, rings[-1])
    # Beyond the arc, a wall between the two shelves.
    mesh.patch(GREY, [(line[-1][0] - 60, -7700, DESK), (-1345, -7700, DESK), (-1345, -7700, z + 16), (line[-1][0] - 60, -7700, z + 16)])
    if level == 0:
        chamfer = [(line[-1][0] - 60, -7698, z + 10), (right[0], -7698, z + 10), (right[0], -7692, z - 4), (line[-1][0] - 60, -7692, z - 4)]
        mesh.patch(EDGE, chamfer[::-1])


def table(mesh, level):
    """Top of the desk, with its folded edge."""
    outline = [*DESK_EDGE, (-440, -7020), (-1340, -7020), (-1340, -7660), (-1020, -7990), (1020, -7990), (1340, -7660)]
    shape = Polygon(outline)
    Sheet(GREY, shape).build(mesh, UP(DESK))
    edge = [*DESK_EDGE, (-440, -7020), (-1340, -7020)]
    profile = [(0, 0), (6, -1.5), (10, -6), (11, -12), (11, -30), (6, -36), (-40, -36)] if not level else [(0, 0), (10, -8), (10, -34), (-40, -36)]
    normals = []
    for index, (x, y) in enumerate(edge):
        before, after = edge[max(index - 1, 0)], edge[min(index + 1, len(edge) - 1)]
        dx, dy = after[0] - before[0], after[1] - before[1]
        length = math.hypot(dx, dy)
        normals.append((dy / length, -dx / length))
    normals = [(nx, ny) if ny > 0 else (-nx, -ny) for nx, ny in normals]
    rings = [[(x + nx * a, y + ny * a, DESK + b) for a, b in profile] for (x, y), (nx, ny) in zip(edge, normals)]
    for low, high in zip(rings, rings[1:]):
        for k in range(len(low) - 1):
            mesh.patch(GREY, [low[k], low[k + 1], high[k + 1], high[k]])


def soft_box(mesh, material, stations, panel, steps=4):
    """Moulded shape on a panel: (width, height, radius, w, v) from the foot upwards."""
    sheet = FacetMesh()
    rings = [at_height(rounded(width, height, radius, steps, 0, v), w) for width, height, radius, w, v in stations]
    stack(sheet, material, rings)
    sheet.polygon(material, rings[-1])
    mesh.add(on(panel, sheet))


def console(mesh, level):
    """Plinth on the table, then the housing in the middle of the wheel with its lid."""
    steps = 6 if level == 0 else 2
    ring = lambda width, depth, radius, z, y: [(x + DRIVER, y - v, z) for x, v in rounded(width, depth, radius, steps)]
    plinth = [ring(600, 430, 60, DESK - 1, -7380), ring(596, 426, 60, DESK + 5, -7380), ring(580, 410, 54, DESK + 11, -7382), ring(552, 384, 48, DESK + 13, -7384)]
    flip = lambda rings: [[(2 * DRIVER - x, y, z) for x, y, z in one] for one in rings]
    rings = flip(plinth)
    stack(mesh, GREY, rings)
    mesh.polygon(GREY, rings[-1])
    housing = [(372, 356, 90, -116, 0), (366, 350, 88, -40, 0), (356, 340, 84, -6, 0), (340, 326, 78, 3, 0), (318, 304, 70, 5, 0)]
    soft_box(mesh, GREY, housing, "console", steps)
    # Shoulders where the ring goes in.
    shoulder = FacetMesh()
    for side in (-1, 1):
        rings = [at_height(rounded(86, 96, 30, steps, side * 122, 118), w) for w in (0, 26)] + [at_height(rounded(70, 80, 26, steps, side * 120, 118), 33)]
        stack(shoulder, GREY, rings)
        shoulder.polygon(GREY, rings[-1])
    mesh.add(on("console", shoulder))
    # Lid: a wedge with a black tray, a sheet of paper under its frame.
    lid = PANELS["lid"]
    outline = [(-108, -132), (108, -132), (92, 132), (-92, 132)]
    foot = [PANELS["console"].place(*PANELS["console"].onto(lid.place(u, v, 0)), 4) for u, v in [(-112, -132), (112, -132), (94, 134), (-94, 134)]]
    top = [lid.place(u, v, 0) for u, v in outline]
    for k in range(4):
        mesh.patch(GREY, [foot[k], foot[(k + 1) % 4], top[(k + 1) % 4], top[k]])
    sheet = FacetMesh()
    plate(sheet, "satin_plastic", 214, 262, 5, 0, 6, steps=2)
    if level == 0:
        plate(sheet, "cab_paper", 188, 240, 1, 6, 8.6, 0, 6, 1)
        for u, v in ((-100, -122), (100, -122), (-100, 122), (100, 122)):
            screw(sheet, u, v, 6, 3.4)
        sheet.box("chrome", (-34, 34), (118, 128), (6, 17))
    mesh.add(on("lid", sheet))
    strip = FacetMesh()
    plate(strip, "satin_plastic", 186, 38, 3, -4, 1.4, steps=2)
    mesh.add(on("lid_front", strip))
    holes = FacetMesh()
    for u, v in ((124, 10), (118, -72)):
        collar(holes, "joint_shadow", u, v, [(6.6, 31), (6.6, 28), (6.2, 27.4)], 24)
    # Curved lever of the electric brake, on the right: fixed, the wheel already does it.
    mesh.add(on("console", holes))
    if level:
        return
    handle = FacetMesh()
    tube(handle, "gloss_plastic", [(150, -96, -22), (196, -128, -28), (232, -128, -20), (252, -114, 4)], 9, 12, 5)
    spindle(handle, "black_steel", (248, -116, 0), (300, -92, 30), [(0, 13), (8, 17), (30, 21), (46, 23), (54, 20), (58, 12)], 24)
    spindle(handle, "chrome", (248, -116, 0), (300, -92, 30), [(56, 14), (60, 14)], 24)
    plate(handle, "joint_shadow", 96, 12, 5, 5, 5.4, 120, -118, 2)
    spindle(handle, "gloss_plastic", (166, -26, -26), (238, -38, -26), [(0, 7), (22, 6.5), (28, 9), (54, 14), (62, 14), (66, 10)], 18)
    mesh.add(on("console", handle))


def fittings(mesh, level):
    """What the panels carry and does not move."""
    parts = {name: FacetMesh() for name in ("speaker_left", "gauges", "kvb", "speed", "switches", "speaker_right", "low_left", "low_right")}
    items = {item.name: item for item in PRINTS}
    square_frame(parts["speaker_left"], 0, 112, 98, 98, 76, 76, 13, 4, "instrument_black", level, 4, glass=level == 0)
    for u, material in ((-30, "button_white"), (30, "lens_amber")):
        fixed(parts["speaker_left"], u, 46, material, level)
    for name, (_, _, radius) in GAUGES.items():
        gauge(parts["gauges"], items[f"gauge_{name}"], radius, level)
    for u, material in ((-84, "gloss_plastic"), (28, "lens_amber"), (82, "lens_white")):
        fixed(parts["gauges"], u, 28, material, level)
    bezel(parts["gauges"], -28, 28, level)
    if level == 0:
        parts["gauges"].add(turned_switch().moved(-28, 28))
    # Indicator box and KVB, one above the other in the same dark housing.
    square_frame(parts["kvb"], *INDICATORS, 206, 108, 190, 94, 14, 7, "instrument_black", level, 5)
    plate(parts["kvb"], "instrument_black", 204, 126, 4, 0, 3.6, 0, 72, 2)
    if level == 0:
        for u, v in ((-94, 128), (94, 128), (-94, 18), (94, 18)):
            screw(parts["kvb"], u, v, 5, 3.8)
        x, y = KVB[0] + KVB_SIGNAL[0], KVB[1] + KVB_SIGNAL[1]
        collar(parts["kvb"], "satin_plastic", x, y, [(4, 19), (24, 18), (30, 16.6), (30, 14), (9, 11.4)], 32)
        for name, u in KVB_BUTTONS.items():
            parts["kvb"].box("kvb_cap", (KVB[0] + u - 7.6, KVB[0] + u + 7.6), (KVB[1] + KVB_ROW - 7.6, KVB[1] + KVB_ROW + 7.6), (4, 11.3 if name != "FC" else 5), without=("bottom",))
        plate(parts["kvb"], "satin_plastic", 86, 24, 3, 4, 6.4, KVB[0] - 27.5, KVB[1] + 18, 2)
    speed_box(parts["speed"], level)
    switches(parts["switches"], items, level)
    fixed(parts["speaker_right"], 24, 66, "button_white", level, 14, 12)
    low_boxes(parts, items, level)
    for name, part in parts.items():
        mesh.add(on(name, part))


def fixed(mesh, u, v, material, level, radius=11, height=8):
    bezel(mesh, u, v, level, radius + 6, radius + 0.5)
    mesh.add((lens(material, radius, height) if material.startswith("lens") else cap(material, level, radius, height)).moved(u, v))


def turned_switch():
    mesh = FacetMesh()
    collar(mesh, "gloss_plastic", 0, 0, [(4, 11), (12, 10), (13, 8)], 20)
    disc(mesh, "gloss_plastic", 0, 0, 13, 8, 20)
    mesh.box("gloss_plastic", (-5, 5), (-19, 6), (10, 22))
    return mesh


def speed_box(mesh, level):
    """Housing with cut corners that stands out of its panel."""
    half, height = 98, 42
    shape = [(-half, -8), (-half, 34), (-84, height + 4), (84, height + 4), (half, 34), (half, -8), (62, -height - 2), (-62, -height - 2)]
    ring = [(u, v + 146) for u, v in reversed(shape)]
    stack(mesh, "instrument_black", [at_height(ring, 0), at_height(ring, 16), at_height(inset(ring, 3), 19.6)])
    mesh.polygon("instrument_black", at_height(inset(ring, 3), 19.6))
    if level == 0:
        for u in (-88, 88):
            for v in (178, 126):
                screw(mesh, u * (1 if v > 150 else 0.86), v, 19.6, 4)


def switches(mesh, items, level):
    plate(mesh, "fascia_plate", 120, 112, 3, 0, 1.2, -57.5, 205, 2)
    square_frame(mesh, *SPEED_DIAL, 104, 104, 93, 93, 10, 4, "instrument_black", level, 3, glass=level == 0)
    if level:
        return
    for index in range(5):
        u = -92 + index * 32
        plate(mesh, "satin_plastic", 24, 34, 2, 0, 1.6, u, 132, 1)
        mesh.add(flap(up=index % 2 == 0).moved(u, 132, 1))
    for index in range(3):
        u = -28 + index * 32
        plate(mesh, "satin_plastic", 24, 34, 2, 0, 1.6, u, 52, 1)
        mesh.add(flap(up=index != 1).moved(u, 52, 1))
    for u in (-92, -60):
        plate(mesh, "fascia_plate", 24, 34, 2, 0, 1.4, u, 52, 1)


def low_boxes(parts, items, level):
    """Slanted boxes below both wings: lights, sanding and volume on the left, heating and radio on the right."""
    outline_left = [(-176, -128), (176, -128), (176, 150), (-176, 150)]
    for name, sign in (("low_left", 1), ("low_right", -1)):
        mesh = parts[name]
        mesh.polygon(GREY, at_height(outline_left, 0))
        stack(mesh, GREY, [at_height(outline_left, -330), at_height(outline_left, 0)])
        # Soft bumper at the foot.
        profile = [(0, -128), (16, -132), (24, -146), (18, -164), (0, -170), (-40, -168)]
        for (w0, v0), (w1, v1) in zip(profile, profile[1:]):
            mesh.patch("rubber_bumper", [(-182, v1, w1), (182, v1, w1), (182, v0, w0), (-182, v0, w0)])
        for u in (-182, 182):
            points = [(u, v, w) for w, v in profile]
            mesh.patch("rubber_bumper", points if u < 0 else points[::-1])
        # Lamp strip above the switches.
        plate(mesh, GREY, 340, 26, 4, 0, 16, 0, 138, 2)
    left, right = parts["low_left"], parts["low_right"]
    for index in range(7):
        u = -126 + index * 33
        if level == 0:
            plate(left, "switch_plate", 27, 40, 2, 0, 2, u, 66, 1)
            if index not in (0, 4):
                left.add(flap(up=index % 3 != 1).moved(u, 66, 2))
    for v, material in ((92, "gloss_plastic"), (16, "gloss_plastic"), (-60, "button_red")):
        fixed(left, 134, v, material, level, 14, 11)
    for v in (4, -66):
        collar(left, "switch_plastic", -62, v, [(1, 15), (14, 14), (16, 12)], 28)
        disc(left, "switch_plastic", -62, v, 16, 12, 28)
        left.box("needle_white", (-63, -61), (v, v + 11), (16, 16.4), without=("bottom",))
    if level == 0:
        plate(left, "fascia_plate", 96, 112, 7, 0, 3, 34, -40, 3)
        for u, v, material in ((14, -18, "button_red"), (58, -26, "button_green")):
            plate(left, "switch_plastic", 30, 34, 3, 3, 10, u, v, 2)
            plate(left, material, 25, 29, 3, 10, 14, u, v, 2)
        fixed(left, 26, -70, "satin_plastic", 0, 12, 9)
    collar(right, "gloss_plastic", -72, 14, [(1.2, 17), (16, 16), (18, 14)], 32)
    disc(right, "button_white", -72, 14, 18, 14, 32)
    fixed(right, -140, 72, "button_white", level, 14, 11)
    if level == 0:
        plate(right, "fascia_plate", 156, 84, 5, 0, 2.6, 62, 22, 3)
        collar(right, "button_red", 116, 36, [(3, 21), (12, 20), (15, 17), (13, 13)], 28)
        disc(right, "button_white", 116, 36, 12, 13, 28)


def on_table(mesh, level):
    """Plates and fixed handles that stand on the desk."""
    mesh.add(direct_brake().moved(1010, -7252, DESK + 2))
    flat = FacetMesh()
    # Rosette of the emergency button, then the base of the horn.
    collar(flat, "brushed_steel", -1118, 7196, [(0, 46), (4, 46), (6, 43), (6, 24)], 40)
    collar(flat, "black_steel", -128, 7430, [(0, 32), (4, 32), (9, 26), (12, 22)], 32)
    bezel(flat, -830, 7560, level, 20, 14.5)
    flat.add(cap("button_green", level, 14, 10).moved(-830, 7560))
    bezel(flat, -188, 7300, level, 23, 17.5)
    mesh.add(flat.mapped(lambda p: (-p[0], 70 - p[1], DESK + p[2])))
    if level == 0:
        for item in PRINTS:
            if item.name == "rotary_plate":
                turn = math.radians(item.angle)
                for u, v in ((-122, 50), (122, 50), (-122, -50), (122, -50)):
                    a, b = item.u + u * math.cos(turn) - v * math.sin(turn), item.v + u * math.sin(turn) + v * math.cos(turn)
                    head = FacetMesh()
                    screw(head, a, b, 3, 3.4)
                    mesh.add(head.mapped(lambda p: (-p[0], 70 - p[1], DESK + p[2])))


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
                sheet.polygon("fascia_plate", [foot[index], foot[following], face[following], face[index]])
        mesh.add(on(item.panel, sheet))


def desk(level):
    mesh = FacetMesh()
    fascia_panels(mesh, level)
    dash(mesh, level)
    table(mesh, level)
    console(mesh, level)
    fittings(mesh, level)
    on_table(mesh, level)
    printed(mesh, level)
    return mesh
