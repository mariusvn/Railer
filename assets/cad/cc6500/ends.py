"""What is mounted on one end, made for the front: lamps, number, steps, buffers, coupling, hoses, horns and wipers.

The other end is the same one, turned by half a turn.
"""

from ..freight_wagons.running_gear import coupling
from .cab_shell import hood_front, nonslip
from ..z27500.detail_shapes import loft
from .shell import *

FACE = -LENGTH / 2
BUFFER_HEIGHT, BUFFER_X = 1025, 875
HEADLIGHT, TAIL_LIGHT = (766, 1695, 138), (512, 1660, 98)
LAMP_FACE = 9688
NUMBER_PLATE = (-289, 289, 1534, 1722)
METAL, RUBBER, BUFFER = "gear_slate", "hose_rubber", "buffer_slate"
WIPER_PIVOT = (636, 3322)
WIPER_REACH = (-392, -446)


def circle_at(x, z, radius, count, d):
    return [(x + radius * math.cos(math.tau * k / count), -d, z + radius * math.sin(math.tau * k / count)) for k in range(count)]


def lamp_pod(mesh, side, level):
    """Fairing around the headlight and the red lamp, out of the slope of the hood."""
    (xa, za, ra), (xb, zb, rb) = HEADLIGHT, TAIL_LIGHT
    steps = finely(5, 12) if level == 0 else 2
    hull = Point(side * xa, za).buffer(ra + 13, quad_segs=steps).union(Point(side * xb, zb).buffer(rb + 15, quad_segs=steps)).convex_hull
    ring = list(shapely.geometry.polygon.orient(hull).exterior.coords)[:-1]
    foot, head = [hood_front(x, z, 4) for x, z in ring], [(x, -LAMP_FACE + 14, z) for x, z in ring]
    small = list(shapely.geometry.polygon.orient(hull.buffer(-9)).exterior.coords)[:-1]
    for k in range(len(ring)):
        j = (k + 1) % len(ring)
        mesh.patch(RED, [foot[k], foot[j], head[j], head[k]])
    if level:
        mesh.polygon(RED, head)
        return
    front_face(-LAMP_FACE).sheet(mesh, RED, Polygon(small))
    # Rounded edge between the sides and the face.
    Sheet(RED, hull).cut(Polygon(small)).build(mesh, lambda x, z: (x, -LAMP_FACE + (14 if hull.exterior.distance(Point(x, z)) < 1 else 0), z))
    for (x, z, radius), lip in ((HEADLIGHT, 30), (TAIL_LIGHT, 16)):
        count = finely(18, 44)
        rings = [circle_at(side * x, z, r, count, LAMP_FACE + d) for r, d in (((radius, -1), (radius - 2, lip), (radius - 16, lip + 4), (radius - 32, lip - 4), (radius - 34, lip - 18)) if not detail_shapes.is_lean else ((radius, -1), (radius - 2, lip), (radius - 30, lip), (radius - 34, lip - 18)))]
        for low, high in zip(rings, rings[1:]):
            for k in range(count):
                j = (k + 1) % count
                mesh.patch("rail_steel" if radius > 120 else "lamp_rim", [low[k], low[j], high[j], high[k]])
        if not detail_shapes.is_lean:
            turn = (0, 90, 180, 225, 270, 315) if radius > 120 else (90, 210, 330)
            for angle in map(math.radians, turn):
                px, pz = side * x + (radius - 14) * math.cos(angle), z + (radius - 14) * math.sin(angle)
                chamfered_box(mesh, "rail_steel", (px - 13, px + 13), (-LAMP_FACE - lip - 12, -LAMP_FACE - lip), (pz - 9, pz + 9), 2)


def lenses(level):
    """Glass of both lamps of each side: the engine lights the two finishes apart."""
    mesh = FacetMesh()
    for side in SIDES:
        for (x, z, radius), lip, paint in ((HEADLIGHT, 30, "headlight"), (TAIL_LIGHT, 16, "tail_light")):
            count = (18, 8, 6)[level]
            rings = [circle_at(side * x, z, r, count, LAMP_FACE + d) for r, d in ((radius - 33, lip - 16), (radius * 0.48, lip - 4), (radius * 0.2, lip))]
            for low, high in zip(rings, rings[1:]):
                for k in range(count):
                    j = (k + 1) % count
                    mesh.patch(paint, [low[k], low[j], high[j], high[k]])
            mesh.polygon(paint, rings[-1])
    return mesh


def front_plates(mesh, level):
    """Round plate, left without its monogram, and the number in its frame."""
    face = Face(hood_front)
    count = finely(6, 14) if level == 0 else 3
    middle = Point(0, 1934)
    flat = lambda x, z, depth=0: (x, -(HOOD_PROFILE[-1][0] + (z - HOOD_LOW) * 0.2538) - 4 + depth, z)
    plate = Face(flat)
    plate.plate(mesh, ORANGE, middle.buffer(182, quad_segs=count), 72, 46)
    if not detail_shapes.is_lean:
        for outer, inner in ((180, 166), (134, 120)):
            plate.sheet(mesh, "plate_rim", middle.buffer(outer, quad_segs=14).difference(middle.buffer(inner, quad_segs=14)), depth=-28)
    x0, x1, z0, z1 = NUMBER_PLATE
    mesh.prism(RED, "x", [(-9540, z0), (-9648, z0), (-9648, z1), (-9560, z1)], (x0, x1))
    if level:
        return
    front_face(-9648).sheet(mesh, "plate_rim", line(x0, x1, z0, z1), depth=-1)
    front_face(-9648).sheet(mesh, "marking_black", line(x0 + 20, x1 - 20, z0 + 20, z1 - 20), depth=-2.2)
    for side in SIDES:
        # Bracket of the signal lantern, and the small hook above the red band.
        x = side * 1072
        y = hood_front(x, 1680)[1]
        chamfered_box(mesh, RED, (x - 48, x + 48), (y - 96, y + 30), (1596, 1768), 10)
        chamfered_box(mesh, "cock_red", (x - 34, x + 34), (y - 142, y - 90), (1640, 1700), 8)
        face.box(mesh, RED, (side * 470 - 26, side * 470 + 26), (2078, 2100), 16)


def steps(mesh, level):
    """Flat steps above the headstock: one around each corner and a small one in the middle."""
    w = half_width
    for side in SIDES:
        corner = [(w(9215), 9215), (w(9215) + 62, 9228), (w(9500) + 66, 9560), (w(9500) - 20, 9692), (1180, 9742), (626, 9794), (626, 9560), (1180, 9470)]
        outline = [(side * x, -d) for x, d in corner]
        if level:
            points = [(x, y, 1462) for x, y in outline]
            outward(mesh, GREY, points, (0, -9500, 0))
            outward(mesh, GREY, [(x, y, 1436) for x, y, _ in points], (0, -9500, 3000))
            continue
        nonslip(mesh, outline, 1462)
        for x, d0, d1 in ((690, 9500, 9760), (1290, 9468, 9670)):
            mesh.prism(GREY, "x", [(-d0, 1456), (-d0, 1250 if x < 1000 else 1300), (-d1, 1456)], across(side, x - 4, x + 4))
    if level:
        return
    nonslip(mesh, [(-205, -9560), (-205, -9700), (205, -9700), (205, -9560)], 1456)
    for x in (-175, 175):
        mesh.prism(GREY, "x", [(-9540, 1450), (-9535, 1330), (-9680, 1450)], (x - 4, x + 4))


def buffer(mesh, side, level):
    x, z = side * BUFFER_X, BUFFER_HEIGHT
    foot = -HEADSTOCK
    if level == 2:
        mesh.box(BUFFER, (x - 300, x + 300), (FACE, FACE + 50), (z - 165, z + 165))
        return
    spindle(mesh, METAL, (x, foot, z), (x, FACE, z), [(0, 150), (330, 148), (332, 128), (560, 122)] if detail_shapes.is_lean else [(0, 178), (24, 178), (26, 150), (316, 148), (322, 140), (324, 128), (560, 122)], 22 if level == 0 else 10)
    # Inner edge straight, outer one in a half circle.
    steps_ = finely(5, 12) if level == 0 else 3
    small = [(x + side * 130 + side * 190 * math.cos(t), z + 166 * math.sin(t)) for t in (math.pi / 2 - math.pi * k / (2 * steps_) for k in range(2 * steps_ + 1))]
    inner = [(x - side * 262, z - 166), (x - side * 299, z - 130), (x - side * 299, z + 130), (x - side * 262, z + 166)]
    outline = small + inner
    if side > 0:
        outline = outline[::-1]
    middle = (x + side * 10, z)
    dome = [(middle[0] + (a - middle[0]) * 0.6, middle[1] + (b - middle[1]) * 0.6) for a, b in outline]
    rings = [[(a, y, b) for a, b in points] for y, points in ((FACE + 58, outline), (FACE + 20, outline), (FACE, dome))]
    loft(mesh, BUFFER, rings)
    if level == 0 and not detail_shapes.is_lean:
        spot = [(x + 176 * math.cos(t) * (1 + 0.1 * math.sin(4 * t + side)), FACE - 1, z + 92 * math.sin(t) * (1 + 0.12 * math.cos(3 * t))) for t in (math.tau * k / 36 for k in range(36))]
        mesh.polygon("buffer_grease", spot)


def hoses(mesh, side):
    """Bent pipe of the brake and its hose, hung on its hook; the cock is yellow on one side, red on the other."""
    beam = -HEADSTOCK
    far, near = side * 498, side * 250
    bent_tube(mesh, RED, [(far, beam + 4, 1010), (far, beam - 52, 1020), (far, beam - 64, 1288), (near, beam - 70, 1288), (near, beam - 74, 1212)], 21, 110, 10)
    spindle(mesh, "plate_rim" if side < 0 else "dirty_steel", (near, beam - 74, 1216), (near, beam - 76, 1130), [(0, 27), (60, 27), (62, 34), (86, 34)], 8)
    tube(mesh, RUBBER, [(near, beam - 76, 1136), (near + side * 4, beam - 92, 960), (near + side * 10, beam - 100, 800), (near + side * 34, beam - 84, 722), (near + side * 92, beam - 50, 740)], 25, 8, 5)
    spindle(mesh, "dirty_steel", (near + side * 84, beam - 54, 738), (near + side * 124, beam - 22, 772), [(0, 30), (20, 40), (46, 40), (52, 26)], 8)
    for z in (1000, 905):
        spindle(mesh, "dirty_steel", (far, beam - 54, z), (far, beam - 54, z - 88), [(0, 27), (20, 36), (62, 36), (88, 25)], 8)
    rod(mesh, "hook_yellow" if side < 0 else "cock_red", (far + side * 24, beam - 66, 1006), (far + side * 44, beam - 74, 1110), 10, 6)
    tube(mesh, RUBBER, [(far, beam - 54, 820), (far - side * 4, beam - 46, 720), (far + side * 10, beam + 30, 660)], 20, 7, 3)


def jumper(mesh):
    """High-voltage cable for the heating of the train, in its dummy socket, on the left."""
    x, y = 1118, -9560
    chamfered_box(mesh, METAL, (x - 46, x + 46), (y - 62, y + 90), (1262, 1446), 8)
    spindle(mesh, GREY, (x, y - 10, 1280), (x, y - 10, 1130), [(0, 46), (90, 46), (92, 56), (150, 56)], 10)
    chamfered_box(mesh, "cock_red", (x - 62, x + 62), (y - 46, y + 20), (1110, 1146), 6)
    path = [(x, y - 10, 1130), (x + 6, y - 14, 960), (x + 20, y - 24, 760), (x - 20, y - 30, 590), (x - 130, y - 24, 520), (x - 240, y - 6, 590), (x - 290, y + 40, 740), (x - 296, y + 110, 850)]
    tube(mesh, RUBBER, path, 23, 8, 5)
    chamfered_box(mesh, METAL, (x - 350, x - 240), (-HEADSTOCK - 30, -HEADSTOCK + 110), (690, 850), 8)


def hook_plate(mesh):
    """Eight-sided plate of the draw gear, with the two dark slots beside the hook."""
    face = front_face(-HEADSTOCK)
    outline = [(-180, 940), (-180, 1076), (-110, 1142), (110, 1142), (180, 1076), (180, 940), (110, 872), (-110, 872)]
    slots = [line(-136, -40, 1010, 1072), line(40, 136, 1010, 1072)]
    face.plate(mesh, RED, Polygon(outline).difference(slots[0]).difference(slots[1]), 16)
    for slot in slots:
        face.sheet(mesh, SHADOW, slot, depth=-2)
    bolts(mesh, "dirty_steel", [(x, -HEADSTOCK - 16, z) for x in (-146, 146) for z in (916, 1100)], (0, -1, 0), 44, 20)


def guard_irons(mesh, side):
    """Brackets that hang below the headstock."""
    x = side * 1120
    mesh.prism(METAL, "x", [(-9330, 850), (-9180, 850), (-9200, 560), (-9250, 470), (-9300, 560)], across(side, 1112, 1128))
    spindle(mesh, METAL, (x - side * 200, -9430, 750), (x - side * 200, -9250, 750), [(0, 62), (20, 74), (150, 74), (180, 50)], 10)
    tube(mesh, METAL, [(x - side * 190, -9260, 750), (x - side * 150, -9080, 770), (x + side * 40, -8900, 810), (x + side * 60, -8740, 700), (x + side * 50, -8560, 690)], 17, 7, 4)


def hood_rail(mesh, level):
    """Handrail on the hood, below the windscreens, in the same open V."""
    at = lambda x, z, back=0: (x, -(9098 - HOOD_V * abs(x)) + back, z)
    for side in SIDES:
        points = [at(-side * 5, 2652), at(side * 1000, 2652), at(side * 1075, 2640, 40), at(side * 1092, 2570, 70)]
        bent_tube(mesh, GREY, points, 14, 60, 8)
        for x in (290, 890) if level == 0 else ():
            rod(mesh, GREY, at(side * x, 2652), at(side * x, 2560), 11, 7)


def horns(mesh, level):
    """Two trumpets on their bracket, the long one on the right."""
    foot = roof_height(0, -8650)
    chamfered_box(mesh, METAL, (-150, 140), (-8700, -8664), (foot - 4, 3872), 6)
    sides = 16
    for x, start, mouth, radius in ((-78, -8690, -9066, 78), (70, -8690, -8900, 66)):
        length = start - mouth
        profile = [(0, 34), (40, 40), (70, 24), (length * 0.6, 24), (length * 0.82, 36), (length * 0.94, 56), (length, radius), (length - 4, radius - 7), (length * 0.9, 34), (length * 0.7, 14)]
        if level:
            profile = [(0, 30), (length * 0.7, 26), (length, radius)]
        spindle(mesh, "horn_black", (x, start, 3826), (x, mouth, 3826), profile, sides if level == 0 else 8)


def roof_details(mesh, level):
    """Lifting eyes, plates of the wipers and the sockets of the visor."""
    place = lambda x, z, depth=0: (x, -(VISOR_FRONT + VISOR_LEAN * (z - LIP_TOP) - CAB_V * abs(x)) + depth, z)
    visor = Face(place)
    for side in SIDES:
        for x, d in ((1150, 8820), (1180, 7440)):
            z = roof_height(x, d)
            count = finely(7, 16)
            path = [(side * x, -d + 26 * math.cos(math.pi * (1.25 - 1.5 * k / count)), z + 34 + 30 * math.sin(math.pi * (1.25 - 1.5 * k / count))) for k in range(count + 1)]
            detail_shapes.swept(mesh, METAL, path, [8] * len(path), 5)
        if level:
            continue
        visor.box(mesh, BUFFER, (side * 590 - 122, side * 590 + 122), (3290, 3354), 24)
        x = side * 366
        visor.box(mesh, GREY, (x - 62, x + 62), (3304, 3424), 52)
        y = place(x, 3364)[1]
        spindle(mesh, METAL, (x, y - 40, 3350), (x, y - 92, 3342), [(0, 34), (30, 34), (34, 42), (52, 40)], 10)
        if not detail_shapes.is_lean:
            ring = [(x + 92 * math.cos(t), y - 74, 3408 + 30 * math.sin(t)) for t in (math.pi * (1.1 - 1.2 * k / 16) for k in range(17))]
            detail_shapes.swept(mesh, GREY, ring, [6] * len(ring), 6)
    if level == 0:
        # Flat cover of the cab, and its aerial base.
        mesh.box(ROOF, (-470, -270), (-8450, -8080), (roof_height(370, 8265) - 6, roof_height(370, 8265) + 34), without=("bottom",))


def wiper(level, side):
    """Arm and blade, hung from its axis, lying on the windscreen towards the middle."""
    mesh = FacetMesh()
    slope = lambda a, b, out=0: (side * a, CAB_V * a - WINDSCREEN_LEAN * b - out - 18, b)
    reach = WIPER_REACH
    spindle(mesh, "horn_black", (0, 24, 4), (0, -28, -6), [(0, 20), (34, 20), (40, 12), (52, 12)], 8)
    foot, middle = slope(0, 0, 8), slope(reach[0] * 0.55, reach[1] * 0.55, 10)
    rod(mesh, "horn_black", foot, middle, 7, 5)
    first, last = slope(reach[0] * 0.42, reach[1] * 0.42, -2), slope(reach[0] * 1.02, reach[1] * 1.02, -2)
    rod(mesh, "hose_rubber", first, last, 9, 5)
    return mesh


def end_gear(level):
    mesh = FacetMesh()
    for side in SIDES:
        lamp_pod(mesh, side, level)
        buffer(mesh, side, level)
        if level == 0:
            hoses(mesh, side)
            guard_irons(mesh, side)
    front_plates(mesh, level)
    if level < 2:
        steps(mesh, level)
        horns(mesh, level)
        roof_details(mesh, level)
        hood_rail(mesh, level)
        hook = FacetMesh()
        coupling(hook, FACE, level)
        mesh.add(hook)
    if level == 0:
        hook_plate(mesh)
        jumper(mesh)
    return mesh
