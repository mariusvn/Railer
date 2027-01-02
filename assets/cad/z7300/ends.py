"""Both ends of a car: buffers, automatic coupler, steps and plough below the nose; gangway, hoses and hooks at the other one."""

from shapely.geometry import Polygon

from ..bb26000.bent_tube import bent_tube
from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, loft, rod, rounded_outline, spindle, tube
from .dimensions import *

FRAME, CASTING, SHADOW, GREY, STEEL = "z2_gear", "z2_coupler", "z2_shadow", "z2_wall_grey", "z2_steel"
BEAM = place(640)
FACE = place(0)


def buffer(mesh, way, level):
    """Rectangular head with round corners, off the middle of its stem."""
    x0, x1 = across(way, 634, 1354)
    z0, z1 = 882, 1216
    if level == 2:
        mesh.box("buffer_dark", (x0, x1), (FACE, FACE + 60), (z0, z1))
        return
    outline = rounded_outline(x0, x1, z0, z1, 42, finely(2, 5))
    middle = ((x0 + x1) / 2, (z0 + z1) / 2)
    inner = [(middle[0] + (a - middle[0]) * 0.9, middle[1] + (b - middle[1]) * 0.86) for a, b in outline]
    rings = [[(a, y, b) for a, b in points] for y, points in ((FACE + 52, outline), (FACE + 14, outline), (FACE, inner))]
    loft(mesh, "buffer_dark", [ring[::-1] for ring in rings])
    spindle(mesh, CASTING, (way * 880, BEAM, 1050), (way * 880, FACE + 52, 1050), [(0, 172), (26, 172), (30, 128), (330, 128), (334, 142), (372, 142), (376, 104), (588, 100)], finely(10, 24))
    if level:
        return
    for a in (-1, 1):
        # Ribs behind the head.
        mesh.prism(CASTING, "z", [(way * 880 + a * 90, FACE + 52), (way * 880 + a * 240, FACE + 52), (way * 880 + a * 90, FACE + 190)], (1020, 1080))
    if not detail_shapes.is_lean:
        spot = [(middle[0] + 210 * math.cos(t) * (1 + 0.06 * math.sin(5 * t)), FACE - 1, middle[1] + 96 * math.sin(t) * (1 + 0.08 * math.cos(3 * t))) for t in (math.tau * k / 28 for k in range(28))]
        mesh.polygon("buffer_grease", spot)


def coupler(mesh, level):
    """Automatic coupler: its square head with a cone and a cup, and the electrical box under its lid above it."""
    y, z = place(-COUPLER), 962
    if level == 2:
        mesh.box(CASTING, (-250, 250), (y, y + 420), (800, 1230))
        return
    spindle(mesh, CASTING, (0, BEAM + 60, z), (0, y + 190, z), [(0, 120), (300, 110), (560, 130)], finely(10, 20))
    chamfered_box(mesh, CASTING, (-252, 252), (y + 26, y + 220), (800, 1092), 14)
    face = front_face(y + 26)
    face.plate(mesh, CASTING, rounded(line(-236, 236, 816, 1076), 30, 2), 26)
    plane = front_face(y)
    # Seen from the front: the cone on the left, the cup on the right.
    cone, cup = (-112, 962), (104, 962)
    spindle(mesh, CASTING, (cone[0], y + 4, cone[1]), (cone[0], y - 92, cone[1]), [(0, 92), (16, 90), (72, 44), (92, 34), (96, 20)], finely(10, 24))
    plane.plate(mesh, CASTING, disc(*cup, 104, finely(3, 8)).difference(disc(*cup, 84, finely(3, 8))), 10)
    plane.sheet(mesh, SHADOW, disc(*cup, 84, finely(3, 8)), depth=-2)
    if level:
        mesh.box("z2_roof_grey", (-270, 270), (y + 20, y + 260), (1112, 1230))
        return
    rod(mesh, CASTING, (cup[0], y - 4, cup[1] - 78), (cup[0], y - 4, cup[1] + 78), 13, 6)
    chamfered_box(mesh, "z2_roof_grey", (-268, 268), (y - 14, y + 250), (1116, 1232), 22)
    loft(mesh, "z2_roof_grey", [[(x, y + 10, 1210), (x, y + 60, 1252), (x, y + 200, 1252), (x, y + 250, 1210)] for x in (-262, 262)])
    for x in (-268, 268):
        spindle(mesh, CASTING, (x - 22, y + 20, 1172), (x + 22, y + 20, 1172), [(0, 46), (44, 46)], 10)
    # Release handle, hanging to the left of the train.
    tube(mesh, STEEL, [(40, y + 60, 812), (60, y + 20, 776), (150, y - 30, 700), (176, y - 34, 660)], 15, 7, 3)
    for side in SIDES:
        x = side * 300
        tube(mesh, "hose_rubber", [(side * 210, y + 130, 1196), (x, y + 130, 1206), (x + side * 24, y + 150, 1120), (x + side * 20, y + 190, 900), (x - side * 10, y + 260, 720), (x + side * 40, y + 420, 690), (x + side * 60, BEAM, 840)], 24, 8, 4)
        tube(mesh, "hose_rubber", [(side * 130, y + 200, 830), (side * 160, y + 230, 690), (side * 260, y + 360, 610), (side * 400, y + 560, 720), (side * 420, BEAM, 880)], 21, 7, 4)
    if not detail_shapes.is_lean:
        bolts(mesh, CASTING, [(x, y, b) for x in (-214, 214) for b in (840, 1052)] + [(0, y, 850), (0, y, 1060)], (0, -1, 0), 34, 14)


def plough(mesh, level):
    """Bent sheet in front of the wheels, on two brackets."""
    points = [(-1100, 335, 560), (-250, 120, 560), (250, 120, 560), (1100, 335, 560)]
    low = [(-845, 345, 262), (-250, 128, 262), (250, 128, 262), (845, 345, 262)]
    for a, b, c, d in zip(points, points[1:], low, low[1:]):
        quad = [(a[0], place(a[1]), a[2]), (b[0], place(b[1]), b[2]), (d[0], place(d[1] - 30), d[2]), (c[0], place(c[1] - 30), c[2])]
        facing(mesh, FRAME, quad, (0, -1, 0))
        facing(mesh, FRAME, [(x, y + 45, z) for x, y, z in quad], (0, 1, 0))
        facing(mesh, FRAME, [quad[3], quad[2], (quad[2][0], quad[2][1] + 45, quad[2][2]), (quad[3][0], quad[3][1] + 45, quad[3][2])], (0, 0, -1))
        facing(mesh, FRAME, [quad[0], quad[1], (b[0], quad[1][1] + 45, b[2]), (a[0], quad[0][1] + 45, a[2])], (0, 0, 1))
        # Folded edge at the top.
        facing(mesh, FRAME, [quad[0], quad[1], (b[0], place(b[1] - 46), b[2] + 12), (a[0], place(a[1] - 46), a[2] + 12)], (0, -0.3, 1))
        facing(mesh, FRAME, [quad[0], quad[1], (b[0], place(b[1] - 46), b[2] + 11), (a[0], place(a[1] - 46), a[2] + 11)], (0, 0.3, -1))
    for way in SIDES:
        (x0, s0, z0), (x1, s1, z1) = points[3], low[3]
        facing(mesh, FRAME, [(way * x0, place(s0), z0), (way * x1, place(s1 - 30), z1), (way * x1, place(s1 + 15), z1), (way * x0, place(s0 + 45), z0)], (way, 0, 0))
    if level == 2:
        return
    for way in SIDES:
        for x in (560, 800):
            outline = [(place(250), 545), (place(330), 545), (place(660), 760), (place(660), 900), (place(430), 900), (place(250), 620)]
            mesh.prism(FRAME, "x", outline, across(way, x, x + 14))
        mesh.box(FRAME, across(way, 560, 814), (place(270), place(620)), (690, 702))


def steps(mesh, way, level):
    """Ladder of the shunter behind the buffer: two treads between bent bars, and the grab iron."""
    if level == 2:
        return
    x0, x1 = way * 1130, way * 1392
    y0, y1 = place(300), place(560)
    for x in (x0, x1) if level == 0 else (x1,):
        bent_tube(mesh, FRAME, [(x, y1, 900), (x, y0, 900), (x, y0, 515), (x, y1, 515), (x, y1, 900)], 15, 40, 6)
    for z in (515, 845):
        mesh.box("step_zinc", sorted((x0, x1)), (y0, y1), (z - 8, z + 8))
        if level == 0 and not detail_shapes.is_lean:
            for k in range(8):
                mesh.box("step_zinc", sorted((x0 + way * 14, x1 - way * 14)), (y0 + 14 + 31 * k, y0 + 24 + 31 * k), (z + 8, z + 14), without=("bottom",))
    for x in (x0, x1) if level == 0 else ():
        rod(mesh, FRAME, (x, y1 - 10, 860), (way * 1250, BEAM + 30, 960), 16, 5)


def beam(mesh, level):
    """End beam behind the couplers, and what fills the hollow of the apron."""
    mesh.box(FRAME, (-1320, 1320), (BEAM, BEAM + 260), (820, 1180))
    facing(mesh, SHADOW, [(-1300, BEAM - 160, 1180), (1300, BEAM - 160, 1180), (1300, BEAM - 160, 1560), (-1300, BEAM - 160, 1560)], (0, -1, 0))
    if level:
        return
    mesh.box(GREY, (-640, 640), (BEAM - 150, BEAM - 110), (1210, 1385))
    for way in SIDES:
        chamfered_box(mesh, CASTING, (way * 880 - 210, way * 880 + 210), (BEAM - 26, BEAM), (868, 1180), 5)
        chamfered_box(mesh, GREY, across(way, 420, 600), (BEAM - 120, BEAM), (930, 1190), 6)
        # Cock of the main pipe, and its elbow.
        spindle(mesh, CASTING, (way * 480, BEAM, 870), (way * 480, BEAM - 150, 870), [(0, 30), (40, 30), (44, 44), (96, 44), (100, 26), (150, 26)], 8)
    if not detail_shapes.is_lean:
        bolts(mesh, STEEL, [(way * 880 + a, BEAM - 26, 1024 + b) for way in SIDES for a in (-175, 175) for b in (-120, 120)], (0, -1, 0), 36, 16)


def front_gear(level):
    mesh = FacetMesh()
    beam(mesh, level)
    coupler(mesh, level)
    plough(mesh, level)
    for way in SIDES:
        buffer(mesh, way, level)
        steps(mesh, way, level)
    return mesh


# Inner end.
GANGWAY = (620, 1210, 3330)
LAST = place(BODY_END)


def end_shape(shrink=0):
    half = [(1362 - shrink, 800), (1364 - shrink, 2600), (1322 - shrink, WALL_TOP), *((x - 60 - shrink, z - shrink) for x, z in ROOF[1:-1]), (0, ROOF[-1][1] - shrink)]
    return Polygon(half + [(-x, z) for x, z in half[::-1] if x]).buffer(0)


def gangway(level):
    """Inner end wall, its rounded roof edge, half of the bellows, and the hoses between both cars."""
    mesh, face = FacetMesh(), rear_face(LAST)
    half, low, high = GANGWAY
    passage = line(-half, half, low, high)
    face.sheet(mesh, GREY, end_shape(), [passage] if level < 2 else [])
    # Edge between the end and the roof.
    for way in SIDES:
        rows = [(1382, WALL_TOP)] + [point for point in ROOF[1:]]
        for (x0, z0), (x1, z1) in zip(rows, rows[1:]):
            a = [(way * x0, LAST - 60, z0), (way * x1, LAST - 60, z1), (way * (x1 - 60 if x1 else 0), LAST, z1), (way * (x0 - 60), LAST, z0)]
            facing(mesh, GREY, a, (way * 0.6, 0.5, 1))
    if level == 2:
        mesh.box("z2_bellows", (-half - 90, half + 90), (LAST, place(CAR_END) - 4), (low - 90, high + 90), without=("front",))
        return mesh
    # Folds of the bellows, open in the middle.
    outline = lambda grow: rounded_outline(-half - grow, half + grow, low - grow * 0.6, high + grow, 90 + grow * 0.5, 2 if level else 3)
    folds = [(0, 110), (40, 62), (84, 124), (128, 62), (170, 124), (206, 70), (226, 110)]
    rings = [[(x, LAST + y, z) for x, z in outline(grow)] for y, grow in folds]
    for paint, a, b in [("z2_bellows", a, b) for a, b in zip(rings, rings[1:])]:
        for k in range(len(a)):
            j = (k + 1) % len(a)
            mesh.patch(paint, [a[k], b[k], b[j], a[j]])
            inner = [tuple(c * 0.9 if axis == 0 else c if axis == 1 else 2270 + (c - 2270) * 0.95 for axis, c in enumerate(p)) for p in (a[k], a[j], b[j], b[k])]
            mesh.patch("z2_bellows", inner)
    last, inside = rings[-1], [(x * 0.9, y, 2270 + (z - 2270) * 0.95) for x, y, z in rings[-1]]
    for k in range(len(last)):
        j = (k + 1) % len(last)
        mesh.patch(STEEL, [last[j], last[k], inside[k], inside[j]])
    if level:
        return mesh
    # Hoses that hang to the middle of the gap: the other car has their other half.
    middle = place(CAR_END)
    for way in SIDES:
        for x, top, sag, radius in ((820, 3480, 3120, 24), (900, 2470, 2150, 26), (930, 1620, 1180, 30), (870, 1010, 560, 24), (800, 1000, 470, 22)):
            x *= way
            tube(mesh, "hose_rubber", [(x, LAST - 10, top), (x, LAST + 50, top + 10), (x + way * 20, LAST + 130, (top + sag) / 2), (x + way * 20, middle - 40, sag + 26), (x + way * 20, middle + 2, sag)], radius, 7, 4)
            face.box(mesh, CASTING, (x - 40, x + 40), (top - 55, top + 50), 24)
        tube(mesh, CASTING, [(way * 1180, LAST + 40, 3200), (way * 1180, LAST + 40, 2100), (way * 1180, LAST + 40, 900)], 34, 8, 1)
        for z in (1100, 1650, 2260, 2900):
            face.box(mesh, GREY, across(way, 1135, 1225), (z - 40, z + 40), 50)
        mesh.box(FRAME, across(way, 1040, 1200), (LAST - 200, LAST + 40), (620, 900))
    mesh.box(FRAME, (-330, 330), (LAST - 260, middle - 6), (760, 1010))
    mesh.box(GREY, (-540, 540), (LAST, middle - 4), (low - 26, low + 4))
    if not detail_shapes.is_lean:
        bolts(mesh, STEEL, [face.place(x * way, z, 0) for way in SIDES for x in (760,) for z in range(1300, 3300, 160)], (0, 1, 0), 26, 9, washer=False)
    return mesh

