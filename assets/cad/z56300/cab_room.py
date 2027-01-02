"""Linings, windscreen frame, ceiling, doors, rear wall, seat, and what shows behind the window of the rear door."""

from shapely.geometry import Polygon, box

from ..shared.facets import FacetMesh
from ..z27500 import cab_seat
from ..z27500.cab_shapes import collar, disc, frame, hinge, pane, plate
from ..z27500.detail_shapes import chamfered_box, rod, spindle, tube
from .cab_controls import on
from .cab_desk import printed
from .cab_frame import *
from .dimensions import along as skin_length
from .dimensions import nose_u, on_skin
from .nose import DOOR_GLASS, EDGE as NOSE_EDGE, FACE, MASK_DEPTH, windscreen
from .skin import SKIN, area, facing, reveal, sheet, split_ring

GREY, PALE, MESH, DOOR_PAINT, RUBBER = "lining_grey", "lining_light", "ceiling_mesh", "door_grey", "window_rubber"
DEPTH = 78
DOOR_S = (2660, 3390)
# Passage behind the cab, seen through the window of the rear door.
PASSAGE_END = 5400


def windscreen_frame(mesh, level):
    """Black rubber around the glass, and the lining around it."""
    # The left half goes on over the middle, so that its border has no side there.
    half_glass = windscreen()
    whole = half_glass.union(box(-400, half_glass.bounds[1], 1, half_glass.bounds[3]))
    left = box(0, 0, NOSE_EDGE, 4300)
    rubber, hole = whole.buffer(34), whole.buffer(30)
    rows = (2600, 2900, 3200, 3500) if level == 0 else (2900,)
    inside, half = FacetMesh(), FacetMesh()
    sheet(inside, FACE, RUBBER, rubber.difference(whole).intersection(left), depth=MASK_DEPTH + 18, rows=rows, columns=(230, 450, 620))
    # Behind the cabinets the walls take over.
    low = Polygon([(0, 2330), *[(nose_u(side_wall(1600, z, DEPTH), z), z) for z in (2330, 2500, 2700, 2900, 3060)], (0, 3060)])
    around = low.union(box(0, 3059, NOSE_EDGE, 3800)).difference(hole)
    sheet(inside, FACE, GREY, around, depth=DEPTH, rows=(2700, 3000, 3300, 3600), columns=(450, 620, 800, 1180, 1590))
    half.add(inside.reversed())
    # Sides of the hole, seen from the seat.
    for start, end, ring in ((MASK_DEPTH + 8, MASK_DEPTH + 18, half_glass), (MASK_DEPTH + 18, DEPTH, hole.intersection(left))):
        points = split_ring(ring, rows)
        for a, b in zip(points, points[1:] + points[:1]):
            if max(a[0], b[0]) > 1:
                half.patch(RUBBER, [FACE.place(*a, start), FACE.place(*b, start), FACE.place(*b, end), FACE.place(*a, end)])
    mesh.add(half).add(half.mirrored())


def visor(mesh, level):
    """Header between the glass and the ceiling, with the roller blind."""
    front, back = [], []
    for x in (-1250, -900, -450, 0, 450, 900, 1250):
        px, s, z = nose_point(nose_u(abs(x), 3430), 3430, DEPTH)
        # The nose goes back at its sides: there the header would pass behind the ceiling and turn over.
        front.append((math.copysign(px, x) if x else 0, min(s, 1700), z))
        back.append((x * 1.02, 1800, CEILING))
    for a, b, c, d in zip(front, front[1:], back, back[1:]):
        facing(mesh, GREY, [a, b, d], (0, 0.5, -1))
        facing(mesh, GREY, [a, d, c], (0, 0.5, -1))
    # Lid over the joints of the header, where the sky came through. Only its lower face exists: nothing shows from outside.
    edge = []
    for x in range(-1400, 1401, 100):
        px, s, _ = nose_point(nose_u(abs(x), 3450), 3450, 40)
        edge.append((math.copysign(max(px, abs(x)), x), min(s, 1580)))
    for (x0, s0), (x1, s1) in zip(edge, edge[1:]):
        facing(mesh, GREY, [(x0, s0, 3450), (x1, s1, 3450), (x1, 1900, 3450), (x0, 1900, 3450)], (0, 0, -1))
    for side in (-1, 1):
        facing(mesh, GREY, [(side * 1400, edge[0][1], 2960), (side * 1400, 1900, 2960), (side * 1400, 1900, 3450), (side * 1400, edge[0][1], 3450)], (-side, 0, 0))
    # Board behind the roller: the top of the glass showed over it.
    facing(mesh, GREY, [(-760, 1606, 3290), (760, 1606, 3290), (760, 1606, 3470), (-760, 1606, 3470)], (0, 1, 0))
    rod(mesh, "blind_cloth", (-560, 1640, 3318), (560, 1640, 3318), 27, 32)
    mesh.box("satin_aluminium", (-565, 565), (1604, 1616), (3240, 3262))
    facing(mesh, "blind_cloth", [(-556, 1618, 3330), (556, 1618, 3330), (556, 1611, 3260), (-556, 1611, 3260)], (0, 1, 0))
    facing(mesh, "blind_cloth", [(-556, 1617, 3330), (556, 1617, 3330), (556, 1610, 3260), (-556, 1610, 3260)], (0, -1, 0))


def ceiling(mesh, level):
    """Perforated panels between two coves, a grille, lamps."""
    half = 940
    cove = [(half, CEILING), (1130, 3205), (1260, 3120), (1330, 3000)]
    facing(mesh, MESH, [(-half, 1800, CEILING), (half, 1800, CEILING), (half, BULKHEAD, CEILING), (-half, BULKHEAD, CEILING)], (0, 0, -1))
    for side in (-1, 1):
        for (x0, z0), (x1, z1) in zip(cove, cove[1:]):
            facing(mesh, PALE, [(side * x0, 1620, z0), (side * x1, 1620, z1), (side * x1, BULKHEAD, z1), (side * x0, BULKHEAD, z0)], (-side, 0, -1))
        facing(mesh, PALE, [(side * 1330, 1620, 3000), (side * 1400, 1620, 2990), (side * 1400, BULKHEAD, 2990), (side * 1330, BULKHEAD, 3000)], (0, 0, -1))
        facing(mesh, PALE, [(side * 900, 1799, CEILING), (side * 940, 1799, CEILING), (side * 940, 1620, CEILING), (side * 900, 1620, CEILING)], (0, 0, -1))
        if level == 0:
            facing(mesh, "joint_shadow", [(side * (half - 2), 1800, CEILING - 0.6), (side * (half + 2), 1800, CEILING - 1), (side * (half + 2), BULKHEAD, CEILING - 1), (side * (half - 2), BULKHEAD, CEILING - 0.6)], (0, 0, -1))
            for s in (2000, 2900):
                flat = FacetMesh()
                collar(flat, "satin_aluminium", 0, 0, [(0, 46), (5, 46), (8, 42), (8, 36), (4, 34)], 40)
                disc(flat, "light_diffuser", 0, 0, 4, 34, 40)
                mesh.add(flat.mapped(lambda p, s=s, side=side: (side * 560 + p[0], s - p[1], CEILING - p[2])))
    if level == 0:
        for s in (2420, 3040):
            facing(mesh, "joint_shadow", [(-half, s, CEILING - 0.6), (half, s, CEILING - 0.6), (half, s + 3, CEILING - 0.6), (-half, s + 3, CEILING - 0.6)], (0, 0, -1))
        grille = FacetMesh()
        frame(grille, "satin_aluminium", [(620, 210, 0), (620, 210, 7), (580, 170, 7), (580, 170, 1)], 6, 3)
        pane(grille, 580, 170, 1, material="deep_shadow")
        for k in range(12):
            grille.box("satin_aluminium", (-290, 290), (-82 + 15 * k, -76 + 15 * k), (1, 6), without=("bottom",))
        mesh.add(grille.mapped(lambda p: (p[0], 3350 - p[1], CEILING - p[2])))


def bead(mesh, side, edge):
    """Round rubber around the window of a door, in one piece."""
    path = [(side * x, s, z) for s, t in edge for x, z in [on_skin(t, DEPTH - 14)]]
    sections = []
    for before, here, after in zip(path[-1:] + path[:-1], path, path[1:] + path[:1]):
        ahead = unit(subtract(after, before))
        out = unit(cross(ahead, (side, 0, 0)))
        sections.append([tuple(h + 9 * (math.cos(a) * o - side * math.sin(a) * i) for h, o, i in zip(here, out, (1, 0, 0))) for a in (math.tau * k / 12 for k in range(12))])
    for a, b, here in zip(sections, sections[1:] + sections[:1], path):
        for k in range(12):
            four = [a[k], b[k], b[(k + 1) % 12], a[(k + 1) % 12]]
            towards = subtract(a[k], here)
            facing(mesh, RUBBER, [four[0], four[1], four[2]], towards)
            facing(mesh, RUBBER, [four[0], four[2], four[3]], towards)


def walls(mesh, level):
    """Sides of the cab, with the doors to the outside."""
    rows = [skin_length(z) for z in (1500, 2000, 2500, 2900, 3080)]
    hole = area(*DOOR_GLASS, 50, 8)
    half = FacetMesh()
    lined = FacetMesh()
    leaf = area(DOOR_S[0], DOOR_S[1], FLOOR + 30, 2985, 40)
    wall = Polygon([(2440, skin_length(FLOOR)), (BULKHEAD, skin_length(FLOOR)), (BULKHEAD, skin_length(3060)), (2440, skin_length(3060))])
    sheet(lined, SKIN, GREY, wall, [leaf], depth=DEPTH, rows=rows)
    sheet(lined, SKIN, DOOR_PAINT, leaf, [hole], depth=DEPTH - 14, rows=rows)
    half.add(lined.reversed())
    ring = split_ring(leaf, rows)
    for a, b in zip(ring, ring[1:] + ring[:1]):
        half.patch(RUBBER, [SKIN.place(*a, DEPTH - 14), SKIN.place(*b, DEPTH - 14), SKIN.place(*b, DEPTH), SKIN.place(*a, DEPTH)])
    reveal(half, SKIN, RUBBER, hole, DEPTH - 14, 12, rows=rows)
    # Forward of the door the side follows the nose, down to the floor.
    stations = [1598, 1800, 2050, 2300, 2440]
    heights = [FLOOR, 1600, 2100, 2600, 3060]
    for s0, s1 in zip(stations, stations[1:]):
        for z0, z1 in zip(heights, heights[1:]):
            a, b, c, d = ((side_wall(s, z, DEPTH), s, z) for s, z in ((s0, z0), (s1, z0), (s1, z1), (s0, z1)))
            for three in ([a, b, c], [a, c, d]):
                facing(half, GREY, three, (-1, 0, 0))
    mesh.add(half).add(half.mirrored())
    for side in (-1, 1):
        x = lambda z, inwards=0: side * (on_skin(skin_length(z), DEPTH - 14)[0] - inwards)
        if level == 0:
            # Frame of the window, latch, handrails, hinges, coat hook.
            bead(mesh, side, split_ring(hole.buffer(16), rows))
            chamfered_box(mesh, "satin_aluminium", sorted((x(2200), x(2200, 26))), (2700, 2770), (2090, 2290), 6)
            tube(mesh, "satin_aluminium", [(x(2230, 26), 2736, 2230), (x(2230, 64), 2736, 2230), (x(2230, 68), 2790, 2230), (x(2230, 66), 2868, 2226)], 9, 14, 5)
            for s, z0, z1 in ((2600, 1560, 2720), (3440, 1560, 2720)):
                path = [(side * (on_skin(skin_length(z), DEPTH)[0] - inwards), s, z) for z, inwards in ((z0, 0), (z0 + 20, 56), (z1 - 20, 56), (z1, 0))]
                mesh.bar("brushed_steel", path, 26, 20)
            for z in (1420, 2160, 2840):
                hinge(mesh, x(z, 8), 3396, z, z + 90, 8)
            chamfered_box(mesh, "satin_plastic", sorted((x(1700), x(1700, 16))), (2860, 3180), (1500, 1740), 8)
        # Heater along the foot of the wall.
        chamfered_box(mesh, PALE, sorted((side * 1385, side * 1300)), (1900, 2560), (FLOOR, FLOOR + 210), 8)
        if level == 0:
            for k in range(14):
                mesh.box("deep_shadow", sorted((side * 1301, side * 1298.5)), (1940 + 44 * k, 1966 + 44 * k), (FLOOR + 50, FLOOR + 170), without=("left" if side > 0 else "right",))


def floor(mesh, level):
    facing(mesh, "floor_rubber", [(-1400, 1150, FLOOR), (1400, 1150, FLOOR), (1400, BULKHEAD, FLOOR), (-1400, BULKHEAD, FLOOR)], (0, 0, 1))
    if level == 0:
        for side in (-1, 1):
            facing(mesh, "cab_floor_plate", [(side * 1180, 2640, FLOOR + 1), (side * 1385, 2640, FLOOR + 1), (side * 1385, 3410, FLOOR + 1), (side * 1180, 3410, FLOOR + 1)], (0, 0, 1))


DOOR_HALF, DOOR_TOP = 340, 1960
WINDOW = (190, 980, 1780)


def rear_wall(mesh, level):
    """Wall behind the seat: a cupboard of breakers on each side, the door to the technical room in the middle."""
    sheet_ = FacetMesh()
    top = CEILING - FLOOR
    width = lambda v: side_wall(BULKHEAD - 1, min(FLOOR + max(v, 1), 3060), DEPTH) + 2
    for side in (-1, 1):
        outer = [(side * width(v), v, 0) for v in (0, 400, 1000, 1600, 1830)] + [(side * 1260, 1940, 0), (side * 1130, 2025, 0), (side * 940, top, 0)]
        wall = [(side * (DOOR_HALF + 10), 0, 0), *outer, (side * (DOOR_HALF + 10), top, 0)]
        sheet_.polygon(GREY, wall if side > 0 else wall[::-1])
        for v0, v1 in ((60, 900), (940, 1880)):
            door = FacetMesh()
            plate(door, PALE, 700, v1 - v0, 8, 0, 14, side * 800, (v0 + v1) / 2, 3)
            sheet_.add(door)
            if level == 0:
                chamfered_box(sheet_, "satin_plastic", (side * 480 - 12, side * 480 + 12), ((v0 + v1) / 2 - 42, (v0 + v1) / 2 + 42), (14, 26), 4)
                for v in (v0 + 90, v1 - 90):
                    sheet_.box("brushed_steel", (side * 1148 - 8, side * 1148 + 8), (v - 32, v + 32), (8, 20), without=("bottom",))
    sheet_.polygon(GREY, [(-DOOR_HALF - 10, DOOR_TOP + 10, 0), (DOOR_HALF + 10, DOOR_TOP + 10, 0), (DOOR_HALF + 10, top, 0), (-DOOR_HALF - 10, top, 0)])
    # Door, its window and its handle.
    half, low, high = WINDOW
    pieces = [(-DOOR_HALF, DOOR_HALF, 8, low), (-DOOR_HALF, DOOR_HALF, high, DOOR_TOP), (-DOOR_HALF, -half, low, high), (half, DOOR_HALF, low, high)]
    for a, b, c, d in pieces:
        sheet_.polygon(DOOR_PAINT, [(a, c, -12), (b, c, -12), (b, d, -12), (a, d, -12)])
    frame(sheet_, RUBBER, [(2 * DOOR_HALF + 24, DOOR_TOP + 12, 0.5), (2 * DOOR_HALF + 24, DOOR_TOP + 12, 4), (2 * DOOR_HALF, DOOR_TOP - 8, 4), (2 * DOOR_HALF, DOOR_TOP - 8, -12)], 6, 2, 0, DOOR_TOP / 2 + 5)
    frame(sheet_, RUBBER, [(2 * half + 44, high - low + 44, -12), (2 * half + 44, high - low + 44, -2), (2 * half, high - low, -2), (2 * half, high - low, -50)], 20, 3, 0, (low + high) / 2)
    pane(sheet_, 2 * half, high - low, -24, 0, (low + high) / 2, "dial_glass")
    if level == 0:
        plate(sheet_, "satin_aluminium", 46, 210, 6, -12, -4, 282, 980, 3)
        tube(sheet_, "satin_aluminium", [(282, 1010, -6), (282, 1010, 46), (250, 1010, 52), (160, 1010, 50)], 10, 14, 5)
        collar(sheet_, "brass", 282, 930, [(-4, 11), (3, 11), (4, 9)], 18)
        disc(sheet_, "joint_shadow", 282, 930, 4, 9, 18)
        for v in (240, 1000, 1700):
            sheet_.box("brushed_steel", (-DOOR_HALF - 14, -DOOR_HALF + 4), (v - 50, v + 50), (2, 12), without=("bottom",))
        # Extinguisher and its bracket, folding seat of the instructor.
        spindle(sheet_, "extinguisher_paint", (-420, 130, 90), (-420, 560, 90), [(0, 60), (8, 70), (380, 70), (410, 50), (422, 38), (430, 22)], 28)
        spindle(sheet_, "black_steel", (-420, 556, 90), (-420, 640, 90), [(0, 20), (30, 20), (34, 32), (60, 30), (70, 12)], 20)
        tube(sheet_, "rubber_seal", [(-420, 610, 110), (-380, 560, 130), (-352, 420, 120), (-350, 260, 110)], 9, 12, 6)
        for v in (220, 450):
            sheet_.box("black_steel", (-500, -340), (v, v + 24), (0, 30), without=("bottom",))
    chamfered_box(sheet_, "seat_cloth", (560, 960), (430, 900), (14, 84), 16)
    mesh.add(on("bulkhead", sheet_))
    printed(mesh, "bulkhead", level)


def passage(mesh):
    """Passage to the saloon: cupboards on both sides, a lit ceiling, a floor and a second glazed door at its end."""
    s0, s1 = BULKHEAD + 52, PASSAGE_END
    low, high, half = FLOOR + 6, 3160, 470
    facing(mesh, "floor_rubber", [(-half, s0, low), (half, s0, low), (half, s1, low), (-half, s1, low)], (0, 0, 1))
    facing(mesh, "corridor_wall", [(-half, s0, high), (half, s0, high), (half, s1, high), (-half, s1, high)], (0, 0, -1))
    for side in (-1, 1):
        facing(mesh, "corridor_wall", [(side * half, s0, low), (side * half, s1, low), (side * half, s1, high), (side * half, s0, high)], (-side, 0, 0))
        facing(mesh, "corridor_wall", [(side * half, s0, low), (side * DOOR_HALF, s0, low), (side * DOOR_HALF, s0, high), (side * half, s0, high)], (0, 1, 0))
        for k in range(3):
            a, b = s0 + 90 + 540 * k, s0 + 590 + 540 * k
            chamfered_box(mesh, PALE, sorted((side * half, side * (half - 14))), (a, b), (low + 120, high - 130), 5)
            chamfered_box(mesh, "satin_plastic", sorted((side * (half - 14), side * (half - 26))), (a + 40, a + 64), (low + 900, low + 1000), 3)
    facing(mesh, "corridor_light", [(-90, s0 + 200, high - 4), (90, s0 + 200, high - 4), (90, s1 - 200, high - 4), (-90, s1 - 200, high - 4)], (0, 0, -1))
    facing(mesh, "corridor_wall", [(-half, s1, low), (half, s1, low), (half, s1, high), (-half, s1, high)], (0, -1, 0))
    mesh.box(DOOR_PAINT, (-330, 330), (s1 - 14, s1 - 1), (low, low + 1960), without=("rear",))
    mesh.box("joint_shadow", (-210, 210), (s1 - 18, s1 - 14), (low + 900, low + 1760), without=("rear",))


def seat(level):
    mesh = cab_seat.seat(level)
    # Plain covers on the armrests.
    mesh.polygons.setdefault("armrest_dark", []).extend(mesh.polygons.pop("armrest_light", []))
    return mesh.mapped(lambda p: tuple(a + b for a, b in zip(p, SEAT_SHIFT)))


def room(level):
    mesh = FacetMesh()
    floor(mesh, level)
    windscreen_frame(mesh, level)
    visor(mesh, level)
    ceiling(mesh, level)
    walls(mesh, level)
    rear_wall(mesh, level)
    passage(mesh)
    mesh.add(seat(level))
    return mesh

