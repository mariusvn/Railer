"""Bogie with one motor for both axles, and its wheelsets. Local origin: pivot axis at rail level.

The outer axle is towards -y. `inwards` points from an axle to the middle, and `reach` is a distance along it.
"""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolt, bolt_circle, bolts, chamfered_box, coil_spring, corrugated_hose, damper, loft, rod, spindle, swept, tube
from .locomotive_dimensions import BOGIE_WHEELBASE, WHEEL_RADIUS

FRAME, DUST, CAST, PLATE = "bogie_frame", "bogie_dust", "dirty_steel", "bogie_plate"
SIDES = (-1, 1)
HALF = BOGIE_WHEELBASE / 2
COLUMN = 605
TREAD = [(681, 637), (685, 648), (691, 653), (698, 652), (706, 643), (713, 630), (721, 626), (750, 625), (803, 622), (816, 614)]
WHEEL_BODY = [(816, 562), (800, 552), (784, 535), (770, 430), (764, 300), (772, 215), (800, 160), (842, 146), (842, 100), (660, 100), (660, 146), (704, 160), (728, 215), (724, 300), (716, 430), (706, 535), (700, 552), (681, 562)]
LEAN_TREAD = [(681, 637), (691, 653), (706, 643), (721, 626), (803, 622), (816, 614)]
LEAN_BODY = [(816, 562), (784, 535), (770, 430), (764, 300), (800, 160), (842, 146), (842, 100), (660, 100), (660, 146), (704, 160), (724, 300), (706, 535), (681, 562)]
COARSE_TREAD = [(681, 637), (691, 653), (706, 643), (721, 626), (816, 621)]
COARSE_BODY = [(816, 562), (784, 535), (766, 260), (842, 146), (842, 0), (660, 0), (660, 146), (727, 260), (706, 535), (681, 562)]
# Longitudinal beam of the frame, upper half of its outline: (distance from the middle, height).
BEAM_TOP = [(0, 905), (520, 905), (700, 940), (900, 985), (1150, 1010), (1650, 1010), (1900, 975), (2120, 900)]
BEAM_BOTTOM = [(0, 640), (560, 640), (700, 700), (800, 790), (980, 850), (1150, 868), (1650, 868), (1850, 850), (2120, 800)]


def wheelset(level):
    """Origin: centre of the axle."""
    mesh = FacetMesh()
    if level == 2:
        for side in SIDES:
            mesh.turned("wheel_steel", "x", (0, 0, 0), [(side * x, r) for x, r in ((690, 0), (690, 625), (816, 625), (816, 0))], 14)
        return mesh
    sides = 26 if level else 36 if detail_shapes.is_lean else 44
    for side in SIDES:
        whole = FacetMesh()
        whole.turned("wheel_steel", "x", (0, 0, 0), [(side * x, r) for x, r in (COARSE_TREAD + COARSE_BODY if level else LEAN_TREAD + LEAN_BODY if detail_shapes.is_lean else TREAD + WHEEL_BODY)], sides)
        for polygon in whole.polygons["wheel_steel"]:
            radius = min(math.hypot(y, z) for _, y, z in polygon)
            middle = sum(abs(x) for x, _, _ in polygon) / len(polygon)
            mesh.polygon("wheel_tread" if radius > 618 and 700 < middle < 806 else "wheel_steel", polygon)
        if level == 0:
            for face, away in ((790, 1), (704, -1)):
                rings = [(face - away * 24, 250), (face + away * 8, 252), (face + away * 8, 474), (face - away * 24, 476)]
                mesh.turned("disc_steel", "x", (0, 0, 0), [(side * x, r) for x, r in rings], 28 if detail_shapes.is_lean else 40)
            for point in bolt_circle((side * 798, 0, 0), (side, 0, 0), 285, 12):
                bolt(mesh, "galvanised", point, (side, 0, 0), 26, 12, washer=False)
    axle = [(-660, 0), (-660, 108), (660, 108), (660, 0)] if level else [(-660, 0), (-660, 112), (-600, 112), (-580, 104), (120, 104), (130, 150), (470, 150), (480, 112), (660, 112), (660, 0)]
    mesh.turned("wheel_steel", "x", (0, 0, 0), axle, 24 if level == 0 else 12)
    if level == 0:
        for side in SIDES:
            mesh.turned("wheel_steel", "x", (0, 0, 0), [(side * x, r) for x, r in ((842, 0), (842, 98), (1080, 90), (1080, 0))], 18)
    return mesh


def side_beam(mesh, side, level):
    x0, x1 = 1000, 1130
    top = BEAM_TOP if level < 2 else BEAM_TOP[::2] + BEAM_TOP[-1:]
    outer = [(-y, z) for y, z in reversed(top[1:])] + top

    def height(line, y):
        y = abs(y)
        for (a, low), (b, high) in zip(line, line[1:]):
            if a <= y <= b:
                return low + (high - low) * (y - a) / (b - a)
        return line[-1][1]

    stations = sorted({y for y, _ in outer} | {s * y for y, _ in BEAM_BOTTOM for s in SIDES})
    rings = [[(side * a, y, z) for a, z in ((x0, height(BEAM_BOTTOM, y)), (x1, height(BEAM_BOTTOM, y)), (x1, height(BEAM_TOP, y)), (x0, height(BEAM_TOP, y)))] for y in stations]
    loft(mesh, FRAME, rings)
    if level or detail_shapes.is_lean:
        return
    for line in (BEAM_TOP, BEAM_BOTTOM):
        whole = [(-y, z) for y, z in reversed(line[1:])] + line
        for (ya, za), (yb, zb) in zip(whole, whole[1:]):
            mesh.closed(FRAME, slab(side * (x0 - 14), side * (x1 + 16), ya, za, yb, zb, 16))
        path = [(side * (x1 + 2), y, z + (-6 if line is BEAM_TOP else 6)) for y, z in whole]
        swept(mesh, DUST, path, [8] * len(path), 5)


def slab(x0, x1, ya, za, yb, zb, thickness):
    a = [(x0, ya, za - thickness / 2), (x1, ya, za - thickness / 2), (x1, ya, za + thickness / 2), (x0, ya, za + thickness / 2)]
    b = [(x0, yb, zb - thickness / 2), (x1, yb, zb - thickness / 2), (x1, yb, zb + thickness / 2), (x0, yb, zb + thickness / 2)]
    return [a[::-1], b, *([a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]] for k in range(4))]


def axle_box(mesh, side, axle, inwards, level):
    """Round housing between two coil springs, on a cast cradle."""
    z = WHEEL_RADIUS
    y = lambda reach: axle + inwards * reach
    # Cradle below the springs.
    cradle = [(-560, 438), (-440, 446), (-190, 452), (-150, 470), (150, 470), (190, 452), (440, 446), (560, 438), (560, 402), (450, 372), (230, 340), (120, 318), (-120, 318), (-230, 340), (-450, 372), (-560, 402)]
    mesh.prism(DUST, "x", [(y(a), b) for a, b in cradle], across(side, 1075, 1265))
    if level == 0 and not detail_shapes.is_lean:
        rib = [(a * 0.96, b + (9 if b < 400 else -9)) for a, b in cradle]
        mesh.prism(DUST, "x", [(y(a), b) for a, b in rib], across(side, 1265, 1277))
        bolts(mesh, "galvanised", [(side * 1277, y(a), 404) for a in (-430, -300, 300, 430)], (side, 0, 0), 28, 13)
    # Housing, its cover with a ring of bolts, and the end of the axle.
    housing = [(200 * math.cos(math.radians(a)), z + 200 * math.sin(math.radians(a))) for a in range(-40, 221, 20)] + [(-170, 460), (170, 460)]
    mesh.prism(CAST, "x", [(y(a), b) for a, b in housing], across(side, 1060, 1250))
    spindle(mesh, DUST, (side * 1248, axle, z), (side * 1330, axle, z), [(0, 184), (18, 184), (24, 168), (34, 166), (38, 128), (50, 122), (54, 78), (66, 74), (70, 44), (78, 40)], 30)
    if level == 0:
        bolts(mesh, "galvanised", bolt_circle((side * 1266, axle, z), (side, 0, 0), 172, 8, 0.39), (side, 0, 0), 32, 18)
        bolts(mesh, "galvanised", bolt_circle((side * 1286, axle, z), (side, 0, 0), 104, 6), (side, 0, 0), 20, 10, washer=False)
        chamfered_box(mesh, CAST, across(side, 1246, 1300), (axle - 34, axle + 34), (z + 160, z + 232), 8)
        # Rubbing plates of the housing.
        for reach in (-206, 206):
            chamfered_box(mesh, FRAME, across(side, 1090, 1240), sorted((y(reach - 10), y(reach + 10))), (520, 800), 3)
    for reach in (-318, 318):
        seat = side * 1172, y(reach)
        turns, wire = (5, 15) if level == 0 else (4, 16)
        coil_spring(mesh, "spring_steel", seat, 446, 800, 96, wire, turns, 7, 16)
        if level == 0:
            if detail_shapes.is_lean:
                spindle(mesh, "spring_steel", (*seat, 446), (*seat, 800), [(0, 56), (354, 56)], 9)
            else:
                coil_spring(mesh, "spring_steel", seat, 446, 800, 58, 10, 7, 5, 9)
            spindle(mesh, DUST, (*seat, 440), (*seat, 470), [(0, 122), (14, 122), (18, 64), (30, 64)], 20)
        spindle(mesh, FRAME, (*seat, 796), (*seat, 880), [(0, 118), (22, 118), (28, 84), (84, 84)], 18)
    chamfered_box(mesh, FRAME, across(side, 1120, 1262), sorted((y(-440), y(440))), (850, 886), 6)
    # Upright damper at the far end of the cradle.
    outer = y(-560)
    damper(mesh, (side * 1240, outer, 452), (side * 1240, outer, 880), 44, axis=(1, 0, 0))
    chamfered_box(mesh, DUST, across(side, 1190, 1290), sorted((outer - 46, outer + 46)), (402, 430), 5)
    # Mouth of the cradle that keeps it in line with the frame, on the inner side.
    if level == 0:
        guide = [(470, 470), (560, 470), (560, 760), (470, 760), (470, 730), (530, 730), (530, 500), (470, 500)]
        mesh.prism(CAST, "x", [(y(a), b) for a, b in guide], across(side, 1180, 1230))
        cable = [(side * 1292, axle, z + 40), (side * 1330, y(110), z - 40), (side * 1330, y(250), z - 120), (side * 1310, y(400), z - 60), (side * 1270, y(455), z + 180), (side * 1220, y(470), z + 330)]
        tube(mesh, "conduit", cable, 12, 8, 5)
        braid = [(side * 1300, y(-60), z + 60), (side * 1330, y(-150), z + 10), (side * 1320, y(-290), z - 30), (side * 1290, y(-420), z + 60), (side * 1230, y(-440), z + 220)]
        tube(mesh, "earth_cable", braid, 14, 8, 5)


def bellows(mesh, side, y, level):
    """Foot of a body spring: stack of rubber on a cast bracket."""
    x = side * 1290
    top, bottom = 728, 466
    if level == 0:
        profile = [(0, 118)]
        folds = 5 if detail_shapes.is_lean else 9
        for index in range(folds):
            a = 14 + index * (top - bottom - 28) / folds
            profile += [(a, 94), (a + 24, 108)] if detail_shapes.is_lean else [(a, 94), (a + 8, 108), (a + 18, 108), (a + 25, 94)]
        profile += [(top - bottom - 12, 112), (top - bottom, 112)]
    else:
        profile = [(0, 104), (top - bottom, 104)]
    square = []
    for along, radius in profile:
        ring = []
        for k in range(16):
            t = math.tau * k / 16
            c, s = (math.copysign(abs(v) ** 0.45, v) for v in (math.cos(t), math.sin(t)))
            ring.append((x + radius * c * 0.86, y + radius * s, bottom + along))
        square.append(ring)
    loft(mesh, "rubber", square)
    chamfered_box(mesh, "galvanised", across(side, 1180, 1400), (y - 122, y + 122), (top - 16, top + 2), 4)
    chamfered_box(mesh, "bogie_plate", across(side, 1180, 1400), (y - 128, y + 128), (bottom - 30, bottom), 5)
    bracket = [(side * 1100, 300), (side * 1330, 300), (side * 1392, 372), (side * 1392, 436), (side * 1100, 436)]
    mesh.prism(PLATE, "y", bracket, (y - 118, y + 118))
    chamfered_box(mesh, PLATE, across(side, 1090, 1180), (y - 140, y + 140), (236, 900), 8)
    if level == 0:
        for shift in (-124, 112):
            mesh.prism(PLATE, "y", [(side * 1180, 236), (side * 1330, 300), (side * 1392, 440), (side * 1180, 440)], (y + shift, y + shift + 12))
        bolts(mesh, "galvanised", [(side * 1392, y + a, 405) for a in (-80, 0, 80)], (side, 0, 0), 26, 12)


def side_plate(mesh, side, level):
    """Deep plate between the two springs of the body, with its horizontal damper above."""
    outline = [(-470, 240), (470, 240), (490, 470), (455, 640), (395, 700), (320, 716), (310, 762), (200, 762), (190, 716), (-250, 716), (-400, 690), (-470, 560)]
    mesh.prism(PLATE, "x", outline, across(side, 1130, 1168))
    if level == 0 and not detail_shapes.is_lean:
        swept(mesh, PLATE, [(side * 1170, -470, 505), (side * 1170, 0, 505), (side * 1170, 478, 505)], [7, 7, 7], 5)
        chamfered_box(mesh, PLATE, across(side, 1167, 1174), (-20, 190), (276, 344), 3)
        chamfered_box(mesh, PLATE, across(side, 1173, 1177), (-8, 178), (290, 330), 2)
        for y in (-420, 420):
            bolts(mesh, "galvanised", [(side * 1168, y, z) for z in (290, 400, 600)], (side, 0, 0), 30, 14)
    # Damper of the body, from one spring bracket to the other.
    start, end = (side * 1300, -430, 905), (side * 1300, 420, 905)
    damper(mesh, start, end, 62, axis=(0, 0, 1))
    if level == 0:
        spindle(mesh, "damper_paint", (side * 1300, -190, 940), (side * 1300, -190, 1010), [(0, 40), (40, 40), (48, 24), (70, 20)], 12)


def ends(mesh, side, axle, inwards, level):
    """Sand pipe, brake rigging and guard in front of a wheel."""
    y = lambda reach: axle + inwards * reach
    far = -760
    pipe = [(side * 960, y(-420), 760), (side * 930, y(-600), 560), (side * 860, y(-820), 430), (side * 800, y(-780), 300), (side * 760, y(-690), 130)]
    corrugated_hose(mesh, "conduit", pipe, 27, 34, 9, depth=0.08)
    spindle(mesh, CAST, (side * 762, y(-694), 190), (side * 752, y(-668), 92), [(0, 36), (60, 36), (100, 26)], 12)
    chamfered_box(mesh, FRAME, across(side, 720, 980), sorted((y(far - 40), y(far + 20))), (420, 500), 8)
    mesh.prism(FRAME, "x", [(y(far - 70), 860), (y(far + 60), 860), (y(far + 80), 520), (y(far + 20), 420), (y(far - 50), 420)], across(side, 985, 1008))
    if level:
        return
    # Tread brake: shoe holder, shoe and its lever.
    shoe = [(math.cos(math.radians(a)) * r, math.sin(math.radians(a)) * r) for r, angles in ((640, range(150, 191, 8)), (706, range(190, 149, -8))) for a in angles]
    mesh.prism(CAST, "x", [(axle + inwards * a, WHEEL_RADIUS + b) for a, b in shoe], across(side, 706, 806))
    chamfered_box(mesh, DUST, across(side, 690, 822), sorted((y(-790), y(-700))), (560, 720), 12)
    rod(mesh, DUST, (side * 756, y(-745), 660), (side * 756, y(-760), 930), 26, 12)
    spindle(mesh, CAST, (side * 756, y(-770), 640), (side * 756, y(-1010), 640), [(0, 74), (60, 86), (190, 86), (210, 60), (240, 50)], 20)
    bolts(mesh, "galvanised", bolt_circle((side * 756, y(-978), 640), (0, -inwards, 0), 70, 6), (0, -inwards, 0), 18, 9, washer=False)


def motor_and_gears(mesh, level):
    """Single motor in the middle, with a train of gears to both axles."""
    chamfered_box(mesh, "underframe_grey", (-560, 330), (-520, 520), (470, 1010), 60)
    for index in range(8 if level == 0 and not detail_shapes.is_lean else 0):
        x = -500 + index * 104
        chamfered_box(mesh, "underframe_grey", (x, x + 26), (-548, 548), (520, 960), 6)
    casing = [(-1610, 540), (-1540, 420), (-1400, 372), (-1240, 420), (-700, 330), (700, 330), (1240, 420), (1400, 372), (1540, 420), (1610, 540), (1610, 720), (1500, 850), (1300, 880), (700, 930), (-700, 930), (-1300, 880), (-1500, 850), (-1610, 720)]
    mesh.prism(CAST, "x", casing, (350, 560))
    if level == 0 and not detail_shapes.is_lean:
        mesh.prism(CAST, "x", [(a * 1.012, (b - 625) * 1.05 + 625) for a, b in casing], (446, 464))
        bolts(mesh, "galvanised", [(464, a, b) for a, b in casing[::1]], (1, 0, 0), 24, 14, washer=False)
        for y in (-HALF, HALF):
            spindle(mesh, CAST, (560, y, WHEEL_RADIUS), (590, y, WHEEL_RADIUS), [(0, 236), (22, 236), (30, 190)], 28)
        for index in range(3):
            corrugated_hose(mesh, "conduit", [(-300 + index * 120, 500, 900), (-300 + index * 120, 640, 940), (-280 + index * 120, 700, 1010), (-260 + index * 120, 690, 1080)], 32, 44, 8)


def cross_members(mesh, level):
    for y in (-2060, 2060):
        chamfered_box(mesh, FRAME, (-1010, 1010), (y - 60, y + 60), (790, 910), 10)
    for y in (-700, 700):
        chamfered_box(mesh, FRAME, (-1010, 1010), (y - 90, y + 90), (690, 900), 12)
    # Low bar that pulls the body.
    rod(mesh, CAST, (0, -2060, 330), (0, 2060, 330), 52, 14)
    for y in (-2060, 2060):
        mesh.prism(FRAME, "y", [(-190, 800), (190, 800), (90, 290), (-90, 290)], (y - 20, y + 20))


def bogie(level):
    mesh = FacetMesh()
    if level == 2:
        for side in SIDES:
            side_beam(mesh, side, 2)
            for axle in (-HALF, HALF):
                mesh.box(DUST, across(side, 1075, 1300), (axle - 420, axle + 420), (400, 800))
            mesh.box(PLATE, across(side, 1120, 1390), (-730, 730), (240, 720))
        mesh.box("underframe_grey", (-560, 560), (-1500, 1500), (380, 960))
        return mesh
    for side in SIDES:
        side_beam(mesh, side, level)
        side_plate(mesh, side, level)
        for y in (-COLUMN, COLUMN):
            bellows(mesh, side, y, level)
        for axle, inwards in ((-HALF, 1), (HALF, -1)):
            axle_box(mesh, side, axle, inwards, level)
            ends(mesh, side, axle, inwards, level)
    motor_and_gears(mesh, level)
    cross_members(mesh, level)
    # Dust covers the bolts and the labels too.
    for clean, dirty in (("galvanised", CAST), ("label_red", "damper_paint")):
        if clean in mesh.polygons:
            mesh.polygons.setdefault(dirty, []).extend(mesh.polygons.pop(clean))
    return mesh


def body_brackets(mesh, level):
    """Boxes of the body that stand on the springs of the front bogie. Part of the body."""
    from .locomotive_dimensions import PIVOT

    for side in SIDES:
        for shift in (-COLUMN, COLUMN):
            y = -PIVOT + shift
            chamfered_box(mesh, "skirt_blue_grey", across(side, 1190, 1402), (y - 117, y + 117), (729, 1100), 9)
            if level == 0:
                bolts(mesh, "galvanised", [(side * 1402, y + a, z) for a in (-90, 90) for z in (756, 1064)], (side, 0, 0), 20, 8, washer=False)
                near = y + (170 if shift > 0 else -170)
                chamfered_box(mesh, "skirt_blue_grey", across(side, 1300, 1390), (near - 42, near + 42), (920, 1050), 5)
                spindle(mesh, "brass", (side * 1345, near, 920), (side * 1345, near, 860), [(0, 20), (24, 20), (28, 13), (60, 13)], 8)
                tube(mesh, "conduit", [(side * 1345, near, 868), (side * 1350, near, 760), (side * 1340, near + (120 if shift > 0 else -120), 640), (side * 1300, near + (240 if shift > 0 else -240), 610)], 11, 8, 4)
        for y in (-PIVOT - 1957, -PIVOT + 1908):
            mesh.prism("underframe_works", "x", [(y - 60, 1095), (y + 60, 1095), (y + 44, 920), (y, 880), (y - 44, 920)], across(side, 1225, 1262))
