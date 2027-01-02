"""Front half of the machine room: both sides with their louvres, the air intake on the right, the roof and the floor.

The rear half is the same one turned by half a turn.
"""

from .shell import *

OUT = 1


def louvre_edge(z):
    """Where the slanted end of the long louvre is at a height, ahead of the middle."""
    return LOUVRE_FOOT + (LOUVRE_HEAD - LOUVRE_FOOT) * (z - LOUVRE_LOW) / (EAVES - LOUVRE_LOW)


def slats(mesh, face, level):
    """Horizontal slats, open downwards. Their colours follow the bands of the side."""
    count = SLATS if level == 0 else 5 if level == 1 else 1
    pitch = (EAVES - LOUVRE_LOW) / count
    if level == 2:
        face.sheet(mesh, RED, ahead([(0, LOUVRE_LOW), (louvre_edge(LOUVRE_LOW), LOUVRE_LOW), (louvre_edge(EAVES), EAVES), (0, EAVES)]), depth=-SLAT_OUT / 2)
        return
    for k in range(count):
        foot, head = LOUVRE_LOW + k * pitch, LOUVRE_LOW + (k + 1) * pitch
        # A flat lip, then the slope that goes back under the slat above. In the front view the slats cover each other.
        lip = foot + pitch * 0.2
        cut = [foot, lip, head]
        depths = {foot: -SLAT_OUT, lip: -SLAT_OUT, head: 9 if k < count - 1 else 0}
        if foot < RED_TOP < head and not detail_shapes.is_lean:
            cut.append(RED_TOP)
            depths[RED_TOP] = -SLAT_OUT + (SLAT_OUT + depths[head]) * (RED_TOP - lip) / (head - lip) if RED_TOP > lip else -SLAT_OUT
        cut.sort()
        for low, high in zip(cut, cut[1:]):
            paint = ORANGE if (low + high) / 2 > RED_TOP else RED
            corners = [face.place(y, z, depths[z]) for y, z in ((-louvre_edge(low), low), (0, low), (0, high), (-louvre_edge(high), high))]
            mesh.patch(paint, corners[::-1] if face.is_reversed else corners)
        below = [face.place(-louvre_edge(foot), foot, 9), face.place(0, foot, 9), face.place(0, foot, -SLAT_OUT), face.place(-louvre_edge(foot), foot, -SLAT_OUT)]
        mesh.patch(SHADOW, below[::-1] if face.is_reversed else below)
    # Slanted strip that closes the ends of the slats.
    inner = [(louvre_edge(z), z) for z in (LOUVRE_LOW, EAVES - 2)]
    face.plate(mesh, RED, ahead([(inner[0][0] - 4, inner[0][1]), (inner[0][0] + 20, inner[0][1]), (inner[1][0] + 20, inner[1][1]), (inner[1][0] - 4, inner[1][1])]), SLAT_OUT + 4)


def scoops(mesh, face, level):
    """Air intake of the traction motor: ten slanted blades. Those beside the cab open towards it, the others away from it."""
    d0, d1, z0, z1 = SCOOPS
    pitch = (d1 - d0) / SCOOP_COUNT
    depth, back = 60, 130
    bands = [(ORANGE, ORANGE_LOW, RED_LOW), (RED, RED_LOW, z1), (GREY, z0, ORANGE_LOW)]
    blade = [(30, depth), (62, depth * 0.84), (pitch - 88, depth * 0.1), (pitch - 56, 0), (pitch, 0)]
    if level or detail_shapes.is_lean:
        blade = [blade[0], blade[3], blade[4]]
    for k in range(SCOOP_COUNT):
        is_ahead = k >= SCOOP_COUNT // 2
        # Places along the blade, from its open end: the other group is the same one seen in a mirror.
        at = (lambda u, k=k: d0 + k * pitch + u) if is_ahead else (lambda u, k=k: d0 + (k + 1) * pitch - u)

        def wall(paint, a, b):
            """Upright facet between two places (along the blade, depth)."""
            for name, bottom, top in bands if paint == GREY and not detail_shapes.is_lean else [(paint, z0, z1)]:
                corners = [face.place(-at(b[0]), bottom, b[1]), face.place(-at(a[0]), bottom, a[1]), face.place(-at(a[0]), top, a[1]), face.place(-at(b[0]), top, b[1])]
                mesh.patch(name, corners[::-1] if face.is_reversed == is_ahead else corners)

        wall(GREY, (0, 0), (16, 0))
        wall(SHADOW, (16, 0), (16, back))
        wall(SHADOW, (16, back), (30, back))
        wall(GREY, (30, back), (30, depth))
        for a, b in zip(blade, blade[1:]):
            wall(GREY, a, b)
        for z, way in ((z0, 1), (z1, -1)):
            for ring in ([(16, 0), (16, back), (30, back), (30, 0)], [(30, 0), *blade[:-1]]):
                facing(mesh, GREY if way > 0 else RED, [face.place(-at(u), z, e) for u, e in ring], (0, 0, way))


def scoop_frame(mesh, side, face, level):
    """Panel of the intake with its hinges and its three locks."""
    d0, d1, z0, z1 = SCOOP_FRAME
    for a, b, c, d in ((d0, d1, z1 - 46, z1), (d0, d1, z0, z0 + 14)):
        face.box(mesh, RED if c > 1900 else GREY, (-b, -a), (c, d), 12)
    for d in (6070, 6910):
        face.box(mesh, "galvanised", (-d - 44, -d + 44), (z1 - 34, z1 + 26), 20)
    for d in (5836, 7148):
        x = side * HALF_WIDTH
        chamfered_box(mesh, "galvanised", across(side, HALF_WIDTH, HALF_WIDTH + 34), (-d - 14, -d + 14), (z0 - 76, z0 + 4), 4)
        rod(mesh, "galvanised", (x + side * 26, -d, z0 - 70), (x + side * 40, -d, z0 - 124), 9, 6)
    x = side * HALF_WIDTH
    rod(mesh, "galvanised", (x + side * 20, -6552, z0 - 30), (x + side * 26, -6552, z0 - 170), 11, 7)
    if not detail_shapes.is_lean:
        for d in (d0 + 30, d0 + 340, d0 + 660, d0 + 980, d0 + 1300, d1 - 40):
            bolts(mesh, "galvanised", [face.place(-d, z, -12) for z in (z0 + 7, z1 - 23)], (side, 0, 0), 15, 6, washer=False)
        seam(mesh, face, [(-d0 - 1362, z0), (-d0 - 1362, z1)], 5)


def side_plates(mesh, side, face):
    """Plate of the maker and the two covers over the middle axle, on the side of the intake."""
    outer = line(-6380, -5566, 1120, 1418)
    face.plate(mesh, GREY, outer, 7)
    face.plate(mesh, GREY, line(-6640, -6386, 1120, 1254), 7)
    face.plate(mesh, "marking_black", line(-6150, -5680, 1206, 1362), 16)
    if detail_shapes.is_lean:
        return
    spots = [(d, z) for d in (5590, 5790, 5980, 6170, 6356) for z in (1140, 1398)] + [(d, 1262) for d in (5590, 6356)] + [(d, z) for d in (6410, 6512, 6616) for z in (1140, 1234)]
    bolts(mesh, "galvanised", [face.place(-d, z, -7) for d, z in spots], (side, 0, 0), 20, 7, washer=False)
    # Larger than the real letters: the texture could not show those.
    for row, words in enumerate(("SERIE CC 6500", "1500 V 5900 kW", "1971")):
        from ..bb26000.markings import write

        sign = -1 if face.is_reversed else 1
        write(mesh, lambda a, b, depth: face.place(sign * a, b, depth - 17), sign * -5915, 1314 - 46 * row, 36, words, "plate_rim", is_centred=True, rows=())


def roof_slope(mesh, side, level):
    """Lip over the sides, light band and slope, then the flat of the roof."""
    lines = [(HALF_WIDTH, EAVES), (HALF_WIDTH + LIP, EAVES), (HALF_WIDTH + LIP, LIP_TOP), (visor_side(0, SEAM_HEIGHT), SEAM_HEIGHT), (visor_side(0, ROOF_EDGE), ROOF_EDGE), (visor_side(0, ROOF_EDGE) - ROOF_FACET, FACET_TOP)]
    rows = [[(side * x, 0, z), (side * x, -CAB_JOINT, z)] for x, z in lines]
    strips(mesh, GREY, rows[:2], (0, -3000, 3600))
    strips(mesh, GREY, rows[1:5], (0, -3000, 3000))
    strips(mesh, ROOF, rows[4:], (0, -3000, 3000))
    if level or detail_shapes.is_lean:
        return
    at = lambda y, z, depth=0: (side * (visor_side(0, z) - depth * 0.88), y, z - depth * 0.47)
    slope = Face(at, side < 0)
    seam(mesh, slope, [(0, SEAM_HEIGHT), (-CAB_JOINT, SEAM_HEIGHT)], 8, 1)
    for d in (ROOF_JOINT, CAB_JOINT - 6):
        seam(mesh, slope, [(-d - (30 if d == ROOF_JOINT else 0), ROOF_EDGE), (-d + (30 if d == ROOF_JOINT else 0), SEAM_HEIGHT)], 12, 1.2)


def roof_top(mesh, level):
    edge = visor_side(0, ROOF_EDGE) - ROOF_FACET
    columns = (-850, -430, 0, 430, 850) if level < 2 else (0,)
    sheet = Sheet(ROOF, line(-edge, edge, -CAB_JOINT, 0))
    place = lambda x, y, lift=0: (x, y, roof_height(x) + lift)
    sheet.build(mesh, lambda x, y: place(x, y), (), columns)
    if level or detail_shapes.is_lean:
        return
    for y in (-ROOF_JOINT, -CAB_JOINT + 6):
        Sheet(SEAM, line(-edge, edge, y - 7, y + 7)).build(mesh, lambda x, y: place(x, y, 1), (), columns)
        for x in (-760, -280, 280, 760):
            mesh.box("dirty_steel", (x - 46, x + 46), (y - 26, y + 26), (roof_height(x), roof_height(x) + 16), without=("bottom",))
    for x0, x1 in ((-1215, -880), (880, 1215)):
        mesh_strip(mesh, x0, x1, -6170, -ROOF_JOINT - 60)
        mesh_strip(mesh, x0, x1, -ROOF_JOINT + 60, -2760)


def mesh_strip(target, x0, x1, y0, y1):
    """Gangboard of expanded metal, laid along the curve of the roof."""
    mesh, z = FacetMesh(), 9
    mesh.box("roof_mesh", (x0, x1), (y0, y1), (z - 8, z), without=("bottom",))
    for k in range(int((y1 - y0) / 42)):
        mesh.box(ROOF, (x0, x1), (y0 + 42 * k, y0 + 42 * k + 11), (z, z + 6), without=("bottom",))
    for k in range(int((x1 - x0) / 48)):
        mesh.box(ROOF, (x0 + 48 * k, x0 + 48 * k + 9), (y0, y1), (z, z + 7), without=("bottom",))
    target.add(mesh.mapped(lambda p: (p[0], p[1], p[2] + roof_height(p[0]))))


def body_half(level):
    mesh = FacetMesh()
    for side in SIDES:
        face = side_face(side, HALF_WIDTH)
        outline = line(-CAB_JOINT, 0, BODY_BOTTOM, EAVES)
        louvre = ahead([(-1, LOUVRE_LOW), (louvre_edge(LOUVRE_LOW) + 10, LOUVRE_LOW), (louvre_edge(EAVES) + 10, EAVES + 1), (-1, EAVES + 1)])
        holes = [louvre]
        has_scoops = side < 0
        if has_scoops and level < 2:
            holes.append(line(-SCOOPS[1], -SCOOPS[0], SCOOPS[2], SCOOPS[3]))
        face.sheet(mesh, GREY, outline, holes, livery())
        slats(mesh, face, level)
        if level < 2:
            if has_scoops:
                scoops(mesh, face, level)
        if level == 0:
            if has_scoops:
                scoop_frame(mesh, side, face, level)
                side_plates(mesh, side, face)
            else:
                face.plate(mesh, GREY, line(-6420, -6160, 1118, 1230), 8)
            from .cab_shell import rope_ring

            rope_ring(mesh, side, 3520, 1262)
            if not detail_shapes.is_lean:
                seam(mesh, face, [(-7247, BODY_BOTTOM), (-7247, EAVES)], 5)
                for d in (3960, 4560, 5170, 6800, 7200):
                    face.box(mesh, RED, (-d - 110, -d + 110), (1104, 1120), 7)
        roof_slope(mesh, side, level)
        Face(lambda y, z, depth=0, side=side: (side * (HALF_WIDTH - 8), y, z), side > 0).sheet(mesh, "gear_slate_dark", line(-CAB_JOINT, 0, BODY_BOTTOM, 1180))
    roof_top(mesh, level)
    bottom_face(1180).sheet(mesh, SHADOW, line(6 - HALF_WIDTH, HALF_WIDTH - 6, -CAB_JOINT, 0))
    return mesh
