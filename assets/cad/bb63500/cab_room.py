"""Around the desk: floor, linings, windows, ceiling, both doors, stools, brake valve, heaters, pipes, cupboards."""

from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import collar, disc
from ..z27500.detail_shapes import across, chamfered_box, spindle, tube
from . import cab_shell
from .cab_frame import *
from .surfaces import *

CREAM, CEILING, LINO, CABINET, RUBBER, STEEL, PIPE = "cab_cream", "cab_ceiling", "lino_dark", "cabinet_cream", "window_rubber", "polished_steel", "pipe_cream"
SHADOW = "deep_shadow"
# Seen from inside: the doors are on the right of the front wall and on the left of the rear one.
DOOR_EDGE = 885
CABINET_HALF, CABINET_DEPTH, CABINET_TOP = 790, 330, 2960


def wall(side):
    """Lining of a side, seen from inside. Depth goes outwards."""
    return Face(lambda y, z, depth=0: (side * (cab_half_width(z) - LINING + depth), y, z), side > 0)


def end(is_front):
    if is_front:
        return Face(lambda x, z, depth=0: (x, FRONT_WALL - depth, z), True)
    return Face(lambda x, z, depth=0: (x, REAR_WALL + depth, z))


def ceiling_height(x):
    return roof_height(x) - 70


def outline():
    curve = [1210, 1170, 1100, 1000, 850, 650, 400, 150]
    half = [(HALF_WIDTH - LINING, FLOOR), (HALF_WIDTH - LINING, BELT), *((x, ceiling_height(x)) for x in curve)]
    half[2] = (cab_half_width(3650) - LINING, 3650)
    # A little wider than the room: the sides and the ceiling hide what goes beyond them.
    half = [(x + 15, z if z < 3650 else z + 25) for x, z in half]
    return half + [(-x, z) for x, z in half[::-1]]


def window_rubber(mesh, face, windows, grown, level, rows=()):
    """Black seal on the lining, then the side of the opening out to the glass."""
    for window, outer in zip(windows, grown):
        if level:
            face.sheet(mesh, RUBBER, outer.difference(window), depth=-3, rows=rows)
        else:
            face.plate(mesh, RUBBER, outer.difference(window), 12)
        opening(mesh, face, RUBBER, window, LINING + 11)


def walls(mesh, level):
    for side in SIDES:
        face, windows = wall(side), cab_shell.side_windows()
        face.sheet(mesh, CREAM, line(FRONT_WALL, REAR_WALL, FLOOR, 3650), windows, rows=(BELT,))
        window_rubber(mesh, face, windows, cab_shell.side_windows(24), level)
        if level:
            continue
        # Rest for the elbow: a wooden rail with its blue cushion.
        face.box(mesh, "armrest_blue", (2960, 4450), (2890, 2950), 46)
        for a, b in ((2985, 3690), (3720, 4425)):
            rounded_pad(mesh, face, a, b)
        # Uprights of the frame, and the plates screwed between them.
        for y in (2960, 3705, 4450):
            face.box(mesh, CREAM, (y - 16, y + 16), (FLOOR + 80, 2890), 9)
        for y in (2960, 3705, 4450):
            for z in (1800, 2150, 2500, 2800):
                face.stud(mesh, CREAM, y, z, [(8, 7), (12, 6), (14, 3)], 10)
        face.box(mesh, LINO, (FRONT_WALL, REAR_WALL), (FLOOR, FLOOR + 70), 8)
    for is_front in (True, False):
        face, windows = end(is_front), cab_shell.end_windows()
        face.sheet(mesh, CREAM, outline(), windows)
        window_rubber(mesh, face, windows, cab_shell.end_windows(24), level)


def rounded_pad(mesh, face, a, b):
    """Cushion along the rail."""
    profile = [(2952, 8), (2952, 52), (2966, 62), (2984, 60), (2994, 48), (2996, 8)]
    near = [face.place(a, z, -d) for z, d in profile]
    far = [face.place(b, z, -d) for z, d in profile]
    out = (-1 if near[0][0] > 0 else 1, 0, 0.6)
    for k in range(len(profile) - 1):
        facing(mesh, "stool_vinyl", [near[k], far[k], far[k + 1], near[k + 1]], out if k not in (0, 4) else ((0, 0, -1) if k == 0 else (0, 0, 1)))
    facing(mesh, "stool_vinyl", near, (0, -1, 0))
    facing(mesh, "stool_vinyl", far, (0, 1, 0))


def ceiling(mesh, level):
    stations = [1210 - 2420 * k / (8 if level else 20) for k in range((8 if level else 20) + 1)]
    for a, b in zip(stations, stations[1:]):
        facing(mesh, CEILING, [(x, y, ceiling_height(x)) for x, y in ((a, FRONT_WALL), (b, FRONT_WALL), (b, REAR_WALL), (a, REAR_WALL))], (0, 0, -1))
    for side in SIDES:
        x = side * (cab_half_width(3650) - LINING)
        facing(mesh, CEILING, [(x, FRONT_WALL, 3650), (x, REAR_WALL, 3650), (side * 1210, REAR_WALL, ceiling_height(1210)), (side * 1210, FRONT_WALL, ceiling_height(1210))], (-side, 0, -0.5))
    if level:
        return
    # Ribs of the roof, and the lamp.
    for y in (3330, 4130):
        for a, b in zip(stations, stations[1:]):
            drop = 46
            ring = lambda x: [(x, y - 30, ceiling_height(x)), (x, y - 30, ceiling_height(x) - drop), (x, y + 30, ceiling_height(x) - drop), (x, y + 30, ceiling_height(x))]
            p, q = ring(a), ring(b)
            for k, way in ((0, (0, -1, 0)), (1, (0, 0, -1)), (2, (0, 1, 0))):
                facing(mesh, CREAM, [p[k], p[k + 1], q[k + 1], q[k]], way)
    z = ceiling_height(0)
    spindle(mesh, STEEL, (0, 3730, z + 4), (0, 3730, z - 40), [(0, 118), (26, 118), (40, 104), (44, 92)], 36)
    mesh.polygon("light_diffuser", [(92 * math.cos(math.tau * k / 36), 3730 + 92 * math.sin(math.tau * k / 36), z - 40.5) for k in range(36)][::-1])


def floor(mesh, level):
    top_face(FLOOR).sheet(mesh, LINO, line(-HALF_WIDTH + LINING, HALF_WIDTH - LINING, FRONT_WALL, REAR_WALL))
    if level:
        return
    # Hatch over the motors, with its two rings.
    face = top_face(FLOOR)
    for a, b, c, d in ((-420, 420, 3700, 3708), (-420, 420, 4262, 4270), (-420, -412, 3700, 4270), (412, 420, 3700, 4270)):
        face.box(mesh, "pipe_steel", (a, b), (c, d), 1.5)
    for x in (-340, 340):
        face.stud(mesh, "pipe_steel", x, 3985, [(0, 26), (3, 26), (3.5, 20)], 18)


def door(mesh, is_front, level):
    """Leaf with its frame and its crossed braces, as on the photo."""
    face, side = end(is_front), -1 if is_front else 1
    near, far = DOOR_EDGE, 1352
    leaf = lambda a, b: tuple(sorted((side * a, side * b)))
    if level:
        return
    for a, b, c, d in ((near, near + 7, FLOOR + 20, 2800), (near, far, FLOOR + 20, FLOOR + 27)):
        face.box(mesh, SHADOW, leaf(a, b), (c, d), 1)
    for a, b, c, d in ((near + 14, near + 52, FLOOR + 40, 2810), (far - 40, far, FLOOR + 40, 2810), (near + 52, far - 40, 2740, 2810), (near + 52, far - 40, FLOOR + 40, FLOOR + 90)):
        face.box(mesh, CABINET, leaf(a, b), (c, d), 16)
    # Braces, one over the other.
    low, high, left, right = FLOOR + 90, 2740, near + 52, far - 40
    for depth, (p, q) in ((12, ((left, low), (right, high))), (16, ((left, high), (right, low)))):
        along = unit((q[0] - p[0], q[1] - p[1], 0))
        across_ = (-along[1] * 19, along[0] * 19)
        bar = [(side * (x + s * across_[0]), z + s * across_[1]) for s, (x, z) in ((-1, p), (-1, q), (1, q), (1, p))]
        face.plate(mesh, CABINET, bar if side > 0 else bar[::-1], depth)
    lock = side * (near + 62)
    face.box(mesh, CABINET, (lock - 30, lock + 30), (2540, 2680), 42)
    place = face.place
    tube(mesh, STEEL, [place(lock, 2620, -40), place(lock, 2620, -66), place(lock + side * 20, 2620, -70), place(lock + side * 120, 2614, -68)], 9, 10, 4)
    for z in (1850, 2260, 2700):
        x = side * (far + 4)
        spindle(mesh, CABINET, place(x, z - 50, -12), place(x, z + 50, -12), [(0, 14), (100, 14)], 14)


def stool(mesh, x, y, level):
    """Round cushion on a column, carried by an arm."""
    sides = 40 if level == 0 else 12
    top = SEAT_HEIGHT
    spindle(mesh, "stool_vinyl", (x, y, top - 78), (x, y, top + 20), [(0, 150), (4, 176), (18, 186), (56, 190), (76, 182), (90, 150), (98, 70)] if level == 0 else [(0, 176), (60, 190), (98, 120)], sides)
    if level:
        spindle(mesh, CABINET, (x, y, FLOOR), (x, y, top - 78), [(0, 40), (top - 78 - FLOOR, 40)], 8)
        return
    spindle(mesh, STEEL, (x, y, top - 84), (x, y, top - 60), [(0, 186), (16, 191), (24, 191)], sides)
    length = top - 84 - FLOOR
    spindle(mesh, CABINET, (x, y, FLOOR), (x, y, top - 84), [(0, 128), (8, 128), (12, 60), (40, 46), (length * 0.55, 46), (length * 0.55 + 4, 54), (length * 0.55 + 50, 54), (length * 0.55 + 54, 34), (length - 16, 34), (length - 12, 90), (length, 90)], 28)
    spindle(mesh, STEEL, (x + 50, y, FLOOR + length * 0.55 + 26), (x + 122, y, FLOOR + length * 0.55 + 26), [(0, 7), (46, 7), (48, 15), (70, 15), (72, 9)], 14)
    for k in range(6):
        a = math.tau * k / 6
        spindle(mesh, "screw_steel", (x + 104 * math.cos(a), y + 104 * math.sin(a), FLOOR + 7), (x + 104 * math.cos(a), y + 104 * math.sin(a), FLOOR + 15), [(0, 9), (8, 9)], 6)


def brake_valve(mesh, level):
    """H7A driver's brake valve on its bracket, its pipes, and the isolating cock below."""
    x, y = VALVE
    top, paint = VALVE_TOP, "valve_yellow"
    body = [(0, 0), (0, 64), (8, 70), (48, 70), (50, 92), (70, 92), (72, 80), (150, 78), (152, 92), (172, 92), (176, 66), (196, 50), (236, 46), (240, 38), (270, 36), (272, 20), (290, 18)]
    spindle(mesh, paint, (x, y, top - 290), (x, y, top), body if level == 0 else [(0, 70), (172, 90), (236, 46), (290, 18)], 40 if level == 0 else 10)
    # Bent sheet that carries it, down to the floor.
    foot = [(y - 96, top - 190), (y - 96, FLOOR), (y - 40, FLOOR), (y + 20, top - 330), (y + 20, top - 200)]
    for side_x in (x - 86, x + 74):
        mesh.prism(CREAM, "x", foot, (side_x, side_x + 10))
    mesh.box(CREAM, (x - 86, x + 84), (y - 96, y - 88), (FLOOR, top - 190))
    if level:
        return
    for k in range(6):
        a = math.tau * (k + 0.5) / 6
        cx, cy = x + 82 * math.cos(a), y + 82 * math.sin(a)
        for z0, z1 in ((top - 118, top - 104), (top - 242, top - 226)):
            spindle(mesh, "pipe_steel", (cx, cy, z0), (cx, cy, z1), [(0, 11), (z1 - z0, 11)], 6)
    # Pipes: three that bend under the valve, and the one of the equalising reservoir.
    for dx, dy, drop, radius in ((-46, 40, 300, 17), (4, 58, 380, 19), (50, 36, 340, 15)):
        start = (x + dx, y + dy, top - 290)
        spindle(mesh, "pipe_steel", (start[0], start[1], start[2] + 26), (start[0], start[1], start[2] - 34), [(0, radius + 11), (22, radius + 11), (26, radius + 15), (60, radius + 13)], 6)
        tube(mesh, PIPE, [start, (start[0], start[1], start[2] - 90), (start[0] - 6, start[1] - 20, start[2] - drop * 0.7), (start[0] - 10, y - 66, start[2] - drop), (start[0] - 10, y - 70, FLOOR + 10)], radius, 16, 8)
    spindle(mesh, PIPE, (x + 90, y - 20, top - 250), (x + 90, y - 20, top - 60), [(0, 26), (20, 34), (120, 34), (140, 22), (190, 20)], 20)
    tube(mesh, PIPE, [(x + 90, y - 20, top - 70), (x + 92, y - 60, top + 40), (x + 130, FRONT_WALL + 26, top + 84), (x + 300, FRONT_WALL + 24, top + 92), (x + 470, FRONT_WALL + 24, top + 40), (x + 612, FRONT_WALL + 24, top + 30)], 12, 14, 8)


def heater(mesh, level):
    """Cage of expanded metal in front of the heater, under the pane of the first post."""
    face = end(True)
    x0, x1, z0, z1, deep = 985, 1235, 1830, 2400, 190
    face.box(mesh, "mesh_cream", (x0, x1), (z0, z1), deep)
    if level:
        return
    front = lambda a, b, c: (a, FRONT_WALL + deep + c, b)
    for row in range(17):
        for column in range(6):
            a, b = x0 + 20 + column * 42 + (21 if row % 2 else 0), z0 + 24 + row * 32
            if a + 36 > x1 - 6:
                continue
            hole = [(a, b), (a + 18, b - 11), (a + 36, b), (a + 18, b + 11)]
            mesh.polygon(SHADOW, [front(p, q, 2) for p, q in hole][::-1])
    # The strips go round the edges: no corner in common with the cage, that the cut edges would pull along.
    for a0, a1, b0, b1 in ((x0 - 3, x1 + 3, z0 - 3, z0 + 14), (x0 - 3, x1 + 3, z1 - 14, z1 + 3), (x0 - 3, x0 + 14, z0 + 10, z1 - 10), (x1 - 14, x1 + 3, z0 + 10, z1 - 10)):
        mesh.box(CREAM, (a0, a1), (FRONT_WALL + deep - 9, FRONT_WALL + deep + 6), (b0, b1))
    collar_points = [(1110 + 40 * math.cos(math.tau * k / 24), FRONT_WALL + 95 + 40 * math.sin(math.tau * k / 24), z1 + 2) for k in range(24)]
    mesh.polygon(SHADOW, collar_points)


def radiator(mesh, side, level):
    """Ribbed heater along a side wall."""
    face = wall(side)
    first, last, low, high = 3020, 3680, 1760, 2560
    if level:
        face.box(mesh, CABINET, (first, last), (low, high), 70)
        return
    face.box(mesh, CABINET, (first - 10, last + 10), (low, low + 40), 78)
    face.box(mesh, CABINET, (first - 10, last + 10), (high - 40, high), 78)
    for k in range(22):
        y = first + 15 + k * (last - first - 30) / 21
        profile = [(y - 11, 0), (y + 11, 0), (y + 11, 50), (y + 6, 62), (y - 6, 62), (y - 11, 50)]
        rings = [[face.place(a, z, -d) for a, d in profile] for z in (low + 20, high - 20)]
        for j in range(1, 5):
            facing(mesh, CABINET, [rings[0][j], rings[0][j + 1], rings[1][j + 1], rings[1][j]], (-side, {1: 1, 2: 0.6, 3: 0, 4: -0.6}.get(j, 0), 0))
        facing(mesh, CABINET, [rings[0][5], rings[0][0], rings[1][0], rings[1][5]], (0, -1, 0))


def cabinet(mesh, level):
    """Electrical cupboard across the rear wall, between the door and the corner of the second post."""
    y0, y1, z0, z1, half = REAR_WALL - CABINET_DEPTH, REAR_WALL, FLOOR, CABINET_TOP, CABINET_HALF
    mesh.box(CABINET, (-half, half), (y0, y1), (z0, z1), without=("bottom", "rear"))
    if level:
        return
    face = front_face(y0)
    for k in range(4):
        a, b = -half + 20 + k * 385, -half + 20 + (k + 1) * 385 - 12
        for c, d in ((z0 + 60, 2420), (2436, z1 - 30)):
            face.plate(mesh, CABINET, line(a, b, c, d).buffer(0), 12)
            face.stud(mesh, STEEL, b - 34 if k % 2 == 0 else a + 34, (c + d) / 2, [(12, 15), (18, 15), (20, 8), (38, 8), (40, 16), (52, 14)], 16)
            if d > 2500:
                for row in range(4):
                    for column in range(7):
                        x, z = a + 50 + column * 42, d - 50 - row * 26
                        face.box(mesh, SHADOW, (x - 14, x + 14), (z - 4, z + 4), 0.8, -12)
    chamfered_box(mesh, CABINET, (-half - 6, half + 6), (y0 - 14, y1), (z1, z1 + 22), 5)


def hand_brake(mesh, level):
    """Wheel of the parking brake, with its chain case: on the rear wall, under the pane of the second post."""
    x, z = -1060, 2430
    y = REAR_WALL - 210
    spindle(mesh, CABINET, (x, REAR_WALL, z), (x, y + 30, z), [(0, 96), (60, 96), (66, 52), (180, 46)], 24 if level == 0 else 8)
    mesh.box(CABINET, (x - 60, x + 60), (REAR_WALL - 70, REAR_WALL), (FLOOR, z))
    if level:
        return
    ring = [(x + 190 * math.cos(math.tau * k / 40), y, z + 190 * math.sin(math.tau * k / 40)) for k in range(41)]
    tube(mesh, "gloss_plastic", ring, 14, 12, 1)
    for k in range(5):
        a = math.tau * (k + 0.25) / 5
        spindle(mesh, STEEL, (x + 30 * math.cos(a), y + 14, z + 30 * math.sin(a)), (x + 186 * math.cos(a), y, z + 186 * math.sin(a)), [(0, 12), (156, 9)], 12)
    spindle(mesh, STEEL, (x, y + 40, z), (x, y - 20, z), [(0, 42), (46, 42), (54, 30), (60, 12)], 28)
    grip = (x + 190 * math.cos(0.9), z + 190 * math.sin(0.9))
    spindle(mesh, "gloss_plastic", (grip[0], y - 6, grip[1]), (grip[0], y - 104, grip[1]), [(0, 9), (12, 9), (14, 16), (60, 19), (90, 15), (98, 7)], 18)


def extinguishers(mesh, level):
    """Two on the left end of the cupboard, where the rear door leaves them free."""
    for x, y, radius, height in ((-700, REAR_WALL - CABINET_DEPTH - 90, 66, 430), (-540, REAR_WALL - CABINET_DEPTH - 78, 52, 360)):
        z = FLOOR + 30
        spindle(mesh, "extinguisher_paint", (x, y, z), (x, y, z + height), [(0, radius - 10), (8, radius), (height - 60, radius), (height - 20, radius * 0.6), (height, 20)], 28 if level == 0 else 10)
        if level:
            continue
        spindle(mesh, "gloss_plastic", (x, y, z + height - 4), (x, y, z + height + 50), [(0, 18), (30, 20), (54, 12)], 16)
        mesh.box("gloss_plastic", (x - 9, x + 9), (y - 74, y + 20), (z + height + 34, z + height + 46))
        tube(mesh, "rubber_seal", [(x + 16, y, z + height + 20), (x + radius + 26, y - 10, z + height - 40), (x + radius + 18, y - 14, z + height - 200), (x + radius + 6, y - 10, z + 120)], 8, 10, 6)
        for h in (110, height - 110):
            hoop = [(x + (radius + 3) * math.cos(math.tau * k / 24), y + (radius + 3) * math.sin(math.tau * k / 24), z + h) for k in range(25)]
            tube(mesh, "pipe_steel", hoop, 4, 6, 1)


def front_wall_pipes(mesh, level):
    """Wiper motors over the panes, conduits beside the recorder, bell, cord of the horn, holder of papers."""
    if level:
        return
    y = FRONT_WALL + 26
    for x, radius, paint in ((668, 9, PIPE), (706, 13, PIPE), (746, 9, "rubber_seal")):
        tube(mesh, paint, [(x, y, ceiling_height(x) + 6), (x, y, 3300), (x, y + 10, 3060), (x, y + 30, 2990)], radius, 12, 4)
        for z in (3130, 3330, 3530):
            mesh.box(PIPE, (x - 17, x + 17), (FRONT_WALL, FRONT_WALL + 40), (z - 9, z + 9), without=("front",))
    for is_front in (True, False):
        face, way = end(is_front), 1 if is_front else -1
        for side in SIDES:
            # Wiper motor: a cylinder across the top of the pane, its valve in the middle.
            centre = face.place(side * 1085, 3535, -62)
            spindle(mesh, "pipe_steel", (centre[0] - 105, centre[1], centre[2]), (centre[0] + 105, centre[1], centre[2]), [(0, 24), (6, 30), (40, 30), (44, 26), (166, 26), (170, 30), (204, 30), (210, 24)], 20)
            spindle(mesh, "pipe_steel", (centre[0], centre[1] + way * 4, centre[2]), (centre[0], centre[1] + way * 46, centre[2]), [(0, 30), (20, 30), (24, 22), (42, 20)], 18)
            tube(mesh, PIPE, [(centre[0] - side * 100, centre[1], centre[2]), (centre[0] - side * 150, centre[1], centre[2] + 6), (side * 860, centre[1] - way * 30, centre[2] + 20), (side * 840, centre[1] - way * 36, 3640)], 7, 10, 6)
    # Small cock behind the yellow wheel.
    spindle(mesh, "pipe_steel", (900, FRONT_WALL, 3590), (900, FRONT_WALL + 62, 3590), [(0, 20), (30, 20), (32, 9), (62, 8)], 14)
    # Bell of the vigilance device, under the ceiling.
    for x, paint in ((250, "satin_plastic"), (150, "chrome")):
        spindle(mesh, paint, (x, FRONT_WALL + 20, 3818), (x, FRONT_WALL + 92, 3800), [(0, 12), (16, 30), (40, 46), (64, 50), (70, 50)], 28)
    # Cord of the horn, from wall to wall.
    for x in (420, -420):
        sag = [(x, FRONT_WALL + 20, 3752), (x, FRONT_WALL + 130, 3686), (x, 3300, 3590), (x, 3760, 3566), (x, 4300, 3596), (x, REAR_WALL - 130, 3690), (x, REAR_WALL - 20, 3752)]
        tube(mesh, "braided_cord", sag, 7, 9, 8)
        for y0, towards in ((FRONT_WALL, 1), (REAR_WALL, -1)):
            tube(mesh, STEEL, [(x, y0, 3756), (x, y0 + towards * 20, 3756), (x, y0 + towards * 40, 3742), (x, y0 + towards * 24, 3724), (x, y0 + towards * 8, 3736)], 4, 7, 5)
    # Red holder beside the second door, with its rolled papers.
    face = end(True)
    collar_y = FRONT_WALL + 60
    spindle(mesh, "extinguisher_paint", (-700, collar_y, 2760), (-700, collar_y, 2960), [(0, 50), (4, 56), (196, 56), (200, 56)], 26)
    spindle(mesh, "cab_paper", (-690, collar_y, 2800), (-690, collar_y, 3040), [(0, 30), (240, 30)], 18)
    face.box(mesh, PIPE, (-720, -680), (2800, 2900), 8)
    # Box with its amber lamp, at the corner of the first post.
    chamfered_box(mesh, CABINET, (1262, 1352), (FRONT_WALL, FRONT_WALL + 78), (2712, 2812), 5)
    spindle(mesh, "amber_glass", (1306, FRONT_WALL + 76, 2764), (1306, FRONT_WALL + 94, 2764), [(0, 17), (10, 16), (16, 9)], 20)


def outside(mesh, level):
    """What the driver sees of the cab through its windows: visors and exhaust ducts."""
    cab_shell.roof(mesh, 1)
    cab_shell.stacks(mesh, 1)
    del level


def room(level):
    mesh = FacetMesh()
    walls(mesh, level)
    ceiling(mesh, level)
    floor(mesh, level)
    door(mesh, True, level)
    door(mesh, False, level)
    for x, y in STOOLS:
        stool(mesh, x, y, level)
    brake_valve(mesh, level)
    heater(mesh, level)
    for side in SIDES:
        radiator(mesh, side, level)
    cabinet(mesh, level)
    hand_brake(mesh, level)
    extinguishers(mesh, level)
    front_wall_pipes(mesh, level)
    return mesh


__all__ = ["across", "collar", "disc", "outside", "room"]
