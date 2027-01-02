"""One cab from outside: its sides, front face, hood and the slope of its roof. Made for the front, cab 1.

The plan narrows from the joint with the body, and the front is a very open V with large round corners.
"""

from .shell import *

INSIDE = (0, -8000, 2300)
CX = FRONT_HALF_WIDTH


def front_depth(z):
    """Of the front face on the axis, ahead of the middle."""
    return WINDSCREEN_FOOT + WINDSCREEN_LEAN * (z - 2600)


def corner_start(z):
    return front_depth(z) - CAB_V * CX - CORNER_DEPTH


def turns(steps):
    return [math.pi / 2 * k / steps for k in range(steps + 1)]


def corner(z, steps):
    """Round corner of the cab, from its side to its front."""
    start = corner_start(z)
    width = half_width(start) - CX
    return [(CX + width * math.cos(t), -(start + CORNER_DEPTH * math.sin(t)), z) for t in turns(steps)]


def front(x, z, depth=0):
    """Front face with its windscreens, `depth` behind it."""
    return x, -(front_depth(z) - CAB_V * abs(x)) + depth, z


def cab_side(mesh, side, level):
    face = body_face(side)
    high = corner_start(EAVES)
    outline = [(CAB_JOINT, BODY_BOTTOM), (SKIRT_START, BODY_BOTTOM), (SKIRT_FLAT, HEADSTOCK_LOW), (HEADSTOCK, HEADSTOCK_LOW), (HEADSTOCK, HOOD_LOW), (HOOD_JOINT, HOOD_LOW), (HOOD_JOINT, 2544), (corner_start(2600), 2600), (high, EAVES), (CAB_JOINT, EAVES)]
    window = rounded(line(-DOOR_WINDOW[1], -DOOR_WINDOW[0], DOOR_WINDOW[2], DOOR_WINDOW[3]), 62, finely(3, 6))
    step = rounded(line(-STEP_HOLE[1], -STEP_HOLE[0], STEP_HOLE[2], STEP_HOLE[3]), 18, finely(1, 4))
    holes = [window, step] if level < 2 else []
    bands = livery()[:-1] + [(RED, ahead([(7330, 800), (9500, 800), (9500, 1134), (7800, 1134), (7330, STRIPE_TOP)]))]
    face.sheet(mesh, GREY, ahead(outline), holes, bands)
    if level == 2:
        return
    opening(mesh, face, SLATE, window, 26)
    opening(mesh, face, GREY, step, 150, SHADOW)
    # Tread of the step, below the door.
    y0, y1 = -STEP_HOLE[1] + 4, -STEP_HOLE[0] - 4
    mesh.box("step_zinc", across(side, half_width(y0) - 148, half_width(y0) + 1), (y0, y1), (STEP_HOLE[2] + 4, STEP_HOLE[2] + 18))
    # Rain strip over the door, and the sill below it.
    top = [(-8066, 3205), (-8046, 3236), (-8006, 3250), (-7372, 3250), (-7350, 3236)]
    bent_tube(mesh, SLATE, [face.place(y, z, -10) for y, z in top], 13, 30, 8)
    face.box(mesh, GREY, (-7912, -7506), (1536, 1586), 16)
    # Long handrails on both sides of the door, and the short one above the nose.
    for y in RAILS:
        x = side * half_width(-y)
        out = side * 62
        points = [(x, -y, 1186), (x + out, -y, 1200), (x + out, -y, 2810), (x, -y, 2824)]
        if level == 0:
            handrail(mesh, points, [((x, -y, 1180), (22, 36)), ((x, -y, 2830), (22, 36))], radius=18)
        else:
            rod(mesh, "rail_steel", points[1], points[2], 18, 4)
    if level == 0:
        handrail(mesh, [(side * (half_width(d) + e), -d, 2556) for d, e in ((8082, 0), (8092, 58), (8606, 58), (8616, 0))], [], GREY, 16, 50)
    if level:
        return
    # Handle of the door, rope ring and the folded corner of the skirt.
    x = side * half_width(7460)
    spindle(mesh, "rail_steel", (x, -7460, 1706), (x + side * 40, -7460, 1706), [(0, 24), (14, 24), (16, 13), (40, 13)], 10)
    rod(mesh, "rail_steel", (x + side * 36, -7456, 1708), (x + side * 40, -7566, 1690), 11, 7)
    rope_ring(mesh, side, 8768, 1342)
    face.plate(mesh, RED, [(-8242, 944), (-8028, 978), (-8028, 1132), (-8242, 1100)], 14)
    # Step in zigzag steel above the headstock.
    nonslip(mesh, [(side * (half_width(d) + e), -d) for d, e in ((8212, 0), (8212, 100), (8682, 100), (8682, 0))], 1440)
    if detail_shapes.is_lean:
        return
    y0, y1, z0, z1 = -DOOR[1], -DOOR[0], DOOR[2], DOOR[3]
    seam(mesh, face, list(rounded(line(y0, y1, z0, z1), 86, 6).exterior.coords)[:-1], 7, is_closed=True)
    seam(mesh, face, list(window.buffer(8).exterior.coords)[:-1], 12, 1.4, True, "window_rubber")
    seam(mesh, face, [(-HOOD_JOINT, HOOD_LOW - 4), (-HOOD_JOINT, 2540)], 9)
    seam(mesh, face, [(-HOOD_JOINT, HOOD_LOW - 2), (-HEADSTOCK + 4, HOOD_LOW - 2)], 5)
    seam(mesh, face, [(-7700, 2636), (-7700, 3176)], 5, -26)
    seam(mesh, face, [(y0 + 20, 1322 + 60), (y1 - 20, 1322 + 60), (y1 - 20, 1160), (y0 + 20, 1160)], 4, is_closed=True)
    bolts(mesh, "galvanised", [face.place(-7708, 1470)], (side, 0, 0), 34, 9)


def rope_ring(mesh, side, d, z):
    """Ring for the shunting rope, on its eye."""
    x = side * (half_width(d) + 24)
    count = 12 if detail_shapes.is_lean else 28
    path = [(x, -d + 84 * math.sin(math.tau * k / count), z + 84 * math.cos(math.tau * k / count)) for k in range(count + 1)]
    detail_shapes.swept(mesh, "galvanised", path, [11] * len(path), 4 if detail_shapes.is_lean else 8)
    for shift, size in ((92, 26), (-96, 22)):
        chamfered_box(mesh, "galvanised", across(side, half_width(d) - 2, half_width(d) + 44), (-d - size, -d + size), (z + shift - size, z + shift + size), 6)


def nonslip(mesh, points, z, thickness=34):
    """Flat step with its rim of twisted bars, given by its outline."""
    ring = [(x, y) for x, y in points]
    area = Polygon(ring)
    if not area.exterior.is_ccw:
        ring.reverse()
    mesh.prism(GREY, "z", ring, (z - 8, z + 6))
    rim_ = ring + ring[:1]
    for (xa, ya), (xb, yb) in zip(rim_, rim_[1:]):
        rod(mesh, GREY, (xa, ya, z - 4), (xb, yb, z - 4), thickness / 2, 4 if detail_shapes.is_lean else 6)
        if not detail_shapes.is_lean:
            count = round(math.dist((xa, ya), (xb, yb)) / 34)
            for k in range(count):
                share = (k + 0.5) / count
                x, y = xa + (xb - xa) * share, ya + (yb - ya) * share
                spindle(mesh, GREY, (x - 9, y - 9, z - 4), (x + 9, y + 9, z - 4), [(0, 12), (12, 21), (25, 12)], 6)
    if not detail_shapes.is_lean:
        x0, y0, x1, y1 = area.bounds
        for k in range(int((x1 - x0 + y1 - y0) / 30)):
            bar = area.buffer(-16).intersection(shapely.LineString([(x0 + 30 * k, y0), (x0 + 30 * k - (y1 - y0), y1)]))
            for piece in getattr(bar, "geoms", [bar]):
                if piece.length > 10:
                    (xa, ya), (xb, yb) = piece.coords[0], piece.coords[-1]
                    rod(mesh, GREY, (xa, ya, z + 6), (xb, yb, z + 6), 4, 4)


def corners(mesh, level):
    """Round pillars, the ledge at their foot and the front face with its two windscreens."""
    steps = finely(5, 14) if level == 0 else 3 if level == 1 else 2
    rows = [corner(z, steps) for z in (2430, 2600, SLATE_LOW, EAVES)]
    for side in SIDES:
        turn = lambda row: [(side * x, y, z) for x, y, z in row]
        strips(mesh, GREY, [turn(rows[0]), turn(rows[1]), turn(rows[2])], INSIDE)
        strips(mesh, SLATE, [turn(rows[2]), turn(rows[3])], INSIDE)
        edge, foot = [], []
        start = corner_start(2600)
        last = math.sqrt(1 - ((HOOD_JOINT - start) / CORNER_DEPTH) ** 2)
        stations = [point for point in rows[1] if -point[1] < HOOD_JOINT] + [(CX + (half_width(start) - CX) * last, -HOOD_JOINT, 2600)]
        for x, y, z in stations:
            d = -y
            foot.append((side * x, y, z))
            edge.append((side * half_width(d), y, 2600 - 56 * (d - start) / (HOOD_JOINT - start)))
        strips(mesh, GREY, [edge, foot], (0, -8600, 1500))
    panes = [Polygon([(side * x, z) for x, z in WINDSCREEN]) for side in SIDES]
    shape = Polygon([(-CX, 2430), (CX, 2430), (CX, EAVES), (-CX, EAVES)])
    frames = [pane.intersection(line(-2000, 2000, 2000, EAVES - 2)) for pane in panes] if level < 2 else []
    sheet = Sheet(SLATE, shape)
    sheet.paint(GREY, line(-CX, CX, 2400, SLATE_LOW)).cut(*frames)
    sheet.build(mesh, front, (2600,), (0,))
    if level == 2:
        sheet = Sheet("window_rubber", panes[0]), Sheet("window_rubber", panes[1])
        for part in sheet:
            part.build(mesh, lambda x, z: front(x, z, -4))
        return
    for frame in frames:
        glass = rounded(frame.buffer(-GLASS_MARGIN, join_style="mitre"), 24, finely(2, 5))
        # Rubber joint: a raised bead, then a step down to the glass.
        ring = lambda inset: list(shapely.geometry.polygon.orient(frame.buffer(-inset, join_style="mitre")).exterior.coords)[:-1]
        outline = lambda inset, depth: [front(x, z, depth) for x, z in ring(inset)]
        beads = [outline(0, 2), outline(0, -12), outline(26, -16), outline(44, 4), outline(GLASS_MARGIN, 10)]
        for low, high in zip(beads, beads[1:]):
            for k in range(len(low)):
                j = (k + 1) % len(low)
                mesh.patch("window_rubber", [low[k], low[j], high[j], high[k]])
        Sheet("window_rubber", frame.buffer(-GLASS_MARGIN, join_style="mitre")).cut(glass).build(mesh, lambda x, z: front(x, z, 10))


def hood_lines(steps):
    """Lines of the hood from its axis to its side, one for each point of its profile."""
    lines = []
    for (d, z), (back, up) in zip(HOOD_PROFILE, HOOD_ROUNDING):
        side = half_width(d - HOOD_V * CX + back) - HOOD_INSET
        row = [(0, -d, z), (CX, -(d - HOOD_V * CX), z)]
        for t in turns(steps)[1:]:
            share = 1 - math.cos(t)
            row.append((CX + (side - CX) * math.sin(t), -(d - HOOD_V * CX + back * share), z + up * share))
        lines.append(row)
    return lines


def hood_front(x, z, depth=0):
    """Lower front face of the hood, which carries the lamps."""
    (high_d, high_z), (low_d, low_z) = HOOD_PROFILE[-2:]
    slope = (high_d - low_d) / (high_z - low_z)
    return x, -(low_d + slope * (z - low_z) - HOOD_V * abs(x)) + depth, z


def hood(mesh, level):
    steps = finely(5, 14) if level == 0 else 3 if level == 1 else 2
    lines = hood_lines(steps)
    last = len(lines) - 1
    for side in SIDES:
        rows = [[(side * x, y, z) for x, y, z in row] for row in lines]
        for k in range(last):
            # The flat part of the lower front is a sheet with its bands.
            strips(mesh, GREY, [rows[k][1 if k == last - 1 else 0 :], rows[k + 1][1 if k == last - 1 else 0 :]], INSIDE)
        face = Face(lambda y, z, depth=0, side=side: (side * (half_width(y) - HOOD_INSET - depth), y, z), side < 0)
        ends = [(-row[-1][1], row[-1][2]) for row in lines]
        face.sheet(mesh, GREY, ahead([(HOOD_JOINT, HOOD_LOW), *[(d, z) for d, z in ends[::-1]]]), (), livery()[1:3])
        # Edge of the joint with the cab, whose skin stands out a little.
        edge = [[face.place(-HOOD_JOINT, z, depth) for z in (HOOD_LOW, 2542)] for depth in (-HOOD_INSET, 0)]
        outward(mesh, SEAM, [edge[0][0], edge[0][1], edge[1][1], edge[1][0]], (0, -HOOD_JOINT + 500, 2000))
    bands = [(RED, line(-CX, CX, 1400, 2200)), (ORANGE, line(-CX, CX, 1902, 1994))]
    sheet = Sheet(GREY, line(-CX, CX, HOOD_LOW, HOOD_PROFILE[-2][1]))
    for paint, area in bands:
        sheet.paint(paint, area)
    sheet.build(mesh, hood_front, (), (0,))


def apron(x, z, depth=0):
    """Plate under the hood, whose V dies at the corners of the headstock."""
    share, half = (z - APRON_LOW) / (HOOD_LOW - APRON_LOW), half_width(HEADSTOCK)
    middle = 9515 + 60 * share
    return x, -(middle - (middle - HEADSTOCK) * abs(x) / half) + depth, z


def headstock(mesh, level):
    half = half_width(HEADSTOCK)
    Sheet(GREY, line(-half, half, APRON_LOW, HOOD_LOW)).build(mesh, apron, (), [half * k / 4 for k in range(-3, 4)] if level == 0 else (0,))
    front_face(-HEADSTOCK).sheet(mesh, RED, line(-half, half, HEADSTOCK_LOW, APRON_LOW), (), [(GREY, line(-half, half, 1134, 1200))])
    # Underside of the apron, shelf around the foot of the hood, and the floor.
    for z, points, inside in ((APRON_LOW, [(-half, -HEADSTOCK), (0, -9515), (half, -HEADSTOCK)], 2000), (HOOD_LOW, [(-half, -HEADSTOCK), (0, -9575), (half, -HEADSTOCK), (half_width(HOOD_JOINT), -HOOD_JOINT), (-half_width(HOOD_JOINT), -HOOD_JOINT)], 0)):
        outward(mesh, GREY, [(x, y, z) for x, y in points], (0, -9000, inside))
    wide = half_width(SKIRT_FLAT)
    bottom_face(HEADSTOCK_LOW).sheet(mesh, "gear_slate_dark", [(-half, -HEADSTOCK), (half, -HEADSTOCK), (wide, -SKIRT_FLAT), (-wide, -SKIRT_FLAT)])
    rear_face(-SKIRT_FLAT).sheet(mesh, "gear_slate_dark", line(-wide, wide, HEADSTOCK_LOW, 1180))
    wide -= 4
    bottom_face(1180).sheet(mesh, SHADOW, [(-wide, -SKIRT_FLAT), (wide, -SKIRT_FLAT), (HALF_WIDTH - 6, -CAB_JOINT), (6 - HALF_WIDTH, -CAB_JOINT)])
    # Back of the skirt, seen from the track.
    for side in SIDES:
        Face(lambda y, z, depth=0, side=side: (side * (half_width(y) - 8), y, z), side > 0).sheet(mesh, "gear_slate_dark", ahead([(CAB_JOINT, BODY_BOTTOM), (SKIRT_START, BODY_BOTTOM), (SKIRT_FLAT, HEADSTOCK_LOW), (SKIRT_FLAT, 1180), (CAB_JOINT, 1180)]))


def roof_row(z, steps, is_top=False):
    """Plan of the slope of the roof at a height, from the joint with the body to the axis."""
    share = (z - LIP_TOP) / (ROOF_EDGE - LIP_TOP)
    size = max(20, 262 - 200 * max(0, share))
    front_d = VISOR_FRONT + VISOR_LEAN * max(0, z - LIP_TOP)
    flat = visor_side(8950, max(z, LIP_TOP)) - size
    start = front_d - CAB_V * flat - size
    side = lambda d: visor_side(d, max(z, LIP_TOP))
    width = side(start) - flat
    points = [(side(CAB_JOINT), -CAB_JOINT)] + [(flat + width * math.cos(t), -(start + size * math.sin(t))) for t in turns(steps)]
    points += [(x, -(front_d - CAB_V * x)) for x in (900, 450, 0)]
    return [(x, y, roof_height(x, y) if is_top else z) for x, y in points]


def roof(mesh, level):
    steps = finely(4, 12) if level == 0 else 3 if level == 1 else 2
    under = [(half_width(CAB_JOINT), -CAB_JOINT, EAVES), *corner(EAVES, steps), *(front(x, EAVES) for x in (900, 450, 0))]
    # The last facet goes on inwards as fast as the slope, and rises less.
    top = roof_row(ROOF_EDGE + ROOF_FACET / ROOF_SLOPE, steps, True)
    rows = [under, roof_row(EAVES, steps), roof_row(LIP_TOP, steps), roof_row(SEAM_HEIGHT, steps), roof_row(ROOF_EDGE, steps), top]
    for side in SIDES:
        sided = [[(side * x, y, z) for x, y, z in row] for row in rows]
        strips(mesh, SLATE, sided[:2], (0, -8300, 3600))
        strips(mesh, GREY, sided[1:5], (0, -8000, 3000))
        strips(mesh, ROOF, sided[4:], (0, -8000, 3000))
    plan = [(x, y) for x, y, _ in top]
    outline = [(-x, y) for x, y in plan] + [(x, y) for x, y in plan[-2::-1]]
    Sheet(ROOF, outline).build(mesh, lambda x, y: (x, y, roof_height(x, y)), (), (-900, -450, 0, 450, 900))
    if not detail_shapes.is_lean and not level:
        # Joint of the light band all around, and the one with the roof of the machine room.
        for side in SIDES:
            row = [(side * x, y, z) for x, y, z in roof_row(SEAM_HEIGHT, steps)]
            upper = [(side * x, y, z) for x, y, z in roof_row(SEAM_HEIGHT + 7, steps)]
            lift = lambda points: [(x * 1.0006, y - 1.2, z + 0.6) for x, y, z in points]
            strips(mesh, SEAM, [lift(row), lift(upper)], (0, -8000, 3000))


def cab_shell(level):
    mesh = FacetMesh()
    for side in SIDES:
        cab_side(mesh, side, level)
    corners(mesh, level)
    hood(mesh, level)
    headstock(mesh, level)
    roof(mesh, level)
    return mesh
