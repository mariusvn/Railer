"""What stands on the roof: covers that carry the curve of the roof on, air conditioning, resistors, boxes, insulators.

Everything is drawn for the left half, then mirrored with it or turned by half a turn.
"""

from shapely.geometry import LineString, Polygon

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import rod, spindle
from .dimensions import *
from .skin import SKIN, area, facing, groove, heads, reveal, sheet

DECK = 3290
COVER_FOOT, CREST = 3520, TOP
FAR_BENDS = (along(3600), along(3890), along(4130))


def section_points(z0, inset, count=None):
    """(x, z) along the section from a height to the middle of the roof, `inset` inwards."""
    points = [(half_width(z0) - inset, z0)] + [(x - inset * 0.8, z - inset * 0.7) for x, z in SECTION if z > z0 + 30]
    points[-1] = (0, TOP - inset)
    return points if count is None else [points[round(k * (len(points) - 1) / (count - 1))] for k in range(count)]


def core(mesh, s0, s1, inset=70, foot=DECK, material="roof_shadow", count=5, ends=True):
    """Dark mass below the covers, so that nothing shows through their holes."""
    points = section_points(3480, inset, count)
    points = [(points[0][0], foot), *points]
    for (x0, z0), (x1, z1) in zip(points, points[1:]):
        facing(mesh, material, [(x0, s0, z0), (x0, s1, z0), (x1, s1, z1), (x1, s0, z1)], (1, 0, 1))
    if ends:
        cap = [(0, foot), *points]
        facing(mesh, material, [(x, s0, z) for x, z in cap], (0, -1, 0))
        facing(mesh, material, [(x, s1, z) for x, z in cap], (0, 1, 0))


def cover(mesh, level, s0, s1, foot=COVER_FOOT, holes=(), slats=(), material="roof_cover", has_core=True):
    """Curved panel from its foot to the crest, `holes` being rectangles (s0, s1, z0, z1)."""
    if level == 2:
        core(mesh, s0, s1, 0, material=material, count=4)
        return
    gaps = [area(a, b, c, d, 18) for a, b, c, d in holes] if level == 0 else []
    rows = None if level == 0 else FAR_BENDS
    options = {} if rows is None else {"rows": rows}
    sheet(mesh, SKIN, material, area(s0, s1, foot, TOP), gaps, [("roof_shadow", area(a, b, z, z + 16)) for a, b, c, d in slats for z in range(c, d, 34)], depth=6, **options)
    for gap in gaps:
        reveal(mesh, SKIN, "roof_shadow", gap, 55, 6)
    edge = section_points(foot, 6) if level == 0 else section_points(foot, 6, 5)
    inner = section_points(foot, 76) if level == 0 else section_points(foot, 76, 5)
    for s, is_rear in ((s0, False), (s1, True)):
        for a, b, c, d in zip(edge, edge[1:], inner, inner[1:]):
            face = [(a[0], s, a[1]), (b[0], s, b[1]), (d[0], s, d[1]), (c[0], s, c[1])]
            for three in ((face[0], face[1], face[2]), (face[0], face[2], face[3])):
                facing(mesh, material, list(three), (0, 1 if is_rear else -1, 0))
    if level == 0:
        x, z = on_skin(along(foot), 6)
        facing(mesh, material, [(x, s0, z), (x - 60, s0, z), (x - 60, s1, z), (x, s1, z)], (0, 0, -1))
        groove(mesh, SKIN, [(s0 + 40, along(3860)), (s1 - 40, along(3860))], 6)
        heads(mesh, SKIN, [(s, along(z)) for s in (s0 + 40, s1 - 40) for z in (3600, 3800, 4000, 4180)], 11, "galvanised")
        for s in (s0 + 160, s1 - 160):
            foot_x = half_width(3480)
            mesh.box("roof_box", (foot_x - 90, foot_x - 40), (s - 40, s + 40), (3340, 3530), without=("bottom", "top"))
    if has_core:
        core(mesh, s0 + 30, s1 - 30)


def deck(mesh, level, s0, s1, curb=3345):
    """Flat floor between two domes, with the curb of the side walls around it."""
    x, z = on_skin(along(curb))
    facing(mesh, "roof_box", [(x, s0, z), (x, s1, z), (x - 50, s1, z), (x - 50, s0, z)], (0, 0, 1))
    facing(mesh, "roof_box", [(x - 50, s0, z), (x - 50, s1, z), (x - 50, s1, DECK), (x - 50, s0, DECK)], (-1, 0, 0))
    facing(mesh, "roof_shadow", [(x - 50, s0, DECK), (x - 50, s1, DECK), (0, s1, DECK), (0, s0, DECK)], (0, 0, 1))


def dome_end(mesh, level, s, is_rear, foot=DECK):
    """Wall that closes the upper floor, with the edge of the roof sheet around it."""
    points = section_points(3345, 0) if level == 0 else section_points(3345, 0, 6)
    face = [(0, s, foot), (points[0][0], s, foot), *[(x, s, z) for x, z in points]]
    facing(mesh, "roof_box", face, (0, 1 if is_rear else -1, 0))


def box(mesh, level, x_range, y_range, z_range, material="roof_box", louvres=0):
    """Box of the left half. One that crosses the middle is given up to 0."""
    x0, x1 = sorted(x_range)
    without = ("bottom", *(("right",) if x0 == 0 else ()))
    mesh.box(material, (x0, x1), y_range, z_range, without=without)
    if louvres and level == 0:
        (y0, y1), (z0, z1) = sorted(y_range), sorted(z_range)
        pitch = (z1 - z0 - 60) / louvres
        for k in range(louvres):
            z = z0 + 30 + k * pitch
            if not detail_shapes.is_lean:
                mesh.box("roof_shadow", (x1 - 1, x1 + 1.5), (y0 + 40, y1 - 40), (z, z + pitch * 0.55), without=("right",))


def air_conditioning(mesh, level, s0, s1, direction):
    """Unit that leans against the end of a dome: a sloping face with two round fans, pipes at its foot."""
    if level == 2:
        core(mesh, min(s0, s1), max(s0, s1), 120, count=3, material="roof_box")
        return
    lo, hi = min(s0, s1), max(s0, s1)
    # Sloping side panel, from the curb to the shoulder.
    low, high = (1375, 3420), (1085, 3800)
    panel = [(low[0], lo + 70, low[1]), (low[0], hi - 70, low[1]), (high[0], hi - 70, high[1]), (high[0], lo + 70, high[1])]
    facing(mesh, "roof_cover", panel, (1, 0, 0))
    facing(mesh, "roof_shadow", [(low[0], lo + 70, DECK), (low[0], hi - 70, DECK), (low[0], hi - 70, low[1]), (low[0], lo + 70, low[1])], (1, 0, 0))
    top = [(1085, 3800), (1000, 3990), (780, 4110), (430, 4200), (0, 4230)]
    for a, b in zip(top, top[1:]):
        facing(mesh, "roof_cover", [(a[0], lo + 70, a[1]), (a[0], hi - 70, a[1]), (b[0], hi - 70, b[1]), (b[0], lo + 70, b[1])], (1, 0, 1))
    cap = [(0, DECK), (low[0], DECK), low, *top]
    for s, y in ((lo + 70, -1), (hi - 70, 1)):
        facing(mesh, "roof_box", [(x, s, z) for x, z in cap], (0, y, 0))
    if level == 0:
        normal = (380 / 478, 0, 290 / 478)
        for share in (0.3, 0.7):
            centre = ((low[0] + high[0]) / 2, lo + 70 + (hi - lo - 140) * share, (low[1] + high[1]) / 2)
            start, end = (tuple(c + n * d for c, n, d in zip(centre, normal, [d] * 3)) for d in (-2, 20))
            spindle(mesh, "roof_shadow", start, end, [(0, 152), (22, 152), (22, 128), (6, 124), (6, 0)], 16, is_open=False)
        mesh.box("marking_white", (1232, 1236), (lo + 70 + (hi - lo - 140) * 0.5 - 40, lo + 70 + (hi - lo - 140) * 0.5 + 40), (3600, 3602)) if not detail_shapes.is_lean else None
        for x in (1330, 1270):
            rod(mesh, "galvanised", (x, lo + 20, DECK + 60), (x, hi - 20, DECK + 60), 22, 6)


def radiator(mesh, level, s, direction):
    """Slanted frame with a grille at the end of a car, over the joint."""
    if level == 2:
        return
    foot, top = s, s + direction * 330
    for x0, x1 in ((700, 1250), (60, 600)):
        height = 3900 if x0 > 600 else 4130
        a, b = (x0, foot, 3400), (x1, foot, 3400)
        c, d = (min(x1, 1060) if x0 > 600 else x1, top, height), (x0, top, height)
        face = [a, b, c, d]
        facing(mesh, "roof_box", face, (0, -direction, 0.2))
        back = [(p[0], p[1] + direction * 50, p[2]) for p in face]
        facing(mesh, "roof_shadow", back, (0, direction, -0.2))
        centre = middle_of(face)
        for p, q, r, t in ((a, b, back[1], back[0]), (b, c, back[2], back[1]), (c, d, back[3], back[2]), (d, a, back[0], back[3])):
            facing(mesh, "roof_box", [p, q, r, t], tuple((m + n) / 2 - o for m, n, o in zip(p, q, centre)))
        if not detail_shapes.is_lean and level == 0:
            inner = [tuple(m + (p - m) * 0.84 - (direction * 3 if k == 1 else 0) for k, (p, m) in enumerate(zip(corner, centre))) for corner in face]
            facing(mesh, "roof_shadow", inner, (0, -direction, 0.2))


def middle_of(points):
    return [sum(axis) / len(points) for axis in zip(*points)]


def pipes(mesh, level, s0, s1):
    """Short gap between two covers: ducts, valves and the boxes of the compressor."""
    box(mesh, level, (0, 620), (s0 + 60, s1 - 40), (DECK, 3930), louvres=8)
    box(mesh, level, (700, 1150), (s0 + 260, s1 - 120), (DECK, 3640), "roof_cover")
    if level == 0:
        for x, z, radius in ((1250, 3600, 34), (1180, 3680, 26), (1010, 3720, 40)):
            rod(mesh, "galvanised", (x, s0 - 60, z), (x, s1 + 60, z), radius, 8)
        for s in (s0 + 120, s1 - 160):
            mesh.box("roof_box", (980, 1290), (s, s + 30), (3330, 3770), without=("bottom",))


def insulator(mesh, level, x, y, foot, top, radius=70, material="insulator_brown"):
    sheds = max(2, round((top - foot) / 60))
    if level == 0:
        pitch = (top - foot) / sheds
        profile = [value for k in range(sheds) for value in ((k * pitch + 4, radius * 0.62), (k * pitch + pitch * 0.5, radius), (k * pitch + pitch * 0.62, radius * 0.62))]
        spindle(mesh, material, (x, y, foot), (x, y, top), [(0, radius * 0.62), *profile, (top - foot, radius * 0.5)], 10)
    elif level == 1:
        rod(mesh, material, (x, y, foot), (x, y, top), radius * 0.8, 6)


def nose_roof(level):
    """Covers over the cab and the technical room behind it, from the nose to NOSE_LENGTH."""
    mesh = FacetMesh()
    start, end = 2790, 4300
    if level < 2:
        crest = [(NOSE_END_LINE(z), along(z)) for z in (3500, 3560, 3900, 4150, 4300, 4320)]
        # Strip of the skin between the slanted end of the nose and the first cover.
        sheet(mesh, SKIN, "nose_mask", Polygon([*crest, (3290, ROOF_MIDDLE), (3290, along(3500))]), paints=[("line_red", area(2000, 3330, 3400, 3930))])
        # Between both, a dark filling: nothing shows through the joint.
        core(mesh, 3284, 3346, 10, foot=3330, count=None)
        cover(mesh, level, 3330, 4270, holes=[(3420, 3600, 3560, 3800)], slats=[(3700, 4150, 3600, 3980)])
        x, z = on_skin(along(3500))
        facing(mesh, "roof_box", [(x - 12, 2720, z), (x - 12, end, z), (0, end, z - 190), (0, 2720, z - 190)], (0, 0, 1))
    else:
        core(mesh, start, end, 0, material="roof_cover", count=4)
    return mesh


def NOSE_END_LINE(z):
    return interpolate(NOSE_END, z)


def ribs(mesh, s0, s1):
    """Pressed ribs along the crest of a dome, only for the bakes."""
    if detail_shapes.is_lean:
        return
    t = along(4060)
    while t < ROOF_MIDDLE - 10:
        sheet(mesh, SKIN, "roof_rib", LineString([(s0 + 60, t), (s1 - 60, t)]).buffer(13, cap_style="flat"), depth=-9)
        t += 58
    for z in (3830,):
        sheet(mesh, SKIN, "sign_blue", LineString([(s0 + 40, along(z)), (s1 - 40, along(z))]).buffer(7, cap_style="flat"), depth=-0.7)


def lifting_eye(mesh, s, z=3240):
    SKIN.stud(mesh, "bare_steel", s, along(z), [(0, 34), (8, 34), (10, 22), (26, 20), (30, 0)], 8)
