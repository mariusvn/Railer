"""Large hood over the engine, small one over the air reservoirs and the battery."""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import rod, tube
from .dimensions import *
from .surfaces import *

ORANGE, BROWN, WHITE, ROOF, SHADOW = "shunter_orange", "shunter_brown", "shunter_white", "shunter_roof", "deep_shadow"
LARGE_BANDS = [(BROWN, PLATFORM, BROWN_BOTTOM), (ORANGE, BROWN_BOTTOM, HOOD_BROWN), (BROWN, HOOD_BROWN, HOOD_WHITE), (WHITE, HOOD_WHITE, LARGE_SEAM)]
SMALL_BANDS = [(BROWN, PLATFORM, BROWN_BOTTOM), (ORANGE, BROWN_BOTTOM, CAB_BROWN), (BROWN, CAB_BROWN, 2925), (WHITE, 2925, SMALL_SEAM)]
RADIATOR = (-5400, -4300)
RADIATOR_OPENING = (-5330, -4370, 1800, 2610)
LARGE_CORNER, SMALL_CORNER = 60, 100
FAN = (0, -4760, 505)
GRATING = (-740, -385, -3000, -720)


def painted(mesh, face, bands, outline_range, holes=()):
    """Side of a hood with its coloured bands."""
    first, last = outline_range
    shape = line(first, last, bands[0][1], bands[-1][2])
    face.sheet(mesh, ORANGE, shape, holes, [(paint, line(first - 1, last + 1, low, high)) for paint, low, high in bands])


def corner(mesh, side, y, towards, radius, bands):
    """Round upright edge between a side and an end. `towards` is -1 at the front."""
    steps = finely(3, 7)
    centre = (side * (HOOD_HALF_WIDTH - radius), y - towards * radius)
    points = [(centre[0] + side * radius * math.cos(t), centre[1] + towards * radius * math.sin(t)) for t in (math.pi / 2 * k / steps for k in range(steps + 1))]
    rows = [(ORANGE, bands[0][1], bands[-1][2])] if detail_shapes.is_lean else bands
    for paint, low, high in rows:
        for a, b in zip(points, points[1:]):
            face = [(*a, low), (*b, low), (*b, high), (*a, high)]
            mesh.patch(paint, face if side * towards > 0 else face[::-1])


def knob(mesh, face, a, b):
    """Head of a quarter-turn lock, in its cup."""
    if detail_shapes.is_coarse:
        return
    face.stud(mesh, BROWN, a, b, [(-1, 34), (8, 34), (9, 25), (20, 22)] if not detail_shapes.is_lean else [(-1, 33), (17, 26)], 10)


def gap(mesh, face, a0, a1, b0, b1, width=7):
    """Dark joint. Baked."""
    if not detail_shapes.is_lean:
        face.sheet(mesh, SHADOW, line(a0 - (width / 2 if a0 == a1 else 0), a1 + (width / 2 if a0 == a1 else 0), b0 - (width / 2 if b0 == b1 else 0), b1 + (width / 2 if b0 == b1 else 0)), depth=-0.8)


def panel(mesh, face, first, last, low=PANEL_BOTTOM, high=PANEL_TOP, locks=True):
    """Removable sheet with its joints and its two locks."""
    gap(mesh, face, first, first, low, high)
    gap(mesh, face, last, last, low, high)
    gap(mesh, face, first, last, high, high)
    gap(mesh, face, first, last, low, low)
    for a in (first + 68, last - 68) if locks else ():
        knob(mesh, face, a, high - 38)


def low_louvres(mesh, face, first, last):
    middle = (first + last) / 2
    if detail_shapes.is_coarse:
        return
    louvres(mesh, face, ORANGE, (middle - 238, middle + 238), (1722, 2002), 6)


def air_filters(mesh, face, first, last, material=ORANGE):
    """Two framed wire filters, one above the other."""
    for low, high in ((1690, 2310), (2345, 2965)):
        outer = line(first + 14, last - 14, low, high)
        inner = line(first + 62, last - 62, low + 48, high - 48)
        if detail_shapes.is_coarse:
            face.sheet(mesh, "filter_mesh", outer, depth=-4)
            continue
        face.plate(mesh, material, outer.difference(inner), 30)
        face.sheet(mesh, "filter_mesh", inner, depth=-8)
        if not detail_shapes.is_lean:
            for k in range(1, 20):
                a = first + 62 + k * (last - first - 124) / 20
                face.box(mesh, "filter_wire", (a - 3.5, a + 3.5), (low + 48, high - 48), 5, -8)
                b = low + 48 + k * (high - low - 96) / 20
                face.box(mesh, "filter_wire", (first + 62, last - 62), (b - 3.5, b + 3.5), 5, -8)
        for a, b in ((first + 120, high - 12), (last - 120, low + 12), (last - 26, (low + high) / 2)):
            face.box(mesh, "dirty_steel", (a - 20, a + 20), (b - 14, b + 14), 18, -30)


def radiator(mesh, face):
    """Opening behind wire netting, with the elements of the radiator."""
    first, last, low, high = RADIATOR_OPENING
    shape = line(first, last, low, high)
    opening(mesh, face, SHADOW, shape, 130, "interior_dark")
    for a, b in ((first + 12, first + 24), (last - 24, last - 12)) if not detail_shapes.is_coarse else ():
        face.box(mesh, "dirty_steel", (a, b), (low, high), 20, 40)
    count = finely(12, 48)
    for k in range(count) if not detail_shapes.is_coarse else ():
        a = first + (k + 0.5) * (last - first) / count
        face.box(mesh, "interior_dark", (a - 400 / count, a + 400 / count), (low, high), 40, 128)
    if not detail_shapes.is_coarse:
        for k in range(1, 4):
            b = low + k * (high - low) / 4
            face.box(mesh, "dirty_steel", (first, last), (b - 9, b + 9), 10, 62)
    gap(mesh, face, *RADIATOR, PANEL_TOP, PANEL_TOP)
    for a in RADIATOR:
        gap(mesh, face, a, a, PANEL_BOTTOM, PANEL_TOP)
    if not detail_shapes.is_lean:
        for a in (RADIATOR[0] + 30, sum(RADIATOR) / 2, RADIATOR[1] - 30):
            for b in (PANEL_TOP - 25, 2700, 1690):
                face.stud(mesh, BROWN if b > HOOD_BROWN else ORANGE, a, b, [(-1, 9), (5, 9)], 6)


def large_side(mesh, side):
    face = side_face(side, HOOD_HALF_WIDTH)
    first, low, last, high = RADIATOR_OPENING[0], RADIATOR_OPENING[2], RADIATOR_OPENING[1], RADIATOR_OPENING[3]
    painted(mesh, face, LARGE_BANDS, (LARGE_FRONT + LARGE_CORNER, LARGE_REAR), [line(first, last, low, high)])
    radiator(mesh, face)
    panel(mesh, face, -6030, -5430)
    # From the front: two panels, four with louvres, then five up to the cab.
    near = [JOINTS[0] - 30 - PANEL * k for k in (2, 1, 0)]
    middle = [JOINTS[0] + 58 + PANEL * k for k in range(5)]
    far = [JOINTS[1] + 30 + PANEL * k for k in range(6)]
    for index, (a, b) in enumerate(zip(near, near[1:])):
        # The left side has a filter in the place of the first louvres.
        if side > 0 and index == 0:
            air_filters(mesh, face, a, b)
        else:
            low_louvres(mesh, face, a, b)
        panel(mesh, face, a, b, locks=True)
    for a, b in zip(middle, middle[1:]):
        low_louvres(mesh, face, a, b)
        panel(mesh, face, a, b)
    for index, (a, b) in enumerate(zip(far, far[1:])):
        # Counted from the large hood: on both sides, the filters come before the last panel.
        if index in (2, 3):
            air_filters(mesh, face, a, b)
        panel(mesh, face, a, b)
    for y in JOINTS[:2]:
        for shift in (-14, 40):
            gap(mesh, face, y + shift, y + shift, PLATFORM, LARGE_SEAM, 8)
    for k in range(5) if not detail_shapes.is_lean else ():
        knob(mesh, face, far[k] + PANEL / 2, 1700)


def large_end(mesh):
    face = front_face(LARGE_FRONT)
    painted(mesh, face, LARGE_BANDS, (LARGE_CORNER - HOOD_HALF_WIDTH, HOOD_HALF_WIDTH - LARGE_CORNER))
    for a in (-540, 0, 540):
        gap(mesh, face, a, a, 1690, 2985, 8)
    for b in (1690, 2985):
        gap(mesh, face, -540, 540, b, b, 8)
    if detail_shapes.is_coarse:
        return
    for a in (-540, 540):
        for b in (1830, 2290, 2860):
            face.box(mesh, ORANGE if b < HOOD_BROWN else BROWN, (a - 13, a + 13), (b - 40, b + 40), 16)
    face.box(mesh, "dirty_steel", (12, 30), (2230, 2350), 30)
    # Rain strip over the doors, which goes round the place of the old round plate.
    points = [(-640, 3012), (-190, 3012), (-165, 2998), *arc((0, 3030), 150, 200, 340, finely(5, 14)), (165, 2998), (190, 3012), (640, 3012)]
    for (a0, b0), (a1, b1) in zip(points, points[1:]):
        low, high = ([face.place(a, b, depth) for a, b in ((a0, b0), (a1, b1), (a1, b1 + 12), (a0, b0 + 12))] for depth in (0, -18))
        face.skin(mesh, WHITE, low, high)


def small_hood(mesh):
    for side in SIDES:
        face = side_face(side, HOOD_HALF_WIDTH)
        painted(mesh, face, SMALL_BANDS, (SMALL_FRONT, SMALL_REAR - SMALL_CORNER))
        for a, b in ((4955, 5560), (5590, 6215)):
            panel(mesh, face, a, b, high=2905)
            if not detail_shapes.is_coarse:
                louvres(mesh, face, ORANGE, (a + 62, b - 62), (1722, 2002), 6)
        gap(mesh, face, 4880, 4880, PLATFORM, SMALL_SEAM, 8)
        corner(mesh, side, SMALL_REAR, 1, SMALL_CORNER, SMALL_BANDS)
    painted(mesh, rear_face(SMALL_REAR), SMALL_BANDS, (SMALL_CORNER - HOOD_HALF_WIDTH, HOOD_HALF_WIDTH - SMALL_CORNER))


def plan(inset, front, rear, radius, is_front_round):
    """Outline of a roof seen from above, open towards the cab: from one corner at the cab round the end to the other."""
    half, steps = HOOD_HALF_WIDTH + 12 - inset, finely(3, 7)
    radius = max(radius - inset, 20)
    end, cab, way = (front - 12 + inset, rear, -1) if is_front_round else (rear + 12 - inset, front, 1)
    left = [(half - radius + radius * math.cos(t), end - way * radius + way * radius * math.sin(t)) for t in (math.pi / 2 * k / steps for k in range(steps + 1))]
    return [(half, cab), *left, *((-x, y) for x, y in left[::-1]), (-half, cab)]


def roof(mesh, front, rear, seam, top, radius, is_front_round, holes=()):
    """Cover with round edges, over the sides of a hood. `top(y)` is its height."""
    bend, steps = 92, finely(3, 7)
    levels = [(0, -24), (0, 0)] + [(1 - math.cos(t), None, math.sin(t)) for t in (math.pi / 2 * k / steps for k in range(1, steps + 1))]
    rings = []
    for level in levels:
        outline = plan(bend * level[0], front, rear, radius, is_front_round)
        if level[1] is not None:
            # The foot of the cover, then the start of its bend.
            rings.append([(x, y, seam - 14 if level[1] < 0 else top(y) - bend) for x, y in outline])
        else:
            rings.append([(x, y, top(y) - bend + bend * level[2]) for x, y in outline])
    for low, high in zip(rings, rings[1:]):
        for k in range(len(low) - 1):
            # The outline turns clockwise when the round end is the front.
            face = [low[k], low[k + 1], high[k + 1], high[k]]
            mesh.patch(ROOF, face[::-1] if is_front_round else face)
    lip = plan(14, front, rear, radius, is_front_round)
    for k in range(len(lip) - 1):
        face = [(*lip[k], seam - 14), (*lip[k + 1], seam - 14), rings[0][k + 1], rings[0][k]]
        mesh.patch(ROOF, face[::-1] if is_front_round else face)
    top_outline = [(x, y) for x, y, _ in rings[-1]]
    Sheet(ROOF, top_outline if not is_front_round else top_outline[::-1]).cut(*holes).build(mesh, lambda x, y: (x, y, top(y)))


def handle(mesh, x, y, z, along=True, material=ROOF):
    """Lifting loop on its two feet."""
    if detail_shapes.is_coarse:
        return
    place = (lambda a, b: (x, y + a, z + b)) if along else (lambda a, b: (x + a, y, z + b))
    tube(mesh, material, [place(-70, -2), place(-62, 44), place(-40, 56), place(40, 56), place(62, 44), place(70, -2)], 9, 6, 1)
    for a in (-70, 70):
        face = top_face(z)
        centre = (x, y + a) if along else (x + a, y)
        face.box(mesh, material, (centre[0] - 16, centre[0] + 16), (centre[1] - 30, centre[1] + 30), 8)


def fan(mesh):
    """Cooling fan below its guard."""
    x, y, radius = FAN
    face, sides = top_face(LARGE_TOP), finely(20, 64)
    ring = lambda r, z: [(x + r * math.cos(math.tau * k / sides), y + r * math.sin(math.tau * k / sides), z) for k in range(sides)]
    profile = [(radius + 40, LARGE_TOP), (radius + 40, LARGE_TOP + 22), (radius, LARGE_TOP + 22), (radius, LARGE_TOP - 240)]
    for (r0, z0), (r1, z1), paint in zip(profile, profile[1:], (ROOF, ROOF, SHADOW)):
        low, high = ring(r0, z0), ring(r1, z1)
        for k in range(sides):
            j = (k + 1) % sides
            mesh.patch(paint, [low[k], low[j], high[j], high[k]])
    mesh.polygon(SHADOW, ring(radius, LARGE_TOP - 240))
    mesh.turned("interior_dark", "z", (x, y, 0), [(LARGE_TOP - 236, 0), (LARGE_TOP - 236, 150), (LARGE_TOP - 90, 130), (LARGE_TOP - 90, 0)], finely(10, 24))
    for k in range(8):
        a = math.tau * k / 8
        out, across_ = (math.cos(a), math.sin(a)), (-math.sin(a), math.cos(a))
        point = lambda r, s, z: (x + r * out[0] + s * across_[0], y + r * out[1] + s * across_[1], LARGE_TOP - z)
        blade = [point(130, -60, 190), point(480, -95, 180), point(480, 95, 110), point(130, 60, 130)]
        facing(mesh, "interior_dark", blade, (0, 0, 1))
        facing(mesh, "interior_dark", [(a, b, c - 6) for a, b, c in blade], (0, 0, -1))
    plate = disc(x, y, 205, finely(4, 10))
    face.plate(mesh, ROOF, plate, 8, -14)
    for k in range(finely(8, 24)):
        a = math.tau * k / finely(8, 24)
        rod(mesh, ROOF, (x + 200 * math.cos(a), y + 200 * math.sin(a), LARGE_TOP + 16), (x + radius * math.cos(a), y + radius * math.sin(a), LARGE_TOP + 16), 5, 5)
    for r in (300, 400) if detail_shapes.is_lean else (250, 300, 350, 400, 450):
        loop = [(x + r * math.cos(math.tau * k / sides), y + r * math.sin(math.tau * k / sides), LARGE_TOP + 16) for k in range(sides + 1)]
        detail_shapes.swept(mesh, ROOF, loop, [5] * len(loop), 4)


def grating(mesh):
    """Expanded metal along the edge of the roof, over the exhaust silencer."""
    x0, x1, y0, y1 = GRATING
    face = top_face(LARGE_TOP)
    opening(mesh, face, SHADOW, line(x0 + 26, x1 - 26, y0 + 26, y1 - 26), 60, "filter_mesh" if detail_shapes.is_coarse else "soot")
    face.plate(mesh, ROOF, line(x0, x1, y0, y1).difference(line(x0 + 26, x1 - 26, y0 + 26, y1 - 26)), 14)
    if detail_shapes.is_coarse:
        return
    # Crossed strips: real ones in the sculpted model, a sheet that carries their picture in the game.
    if detail_shapes.is_lean:
        face.sheet(mesh, ROOF, line(x0 + 26, x1 - 26, y0 + 26, y1 - 26), depth=2)
        return
    face.sheet(mesh, "soot", line(x0 + 26, x1 - 26, y0 + 26, y1 - 26), depth=2)
    width, pitch = x1 - x0 - 52, 42
    for k in range(-8, int((y1 - y0) / pitch) + 1):
        for way in (1, -1):
            start = y0 + 26 + k * pitch
            a, b = (x0 + 26, start), (x1 - 26, start + width)
            if way < 0:
                a, b = (x1 - 26, start), (x0 + 26, start + width)
            strip = Sheet(ROOF, [(a[0], a[1] - 5), (b[0], b[1] - 5), (b[0], b[1] + 5), (a[0], a[1] + 5)][::way]).outline.intersection(line(x0 + 26, x1 - 26, y0 + 26, y1 - 26))
            for polygon in getattr(strip, "geoms", [strip]):
                if polygon.area > 30:
                    face.plate(mesh, ROOF, polygon, 5, 2)


def roof_equipment(mesh):
    face = top_face(LARGE_TOP)
    fan(mesh)
    grating(mesh)
    # Hatches over the engine.
    for a, b in ((-3000, -2245), (-2235, -1485), (-1475, -720)):
        face.plate(mesh, ROOF, line(-335, 735, a, b), 14)
        for y in (a + 130, b - 130):
            for x in (-318, 718):
                face.box(mesh, ROOF, (x - 16, x + 16), (y - 45, y + 45), 12, -14)
    handle(mesh, 480, -2640, LARGE_TOP + 14, False)
    handle(mesh, -80, -2640, LARGE_TOP + 14, False)
    handle(mesh, 480, -1090, LARGE_TOP + 14, False)
    handle(mesh, -80, -1090, LARGE_TOP + 14, False)
    face.plate(mesh, ROOF, line(-645, 645, -350, 105), 30)
    for y in (-5750, -3650, 340, 1500):
        for side in SIDES:
            handle(mesh, side * 700, y, LARGE_TOP)
    # Filler cap of the cooling water, and a vent.
    face.stud(mesh, ROOF, -60, -3700, [(0, 95), (24, 95), (26, 40), (70, 40), (72, 62), (92, 62)], finely(10, 20))
    face.stud(mesh, ROOF, 330, -3560, [(0, 40), (60, 40), (64, 54), (84, 50)], finely(8, 16))
    if not detail_shapes.is_coarse:
        # Long bar on the left edge.
        x, z = 800, LARGE_TOP - 6
        tube(mesh, ROOF, [(x, -3000, z), (x, -2985, z + 52), (x, -2955, z + 60), (x, -735, z + 60), (x, -705, z + 52), (x, -690, z)], 9, 6, 1)
    for y in JOINTS[:2]:
        if not detail_shapes.is_lean:
            face.box(mesh, SHADOW, (-770, 770), (y + 9, y + 17), 1)
    # Small hood: two handles on its slope.
    for side in SIDES:
        handle(mesh, side * 690, 5640, small_top(5640))


def hoods(level):
    mesh = FacetMesh()
    for side in SIDES:
        large_side(mesh, side)
        corner(mesh, side, LARGE_FRONT, -1, LARGE_CORNER, LARGE_BANDS)
    large_end(mesh)
    small_hood(mesh)
    x0, x1, y0, y1 = GRATING
    holes = (disc(*FAN, finely(5, 16)), line(x0 + 26, x1 - 26, y0 + 26, y1 - 26)) if level < 2 else ()
    roof(mesh, LARGE_FRONT, LARGE_REAR, LARGE_SEAM, lambda y: LARGE_TOP, LARGE_CORNER + 12, True, holes)
    roof(mesh, SMALL_FRONT, SMALL_REAR, SMALL_SEAM, small_top, SMALL_CORNER + 12, False)
    if level < 2:
        roof_equipment(mesh)
    return mesh
