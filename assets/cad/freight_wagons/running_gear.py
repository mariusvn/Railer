"""What every wagon stands on and is coupled by: Y25 bogie, wheelset, buffers, screw coupling, hoses, steps.

The bogie has its origin on the rail under its pivot, the wheelset in the middle of its axle. The ends are made for
the front of the wagon, towards -Y, around its buffer face.
"""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolt_circle, bolts, chamfered_box, coil_spring, loft, rod, spindle, tube

FRAME, CAST, SPRING, BLOCK = "y25_frame", "y25_cast", "y25_spring", "brake_block"
SIDES = (-1, 1)
WHEELBASE, WHEEL_RADIUS, JOURNAL = 1800, 460, 1000
BUFFER_HEIGHT, BUFFER_SPACING, BUFFER_LENGTH = 1060, 1750, 620

TREAD = [(681, 440), (681, 476), (689, 487), (702, 487), (712, 470), (724, 461), (750, 460), (802, 458.5), (815, 452)]
LEAN_TREAD = [(681, 480), (696, 488), (722, 461), (815, 456)]
WHEEL_BODY = [(815, 404), (800, 396), (770, 380), (762, 300), (774, 165), (800, 118), (838, 112), (838, 0), (662, 0), (662, 112), (704, 118), (742, 165), (732, 300), (740, 380), (690, 404)]
LEAN_BODY = [(815, 404), (772, 384), (790, 0), (690, 0)]

FRAME_TOP = [(0, 883), (640, 883), (1497, 782)]
FRAME_BOTTOM = [(0, 473), (220, 487), (400, 530), (560, 600), (680, 669), (1497, 669)]
LEAN_BOTTOM = [(230, 482), (400, 530), (680, 669), (1497, 669)]
OPENING = [(0, 605), (270, 605), (545, 752), (530, 782), (0, 782)]


def whole(half):
    """From end to end, out of the points from the middle to one end."""
    return [(-y, z) for y, z in reversed(half) if y] + half


def wheelset(level):
    mesh = FacetMesh()
    if level == 2:
        for side in SIDES:
            mesh.turned(CAST, "x", (0, 0, 0), [(side * x, r) for x, r in ((690, 0), (690, 458), (815, 458), (815, 0))], 10)
        return mesh
    is_lean = detail_shapes.is_lean
    sides = 14 if level else 22 if is_lean else 72
    tread, body = (LEAN_TREAD[1:], LEAN_BODY[2:]) if level else (LEAN_TREAD, LEAN_BODY) if is_lean else (TREAD, WHEEL_BODY)
    for side in SIDES:
        wheel = FacetMesh()
        wheel.turned("wheel_steel", "x", (0, 0, 0), [(side * x, r) for x, r in tread + body], sides)
        for polygon in wheel.polygons["wheel_steel"]:
            radius = min(math.hypot(y, z) for _, y, z in polygon)
            middle = sum(abs(x) for x, _, _ in polygon) / len(polygon)
            mesh.polygon("wheel_tread" if radius > 450 and 705 < middle < 812 else "wheel_steel", polygon)
    axle = [(-690, 82), (690, 82)] if is_lean else [(-680, 92), (-640, 92), (-600, 80), (600, 80), (640, 92), (680, 92)]
    spindle(mesh, "wheel_steel", (0, 0, 0), (1, 0, 0), axle, 6 if level else 8)
    return mesh


def slab(x0, x1, ya, za, yb, zb, width):
    """Flat bar on edge between two points, `width` measured across its direction."""
    length = math.dist((ya, za), (yb, zb))
    across_y, across_z = -(zb - za) / length * width / 2, (yb - ya) / length * width / 2
    ring = lambda x: [(x, ya - across_y, za - across_z), (x, ya + across_y, za + across_z), (x, yb + across_y, zb + across_z), (x, yb - across_y, zb - across_z)]
    a, b = ring(x0), ring(x1)
    return [a[::-1], b, *([a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]] for k in range(4))]


def flange(mesh, x_range, line, thickness):
    """Plate that follows an edge of the side frame, on its lower side when the thickness is negative."""
    low, high = x_range
    rings = [[(low, y, z), (high, y, z), (high, y, z + thickness), (low, y, z + thickness)] for y, z in line]
    loft(mesh, FRAME, rings)


def side_frame(mesh, side, level):
    from ..bb26000.sheets import Sheet
    from shapely.geometry import Polygon

    outline = whole(FRAME_BOTTOM) + whole(FRAME_TOP)[::-1]
    if level == 2:
        mesh.prism(FRAME, "x", whole([(0, 473), (560, 600), (1497, 669)]) + [(1497, 782), (640, 883), (-640, 883), (-1497, 782)], across(side, 930, 1080))
        return
    hole = Polygon([(-y, z) for y, z in OPENING[1:-1]] + [(y, z) for y, z in OPENING[1:-1]][::-1]).buffer(0)
    for face, away in ((JOURNAL + 10, side), (JOURNAL - 10, -side)):
        sheet = Sheet(FRAME, outline).cut(hole)
        sheet.build(mesh, lambda y, z, x=side * face: (x, y, z), reverse=away < 0)
    wide = across(side, 915, 1085)
    flange(mesh, wide, whole(FRAME_TOP), -16)
    flange(mesh, wide, whole(FRAME_BOTTOM if not detail_shapes.is_lean else LEAN_BOTTOM if level == 0 else LEAN_BOTTOM[::2] + LEAN_BOTTOM[-1:]), 16)
    if level:
        return
    narrow = across(side, 945, 1055)
    edge = [(-545, 752), (-270, 605), (270, 605), (545, 752)]
    flange(mesh, narrow, edge, 10)
    flange(mesh, narrow, [(-530, 782), (530, 782)], -10)
    for y in (-180, 0, 180) if not detail_shapes.is_lean else (-180, 180):
        mesh.box(FRAME, narrow, (y - 6, y + 6), (612, 776), without=("top", "bottom"))
    for direction in SIDES:
        mesh.box(FRAME, across(side, 920, 1080), (direction * 640 - 6, direction * 640 + 6), (676, 870), without=("top", "bottom"))
        mesh.box(FRAME, wide, sorted((direction * 1485, direction * 1497)), (669, 782), without=("top", "bottom"))
    if not detail_shapes.is_lean:
        for a, b in (((-640, 860), (640, 860)), ((-1470, 764), (-655, 860)), ((655, 860), (1470, 764))):
            rod(mesh, FRAME, (side * 1011, *a), (side * 1011, *b), 5, 6)


def axle_box(mesh, side, axle, direction, level):
    """Housing between two nests of springs, its cover and the inclined link towards the middle of the bogie."""
    z = WHEEL_RADIUS
    if level == 2:
        mesh.box(CAST, across(side, 930, 1110), (axle - 400, axle + 400), (345, 640), without=("top",))
        return
    wings = [(-425, 330), (-300, 318), (-240, 262), (240, 262), (300, 318), (425, 330), (425, 352), (235, 372), (170, 430), (165, 570), (120, 612), (-120, 612), (-165, 570), (-170, 430), (-235, 372), (-425, 352)]
    if level:
        wings = [(-425, 330), (425, 330), (150, 606), (-150, 606)]
    elif detail_shapes.is_lean:
        wings = [(-425, 330), (-240, 262), (240, 262), (425, 330), (425, 352), (200, 385), (150, 606), (-150, 606), (-200, 385), (-425, 352)]
    mesh.prism(CAST, "x", [(axle + y, height) for y, height in wings], across(side, 920, 1078))
    x = side * 1078
    cover = [(0, 128), (26, 124), (46, 96), (58, 92), (62, 0)] if not detail_shapes.is_lean else [(0, 126), (40, 116), (60, 84)]
    spindle(mesh, CAST, (x, axle, z), (x + side * 70, axle, z), cover if level == 0 else [(0, 120), (55, 100)], 15 if detail_shapes.is_lean else 32)
    if level == 0:
        bolts(mesh, "galvanised", [(x, axle + a, z + b) for a in (-112, 112) for b in (-112, 112)], (side, 0, 0), 30, 13)
        bolts(mesh, "galvanised", bolt_circle((x + side * 30, axle, z), (side, 0, 0), 106, 6), (side, 0, 0), 18, 8, washer=False)
        # Stop above the box, that the frame rests against when the wagon is lifted.
        chamfered_box(mesh, CAST, across(side, 1084, 1098), (axle - 24, axle + 24), (590, 752), 3)
        chamfered_box(mesh, CAST, across(side, 1084, 1098), (axle - 72, axle + 72), (752, 780), 3)
    for offset in (-315, 315):
        y = axle + offset
        seat = side * JOURNAL, y
        if detail_shapes.is_lean:
            sides = 9 if level == 0 else 5
            ring = lambda z: [(seat[0] + 94 * math.cos(math.tau * k / sides), y + 94 * math.sin(math.tau * k / sides), z) for k in range(sides + 1)]
            for (a, b), (c, d) in zip(zip(ring(345), ring(345)[1:]), zip(ring(585), ring(585)[1:])):
                mesh.polygon(SPRING, [a, b, d, c])
        else:
            coil_spring(mesh, SPRING, seat, 350, 572, 84, 14, 5, 10, 28)
            spindle(mesh, "plate_black", (*seat, 348), (*seat, 580), [(0, 74), (232, 74)], 24)
        cap = [(-112, 669), (-112, 600), (-92, 566), (92, 566), (112, 600), (112, 669)]
        if level == 0:
            mesh.prism(FRAME, "x", [(y + a, b) for a, b in cap], across(side, 908, 1094))
    if level == 0:
        # The link leans, between the cap of the inner spring and the box.
        high, low = axle - direction * 300, axle - direction * 236
        outline = [(high - 30, 626), (high + 30, 626), (low + 28, 436), (low - 28, 436)]
        mesh.prism(CAST, "x", outline, across(side, 1094, 1114))
        for y, height in ((high, 604), (low, 458)) if not detail_shapes.is_lean else ():
            spindle(mesh, "galvanised", (side * 1112, y, height), (side * 1124, y, height), [(0, 22), (12, 22)], 10)


def brakes(mesh, axle, direction, level):
    """Blocks on one side of a wheelset, their hangers and the beam between them."""
    angles = [math.radians(a) for a in ((-24, 0, 24) if level or detail_shapes.is_lean else (-24, -12, 0, 12, 24))]
    arc = lambda radius, order: [(axle + direction * radius * math.cos(a), WHEEL_RADIUS - 20 + radius * math.sin(a)) for a in order]
    beam = axle + direction * 535
    for side in SIDES:
        mesh.prism(BLOCK, "x", arc(WHEEL_RADIUS + 6, angles) + arc(WHEEL_RADIUS + 62, angles[::-1]), across(side, 724, 804))
        if not detail_shapes.is_lean:
            hanger = [(455, 690), (505, 690), (565, 450), (550, 400), (500, 400), (490, 520)]
            mesh.prism(FRAME, "x", [(axle + direction * y, z) for y, z in hanger], across(side, 806, 826))
    rod(mesh, FRAME, (-760, beam, 430), (760, beam, 430), 32, 6)


def bogie(level):
    mesh = FacetMesh()
    for side in SIDES:
        side_frame(mesh, side, level)
        for direction in SIDES:
            axle_box(mesh, side, direction * WHEELBASE / 2, direction, level)
    mesh.box(FRAME, (-915, 915), (-225, 225), (490, 830))
    if level == 2:
        return mesh
    spindle(mesh, CAST, (0, 0, 828), (0, 0, 930), [(0, 215), (96, 190)], 16)
    for direction in SIDES:
        y = sorted((direction * 1425, direction * 1485))
        for side in SIDES:
            mesh.box(FRAME, across(side, 640, 920), y, (690, 770))
            mesh.box(CAST, across(side, 790, 905), sorted((0, direction * 122)), (830, 922), without=("bottom", "rear" if direction < 0 else "front"))
        mesh.prism(FRAME, "y", [(-640, 690), (-220, 511), (220, 511), (640, 690), (640, 770), (220, 612), (-220, 612), (-640, 770)], y)
        for way in SIDES if level == 0 else ():
            brakes(mesh, direction * WHEELBASE / 2, way, level)
        if level == 0:
            rod(mesh, FRAME, (0, direction * 1435, 430), (0, direction * 225, 560), 18, 7)
    return mesh


HEAVY_AXLES = (-1700, 0, 1700)


def heavy_bogie(level):
    """Three axles, for the heavy flat wagon. The game only turns two wheelsets: the one of the middle is part of the frame,
    which hides it."""
    mesh = FacetMesh()
    beam = [(0, 690), (1080, 690), (2240, 690), (2640, 740), (2640, 800), (2280, 900), (0, 900)]
    for side in SIDES:
        line = whole(beam[:4])
        mesh.prism(FRAME, "x", line + [(y, z) for y, z in whole(beam[4:][::-1])[::-1]], across(side, 980, 1020))
        if level < 2:
            flange(mesh, across(side, 915, 1085), whole([(0, 900), (2280, 900), (2640, 800)]), -16)
            flange(mesh, across(side, 915, 1085), whole([(0, 690), (2240, 690), (2640, 740)]), 16)
        if level == 0:
            for y in (-850, -300, 300, 850, -2450, 2450):
                mesh.box(FRAME, across(side, 1020, 1080), (y - 7, y + 7), (706, 884), without=("top", "bottom"))
        for axle, inwards in zip(HEAVY_AXLES, (-1, 1, 1)):
            axle_box(mesh, side, axle, inwards, level)
    mesh.add(wheelset(level).moved(z=WHEEL_RADIUS))
    for y in (-850, 850):
        mesh.box(FRAME, (-980, 980), (y - 170, y + 170), (660, 860), without=("left", "right"))
    if level == 2:
        return mesh
    mesh.box(FRAME, (-240, 240), (-700, 700), (700, 850), without=("front", "rear"))
    spindle(mesh, CAST, (0, 0, 848), (0, 0, 940), [(0, 230), (92, 205)], 16)
    for direction in SIDES:
        rod(mesh, FRAME, (-920, direction * 2600, 770), (920, direction * 2600, 770), 50, 8)
        if level == 0:
            brakes(mesh, direction * 1700, direction, level)
            brakes(mesh, direction * 1700, -direction, level)
    return mesh


def buffer(mesh, side, face, level):
    """Rectangular head of 450 x 340 mm on a round casing."""
    x, z, foot = side * BUFFER_SPACING / 2, BUFFER_HEIGHT, face + BUFFER_LENGTH
    if level:
        mesh.box("buffer_steel", (x - 100, x + 100), (face + 40, foot), (z - 100, z + 100), without=("rear", "front"))
        mesh.box("buffer_plate", (x - 225, x + 225), (face, face + 42), (z - 170, z + 170))
        return
    chamfered_box(mesh, "buffer_steel", (x - 170, x + 170), (foot - 25, foot), (z - 150, z + 150), 5)
    bolts(mesh, "galvanised", [(x + a, foot - 25, z + b) for a in (-140, 140) for b in (-120, 120)], (0, -1, 0), 36, 13)
    spindle(mesh, "buffer_steel", (x, foot - 25, z), (x, face, z), [(0, 128), (315, 120), (316, 98), (BUFFER_LENGTH - 65, 98)], 16 if detail_shapes.is_lean else 32)
    outline = detail_shapes.rounded_outline(x - 225, x + 225, z - 170, z + 170, 70, 1 if level or detail_shapes.is_lean else 5)
    # Slightly domed: the middle of the head is the first to touch.
    inner = [(x + (a - x) * 0.55, z + (b - z) * 0.55) for a, b in outline]
    rings = [[(a, y, b) for a, b in points] for y, points in ((face + 42, outline), (face + 12, outline), (face, inner))]
    loft(mesh, "buffer_plate", [ring[::-1] for ring in rings])


def coupling(mesh, face, level):
    """Hook, links and screw, hung down."""
    beam, z = face + BUFFER_LENGTH, 1040
    hook = [(20, 34), (-150, 40), (-200, 92), (-252, 98), (-272, 62), (-246, 50), (-226, 8), (-262, -14), (-292, 14), (-322, 8), (-312, -54), (-262, -88), (-190, -74), (-140, -36), (20, -34)]
    if level:
        mesh.box("dirty_steel", (-32, 32), (beam - 300, beam), (z - 60, z + 60), without=("rear",))
        return
    if detail_shapes.is_lean:
        hook = [hook[k] for k in (0, 1, 2, 3, 4, 6, 7, 9, 10, 11, 13, 14)]
    mesh.prism("dirty_steel", "x", [(beam + a, z + b) for a, b in hook], (-34, 34))
    for side in SIDES:
        x = side * 66
        rod(mesh, "dirty_steel", (x, beam - 168, z + 14), (x, beam - 200, z - 340), 21, 7)
        rod(mesh, "dirty_steel", (x, beam - 200, z - 340), (side * 50, beam - 190, z - 600), 17, 7)
    for height, wide, radius in ((z - 330, 100, 30), (z - 475, 60, 32), (z - 600, 62, 20)):
        rod(mesh, "dirty_steel", (-wide, beam - 196, height), (wide, beam - 196, height), radius, 9)
    screw = [(0, 24), (270, 24)] if detail_shapes.is_lean else [(9 * k, 26 if k % 2 else 20) for k in range(31)]
    spindle(mesh, "galvanised", (0, beam - 198, z - 330), (0, beam - 194, z - 600), screw, 10)
    if level == 0:
        tube(mesh, "dirty_steel", [(0, beam - 230, z - 455), (4, beam - 262, z - 560), (0, beam - 246, z - 720)], 13, 7, 3)


def brake_hose(mesh, side, face, level):
    """Cock on the beam, rubber hose and coupling head hung on its bracket."""
    beam, x, z = face + BUFFER_LENGTH, side * 330, 930
    path = [(x, beam + 10, z), (x, beam - 80, z), (x + side * 8, beam - 140, z - 90), (x - side * 4, beam - 170, z - 300), (x - side * 60, beam - 130, z - 420), (x - side * 120, beam - 70, z - 330)]
    tube(mesh, "hose_rubber", path, 24, 7, 1 if detail_shapes.is_lean else 6)
    if not detail_shapes.is_lean:
        spindle(mesh, "dirty_steel", (x, beam - 10, z), (x, beam - 90, z), [(0, 34), (50, 34), (52, 42), (80, 42)], 9)
        chamfered_box(mesh, "danger_red" if side > 0 else "hook_yellow", (x - 9, x + 9), (beam - 66, beam - 30), (z + 30, z + 140), 3)


def corner_step(mesh, side, face, level):
    """Two zinc treads on a hanger, under each corner."""
    first, last = face + 350, face + 790
    for z in (560, 915):
        chamfered_box(mesh, "step_zinc", across(side, 1150, 1400), (first, last), (z - 16, z + 16), 4)
        if level == 0 and not detail_shapes.is_lean:
            for k in range(13):
                mesh.box("step_zinc", across(side, 1165, 1385), (first + 16 + k * 32, first + 24 + k * 32), (z + 16, z + 23), without=("bottom",))
    chamfered_box(mesh, "step_zinc", across(side, 1290, 1302), (face + 540, face + 640), (560, 1150), 3)
    if level == 0:
        # Grab iron of the shunter, under the buffer.
        tube(mesh, "hook_yellow", [(side * 1180, face + 640, 850), (side * 1180, face + 430, 800), (side * 760, face + 430, 800), (side * 760, face + 640, 850)], 15, 4 if detail_shapes.is_lean else 12, 1)


def rope_hook(mesh, side, y):
    """Yellow double hook on the sill, for towing by a rope."""
    half = [(0, 840), (34, 846), (62, 872), (80, 905), (98, 900), (86, 842), (48, 796), (0, 784)]
    outline = [(y + a, z) for a, z in half] + [(y - a, z) for a, z in half[::-1] if a]
    if detail_shapes.is_lean:
        outline = [(y + a, z) for a, z in ((0, 840), (62, 872), (80, 905), (98, 900), (48, 796), (-48, 796), (-98, 900), (-80, 905), (-62, 872))]
    mesh.prism("hook_yellow", "x", outline[::-1], across(side, 1322, 1350))
    mesh.box("hook_yellow", across(side, 1310, 1350), (y - 40, y + 40), (836, 965))


def end_gear(face, level):
    mesh = FacetMesh()
    for side in SIDES:
        buffer(mesh, side, face, level)
        if level < 2:
            corner_step(mesh, side, face, level)
        if level == 0:
            brake_hose(mesh, side, face, level)
    coupling(mesh, face, level)
    return mesh


PLATFORM_HEIGHT = 1262


def platform(mesh, face, level, half_width=1300, paint="wagon_black"):
    """Above the buffers of an end, with its railings. The middle stays free for a ladder."""
    first, last, floor = face + 420, face + 940, PLATFORM_HEIGHT
    mesh.box("step_zinc", (-half_width, half_width), (first, last), (floor - 27, floor))
    if level == 2:
        return
    if not detail_shapes.is_lean:
        for k in range(20):
            mesh.box("step_zinc", (10 - half_width, half_width - 10), (first + 14 + k * 26, first + 20 + k * 26), (floor, floor + 7), without=("bottom",))
    sides = 4 if detail_shapes.is_lean else 12
    for side in SIDES:
        x, a, b = side * (half_width - 25), side * (half_width - 150), side * 470
        near, far = first + 25, last - 25
        tube(mesh, paint, [(x, far, floor), (x, far, 2100), (x, far - 60, 2160), (x, near + 60, 2160), (x, near, 2100), (x, near, floor)], 17, sides, 1)
        tube(mesh, paint, [(a, near, floor), (a, near, 2100), (a - side * 60, near, 2160), (b + side * 60, near, 2160), (b, near, 2100), (b, near, floor)], 17, sides, 1)
        if level == 0:
            rod(mesh, paint, (x, far, 1730), (x, near, 1730), 12, 7)
            rod(mesh, paint, (a, near, 1730), (b, near, 1730), 12, 7)


def ladder(mesh, paint, foot, head, edges, level):
    """Straight, between two points (y, z)."""
    for x in edges:
        mesh.closed(paint, slab(x - 7, x + 7, *foot, *head, 48))
    count = round(math.dist(foot, head) / 290)
    for k in range(1, count) if level < 2 else ():
        y, z = (a + (b - a) * k / count for a, b in zip(foot, head))
        if detail_shapes.is_lean:
            mesh.box(paint, edges, (y - 13, y + 13), (z - 13, z + 13), without=("left", "right"))
        else:
            rod(mesh, paint, (edges[0], y, z), (edges[1], y, z), 14, 12)


def air_brake(mesh, x, first, last, height, level):
    """Reservoir along the wagon, and the distributor after it."""
    length = last - first
    ends = [(0, 0), (30, 120), (110, 200), (length - 110, 200), (length - 30, 120), (length, 0)] if level == 0 else [(0, 120), (90, 200), (length - 90, 200), (length, 120)]
    spindle(mesh, "wagon_black", (x, first, height), (x, last, height), ends, 14 if detail_shapes.is_lean else 28)
    if level == 0:
        chamfered_box(mesh, "wagon_grey", (x - 170, x + 170), (last + 300, last + 660), (height - 20, height + 290), 10)


def hand_wheel(mesh, side, across_, y, z, level, radius=230):
    """Yellow wheel of the parking brake, flat against the side."""
    if level:
        return
    count, tube_sides = (12, 4) if detail_shapes.is_lean else (36, 10)
    x = side * across_
    ring = [(x, y + radius * math.cos(math.tau * k / count), z + radius * math.sin(math.tau * k / count)) for k in range(count + 1)]
    detail_shapes.swept(mesh, "hook_yellow", ring, [14] * len(ring), tube_sides)
    for k in range(3):
        angle = math.tau * (k / 3 + 0.25)
        rod(mesh, "hook_yellow", (x, y, z), (x, y + radius * math.cos(angle), z + radius * math.sin(angle)), 10, 6)


def skin(mesh, material, levels, inside=False, ends=None):
    """Front half of a body seen from outside, from its top down: (height, half width, end) at each level. `ends` is the
    material of the end wall, None for the same, "" for no wall."""
    turn = (lambda points: points[::-1]) if inside else (lambda points: points)
    for (z1, w1, e1), (z2, w2, e2) in zip(levels, levels[1:]):
        for side in SIDES:
            wall = [(side * w2, e2, z2), (side * w2, 0, z2), (side * w1, 0, z1), (side * w1, e1, z1)]
            mesh.patch(material, turn(wall if side > 0 else wall[::-1]))
        if ends != "":
            mesh.patch(ends or material, turn([(-w2, e2, z2), (w2, e2, z2), (w1, e1, z1), (-w1, e1, z1)]))


def belly(mesh, paint, side, across_range, top, ends, deep, flange_range=None):
    """Side beam of a flat wagon, deeper in its middle. `ends` and `deep` are the last point of each depth (y, z)."""
    start, (y1, z1), (y2, z2) = ends[0], ends[1], deep
    line = [(start, z1), (y1, z1), (y2, z2), (0, z2)]
    mesh.prism(paint, "x", [*line, (0, top), (start, top)], across(side, *across_range))
    if flange_range:
        for edge, thickness in ((line, 16), ([(start, top), (0, top)], -16)):
            low, high = across(side, *flange_range)
            loft(mesh, paint, [[(low, y, z), (high, y, z), (high, y, z + thickness), (low, y, z + thickness)] for y, z in edge])
