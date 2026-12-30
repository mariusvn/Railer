"""Below the front face: end beam, buffers, screw coupling, hoses, steps, sockets and obstacle deflector."""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolt, bolts, chamfered_box, rod, spindle, tube
from .bent_tube import bent_tube
from .locomotive_dimensions import *

SIDES = (-1, 1)
BEAM = -8190
FACE = -LENGTH / 2
FORWARDS = (0, -1, 0)
BEAM_BOTTOM = 770


def buffer(mesh, side, level):
    x, z = side * BUFFER_SPACING / 2, BUFFER_HEIGHT
    chamfered_box(mesh, "underframe_works", (x - 200, x + 200), (BEAM - 34, BEAM), (z - 180, z + 180), 6)
    if level == 0:
        bolts(mesh, "galvanised", [(x + a, BEAM - 34, z + b) for a in (-165, 165) for b in (-145, 145)], FORWARDS, 40, 22)
    profile = [(0, 176), (24, 176), (34, 140), (250, 132), (262, 142), (300, 142), (306, 112), (470, 112), (490, 150), (606, 210)]
    spindle(mesh, "underframe_works", (x, BEAM - 30, z), (x, BEAM - 660, z), profile, 28)
    if level == 0:
        for angle in (40, 140, 220, 320):
            a = math.radians(angle)
            bolt(mesh, "galvanised", (x + 154 * math.cos(a), BEAM - 54, z + 154 * math.sin(a)), FORWARDS, 26, 14)
    # Head: round on the outside, square on the inside, slightly domed.
    inner, outer, half = 265, 335, 172
    steps = 4 if level else 7 if detail_shapes.is_lean else 10

    def outline(shrink):
        points = []
        for k in range(steps + 1):
            t = -math.pi / 2 + math.pi * k / steps
            points.append((outer - half + (half - shrink) * math.cos(t), (half - shrink) * math.sin(t)))
        for a, b, start in ((-inner + 44, half - 44, 90), (-inner + 44, -half + 44, 180)):
            for k in range(4 if level == 0 else 2):
                t = math.radians(start + 90 * k / (3 if level == 0 else 1))
                points.append((a + (44 - shrink) * math.cos(t), b + (44 - shrink) * math.sin(t)))
        return points

    dome = lambda a, b: 16 * (1 - (a / 335) ** 2 * 0.8 - (b / 172) ** 2 * 0.2)
    rings = [(FACE + 46, 6, False), (FACE + 22, 0, False), (FACE + 16, 4, True)]
    placed = [[(x + side * a, y - (dome(a, b) if domed else 0), z + b) for a, b in outline(shrink)] for y, shrink, domed in rings]
    faces = [placed[0]]
    for low, high in zip(placed, placed[1:]):
        for k in range(len(low)):
            j = (k + 1) % len(low)
            faces += [[low[k], low[j], high[j]], [low[k], high[j], high[k]]]
    mesh.closed("buffer_head", [placed[0][::-1], *faces[1:], *([placed[-1][0], b, c] for b, c in zip(placed[-1][1:], placed[-1][2:]))])
    # Grease worn into the middle of the head.
    spots = [(FACE - 0.6 - dome(a, b) + 16, a, b) for a, b in ((190 * math.cos(math.tau * k / 24) * (1 + 0.07 * math.sin(k * 2.3)) + 20, 138 * math.sin(math.tau * k / 24) * (1 + 0.06 * math.cos(k * 1.7))) for k in range(24))]
    centre = (x + side * 20, FACE - 0.8, z)
    ring = [(x + side * a, y, z + b) for y, a, b in spots]
    ring = ring if side > 0 else ring[::-1]
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mesh.patch("buffer_grease", [centre, a, b])


def coupling(mesh, level):
    """Hook, two links and the screw, hung on the hook."""
    z = BUFFER_HEIGHT
    mesh.box("louvre_shadow", (-150, 150), (BEAM - 12, BEAM - 10), (z - 50, z + 62), without=("rear",))
    hook = [(BEAM + 10, z + 34), (BEAM - 150, z + 40), (BEAM - 200, z + 92), (BEAM - 252, z + 98), (BEAM - 272, z + 62), (BEAM - 246, z + 50), (BEAM - 226, z + 8), (BEAM - 262, z - 14), (BEAM - 292, z + 14), (BEAM - 322, z + 8), (BEAM - 312, z - 54), (BEAM - 262, z - 88), (BEAM - 190, z - 74), (BEAM - 140, z - 36), (BEAM + 10, z - 34)]
    mesh.prism("dirty_steel", "x", hook, (-34, 34))
    if level == 2:
        return
    for side in SIDES:
        x = side * 74
        upper, lower = (x, BEAM - 168, z + 6), (x * 0.95, BEAM - 206, z - 330)
        link = [(0, 40), (30, 40), (52, 20), (math.dist(upper, lower) - 40, 20), (math.dist(upper, lower), 38), (math.dist(upper, lower) + 30, 38)]
        spindle(mesh, "dirty_steel", upper, lower, link, 10)
        spindle(mesh, "dirty_steel", (x - 24, *upper[1:]), (x + 24, *upper[1:]), [(0, 46), (48, 46)], 16)
        spindle(mesh, "dirty_steel", (x - 24, *lower[1:]), (x + 24, *lower[1:]), [(0, 46), (48, 46)], 16)
        end = (side * 56, BEAM - 190, z - 640)
        tube(mesh, "dirty_steel", [lower, (x * 1.02, BEAM - 200, z - 460), (side * 78, BEAM - 192, z - 590), end], 18, 10, 3)
    rod(mesh, "dirty_steel", (-108, BEAM - 168, z + 6), (108, BEAM - 168, z + 6), 24, 14)
    rod(mesh, "dirty_steel", (-120, BEAM - 206, z - 330), (120, BEAM - 206, z - 330), 30, 14)
    tube(mesh, "dirty_steel", [(-56, BEAM - 190, z - 640), (0, BEAM - 190, z - 676), (56, BEAM - 190, z - 640)], 20, 10, 5)
    ridges = [(30 + 9 * k, 25 if k % 2 else 21) for k in range(27)] if level == 0 and not detail_shapes.is_lean else [(30, 24), (270, 24)]
    spindle(mesh, "galvanised", (0, BEAM - 206, z - 330), (0, BEAM - 192, z - 640), ridges, 12)
    chamfered_box(mesh, "dirty_steel", (-46, 46), (BEAM - 236, BEAM - 158), (z - 470, z - 410), 10)
    # Handle, folded down.
    tube(mesh, "galvanised", [(0, BEAM - 236, z - 440), (6, BEAM - 262, z - 540), (0, BEAM - 246, z - 700), (0, BEAM - 240, z - 800)], 12, 9, 4)
    spindle(mesh, "dirty_steel", (0, BEAM - 240, z - 780), (0, BEAM - 238, z - 880), [(0, 14), (16, 25), (84, 25), (100, 12)], 12)


def brake_hose(mesh, x, side, colour, level):
    """Pipe that comes out of the beam, isolating cock, bend and rubber hose with its coupling head."""
    z = BUFFER_HEIGHT
    outer = x + side * 230
    tube(mesh, "galvanised", [(outer, BEAM - 6, z - 190), (outer, BEAM - 80, z - 180), (outer, BEAM - 110, z - 90), (outer, BEAM - 112, z + 10)], 21, 12, 4)
    spindle(mesh, "dirty_steel", (outer, BEAM - 112, z - 40), (outer, BEAM - 112, z + 90), [(0, 30), (22, 30), (26, 40), (88, 40), (92, 30), (130, 30)], 8)
    chamfered_box(mesh, colour, (outer + side * 34, outer + side * 46), (BEAM - 130, BEAM - 96), (z + 10, z + 120), 4)
    tube(mesh, "step_steel", [(outer, BEAM - 112, z + 80), (outer, BEAM - 114, z + 170), (outer - side * 50, BEAM - 120, z + 232), (x + side * 60, BEAM - 130, z + 236), (x + side * 8, BEAM - 146, z + 200), (x, BEAM - 154, z + 130)], 20, 12, 5)
    spindle(mesh, "horn_aluminium", (x, BEAM - 153, z + 142), (x, BEAM - 158, z + 60), [(0, 27), (30, 27), (32, 32), (56, 32), (58, 28), (82, 28)], 12)
    tube(mesh, "rubber", [(x, BEAM - 156, z + 70), (x + side * 6, BEAM - 190, z - 60), (x + side * 2, BEAM - 196, z - 200), (x - side * 4, BEAM - 160, z - 300), (x - side * 30, BEAM - 96, z - 330)], 25, 14, 5)
    if level == 0:
        spindle(mesh, "dirty_steel", (x - side * 22, BEAM - 112, z - 322), (x - side * 60, BEAM - 60, z - 336), [(0, 32), (24, 32), (30, 42), (62, 42), (66, 26)], 12)
        chamfered_box(mesh, "dirty_steel", (x - side * 44 - 12, x - side * 44 + 12), (BEAM - 60, BEAM), (z - 420, z - 296), 4)


def footstep(mesh, side, level):
    """Bent tube with two treads, under each corner."""
    x0, x1 = side * 1240, side * 1425
    front, rear, low, high = -8360, -7890, 478, 868
    for x in (x0, x1):
        middle = (high + low) / 2
        bent_tube(mesh, "step_steel", [(x, rear, middle), (x, rear, high), (x, front, high), (x, front, low), (x, rear, low), (x, rear, middle)], 15, 60, 10)
    for z in (low, high):
        a, b = sorted((x0, x1))
        chamfered_box(mesh, "step_steel", (a, b), (front + 10, rear - 60), (z - 6, z + 8), 3)
        rod(mesh, "step_steel", (a, front, z), (b, front, z), 15, 10)
        if level == 0 and not detail_shapes.is_lean:
            for index in range(8):
                mesh.box("galvanised", (a + 20, b - 20), (front + 30 + index * 46, front + 38 + index * 46), (z + 8, z + 14), without=("bottom",))
    tube(mesh, "step_steel", [(side * 1330, rear - 20, high), (side * 1300, rear + 40, high - 190), (side * 1260, front + 160, low + 30)], 13, 8, 2)
    tube(mesh, "step_steel", [(side * 1180, BEAM + 60, 900), (side * 1230, BEAM + 40, 876), (x0, BEAM, high)], 17, 8, 2)
    # Small grab loop beside the platform above the buffers.
    bent_tube(mesh, "step_steel", [(side * 1186, -8476, 1300), (side * 1258, -8476, 1300), (side * 1258, -8440, 1112), (side * 1240, -8230, 1112), (side * 1226, -8200, 1190)], 15, 60, 10)


def platform(mesh, level):
    """Tread above the buffers."""
    outline = [(-1200, -8200), (-1200, -8460), (-1170, -8492), (-720, -8492), (-680, -8462), (680, -8462), (720, -8492), (1170, -8492), (1200, -8460), (1200, -8200)]
    mesh.prism("step_steel", "z", outline, (1290, 1304))
    edge = [(x, y, 1298) for x, y in outline]
    tube(mesh, "step_steel", edge, 17, 10, 1)
    if level == 0 and not detail_shapes.is_lean:
        for index in range(9):
            y = -8232 - index * 26
            mesh.box("galvanised", (-1180, 1180), (y - 4, y + 4), (1304, 1309), without=("bottom",))
        for x in (-1000, -400, 400, 1000):
            mesh.prism("underframe_works", "x", [(BEAM, 1110), (BEAM - 230, 1286), (BEAM, 1286)], (x - 6, x + 6))


def deflector(mesh, level):
    """Hollow blade in front of the wheels, swept back at both ends."""
    section = [(-8130, 628), (-8112, 540), (-8118, 440), (-8160, 340), (-8236, 262), (-8318, 214)]
    widths = [1090, 1085, 1050, 985, 900, 820]
    shares = [k / 8 for k in range(-8, 9)] if level < 2 else [-1, 0, 1]
    wave = lambda share, row: (5 * math.sin(share * 9) + 4 * math.sin(share * 23)) * row / 5

    def point(row, share, back=0):
        y, z = section[row]
        dip = 34 * (1 - share * share) if row == 0 else 0
        return widths[row] * share, y + 190 * share**4 + back, z - (dip if abs(share) > 0.12 else -10) + wave(share, row) + (24 * share * share if row == 5 else 0)

    for row in range(len(section) - 1):
        for a, b in zip(shares, shares[1:]):
            mesh.patch("plow_steel", [point(row + 1, a), point(row + 1, b), point(row, b), point(row, a)])
            mesh.patch("plow_steel", [point(row, a, 12), point(row, b, 12), point(row + 1, b, 12), point(row + 1, a, 12)])
    for a, b in zip(shares, shares[1:]):
        mesh.patch("plow_steel", [point(0, a), point(0, b), point(0, b, 12), point(0, a, 12)])
        mesh.patch("plow_steel", [point(5, b), point(5, a), point(5, a, 12), point(5, b, 12)])
    if level == 0:
        bolts(mesh, "dirty_steel", [point(1, share) for share in (-0.8, -0.55, -0.3, 0.3, 0.55, 0.8)] + [point(3, share) for share in (-0.75, -0.4, 0, 0.4, 0.75)], FORWARDS, 30, 9, washer=False)
    for side in SIDES:
        arm = [(side * 700, -8110, 600), (side * 720, -7700, 700), (side * 760, -7400, 960)]
        mesh.bar("underframe_works", arm, 90, 6)
        mesh.prism("underframe_works", "x", [(-8110, 640), (-8110, 330), (-7760, 760), (-7700, 900)], across(side, 990, 1004))


def beam(mesh, level):
    """End beam, its bolted plate for an automatic coupler, and the sheets on both sides."""
    mesh.patch("underframe_works", [(x, BEAM, z) for x, z in [(-1195, 860), (-1040, 860), (-900, BEAM_BOTTOM), (900, BEAM_BOTTOM), (1040, 860), (1195, 860), (1195, 1326), (-1195, 1326)]])
    plate = [(-540, 1256), (-540, 912), (-370, 846), (370, 846), (540, 912), (540, 1256)] if level < 2 else []
    if plate:
        mesh.prism("underframe_works", "y", plate, (BEAM - 26, BEAM))
    for side in SIDES:
        triangle = [(side * 1195, BEAM, 1326), (side * 1195, BEAM, 860), (side * 1429, -7780, 790)]
        mesh.patch("paint_dark_grey", triangle if side < 0 else triangle[::-1])
        lid = [(side * 1195, BEAM, 1326), (side * front_width(FRONT_BOTTOM), corner_front(FRONT_BOTTOM), FRONT_BOTTOM), (side * 1429, -7780, 790)]
        mesh.patch("paint_dark_grey", lid if side > 0 else lid[::-1])
        mesh.patch("underframe_works", [(side * 1195, BEAM, 860), (side * 1195, -7780, 790), (side * 1429, -7780, 790)][:: side])
    mesh.patch("underframe_works", [(-1235, corner_front(FRONT_BOTTOM), FRONT_BOTTOM), (-1195, BEAM, 1326), (1195, BEAM, 1326), (1235, corner_front(FRONT_BOTTOM), FRONT_BOTTOM)])
    mesh.box("underframe_works", (-1190, 1190), (BEAM + 1, -7700), (BEAM_BOTTOM + 96, 1320), without=("front", "top"))
    if level == 0:
        spots = [(x, z) for x, z in ((-480, 1180), (480, 1180), (-480, 960), (480, 960), (-300, 900), (300, 900), (-120, 890), (120, 890), (-160, 1218), (160, 1218), (-330, 1218), (330, 1218))]
        bolts(mesh, "underframe_works", [(x, BEAM - 26, z) for x, z in spots], FORWARDS, 46, 24)
        bolts(mesh, "underframe_works", [(x, BEAM - 26, z) for x in (-380, 380, -230, 230) for z in (1040, 1160)], FORWARDS, 18, 8, washer=False)
        for side in SIDES:
            if not detail_shapes.is_lean:
                chamfered_box(mesh, "marking_white", across(side, 720, 800), (BEAM - 4, BEAM), (1244, 1282), 1.5)


def sockets(mesh, level):
    """Heating socket and its cable on the left of the locomotive, plugs under the buffers."""
    box = (850, 1040)
    chamfered_box(mesh, "underframe_works", box, (BEAM - 150, BEAM + 20), (640, 830), 12)
    spindle(mesh, "dirty_steel", (945, BEAM - 146, 752), (945, BEAM - 210, 736), [(0, 60), (12, 60), (18, 42), (50, 38), (64, 34)], 16)
    tube(mesh, "rubber", [(945, BEAM - 200, 738), (946, BEAM - 246, 690), (970, BEAM - 262, 520), (1040, BEAM - 262, 330), (1150, BEAM - 258, 268), (1240, BEAM - 250, 330), (1264, BEAM - 240, 480), (1246, BEAM - 200, 700), (1215, BEAM - 140, 860), (1170, BEAM - 60, 960)], 27, 14, 5)
    # Return socket on the other side, with its lid and its stirrup.
    chamfered_box(mesh, "underframe_works", (-1140, -960), (BEAM - 100, BEAM + 20), (690, 850), 12)
    spindle(mesh, "dirty_steel", (-1050, BEAM - 96, 720), (-1050, BEAM - 180, 690), [(0, 66), (20, 66), (24, 76), (52, 76), (58, 60), (88, 50)], 16)
    tube(mesh, "step_steel", [(-1120, BEAM - 110, 730), (-1126, BEAM - 170, 640), (-1116, BEAM - 190, 536), (-984, BEAM - 190, 536), (-974, BEAM - 170, 640), (-980, BEAM - 110, 730)], 9, 8, 3)
    if level:
        return
    for x, colour in ((-505, "coupling_green"),):
        spindle(mesh, colour, (x, BEAM - 70, 790), (x, BEAM - 150, 780), [(0, 34), (14, 52), (50, 56), (58, 40), (82, 34)], 14)
        for shift in (-66, 66):
            chamfered_box(mesh, colour, (x + shift - 8, x + shift + 8), (BEAM - 120, BEAM - 60), (690, 850), 4)
        rod(mesh, colour, (x - 78, BEAM - 90, 700), (x + 78, BEAM - 90, 700), 12, 8)
    chamfered_box(mesh, "horn_aluminium", (1040, 1160), (BEAM - 70, BEAM), (1218, 1280), 8)


def end_equipment(level):
    mesh = FacetMesh()
    beam(mesh, level)
    for side in SIDES:
        buffer(mesh, side, level)
    coupling(mesh, level)
    deflector(mesh, level)
    platform(mesh, level)
    if level < 2:
        for side in SIDES:
            footstep(mesh, side, level)
            brake_hose(mesh, side * 290, side, "cock_yellow" if side > 0 else "label_red", level)
        sockets(mesh, level)
    return mesh
