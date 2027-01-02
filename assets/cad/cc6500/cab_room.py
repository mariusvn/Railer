"""Around the desk: linings, windows, blinds, ceiling, floor, pedals, pipes, doors, rear wall, seats, and the machine room."""

from shapely.geometry import Polygon

from ..bb63500.surfaces import Face, facing, line, opening, rear_face, rounded, top_face
from ..bb26000.sheets import Sheet
from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import body
from ..z27500.detail_shapes import chamfered_box, rod, spindle, tube
from . import cab_shell
from .cab_frame import *
from .dimensions import DOOR, DOOR_WINDOW, GLASS_MARGIN, WINDSCREEN

OLIVE, HOLES, CEILING_PAINT, CUPBOARD, RUBBER, STEEL, PIPE, SHADOW = "lining_olive", "lining_holes", "ceiling_olive", "cupboard_olive", "window_rubber", "polished_steel", "pipe_olive", "deep_shadow"
COVE_X = 1150
DOOR_IN = (-DOOR[1] + 8, -DOOR[0] - 8)


def side_lining(side):
    """Inner side of a side wall, as (y, z). Depth goes outwards."""
    return Face(lambda y, z, depth=0: (side * (half_width(y) - LINING + depth), y, z), side > 0)


def front_face():
    return Face(front_lining, True)


def windscreens():
    return [Polygon([(side * x, min(z, SOFFIT - 4)) for x, z in WINDSCREEN]).buffer(-GLASS_MARGIN, join_style="mitre") for side in SIDES]


def walls(mesh, level):
    window = rounded(line(-DOOR_WINDOW[1], -DOOR_WINDOW[0], DOOR_WINDOW[2], DOOR_WINDOW[3]), 62, 5 if level == 0 else 2)
    for side in SIDES:
        face = side_lining(side)
        head, sill = post_edges(SOFFIT)[0][1], post_edges(SILL)[0][1]
        # The lining ends on the post, which leans with the windscreen; below the sill it goes on to the front.
        outline = [(REAR_WALL, FLOOR), (REAR_WALL, SOFFIT), (head, SOFFIT), (sill, SILL), (DESK_BACK, SILL), (DESK_BACK, FLOOR)]
        face.sheet(mesh, OLIVE, outline, [window])
        opening(mesh, face, RUBBER, window, LINING - 22)
        # Panel with its holes, from the door to the post.
        edge = lambda z: (sill if z < SILL else post_edges(z)[0][1]) + 26
        panel = [(DOOR_IN[0] - 62, FLOOR + 90), (DOOR_IN[0] - 62, 3226), (edge(3226), 3226), (edge(SILL), SILL), (edge(SILL), FLOOR + 90)]
        face.plate(mesh, HOLES, panel[::-1], 5)
        post(mesh, side, level)
        if level:
            continue
        door(mesh, face, side, window)
        face.box(mesh, OLIVE, (edge(3226), REAR_WALL - 40), (3240, 3260), 12)
    face = front_face()
    sheet = Sheet(OLIVE, line(-1196, 1196, 2600, 3440))
    panes = windscreens()
    sheet.cut(*panes)
    sheet.build(mesh, front_lining, (), (0,), reverse=True)
    for pane in panes:
        opening(mesh, face, RUBBER, pane, LINING - 12)
        if level == 0:
            bead(mesh, pane)
    # Sill above the desk, and the wall behind it.
    x = half_width(DESK_BACK) - LINING
    facing(mesh, OLIVE, [(-x, DESK_BACK, SILL), (x, DESK_BACK, SILL), *[front_lining(a, SILL) for a in (1196, 0, -1196)]], (0, 0, 1))
    rear_face(DESK_BACK).sheet(mesh, OLIVE, line(-x, x, FLOOR, SILL))


def bead(mesh, pane):
    """Thick rubber joint around a windscreen, on the lining."""
    rings = []
    for grown, out in ((0, 0), (4, 14), (20, 20), (36, 14), (42, 0)):
        ring = shape_ring(pane.buffer(grown, join_style="mitre"))
        rings.append([front_lining(x, z, -out) for x, z in ring])
    for low, high in zip(rings, rings[1:]):
        for k in range(len(low)):
            j = (k + 1) % len(low)
            mesh.patch(RUBBER, [low[k], low[j], high[j], high[k]])


def shape_ring(shape):
    import shapely

    return list(shapely.geometry.polygon.orient(shape).exterior.coords)[:-1]


def post(mesh, side, level):
    """Flat lining between the side and the windscreen, with its cover strip."""
    heights = (SILL, SOFFIT) if level else (SILL, 2930, SOFFIT)
    for low, high in zip(heights, heights[1:]):
        (a, b), (c, d) = post_edges(low), post_edges(high)
        points = [(side * p[0], *p[1:]) for p in (a, b, d, c)]
        facing(mesh, OLIVE, points, (-side, 1, 0))
    (a, b), (c, d) = post_edges(SILL), post_edges(SOFFIT)
    # Corner of the sill, between the side and the foot of the post.
    facing(mesh, OLIVE, [(side * a[0], *a[1:]), (side * b[0], *b[1:]), (side * (half_width(DESK_BACK) - LINING), DESK_BACK, SILL)], (0, 0, 1))
    # Header between the post and the cove, above the soffit.
    top = front_lining(1196, 3440)
    facing(mesh, OLIVE, [(side * d[0], *d[1:]), (side * c[0], *c[1:]), (side * COVE_X, c[1] - 40, CEILING), (side * top[0], *top[1:])], (-side, 1, -0.3))
    if level:
        return
    rod(mesh, OLIVE, *((side * (x - 4), y + 8, z) for x, y, z in (a, c)), 9, 12)


def door(mesh, face, side, window):
    """Inside of a side door: its leaf, the rubber of its window, its lock, its handle and its frame."""
    y0, y1 = DOOR_IN
    low, high = FLOOR + 34, 3214
    leaf = rounded(line(y0, y1, low, high), 84, 5)
    face.plate(mesh, CUPBOARD, leaf.difference(window.buffer(4)), 16)
    face.plate(mesh, RUBBER, window.buffer(22).difference(window), 24)
    # Frame, in one raised strip.
    face.plate(mesh, OLIVE, rounded(line(y0 - 54, y1 + 46, low - 30, high + 32), 110, 5).difference(leaf.buffer(7)), 30)
    # Bar across the glass and its two pulls.
    middle = (y0 + y1) / 2
    face.box(mesh, STEEL, (middle - 5, middle + 5), (DOOR_WINDOW[2] + 4, DOOR_WINDOW[3] - 4), 3, 14)
    face.box(mesh, OLIVE, (y1 - 76, y1 - 18), (1960, 2210), 50)
    handle = lambda y, z, out: face.place(y, z, -out)
    spindle(mesh, STEEL, handle(y1 - 47, 2090, 48), handle(y1 - 47, 2090, 86), [(0, 17), (10, 17), (12, 11), (38, 11)], 20)
    tube(mesh, STEEL, [handle(y1 - 47, 2090, 80), handle(y1 - 70, 2086, 88), handle(y1 - 120, 2050, 90), handle(y1 - 160, 1990, 88), handle(y1 - 168, 1966, 86)], 9, 12, 4)
    for z in (1800, 2440, 3000):
        spindle(mesh, CUPBOARD, handle(y0 + 2, z - 46, 30), handle(y0 + 2, z + 46, 30), [(0, 11), (92, 11)], 20)
    # Grab rail beside the door, on the perforated panel.
    bar = [handle(y0 - 96, 1830, 6), handle(y0 - 96, 1846, 60), handle(y0 - 96, 2420, 60), handle(y0 - 96, 2436, 6)]
    tube(mesh, STEEL, bar, 12, 12, 2)


def blinds(mesh, level):
    """Rolled blind over each windscreen, with the bent wires that hold it, and the motor of the wiper above."""
    for side in SIDES:
        a, b = front_lining(side * 132, 3282, -58), front_lining(side * 1182, 3282, -58)
        spindle(mesh, "blind_dark", a, b, [(0, 34), (math.dist(a, b), 34)], 18 if level == 0 else 6)
        if level:
            continue
        chamfered = [(x, y + 2, z - 44) for x, y, z in (a, b)]
        rod(mesh, STEEL, *chamfered, 8, 12)
        for x in (150, 1168):
            top = front_lining(side * x, 3270, -84)
            tube(mesh, STEEL, [top, (top[0], top[1] + 4, 3120), (top[0], top[1] + 10, 3010), (top[0] + side * (26 if x < 600 else -26), top[1] + 12, 2998), (top[0] + side * (28 if x < 600 else -28), top[1] + 12, 2980)], 3.4, 12, 3)
            chamfered_box(mesh, "blind_dark", (top[0] - 15, top[0] + 15), (top[1] - 46, top[1] + 8), (3238, 3324), 4)
        # Motor of the wiper, in a recess of the header.
        x, y, z = front_lining(side * 636, 3376, -34)
        spindle(mesh, "ashtray_steel", (x - 92, y, z), (x + 70, y, z), [(0, 24), (6, 31), (100, 31), (106, 22), (162, 22)], 20)
        spindle(mesh, "gloss_plastic", (x + 66, y, z), (x + 112, y, z), [(0, 27), (30, 27), (46, 15)], 20)
        tube(mesh, "rubber_seal", [(x - 90, y, z), (x - 180, y - 10, z + 18), (x - 320, y - 18, z + 30), (side * 30, front_lining(0, 3400, -12)[1], 3420)], 5, 12, 5)


def pillar(mesh, level):
    """Box of the loudspeakers between the windscreens."""
    x, y, _ = front_lining(0, 3150)
    section = [(y - 90, 3330), (y + 168, 3330), (y + 168, 2988), (y + 60, 2968), (y - 30, 2968)]
    mesh.prism(OLIVE, "x", section, (-92, 92))
    if level:
        return
    face = rear_face(y + 168)
    for z, paint, radius, size in ((3244, "satin_plastic", 50, 3.2), (3080, SHADOW, 48, 6)):
        face.stud(mesh, paint, 0, z, [(-1, radius), (3, radius), (4, radius - 3)], 36)
        pitch = size * 2.5
        count = int(radius / pitch) + 1
        if size > 5:
            # Steel disc with its holes: dark dots over it.
            face.stud(mesh, "ashtray_steel", 0, z, [(3.5, radius - 4), (5, radius - 4)], 36)
            for row in range(-count, count + 1):
                for k in range(-count, count + 1):
                    a, b = (k + 0.5 * (row % 2)) * pitch, row * pitch * 0.87
                    if math.hypot(a, b) < radius - 9:
                        mesh.polygon(SHADOW, [face.place(a + size * 0.8 * math.cos(math.tau * j / 8), z + b + size * 0.8 * math.sin(math.tau * j / 8), -5.4) for j in range(8)][::-1])
    for a in (-80, 80):
        for z in (3006, 3160, 3314):
            face.stud(mesh, "screw_steel", a, z, [(0, 6), (3, 5), (4, 3)], 12)


def ceiling(mesh, level):
    """Flat panel between two slanted casings along the sides, with its lamp."""
    for side in SIDES:
        y = post_edges(SOFFIT)[0][1]
        a, b = (side * (half_width(REAR_WALL) - LINING), REAR_WALL, SOFFIT), (side * (half_width(y) - LINING), y, SOFFIT)
        facing(mesh, OLIVE, [a, b, (side * COVE_X, y - 40, CEILING), (side * COVE_X, REAR_WALL, CEILING)], (-side, 0, -1))
    y = post_edges(SOFFIT)[0][1] - 40
    facing(mesh, CEILING_PAINT, [(-COVE_X, REAR_WALL, CEILING), (COVE_X, REAR_WALL, CEILING), (COVE_X, y, CEILING), (-COVE_X, y, CEILING)], (0, 0, -1))
    # Down to the header of the windscreens.
    header = [front_lining(x, 3440) for x in (1196, 0, -1196)]
    facing(mesh, CEILING_PAINT, [(COVE_X, y, CEILING), (-COVE_X, y, CEILING), header[2], header[1], header[0]], (0, 0.2, -1))
    if level:
        return
    for x in (-380, 380):
        mesh.box("joint_shadow", (x - 2, x + 2), (y + 10, REAR_WALL - 6), (CEILING - 1.5, CEILING + 1), without=("top",))
    for a in (-8120,):
        spindle(mesh, "ashtray_steel", (0, a, CEILING + 2), (0, a, CEILING - 30), [(0, 128), (20, 128), (30, 118), (32, 104)], 40)
        mesh.polygon("light_diffuser", [(104 * math.cos(math.tau * k / 40), a + 104 * math.sin(math.tau * k / 40), CEILING - 30.4) for k in range(40)][::-1])
        for k in range(1, 5):
            r0, r1 = 104 - 24 * (k - 1), 104 - 24 * k
            z0, z1 = CEILING - 30.4 - 34 * math.sin((k - 1) * 0.39), CEILING - 30.4 - 34 * math.sin(k * 0.39)
            for j in range(32):
                t, u = math.tau * j / 32, math.tau * (j + 1) / 32
                facing(mesh, "light_diffuser", [(r0 * math.cos(t), a + r0 * math.sin(t), z0), (r0 * math.cos(u), a + r0 * math.sin(u), z0), (r1 * math.cos(u), a + r1 * math.sin(u), z1), (r1 * math.cos(t), a + r1 * math.sin(t), z1)], (0, 0, -1))
    # Round air duct across the rear, as on the section.
    y = REAR_WALL - 74
    spindle(mesh, OLIVE, (COVE_X + 60, y, 3352), (-COVE_X - 60, y, 3352), [(0, 62), (2 * COVE_X + 120, 62)], 20)
    for x in (-820, 0, 820):
        mesh.box(OLIVE, (x - 14, x + 14), (y - 66, REAR_WALL), (3284, 3300))


def floor(mesh, level):
    x = half_width(REAR_WALL) - LINING
    top_face(FLOOR).sheet(mesh, "floor_brown", line(-x, x, DESK_BACK, REAR_WALL))
    # Studded platform under the desk, with its slanted front.
    section = [(-8800, FLOOR), (-8800, FLOOR + 250), (-8620, FLOOR + 92), (-8330, FLOOR + 66), (-8300, FLOOR + 50), (-8300, FLOOR)]
    mesh.prism("floor_studs", "x", section, (120, 1316))
    if level:
        return
    mesh.box(STEEL, (116, 1320), (-8300, -8290), (FLOOR, FLOOR + 54), without=("bottom",))
    for row in range(7):
        for k in range(22):
            px, py = 150 + k * 53 + 26 * (row % 2), -8592 + row * 38
            if px > 1300 or (420 < px < 800 and py < -8380) or math.hypot(px - 980, py + 8380) < 100:
                continue
            z = FLOOR + 66 + (-8330 - py) * 26 / 290
            spindle(mesh, "floor_studs", (px, py, z - 1), (px, py, z + 6), [(0, 11), (4, 9), (7, 5)], 8)
    joint = top_face(FLOOR)
    for a in (-520, 420):
        joint.box(mesh, "joint_shadow", (a - 1.5, a + 1.5), (-8296, REAR_WALL - 2), 0.5)


def pedals(mesh, level):
    """Hooded pedal of the vigilance device, and the round floor switch with its red button."""
    x0, x1 = 500, 716
    hood = [(-8560, FLOOR + 80), (-8560, 1830), (-8490, 1846), (-8390, 1800), (-8384, 1778), (-8470, 1700), (-8500, FLOOR + 78)]
    for x in (x0, x1 - 6):
        mesh.prism(OLIVE, "x", hood, (x, x + 6))
    mesh.prism(OLIVE, "x", [(-8566, FLOOR + 70), (-8566, 1834), (-8490, 1852), (-8384, 1804), (-8384, 1796), (-8490, 1843), (-8558, 1826), (-8558, FLOOR + 70)], (x0 - 2, x1 + 2))
    if level:
        return
    chamfered_box(mesh, "button_yellow", (566, 650), (-8430, -8404), (1822, 1826), 0.6)
    x, y, z = 980, -8380, FLOOR + 66
    spindle(mesh, OLIVE, (x, y, z), (x, y, z + 62), [(0, 92), (8, 92), (12, 82), (50, 80), (58, 74), (62, 60)], 36)


def pipes(mesh, level):
    """Pipes of the brake valves below the left console, and the plugs of the cables under the desk."""
    if level:
        return
    for x, y, radius, high in ((1130, -8300, 19, 2346), (1178, -8270, 23, 2346), (1228, -8300, 16, 2346), (1262, -8268, 13, 2346), (1100, -8350, 11, 2340), (1290, -8330, 11, 2346)):
        spindle(mesh, PIPE, (x, y, FLOOR + 2), (x, y, high), [(0, radius), (high - FLOOR - 2, radius)], 20)
        for z in (2190, 2010):
            spindle(mesh, PIPE, (x, y, z), (x, y, z + 46), [(0, radius + 9), (46, radius + 9)], 6)
    chamfered_box(mesh, PIPE, (1140, 1214), (-8306, -8234), (2080, 2156), 6)
    chamfered_box(mesh, PIPE, (1144, 1210), (-8302, -8238), (1936, 2004), 6)
    slab_ = [(1086, -8370), (1310, -8370), (1310, -8290), (1250, -8230), (1146, -8230), (1086, -8290)]
    mesh.prism(OLIVE, "z", slab_, (1880, 1888))
    tube(mesh, PIPE, [(1178, -8270, 2118), (1060, -8262, 2118), (1010, -8262, 2150), (1004, -8270, 2230), (1004, -8280, 2336)], 13, 12, 5)
    tube(mesh, PIPE, [(1178, -8270, 1970), (1080, -8262, 1970), (1030, -8280, 1990), (960, -8400, 2070), (900, -8560, 2180), (880, -8790, 2200)], 11, 12, 5)
    tube(mesh, PIPE, [(1262, -8268, 2100), (1310, -8240, 2100), (1330, -8230, 2150), (1332, -8236, 2240)], 9, 12, 4)
    # Valve with its steel handle.
    tube(mesh, STEEL, [(1214, -8236, 1970), (1216, -8200, 1972), (1180, -8176, 1976), (1110, -8176, 1982)], 7, 12, 4)
    chamfered_box(mesh, OLIVE, (330, 1040), (-8620, -8500), (2290, 2312), 4)
    for k in range(6):
        x = 400 + k * 112
        spindle(mesh, "gloss_plastic", (x, -8560, 2316), (x, -8560, 2210), [(0, 30), (22, 34), (64, 34), (68, 27), (106, 24)], 20)
        tube(mesh, "rubber_seal", [(x, -8560, 2214), (x + 4, -8570, 2120), (x + 10, -8660, 1980), (x + 6, -8796, 1900)], 15, 12, 4)


def seat(mesh, x, y, level):
    """Cushion and back of brown cloth in their vinyl edges, on a column with four curved feet."""
    height = 2000
    steps = 52 if level == 0 else 12
    cushion = lambda z, w, d: ((x, y, z), (w, 0, 0), (0, d, 0))
    body(mesh, "seat_vinyl", [cushion(height - 78, 196, 190), cushion(height - 66, 222, 214), cushion(height - 22, 230, 222), cushion(height - 8, 222, 214)], steps, 0.42)
    body(mesh, "seat_cloth_brown", [cushion(height - 14, 216, 208), cushion(height + 2, 212, 204), cushion(height + 12, 190, 182), cushion(height + 18, 130, 124)], steps, 0.42)
    # The back leans a little: its sections go from its rear to its front.
    lean = 0.14
    back = lambda out, w, h: ((x, y + 246 - out, 2400), (w, 0, 0), (0, lean * h, h))
    body(mesh, "seat_vinyl", [back(-38, 150, 150), back(-32, 190, 186), back(0, 204, 200), back(14, 198, 194)], steps, 0.5)
    body(mesh, "seat_cloth_brown", [back(10, 194, 190), back(22, 188, 184), back(32, 168, 164), back(36, 110, 108)], steps, 0.5)
    if level:
        spindle(mesh, "gloss_plastic", (x, y, FLOOR), (x, y, height - 78), [(0, 40), (height - 78 - FLOOR, 40)], 20)
        return
    for side in SIDES:
        tube(mesh, "gloss_plastic", [(x + side * 150, y + 90, height - 84), (x + side * 150, y + 240, height - 80), (x + side * 150, y + 300, height - 20), (x + side * 150, y + 292, height + 200), (x + side * 150, y + 276, height + 330)], 11, 12, 4)
    spindle(mesh, "gloss_plastic", (x - 216, y + 268, height - 10), (x - 150, y + 268, height - 10), [(0, 34), (12, 46), (34, 46), (40, 30), (66, 26)], 22)
    spindle(mesh, "gloss_plastic", (x, y, FLOOR + 300), (x, y, height - 76), [(0, 40), (60, 40), (64, 30), (height - 76 - FLOOR - 320, 30), (height - 76 - FLOOR - 312, 110), (height - 76 - FLOOR - 300, 110)], 24)
    for k in range(4):
        turn = math.tau * (k + 0.5) / 4
        out = lambda r, z: (x + r * math.cos(turn), y + r * math.sin(turn), FLOOR + z)
        tube(mesh, "gloss_plastic", [out(20, 330), out(28, 220), out(70, 110), out(150, 40), out(236, 16)], 15, 12, 4)
        spindle(mesh, "gloss_plastic", out(240, 0), out(240, 20), [(0, 30), (14, 30), (20, 20)], 20)
    tube(mesh, STEEL, [(x + 120, y - 60, height - 92), (x + 210, y - 70, height - 100), (x + 268, y - 78, height - 96)], 7, 12, 2)
    spindle(mesh, "gloss_plastic", (x + 262, y - 77, height - 96), (x + 306, y - 83, height - 92), [(0, 8), (8, 13), (30, 13), (44, 6)], 20)


def rear_wall(mesh, level):
    """Wall of the machine room: the door behind the driver, a cupboard, the wheel of the hand brake, an extinguisher."""
    face = Face(lambda x, z, depth=0: (x, REAR_WALL + depth, z))
    x = half_width(REAR_WALL) - LINING
    doorway = rounded(line(500, 1130, FLOOR + 40, 3190), 70, 4 if level == 0 else 2)
    pane = rounded(line(640, 990, 2420, 3040), 60, 5 if level == 0 else 2)
    face.sheet(mesh, OLIVE, [(-x, FLOOR), (x, FLOOR), (x, SOFFIT), (COVE_X, CEILING), (-COVE_X, CEILING), (-x, SOFFIT)], [doorway])
    leaf = Face(lambda a, z, depth=0: (a, REAR_WALL + 26 + depth, z))
    opening(mesh, face, RUBBER, doorway, 26)
    leaf.sheet(mesh, CUPBOARD, doorway, [pane])
    opening(mesh, leaf, RUBBER, pane, 60)
    machine_room(mesh, level)
    if level:
        mesh.box(CUPBOARD, (-1180, 300), (-7700, REAR_WALL), (FLOOR, 2500), without=("bottom", "rear"))
        return
    leaf.plate(mesh, RUBBER, pane.buffer(24).difference(pane), 9)
    face.plate(mesh, OLIVE, doorway.buffer(44).difference(doorway.buffer(2)), 14)
    leaf.plate(mesh, CUPBOARD, rounded(line(560, 1070, FLOOR + 110, 2300), 40, 4), 7)
    for z in (1860, 2360, 2980):
        spindle(mesh, CUPBOARD, (1126, REAR_WALL + 10, z - 50), (1126, REAR_WALL + 10, z + 50), [(0, 13), (100, 13)], 20)
    place = lambda a, z, out: (a, REAR_WALL + 26 - out, z)
    mesh.box(CUPBOARD, (518, 582), (REAR_WALL - 14, REAR_WALL + 26), (2040, 2240))
    spindle(mesh, STEEL, place(550, 2150, 38), place(550, 2150, 82), [(0, 16), (12, 16), (14, 10), (44, 10)], 20)
    tube(mesh, STEEL, [place(550, 2150, 78), place(574, 2148, 86), place(660, 2142, 88), place(690, 2130, 84)], 9, 12, 4)
    # Cupboard of the clothes and the tools.
    y = -7700
    mesh.box(CUPBOARD, (-1180, 300), (y, REAR_WALL - 1), (FLOOR, 2500), without=("bottom", "rear"))
    front = Face(lambda a, z, depth=0: (a, y + depth, z))
    for k in range(3):
        a = -1172 + k * 492
        front.plate(mesh, CUPBOARD, line(a + 8, a + 480, FLOOR + 60, 2470), 13)
        front.stud(mesh, STEEL, a + (452 if k != 1 else 36), 2060, [(13, 16), (19, 16), (21, 8), (38, 8), (41, 17), (52, 14)], 18)
        for row in range(4):
            front.box(mesh, SHADOW, (a + 170, a + 320), (1660 + 34 * row, 1670 + 34 * row), 0.7, -13)
    chamfered_box(mesh, CUPBOARD, (-1190, 310), (y - 14, REAR_WALL - 1), (2500, 2524), 5)
    hand_brake(mesh, -900, 2860)
    # Extinguisher on its bracket, and the lantern of the train on the cupboard.
    ex, ey, ez = 390, REAR_WALL - 96, 2000
    spindle(mesh, "extinguisher_paint", (ex, ey, ez), (ex, ey, ez + 430), [(0, 60), (8, 70), (360, 70), (400, 46), (430, 20)], 28)
    spindle(mesh, "gloss_plastic", (ex, ey, ez + 426), (ex, ey, ez + 486), [(0, 18), (34, 20), (60, 12)], 20)
    tube(mesh, "rubber_seal", [(ex - 14, ey, ez + 460), (ex - 84, ey - 12, ez + 400), (ex - 86, ey - 16, ez + 220), (ex - 74, ey - 10, ez + 120)], 8, 12, 5)
    for z in (110, 300):
        ring = [(ex + 73 * math.cos(math.tau * k / 24), ey + 73 * math.sin(math.tau * k / 24), ez + z) for k in range(25)]
        tube(mesh, STEEL, ring, 4, 12, 1)
        mesh.box(STEEL, (ex - 18, ex + 18), (ey + 70, REAR_WALL), (ez + z - 8, ez + z + 8))
    for a in (-330, -100):
        chamfered_box(mesh, "blind_dark", (a - 62, a + 62), (-7640, -7500), (2524, 2690), 8)
        spindle(mesh, "blind_dark", (a, -7640, 2616), (a, -7664, 2616), [(0, 50), (18, 52), (24, 47)], 26)
        mesh.polygon("radio_face", [(a + 46 * math.cos(math.tau * k / 24), -7664.5, 2616 + 46 * math.sin(math.tau * k / 24)) for k in range(24)])
        tube(mesh, STEEL, [(a - 50, -7570, 2686), (a - 48, -7570, 2740), (a, -7570, 2756), (a + 48, -7570, 2740), (a + 50, -7570, 2686)], 6, 12, 4)


def hand_brake(mesh, x, z):
    """Wheel of the screw brake of cab 1, on its gear case."""
    y = REAR_WALL - 200
    mesh.box(CUPBOARD, (x - 74, x + 74), (REAR_WALL - 90, REAR_WALL - 2), (2520, z + 90))
    spindle(mesh, CUPBOARD, (x, REAR_WALL - 88, z), (x, y + 20, z), [(0, 66), (30, 66), (36, 34), (92, 30)], 24)
    ring = [(x + 176 * math.cos(math.tau * k / 60), y, z + 176 * math.sin(math.tau * k / 60)) for k in range(61)]
    tube(mesh, "gloss_plastic", ring, 13, 12, 1)
    for k in range(4):
        t = math.tau * (k + 0.5) / 4
        rod(mesh, "gloss_plastic", (x + 26 * math.cos(t), y + 10, z + 26 * math.sin(t)), (x + 170 * math.cos(t), y, z + 170 * math.sin(t)), 10, 12)
    spindle(mesh, "gloss_plastic", (x, y + 30, z), (x, y - 22, z), [(0, 36), (40, 36), (50, 24), (52, 10)], 24)


def machine_room(mesh, level):
    """Corridor behind the door, as far as its window shows: louvres on the left, cupboards behind wire on the right."""
    y0, y1, x0, x1 = REAR_WALL + 90, -4200, 470, 1400
    low, high = FLOOR - 20, 3420
    facing(mesh, "room_floor", [(x0, y0, low), (x1, y0, low), (x1, y1, low), (x0, y1, low)], (0, 0, 1))
    facing(mesh, "room_dark", [(x0, y0, high), (x1, y0, high), (x1, y1, high), (x0, y1, high)], (0, 0, -1))
    facing(mesh, "room_dark", [(x0, y1, low), (x1, y1, low), (x1, y1, high), (x0, y1, high)], (0, -1, 0))
    facing(mesh, "pipe_olive", [(x1, y0, low), (x1, y1, low), (x1, y1, high), (x1, y0, high)], (-1, 0, 0))
    facing(mesh, "pipe_olive", [(x0, y0, low), (x0, y1, low), (x0, y1, high), (x0, y0, high)], (1, 0, 0))
    # Between the door and the corridor.
    wall_ = REAR_WALL + 30
    facing(mesh, "room_dark", [(x0 - 1, y0, low), (x0 - 1, y0, high), (x0 - 1, wall_, high), (x0 - 1, wall_, low)], (1, 0, 0))
    facing(mesh, "room_dark", [(x1, y0, low), (x1, y0, high), (x1, wall_, high), (x1, wall_, low)], (-1, 0, 0))
    facing(mesh, "room_dark", [(x0, y0, high), (x1, y0, high), (x1, wall_, high), (x0, wall_, high)], (0, 0, -1))
    facing(mesh, "room_floor", [(x0, y0, low), (x1, y0, low), (x1, wall_, low), (x0, wall_, low)], (0, 0, 1))
    if level:
        return
    for k in range(5):
        y = y0 + 160 + k * 560
        mesh.box(SHADOW, (x1 - 12, x1 - 2), (y, y + 460), (2150, 3060), without=("left",))
        for row in range(9):
            z = 2180 + row * 98
            mesh.prism("ashtray_steel", "y", [(x1 - 50, z), (x1 - 14, z + 56), (x1 - 14, z + 62), (x1 - 50, z + 6)], (y + 8, y + 452))
        mesh.box("pipe_olive", (x1 - 70, x1 - 2), (y + 480, y + 540), (low, high), without=("left", "top", "bottom"))
        # Cupboards, whose wire shows as dark squares.
        for z, height in ((1620, 560), (2230, 420), (2700, 560)):
            mesh.box(SHADOW, (x0 + 1, x0 + 14), (y + 10, y + 470), (z, z + height), without=("right",))
            for j in range(12):
                a = y + 30 + j * 39
                mesh.box("mesh_olive", (x0 + 14, x0 + 18), (a, a + 5), (z, z + height), without=("right", "top", "bottom"))
            for j in range(round(height / 39)):
                mesh.box("mesh_olive", (x0 + 14, x0 + 19), (y + 10, y + 470), (z + 20 + j * 39, z + 25 + j * 39), without=("right", "front", "rear"))
    for x, radius in ((1290, 22), (1230, 15)):
        rod(mesh, "pipe_olive", (x, REAR_WALL + 90, 3330), (x, y1, 3330), radius, 12)


def outside(mesh):
    """Top of the hood in front of the windscreens, for a driver who leans forward."""
    lines = cab_shell.hood_lines(2)[:4]
    for side in SIDES:
        rows = [[(side * x, y, z) for x, y, z in row] for row in lines]
        cab_shell.strips(mesh, "tee_grey", rows, (0, -9000, 1500))


def room(level):
    mesh = FacetMesh()
    walls(mesh, level)
    blinds(mesh, level)
    pillar(mesh, level)
    ceiling(mesh, level)
    floor(mesh, level)
    pedals(mesh, level)
    pipes(mesh, level)
    seat(mesh, DRIVER + 10, -8090, level)
    seat(mesh, -720, -8080, level)
    rear_wall(mesh, level)
    return mesh

