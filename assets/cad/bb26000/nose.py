"""One end of the locomotive: corner sheets, front face, windows, lamps, hood over the cab.

Modelled at the front (cab 1). The other end is the same one turned by half a turn.
"""

import math

import shapely
from shapely.geometry import Polygon

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolt, bolts, chamfered_box, rod, spindle, tube
from .body import gutter, handrail, small_hatch
from .bent_tube import bent_tube
from .end_equipment import end_equipment
from .locomotive_dimensions import *
from .sheets import ROWS, Sheet, rectangle, reveal, rim, ring_of, rounded, seam

GLASS_DEPTH = 10
SIDES = (-1, 1)
WINDSCREEN = (72, 1134, 2704, 3425)
SLIDING_WINDOW = rectangle(-6712, -6120, 2768, 3284)
QUARTER_WINDOW = Polygon([(-7086, 2768), (-6752, 2768), (-6752, 3284), (-6796, 3284)])
CAB_PANEL = Polygon([(-7478, 2114), (-6055, 2114), (-6055, 3324), (-6800, 3324)])
PANEL = Polygon([(-1100, 2508), (-1114, KNEE + 60), (-1114, 1918), (1114, 1918), (1114, KNEE + 60), (1100, 2508)])
LAMP_BOX = (396, 1106, 1512, 1908)
CHANNEL = (1130, 1188, 1545, 2520)
HEADLIGHT, TAIL_LIGHT = (872, 1700), (616, 1700)
FRONT_ROWS = (KNEE,)
WIPER_PIVOTS = ((560, 3500), (-560, 3500))


def outwards(x, z):
    """Normal of the front face."""
    a, b = front(x, z), front(x, z, -1)
    return tuple(q - p for p, q in zip(a, b))


def left_side(level):
    mesh = FacetMesh()
    outline = [(CAB_JOINT, BODY_BOTTOM), (CAB_JOINT, ROOF_EDGE), *((y, z) for z, y in reversed(CORNER_REAR)), (-5885, BODY_BOTTOM)]
    border = [(y, z) for z, y in CORNER_REAR[1:3]]
    grey = Polygon([(CAB_JOINT + 9, BAND), (-7950, BAND), (border[1][0] - 7, CAP), (CAB_JOINT + 9, CAP)])
    strip = Polygon([border[0], border[1], (border[1][0] + 62, border[1][1]), (border[0][0] + 62, border[0][1])])
    skin = Sheet("paint_light_grey", outline).paint("paint_dark_grey", grey).paint("paint_light_grey", strip)
    skin.paint("paint_orange", rectangle(-9000, 9, CAP, 4000))
    if level == 2:
        skin.paint("window_band", SLIDING_WINDOW).paint("window_band", QUARTER_WINDOW).build(mesh, side, ROWS)
        return mesh
    skin.cut(SLIDING_WINDOW, QUARTER_WINDOW).build(mesh, side, (*ROWS, 3324))
    for window in (SLIDING_WINDOW, QUARTER_WINDOW):
        reveal(mesh, "rubber", window, side, 70)
        rim(mesh, "paint_dark_grey", window, side, 6, 26)
        Sheet("locomotive_glass", window).build(mesh, lambda y, z: side(y, z, GLASS_DEPTH + 12))
    bottom = [(-7746, 790), (-5885, BODY_BOTTOM), (CAB_JOINT, BODY_BOTTOM)]
    for a, b in zip(bottom, bottom[1:]):
        mesh.patch("paint_light_grey", [side(*a, 60), side(*b, 60), side(*b), side(*a)])
    gutter(mesh, -6990, CAB_JOINT)
    if level:
        return mesh
    seam(mesh, side, ring_of(CAB_PANEL), 8, is_closed=True)
    seam(mesh, side, [(CAB_JOINT + 4, 1100), (CAB_JOINT + 4, ROOF_EDGE - 4)], 7)
    seam(mesh, side, [(-6943, GUTTER + 6), (-6990, ROOF_EDGE - 4)], 9)
    seam(mesh, side, [(corner_rear(z) + 5, z) for z in (800, KNEE, 3324, 3740)], 8)
    # Sill and head of the sliding window, and its two panes.
    for low, high, out in ((2744, 2770, 20), (3286, 3312, 16)):
        x = half_width(low)
        chamfered_box(mesh, "horn_aluminium", (x - 2, x + out), (-6722, -6110), (low, high), 4)
    for y in (-6712, -6430, -6420, -6120):
        x0, x1 = half_width(2770) - 16, half_width(3280) - 16
        a, b = (x0, y, 2770), (x1, y, 3282)
        rod(mesh, "window_frame", a, b, 9, 6)
    small_hatch(mesh, -7658, -7469, 1298, 1530, 0)
    door = [(-7462, 846), (-7462, 1186), (corner_rear(1186) + 34, 1186)]
    seam(mesh, side, door, 8)
    if not detail_shapes.is_lean:
        spindle(mesh, "body_seam", side(-7690, 1010), side(-7690, 1010, -4), [(0, 9), (4, 9)], 10, is_open=True)
    handrail(mesh, [(-6846, 2060), (-5976 - 6, 2060)], 0)
    handrail(mesh, [(-6846, 1170), (-5976 - 6, 1170)], 0)
    screws = [(y, z) for y in (-6150, -6450, -6750) for z in (3600,)] + [(-7300, 3010), (-7520, 2660), (-7740, 2260)]
    bolts(mesh, "paint_orange", [side(y, z) for y, z in screws[:3]], (1, 0, 0.4), 13, 4, washer=False)
    return mesh


def corner_ring(z, level):
    """Points (x, y) from the side of the body to the front face, with a soft edge."""
    rear, edge = (half_width(z), corner_rear(z)), (front_width(z), corner_front(z))
    length = math.dist(rear, edge)
    radius = min(46, length * 0.3)
    before = tuple(e + (r - e) * radius / length for r, e in zip(rear, edge))
    after = (edge[0] - radius, edge[1])
    steps = 5 if level == 0 else 2 if level == 1 else 1
    curve = [tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in zip(before, edge, after)) for t in (k / steps for k in range(steps + 1))]
    return [rear, *curve]


def soft_edge(z):
    length = math.dist((half_width(z), corner_rear(z)), (front_width(z), corner_front(z)))
    return min(46, length * 0.3)


def corner(level):
    """Orange sheet between the side and the front. It goes down to a point at the bottom."""
    mesh = FacetMesh()
    heights = [FRONT_BOTTOM, 1500, KNEE - 30, KNEE + 30, 2300, 2700, 3100, 3324, 3500, FRONT_TOP] if level < 2 else [FRONT_BOTTOM, KNEE, FRONT_TOP]
    rings = [[(x, y, z) for x, y in corner_ring(z, level)] for z in heights]
    for low, high in zip(rings, rings[1:]):
        for k in range(len(low) - 1):
            mesh.patch("paint_orange", [low[k + 1], low[k], high[k], high[k + 1]])
    # Lower part, cut along the slope of the end beam.
    rear, tip = side(corner_rear(790), 790), (front_width(790), corner_front(790), 790)
    ring = rings[0]
    for a, b in zip(ring, ring[1:]):
        mesh.patch("paint_orange", [tip, a, b])
    mesh.patch("paint_orange", [rear, ring[0], tip])
    # Up to the edge of the roof.
    top, last = (half_width(ROOF_EDGE), corner_rear(ROOF_EDGE), ROOF_EDGE), rings[-1]
    for a, b in zip(last, last[1:]):
        mesh.patch("paint_orange", [b, a, top])
    return mesh


def lamp(mesh, centre, radius, is_tail, level):
    """Screwed flange, metal ring, reflector and glass."""
    x, z = centre
    base = 62
    place = lambda a, b, out: front(x + a, z + b, base - out)
    turn = lambda r, count, out: [place(r * math.cos(math.tau * k / count), r * math.sin(math.tau * k / count), out) for k in range(count)]
    count = 14 if level else 24 if detail_shapes.is_lean else 36

    def rings(profile):
        for material, (r0, w0), (r1, w1) in profile:
            a, b = turn(r0, count, w0), turn(r1, count, w1)
            for k in range(count):
                j = (k + 1) % count
                mesh.patch(material, [a[k], a[j], b[j], b[k]])

    if is_tail:
        rings([("horn_aluminium", (104, 0), (104, 22)), ("horn_aluminium", (104, 22), (98, 30)), ("horn_aluminium", (98, 30), (88, 30)), ("horn_aluminium", (88, 30), (86, 24))])
        rings([("tail_light", (86, 24), (60, 33)), ("tail_light", (60, 33), (30, 39)), ("tail_light", (30, 39), (2, 41))])
        if level == 0:
            bolts(mesh, "galvanised", [place(94 * math.cos(math.tau * k / 8), 94 * math.sin(math.tau * k / 8), 30) for k in range(8)], outwards(x, z), 8, 3, washer=False)
        return
    rings([
        ("horn_aluminium", (143, 0), (143, 8)), ("horn_aluminium", (143, 8), (118, 10)), ("horn_aluminium", (118, 10), (116, 26)), ("horn_aluminium", (116, 26), (108, 32)),
        ("horn_aluminium", (108, 32), (97, 32)), ("horn_aluminium", (97, 32), (95, 24)),
    ])  # fmt: skip
    rings([("lamp_reflector", (95, 24), (84, 4)), ("lamp_reflector", (84, 4), (62, -14)), ("headlight", (62, -14), (34, -26))])
    mesh.patch("headlight", turn(34, count, -26))
    if level:
        mesh.patch("headlight", turn(95, count, 20))
        return
    spindle(mesh, "headlight", place(0, 0, -26), place(0, 0, 8), [(0, 15), (22, 15), (30, 11), (34, 4)], 14, is_open=True)
    for k in range(6):
        angle = math.tau * (k + 0.5) / 6
        bolt(mesh, "galvanised", place(131 * math.cos(angle), 131 * math.sin(angle), 9), outwards(x, z), 13, 5, washer=False)
    # Clamps of the ring.
    for angle in (0, math.pi / 2, math.pi, math.pi * 1.5):
        c, s = math.cos(angle), math.sin(angle)
        rod(mesh, "galvanised", place(112 * c - 22 * s, 112 * s + 22 * c, 34), place(112 * c + 22 * s, 112 * s - 22 * c, 34), 7, 8)


def front_face(level):
    mesh = FacetMesh()
    inner = [(front_width(z) - soft_edge(z), z) for z in (FRONT_BOTTOM, 1500, KNEE - 30, KNEE + 30, 2300, 2700, 3100, 3324, 3500, FRONT_TOP)]
    outline = inner + [(-x, z) for x, z in reversed(inner)]
    windows = [rounded(rectangle(side * WINDSCREEN[0], side * WINDSCREEN[1], *WINDSCREEN[2:]), 14) for side in SIDES]
    lamps = [rectangle(side * LAMP_BOX[0], side * LAMP_BOX[1], *LAMP_BOX[2:]) for side in SIDES]
    channels = [rectangle(side * CHANNEL[0], side * CHANNEL[1], *CHANNEL[2:]) for side in SIDES]
    face = Sheet("paint_orange", outline).paint("paint_dark_grey", rectangle(-1300, 1300, 1502, 3480)).paint("paint_roof_grey", rectangle(-1300, 1300, 3480, 3800))
    if level == 2:
        face.paint("paint_orange", PANEL)
        for window in windows:
            face.paint("window_band", window)
        for sign in SIDES:
            for (x, z), radius, name in ((HEADLIGHT, 100, "headlight"), (TAIL_LIGHT, 86, "tail_light")):
                face.paint(name, Polygon([(sign * x + radius * math.cos(k * math.tau / 8), z + radius * math.sin(k * math.tau / 8)) for k in range(8)]))
        face.build(mesh, front, FRONT_ROWS)
        return mesh
    face.cut(*windows, *lamps, PANEL, *(channels if level == 0 else ()))
    face.build(mesh, front, FRONT_ROWS)
    # Large panel, which stands out a little.
    Sheet("paint_orange", PANEL).build(mesh, lambda x, z: front(x, z, -20), FRONT_ROWS)
    reveal(mesh, "paint_orange", PANEL, lambda x, z, depth: front(x, z, depth), -20, 0, FRONT_ROWS)
    border = ring_of(PANEL)
    for a, b in zip(border, border[1:] + border[:1]):
        mesh.patch("paint_orange", [front(*a), front(*b), front(*b, -20), front(*a, -20)])
    for window in windows:
        reveal(mesh, "rubber", window, front, 60)
        Sheet("locomotive_glass", window).build(mesh, lambda x, z: front(x, z, GLASS_DEPTH))
        rim(mesh, "white_insulator", window, front, 3, 11)
        if level == 0:
            rim(mesh, "paint_dark_grey", window.buffer(11, join_style="mitre"), front, 7, 24)
    for box in lamps:
        reveal(mesh, "paint_dark_grey", box, front, 62)
        Sheet("paint_dark_grey", box).build(mesh, lambda x, z: front(x, z, 62))
    for sign in SIDES:
        lamp(mesh, (sign * HEADLIGHT[0], HEADLIGHT[1]), 143, False, level)
        lamp(mesh, (sign * TAIL_LIGHT[0], TAIL_LIGHT[1]), 104, True, level)
    if level == 0:
        for channel in channels:
            reveal(mesh, "paint_dark_grey", channel, front, 42, rows=FRONT_ROWS)
            Sheet("paint_dark_grey", channel).build(mesh, lambda x, z: front(x, z, 42), FRONT_ROWS)
        front_fittings(mesh)
    bars(mesh, level)
    return mesh


def bars(mesh, level):
    """Bright handrails: one along each side of the panel, two below the windscreen."""
    for sign in SIDES:
        x = sign * 1156
        bent_tube(mesh, "horn_aluminium", [front(x, 1580, 30), front(x, 1580, -40), front(x, KNEE, -36), front(x, 2484, -40), front(x, 2484, 30)], 15, 55, 12)
        for z in (1572, 2492):
            a, b = front(x, z, 4), front(x, z, -12)
            spindle(mesh, "horn_aluminium", a, b, [(0, 30), (12, 30), (16, 24)], 12)
        bent_tube(mesh, "horn_aluminium", [front(sign * 226, 2560, 4), front(sign * 236, 2562, -58), front(sign * 992, 2562, -58), front(sign * 1002, 2560, 4)], 15, 48, 12)
        if level:
            continue
        for near in (206, 1022):
            for shift in (-20, 20):
                bolt(mesh, "galvanised", front(sign * near + shift, 2560, -2), outwards(near, 2560), 18, 8, washer=False)


def front_fittings(mesh):
    """Joints, rivets, sockets between the handrails, latches of the lamp boxes."""

    def line(points, width=6):
        if detail_shapes.is_lean:
            return
        Sheet("body_seam", shapely.LineString(points).buffer(width / 2, cap_style="flat")).build(mesh, lambda x, z: front(x, z, -0.7), FRONT_ROWS)

    line([(-1185, 1502), (1185, 1502)])
    line([(-1150, 2648), (1150, 2648)], 9)
    line([(-1120, 3482), (1120, 3482)])
    line([(0, 2652), (0, 3480)], 5)
    for sign in SIDES:
        line([(sign * 398, 1504), (sign * 398, 1512)], 4)
    rivets = [(x, z) for z in (2672, 3462) for x in range(-1100, 1101, 200)] + [(sign * x, z) for z in range(2760, 3440, 110) for sign in SIDES for x in (22,)]
    bolts(mesh, "paint_dark_grey", [front(x, z) for x, z in rivets], outwards(0, 3000), 15, 4, washer=False)
    # Two sockets for the remote control, side by side.
    for x in (-72, 72):
        near = [front(x + a, 2560 + b, -4) for a, b in ((-58, -44), (58, -44), (58, 44), (-58, 44))]
        far = [front(x + a, 2560 + b, -74) for a, b in ((-46, -34), (46, -34), (46, 34), (-46, 34))]
        for k in range(4):
            mesh.patch("step_steel", [near[k], near[(k + 1) % 4], far[(k + 1) % 4], far[k]])
        mesh.patch("step_steel", far)
        rod(mesh, "galvanised", front(x - 50, 2606, -20), front(x + 50, 2606, -20), 7, 8)
    for sign in SIDES:
        x = sign * 745
        rod(mesh, "horn_aluminium", front(x - 46, 1530, 40), front(x + 46, 1530, 40), 7, 8)
        for shift in (-46, 46):
            spindle(mesh, "horn_aluminium", front(x + shift, 1530, 62), front(x + shift, 1530, 32), [(0, 13), (30, 13)], 10)
        rod(mesh, "step_steel", front(sign * 396, 1700, 30), front(sign * 446, 1700, 30), 8, 6)


def hood(level):
    """Roof of the cab: a cut pyramid, open towards the well of the pantograph."""
    mesh = FacetMesh()
    roof, edge = "paint_roof_grey", front_width(FRONT_TOP) - soft_edge(FRONT_TOP)
    bend = 90
    # Soft fold above the windscreen.
    front_run = corner_front(FRONT_TOP)
    rise, run = HOOD_TOP - FRONT_TOP, HOOD_FRONT - front_run
    slope = lambda t: (front_run + run * t, FRONT_TOP + rise * t)
    width = lambda t: edge + (HOOD_HALF_WIDTH - edge) * t
    first = bend / math.hypot(rise, run)
    start = (front_run, FRONT_TOP)
    # The curve starts below the fold and ends above it, so that no crease shows.
    curve = [start, slope(first)]
    rows = [(width(max(0, (z - FRONT_TOP) / rise)), y, z) for y, z in curve] + [(HOOD_HALF_WIDTH, HOOD_FRONT, HOOD_TOP)]
    for (xa, ya, za), (xb, yb, zb) in zip(rows, rows[1:-1]):
        mesh.patch(roof, [(-xa, ya, za), (xa, ya, za), (xb, yb, zb), (-xb, yb, zb)])
    # Slope with the two air intakes, drawn in (x, share of the slope).
    length = math.hypot(rise, run)
    low = rows[-2][0]
    t0 = (rows[-2][2] - FRONT_TOP) / rise
    sheet_outline = [(-low, t0 * length), (low, t0 * length), (HOOD_HALF_WIDTH, length), (-HOOD_HALF_WIDTH, length)]
    normal = (0, -rise / length, run / length)
    place = lambda x, along, depth=0: (x, front_run + run * along / length - normal[1] * depth, FRONT_TOP + rise * along / length - normal[2] * depth)
    vents = [rounded(rectangle(sign * 443 - 172, sign * 443 + 172, 110, 480), 30) for sign in SIDES]
    sheet = Sheet(roof, sheet_outline)
    if level == 0 and not detail_shapes.is_lean:
        slots = [rounded(rectangle(sign * 443 - 118 + k * 34, sign * 443 - 118 + k * 34 + 17, 190 + 26 * (k in (0, 7)), 390 - 26 * (k in (0, 7))), 6, 1) for sign in SIDES for k in range(8)]
        sheet.cut(*slots)
        for slot in slots:
            reveal(mesh, "louvre_shadow", slot, place, 20)
            Sheet("louvre_shadow", slot).build(mesh, lambda x, a: place(x, a, 20))
        for vent in vents:
            line = shapely.LinearRing(ring_of(vent)).buffer(3)
            Sheet("body_seam", line).build(mesh, lambda x, a: place(x, a, -0.8))
        bolts(mesh, roof, [place(x, a) for x in (-900, -300, 0, 300, 900) for a in (60,)] + [place(x, 700) for x in (-560, -200, 200, 560)], normal, 16, 5, washer=False)
    sheet.build(mesh, place)
    top = [(-HOOD_HALF_WIDTH, HOOD_FRONT, HOOD_TOP), (HOOD_HALF_WIDTH, HOOD_FRONT, HOOD_TOP), (HOOD_HALF_WIDTH, CAB_JOINT, HOOD_TOP), (-HOOD_HALF_WIDTH, CAB_JOINT, HOOD_TOP)]
    mesh.polygon(roof, top)
    foot, corner_top = half_width(ROOF_EDGE), (half_width(ROOF_EDGE), corner_rear(ROOF_EDGE), ROOF_EDGE)
    half = FacetMesh()
    points = rows
    last_corner = [(x, y, FRONT_TOP) for x, y in corner_ring(FRONT_TOP, level)]
    for a, b in zip(last_corner[1:], last_corner[2:]):
        half.patch(roof, [b, a, corner_top])
    for a, b in zip(points, points[1:]):
        half.patch(roof, [a, corner_top, b])
    back_top, back_foot = (HOOD_HALF_WIDTH, CAB_JOINT, HOOD_TOP), (foot, CAB_JOINT, ROOF_EDGE)
    half.patch(roof, [corner_top, back_foot, back_top, rows[-1]])
    # Deflector that goes on beside the well.
    tail = (foot - 20, CAB_JOINT + 330, ROOF_EDGE + 30)
    half.patch(roof, [back_foot, tail, back_top])
    half.patch(roof, [(p[0] - 14, p[1], p[2]) for p in (back_top, tail, back_foot)])
    mesh.add(half).add(half.mirrored())
    # Partition towards the well.
    wall = [(-foot, CAB_JOINT, ROOF_EDGE), (-HOOD_HALF_WIDTH, CAB_JOINT, HOOD_TOP), (HOOD_HALF_WIDTH, CAB_JOINT, HOOD_TOP), (foot, CAB_JOINT, ROOF_EDGE), (WELL_HALF_WIDTH, CAB_JOINT, WELL_FLOOR), (-WELL_HALF_WIDTH, CAB_JOINT, WELL_FLOOR)]
    mesh.patch("paint_cream", wall)
    if level == 0:
        side_vent(mesh, foot)
        # Foot of the radio antenna, and its cable box.
        chamfered_box(mesh, "paint_roof_grey", (-110, 110), (-6320, -6120), (HOOD_TOP - 2, HOOD_TOP + 62), 8)
        spindle(mesh, "white_insulator", (0, -6220, HOOD_TOP + 60), (0, -6220, HOOD_TOP + 120), [(0, 52), (10, 50), (34, 26), (60, 12)], 18)
        rod(mesh, "galvanised", (0, -6220, HOOD_TOP + 115), (0, -6185, HOOD_TOP + 150), 5, 6)
    return mesh


def side_vent(mesh, foot):
    """Round outlet on the left slope, rectangular grille on the right one."""
    run, rise = foot - HOOD_HALF_WIDTH, HOOD_TOP - ROOF_EDGE
    length = math.hypot(run, rise)
    normal = (rise / length, 0, run / length)
    along = (-run / length, 0, rise / length)
    centre = (foot - run * 0.5, -6300, ROOF_EDGE + rise * 0.5)
    if detail_shapes.is_lean:
        return
    for radius in range(30, 171, 20):
        ring = lambda r, out: [tuple(c + n * out + r * (math.cos(t) * a + math.sin(t) * b) for c, n, a, b in zip(centre, normal, (0, 1, 0), along)) for t in (math.tau * k / 28 for k in range(28))]
        inner, crest, outer = ring(radius - 9, 2), ring(radius, 12), ring(radius + 9, 2)
        for a, b in ((outer, crest), (crest, inner)):
            for k in range(28):
                mesh.patch("step_steel", [a[k], a[(k + 1) % 28], b[(k + 1) % 28], b[k]])
    base = [tuple(c + n * 1.2 + 184 * (math.cos(t) * a + math.sin(t) * b) for c, n, a, b in zip(centre, normal, (0, 1, 0), along)) for t in (math.tau * k / 28 for k in range(28))]
    mesh.patch("louvre_shadow", base)
    mirrored = FacetMesh()
    at = lambda y, a, out: tuple(c + n * out + u * a + v * y for c, n, u, v in zip(centre, normal, along, (0, 1, 0)))
    mirrored.patch("louvre_shadow", [at(-240, -190, 1.2), at(240, -190, 1.2), at(240, 190, 1.2), at(-240, 190, 1.2)])
    for index in range(17):
        y = -232 + index * 29
        mirrored.patch("step_steel", [at(y - 6, -190, 6), at(y + 6, -190, 6), at(y + 6, 190, 6), at(y - 6, 190, 6)])
    for index in range(9):
        a = -184 + index * 46
        mirrored.patch("step_steel", [at(-240, a - 6, 5), at(240, a - 6, 5), at(240, a + 6, 5), at(-240, a + 6, 5)])
    mesh.add(mirrored.mirrored())


def lining(level):
    """Dark inside of the cab, for the views where no cab model is loaded."""
    mesh = FacetMesh()
    depth = 78
    half = FacetMesh()
    outline = Polygon([(CAB_JOINT, 1450), (-7700, 1450), (corner_rear(KNEE) + 80, KNEE), (corner_rear(3324) + 80, 3324), (-7020, 3640), (CAB_JOINT, 3640)])
    Sheet("locomotive_lining", outline).cut(SLIDING_WINDOW, QUARTER_WINDOW).build(half, lambda y, z: side(y, z, depth), ROWS, reverse=True)
    mesh.add(half).add(half.mirrored())
    mesh.patch("locomotive_lining", [(-1340, -8000, 1450), (-1340, CAB_JOINT, 1450), (1340, CAB_JOINT, 1450), (1340, -8000, 1450)][::-1])
    mesh.patch("locomotive_lining", [(-1200, CAB_JOINT - 12, 1450), (1200, CAB_JOINT - 12, 1450), (1200, CAB_JOINT - 12, 3640), (-1200, CAB_JOINT - 12, 3640)])
    mesh.patch("locomotive_lining", [(-1150, -7400, 3640), (-1150, CAB_JOINT, 3640), (1150, CAB_JOINT, 3640), (1150, -7400, 3640)])
    mesh.patch("locomotive_lining", [(-1100, -8130, 2420), (1100, -8130, 2420), (1100, -7500, 2380), (-1100, -7500, 2380)])
    return mesh


def nose(level):
    half = left_side(level)
    half.add(corner(level))
    mesh = FacetMesh().add(half).add(half.mirrored())
    mesh.add(front_face(level)).add(hood(level)).add(end_equipment(level))
    if level < 2:
        mesh.add(lining(level))
    return mesh


def wiper(level, sign):
    """Arm with its return rod and its blade, at rest along the middle. Origin: the pivot."""
    mesh = FacetMesh()
    x0, z0 = sign * WIPER_PIVOTS[0][0], WIPER_PIVOTS[0][1]
    origin = front(x0, z0)
    at = lambda x, z, out: tuple(a - b for a, b in zip(front(x, z, -out), origin))
    joint = (sign * 300, 3060)
    if level == 2:
        mesh.bar("wiper_arm", [at(x0, z0, 40), at(*joint, 40)], 24, 3)
        return mesh
    spindle(mesh, "wiper_arm", at(x0, z0, 0), at(x0, z0, 70), [(0, 34), (26, 34), (30, 24), (62, 24), (70, 16)], 14)
    for shift, radius in ((-16, 7), (16, 10)):
        tube(mesh, "wiper_arm", [at(x0 + shift, z0 - 10, 50), at((x0 + joint[0]) / 2 + shift * 0.8, (z0 + joint[1]) / 2, 56), at(joint[0] + shift * 0.6, joint[1], 44)], radius, 8, 2)
    spindle(mesh, "galvanised", at(joint[0] - 40, joint[1], 40), at(joint[0] + 40, joint[1], 40), [(0, 12), (80, 12)], 10)
    ends = (sign * 296, 3330), (sign * 304, 2790)
    tube(mesh, "wiper_arm", [at(*ends[0], 24), at(*joint, 34), at(*ends[1], 24)], 8, 8, 4)
    a, b = at(*ends[0], 12), at(*ends[1], 12)
    mesh.bar("rubber", [a, b], 16, 5)
    if level == 0:
        tube(mesh, "conduit", [at(x0 + sign * 20, z0 + 10, 20), at(x0 + sign * 60, z0 + 60, 50), at(x0 + sign * 130, z0 + 50, 40), at(x0 + sign * 150, z0 - 6, 4)], 5, 6, 4)
    return mesh
