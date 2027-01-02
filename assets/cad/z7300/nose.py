"""Nose of both cars: corner sheets, leaning front with its windscreen in a dark field, lamps, step, and the cap over it.

A point of the front is placed from (x, z). `depth` goes inwards, along the train.
"""

from shapely.geometry import LineString, Polygon
from shapely.geometry.polygon import orient

from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.cab_shapes import inset
from ..z27500.detail_shapes import across, bolts, rod, spindle, tube
from .dimensions import *

RED, FIELD, RUBBER, SHADOW, SEAM, STEEL, FRAME = "z2_red", "z2_surround", "z2_rubber", "z2_shadow", "z2_seam", "z2_steel", "z2_frame"
HEAD, TAIL = (1075, 1705), (728, 1702)
HEAD_RADIUS, TAIL_RADIUS = 150, 108
GLASS_INSET = 46
SLOT = (1078, 2340, 2458)
# Left out of the front: each car has its own number there, see `number_plate`.
PLATE = (-330, 330, 1555, 1862)
WIPER_PIVOT = (609, 3545)


def front_face_():
    """Front face, flush with the red sheets."""
    return Face(lambda x, z, depth=0: (x, place(front(z)) + depth, z))


def sunk(z):
    """The dark field of the windscreen is set back, the more the higher."""
    return 42 * min(1, max(0, (z - 2330) / 700))


def field_face():
    return Face(lambda x, z, depth=0: (x, place(front(z)) + sunk(z) + depth, z))


def outline(distance=0):
    """Whole edge of the front, counter-clockwise, moved inwards."""
    half = [(1350, APRON_BOTTOM), (1350, KNEE), *FRONT_OUTLINE]
    points = half + [(-x, z) for x, z in half[::-1] if x]
    if not distance:
        return points
    # The foot stays at its height.
    return [(x, APRON_BOTTOM if old == APRON_BOTTOM else z) for (x, z), (_, old) in zip(inset(points, distance), points)]


def field_shape():
    half = [(0, 2308), (1000, 2308), (1130, 2380), (1232, 2520), (1284, 2760), (1268, 3120), (1215, 3330), (1100, 3470), (930, 3548), (560, 3582), (0, 3590)]
    return Polygon(half + [(-x, z) for x, z in half[::-1] if x]).buffer(0)


def pane(way, shrink=0):
    """One of both windscreens, by the outer edge of its rubber."""
    points = [(68, 2502), (1196, 2502), (1172, 3190), (945, 3456), (68, 3484)]
    shape = Polygon([(way * x, z) for x, z in points]).buffer(-shrink)
    return rounded(shape, 105 - shrink * 0.6, finely(4, 8))


def recess_shape():
    """Long hollow of the corner sheet, with its upright handrail: in (s, z)."""
    return rounded(Polygon([(287, 1800), (404, 1800), (556, 2380), (437, 2380)]), 42, finely(3, 6))


def corner_place(way):
    """Sheet between the joint with the body and the front edge, from (s, z)."""

    def place_(s, z, depth=0):
        last, first = joint(z), front(z) + EDGE_RADIUS
        share = min(1, max(0, (last - s) / max(last - first, 1)))
        share = share * share * (3 - 2 * share) * 0.25 + share * 0.75
        x = half_width(z) + (1350 - half_width(z)) * share
        return (way * (x - depth), place(s), z)

    return Face(place_, way < 0)


def corner(mesh, way, level):
    face = corner_place(way)
    edge = [z for z in (1207, 1800, KNEE, 2400, 2558, 3240)]
    shape = Polygon([(joint(1207), 1207), *((front(z) + EDGE_RADIUS, z) for z in edge), (joint(WALL_TOP), WALL_TOP), (joint(2558), 2558)]).buffer(0)
    hole = recess_shape()
    marks = [] if detail_shapes.is_lean else [("z2_red_mark", part) for part in corner_marks()]
    face.sheet(mesh, RED, shape, [hole] if level == 0 else [], marks, rows=(*edge[1:-1], 1550, 2200, 2900))
    if level:
        return
    opening(mesh, face, RED, hole, 60, "z2_red_mark")
    low, high = face.place(345, 1838, 6), face.place(480, 2336, 6)
    rod(mesh, RED, low, high, 13, 8)
    # Joint with the body.
    if not detail_shapes.is_lean:
        line_ = LineString([(joint(z) - 3, z) for z in (1210, 1800, 2400, 2558, 3236)]).buffer(3.5, cap_style="flat")
        face.sheet(mesh, SEAM, line_, depth=-0.8, rows=edge[1:-1])


def corner_marks():
    from .livery import lattice

    marks = lattice(-200, 1100, 1250, 3240)
    zone = Polygon([(joint(1250) - 12, 1250), (front(1250) + 120, 1250), (front(1993) + 120, 1993), (front(3200) + 120, 3200), (joint(3200) - 12, 3200), (joint(2558) - 12, 2558)])
    return [part for part in getattr(marks.intersection(zone.buffer(0)), "geoms", [])]


def edge_strip(mesh, level):
    """Soft edge all around the front, from the corner sheets to the face."""
    steps = 1 if level == 2 else 2 if level else finely(4, 8)
    rings = []
    for k in range(steps + 1):
        t = math.pi / 2 * k / steps
        points = outline(EDGE_RADIUS * (1 - math.cos(t)) + 0.001)
        rings.append([(x, place(front(z)) + EDGE_RADIUS * (1 - math.sin(t)), z) for x, z in points])
    count = len(rings[0])
    for a, b in zip(rings, rings[1:]):
        for k in range(count - 1):
            # Counter-clockwise from the lower left corner of the train: not along the foot.
            mesh.patch(RED, [a[k], a[k + 1], b[k + 1], b[k]])
    return rings[0], outline(EDGE_RADIUS + 0.001)


def cap(mesh, ring, level):
    """Roof of the nose, from the front edge back to the joint."""
    count = len(FRONT_OUTLINE)
    for way in SIDES:
        low = [(way * x, y, z) for x, y, z in ring[2 : 2 + count]]
        high = [(way * x, place(joint(z)), z) for x, z in ROOF]
        for k in range(count - 1):
            points = [low[k], low[k + 1], high[k + 1], high[k]]
            for triangle in ([points[0], points[1], points[2]], [points[0], points[2], points[3]]):
                facing(mesh, RED, triangle, (way * (1 if k < 4 else 0.2), -0.3, 1))


def face_sheet(mesh, level):
    """Front with everything cut in it."""
    face, field = front_face_(), field_face()
    shape = Polygon(outline(EDGE_RADIUS + 0.001)).buffer(0)
    # Between both feet the apron is open.
    middle = [(-742, APRON_BOTTOM - 200), (742, APRON_BOTTOM - 200), (742, 1255), (648, APRON_MIDDLE), (-648, APRON_MIDDLE), (-742, 1255)]
    hollow, windows = field_shape(), [pane(way) for way in SIDES]
    lamps = [disc(way * x, z, radius, 5 if level == 0 else 2) for way in SIDES for (x, z), radius in ((HEAD, HEAD_RADIUS), (TAIL, TAIL_RADIUS))]
    plate = [line(*PLATE)]
    if level == 2:
        sheet = Sheet(RED, shape).paint(FIELD, hollow)
        sheet.cut(Polygon(middle), *plate, *(window.buffer(-GLASS_INSET) for window in windows)).build(mesh, lambda x, z: face.place(x, z, 0), (KNEE,))
        return
    face.sheet(mesh, RED, shape, [Polygon(middle), hollow, *lamps, *plate], rows=(KNEE,))
    # Dark field, its step and its panes.
    slot = rounded(line(-SLOT[0], SLOT[0], SLOT[1], SLOT[2]), 26, 2)
    ring = list(hollow.exterior.coords)[:-1]
    ring = ring if hollow.exterior.is_ccw else ring[::-1]
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mesh.patch(FIELD, [face.place(*a), face.place(*b), field.place(*b), field.place(*a)])
    field.sheet(mesh, FIELD, hollow, [*(window.buffer(-GLASS_INSET + 4) for window in windows), *([slot] if level == 0 else [])], rows=(2400, 2600, 3030))
    for window in windows:
        frame_rubber(mesh, field, window, level)
    if level == 0:
        # Air intake below the windscreens, with its two bars.
        opening(mesh, field, SHADOW, slot, 55, SHADOW)
        for z in (2378, 2420):
            rod(mesh, FRAME, field.place(-SLOT[0] + 14, z, 6), field.place(SLOT[0] - 14, z, 6), 9, 6)
        field.box(mesh, FIELD, (-16, 16), (SLOT[1], SLOT[2]), 8, 20)
    for way in SIDES:
        lamp(mesh, face, way, level)


def frame_rubber(mesh, face, window, level):
    """Thick rubber around a windscreen, and the side of the opening down to the glass."""
    inner = window.buffer(-GLASS_INSET)
    if level:
        face.sheet(mesh, RUBBER, window.difference(inner), depth=-10, rows=(2600, 3030))
        return
    lip, seat = window.buffer(-9), inner.buffer(7)
    face.sheet(mesh, RUBBER, lip.difference(seat), depth=-22, rows=(2600, 3030))
    bridge(mesh, face, RUBBER, window, 0, lip, -22, True)
    bridge(mesh, face, RUBBER, inner, 30, seat, -22, False)


def bridge(mesh, face, paint, shape, depth, other, other_depth, is_outer):
    """Skin between two outlines that do not have the same number of points."""
    near, far = (orient(one).exterior for one in (shape, other))
    count = max(len(near.coords), len(far.coords)) - 1
    offset = far.project(near.interpolate(0)) / far.length
    a = [near.interpolate(k / count, normalized=True) for k in range(count)]
    b = [far.interpolate((offset + k / count) % 1, normalized=True) for k in range(count)]
    for k in range(count):
        j = (k + 1) % count
        points = [face.place(a[k].x, a[k].y, depth), face.place(a[j].x, a[j].y, depth), face.place(b[j].x, b[j].y, other_depth), face.place(b[k].x, b[k].y, other_depth)]
        mesh.patch(paint, points if is_outer else points[::-1])


def lamp(mesh, face, way, level):
    """Hollow, bright flange with its hooks, ring. The lenses are in `lenses`."""
    sides = 8 if level else finely(20, 48)
    for (x, z), hole, is_head in ((HEAD, HEAD_RADIUS, True), (TAIL, TAIL_RADIUS, False)):
        x *= way

        def rings(profile):
            for paint, (r0, d0), (r1, d1) in profile:
                a, b = ([face.place(x + r * math.cos(math.tau * k / sides), z + r * math.sin(math.tau * k / sides), d) for k in range(sides)] for r, d in ((r0, d0), (r1, d1)))
                for k in range(sides):
                    j = (k + 1) % sides
                    mesh.patch(paint, [a[k], a[j], b[j], b[k]])

        if is_head:
            profile = [(RED, (hole, 0), (134, 44)), (STEEL, (134, 44), (134, 18)), (STEEL, (134, 18), (112, 16)), (STEEL, (112, 16), (110, -2)), (STEEL, (110, -2), (92, -10)), (STEEL, (92, -10), (86, 2))]
        else:
            profile = [(RED, (hole, 0), (92, 36)), (STEEL, (92, 36), (90, 4)), (STEEL, (90, 4), (80, 0)), (STEEL, (80, 0), (77, 8))]
        rings([(paint, a, b) for paint, a, b in profile] if level == 0 else [(RED, (hole, 0), (134 if is_head else 92, 20)), (STEEL, (134 if is_head else 92, 20), (86 if is_head else 77, 4))])
        if level or not is_head:
            continue
        for degrees in (90, 14, 322, 236, 192):
            t = math.radians(degrees if way > 0 else 180 - degrees)
            a, b = (face.place(x + r * math.cos(t), z + r * math.sin(t), d) for r, d in ((104, -12), (152, -4)))
            rod(mesh, STEEL, a, b, 9, 5)
        if not detail_shapes.is_lean:
            bolts(mesh, STEEL, [face.place(x + 123 * math.cos(math.tau * k / 8 + 0.3), z + 123 * math.sin(math.tau * k / 8 + 0.3), 17) for k in range(8)], (0, -1, 0), 14, 7, washer=False)


def lenses(level):
    """Glass of the lamps, which the engine lights."""
    mesh, face, count = FacetMesh(), front_face_(), (20, 8, 6)[level]
    for way in SIDES:
        for (x, z), paint, profile in ((HEAD, "headlight", ((87, 3), (60, -6), (30, -11), (4, -12))), (TAIL, "tail_light", ((78, 8), (50, 1), (20, -2), (4, -3)))):
            rings = [[face.place(way * x + r * math.cos(math.tau * k / count), z + r * math.sin(math.tau * k / count), d) for k in range(count)] for r, d in profile]
            for a, b in zip(rings, rings[1:]):
                for k in range(count):
                    j = (k + 1) % count
                    mesh.patch(paint, [a[k], a[j], b[j], b[k]])
            mesh.polygon(paint, rings[-1])
    return mesh


def ledge(mesh, level):
    """Step below the lamps, its two lantern brackets, and the netting of the apron."""
    y0, y1 = place(FRONT_FOOT - 92), place(FRONT_FOOT) + 2
    z = 1470
    mesh.box(RED, (-1310, 1310), (y0, y0 + 14), (z - 16, z + 16))
    mesh.box(RED, (-1310, 1310), (y0 + 14, y1), (z - 8, z + 4))
    if level:
        return
    for way in SIDES:
        mesh.box(RED, across(way, 1296, 1310), (y0 + 14, y1), (z - 16, z + 30))
        mesh.box(RED, across(way, 505, 585), (y0 - 14, y0 + 30), (z - 44, z + 20))
        # Tube for the lantern, leaning outwards.
        a, b = (way * 1276, place(FRONT_FOOT - 42), 1490), (way * 1352, place(FRONT_FOOT - 42), 1735)
        spindle(mesh, RED, a, b, [(0, 17), (math.dist(a, b), 17)], 8)
        facing(mesh, RED, [(way * 1290, place(FRONT_FOOT - 26), 1500), (way * 1330, place(FRONT_FOOT - 20), 1500), (way * 1350, place(FRONT_FOOT - 20), 1720), (way * 1316, place(FRONT_FOOT - 26), 1720)], (0, -1, 0))
    if detail_shapes.is_lean:
        return
    for k in range(86):
        x = -1290 + k * 30
        for shift, y in ((0, y0 + 24), (15, y0 + 52)):
            mesh.box("z2_red_mark", (x + shift, x + shift + 20), (y, y + 12), (z + 4, z + 9), without=("bottom",))
    face = front_face_()
    for way in SIDES:
        # Expanded metal over the lower part of the apron.
        zone = Polygon([(way * 760, 1262), (way * 1215, 1262), (way * 1215, 1440), (way * 690, 1440), (way * 690, 1372)]).buffer(0)
        face.sheet(mesh, "z2_red_mark", zone, depth=-0.8)
        for k in range(-8, 26):
            for lean in (1, -1):
                strip = LineString([(way * (640 + k * 42), 1250), (way * (640 + k * 42 + lean * 200), 1450)]).buffer(4).intersection(zone)
                if not strip.is_empty:
                    face.sheet(mesh, RED, strip, depth=-2.4) if strip.geom_type == "Polygon" else None


def apron_sides(mesh, level):
    """Inner sides of the apron, and the plate behind it: seen around the coupler."""
    y = place(FRONT_FOOT)
    corners = [(742, 1207), (742, 1255), (648, APRON_MIDDLE)]
    for way in SIDES:
        for (x0, z0), (x1, z1) in zip(corners, corners[1:]):
            facing(mesh, RED, [(way * x0, y, z0), (way * x1, y, z1), (way * x1, y + 240, z1), (way * x0, y + 240, z0)], (-way, 0, -0.4))
        facing(mesh, RED, [(way * 742, y, 1207), (way * 1295, y, 1207), (way * 1295, y + 240, 1207), (way * 742, y + 240, 1207)], (0, 0, -1))
    facing(mesh, SHADOW, [(-648, y, APRON_MIDDLE), (648, y, APRON_MIDDLE), (648, y + 240, APRON_MIDDLE), (-648, y + 240, APRON_MIDDLE)], (0, 0, -1))


def nose(level):
    mesh = FacetMesh()
    for way in SIDES:
        corner(mesh, way, level)
    ring, _ = edge_strip(mesh, level)
    cap(mesh, ring, level)
    face_sheet(mesh, level)
    if level < 2:
        ledge(mesh, level)
        apron_sides(mesh, level)
    return mesh


def number_plate(level, car):
    """Part of the front between the lamps: the only one that differs."""
    mesh, face = FacetMesh(), front_face_()
    face.sheet(mesh, RED, line(*PLATE))
    return mesh


def glass(level):
    """Both windscreens."""
    mesh, face = FacetMesh(), field_face()
    for way in SIDES:
        face.sheet(mesh, "z2_glass", pane(way, GLASS_INSET - 3), depth=24, rows=(2600, 3030))
    return mesh


def wiper_axis():
    """Out of the glass, in the axes of the model."""
    length = math.hypot(1, LEAN)
    return (0, -1 / length, LEAN / length)


def wiper(level, way):
    """Arm with its second rod, and the blade, parked as on the photos. Origin: the pivot, on the glass."""
    mesh, face = FacetMesh(), field_face()
    x0, z0 = way * WIPER_PIVOT[0], WIPER_PIVOT[1]
    origin = face.place(x0, z0)
    at = lambda x, z, out: tuple(a - b for a, b in zip(face.place(x0 + x, z, -out), origin))
    # Towards the middle of the train.
    joint_ = (-way * 235, 3235)
    if level == 2:
        mesh.bar("wiper_arm", [at(0, z0, 46), at(*joint_, 40)], 22, 3)
        return mesh
    spindle(mesh, "wiper_arm", at(0, z0, -4), at(0, z0, 66), [(0, 30), (30, 30), (34, 20), (70, 17)], 10)
    for shift, radius in ((-13, 6), (13, 9)):
        tube(mesh, "wiper_arm", [at(shift, z0 - 8, 52), at(joint_[0] * 0.5 + shift, (z0 + joint_[1]) / 2, 58), at(joint_[0] + shift * 0.6, joint_[1], 46)], radius, 6, 2)
    blade = (-way * 232, 3425), (-way * 238, 2980)
    tube(mesh, "wiper_arm", [at(*blade[0], 30), at(*joint_, 44), at(*blade[1], 30)], 7, 5, 3)
    mesh.bar("z2_rubber", [at(*blade[0], 20), at(*blade[1], 20)], 16, 5)
    if level == 0:
        tube(mesh, "hose_rubber", [at(way * 20, z0 + 12, 30), at(way * 64, z0 + 44, 74), at(way * 104, z0 + 22, 60), at(way * 110, z0 - 24, 4)], 5, 5, 4)
    return mesh


__all__ = [name for name in dir() if not name.startswith("_")]
