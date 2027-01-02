"""Cab around the desk: linings, windows, blinds, side doors, ceiling, floor, rear wall with its doors, seats, nose ahead."""

import math

from shapely.geometry import Point, Polygon

from ..bb26000.bent_tube import bent_tube
from ..bb26000.cab_room import machine_room
from ..bb26000.sheets import Sheet, rectangle, reveal, ring_of, rounded
from ..shared.facets import FacetMesh
from ..z27500.cab_seat import seat
from ..z27500.cab_shapes import stack
from ..z27500.cab_shapes import rounded as rounded_ring
from ..z27500.detail_shapes import chamfered_box, rod, spindle, tube
from .cab_frame import *
from .dimensions import CREST, FOLD, SIDES, corner
from .nose import DOOR_WINDOW, FRAME, FRONT, PANE, STRAIGHT

CREAM, PLAIN, WALL, RUBBER = "lining_cream", "lining_cream_plain", "bulkhead_cream", "window_rubber"
INNER = HALF_WIDTH - LINING
# Where the walls start to lean under the slanted edge of the roof.
BEND, BEND_IN = 3270, 96
POST = ((INNER, -7390), (1348, -7478), (1238, None))
SHELF, SHELF_EDGE = 2572, -7440
SECOND_SEAT = (-760, -6540)
CUPBOARD = 290
# The seat is set high: the table of this desk is at 920 mm from the floor.
SEAT_LIFT = 30


def front_line(x, z):
    """Inner face of the front wall at a height: along the panes, then back under the roof."""
    if z <= EAVE:
        return front_lining(x, z)[1]
    return front_lining(x, EAVE)[1] + (z - EAVE) * 0.3


def post_line(z):
    """Corner post, from the side wall to the front."""
    inwards = max(0, z - BEND) * BEND_IN / (CEILING - BEND)
    last = POST[2][0] - inwards * 0.5
    return [(POST[0][0] - inwards, POST[0][1], z), (POST[1][0] - inwards * 0.8, POST[1][1], z), (last, front_line(last, max(z, SHELF)), z)]


def side_wall(mesh, level):
    """Lining of the left wall, with the door that opens on the platform."""
    leaf = rectangle(-6652, -6099, 1560, 3230)
    wall = Sheet(CREAM, rectangle(POST[0][1], BULKHEAD, FLOOR, BEND)).cut(leaf)
    wall.build(mesh, side_lining, reverse=True)
    mesh.patch(CREAM, [(INNER, POST[0][1], BEND), (INNER, BULKHEAD, BEND), (INNER - BEND_IN, BULKHEAD, CEILING), (INNER - BEND_IN, POST[0][1], CEILING)][::-1])
    back = lambda y, z, depth=0: side_lining(y, z, depth - 24)
    window = DOOR_WINDOW
    Sheet(PLAIN, leaf).cut(window).build(mesh, back, reverse=True)
    inwards(mesh, PLAIN, leaf, lambda y, z, d: side_lining(y, z, -d), 24)
    inwards(mesh, RUBBER, window, lambda y, z, d: back(y, z, -d), 24)
    if level:
        return
    Sheet(RUBBER, window.buffer(18)).cut(window).build(mesh, lambda y, z: back(y, z, 5), reverse=True)
    for shape, way in ((window.buffer(18), 1), (window, -1)):
        ring = ring_of(shape)
        for a, b in zip(ring, ring[1:] + ring[:1]):
            edge = [back(*a, 0), back(*b, 0), back(*b, 5), back(*a, 5)]
            mesh.patch(RUBBER, edge[::-way])
    # Handle, lock, hinges and the bar across the leaf.
    x = INNER + 24
    chamfered_box(mesh, "satin_aluminium", (x - 24, x + 2), (-6636, -6572), (2280, 2420), 4)
    rod(mesh, "gloss_plastic", (x - 40, -6604, 2372), (x - 40, -6486, 2366), 10, 12)
    spindle(mesh, "gloss_plastic", (x - 20, -6604, 2372), (x - 44, -6604, 2372), [(0, 13), (24, 11)], 24)
    bent_tube(mesh, "brushed_steel", [(x, -6520, 2540), (x - 46, -6520, 2540), (x - 46, -6220, 2540), (x, -6220, 2540)], 9, 30, 14)
    for z in (1760, 2460, 3100):
        rod(mesh, "brushed_steel", (INNER - 6, -6088, z - 50), (INNER - 6, -6088, z + 50), 9, 10)
    for y in (-7300, -7060, -6700):
        for z in (1640, 2180, 2760, 3220):
            spindle(mesh, "screw_steel", (INNER, y, z), (INNER - 4, y, z), [(0, 6), (2.5, 6), (4, 3.6)], 10)


def inwards(mesh, material, shape, place, depth):
    """Sides of an opening, seen from the cab."""
    ring = ring_of(shape)
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mesh.patch(material, [place(*a, depth), place(*b, depth), place(*b, 0), place(*a, 0)])


def corner_post(mesh, level):
    rows = [FLOOR, SHELF, EAVE, BEND + 1, CEILING]
    lines = [post_line(z) for z in rows]
    for low, high in zip(lines, lines[1:]):
        for k in range(2):
            mesh.patch(PLAIN, [low[k], high[k], high[k + 1], low[k + 1]][::-1])


def windscreen_wall(mesh, level):
    """Left half of the front wall around its pane, in its thick rubber."""
    edge = POST[2][0]
    Sheet(PLAIN, rectangle(0, edge, SHELF - 40, EAVE)).cut(FRAME).build(mesh, lambda x, z: front_lining(x, z), reverse=True)
    rows = [[(x, front_line(x, z), z) for x in (0, post_line(z)[2][0])] for z in (EAVE, BEND + 1, CEILING)]
    for low, high in zip(rows, rows[1:]):
        mesh.patch(PLAIN, [low[1], low[0], high[0], high[1]])
    half, height = POST_COVER
    outer = lambda z: (half, front_lining(0, z)[1] + height, z)
    wall = lambda z: (half, front_lining(half, z)[1] - 1, z)
    low, high = SHELF - 40, EAVE + 24
    mesh.patch(PLAIN, [outer(low), (0, *outer(low)[1:]), (0, *outer(high)[1:]), outer(high)])
    mesh.patch(PLAIN, [wall(low), outer(low), outer(high), wall(high)])
    pane = PANE
    # From the lining to the rubber, then the rubber itself.
    glass = lambda x, z, depth: (x, front_lining(x, z)[1] - depth, z)
    ring = ring_of(FRAME)
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mesh.patch(RUBBER, [glass(*a, 70), glass(*b, 70), glass(*b, 0), glass(*a, 0)])
    Sheet(RUBBER, FRAME).cut(pane).build(mesh, lambda x, z: glass(x, z, 70), reverse=True)
    ring = ring_of(pane)
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mesh.patch(RUBBER, [glass(*a, 104), glass(*b, 104), glass(*b, 70), glass(*a, 70)])
    if level:
        return
    for x, z in ((110, 2700), (110, 3160), (400, 3256), (900, 3256)):
        a = front_lining(x, min(z, EAVE))
        spindle(mesh, "screw_steel", (a[0], a[1], z), (a[0], a[1] + 4, z - 1), [(0, 6), (4, 4.5)], 10)


def blind(mesh, sign, level):
    """Blue cloth on its roller, its guide wires and their ends."""
    low, z = (3130, 3222) if sign > 0 else (3040, 3222)
    first, last = sign * 118, sign * 1216
    at = lambda x, height, away: (x, front_lining(x, height)[1] + away, height)
    a, b = at(first, z, 44), at(last, z, 44)
    spindle(mesh, "module_black", a, b, [(0, 27), (math.dist(a, b), 27)], 16 if level == 0 else 6)
    cloth = [at(first, low, 30), at(last, low, 30), at(last, z - 8, 30), at(first, z - 8, 30)]
    inner = cloth if sign < 0 else cloth[::-1]
    mesh.patch("blind_blue", inner)
    mesh.patch("blind_blue", [(x, y - 1.5, height) for x, y, height in inner[::-1]])
    rod(mesh, "module_black", at(first, low, 30), at(last, low, 30), 7, 8)
    if level:
        return
    for x in (first, last):
        rod(mesh, "screw_steel", at(x, z, 30), at(x, 2680, 30), 2.4, 6)
        tube(mesh, "chrome", [at(x, 2684, 30), at(x, 2668, 26), at(x, 2660, 2)], 3.4, 10, 3)
        end = at(x, z, 44)
        chamfered_box(mesh, "satin_aluminium", (end[0] - 5, end[0] + 5), (end[1] - 46, end[1] + 30), (z - 32, z + 32), 3)


def ceiling(mesh, level):
    width = INNER - BEND_IN
    line = [(x, y) for x, y, _ in post_line(CEILING)]
    half = [(0, BULKHEAD), (width, BULKHEAD), *line, (0, front_line(0, CEILING))]
    outline = half + [(-x, y) for x, y in half[::-1]]
    Sheet("ceiling_cream", Polygon(outline).buffer(0)).build(mesh, lambda x, y: (x, y, CEILING), reverse=True)
    lamp = rounded_ring(560, 150, 20)
    rings = [[(x * s, -6560 + y * s, CEILING - drop) for x, y in lamp] for s, drop in ((1, 0), (0.96, 30))]
    stack(mesh, "satin_aluminium", [ring[::-1] for ring in rings])
    mesh.polygon("light_diffuser", rings[1][::-1])
    if level:
        return
    for x in (-720, 720):
        chamfered_box(mesh, "satin_aluminium", (x - 130, x + 130), (-7230, -7070), (CEILING - 10, CEILING + 1), 3)
        for k in range(6):
            mesh.box("joint_shadow", (x - 112, x + 112), (-7216 + k * 24, -7206 + k * 24), (CEILING - 10.8, CEILING - 9), without=("top",))
    # Spotlight over the right pane, and the reading lamp of the driver.
    for x, aim in ((-330, (-340, -7560, 3330)), (300, (380, -7420, 3330))):
        foot = (x, -7540, CEILING)
        chamfered_box(mesh, "box_grey", (x - 46, x + 46), (-7570, -7510), (CEILING - 16, CEILING + 1), 3)
        tube(mesh, "chrome", [foot, (x, -7540, CEILING - 60), (x + 6, -7536, CEILING - 84)], 8, 10, 4)
        spindle(mesh, "satin_aluminium", (x + 2, -7530, CEILING - 84), aim, [(0, 16), (10, 24), (70, 27), (92, 32), (94, 27), (70, 20)], 20)


def floor(mesh, level):
    Sheet("floor_chequer", [(-INNER, BULKHEAD), (INNER, BULKHEAD), (INNER, -7600), (-INNER, -7600)]).build(mesh, lambda x, y: (x, y, FLOOR))
    if level:
        return
    for sign in SIDES:
        chamfered_box(mesh, "brushed_steel", sorted((sign * (INNER - 44), sign * (INNER + 20))), (-6650, -6101), (FLOOR - 1, FLOOR + 12), 3)


def right_front(mesh, level):
    """In front of the second person: a cupboard under the right pane, and the cock on its pipe."""
    x0, x1, y = -INNER, RIGHT_END, SHELF_EDGE
    mesh.patch(PLAIN, [(x1, y, FLOOR), (x0, y, FLOOR), (x0, y, SHELF), (x1, y, SHELF)])
    mesh.patch(PLAIN, [(x1, y, SHELF), (x0, y, SHELF), (x0, front_line(1230, SHELF) - 20, SHELF), (x1, front_line(RIGHT_END, SHELF) - 20, SHELF)])
    if level:
        return
    chamfered_box(mesh, PLAIN, (x0 + 4, x1 - 2), (y - 30, y + 10), (SHELF - 16, SHELF + 8), 5)
    for a, b in ((-1340, -880), (-860, -400)):
        chamfered_box(mesh, PLAIN, (a, b), (y - 2, y + 12), (1640, 2420), 4)
        handle = (b if a < -1000 else a) + (-40 if a < -1000 else 40)
        chamfered_box(mesh, "chrome", (handle - 6, handle + 6), (y + 12, y + 30), (2060, 2170), 3)
        for z in (1760, 2300):
            hinge = a + 8 if a < -1000 else b - 8
            rod(mesh, "brushed_steel", (hinge, y + 12, z - 40), (hinge, y + 12, z + 40), 7, 10)
    x, back = -1300, -7376
    tube(mesh, PLAIN, [(x, back, FLOOR), (x, back, 2360), (x, back, 2700)], 21, 14, 1)
    spindle(mesh, "brushed_steel", (x, back, 2640), (x, back, 2800), [(0, 27), (30, 27), (34, 34), (90, 34), (94, 26), (160, 26)], 18)
    tube(mesh, "cap_red", [(x + 30, back, 2716), (x + 52, back + 10, 2740), (x + 60, back + 30, 2840)], 11, 12, 4)
    spindle(mesh, "module_black", (x, back, 2800), (x, back, 2990), [(0, 34), (10, 42), (180, 42), (190, 34)], 24)


def rear_door(mesh, middle, level, hinge):
    """Door to the machine room, with a porthole and a thick seal."""
    low, high, half = FLOOR + 40, FLOOR + 1880, 280
    place = lambda x, z, depth=0: (x, BULKHEAD + depth, z)
    outline = rounded(rectangle(middle - half, middle + half, low, high), 90)
    window, leaf = porthole(middle), outline.buffer(-24)
    Sheet("rubber_seal", outline.buffer(12)).cut(leaf).build(mesh, lambda x, z: place(x, z, -12))
    for shape, a, b, finish in ((outline.buffer(12), 0, -12, "rubber_seal"), (leaf, -8, -20, WALL)):
        ring = ring_of(shape)
        for p, q in zip(ring, ring[1:] + ring[:1]):
            mesh.patch(finish, [place(*p, a), place(*q, a), place(*q, b), place(*p, b)])
    Sheet(WALL, leaf).cut(window).build(mesh, lambda x, z: place(x, z, -20))
    reveal(mesh, "rubber_seal", window, lambda x, z, depth: place(x, z, depth - 20), 24)
    machine_room(mesh, middle, level)
    if level:
        return
    Sheet("satin_aluminium", window.buffer(20)).cut(window).build(mesh, lambda x, z: place(x, z, -24))
    ring = ring_of(window.buffer(20))
    for p, q in zip(ring, ring[1:] + ring[:1]):
        mesh.patch("satin_aluminium", [place(*p, -19), place(*q, -19), place(*q, -24), place(*p, -24)])
    x = middle - hinge * 228
    chamfered_box(mesh, "satin_aluminium", (x - 24, x + 24), (BULKHEAD - 30, BULKHEAD - 18), (2440, 2560), 5)
    spindle(mesh, "gloss_plastic", (x, BULKHEAD - 30, 2520), (x, BULKHEAD - 76, 2520), [(0, 11), (30, 9), (46, 9)], 24)
    rod(mesh, "gloss_plastic", (x - 6 * hinge, BULKHEAD - 72, 2520), (x + 104 * hinge, BULKHEAD - 72, 2512), 10, 12)
    for z in (1800, 2400, 3150):
        rod(mesh, "brushed_steel", (middle + hinge * 290, BULKHEAD - 22, z - 60), (middle + hinge * 290, BULKHEAD - 22, z + 60), 10, 12)


def porthole(middle):
    return Point(middle, 2960).buffer(150, quad_segs=7)


def rear_wall(mesh, level):
    half = [(INNER, FLOOR), (INNER, BEND), (INNER - BEND_IN, CEILING)]
    outline = half + [(-x, z) for x, z in half[::-1]]
    Sheet(WALL, outline).cut(porthole(860), porthole(-860)).build(mesh, lambda x, z: (x, BULKHEAD, z))
    for middle, hinge in ((860, 1), (-860, -1)):
        rear_door(mesh, middle, level, hinge)
    y = BULKHEAD - 210
    chamfered_box(mesh, WALL, (-CUPBOARD, CUPBOARD), (y, BULKHEAD), (FLOOR, CEILING - 40), 8)
    if level:
        return
    mesh.box("joint_shadow", (-1.5, 1.5), (y - 1.2, y), (FLOOR + 90, CEILING - 110))
    for sign in SIDES:
        for z in (1900, 2640, 3240):
            spindle(mesh, "brushed_steel", (sign * 36, y, z), (sign * 36, y - 14, z), [(0, 14), (9, 14), (14, 10)], 18)
        for index in range(12):
            z = 1660 + index * 22
            chamfered_box(mesh, "joint_shadow", sorted((sign * 70, sign * 240)), (y - 1.4, y - 0.1), (z, z + 9), 0.3)
    for x in (-240, -170, 170, 240):
        tube(mesh, "brushed_steel", [(x, y, 3330), (x, y - 34, 3322), (x, y - 44, 3346)], 5, 8, 4)
    # Extinguisher at mid-height, seen through the right pane on the photo of BB 7379.
    x, y, foot = -170, y - 86, 2440
    mesh.turned("extinguisher_paint", "z", (x, y, foot), [(0, 0), (0, 62), (10, 70), (24, 72), (360, 72), (392, 62), (412, 40), (424, 24), (440, 24), (440, 0)], 30)
    chamfered_box(mesh, "black_steel", (x - 14, x + 14), (y - 66, y + 20), (foot + 440, foot + 464), 4)
    tube(mesh, "black_steel", [(x, y, foot + 452), (x - 60, y - 20, foot + 440), (x - 86, y - 10, foot + 330), (x - 82, y, foot + 150)], 9, 10, 5)
    for z in (110, 290):
        mesh.turned("brushed_steel", "z", (x, y, foot), [(z, 73), (z, 76), (z + 22, 76), (z + 22, 73)], 30)
    chamfered_box(mesh, "button_green", (60, 250), (y + 36, y + 90), (2760, 2930), 8)
    for a, b, c, d in ((-34, 34, -11, 11), (-11, 11, -34, 34)):
        mesh.box("button_white", (155 + a, 155 + b), (y + 35.2, y + 36), (2845 + c, 2845 + d))


def seats(mesh, level):
    """Shape of the seat of the Z 27500, with the houndstooth cloth and the brown leather of the photos."""
    names = {"seat_cloth": "houndstooth_cloth", "armrest_dark": "brown_leather", "armrest_light": "brown_leather", "seat_side_leather": "brown_leather"}
    for x, y in ((DRIVER, SEAT_Y), SECOND_SEAT):
        mesh.box("black_steel", (x - 190, x + 190), (y - 190, y + 190), (FLOOR, FLOOR + SEAT_LIFT + 4))
        placed = seat(level).mapped(lambda p: (p[0] + x, p[1] - 740 + y, p[2] + 910 + FLOOR + SEAT_LIFT))
        points = [point for polygons in placed.polygons.values() for polygon in polygons for point in polygon]
        if any(p[1] > BULKHEAD - 20 or abs(p[0]) > INNER - 10 or (abs(p[0]) < CUPBOARD + 5 and p[1] > BULKHEAD - 220) for p in points):
            raise ValueError(f"the seat at {x}, {y} goes into a wall: y up to {max(p[1] for p in points):.0f}, x from {min(p[0] for p in points):.0f} to {max(p[0] for p in points):.0f}")
        for material, polygons in placed.polygons.items():
            mesh.polygons.setdefault(names.get(material, material), []).extend(polygons)


def nose_ahead(mesh, level):
    """Top of the nose and its handrail: the outside is hidden while the cab is drawn."""
    half, count = FacetMesh(), 4 if level == 0 else 2
    levels = [CREST - 60, CREST + 20, FOLD - 24, FOLD + 14, 2490, GLASS_FOOT]
    FRONT.sheet(half, "concrete_grey", rectangle(0, STRAIGHT, CREST - 60, GLASS_FOOT), rows=levels[1:-1])
    rings = [[(x, -ahead, z) for x, ahead in corner(z, count, True)] for z in levels]
    for low, high in zip(rings, rings[1:]):
        for k in range(len(low) - 1):
            half.patch("concrete_grey", [low[k], low[k + 1], high[k + 1], high[k]])
    mesh.add(half).add(half.mirrored())
    ahead = lambda x: -(7888 - 0.1 * abs(x))
    bent_tube(mesh, "eave_white", [(-1290, ahead(1290), 2440), (-1262, ahead(1262), 2592), (0, ahead(0), 2596), (1262, ahead(1262), 2592), (1290, ahead(1290), 2440)], 15, 90, 8)


def room(level):
    mesh, half = FacetMesh(), FacetMesh()
    side_wall(half, level)
    corner_post(half, level)
    windscreen_wall(half, level)
    mesh.add(half).add(half.mirrored())
    for sign in SIDES:
        blind(mesh, sign, level)
    for build in (ceiling, floor, right_front, rear_wall, seats, nose_ahead):
        build(mesh, level)
    return mesh
