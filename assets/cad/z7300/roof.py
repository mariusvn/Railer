"""Roof of both cars: ribbed sheets, red slopes, cooling unit of the cab, lamps box, rheostats, walkways, pantograph."""

from ..bb26000 import pantographs as single_arm
from ..bb26000.roof import insulator
from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, rod, spindle, tube
from .dimensions import *

SKIN, RED, GREY, MACHINE, GUARD, SHADOW, SEAM = "z2_roof", "z2_red", "z2_wall_grey", "z2_machine", "z2_guard", "z2_shadow", "z2_seam"
TOP = ROOF[-1][1]
END = BODY_END - 60
CUTS = (8700, 16700)
# Hinge of the pantograph: its elbow points to the cab.
HINGE = (place(20760), 4000)
RHEOSTATS = (3760, 18760)
WALKWAY = (930, 1024)


def sheets(mesh, level):
    """Skin, from the joint with the nose to the inner end, in three lengths."""
    points = ROOF if level < 2 else (ROOF[0], ROOF[3], ROOF[5], ROOF[6])
    for way in SIDES:
        for (x0, z0), (x1, z1) in zip(points, points[1:]):
            stops = (None, *CUTS, END) if level == 0 else (None, END)
            paint = RED if z1 <= 3650 else SKIN
            for k, (first, last) in enumerate(zip(stops, stops[1:])):
                a, b = (place(joint(z0)), place(joint(z1))) if first is None else (place(first + 0.05), place(first + 0.05))
                points_ = [(way * x0, a, z0), (way * x1, b, z1), (way * x1, place(last), z1), (way * x0, place(last), z0)]
                facing(mesh, paint, points_, (way, 0, 1))
    if detail_shapes.is_lean or level:
        return
    # Mouldings of the red slope, then the ribs of the top.
    for way in SIDES:
        for x in (1338, 1236, 1092):
            ridge(mesh, RED, way * x, 46, 15, 1120, 24560)
        for k in range(9):
            ridge(mesh, SKIN, way * (60 + 112 * k), 46, 16, 1130, 24640)
        for s in CUTS:
            for (x0, z0), (x1, z1) in zip(ROOF, ROOF[1:]):
                facing(mesh, SEAM, [(way * x0, place(s) - 4, z0 + 0.8), (way * x1, place(s) - 4, z1 + 0.8), (way * x1, place(s) + 4, z1 + 0.8), (way * x0, place(s) + 4, z0 + 0.8)], (way, 0, 1))


def ridge(mesh, paint, x, width, height, s0, s1):
    """Pressed moulding along the roof."""
    way = 1 if x >= 0 else -1
    low, high = abs(x) - width / 2, abs(x) + width / 2
    a = [(way * v, z) for v, z in ((low, roof_height(low)), (low + 10, roof_height(low + 10) + height), (high - 10, roof_height(high - 10) + height), (high, roof_height(high)))]
    for (x0, z0), (x1, z1) in zip(a, a[1:]):
        facing(mesh, paint, [(x0, place(s0), z0), (x1, place(s0), z1), (x1, place(s1), z1), (x0, place(s1), z0)], (way * (z0 - z1), 0, way * (x1 - x0)))


def lid(mesh, paint, rings):
    """Closed box through rectangles: (half width, first, last, height)."""
    loft(mesh, paint, [[(-x, place(a), z), (x, place(a), z), (x, place(b), z), (-x, place(b), z)] for x, a, b, z in rings])


def cooling_unit(mesh, level):
    """Air conditioning of the cab: sloping sides, each with a fan and a grille, on a slotted frame."""
    base, low, high = 3700, 3855, 4196
    lid(mesh, SHADOW, [(585, 1470, 2500, base), (585, 1470, 2500, low - 30)])
    lid(mesh, MACHINE, [(560, 1490, 2490, low - 30), (555, 1490, 2490, low), (425, 1510, 2470, high)])
    lid(mesh, "z2_roof_grey", [(452, 1490, 2490, high), (452, 1490, 2490, high + 22)])
    if level:
        return
    for way in SIDES:
        for s in (1500, 1735, 1970, 2205, 2440):
            chamfered_box(mesh, SHADOW, across(way, 560, 606), (place(s), place(s + 60)), (base - 40, low - 20), 4)
        chamfered_box(mesh, SHADOW, across(way, 540, 612), (place(1470), place(2500)), (low - 44, low - 18), 4)
        slope = lambda a, b, depth=0, way=way: (way * (555 - (b - low) * 130 / (high - low) - depth * 0.935), a, b - depth * 0.356)
        face = Face(slope, way < 0)
        centre = (place(2170), (low + high) / 2 + 2)
        sides = finely(16, 40)
        # Fan behind its guard, then the filter.
        face.plate(mesh, "z2_frame", disc(*centre, 158, finely(4, 10)).difference(disc(*centre, 136, finely(4, 10))), 14)
        face.sheet(mesh, SHADOW, disc(*centre, 136, finely(4, 10)), depth=-3)
        for radius in (45, 80, 112) if detail_shapes.is_lean else (30, 48, 66, 84, 102, 120):
            ring = [slope(centre[0] + radius * math.cos(math.tau * k / sides), centre[1] + radius * math.sin(math.tau * k / sides), -12) for k in range(sides + 1)]
            detail_shapes.swept(mesh, "z2_steel", ring, [3.5] * len(ring), 3)
        for k in range(4):
            t = math.tau * (k + 0.5) / 8
            rod(mesh, "z2_steel", slope(centre[0] - 140 * math.cos(t), centre[1] - 140 * math.sin(t), -14), slope(centre[0] + 140 * math.cos(t), centre[1] + 140 * math.sin(t), -14), 4, 4)
        grille = line(place(1560), place(1940), low + 30, high - 24)
        face.plate(mesh, "z2_frame", grille.buffer(16).difference(grille), 10)
        face.sheet(mesh, "z2_guard", grille, depth=-2)
        if not detail_shapes.is_lean:
            for k in range(1, 22):
                face.box(mesh, "z2_frame", (place(1560) + k * 17 - 2.5, place(1560) + k * 17 + 2.5), (low + 30, high - 24), 4, -2)
            for k in range(1, 15):
                face.box(mesh, "z2_frame", (place(1560), place(1940)), (low + 30 + k * 18.5, low + 35 + k * 18.5), 4, -2)
    if not detail_shapes.is_lean:
        bolts(mesh, "z2_steel", [(x, place(s), high + 22) for x in (-420, 420) for s in (1530, 1850, 2150, 2450)], (0, 0, 1), 20, 8, washer=False)


def lamp_box(mesh, level):
    """Open box ahead of the cooling unit, with the two horns behind their round covers."""
    low, high, first, last = 3690, 4168, 985, 1445
    for way in SIDES:
        outline = [(place(first + 60), low), (place(last), low), (place(last), high), (place(first - 30), high), (place(first - 62), high - 70)]
        for x, paint, out in ((352, "z2_roof_grey", 1), (336, SHADOW, -1)):
            facing(mesh, paint, [(way * (x + (4150 - z) * 0.2), y, z) for y, z in outline], (way * out, 0, 0))
        rim = [(way * (x + (4150 - z) * 0.2), y, z) for x in (352, 336) for y, z in outline]
        for a, b in ((4, 0), (3, 4)):
            facing(mesh, "z2_roof_grey", [rim[a], rim[b], rim[b + 5], rim[a + 5]], (0, -1, 0.1))
    roof_ = [(-352, high), (-290, high + 28), (290, high + 28), (352, high)]
    for (x0, z0), (x1, z1) in zip(roof_, roof_[1:]):
        for drop, paint, out in ((0, "z2_roof_grey", 1), (14, SHADOW, -1)):
            facing(mesh, paint, [(x0, place(first - 62), z0 - drop), (x1, place(first - 62), z1 - drop), (x1, place(last), z1 - drop), (x0, place(last), z0 - drop)], ((x0 + x1) * 0.1 * out, 0, out * 400))
        facing(mesh, "z2_roof_grey", [(x0, place(first - 62), z0 - 14), (x1, place(first - 62), z1 - 14), (x1, place(first - 62), z1), (x0, place(first - 62), z0)], (0, -1, 0))
    facing(mesh, SHADOW, [(-440, place(last - 130), low), (440, place(last - 130), low), (340, place(last - 130), high), (-340, place(last - 130), high)], (0, -1, 0))
    facing(mesh, "z2_roof_grey", [(-445, place(last), low), (445, place(last), low), (352, place(last), high), (-352, place(last), high)], (0, 1, 0))
    mesh.box("z2_roof_grey", (-14, 14), (place(first + 20), place(last - 130)), (low, high + 12), without=("bottom", "top"))
    if level:
        return
    sides = finely(12, 28)
    for x, z in ((-210, 3985), (210, 3985)):
        spindle(mesh, "z2_guard", (x, place(1010), z), (x, place(1310), z), [(0, 92), (8, 96), (22, 92), (24, 30), (130, 26), (300, 34)], sides + 6)
    # Horn of the train radio, on the top.
    spindle(mesh, "z2_guard", (40, place(1230), high + 26), (40, place(1230), high + 96), [(0, 46), (18, 44), (52, 24), (70, 18)], 10)


def walkways(mesh, level):
    """Gratings on both edges of the roof of the motor car, each behind an upright plate."""
    spans = ((2600, 10900), (10930, 19300), (19330, 22150), (22420, 24050))
    for way in SIDES:
        for a, b in spans if level < 2 else ((2600, 24050),):
            x0, x1 = WALKWAY
            z = TOP + 30
            edge = across(way, x1 - 10, x1)
            mesh.box(GREY, edge, (place(a), place(b)), (3590, z + 62), without=("bottom",))
            mesh.box(SHADOW if detail_shapes.is_lean else GREY, across(way, x0, x1 - 10), (place(a), place(b)), (z - 26, z))
            if detail_shapes.is_lean or level:
                continue
            for k in range(int((b - a) / 44)):
                mesh.box(SEAM, across(way, x0 + 8, x1 - 18), (place(a + 12 + 44 * k), place(a + 30 + 44 * k)), (z, z + 7), without=("bottom",))
    for a, b in ((23500, 23760), (23800, 24060)) if level < 2 else ():
        mesh.box(GREY, (-WALKWAY[0], WALKWAY[0]), (place(a), place(b)), (TOP + 4, TOP + 32))


def rheostats(mesh, level):
    """Starting and braking resistors under a long guard: a flat top, two sloping grilles, boxes and slats below."""
    first, last = RHEOSTATS
    section = [(925, 4128), (925, 4165), (455, 4352), (0, 4362)]
    modules = 10
    pitch = (last - first) / modules
    for way in SIDES:
        for index, ((x0, z0), (x1, z1)) in enumerate(zip(section, section[1:])):
            a, b = place(first), place(last)
            facing(mesh, GUARD, [(way * x0, a, z0), (way * x1, a, z1), (way * x1, b, z1), (way * x0, b, z0)], (way * (1 if index == 0 else 0.3), 0, 0 if index == 0 else 1))
        # What is seen behind the slats, and the floor of the cage.
        facing(mesh, SHADOW, [(way * 800, place(first), 3670), (way * 800, place(last), 3670), (way * 800, place(last), 4150), (way * 800, place(first), 4150)], (way, 0, 0))
        mesh.box(GREY, across(way, 860, 930), (place(first), place(last)), (3846, 3880))
        facing(mesh, SHADOW, [(way * 925, place(first), 4127), (way * 925, place(last), 4127), (way * 790, place(last), 4127), (way * 790, place(first), 4127)], (0, 0, -1))
        # Closed ends.
        for s0, s1 in ((first - 4, first + 46), (last - 46, last + 4)):
            mesh.box(GREY, across(way, 790, 938), (place(s0), place(s1)), (3846, 4150))
        if level == 2:
            continue
        for k in range(modules):
            s0, s1 = first + k * pitch + 50, first + (k + 1) * pitch - 50
            if k % 2 == (0 if way > 0 else 1):
                x = 872
                mesh.box("z2_resistor", across(way, 800, x), (place(s0), place(s1)), (3890, 4118), without=("bottom",))
                count = finely(9, 22)
                for j in range(count):
                    y = place(s0) + (j + 0.25) * (s1 - s0) / count
                    mesh.box("z2_resistor", across(way, x - 2, x + 24), (y, y + (s1 - s0) / count * 0.5), (3900, 4108), without=("bottom", "left" if way < 0 else "right"))
            elif level == 0:
                count = 14
                for j in range(count):
                    y = place(s0) + (j + 0.3) * (s1 - s0) / count
                    mesh.box(GUARD, across(way, 850, 886), (y, y + 34), (3880, 4130), without=("bottom", "top"))
            mesh.box(GREY, across(way, 840, 938), (place(s1 + 10), place(s1 + 90)), (3880, 4150), without=("bottom",))
    if not detail_shapes.is_lean:
        # Wire netting of the slopes and its frames.
        for way in SIDES:
            at = lambda y, t, lift=0, way=way: (way * (925 + (455 - 925) * t), y, 4165 + (4352 - 4165) * t + lift)
            for k in range(modules):
                a, b = place(first + k * pitch + 60), place(first + (k + 1) * pitch - 60)
                facing(mesh, SHADOW, [at(a, 0.16, 1), at(b, 0.16, 1), at(b, 0.95, 1), at(a, 0.95, 1)], (way * 0.3, 0, 1))
                top = lambda x: 4363.5 - 10 * x / 455
                netting(mesh, [(way * 436, a, top(436)), (way * 436, b, top(436)), (way * 26, b, top(26)), (way * 26, a, top(26))], (0, 0, 1))
                for j in range(1, 24):
                    y = a + (b - a) * j / 24
                    facing(mesh, GUARD, [at(y - 5, 0.16, 5), at(y + 5, 0.16, 5), at(y + 5, 0.95, 5), at(y - 5, 0.95, 5)], (way * 0.3, 0, 1))
                for j in range(1, 7):
                    t = 0.16 + 0.79 * j / 7
                    facing(mesh, GUARD, [at(a, t - 0.01, 6), at(b, t - 0.01, 6), at(b, t + 0.01, 6), at(a, t + 0.01, 6)], (way * 0.3, 0, 1))
        for k in range(modules + 1):
            y = place(first + k * pitch)
            facing(mesh, SEAM, [(-450, y - 4, 4363), (450, y - 4, 4363), (450, y + 4, 4363), (-450, y + 4, 4363)], (0, 0, 1))
    # Sloping cages at both ends, of wire netting.
    for s, out in ((first, -560), (last, 560)):
        y0, y1 = place(s), place(s + out)
        high, low = [(-925, 4165), (-455, 4352), (455, 4352), (925, 4165)], [(-905, 3960), (-430, 3960), (430, 3960), (905, 3960)]
        for (a, b), (c, d) in zip(zip(high, high[1:]), zip(low, low[1:])):
            netting(mesh, [(a[0], y0, a[1]), (b[0], y0, b[1]), (d[0], y1, d[1]), (c[0], y1, c[1])], (0, out, 400))
        for way in SIDES:
            netting(mesh, [(way * 925, y0, 4165), (way * 905, y1, 3960), (way * 905, y1, 3700), (way * 925, y0, 3700)], (way, 0, 0))
        netting(mesh, [(-905, y1, 3960), (905, y1, 3960), (905, y1, 3700), (-905, y1, 3700)], (0, out, 0))


def netting(mesh, corners, direction):
    """Frame filled with wires. The game model has their picture on a plain sheet."""
    if detail_shapes.is_lean:
        facing(mesh, GUARD, corners, direction)
        return
    a, b, c, d = corners
    length = math.hypot(*direction)
    lift = lambda point, h: tuple(p + h * v / length for p, v in zip(point, direction))
    at = lambda u, v, h: lift(tuple((1 - v) * ((1 - u) * p + u * q) + v * ((1 - u) * s + u * r) for p, q, r, s in zip(a, b, c, d)), h)
    facing(mesh, SHADOW, corners, direction)
    wide, high = (math.dist(a, b) + math.dist(c, d)) / 2, (math.dist(a, d) + math.dist(b, c)) / 2
    for count, size, is_across in ((round(wide / 42), wide, True), (round(high / 42), high, False)):
        for k in range(count + 1):
            half = (20 if k in (0, count) else 4) / size
            low, top = max(0, k / count - half), min(1, k / count + half)
            points = [at(low, 0, 2), at(top, 0, 2), at(top, 1, 2), at(low, 1, 2)] if is_across else [at(0, low, 3), at(1, low, 3), at(1, top, 3), at(0, top, 3)]
            facing(mesh, GUARD, points, direction)


def electrical(mesh, level):
    """Around the pantograph: the post of the cable, the surge arrester in its grey box, the drive cylinder."""
    if level == 2:
        return
    chamfered_box(mesh, "z2_roof_grey", (560, 900), (place(21560), place(21960)), (TOP - 20, TOP + 40), 6)
    chamfered_box(mesh, "z2_roof_grey", (600, 860), (place(21600), place(21920)), (TOP + 40, TOP + 205), 6)
    chamfered_box(mesh, "z2_roof_grey", (585, 875), (place(21585), place(21935)), (TOP + 205, TOP + 222), 4)
    for x, s, height, radius in ((560, 21180, 170, 110), (520, 21480, 92, 100)):
        insulator(mesh, x, place(s), TOP - 10, TOP + height, radius, 2, "white_insulator", level)
    chamfered_box(mesh, GREY, (-820, -560), (place(22900), place(23330)), (TOP - 10, TOP + 190), 8)
    chamfered_box(mesh, GREY, (-850, -530), (place(22870), place(23360)), (TOP + 190, TOP + 214), 5)
    if level == 0:
        tube(mesh, "rubber", [(560, place(21180), TOP + 172), (530, place(21300), TOP + 200), (520, place(21420), TOP + 150), (520, place(21470), TOP + 96)], 14, 7, 5)
        tube(mesh, "rubber", [(520, place(21480), TOP + 96), (560, place(21560), TOP + 110), (640, place(21590), TOP + 120)], 13, 7, 5)
        tube(mesh, "rubber", [(560, place(21180), TOP + 172), (420, place(21080), TOP + 220), (300, place(20900), TOP + 200)], 13, 7, 5)


def slope_details(mesh, level):
    """Small louvres in the red slopes, near the inner end."""
    if level:
        return
    for way in SIDES:
        x0, x1 = 1330, 1150
        length = math.hypot(x1 - x0, roof_height(x1) - roof_height(x0))
        up = ((x1 - x0) / length, (roof_height(x1) - roof_height(x0)) / length)
        out = (up[1], -up[0])
        face = Face(lambda a, b, depth=0, way=way: (way * (x0 + up[0] * b - out[0] * depth), a, roof_height(x0) + up[1] * b - out[1] * depth), way < 0)
        shape = line(place(22700), place(23040), 0, length)
        face.plate(mesh, RED if way > 0 else "z2_sill", shape, 16)
        if not detail_shapes.is_lean:
            for k in range(7):
                face.sheet(mesh, SHADOW, line(place(22730), place(23010), 20 + k * 30, 32 + k * 30), depth=-16.8)


def roof(level, car):
    mesh = FacetMesh()
    sheets(mesh, level)
    cooling_unit(mesh, level)
    lamp_box(mesh, level)
    slope_details(mesh, level)
    if car == "m":
        walkways(mesh, level)
        rheostats(mesh, level)
        electrical(mesh, level)
    elif level < 2:
        for a, b in ((22300, 22900), (14300, 14700)):
            chamfered_box(mesh, GREY, (-330, 330), (place(a), place(b)), (TOP - 20, TOP + 62), 8)
    return mesh


def pantograph_part(build):
    """Turned to point its elbow to the cab, and moved on its hinge for what does not move with the arms."""
    return lambda level: build(level).half_turned() if level < 3 else None


def pantograph_base(level):
    """In the axes of the car."""
    y, z = single_arm.HINGE
    return single_arm.base(level).moved(0, -y, -z).half_turned().moved(0, *HINGE)


PANTOGRAPH = {"lower_arm": pantograph_part(single_arm.lower_arm), "upper_arm": pantograph_part(single_arm.upper_arm), "head": pantograph_part(single_arm.wide_head)}


def pantograph_places():
    """Of each joint in the axes of the part that carries it, millimetres."""
    (y0, z0), (y1, z1) = single_arm.elbow_offset(), single_arm.head_offset()
    return {"lower_arm": (0, *HINGE), "upper_arm": (0, -y0, z0), "head": (0, -y1, z1)}


def pantograph_keys(heights=(4.6, 5.0, 5.5, 6.0, 6.5)):
    """(height of the strips, angles of the three parts) for vehicle.ron."""
    shift = HINGE[1] - single_arm.HINGE[1]
    rows = [((single_arm.lowered_height() + shift) / 1000, 0, 0, 0)]
    for height in heights:
        lower, upper = single_arm.raised_angles(height * 1000 - shift)
        a, b = lower - single_arm.LOWERED[0], upper - single_arm.LOWERED[1]
        rows.append((height, -a, a + b, -b))
    return rows


if __name__ == "__main__":
    print(pantograph_keys())


def check_joints():
    from .pantograph_joints import JOINTS

    for name, place_ in pantograph_places().items():
        assert math.dist([value / 1000 for value in place_], JOINTS[name]) < 1e-5, (name, place_)


check_joints()
