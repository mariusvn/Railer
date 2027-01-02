"""Desk, its instrument panels, and the cabinets with the monitors on both sides of the windscreen."""

from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import bezel, collar, curve, disc, frame, gauge, plate, screw
from ..z27500.detail_shapes import chamfered_box, rod, spindle, tube
from .cab_controls import on, turned
from .cab_frame import *
from .cab_parts import PARTS
from .cab_prints import PRINTS
from .dimensions import interpolate, nose_u
from .nose import GLASS_SIDE, MASK_DEPTH
from .skin import facing

SLATE, LIP, CHARCOAL, CABINET_PAINT, GREY, SHADOW = "desk_slate", "desk_lip", "panel_charcoal", "cabinet_slate", "lining_grey", "joint_shadow"
FACES = {item.name: item for item in PRINTS}
# Their faces belong to the nodes of the screens: see cab_controls.py.
SCREEN_FACES = {part.shape[1] for part in PARTS if part.shape and part.shape[0] == "screen"}


def mirrored_line(half):
    return [(-x, s) for x, s in reversed(half) if x] + list(half)


def printed(mesh, panel, level):
    """The printed faces of a panel. Labels lie flat on it, the other ones have an edge."""
    sheet = FacetMesh()
    for item in PRINTS:
        if item.panel != panel or item.name in SCREEN_FACES or (level and item.name.startswith("label")):
            continue
        sheet.polygon("cab_prints", item.corners(item.outline_points()))
    mesh.add(on(panel, sheet))



def board(mesh, panel, width, height, level, material=CHARCOAL, gap=1.5, screws=3, v0=0):
    """Plate of an instrument panel with its joint and its screws."""
    sheet = FacetMesh()
    half = width / 2
    plate(sheet, material, width - 2 * gap, height - 2 * gap, 4, -6, 0, 0, v0 + height / 2, 3)
    if level == 0:
        for k in range(screws):
            for v in (v0 + 11, v0 + height - 11):
                u = (k / (screws - 1) - 0.5) * (width - 24)
                collar(sheet, "black_steel", u, v, [(0, 5), (1.8, 5), (2.6, 3.8)], 16)
                disc(sheet, "black_steel", u, v, 2.6, 3.8, 16)
        facing_strip(sheet, half, v0, height)
    mesh.add(on(panel, sheet))


def facing_strip(sheet, half, v0, height):
    """Dark ground of the joints. It goes past the plate on every side, behind the next one: no light comes through."""
    sheet.polygon(SHADOW, [(-half - 14, v0 - 20, -7), (half + 14, v0 - 20, -7), (half + 14, v0 + height + 3, -7), (-half - 14, v0 + height + 3, -7)])


def screen_frame(sheet, u, v, width, height, depth=7, material="instrument_black"):
    frame(sheet, material, [(width + 30, height + 30, 0), (width + 30, height + 30, depth), (width + 26, height + 26, depth + 1.5), (width + 4, height + 4, depth + 1.5), (width, height, 2)], 5, 3, u, v)


def rings(mesh, level):
    """Black rings around the buttons. The buttons themselves are nodes of their own."""
    for part in PARTS:
        if not part.shape or part.shape[0] != "button" or part.shape[2] < 7.5:
            continue
        (u, v, w), radius, sheet = part.spot, part.shape[2], FacetMesh()
        bezel(sheet, 0, 0, level, radius + 5, radius + 0.5)
        mesh.add(on(part.panel, sheet.moved(u, v, w if part.panel.startswith("monitors") else 0)))


def centre_panel(mesh, level):
    board(mesh, "centre", WIDTHS["centre"], PANEL_HEIGHT, level, screws=5)
    sheet = FacetMesh()
    screen_frame(sheet, *DMI, 262, 196, 5)
    plate(sheet, "instrument_black", 264, 198, 2, 0, 1.6, *DMI, 2)
    frame(sheet, "instrument_black", [(162, 202, 0), (162, 202, 3.4), (150, 190, 3.4), (150, 190, 2)], 3, 2, -176, 128)
    bezel(sheet, -176 + 48, 128 + 35, level, 13, 10.5)
    plate(sheet, "instrument_black", 44, 96, 4, 0, 4, 262, 132, 2)
    if level == 0:
        for k in range(9):
            angle = math.radians(-120 + 30 * k)
            disc(sheet, "needle_white", 262 + 17 * math.sin(angle), 128 + 17 * math.cos(angle), 4.2, 0.9, 10)
    mesh.add(on("centre", sheet))
    printed(mesh, "centre", level)


def screen_panels(mesh, level):
    for name in ("screen_left", "screen_right"):
        board(mesh, name, WIDTHS["screen"], PANEL_HEIGHT, level)
    left, right = FacetMesh(), FacetMesh()
    screen_frame(left, *TRAIN_SCREEN, 211, 158)
    screen_frame(right, *INFORMATION, 211, 158)
    if level == 0:
        # Two small lights beside each screen.
        for sheet, u in ((left, -130), (right, -146)):
            for v in (150, 132):
                disc(sheet, "needle_white", u, v, 0.4, 1.8, 16)
    mesh.add(on("screen_left", left)).add(on("screen_right", right))


def side_panels(mesh, level):
    for name in ("side_left", "side_right"):
        board(mesh, name, WIDTHS["side"], PANEL_HEIGHT, level)
    left, right = FacetMesh(), FacetMesh()
    # Radio: its plate around the glass and the keys, and the cradle of its handset.
    u, v = RADIO[0] - 4, RADIO[1] + 2
    plate(left, "instrument_black", 128, 172, 4, 0, 1.6, u, v, 3)
    frame(left, "instrument_black", [(RADIO_GLASS[0] + 8, RADIO_GLASS[1] + 8, 1.6), (RADIO_GLASS[0] + 8, RADIO_GLASS[1] + 8, 4), (*RADIO_GLASS, 4), (*RADIO_GLASS, 2)], 3, 2, *RADIO)
    plate(left, "instrument_black", 46, 196, 8, 0, 9, -178, 128, 3)
    for name, (u, v, radius) in GAUGES.items():
        gauge(right, FACES[f"gauge_{name}"], radius, level)
    if level == 0:
        # Joint between the gauges and the switches.
        right.box(SHADOW, (-97, -95), (4, PANEL_HEIGHT - 4), (0, 0.9), without=("bottom",))
    mesh.add(on("side_left", left)).add(on("side_right", right))
    printed(mesh, "side_right", level)
    if level == 0:
        # Cord of the handset, hanging beside the desk.
        foot, head = PANELS["side_left"].place(-186, 34, 20), PANELS["side_left"].place(-196, -70, 40)
        loops = []
        path = curve([foot, tuple((a + b) / 2 + d for a, b, d in zip(foot, head, (4, 12, 0))), head], 12)
        for k, point in enumerate(path):
            angle = k * 2.1
            loops.append((point[0] + 9 * math.cos(angle), point[1] + 9 * math.sin(angle), point[2]))
        tube(mesh, "cable_sheath", loops, 4, 8, 2)


def desk_top(mesh, level):
    foot, edge = mirrored_line(list(FOOT[1:])), mirrored_line(EDGE)
    smooth = [(x, s) for x, s, _ in curve([(x, s, 0) for x, s in edge], 1 if level else 4)]
    outline = [(x, s, DESK) for x, s in smooth] + [(x, s, DESK) for x, s in reversed(foot)]
    facing(mesh, SLATE, outline, (0, 0, 1))
    # Rounded lip, then the front of the desk down to the knees.
    profile = [(0, 0), (16, -4), (29, -14), (36, -30), (36, -52), (20, -74), (-6, -80)] if level == 0 else [(0, 0), (34, -24), (20, -76)]
    rings, normals = [], []
    for out, down in profile:
        line, normals = [], []
        for k, (x, s) in enumerate(smooth):
            a, b = smooth[max(k - 1, 0)], smooth[min(k + 1, len(smooth) - 1)]
            length = math.dist(a, b)
            nx, ns = -(b[1] - a[1]) / length, (b[0] - a[0]) / length
            line.append((x + nx * out, s + ns * out, DESK + down))
            normals.append((nx, ns))
        rings.append(line)
    for low, high in zip(rings, rings[1:]):
        for k in range(len(low) - 1):
            for three in ((low[k], low[k + 1], high[k + 1]), (low[k], high[k + 1], high[k])):
                if min(math.dist(three[0], three[1]), math.dist(three[1], three[2]), math.dist(three[0], three[2])) > 0.05:
                    facing(mesh, LIP, list(three), (*normals[k], 0.5 if high[0][2] > DESK - 60 else -0.5))
    for line in (0, -1):
        for way in (-1, 1):
            facing(mesh, LIP, [(ring[line][0] - 0.5 * way, *ring[line][1:]) for ring in rings], (-way, 0, 0))
    # Underside and the back of the knee space.
    under = [(x, s, DESK - 78) for x, s, _ in rings[-1]] + [(x, s + 30, DESK - 78) for x, s in reversed(foot)]
    facing(mesh, "instrument_black", under, (0, 0, -1))
    if level == 0:
        # Joint of the three plates of the desk, with their screws.
        for side in (-1, 1):
            strip = [(side * 118, 1196), (side * 122, 1400), (side * 100, 1462)]
            for a, b in zip(strip, strip[1:]):
                facing(mesh, SHADOW, [(a[0] - 1, a[1], DESK + 0.4), (a[0] + 1, a[1], DESK + 0.4), (b[0] + 1, b[1], DESK + 0.4), (b[0] - 1, b[1], DESK + 0.4)], (0, 0, 1))
            for x, s in ((130, 1448), (300, 1462), (470, 1526), (555, 1604), (640, 1440), (330, 1130), (560, 1262)):
                if side < 0 and x in (300, 555):
                    continue  # Below the ring of a button.
                collar(mesh, "black_steel", side * x, s, [(DESK, 6), (DESK + 2, 6), (DESK + 3, 4.4)], 18)
                disc(mesh, "black_steel", side * x, s, DESK + 3, 4.4, 18)


def desk_fittings(mesh, level):
    """What stands on the desk without moving."""
    sheet = FacetMesh()
    at = lambda x, s: on_desk(x, s)[:2]
    plate(sheet, "satin_aluminium", 74, 136, 5, 0, 1, *at(-225, 1400), 3)
    plate(sheet, "instrument_black", 40, 100, 4, 0, 1, *at(*SET_SPEED), 3)
    plate(sheet, "instrument_black", 36, 60, 3, 0, 2, *at(186, 1291), 2)
    # Tray of the desk, in front of the driver. It stays empty.
    plate(sheet, CHARCOAL, 214, 292, 6, 0, 2, *at(18, 1318), 3)
    for x, s in (ACKNOWLEDGE, (300, 1290)):
        bezel(sheet, *at(x, s), level, 21, 14.6)
    collar(sheet, "instrument_black", *at(*EMERGENCY), [(0, 44), (5, 44), (8, 41), (8, 34.6), (1, 34.6)], 12 if level else 48)
    if level == 0:
        # Hand-held radio lying on the desk.
        radio = FacetMesh()
        chamfered_box(radio, "hand_radio", (-66, 66), (-26, 26), (0.5, 32), 7)
        chamfered_box(radio, "hand_radio", (62, 112), (-9, 9), (8, 24), 5)
        plate(radio, "instrument_black", 44, 34, 3, 31, 33, -22, 0, 3)
        sheet.add(turned(radio, -12).moved(*at(-345, 1262)))
    mesh.add(on("desk", sheet))
    printed(mesh, "desk", level)
    rings(mesh, level)


def pedestal(mesh, level):
    """Sides of the desk down to the floor, the wall behind the knees and the foot rest."""
    for side in (-1, 1):
        # Navy end of the side panel, then the cupboard below it.
        x0, s0 = FOOT[3]
        top = PANELS["side_left" if side > 0 else "side_right"]
        a, b = (top.place(-WIDTHS["side"] / 2 if side > 0 else WIDTHS["side"] / 2, v) for v in (0, PANEL_HEIGHT))
        # Same edge as the far side of the cabinet: see cabinets().
        foot = PANELS["monitors_left" if side > 0 else "monitors_right"].place(-side * (WIDTHS["monitors"] / 2 - 24), -60, 0)
        c, d = (foot[0], foot[1], b[2]), (foot[0], foot[1], a[2])
        for three in ([a, b, d], [b, c, d]):
            facing(mesh, "side_navy", three, (-side, 0.4, 0))
        outline = [(side * 830, 1850), (side * 700, 1830), (side * 640, 1772), (side * 560, 1640), (side * 470, 1560)]
        for (x1, s1), (x2, s2) in zip(outline, outline[1:]):
            facing(mesh, CABINET_PAINT, [(x1, s1 - 34, FLOOR), (x2, s2 - 34, FLOOR), (x2, s2 - 34, DESK - 76), (x1, s1 - 34, DESK - 76)], (-side, 1, 0))
        facing(mesh, CABINET_PAINT, [(side * 470, 1526, FLOOR), (side * 470, 1150, FLOOR), (side * 470, 1150, DESK - 76), (side * 470, 1526, DESK - 76)], (-side, 0, 0))
        facing(mesh, CABINET_PAINT, [(side * 830, 1816, FLOOR), (side * 1400, 1816, FLOOR), (side * 1400, 1816, DESK), (side * 830, 1816, DESK)], (0, 1, 0))
        # A little lower than the desk, which goes over it.
        facing(mesh, SLATE, [(side * 800, 1580, DESK - 2), (side * 800, 1850, DESK - 2), (side * 1400, 1850, DESK - 2), (side * 1400, 1580, DESK - 2)], (0, 0, 1))
        facing(mesh, LIP, [(side * 800, 1850, DESK - 2), (side * 1400, 1850, DESK - 2), (side * 1400, 1816, DESK - 60), (side * 800, 1816, DESK - 60)], (0, 1, 0))
        if level == 0:
            for x in (900, 1180):
                chamfered_box(mesh, "satin_plastic", (side * x - 8, side * x + 8), (1816, 1834), (FLOOR + 480, FLOOR + 560), 3)
            chamfered_box(mesh, CABINET_PAINT, sorted((side * 850, side * 1340)), (1812, 1824), (FLOOR + 90, DESK - 110), 3)
    facing(mesh, "instrument_black", [(-470, 1150, FLOOR), (470, 1150, FLOOR), (470, 1150, DESK - 76), (-470, 1150, DESK - 76)], (0, 1, 0))
    rest = [(1210, FLOOR), (1560, FLOOR), (1560, FLOOR + 90), (1300, FLOOR + 190), (1210, FLOOR + 190)]
    mesh.prism("floor_rubber", "x", rest, (-420, 420))


def cabinets(mesh, level):
    """Cabinet with the monitors on the left, the one with the switches on the right, and the panels that join them to the
    windscreen."""
    low, high = CABINET_HEIGHTS
    for side, name in ((1, "left"), (-1, "right")):
        panel = PANELS[f"monitors_{name}"]
        half = WIDTHS["monitors"] / 2
        height = (high - low) / math.cos(math.radians(CABINET_LEAN))
        sheet = FacetMesh()
        # Raised border around the face.
        frame(sheet, CABINET_PAINT, [(2 * half, height, -40), (2 * half, height, 14), (2 * half - 10, height - 10, 20), (2 * half - 46, height - 46, 20), (2 * half - 56, height - 56, 0)], 16, 3, 0, height / 2)
        plate(sheet, CHARCOAL, 2 * half - 48, height - 48, 4, -2, 0, 0, height / 2, 2)
        if side > 0:
            for v, (w, h) in ((560, (300, 225)), (205, (260, 195))):
                frame(sheet, "instrument_black", [(w + 52, h + 66, 0), (w + 52, h + 66, 14), (w + 44, h + 58, 17), (w + 4, h + 4, 17), (w, h, 2)], 8, 3, 0, v - 8)
        else:
            plate(sheet, CHARCOAL, 330, 400, 6, 0, 5, 0, 500, 3)
            plate(sheet, CHARCOAL, 330, 235, 6, 0, 5, 0, 160, 3)
            if level == 0:
                for v in (508, 388):
                    plate(sheet, "label_plate", 46, 52, 2, 5, 6, -95, v, 2)
                # Badge reader.
                plate(sheet, "instrument_black", 104, 116, 10, 5, 26, 92, 142, 4)
                plate(sheet, "label_plate", 70, 82, 8, 26, 30, 92, 146, 4)
                collar(sheet, SHADOW, 92, 186, [(30.2, 15), (30.2, 0.5)], 32)
                for u in (-150, 150):
                    for v in (316, 684, 60, 262):
                        screw(sheet, u, v, 5, 5, "black_steel")
        mesh.add(on(f"monitors_{name}", sheet))
        printed(mesh, f"monitors_{name}", level)
        # Cheek towards the windscreen: from the near edge of the cabinet to the frame of the glass.
        count = 8 if level == 0 else 4
        line, glass = [], []
        for k in range(count):
            z = LEDGE + (3430 - LEDGE) * k / (count - 1)
            near = panel.place(side * half, (min(max(z, low - 48), high + 60) - low) / math.cos(math.radians(CABINET_LEAN)), 6)
            line.append((near[0], near[1], z))
            x, s = glass_edge(z)
            glass.append((side * x, s, z))
        for a, b, c, d in zip(line, line[1:], glass, glass[1:]):
            mid = [tuple((p + q) / 2 + extra for p, q, extra in zip(m, n, (side * 26, -10, 0))) for m, n in ((a, c), (b, d))]
            for p, q, r, t in ((a, b, mid[1], mid[0]), (mid[0], mid[1], d, c)):
                facing(mesh, GREY, [p, q, r], (-side, 0.5, 0))
                facing(mesh, GREY, [p, r, t], (-side, 0.5, 0))
        # Hood between the cabinet and the instrument panels, with the plate of the three knobs.
        hood(mesh, side, panel, half, level)
        speaker(mesh, side, level)
        # Top of the cabinet up to the ceiling, and its far side.
        far, near = panel.place(-side * half, height, 0), panel.place(side * half, height, 0)
        foot = panel.place(-side * (half - 24), -60, 0)
        facing(mesh, GREY, [near, far, (far[0], far[1], 3440), (near[0], near[1], 3440)], (-side, 1, 0))
        outer = [(foot[0], foot[1], DESK), (foot[0], foot[1], low), far, (far[0], far[1], CEILING + 20)]
        for a, b in zip(outer, outer[1:]):
            wall = [(side * (side_wall(a[1], min(max(p[2], 1300), 3250)) + 20), p[1] - 10, p[2]) for p in (a, b)]
            facing(mesh, GREY, [a, b, wall[1]], (0, 1, 0))
            facing(mesh, GREY, [a, wall[1], wall[0]], (0, 1, 0))


def glass_edge(z):
    """(x, s) where the side of the windscreen meets the lining, at a height."""
    points = [(height, x) for x, height in GLASS_SIDE]
    x = interpolate(points, min(max(z, points[0][0]), points[-1][0])) + 22
    place = nose_point(nose_u(x, max(z, 2372)), max(z, 2372), MASK_DEPTH + 30)
    return place[0], place[1]


def hood(mesh, side, panel, half, level):
    """Slanted visor over the instrument panels, from the ledge to the foot of the cabinet."""
    name = "left" if side > 0 else "right"
    screens, sides = PANELS[f"screen_{name}"], PANELS[f"side_{name}"]
    top = [screens.place(side * WIDTHS["screen"] / 2, PANEL_HEIGHT, 0), screens.place(-side * WIDTHS["screen"] / 2, PANEL_HEIGHT, 0), sides.place(-side * WIDTHS["side"] / 2, PANEL_HEIGHT, 0)]
    lip = [(p[0] - side * 10, p[1] + 34, p[2] + 6) for p in top]
    upper = [(side * 430, 1090, LEDGE + 8), panel.place(side * half, -48, 6), panel.place(-side * half, -48, 6)]
    for low_line, high_line, paint in ((top, lip, CHARCOAL), (lip, upper, GREY)):
        for a, b, c, d in zip(low_line, low_line[1:], high_line, high_line[1:]):
            up = -0.6 if paint == CHARCOAL else 1
            facing(mesh, paint, [a, b, d], (-side * 0.3, 0.6, up))
            facing(mesh, paint, [a, d, c], (-side * 0.3, 0.6, up))
    # Foot of the cabinet, up to its border.
    a, b = panel.place(side * half, -48, 6), panel.place(-side * half, -48, 6)
    c, d = panel.place(side * half, 2, -30), panel.place(-side * half, 2, -30)
    facing(mesh, CABINET_PAINT, [a, b, d, c], (-side, 1, 0.5))
    sheet = FacetMesh()
    plate(sheet, CHARCOAL if side > 0 else "switch_plastic", 150, 66, 8, 0, 12, 0, 40, 4)
    if level == 0:
        for u in (-66, 66):
            for v in (16, 64):
                screw(sheet, u, v, 12, 4, "black_steel")
    mesh.add(on(f"corner_{name}", sheet))


def speaker(mesh, side, level):
    """Round loudspeaker low in the cheek beside the cabinet."""
    centre, normal = (side * 640, 1215, 2520), unit((-side * 0.55, 0.83, 0.05))
    panel = Panel(centre, normal)
    sheet = FacetMesh()
    sides = 12 if level else 36
    collar(sheet, CABINET_PAINT, 0, 0, [(-50, 92), (4, 92), (8, 88), (8, 80), (2, 78)], sides)
    disc(sheet, "deep_shadow", 0, 0, 2, 78, sides)
    if level == 0:
        for k in range(-7, 8):
            reach = math.sqrt(max(0, 76**2 - (k * 10) ** 2))
            sheet.box("instrument_black", (-reach, reach), (k * 10 - 2.6, k * 10 + 2.6), (2, 5), without=("bottom",))
    mesh.add(sheet.mapped(lambda p: panel.place(*p)))


def ledge(mesh, level):
    """Pale shelf from the instrument panels to the foot of the windscreen."""
    tops = [PANELS["centre"].place(u, PANEL_HEIGHT, 0) for u in (310, 0, -310)]
    near = [(430, 1096), (310, tops[0][1]), (0, tops[1][1]), (-310, tops[2][1]), (-430, 1096)]
    far = []
    for x in (722, 360, 0, -360, -722):
        px, s, _ = nose_point(nose_u(abs(x), 2372), 2372, MASK_DEPTH + 30)
        # A little past the rubber of the glass.
        far.append((math.copysign(px, x) if x else 0, s - 45))
    for a, b, c, d in zip(near, near[1:], far, far[1:]):
        facing(mesh, GREY, [(*a, LEDGE), (*b, LEDGE), (*d, 2366), (*c, 2366)][:3], (0, 0, 1))
        facing(mesh, GREY, [(*a, LEDGE), (*d, 2366), (*c, 2366)], (0, 0, 1))
    # Corners between the ledge, the glass and the cabinets.
    for side in (-1, 1):
        px, s, _ = nose_point(nose_u(900, 2372), 2372, MASK_DEPTH + 20)
        facing(mesh, GREY, [(side * 420, 1080, LEDGE + 6), (side * 640, 1330, LEDGE + 6), (side * px, s - 60, 2369), (side * 690, far[0][1] - 20, 2369)], (0, 0, 1))
        facing(mesh, GREY, [(side * 420, 1080, LEDGE + 6), (side * 640, 1330, LEDGE + 6), (side * 640, 1330, LEDGE - 8), (side * 420, 1080, LEDGE - 8)], (-side, 1, 0))
    # Lip over the instruments. It gets narrower towards the hoods, which go on with it.
    lip = [(x, s + out, LEDGE - out * 0.46) for (x, s), out in zip(near, (6, 26, 26, 26, 6))]
    for (x0, s0), (x1, s1), c, d in zip(near, near[1:], lip, lip[1:]):
        for three in ([(x0, s0, LEDGE), (x1, s1, LEDGE), d], [(x0, s0, LEDGE), d, c]):
            facing(mesh, GREY, three, (0, 0.5, 1))
        for three in ([c, d, (x1, s1, LEDGE - 16)], [c, (x1, s1, LEDGE - 16), (x0, s0, LEDGE - 16)]):
            facing(mesh, CHARCOAL, three, (0, 0.2, -1))
    if level == 0:
        # Slot of the air that clears the glass.
        mesh.box("deep_shadow", (-420, 420), (868, 884), (LEDGE + 8, LEDGE + 11.5), without=("bottom",))
        rod(mesh, "satin_plastic", (-428, 865, LEDGE + 10), (428, 865, LEDGE + 10), 3, 10)


def corner_fillers(mesh):
    """Wedges between two instrument panels, which open towards their top."""
    for side, name in ((1, "left"), (-1, "right")):
        for first, width, second, other in (("centre", WIDTHS["centre"], f"screen_{name}", WIDTHS["screen"]), (f"screen_{name}", WIDTHS["screen"], f"side_{name}", WIDTHS["side"])):
            foot = PANELS[first].place(-side * width / 2, 0, -3)
            a, b = PANELS[first].place(-side * width / 2, PANEL_HEIGHT, -3), PANELS[second].place(side * other / 2, PANEL_HEIGHT, -3)
            facing(mesh, CHARCOAL, [foot, a, b], (-side * 0.5, 1, 0.3))


def desk(level):
    mesh = FacetMesh()
    corner_fillers(mesh)
    desk_top(mesh, level)
    desk_fittings(mesh, level)
    centre_panel(mesh, level)
    screen_panels(mesh, level)
    side_panels(mesh, level)
    pedestal(mesh, level)
    cabinets(mesh, level)
    ledge(mesh, level)
    return mesh


__all__ = ["desk", "printed"]
