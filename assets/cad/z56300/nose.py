"""Both noses are the same: from the coupler to behind the cab door. The left half is drawn, then mirrored."""

import math

from shapely.geometry import Polygon

from ..bb63500.surfaces import Face, finely
from ..freight_wagons.inscriptions import Board
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import chamfered_box, rod, spindle, tube
from . import roof
from .dimensions import *
from .skin import SKIN, area, facing, frame, groove, heads, outline, raised, reveal, sheet, split_ring

NOSE_LENGTH = 4300
EDGE = PANEL_HALF + CORNER
FACE = Face(nose_point)
ROWS = (470, 620, 800, 1000, 1300, 1630, 1960, 2290, 2620, 2900, 3200, 3380, 3560, 3730, 3850, 3980, 4090, 4180, 4250, 4300)
COLUMNS = (230, 450, 620, 800, 990, 1180, 1380, 1590, 1810)
COARSE_ROWS, COARSE_COLUMNS = (620, 1000, 1500, 2100, 2700, 3300, 3700, 4000, 4200), (450, 800, 1180, 1590)
FAR_ROWS, FAR_COLUMNS = (1000, 1900, 2900, 3700, 4150), (450, 1100)
# How far the windscreen and its mask lie behind the red panels.
MASK_DEPTH = 45


def front(points, steps=4):
    """Outline on the nose from (x, z) places seen from the front, with points added along its edges."""
    dense = []
    for (x0, z0), (x1, z1) in zip(points, points[1:] + points[:1]):
        count = max(1, round(math.dist((x0, z0), (x1, z1)) / 160)) if steps else 1
        dense += [(nose_u(x0 + (x1 - x0) * k / count, z0 + (z1 - z0) * k / count), z0 + (z1 - z0) * k / count) for k in range(count)]
    return Polygon(dense).buffer(0)


# The bonnet under the windscreen, which lies behind the red panels too.
MASK_FACE = Face(lambda u, z, depth=0: nose_point(u, z, depth + MASK_DEPTH))


# (x, z) seen from the front, on the left half.
MASK_SIDE = [(800, 2120), (812, 2355), (858, 2600), (905, 2870), (930, 3150), (932, 3450), (918, 3700), (905, 3790)]
GLASS_SIDE = [(700, 2372), (745, 2440), (790, 2570), (845, 2800), (880, 3060), (893, 3350), (887, 3600), (878, 3705)]
LAMP = [(1262, 2292), (1040, 2215), (768, 2118), (690, 1905), (612, 1665), (720, 1690), (860, 1760), (1000, 1872), (1130, 2030), (1215, 2180)]
BAND = [(1340, 2330), (1262, 2292), (768, 2118), (612, 1665), (560, 1610), (0, 1535), (0, 1500), (560, 1560), (700, 1590), (880, 1660), (1050, 1790), (1180, 1950), (1275, 2130)]
MOUTH = [(0, 1505), (540, 1550), (590, 1535), (655, 1440), (715, 1290), (748, 1120), (760, 950), (760, 660), (742, 575), (620, 490), (400, 444), (0, 430)]
PANEL_LINE = 2150


def halves(level):
    return {0: (ROWS, COLUMNS), 1: (COARSE_ROWS, COARSE_COLUMNS), 2: (FAR_ROWS, FAR_COLUMNS)}[level]


def red_area():
    """Above the lamps, up to the brow, then down to the seam with the sides along a slanted line."""
    low = front([(768, 2118), (1262, 2292), (1345, 2335), (1400, 2700), (1440, 3080), (905, 3790), *MASK_SIDE[::-1][1:]])
    high = Polygon([(nose_u(1400, 2700), 2700), (EDGE, 3080), *[(EDGE, z) for z in (3300, 3600, 3850, 4000)], (nose_u(930, 4010), 4010), (nose_u(900, 3985), 3985), (nose_u(905, 3790), 3790)])
    return low.union(high.buffer(0))


def chin_area():
    """Red below the dark bonnet, between both lamps."""
    arc = [(0, 1690), (200, 1705), (400, 1765), (570, 1870), (700, 2000), (768, 2118)]
    return front([(0, 1480), *[(x, z) for x, z in arc], (612, 1665), (560, 1560), (300, 1500)])


def half_nose(level):
    mesh = FacetMesh()
    rows, columns = halves(level)
    # The skirt ends in front of the first wheels, along a slanted line.
    whole = Polygon([(0, 380), (1560, 380), (1700, 520), (EDGE, 905), (EDGE, 4320), (0, 4320)])
    mask = front([(0, PANEL_LINE - 15), (802, PANEL_LINE - 15), *MASK_SIDE[1:], (0, 3790)])
    lamp, mouth = front(LAMP), front(MOUTH)
    top_lamp, side_lamp = front_disc(0, 3952, 150), front_disc(350, 3884, 92)
    holes = [lamp, mouth, top_lamp, side_lamp] if level == 0 else [lamp, mouth] if level == 1 else [mouth]
    bonnet = front([(0, 1690), (200, 1705), (400, 1765), (570, 1870), (700, 2000), (800, 2120), (802, PANEL_LINE), (0, PANEL_LINE)])
    brow = front([(0, 3780), (905, 3790), (900, 3985), (930, 4010), (1000, 4010), (0, 4320)]).union(Polygon([(0, 4000), (nose_u(930, 4010), 4010), (EDGE, 4000), (EDGE, 4320), (0, 4320)]))
    skirt = Polygon([(0, 380), (EDGE, 380), (EDGE, 905), (1500, 925), (700, 975), (0, 990)])
    paints = [("skirt_silver", skirt), ("line_red", red_area()), ("nose_mask", brow), ("nose_mask", bonnet), ("line_red", chin_area()), ("line_red", front(BAND))]
    sheet(mesh, FACE, "body_silver", whole, [mask, *holes], paints, rows=rows, columns=columns)
    glass = windscreen()
    frit = [("nose_frit", glass.buffer(28))]
    sheet(mesh, FACE, "nose_mask", mask, [glass], frit, depth=MASK_DEPTH, rows=rows, columns=columns)
    for shape, paint, start, end in ((mask, "nose_mask", 0, MASK_DEPTH), (glass, "nose_frit", MASK_DEPTH, MASK_DEPTH + 45)):
        sides(mesh, paint, split_ring(shape, rows, columns), start, end)
    if level < 2:
        lamp_bowl(mesh, lamp, rows, columns, level)
    if level == 0:
        for shape, x, z in ((top_lamp, 0, 3952), (side_lamp, 350, 3884)):
            top_bowl(mesh, shape, x, z)
    mouth_recess(mesh, mouth, rows, columns, level)
    lip(mesh, level)
    if level == 0 and not detail_shapes.is_lean:
        details(mesh)
    return mesh


def sides(mesh, material, ring, start, end):
    """Sides of a hole that the other half of the nose goes on with: none on the middle line."""
    for a, b in zip(ring, ring[1:] + ring[:1]):
        if max(a[0], b[0]) > 1:
            mesh.patch(material, [FACE.place(*a, start), FACE.place(*b, start), FACE.place(*b, end), FACE.place(*a, end)])


def front_disc(x, z, radius):
    points = [(x + radius * math.cos(math.tau * k / 24), z + radius * 0.86 * math.sin(math.tau * k / 24)) for k in range(24)]
    if x == 0:
        points = [(0, z - radius * 0.86), *[p for p in points[18:] + points[:7] if p[0] > 1], (0, z + radius * 0.86)]
    return Polygon([(nose_u(a, b), b) for a, b in points]).buffer(0)


def windscreen():
    return front([(0, 2372), *GLASS_SIDE, (0, 3705)])


def lamp_bowl(mesh, shape, rows, columns, level):
    """Hollow behind the glass of a headlight, its reflector and its rim."""
    depth = 185
    ring = split_ring(shape, rows, columns)
    sides(mesh, "nose_frit", ring, 0, 22)
    sides(mesh, "lamp_housing", ring, 22, depth)
    sheet(mesh, FACE, "lamp_housing", shape, depth=depth, rows=rows if level == 0 else ())
    if level == 0:
        x, s, z = nose_point(nose_u(985, 1950), 1950, 105)
        spindle(mesh, "lamp_housing", (x, s + 90, z), (x, s, z), [(0, 96), (60, 94), (74, 88), (74, 78), (40, 76)], 18)


def top_bowl(mesh, shape, x, z):
    """Round lamps of the brow: their lens lies in the skin."""
    sides(mesh, "nose_frit", split_ring(shape, ()), 0, 45)
    sheet(mesh, FACE, "lamp_housing", shape, depth=45, rows=())


def mouth_recess(mesh, shape, rows, columns, level):
    """Dark hollow around the coupler."""
    ring = split_ring(shape, rows, columns)
    back, edge = 1500, {0: 60, 1: 0, 2: 0}[level]
    inner = lambda p: (min(p[0], 700), back, p[2])
    for a, b in zip(ring, ring[1:] + ring[:1]):
        if max(a[0], b[0]) <= 1:
            continue
        outer = [FACE.place(*a, 0), FACE.place(*b, 0)]
        lip_points = [(x * 0.985, s + edge, z) for x, s, z in outer]
        if edge:
            mesh.patch("skirt_silver", [outer[0], outer[1], lip_points[1], lip_points[0]])
        mesh.patch("hollow_dark", [lip_points[0], lip_points[1], inner(lip_points[1]), inner(lip_points[0])])
    points = [inner(FACE.place(*p, 0)) for p in ring]
    facing(mesh, "hollow_dark", points, (0, -1, 0))


def lip(mesh, level):
    """Blade below the mouth, which carries the skirt on from side to side, and the floor of the nose."""
    count = {0: 9, 1: 5, 2: 3}[level]
    stations = [(1560 * k / (count - 1), 380) for k in range(count)] + [(1700, 520), (EDGE, 905)]
    bottom = [FACE.place(u, z) for u, z in stations]
    for a, b in zip(bottom, bottom[1:]):
        facing(mesh, "hollow_dark", [a, (0, a[1], a[2]), (0, b[1], b[2]), b] if a[0] > 1 else [a, (0, b[1], b[2]), b], (0, 0.2, -1))


def details(mesh):
    """Joints, screws, hatches and numbers, only for the bakes."""
    line = lambda *points: [(nose_u(x, z), z) for x, z in points]
    groove(mesh, FACE, [(EDGE, 2330), (nose_u(1345, 2335), 2335)], 7, rows=ROWS)
    groove(mesh, FACE, [(EDGE, 905), (1500, 925), (1100, 950), (nose_u(765, 985), 985)], 9, rows=ROWS)
    groove(mesh, FACE, [(nose_u(1180, 905), 925), (nose_u(1120, 600), 600), (nose_u(1060, 385), 385)], 6, rows=ROWS)
    # Edge of the panel that opens beside the windscreen.
    groove(mesh, FACE, line((905, 3800), (1060, 3755), (1085, 3600), (1120, 3000), (1095, 2600), (1030, 2225)), 6, rows=ROWS)
    groove(mesh, MASK_FACE, line((0, 3722), (400, 3722), (860, 3722)), 7, rows=ROWS)
    for x in (230,):
        groove(mesh, FACE, line((x, 3785), (x, 4000), (x * 0.9, 4180), (x * 0.8, 4290)), 6, rows=ROWS)
    groove(mesh, MASK_FACE, line((0, 2180), (400, 2180), (790, 2180)), 6, rows=ROWS)
    for x in (165,):
        groove(mesh, MASK_FACE, line((x, 2180), (x, 2340)), 5, rows=ROWS)
    screws = [(nose_u(x, z), z) for x, z in ((1110, 3000), (1100, 2640), (1050, 2290), (1070, 3560), (950, 3900), (640, 3830), (330, 3805), (560, 4120), (230, 4230), (500, 2110), (700, 2230), (1010, 1700))]
    screws += [(EDGE - 60, z) for z in (700, 1150, 1350, 1700, 2000, 2250, 2500, 2800, 3050)] + [(u, 870) for u in (1000, 1250, 1500, 1750, 1950)]
    heads(mesh, FACE, screws, 10, "bare_steel")
    # Service hatches behind the lamp and their latches.
    for low_u, high_u, low_z, high_z in ((1560, 1830, 1330, 1960),):
        shape = Polygon([(low_u, low_z), (high_u, low_z), (high_u, high_z - 60), (high_u - 50, high_z), (low_u, high_z)])
        groove(mesh, FACE, [*shape.exterior.coords], 6, rows=ROWS)
        for z in (1440, 1850):
            sheet(mesh, FACE, "roof_shadow", Polygon([(low_u + 40, z), (low_u + 110, z), (low_u + 110, z + 24), (low_u + 40, z + 24)]), depth=-1, rows=ROWS)
    groove(mesh, FACE, [(1880, 2325), (1880, 905)], 5, rows=ROWS)
    sheet(mesh, FACE, "roof_shadow", Polygon([(1180, 1560), (1205, 1560), (1205, 1690), (1180, 1690)]), depth=-1, rows=ROWS)
    sheet(mesh, FACE, "roof_shadow", Polygon([(1850, 1560), (1874, 1560), (1874, 1700), (1850, 1700)]), depth=-1, rows=ROWS)
    # The wiper stands in a hollow of the bonnet.
    sheet(mesh, MASK_FACE, "hollow_dark", front([(0, 2235), (150, 2240), (190, 2325), (0, 2330)]), depth=-1, rows=ROWS)


DOOR_SPAN = (2560, 3600)
DOOR_GLASS = (2870, 3175, 2545, 3095)


def cab_door_shape():
    return area(DOOR_SPAN[0], DOOR_SPAN[1], 1235, 3270, 60)


def nose_side(level):
    """Side behind the nose: the door of the cab, its handrails, its step, the foot of the roof."""
    mesh = FacetMesh()
    roof_foot = along(3500)
    whole = Polygon([(NOSE_END_AT(z), along(z)) for z in (600, 2900, 3200, 3500)] + [(NOSE_LENGTH, roof_foot), (NOSE_LENGTH, 0)])
    cut = outline((END_CUT[0] + 60, 560), (END_CUT[0] + 60, CUT_TOP), (NOSE_LENGTH + 10, CUT_TOP), (NOSE_LENGTH + 10, 560))
    door = cab_door_shape()
    glass = area(*DOOR_GLASS, 50)
    wells = [area(s, s + 105, 1265, 2725, 20) for s in (2605, 3450)] + [area(2745, 3280, 1440, 1800, 30)]
    step = area(2850, 3180, 1020, 1120, 15)
    holes = [cut, *([glass] if level < 2 else []), *([*wells, step] if level == 0 else [])]
    paints = [("skirt_silver", area(2000, NOSE_LENGTH, 500, SKIRT_LINE)), ("line_red", outline((2000, RED_FOOT - 40), (2000, 3520), (NOSE_LENGTH, 3520), (NOSE_LENGTH, RED_FOOT - 40))), ("joint_dark", frame(glass, 45))]
    sheet(mesh, SKIN, "body_silver", whole, holes, paints)
    if level < 2:
        reveal(mesh, SKIN, "window_rubber", glass, 40)
    edge = half_width(CUT_TOP)
    facing(mesh, "hollow_dark", [(half_width(905), END_CUT[0], 905), (0, END_CUT[0], 905), (0, END_CUT[0] + 60, CUT_TOP), (edge, END_CUT[0] + 60, CUT_TOP)], (0, 0, -1))
    facing(mesh, "hollow_dark", [(edge, END_CUT[0] + 60, CUT_TOP), (0, END_CUT[0] + 60, CUT_TOP), (0, NOSE_LENGTH, CUT_TOP), (edge, NOSE_LENGTH, CUT_TOP)], (0, 0, -1))
    if level == 0:
        for well in wells:
            reveal(mesh, SKIN, "body_silver", well, 70)
            sheet(mesh, SKIN, "body_silver", well, depth=70)
        reveal(mesh, SKIN, "hollow_dark", step, 120)
        sheet(mesh, SKIN, "hollow_dark", step, depth=120)
        for s in (2655, 3500):
            ends = [SKIN.place(s, along(z), depth) for z, depth in ((1290, 62), (1330, 12), (2660, 12), (2700, 62))]
            mesh.bar("door_handrail", ends, 34, 8)
        x = SKIN.place(3000, along(1500))[0]
        tube(mesh, "door_handrail", [(x - 60, 2820, 1500), (x - 14, 2850, 1560), (x - 14, 3120, 1740), (x - 50, 3200, 1740)], 13, 6, 3)
        mesh.box("galvanised", (x - 80, x - 30), (3080, 3240), (1600, 1625))
    if level == 0 and not detail_shapes.is_lean:
        groove(mesh, SKIN, list(door.exterior.coords), 12)
        groove(mesh, SKIN, list(area(2745, 3290, 1265, 3130, 20).exterior.coords), 6)
        sheet(mesh, SKIN, "kick_plate", area(2750, 3285, 1270, 1430), depth=-1)
        groove(mesh, SKIN, [(NOSE_END_AT(600) + 4, along(600)), (NOSE_END_AT(2900) + 4, along(2900))], 6)
        groove(mesh, SKIN, [(2490, along(600)), (2490, along(3100))], 5)
        heads(mesh, SKIN, [(2447, along(z)) for z in (1150, 1350, 1560, 1850, 2150, 2450, 2750, 3000)], 9, "bare_steel")
        SKIN.stud(mesh, "galvanised", 2460, along(1100), [(0, 95), (6, 95), (10, 60), (34, 52), (40, 24), (34, 20)], 20)
        raised(mesh, SKIN, "body_silver", area(2560, 3600, 3290, 3330), 14)
        sheet(mesh, SKIN, "warning_yellow", area(3870, 3930, 1010, 1060), depth=-0.8)
        for s, text in ((3700, "13"), (4000, "17")):
            Board(mesh, lambda a, b, depth: SKIN.place(a, b, depth), "number_white").text(s, along(960), 24, text, lift=1)
    return mesh


def NOSE_END_AT(z):
    return interpolate(NOSE_END, z)


NUMBER = "442Cm"


def numbers(mesh):
    """Texts are not mirrored: added to both halves once they are together."""
    for side in SIDES:

        def place(a, b, depth, side=side):
            x, s, z = nose_point(1590 + a if side > 0 else 1950 - a, b, depth)
            return side * x, s, z

        Board(mesh, place, "number_white").text(0, 2385, 105, NUMBER, lift=2)

    def bonnet(a, b, depth):
        x, s, z = nose_point(nose_u(abs(a), b), b, depth + MASK_DEPTH)
        return math.copysign(x, a), s, z

    Board(mesh, bonnet, "number_white").text(-660, 2212, 105, NUMBER, lift=2)


def nose(level):
    half = half_nose(level).add(nose_side(level)).add(roof.nose_roof(level))
    mesh = FacetMesh().add(half).add(half.mirrored())
    if level == 0:
        coupler_and_gear(mesh)
        if not detail_shapes.is_lean:
            numbers(mesh)
    elif level == 1:
        mesh.box("coupler_steel", (-290, 290), (COUPLER_BACK + 20, COUPLER_BACK + 300), (830, 1400), without=("rear",))
    return mesh


COUPLER_BACK = 240


def coupler_and_gear(whole):
    """Automatic coupler, from that of the Z 27500, with fewer hoses. Drawn in, as on the photos of a train that runs alone."""
    from ..z27500 import coupler

    mesh = FacetMesh()
    coupler.faceplate(mesh)
    coupler.electric_head(mesh)
    # Bottom of the cup, which is drawn open.
    facing(mesh, "hollow_dark", coupler.ellipse(coupler.CUP, 62, coupler.AXIS, 116, 116, 14), (0, -1, 0))
    rod(mesh, "coupler_steel", (0, 200, coupler.AXIS), (0, 1255, coupler.AXIS), 122, 14)
    chamfered_box(mesh, "coupler_steel", (-210, 210), (700, 800), (820, 870), 8)
    for side in SIDES:
        tube(mesh, "gear_hose", [(side * 250, 300, 1290), (side * 350, 450, 1310), (side * 420, 560, 1050), (side * 380, 800, 620), (side * 330, 1040, 700), (side * 300, 1250, 950)], 30, 7, 3)
        tube(mesh, "gear_hose", [(side * 120, 160, 840), (side * 170, 260, 620), (side * 120, 600, 520), (side * 60, 950, 620), (side * 40, 1250, 900)], 24, 6, 3)
        rod(mesh, "gear_grey", (side * 560, 700, 560), (side * 560, 1250, 1250), 28, 6)
    tube(mesh, "marking_white", [(-60, 40, 830), (-170, 60, 760), (-300, 90, 640)], 14, 6, 2)
    whole.add(mesh.moved(y=COUPLER_BACK))


def glass(level):
    """Windscreen, lamp glasses and windows of the cab doors."""
    half = FacetMesh()
    rows, columns = halves(level)
    sheet(half, FACE, "glass", windscreen(), depth=MASK_DEPTH + 8, rows=rows, columns=columns)
    sheet(half, SKIN, "glass", area(*DOOR_GLASS, 50), depth=12)
    if level == 0:
        sheet(half, FACE, "lamp_cover_glass", front(LAMP), depth=6, rows=rows, columns=columns)
    return half.add(half.mirrored())


def lenses(level):
    """Headlights and tail lights share the round lamp of each side. The engine lights one material or the other."""
    mesh = FacetMesh()
    if level == 2:
        half, u = FacetMesh(), nose_u(985, 1950)
        sheet(half, FACE, "headlight", Polygon([(u - 70, 1890), (u + 70, 1890), (u + 70, 2010), (u - 70, 2010)]), depth=-5, rows=(), columns=())
        return half.add(half.mirrored())
    half = FacetMesh()
    x, s, z = nose_point(nose_u(985, 1950), 1950, 105)
    sides = finely(14, 20)
    spindle(half, "tail_light", (x, s + 60, z), (x, s - 60, z), [(0, 46), (14, 44), (20, 32), (22, 0)], sides)
    for index in range(8):
        angle = math.tau * (index + 0.5) / 8
        a, b = 62 * math.cos(angle), 62 * math.sin(angle)
        spindle(half, "headlight", (x + a, s + 70, z + b), (x + a, s - 60, z + b), [(0, 14), (22, 13), (28, 8), (29, 0)], 8)
    px, ps, pz = nose_point(nose_u(350, 3884), 3884, 30)
    mesh.add(half).add(half.mirrored())
    for cx, cs, cz, radius in ((0, *nose_point(0, 3952, 30)[1:], 128), (px, ps, pz, 76), (-px, ps, pz, 76)):
        normal = (0, -0.84, 0.54)
        spindle(mesh, "headlight" if cx == 0 else "lamp_lens", (cx, cs - 30 * normal[1], cz - 30 * normal[2]), (cx, cs + normal[1] * 40, cz + normal[2] * 40), [(0, radius), (22, radius), (34, radius * 0.7), (38, 0)], 18)
    return mesh


WIPER_HEIGHT = 2290
# Turns around the axis that stands on the glass at its foot: see vehicle.ron.
WIPER_PARKED, WIPER_SWEEP = 36, 72
WIPER_AXIS = (0, -0.885, 0.465)


def wiper_frame(x, z, depth=MASK_DEPTH):
    """(distance across, distance up along the glass, height over it) of a place of the glass, from the foot of the wiper."""
    foot = nose_point(0, WIPER_HEIGHT, MASK_DEPTH)
    px, s, height = nose_point(nose_u(abs(x), z), z, depth)
    dy, dz = s - foot[1], height - foot[2]
    return math.copysign(px, x), dy * 0.465 + dz * 0.885, -dy * 0.885 + dz * 0.465


def highest_glass(radius):
    """Largest height of the glass on the circle that a point of the blade draws."""
    found = []
    for x in range(0, 900, 60):
        for z in range(2372, 3705, 40):
            a, b, height = wiper_frame(x, z)
            if abs(math.hypot(a, b) - radius) < 30:
                found.append(height)
    return max(found, default=0)


def wiper_point(radius, angle, lift):
    """A place of the parked wiper, `angle` in degrees from upright towards the right of the train."""
    turn = math.radians(angle)
    a, b, c = -radius * math.sin(turn), radius * math.cos(turn), highest_glass(radius) + lift
    return a, b * 0.465 - c * 0.885, b * 0.885 + c * 0.465


def wiper(level):
    """Around its axis, parked: the arm leans to the right of the train, as on the photos. The glass is curved and the real blade
    bends: this one keeps clear of the most curved part that it meets."""
    mesh = FacetMesh()
    axis = lambda along: tuple(value * along for value in WIPER_AXIS)
    spindle(mesh, "wiper_arm", axis(-40), axis(70), [(0, 42), (70, 40), (100, 26), (110, 10)], 12)
    joint = wiper_point(760, WIPER_PARKED, 52)
    tube(mesh, "wiper_arm", [axis(48), wiper_point(260, WIPER_PARKED - 2, 56), wiper_point(520, WIPER_PARKED - 1, 60), joint], 13, 6, 2)
    tube(mesh, "wiper_arm", [(-42, axis(40)[1], axis(40)[2]), wiper_point(260, WIPER_PARKED + 8, 46), wiper_point(520, WIPER_PARKED + 4, 52), joint], 8, 5, 2)
    blade = wiper_blade()
    for a, b in zip(blade, blade[1:]):
        rod(mesh, "rubber", a, b, 10, 5)
    rod(mesh, "wiper_arm", joint, blade[len(blade) // 2], 9, 5)
    return mesh


def wiper_blade():
    return [wiper_point(radius, angle, 12) for radius, angle in ((420, 46), (580, 40), (760, 36), (940, 33), (1100, 31))]
