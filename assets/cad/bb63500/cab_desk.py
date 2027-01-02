"""Desk of both posts: its housing, the sloping panel of the dials, the table of switches, the shaft of the levers."""

from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import at_height, bezel, collar, disc, gauge, inset, pane, plate, rounded, screw, square_frame, stack
from ..z27500.detail_shapes import chamfered_box, spindle, tube
from .cab_controls import on, tumbler
from .cab_frame import *
from .cab_prints import PRINTS
from .surfaces import arc, front_face, rear_face, side_face

OCHRE, PLATE, STEEL, TRIM = "desk_ochre", "desk_plate", "polished_steel", "desk_trim"


def fillet(before, corner, after, radius, steps):
    """Arc in the place of a corner, as points from one side to the other."""
    first, second = unit((*subtract(before, corner), 0)[:3]), unit((*subtract(after, corner), 0)[:3])
    angle = math.acos(max(-1, min(1, dot(first, second))))
    reach = radius / math.tan(angle / 2)
    start, end = (tuple(c + d * reach for c, d in zip(corner, way)) for way in (first, second))
    return [tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * c + t * t * b for a, c, b in zip(start, corner, end)) for t in (k / steps for k in range(steps + 1))]


def section(shrink, steps):
    """Outline of the desk seen from the left: (y, z), from the floor at the back over the top to the front."""
    # Kept whole behind the wall and below the floor: only the sides that show move inwards.
    corners = [(DESK_BACK - shrink, FLOOR - shrink), (DESK_BACK - shrink, DESK_TOP), DIALS_TOP, DIALS_FOOT, TABLE_EDGE, (DESK_FACE, TABLE_EDGE[1] - 60), (DESK_FACE, FLOOR - shrink)]
    radii = (0, 0, 26, 0, 26, 0, 0)
    if shrink:
        # Counter-clockwise for `inset`, then back in the same order.
        corners = inset(corners[::-1], shrink)[::-1]
    points = []
    for k, (corner, radius) in enumerate(zip(corners, radii)):
        following = corners[(k + 1) % len(corners)]
        points += fillet(corners[k - 1], corner, following, max(radius - shrink, 3), steps) if radius else [corner]
    return points


def housing(mesh, level):
    steps = 1 if level else 6
    rounds = [(0, 20), (20, 0)] if level else [(0, 24), (4, 13), (11, 5), (22, 0)]
    rings = [[(DESK_HALF - inwards, y, z) for y, z in section(shrink, steps)] for inwards, shrink in rounds]
    rings += [[(-x, y, z) for x, y, z in ring] for ring in rings[::-1]]
    for a, b in zip(rings, rings[1:]):
        for k in range(len(a) - 1):
            mesh.patch(OCHRE, [a[k], a[k + 1], b[k + 1], b[k]])
    for ring, side in ((rings[0], 1), (rings[-1], -1)):
        mesh.polygon(OCHRE, ring if side < 0 else ring[::-1])


def framed(mesh, panel, size, level):
    """Dark plate held by steel strips with their screws."""
    sheet = FacetMesh()
    width, height = size
    strip = 26
    plate(sheet, PLATE, width - 2 * strip + 4, height - 2 * strip + 4, 1, 0.5, 3, steps=1)
    for v in (-1, 1):
        middle = v * (height / 2 - strip / 2)
        plate(sheet, TRIM, width, strip, 2, 0.5, 4, 0, middle, 1)
    for u in (-1, 1):
        plate(sheet, TRIM, strip, height - 2 * strip - 1, 1, 0.5, 4, u * (width / 2 - strip / 2), 0, 1)
    if level == 0:
        for k in range(10):
            for v in (-1, 1):
                screw(sheet, (k - 4.5) * (width - strip) / 9, v * (height / 2 - strip / 2), 4, 4.4)
        for u in (-1, 1):
            screw(sheet, u * (width / 2 - strip / 2), 0, 4, 4.4)
    mesh.add(on(panel, sheet))


def printed(mesh, panel, level):
    sheet = FacetMesh()
    for item in PRINTS:
        if item.panel != panel or (level and item.name.startswith("label")):
            continue
        face = item.corners(item.outline_points())
        sheet.polygon("cab_prints", face)
        if level or item.outline == "round" or item.lift < 1.5:
            continue
        foot = [(u, v, 0) for u, v, _ in face]
        for k in range(len(face)):
            j = (k + 1) % len(face)
            sheet.polygon("label_plate", [foot[k], foot[j], face[j], face[k]])
    mesh.add(on(panel, sheet))


def dials(mesh, level):
    sheet = FacetMesh()
    faces = {item.name: item for item in PRINTS}
    for name, (_, _, radius) in GAUGES.items():
        gauge(sheet, faces[f"gauge_{name}"], radius, level)
    square_frame(sheet, *AMMETER, 138, 76, 104, 46, 20, 9, "instrument_black", level, 5, level == 0)
    # The charge meter stands on a square plate.
    u, v, radius = GAUGES["charge"]
    plate(sheet, "instrument_black", 2 * radius + 10, 2 * radius + 10, 6, 3, 5, u, v, 2)
    for v in (58, -50):
        plate(sheet, "instrument_black", 70, 62, 4, 3, 7, 404, v, 2)
    # Lamp of the desk and its switch, in the upper left corner.
    for u, paint in ((-430, "lens_white"), (-360, "chrome")):
        plate(sheet, STEEL, 44, 50, 3, 3, 5, u, 66, 2)
        if level == 0:
            bezel(sheet, u, 66, 0, 17, 12)
            if paint == "lens_white":
                collar(sheet, paint, u, 66, [(3, 11.5), (11, 11.5), (13, 9)], 20)
                disc(sheet, paint, u, 66, 13, 9, 20)
    plate(sheet, "button_yellow", 20, 20, 2, 3, 12, 190, 92, 1)
    mesh.add(on("dials", sheet))


def switch_block(sheet, name, level):
    """Black drum of four tumblers, on a steel plate. Each tumbler is a part of its own."""
    u, v = SWITCHES[name]
    middle = u + 1.5 * SWITCH_STEP
    plate(sheet, STEEL, 158, 122, 10, 3, 6, middle, v, 3 if level == 0 else 1)
    drum = [(-22, 6), (22, 6), (20, 12), (11, 18), (-11, 18), (-20, 12)]
    sheet.prism("gloss_plastic", "x", [(v + a, b) for a, b in drum], (middle - 56, middle + 56))
    for k in range(4) if level else ():
        sheet.add(tumbler(k != 2).mapped(lambda p, k=k: (p[0] + u + k * SWITCH_STEP, p[1] + v, p[2] + 14)))
    if level == 0:
        for a in (-68, 68):
            for b in (-50, 50):
                screw(sheet, middle + a, v + b, 6, 4)


def table(mesh, level):
    sheet = FacetMesh()
    for name, side in (("left", 1), ("right", -1)):
        switch_block(sheet, name, level)
        for button, (u, v) in BUTTONS.items():
            u *= side
            if button == "emergency":
                if side > 0 and level == 0:
                    bezel(sheet, u, v, 0, 19, 12)
                continue
            if button == "vigilance":
                # Raised guard around the button, open towards the driver.
                inner, outer = arc((u, v), 21, -60, 240, 12), arc((u, v), 26, -60, 240, 12)
                rows = [at_height(outer, 3), at_height(outer, 20), at_height(inner, 20), at_height(inner, 3)]
                for low, high in zip(rows, rows[1:]):
                    for k in range(12):
                        sheet.patch(STEEL, [low[k], low[k + 1], high[k + 1], high[k]])
                collar(sheet, "satin_plastic", u, v, [(3, 21), (4, 16), (2, 15)], 24)
                continue
            if level:
                continue
            bezel(sheet, u, v, 0, 17, 11.5)
    for u, v in ((-182, 58), (182, 58), (-182, 108), (182, 108), (-128, 108), (-236, 58), (236, 58)):
        bezel(sheet, u, v, level, 15, 9.6)
    if level == 0:
        # Joints of the three sheets of the table.
        for u in (-208, 208):
            sheet.box("joint_shadow", (u - 1, u + 1), (-TABLE_SIZE[1] / 2 + 27, TABLE_SIZE[1] / 2 - 27), (2.9, 3.3), without=("bottom",))
    mesh.add(on("table", sheet))


def door(mesh, face, first, last, low, high, level, handle=None, slots=0):
    """Sheet door with a raised border, its knob and its rows of small vents."""
    (a0, a1), (b0, b1) = sorted((first, last)), sorted((low, high))
    outline = [(a0, b0), (a1, b0), (a1, b1), (a0, b1)]
    rings = [[face.place(a, b, -depth) for a, b in (outline if not shrink else [(a + shrink * (1 if a == a0 else -1), b + shrink * (1 if b == b0 else -1)) for a, b in outline])] for shrink, depth in ((0, 0), (3, 5), (22, 5), (28, 2))]
    for near, far in zip(rings, rings[1:]):
        face.skin(mesh, OCHRE, near, far, has_top=False)
    top = rings[-1]
    mesh.patch(OCHRE, top[::-1] if face.is_reversed else top)
    if level:
        return
    if handle:
        face.stud(mesh, STEEL, *handle, [(0, 15), (4, 14), (8, 7), (22, 6), (27, 13), (36, 15), (41, 9)], 18)
    for row in range(slots):
        for column in range(5):
            a, b = a0 + (a1 - a0) * (column + 1) / 6, b1 - 60 - 22 * row
            face.box(mesh, "joint_shadow", (a - 9, a + 9), (b - 3, b + 3), 0.6, -2)


def doors(mesh, level):
    rear = rear_face(DESK_FACE)
    # Seen from the seat: a narrow door at both ends, a wide one in the middle.
    for a, b, knob_at in ((-505, -330, (-360, 2150)), (-310, 310, (-20, 2250)), (330, 505, (360, 2150))):
        door(mesh, rear, a, b, FLOOR + 60, 2470, level, knob_at)
    for side in SIDES:
        face = side_face(side, DESK_HALF)
        door(mesh, face, 2810, 3080, 1740, 2620, level, (3040, 2180), 3)
        door(mesh, face, 3110, 3500, 1740, 2210, level, (3150, 2060), 3)


def shaft(mesh, level):
    """Casting on each side of the desk that carries both levers."""
    y, z = LEVERS
    for side in SIDES:
        face = side_face(side, DESK_HALF)
        outline = [(y - 78, z - 92), (y + 78, z - 92), (y + 78, z + 92), (y - 78, z + 92)]
        face.plate(mesh, STEEL, outline, 14)
        if level:
            continue
        for a in (-60, 60):
            for b in (-74, 74):
                face.stud(mesh, "screw_steel", y + a, z + b, [(13, 8), (18, 7), (20, 4)], 12)
        # Lower shaft with its square end, for the key of the general switch.
        spindle(mesh, STEEL, (side * DESK_HALF, y + 6, z - 190), (side * (DESK_HALF + 34), y + 6, z - 190), [(0, 42), (30, 42), (34, 30)], 22)
        face.stud(mesh, STEEL, y, z, [(13, 40), (HUB[1] - DESK_HALF + 6, 40), (HUB[1] - DESK_HALF + 12, 30)], 28)


def recorder(mesh, level):
    """Speed recorder: a black case on the wall, its dial, its lower lid and the cable under it."""
    sheet = FacetMesh()
    plate(sheet, "instrument_black", 214, 330, 10, -148, 0, 0, -14, 3 if level == 0 else 1)
    u, v = RECORDER_DIAL
    collar(sheet, "instrument_black", u, v, [(0, 92), (9, 90), (11, 86), (11, 80), (2, 78)], 48 if level == 0 else 14)
    if level == 0:
        disc(sheet, "dial_glass", u, v, 9, 80, 40)
        plate(sheet, "instrument_black", 196, 130, 5, 0, 6, 0, -106, 3)
        plate(sheet, "button_white", 40, 58, 1, 6, 6.6, -66, -96, 1)
        plate(sheet, "button_white", 46, 32, 1, 6, 6.6, 62, -84, 1)
        for a in (-94, 94):
            for b in (138, -168):
                screw(sheet, a, b, 0, 5)
    mesh.add(on("recorder", sheet))
    x, y, z = PANELS["recorder"].place(0, -182, -70)
    spindle(mesh, "instrument_black", (x, y, z + 6), (x, y, z - 92), [(0, 52), (76, 52), (80, 40), (98, 38)], 24)
    if level == 0:
        tube(mesh, "rubber_seal", [(x - 60, y, z + 4), (x - 66, y + 4, z - 120), (x - 130, y + 30, z - 190), (DESK_HALF - 10, 2900, 2800)], 9, 9, 6)
        tube(mesh, "rubber_seal", [(x - 30, y, z + 4), (x - 40, y + 20, z - 150), (x - 110, y + 46, z - 250), (DESK_HALF - 10, 2910, 2740)], 9, 9, 6)


def on_the_desk(mesh, level):
    """Radio with its handset, and the lantern of the shunter."""
    top = DESK_TOP
    x0, x1, y0, y1 = 130, 400, 2790, 2965
    chamfered_box(mesh, "gloss_plastic", (x0, x1), (y0, y1), (top, top + 225), 6)
    if level:
        mesh.box("lantern_brown", (-230, -110), (2800, 2920), (top, top + 130))
        return
    # Its light front carries the knobs, parts of their own, on the right of the handset.
    face = rear_face(y1)
    face.box(mesh, "button_white", (x1 - 100, x1 - 8), (top + 8, top + 217), 3)
    tube(mesh, "gloss_plastic", [(x0 + 92, y1 + 34, top + 205), (x0 + 92, y1 + 46, top + 160), (x0 + 92, y1 + 46, top + 70), (x0 + 92, y1 + 34, top + 25)], 15, 14, 8)
    for z in (top + 205, top + 30):
        spindle(mesh, "gloss_plastic", (x0 + 92, y1 + 2, z), (x0 + 92, y1 + 46, z), [(0, 27), (22, 30), (34, 24), (44, 16)], 24)
    coil = [(x0 + 60 + 9 * math.cos(k * 0.9) - k * 0.5, y1 + 30 + 9 * math.sin(k * 0.9), top + 12 + 0.12 * k) for k in range(90)]
    tube(mesh, "rubber_seal", coil, 3, 5, 1)
    # Lantern: a brown case with its wire handle and its lens.
    for x in (-235, -95):
        chamfered_box(mesh, "lantern_brown", (x - 55, x + 55), (2795, 2905), (top, top + 135), 9)
        spindle(mesh, "lantern_brown", (x - 4, 2905, top + 80), (x - 4, 2930, top + 80), [(0, 40), (18, 42), (25, 38)], 26)
        disc_points = [(x - 4 + 36 * math.cos(math.tau * k / 24), 2931, top + 80 + 36 * math.sin(math.tau * k / 24)) for k in range(24)]
        mesh.polygon("glass_lens_off", disc_points[::-1])
        tube(mesh, "lantern_brown", [(x - 48, 2850, top + 132), (x - 46, 2850, top + 180), (x, 2850, top + 196), (x + 46, 2850, top + 180), (x + 48, 2850, top + 132)], 8, 10, 6)


def desk(level):
    mesh = FacetMesh()
    housing(mesh, level)
    framed(mesh, "dials", DIALS_SIZE, level)
    framed(mesh, "table", TABLE_SIZE, level)
    dials(mesh, level)
    table(mesh, level)
    doors(mesh, level)
    shaft(mesh, level)
    recorder(mesh, level)
    on_the_desk(mesh, level)
    for panel in PANELS:
        printed(mesh, panel, level)
    return mesh


__all__ = ["desk", "front_face", "inset", "pane", "rounded", "stack"]
