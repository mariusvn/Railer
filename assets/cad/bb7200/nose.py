"""One end of the body: sides of the cab, door, leaning front, windscreen, edge of the roof. Cab 1, at the front."""

import math

import shapely
from shapely.geometry import Polygon

from ..bb26000.bent_tube import bent_tube
from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolts, chamfered_box, rod, spindle, tube
from .body import CAB_JOINT, GREY, LEFT, ORANGE, ROOF, SLATE, WHITE, lifting_ring, roof_joints, roof_strips, seam, side_sheet
from .dimensions import *

NOSE_LEVELS = [NOSE_FOOT, 1720, BAND_LOW, CREST - 60, CREST - 20, CREST + 20, CREST + 60, 2300, FOLD - 24, FOLD + 14, 2450, 2490, 2532, GLASS_FOOT]
STRAIGHT = 1110
# Front of the nose: the orange band goes down to a point around the number.
FRONT_ORANGE = Polygon([(-1, BAND_TOP), (STRAIGHT + 1, BAND_TOP), (STRAIGHT + 1, BAND_LOW), (1000, BAND_LOW), (357, 1772), (-1, 1772)])
FRAME = rectangle(140, 1212, 2614, 3240)
PANE = rounded(rectangle(206, 1146, 2664, 3180), 16)
HEADLIGHT, TAIL_LIGHT, LAMP_FRONT = (814, 1677), (547, 1640), 8318
DOOR = Polygon([(-6652, 1536), (-6099, 1536), (-6099, 3244), (-6652, 3244)])
DOOR_WINDOW = rounded(rectangle(-6557, -6184, 2620, 3166), 62, 4)
STEP = rounded(rectangle(-6501, -6196, 1162, 1314), 14)
DOOR_DEPTH = 24
WIPER_PIVOT = (655, 3262)
ORANGE_FOOT = 1272
NUMBER_PLATE = rounded(rectangle(-408, 408, 1856, 2100), 26)
FILTER = rectangle(-318, 318, 1512, 1690)


def nose_place(x, z, depth=0):
    return x, -(nose(x, z) - depth), z


def glass_place(x, z, depth=0):
    return x, -(windscreen(x, z) - depth), z


FRONT, GLASS = Face(nose_place), Face(glass_place)


def steps(level):
    return 1 if level == 2 else 2 if level else 4 if detail_shapes.is_lean else 10


def skin(mesh, level):
    """Left half of the nose and of the posts of the windscreen."""
    count = steps(level)
    levels = NOSE_LEVELS if level == 0 else [NOSE_FOOT, CREST, FOLD, GLASS_FOOT] if level == 2 else [NOSE_FOOT, CREST - 20, CREST + 20, FOLD - 24, FOLD + 14, 2490, GLASS_FOOT]
    if level == 0 and not detail_shapes.is_lean:
        levels = sorted({*levels, CREST})
    rings = [[(x, -ahead, z) for x, ahead in corner(z, count, True)] for z in levels]
    outline = [(0, NOSE_FOOT), (STRAIGHT, NOSE_FOOT), (STRAIGHT, GLASS_FOOT), (0, GLASS_FOOT)]
    FRONT.sheet(mesh, GREY, outline, bands=[(ORANGE, FRONT_ORANGE)], rows=levels[1:-1])
    for low, high in zip(rings, rings[1:]):
        middle = (low[0][2] + high[0][2]) / 2
        finish = ORANGE if BAND_LOW < middle < BAND_TOP else GREY
        strip(mesh, finish, low, high)
    low, high = ([(x, -ahead, z) for x, ahead in corner(z, count, False)][count:] for z in (GLASS_FOOT, EAVE))
    strip(mesh, SLATE, low, high)
    GLASS.sheet(mesh, SLATE, rectangle(0, GLASS_EDGE, GLASS_FOOT, EAVE), [FRAME.buffer(-22)] if level < 2 else [])
    if level == 2:
        GLASS.sheet(mesh, "window_rubber", FRAME, depth=-6)


def strip(mesh, finish, low, high):
    """Between two rows of points that go from the front to the side."""
    for k in range(len(low) - 1):
        mesh.patch(finish, [low[k], low[k + 1], high[k + 1], high[k]])


def windscreen_frame(mesh):
    """Thick rubber around the pane."""
    face = Sheet("window_rubber", FRAME).cut(PANE)
    face.build(mesh, lambda x, z: glass_place(x, z, -16))
    for outline, start, end in ((FRAME, 4, -16), (PANE, -16, 24)):
        ring = list(shapely.geometry.polygon.orient(outline).exterior.coords)[:-1]
        for a, b in zip(ring, ring[1:] + ring[:1]):
            mesh.patch("window_rubber", [glass_place(*a, start), glass_place(*b, start), glass_place(*b, end), glass_place(*a, end)])


def roof_front(mesh, level):
    """Lip, white strip, groove and slanted edge around the front."""
    count = steps(level) + (1 if level < 2 else 0)
    rows = [eave(row, count) for row in range(3)]
    groove_out = [(x * 1.002, y - 3, z - 8) for x, y, z in rows[1]]
    groove_in = [(x * 0.994, y + 9, z) for x, y, z in rows[1]]
    groove_up = [(x, y, z + 8) for x, y, z in rows[1]]
    if level == 2:
        pairs = [(WHITE, rows[0], rows[1]), (ROOF, rows[1], rows[2])]
    else:
        pairs = [(WHITE, rows[0], groove_out), (WHITE, groove_out, groove_in), ("body_seam", groove_in, groove_up), (ROOF, groove_up, rows[2])]
    for finish, low, high in pairs:
        strip(mesh, finish, low, high)
    # Underside of the lip, and the top.
    under = [(x, y, EAVE) for x, y, _ in rows[0]] + [(0, CORNER_END, EAVE)]
    mesh.patch(WHITE, under[::-1])
    top = rows[2]
    inside = [(x * 0.975, y + 30 + 0.02 * x, DECK if level < 2 else ROOF_EDGE) for x, y, _ in top]
    rim = [(x * 0.98, y + 24 + 0.02 * x, ROOF_EDGE) for x, y, _ in top]
    if level == 2:
        mesh.patch(ROOF, [*[(x, y, ROOF_EDGE) for x, y, _ in top], (0, CORNER_END, ROOF_EDGE)])
        return
    strip(mesh, ROOF, top, rim)
    mesh.patch(ROOF, [*[(x, y, ROOF_EDGE - 2) for x, y, _ in rim], (0, CORNER_END, ROOF_EDGE - 2)])


def door(mesh, level):
    """Leaf in its frame, with its window, its sill, the step cut in the side below it and both handrails."""
    LEFT_IN = Face(lambda y, z, depth=0: LEFT.place(y, z, depth + DOOR_DEPTH))
    window = DOOR_WINDOW.buffer(26)
    opening(mesh, LEFT, GREY, DOOR, DOOR_DEPTH)
    bands = [(SLATE, rectangle(-7000, -6000, GLASS_FOOT, 3300)), (ORANGE, rectangle(-7000, -6000, BAND_LOW, 2206))]
    LEFT_IN.sheet(mesh, GREY, DOOR, [DOOR_WINDOW], bands)
    ring = window.difference(DOOR_WINDOW)
    LEFT_IN.plate(mesh, "window_rubber", ring, 7)
    opening(mesh, LEFT_IN, "window_rubber", DOOR_WINDOW, 26)
    opening(mesh, LEFT, GREY, STEP, 175, "deep_shadow")
    chamfered_box(mesh, "tread_light", (HALF_WIDTH - 172, HALF_WIDTH - 2), (-6496, -6201), (1168, 1184), 2)
    chamfered_box(mesh, "bare_handrail", (HALF_WIDTH - DOOR_DEPTH, HALF_WIDTH + 12), (-6640, -6112), (1538, 1572), 4)
    if level:
        return
    # Handle, lock and ledge.
    at = lambda y, z, out: LEFT.place(y, z, DOOR_DEPTH - out)
    spindle(mesh, "bare_handrail", at(-6596, 1690, 0), at(-6596, 1690, 30), [(0, 17), (30, 15)], 8)
    tube(mesh, "bare_handrail", [at(-6596, 1690, 30), at(-6560, 1690, 36), at(-6500, 1686, 32)], 9, 6, 2)
    chamfered_box(mesh, GREY, (HALF_WIDTH - DOOR_DEPTH, HALF_WIDTH - DOOR_DEPTH + 14), (-6520, -6230), (1626, 1642), 3)
    seal = [(-6640, 1580), (-6640, 3150), (-6560, 3232), (-6190, 3232), (-6111, 3150), (-6111, 1580)]
    seam(mesh, LEFT_IN, seal, 12, "window_rubber")
    for y in (-6678, -6062):
        bent_tube(mesh, "bare_handrail", [LEFT.place(y, 1180, 0), LEFT.place(y, 1210, -58), LEFT.place(y, 2690, -58), LEFT.place(y, 2716, -4)], 16, 60, 10)
        for z in (1168, 2738):
            chamfered_box(mesh, "bare_handrail", (HALF_WIDTH - 1, HALF_WIDTH + 9), (y - 17, y + 17), (z - 46, z + 46), 3)
            bolts(mesh, "galvanised", [LEFT.place(y, z + shift, -9) for shift in (-30, 30)], (1, 0, 0), 17, 7, washer=False)


def side(mesh, level):
    """Flat side of the cab, down to the box of the end beam."""
    low = [(CAB_JOINT, BODY_BOTTOM), (-6142, BODY_BOTTOM), BOX_LINE[0], (BOX_FRONT, BOX_BOTTOM), (BOX_FRONT, NOSE_FOOT), (CORNER_END, NOSE_FOOT), (CORNER_END, EAVE), (CAB_JOINT, EAVE)]
    side_sheet(mesh, Polygon(low), [DOOR, STEP] if level < 2 else [])
    if level == 2:
        LEFT.sheet(mesh, "window_rubber", DOOR_WINDOW, depth=-4)
    else:
        door(mesh, level)
    roof_strips(mesh, CORNER_END, CAB_JOINT, level)
    mesh.patch(ROOF, [(0, CORNER_END, ROOF_EDGE - 2), (ROOF_HALF_WIDTH - 26, CORNER_END, ROOF_EDGE - 2), (ROOF_HALF_WIDTH - 26, CAB_JOINT, ROOF_EDGE - 2), (0, CAB_JOINT, ROOF_EDGE - 2)])
    roof_joints(mesh, (-6010,))
    if level:
        return
    lifting_ring(mesh, -7416, 1335, level)
    bent_tube(mesh, GREY, [LEFT.place(-6806, 2548, 0), LEFT.place(-6806, 2548, -46), LEFT.place(-7340, 2548, -46), LEFT.place(-7340, 2548, 0)], 12, 28, 8)
    # Tread beside the ring, on its two brackets.
    chamfered_box(mesh, "tread_light", (HALF_WIDTH - 1, HALF_WIDTH + 62), (-7350, -6874), (1424, 1442), 4)
    for y in (-7280, -6940):
        mesh.prism(GREY, "y", [(HALF_WIDTH, 1424), (HALF_WIDTH + 52, 1424), (HALF_WIDTH, 1352)], (y - 4, y + 4))
    seam(mesh, LEFT, [(-7250, 830), (-7250, 1424)], 4)
    seam(mesh, LEFT, [(-6960, 1430), (-6700, 1430), (-6700, 1100)], 4)


def shell_joint(mesh, level):
    """Dark joint at the back of the nose, which bends over its shoulder to the foot of the windscreen."""
    if detail_shapes.is_lean or level:
        return
    path = []
    for z in [NOSE_FOOT + 2, 1700, 2000, 2200, 2290, 2370, 2420, 2470, 2520, 2560]:
        back = -SHELL_JOINT + 60 * max(0, (z - 2250) / 325) ** 2
        outline = corner(z, 24, True)
        for (xa, a), (xb, b) in zip(outline, outline[1:]):
            if b <= back <= a:
                share = (a - back) / max(a - b, 1e-6)
                path.append((xa + (xb - xa) * share, -back, z))
                break
    for a, b in zip(path, path[1:]):
        out = lambda p, shift: (p[0] + 1.5, p[1] + shift, p[2] + 1)
        mesh.patch("body_seam", [out(a, -5), out(a, 5), out(b, 5), out(b, -5)])


def lamp_housing(mesh, level):
    """Drop-shaped boss that carries the headlight and the red light."""
    plate = Face(lambda x, z, depth=0: (x, -LAMP_FRONT + depth, z))
    count = 3 if level else 5 if detail_shapes.is_lean else 10
    (hx, hz), (tx, tz) = HEADLIGHT, TAIL_LIGHT
    shape = shapely.union(disc(hx, hz, 172, count), disc(tx, tz, 128, count)).convex_hull
    if level == 2:
        plate.sheet(mesh, GREY, shape, depth=6)
        return
    ring = list(shapely.geometry.polygon.orient(shape).exterior.coords)[:-1]
    grown = list(shapely.affinity.scale(Polygon(ring), 1.05, 1.07).exterior.coords)[:-1]
    for k in range(len(ring)):
        j = (k + 1) % len(ring)
        a, b = grown[k], grown[j]
        mesh.patch(GREY, [nose_place(*a, 6), nose_place(*b, 6), plate.place(*ring[j], 14), plate.place(*ring[k], 14)])
    holes = [disc(hx, hz, 118, 6 if detail_shapes.is_lean else 10), disc(tx, tz, 92, 6 if detail_shapes.is_lean else 10)]
    plate.sheet(mesh, GREY, shape, holes if level == 0 else [], depth=14)
    if level:
        return
    for (x, z), rings in ((HEADLIGHT, [(152, 14), (152, -2), (146, -8), (122, -10), (120, -24), (114, -30), (102, -30), (98, -20), (98, 44)]), (TAIL_LIGHT, [(112, 14), (112, -6), (106, -14), (92, -14), (88, -6), (88, 30)])):
        sides = 20 if detail_shapes.is_lean else 44
        turn = lambda r, d: [plate.place(x + r * math.cos(math.tau * k / sides), z + r * math.sin(math.tau * k / sides), d) for k in range(sides)]
        for (r0, d0), (r1, d1) in zip(rings, rings[1:]):
            a, b = turn(r0, d0), turn(r1, d1)
            finish = "lamp_ring" if d1 < 20 else "deep_shadow"
            for k in range(sides):
                j = (k + 1) % sides
                mesh.patch(finish, [a[k], a[j], b[j], b[k]])
        radius, number = (137, 12) if x == hx else (99, 3)
        bolts(mesh, "galvanised", [plate.place(x + radius * math.cos(math.tau * (k + 0.25) / number), z + radius * math.sin(math.tau * (k + 0.25) / number), -9 if x == hx else -14) for k in range(number)], (0, -1, 0), 13, 5, washer=False)
        if x == hx and not detail_shapes.is_lean:
            for angle in (0, 90, 180, 270):
                c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
                rod(mesh, "galvanised", plate.place(x + 112 * c - 24 * s, z + 112 * s + 24 * c, -32), plate.place(x + 112 * c + 24 * s, z + 112 * s - 24 * c, -32), 8, 8)


def lenses(level):
    """Glass of both lamps, left and right: the engine lights these two finishes."""
    mesh, count = FacetMesh(), (20, 10, 8)[level]
    for side_ in SIDES:
        for (x, z), rows, finish in ((HEADLIGHT, [(98, -14), (60, -22), (22, -25)], "headlight"), (TAIL_LIGHT, [(88, -4), (50, -10), (18, -12)], "tail_light")):
            ring = lambda r, d: [(side_ * (x + side_ * r * math.cos(math.tau * k / count)), -LAMP_FRONT + d, z + r * math.sin(math.tau * k / count)) for k in range(count)]
            rings = [ring(r, d) for r, d in rows]
            for a, b in zip(rings, rings[1:]):
                for k in range(count):
                    j = (k + 1) % count
                    mesh.patch(finish, [a[k], a[j], b[j], b[k]])
            mesh.polygon(finish, rings[-1])
    return mesh


def front_details(mesh, level):
    """On the left half of the nose: lamps, plates, sockets, handrail."""
    lamp_housing(mesh, level)
    if level:
        return
    # Socket of the remote control, on its wedge.
    x0, x1, low, high = 1102, 1204, 1536, 1736
    front = 8352
    block = [(x0, -nose(x0, 1640) + 30), (x1 + 30, -8150), (x1 + 16, -(front - 40)), (x1, -front), (x0, -front)]
    mesh.prism(GREY, "z", block, (low, high))
    chamfered_box(mesh, GREY, (x0 + 16, x1 - 16), (-front - 46, -front), (low + 54, high - 66), 8)
    bolts(mesh, "galvanised", [((x0 + x1) / 2, -front, z) for z in (low + 24, high - 26)], (0, -1, 0), 22, 9, washer=False)
    # Plate of the wiper, with the hose of its washer.
    (x, z), y = WIPER_PIVOT, -(8010 - 0.1 * WIPER_PIVOT[0])
    chamfered_box(mesh, "step_steel", (x - 62, x + 196), (y - 16, y + 30), (z - 52, z + 52), 4)
    tube(mesh, "hose_rubber", [(x + 24, y - 10, z + 20), (x + 50, y - 36, z + 92), (x + 120, y - 34, z + 90), (x + 150, y - 14, z + 10)], 7, 5, 4)
    # Hook for a flag.
    chamfered_box(mesh, ORANGE, (492, 552), sorted((-nose(520, 2085) - 7, -nose(520, 2085) + 8)), (2076, 2094), 2)
    chamfered_box(mesh, ORANGE, (510, 534), sorted((-nose(520, 2085) - 26, -nose(520, 2085))), (2062, 2080), 3)


def whole_front(mesh, level):
    """Parts that lie across the middle."""
    flat = lambda ahead: Face(lambda x, z, depth=0: (x, -ahead + depth, z))
    plate = flat(8398)
    if level == 2:
        plate.sheet(mesh, ORANGE, NUMBER_PLATE)
        return
    ring = list(shapely.geometry.polygon.orient(NUMBER_PLATE).exterior.coords)[:-1]
    plate.sheet(mesh, ORANGE, NUMBER_PLATE)
    for a, b in zip(ring, ring[1:] + ring[:1]):
        wide = lambda p: (p[0] * 1.03, 1978 + (p[1] - 1978) * 1.06)
        mesh.patch(ORANGE, [nose_place(*wide(a), 4), nose_place(*wide(b), 4), plate.place(*b), plate.place(*a)])
    cover = flat(8326)
    frame = Sheet(GREY, FILTER).cut(FILTER.buffer(-24, join_style="mitre"))
    frame.build(mesh, lambda x, z: cover.place(x, z))
    ring = [(-318, 1512), (318, 1512), (318, 1690), (-318, 1690)]
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mesh.patch(GREY, [nose_place(*a, 4), nose_place(*b, 4), cover.place(*b), cover.place(*a)])
    inside = FILTER.buffer(-24, join_style="mitre")
    opening(mesh, cover, GREY, inside, 12)
    cover.sheet(mesh, "mesh_grey", inside, depth=12)
    if not detail_shapes.is_lean:
        x0, z0, x1, z1 = inside.bounds
        for k in range(int((x1 - x0) / 13)):
            cover.sheet(mesh, GREY, rectangle(x0 + 13 * k, x0 + 13 * k + 4, z0, z1), depth=10)
        for k in range(int((z1 - z0) / 13)):
            cover.sheet(mesh, GREY, rectangle(x0, x1, z0 + 13 * k, z0 + 13 * k + 4), depth=10.5)
    if level:
        return
    chamfered_box(mesh, GREY, (-48, 48), (-nose(0, 1735) - 12, -nose(0, 1735) + 6), (1722, 1752), 3)
    # Two sockets on the post of the windscreen.
    for x in (-56, 56):
        y = -windscreen(56, 3070)
        chamfered_box(mesh, "step_steel", (x - 34, x + 34), (y - 74, y + 10), (3000, 3104), 10)
        spindle(mesh, "galvanised", (x, y - 60, 3052), (x, y - 104, 3040), [(0, 30), (30, 30), (34, 24), (45, 24)], 12)
    # Handrail before the windscreen.
    ahead = lambda x: -(7888 - 0.1 * abs(x))
    bent_tube(mesh, WHITE, [(-1290, ahead(1290), 2440), (-1262, ahead(1262), 2592), (0, ahead(0), 2596), (1262, ahead(1262), 2592), (1290, ahead(1290), 2440)], 15, 90, 10)
    for x in (-1077, -368, 368, 1077):
        rod(mesh, WHITE, (x, ahead(x), 2590), (x, ahead(x), 2530), 11, 8)
        chamfered_box(mesh, WHITE, (x - 24, x + 24), (ahead(x) - 20, ahead(x) + 20), (2528, 2545), 3)
    roof_equipment(mesh)


def roof_equipment(mesh):
    """On the roof of the cab: horns, antennas, lifting eyes."""
    z = ROOF_EDGE - 2
    chamfered_box(mesh, "roof_works", (-150, 150), (-7560, -7330), (z, z + 46), 5)
    for x in (-88, 88):
        bell = [(0, 84), (6, 87), (60, 52), (130, 34), (300, 22)]
        spindle(mesh, "horn_black", (x, -7760, z + 118), (x, -7440, z + 112), bell, 14)
        spindle(mesh, "deep_shadow", (x, -7763, z + 118), (x, -7700, z + 118), [(0, 78), (2, 78)], 14)
        chamfered_box(mesh, "roof_works", (x - 34, x + 34), (-7470, -7400), (z + 40, z + 148), 6)
        tube(mesh, "hose_rubber", [(x, -7420, z + 130), (x * 1.6, -7360, z + 170), (x * 2.3, -7350, z + 120), (x * 2.4, -7360, z)], 9, 6, 4)
    spindle(mesh, "insulator_pale", (657, -7300, z), (657, -7300, z + 200), [(0, 40), (14, 40), (18, 24), (196, 17), (200, 10)], 10)
    chamfered_box(mesh, "horn_black", (-330, 330), (-6960, -6560), (z + 12, z + 40), 6)
    for x in (-1150, 1150):
        for y in (-7640, -6560):
            points = [(x, y + 34 * math.cos(math.radians(a)), z + 44 + 34 * math.sin(math.radians(a))) for a in range(-50, 231, 56)]
            tube(mesh, ROOF, points, 8, 6, 1)


def end_shell(level):
    half = FacetMesh()
    skin(half, level)
    side(half, level)
    roof_front(half, level)
    front_details(half, level)
    shell_joint(half, level)
    if level < 2:
        windscreen_frame(half)
        # Below the nose, back to the box.
        ring = [(x, -ahead, NOSE_FOOT) for x, ahead in corner(NOSE_FOOT, steps(level), True)]
        half.patch(GREY, [(0, -nose(0, NOSE_FOOT), NOSE_FOOT), (0, BOX_FRONT + 300, NOSE_FOOT), (HALF_WIDTH, CORNER_END, NOSE_FOOT), *ring[::-1]])
    mesh = FacetMesh().add(half).add(half.mirrored())
    whole_front(mesh, level)
    box_front(mesh, level)
    return mesh


def box_front(mesh, level):
    """End beam: a flat plate, orange above and slate below."""
    face = Face(lambda x, z, depth=0: (x, BOX_FRONT + depth, z))
    face.sheet(mesh, SLATE, rectangle(-HALF_WIDTH, HALF_WIDTH, BOX_BOTTOM, NOSE_FOOT), bands=[(ORANGE, rectangle(-1500, 1500, ORANGE_FOOT, 1500))])
    mesh.patch("underframe_works", [(-HALF_WIDTH, BOX_FRONT, BOX_BOTTOM), (-HALF_WIDTH, -7273, 836), (HALF_WIDTH, -7273, 836), (HALF_WIDTH, BOX_FRONT, BOX_BOTTOM)])
    mesh.patch("underframe_works", [(-HALF_WIDTH, -7273, 836), (-HALF_WIDTH, -6142, BODY_BOTTOM), (HALF_WIDTH, -6142, BODY_BOTTOM), (HALF_WIDTH, -7273, 836)])
    mesh.patch("underframe_works", [(-HALF_WIDTH, -6142, BODY_BOTTOM), (-HALF_WIDTH, CAB_JOINT, BODY_BOTTOM), (HALF_WIDTH, CAB_JOINT, BODY_BOTTOM), (HALF_WIDTH, -6142, BODY_BOTTOM)])
    # Lid of the box, behind the nose.
    mesh.patch(SLATE, [(-HALF_WIDTH, BOX_FRONT, NOSE_FOOT), (HALF_WIDTH, BOX_FRONT, NOSE_FOOT), (HALF_WIDTH, CORNER_END, NOSE_FOOT), (-HALF_WIDTH, CORNER_END, NOSE_FOOT)])


def glass(level):
    """Panes of the windscreen and of both doors."""
    mesh, half = FacetMesh(), FacetMesh()
    Sheet("locomotive_glass", PANE).build(half, lambda x, z: glass_place(x, z, 6))
    LEFT.sheet(half, "locomotive_glass", DOOR_WINDOW.buffer(4), depth=DOOR_DEPTH + 10)
    return mesh.add(half).add(half.mirrored())


def wiper(level, side):
    """Arm, its return rod and its blade, at rest across the pane. Origin: the pivot."""
    mesh = FacetMesh()
    x0, z0 = WIPER_PIVOT
    base = -(8010 - 0.1 * x0)
    at = lambda x, z, out: (side * (x - x0), glass_place(x, min(z, EAVE), 0)[1] - out - base if z < 3200 else -out, z - z0)
    joint, ends = (835, 2975), ((722, 3130), (960, 2800))
    if level == 2:
        mesh.bar("wiper_arm", [at(x0, z0, 20), at(*joint, 60)], 22, 3)
        return mesh
    spindle(mesh, "wiper_arm", (0, 6, 0), (0, -50, 0), [(0, 30), (30, 30), (34, 20), (52, 20), (56, 12)], 12)
    tube(mesh, "wiper_arm", [(0, -36, 0), at((x0 + joint[0]) / 2, 3130, 74), at(*joint, 62)], 10, 6, 2)
    tube(mesh, "wiper_arm", [(side * 22, -30, 6), at((x0 + joint[0]) / 2 + 26, 3134, 70), at(joint[0] + 16, joint[1], 58)], 6, 5, 2)
    mesh.bar("wiper_arm", [at(*ends[0], 44), at(*joint, 54), at(*ends[1], 44)], 13, 5)
    mesh.bar("rubber", [at(*ends[0], 28), at(*ends[1], 28)], 14, 4)
    return mesh
