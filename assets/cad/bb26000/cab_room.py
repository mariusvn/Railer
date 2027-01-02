"""Cab around the desk: perforated linings, windows, posts, blinds, floor, footrests, cupboards, rear wall, seats."""

import math

import shapely

from ..shared.facets import FacetMesh
from ..z27500.cab_seat import seat
from ..z27500.cab_shapes import rounded, stack
from ..z27500.detail_shapes import chamfered_box, rod, spindle, tube
from .cab_frame import *
from .locomotive_dimensions import side
from .nose import QUARTER_WINDOW, SIDES, SLIDING_WINDOW, WINDSCREEN
from .sheets import Sheet, rectangle, reveal, ring_of
from .sheets import rounded as softened

WHITE, YELLOW, GREY, CREAM = "lining_white", "lining_yellow", "post_grey", "bulkhead_cream"
WAIST = 2330
INNER = 74
SEAT_Y = -6795
SECOND_SEAT = (-800, -6690)
# Electrical cupboard against the rear wall.
CUPBOARD_HALF_WIDTH, CUPBOARD_DEPTH = 430, 200
BENDS = (2050, 3330)


def inner_side(y, z, depth=0):
    return half_width(z) - INNER - depth, y, z


def windows(mesh, level):
    """Side lining of the left wall, with the sliding window and the quarter light."""
    top = CEILING
    front_edge = [(corner_rear(z) + 62, z) for z in (FLOOR, 2050, 3324, top)]
    outline = [*front_edge, (BULKHEAD, top), (BULKHEAD, FLOOR)]
    wall = Sheet(WHITE, outline).paint(YELLOW, rectangle(-9000, 0, 0, WAIST))
    # Smooth frame around both windows, as on the photos.
    frame = shapely.union_all([SLIDING_WINDOW, QUARTER_WINDOW]).buffer(30, join_style="mitre").convex_hull
    wall.paint("window_frame_grey", frame).cut(SLIDING_WINDOW, QUARTER_WINDOW).build(mesh, inner_side, BENDS, reverse=True)
    for shape in (SLIDING_WINDOW, QUARTER_WINDOW):
        reveal(mesh, "window_frame_grey", shape, side, INNER, 8)
        if level == 0:
            seal = shape.buffer(-9, join_style="mitre")
            Sheet("rubber_seal", shape).cut(seal).build(mesh, lambda y, z: side(y, z, 16), reverse=True)
    if level:
        return
    ring = ring_of(frame.buffer(14, join_style="mitre"))
    for a, b in zip(ring, ring[1:] + ring[:1]):
        count = max(1, round(math.dist(a, b) / 260))
        for k in range(count):
            y, z = (a[i] + (b[i] - a[i]) * (k + 0.5) / count for i in (0, 1))
            x, _, _ = inner_side(y, z)
            spindle(mesh, "screw_steel", (x, y, z), (x - 5, y, z), [(0, 6), (3, 6), (5, 3.6)], 10)
    # Two panes that slide in their rail, their handle, and the arm rest below.
    for y, depth in ((-6422, 26), (-6414, 38)):
        a, b = side(y, 2770, depth), side(y, 3282, depth)
        rod(mesh, "satin_aluminium", a, b, 8, 8)
    x = inner_side(-6400, 2752)[0]
    chamfered_box(mesh, "window_frame_grey", (x - 34, x + 6), (-6730, -6104), (2736, 2760), 7)
    spindle(mesh, "gloss_plastic", side(-6470, 2960, 40), side(-6470, 3060, 40), [(0, 7), (8, 9), (92, 9), (100, 7)], 14)
    # Blind plate and its four screws.
    chamfered_box(mesh, "satin_aluminium", (inner_side(0, 2560)[0] - 7, inner_side(0, 2560)[0] + 8), (-6640, -6380), (2480, 2640), 3)


def corner_post(mesh, level):
    """Between the side and the front, on the left; the same on the right."""
    rows = (DESK, 2700, 3000, 3300, CEILING)
    lines = [post_edges(z) for z in rows]
    for low, high in zip(lines, lines[1:]):
        mesh.patch(GREY, [low[1], low[0], high[0], high[1]][::-1])


def windscreen(mesh, level):
    rows = (2560, CEILING)
    edges = [(front_width(z) - 52, z) for z in rows]
    outline = [edges[0], edges[1], (-edges[1][0], edges[1][1]), (-edges[0][0], edges[0][1])]
    panes = [softened(rectangle(sign * WINDSCREEN[0], sign * WINDSCREEN[1], *WINDSCREEN[2:]), 14) for sign in SIDES]
    Sheet(GREY, outline).cut(*panes).build(mesh, lambda x, z: front_lining(x, z), reverse=True)
    for pane in panes:
        reveal(mesh, GREY, pane, lambda x, z, depth: (x, corner_front(z) + 108 * depth / 100, z), 100, 12)
        if level == 0:
            Sheet("rubber_seal", pane).cut(pane.buffer(-11, join_style="mitre")).build(mesh, lambda x, z: (x, corner_front(z) + 15, z), reverse=True)
    if level:
        return
    for sign in SIDES:
        blind(mesh, sign)
    # Guide wires, light on a flexible arm, line of screws around the glass.
    for sign in SIDES:
        for x in (WINDSCREEN[0] + 8, WINDSCREEN[1] - 8):
            for z in range(2740, 3440, 170):
                a = front_lining(sign * (x + (24 if x > 600 else -24)), z)
                spindle(mesh, "screw_steel", a, (a[0], a[1] + 4, a[2] - 2), [(0, 5.5), (4, 4)], 8)


def blind(mesh, sign):
    """Rolled blind, pulled down by a hand's breadth on the driver's side."""
    low = 3270 if sign > 0 else 3390
    first, last = sign * 92, sign * 1108
    a, b = front_lining(first, 3476, 40), front_lining(last, 3476, 40)
    spindle(mesh, "blind_cloth", a, b, [(0, 26), (1016, 26)], 20)
    for end in (a, b):
        chamfered_box(mesh, "satin_aluminium", (end[0] - 8, end[0] + 8), (end[1] - 40, end[1] + 30), (end[2] - 34, end[2] + 34), 4)
    top, foot = front_lining(0, 3462, 14)[1:], front_lining(0, low, 20)[1:]
    for flip in (False, True):
        points = [(first, *foot), (last, *foot), (last, *top), (first, *top)]
        mesh.patch("blind_cloth", points[::-1] if flip else points)
    rod(mesh, "satin_aluminium", (first, *foot), (last, *foot), 8, 10)
    for x in (first, last):
        rod(mesh, "screw_steel", front_lining(x, 3470, 20), front_lining(x, 2760, 20), 2.6, 6)
        end = front_lining(x, 2760, 12)
        chamfered_box(mesh, "satin_aluminium", (end[0] - 14, end[0] + 14), (end[1] - 14, end[1] + 14), (end[2] - 8, end[2] + 8), 3)


def ceiling(mesh, level):
    width = half_width(CEILING) - INNER
    outline = [(-width, BULKHEAD), (width, BULKHEAD), (width, corner_rear(CEILING) + 62), (front_width(CEILING) - 52, corner_front(CEILING) + 108), (-front_width(CEILING) + 52, corner_front(CEILING) + 108), (-width, corner_rear(CEILING) + 62)]
    Sheet("ceiling_white", outline).build(mesh, lambda x, y: (x, y, CEILING), reverse=True)
    lamp = [(x, -6700 + y) for x, y in rounded(620, 170, 24)]
    rings = [[(x, y, CEILING) for x, y in lamp], [(x * 0.98, -6700 + (y + 6700) * 0.94, CEILING - 26) for x, y in lamp]]
    stack(mesh, "satin_aluminium", [ring[::-1] for ring in rings])
    mesh.polygon("light_diffuser", rings[1][::-1])
    if level:
        return
    for x in (-760, 760):
        # Air outlets in the ceiling, below the intakes of the roof.
        for index in range(7):
            y = -7090 + index * 26
            mesh.box("black_steel", (x - 110, x + 110), (y, y + 12), (CEILING - 4, CEILING + 2), without=("top",))
        chamfered_box(mesh, "satin_aluminium", (x - 130, x + 130), (-7112, -7098), (CEILING - 8, CEILING), 3)
        chamfered_box(mesh, "satin_aluminium", (x - 130, x + 130), (-6918, -6904), (CEILING - 8, CEILING), 3)
    # Reading lamp above the desk.
    tube(mesh, "black_steel", [(330, -7060, CEILING), (330, -7090, CEILING - 60), (340, -7150, CEILING - 92)], 7, 10, 5)
    spindle(mesh, "satin_aluminium", (340, -7140, CEILING - 86), (346, -7196, CEILING - 116), [(0, 14), (18, 17), (60, 30)], 20)


def floor(mesh, level):
    limit = half_width(FLOOR) - INNER
    outline = [(-limit, BULKHEAD), (limit, BULKHEAD), (limit, -7800), (-limit, -7800)]
    Sheet("floor_chequer", outline).build(mesh, lambda x, y: (x, y, FLOOR))
    # Steel wall in front of the feet.
    mesh.patch("kick_steel", [(DRIVER - 400, -7790, FLOOR), (DRIVER + 400, -7790, FLOOR), (DRIVER + 400, -7760, DESK - 30), (DRIVER - 400, -7760, DESK - 30)][::-1])
    for shift in (-142, 142):
        footrest(mesh, DRIVER + shift, level)


def footrest(mesh, x, level):
    """Hollow box with a slanted pedal, for the vigilance device."""
    half = 82
    back, front_y = -7770, -7440
    profile = [(back, FLOOR + 330), (-7600, FLOOR + 330), (-7560, FLOOR + 300), (-7560, FLOOR + 262), (-7618, FLOOR + 262), (front_y, FLOOR + 16), (front_y, FLOOR), (back, FLOOR)]
    for sign in SIDES:
        Sheet("pedal_black", profile).build(mesh, lambda y, z: (x + sign * half, y, z), reverse=sign < 0)
    for (ya, za), (yb, zb) in zip(profile, profile[1:]):
        mesh.patch("pedal_black", [(x - half, ya, za), (x + half, ya, za), (x + half, yb, zb), (x - half, yb, zb)])
    tread = [(x - half + 10, -7610, FLOOR + 252), (x + half - 10, -7610, FLOOR + 252), (x + half - 10, front_y - 6, FLOOR + 26), (x - half + 10, front_y - 6, FLOOR + 26)]
    mesh.patch("rubber_bumper", [(a, b, c + 6) for a, b, c in tread])
    if level == 0:
        chamfered_box(mesh, "satin_aluminium", (x - 34, x + 34), (-7596, -7576), (FLOOR + 330, FLOOR + 333), 1)
        rod(mesh, "brushed_steel", (x - half, -7562, FLOOR + 262), (x + half, -7562, FLOOR + 262), 6, 8)


def below_desk(mesh, level):
    """Slanted sheets beside the knees, then the yellow cupboards."""
    for sign in SIDES:
        near = -7100
        knee = [(DRIVER + sign * 420, near, DESK - 40), (DRIVER + sign * 380, -7760, DESK - 40), (DRIVER + sign * 330, -7760, 1960), (DRIVER + sign * 360, near, 2040)]
        mesh.patch("desk_blue_grey", knee if sign < 0 else knee[::-1])
        wall = [(DRIVER + sign * 350, near, 2050), (DRIVER + sign * 330, -7780, 2000), (DRIVER + sign * 330, -7780, FLOOR), (DRIVER + sign * 350, near, FLOOR)]
        mesh.patch(YELLOW + "_plain", wall if sign < 0 else wall[::-1])
        outer = 1336 if sign > 0 else -360
        front_face = [(DRIVER + sign * 350, near, FLOOR), (outer, near + 120, FLOOR), (outer, near + 120, 2050), (DRIVER + sign * 350, near, 2050)]
        mesh.patch(YELLOW + "_plain", front_face if sign < 0 else front_face[::-1])
        lid = [(DRIVER + sign * 350, near, 2050), (outer, near + 120, 2050), (outer, -7700, 2050), (DRIVER + sign * 350, -7700, 2050)]
        mesh.patch("desk_blue_grey", lid if sign < 0 else lid[::-1])
        if level == 0:
            for index in range(3):
                for row in range(2):
                    y, z = -7330 - index * 70, 1760 + row * 60 + index * 10
                    a = DRIVER + sign * 343
                    chamfered_box(mesh, "joint_shadow", (a - 8, a + 8), (y - 24, y + 24), (z - 3, z + 3), 1)
    # Cupboard of the second person, with the wall of the table above it.
    first, last = -1336, -360
    chamfered_box(mesh, YELLOW + "_plain", (first, last), (-7700, -7040), (FLOOR + 90, DESK - 38), 6)
    mesh.box("black_steel", (first, last), (-7700, -7080), (FLOOR, FLOOR + 90))
    if level == 0:
        for x in (-1010, -690):
            mesh.box("joint_shadow", (x - 1.5, x + 1.5), (-7041, -7039.4), (FLOOR + 96, DESK - 44))
        for x in (-1060, -740, -420):
            spindle(mesh, "brushed_steel", (x, -7040, 1980), (x, -7028, 1980), [(0, 13), (8, 13), (12, 9)], 16)
        for index in range(9):
            chamfered_box(mesh, "joint_shadow", (-960, -740), (-7040.5, -7039), (1680 + index * 22, 1690 + index * 22), 0.3)


def door_window(middle):
    return softened(rectangle(middle - 175, middle + 175, 2620, 3220), 90)


def machine_room(mesh, middle, level):
    """What shows through the window of a door: the narrow corridor, its cable duct and the cabinets along it."""
    near, far = BULKHEAD + 2, BULKHEAD + 900
    (x0, x1), (z0, z1) = (middle - 250, middle + 250), (2420, 3420)
    corners = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    for (a, b), (c, d) in zip(corners, corners[1:] + corners[:1]):
        mesh.patch("louvre_shadow" if b == d else "black_steel", [(c, near, d), (c, far, d), (a, far, b), (a, near, b)])
    mesh.polygon("black_steel", [(x0, far, z0), (x1, far, z0), (x1, far, z1), (x0, far, z1)])
    if level:
        return
    inwards = -1 if middle > 0 else 1
    wall = middle - inwards * 250
    for index in range(3):
        y = near + 130 + index * 270
        mesh.box("post_grey_plain", sorted((wall, wall + inwards * 90)), (y, y + 235), (z0, 3020))
        mesh.box("satin_aluminium", sorted((wall + inwards * 90, wall + inwards * 104)), (y + 190, y + 205), (2700, 2820))
    for z, radius in ((3150, 24), (3210, 16), (3262, 20)):
        rod(mesh, "pipe_steel", (wall + inwards * 60, near + 10, z), (wall + inwards * 60, far, z), radius, 8)
    mesh.box("light_diffuser", (middle - 40, middle + 40), (far - 260, far - 60), (z1 - 30, z1 - 2))


def door(mesh, middle, level, hinge):
    """Door to the machine room, with a rounded window and a thick seal."""
    y = BULKHEAD
    low, high, half = FLOOR + 40, FLOOR + 1900, 290
    place = lambda x, z, depth=0: (x, y - depth, z)
    outline = softened(rectangle(middle - half, middle + half, low, high), 110)
    window = door_window(middle)
    leaf = outline.buffer(-26)
    Sheet("rubber_seal", outline.buffer(14)).cut(leaf).build(mesh, lambda x, z: place(x, z, 14))
    ring = ring_of(outline.buffer(14))
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mesh.patch("rubber_seal", [place(*a), place(*b), place(*b, 14), place(*a, 14)])
    Sheet(CREAM, leaf).cut(window).build(mesh, lambda x, z: place(x, z, 20))
    ring = ring_of(leaf)
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mesh.patch(CREAM, [place(*a, 10), place(*b, 10), place(*b, 20), place(*a, 20)])
    reveal(mesh, "rubber_seal", window, lambda x, z, depth: place(x, z, 20 - depth), 24)
    machine_room(mesh, middle, level)
    if level:
        return
    x = middle - hinge * 235
    chamfered_box(mesh, "satin_aluminium", (x - 26, x + 26), (y - 30, y - 18), (2440, 2560), 5)
    spindle(mesh, "gloss_plastic", (x, y - 30, 2520), (x, y - 78, 2520), [(0, 11), (30, 9), (48, 9)], 14)
    rod(mesh, "gloss_plastic", (x - 6 * hinge, y - 74, 2520), (x + 104 * hinge, y - 74, 2512), 10, 12)
    for z in (1800, 2400, 3150):
        rod(mesh, "brushed_steel", (middle + hinge * 292, y - 24, z - 60), (middle + hinge * 292, y - 24, z + 60), 10, 12)


def rear_wall(mesh, level):
    edge = [(half_width(z) - INNER, z) for z in (FLOOR, 2050, 3330, CEILING)]
    outline = edge + [(-x, z) for x, z in reversed(edge)]
    Sheet(CREAM, outline).cut(door_window(860), door_window(-860)).paint(YELLOW + "_plain", rectangle(-2000, 2000, 0, FLOOR + 420)).build(mesh, lambda x, z: (x, BULKHEAD, z))
    door(mesh, 860, level, 1)
    door(mesh, -860, level, -1)
    # Electrical cupboard in the middle: grey above, yellow below, with a grille.
    chamfered_box(mesh, WHITE + "_plain", (-CUPBOARD_HALF_WIDTH, CUPBOARD_HALF_WIDTH), (BULKHEAD - CUPBOARD_DEPTH, BULKHEAD), (2440, CEILING - 60), 8)
    chamfered_box(mesh, YELLOW + "_plain", (-CUPBOARD_HALF_WIDTH, CUPBOARD_HALF_WIDTH), (BULKHEAD - CUPBOARD_DEPTH - 30, BULKHEAD), (FLOOR, 2440), 8)
    if level:
        return
    front_y = BULKHEAD - CUPBOARD_DEPTH
    mesh.box("joint_shadow", (-1.5, 1.5), (front_y - 1.2, front_y), (2450, CEILING - 70))
    mesh.box("joint_shadow", (-1.5, 1.5), (front_y - 31.2, front_y - 30), (FLOOR + 10, 2430))
    for sign in SIDES:
        for z in (2620, 3300):
            spindle(mesh, "brushed_steel", (sign * 40, front_y, z), (sign * 40, front_y - 14, z), [(0, 15), (9, 15), (14, 11)], 18)
        for index in range(14):
            z = 1700 + index * 20
            chamfered_box(mesh, "joint_shadow", sorted((sign * 90, sign * 370)), (front_y - 31, front_y - 29.6), (z, z + 9), 0.3)
        chamfered_box(mesh, "joint_shadow", sorted((sign * 150, sign * 310)), (front_y - 31, front_y - 29.6), (2060, 2086), 0.3)
    extinguisher(mesh)
    # Coat hooks and the pictogram of the first aid box.
    for x in (-330, -250, 250, 330):
        tube(mesh, "brushed_steel", [(x, front_y, 3380), (x, front_y - 34, 3372), (x, front_y - 44, 3396)], 5, 8, 4)
    chamfered_box(mesh, "button_green", (90, 330), (front_y - 60, front_y), (2900, 3080), 8)
    for size in ((-34, 34, -11, 11), (-11, 11, -34, 34)):
        a, b, c, d = size
        mesh.box("button_white", (210 + a, 210 + b), (front_y - 60.8, front_y - 60), (2990 + c, 2990 + d))


def extinguisher(mesh):
    x, y = -500, BULKHEAD - 110
    profile = [(0, 0), (0, 62), (10, 70), (24, 72), (360, 72), (392, 62), (412, 40), (424, 24), (440, 24), (440, 0)]
    mesh.turned("extinguisher_paint", "z", (x, y, FLOOR + 30), profile, 32)
    chamfered_box(mesh, "black_steel", (x - 14, x + 14), (y - 66, y + 20), (FLOOR + 470, FLOOR + 494), 4)
    tube(mesh, "black_steel", [(x, y, FLOOR + 482), (x - 60, y - 20, FLOOR + 470), (x - 86, y - 10, FLOOR + 360), (x - 82, y, FLOOR + 180)], 9, 10, 5)
    for z in (140, 300):
        mesh.turned("brushed_steel", "z", (x, y, FLOOR), [(z, 73), (z, 76), (z + 22, 76), (z + 22, 73)], 32)


def seats(mesh, level):
    """The seat has the shape of the one of the Z 27500; cloth and leather are those of the photo."""
    names = {"seat_cloth": "houndstooth_cloth", "armrest_dark": "brown_leather", "armrest_light": "brown_leather", "seat_side_leather": "brown_leather"}
    for x, y in ((DRIVER, SEAT_Y), SECOND_SEAT):
        placed = seat(level).mapped(lambda p: (p[0] + x, p[1] - 740 + y, p[2] + 910 + FLOOR))
        corners = [point for polygons in placed.polygons.values() for polygon in polygons for point in polygon]
        in_cupboard = [p for p in corners if abs(p[0]) < CUPBOARD_HALF_WIDTH + 20 and p[1] > BULKHEAD - CUPBOARD_DEPTH - 50]
        in_wall = [p for p in corners if p[1] > BULKHEAD - 40 or abs(p[0]) > half_width(p[2]) - INNER - 20]
        in_desk = [p for p in corners if DESK - 60 < p[2] < DESK + 20 and p[1] < -7040]
        if in_cupboard or in_wall or in_desk:
            raise ValueError(f"the seat at {x}, {y} goes into the cupboard ({len(in_cupboard)} corners), a wall ({len(in_wall)}) or the desk ({len(in_desk)})")
        for material, polygons in placed.polygons.items():
            mesh.polygons.setdefault(names.get(material, material), []).extend(polygons)


def room(level):
    mesh = FacetMesh()
    half = FacetMesh()
    windows(half, level)
    corner_post(half, level)
    mesh.add(half).add(half.mirrored())
    windscreen(mesh, level)
    ceiling(mesh, level)
    floor(mesh, level)
    below_desk(mesh, level)
    rear_wall(mesh, level)
    seats(mesh, level)
    return mesh
