"""Around the desk: linings, windows with their blinds, post, ceiling, floor, rear wall with its door, seats."""

from shapely.geometry import Polygon

from ..bb63500.surfaces import Face, facing, line, rounded
from ..shared.facets import FacetMesh
from ..z27500.cab_seat import seat
from ..z27500.cab_shapes import stack
from ..z27500.cab_shapes import rounded as rounded_points
from ..z27500.detail_shapes import chamfered_box, rod, spindle, tube
from . import nose
from .cab_frame import *
from .cab_wall import cab_window
from .dimensions import SIDES
from .saloon import reveal

CREAM, CEILING, GREY, BLUE, BLACK, STEEL, SHADOW = "cab_cream", "cab_ceiling", "cab_grey", "cab_blue", "window_black", "satin_aluminium", "deep_shadow"
BENDS = (2050, 2600, 3000)
# Section of the ceiling, and where the front lining stops under it.
ARCH = [(1314, 3238), (1120, 3430), (900, 3500), (-900, 3500), (-1120, 3430), (-1314, 3238)]
DOOR = (-330, 330, FLOOR, 3330)


def wall(way, depth=0):
    """Lining of a side, seen from inside. Depth goes outwards."""
    return Face(lambda y, z, outwards=0: (way * (side_lining(z) - depth + outwards), y, z), way > 0)


def front_wall():
    return Face(lambda x, z, forwards=0: (x, front_lining(z) - forwards, z), True)


def sides(mesh, level):
    for way in SIDES:
        face, window = wall(way), cab_window(-16)
        outline = [(front_lining(FLOOR), FLOOR), (BULKHEAD, FLOOR), (BULKHEAD, 3250), (front_lining(3250), 3250), (front_lining(KNEE), KNEE)]
        face.sheet(mesh, CREAM, outline, [window], rows=BENDS)
        reveal(mesh, face, window, SIDE_LINING - 16, BLACK)
        # What the driver sees of the frame of the window, and its seal.
        face.sheet(mesh, BLACK, window.buffer(18).difference(window), depth=-3, rows=BENDS)
        if level:
            continue
        a, b = (wall(way).place(place(s), z, 40) for s, z in ((1455, 2560), (1592, 3176)))
        rod(mesh, STEEL, a, b, 11, 8)
        spindle(mesh, STEEL, wall(way).place(place(1540), 2700, 34), wall(way).place(place(1540), 2700, 4), [(0, 8), (20, 8), (24, 13), (30, 11)], 18)
        # Arm rest below the window.
        x = way * (side_lining(2500) - 24)
        chamfered_box(mesh, "seat_leather", (x - 30, x + 30), (place(1290), place(2010)), (2486, 2522), 10)
        # Plinth, and the line of the joint with the front lining.
        mesh.box(GREY, sorted((way * (side_lining(FLOOR) - 10), way * (side_lining(FLOOR) + 4))), (place(1000), BULKHEAD), (FLOOR, FLOOR + 90))
        for z in (1750, 2120, 2400, 3120):
            for s in (2070, 2290):
                spot = wall(way).place(place(s), z)
                spindle(mesh, "screw_steel", spot, (spot[0] - way * 4, spot[1], spot[2]), [(0, 6), (3, 5.4), (4, 3)], 10)
    if level:
        return
    # Left wall: a box with its switch above the window of the driver's hand, hooks.
    x = side_lining(2950)
    chamfered_box(mesh, GREY, (x - 70, x + 6), (place(985), place(1110)), (2960, 3190), 7)
    spindle(mesh, "gloss_plastic", (x - 70, place(1047), 3090), (x - 104, place(1047), 3080), [(0, 16), (8, 16), (10, 8), (34, 7)], 24)
    mesh.box("plate_yellow", (x - 71.5, x - 70), (place(1020), place(1076)), (3000, 3020))
    for s in (2130, 2230):
        x = side_lining(2960)
        tube(mesh, STEEL, [(x, place(s), 2960), (x - 40, place(s), 2960), (x - 62, place(s), 2976), (x - 66, place(s), 3000)], 6, 12, 6)


def windscreens(mesh, level):
    """Front lining around both panes, the side of their openings, and the outside of the nose that shows through them."""
    face = front_wall()
    panes = [nose.pane(way, nose.GLASS_INSET - 14) for way in SIDES]
    outline = [(-1352, 2300), (1352, 2300), (1352, 3000), (1325, 3245), (1120, 3470), (900, 3540), (-900, 3540), (-1120, 3470), (-1325, 3245), (-1352, 3000)]
    face.sheet(mesh, CREAM, outline, panes, rows=(2600, 3030))
    for way, pane in zip(SIDES, panes):
        # Out to the rubber of the glass.
        reveal(mesh, face, pane, FRONT_LINING - 48, BLACK)
        face.sheet(mesh, BLACK, pane.buffer(16).difference(pane), depth=-4, rows=(2600, 3030))
        rubber = Face(lambda x, z, depth=0: (x, place(front(z)) + nose.sunk(z) + 26 + depth, z), True)
        rubber.sheet(mesh, "rubber_seal", pane.buffer(8).difference(nose.pane(way, nose.GLASS_INSET + 2)), rows=(2600, 3030))
        if level == 0:
            blind(mesh, way)
    if level:
        return
    # Post between the panes: a flat cover with its two hinges, painted like the desk.
    y = lambda z, out: front_lining(z) + out
    for out, paint, half in ((6, GREY, 58),):
        corners = [(-half, 2492), (half, 2492), (half, 3490), (-half, 3490)]
        facing(mesh, paint, [(x, y(z, out + 54), z) for x, z in corners], (0, 1, -0.2))
        for way in SIDES:
            facing(mesh, paint, [(way * half, y(2492, out + 54), 2492), (way * half, y(3490, out + 54), 3490), (way * half, y(3490, -2), 3490), (way * half, y(2492, -2), 2492)], (way, 0, 0))
        facing(mesh, paint, [(-half, y(2492, out + 54), 2492), (half, y(2492, out + 54), 2492), (half, y(2492, -2), 2492), (-half, y(2492, -2), 2492)], (0, 0, -1))
    for z in (2760, 3180):
        for way in SIDES:
            chamfered_box(mesh, STEEL, sorted((way * 26, way * 54)), (y(z, 58), y(z, 64)), (z - 14, z + 14), 2)
    # Round sign: no smoking.
    centre = (4, 3210)
    for radius, paint, out in ((46, "button_white", 62.5), (44, "button_red", 63.2), (35, "button_white", 63.9)):
        facing(mesh, paint, [(centre[0] + radius * math.cos(math.tau * k / 30), y(centre[1] + radius * math.sin(math.tau * k / 30), out), centre[1] + radius * math.sin(math.tau * k / 30)) for k in range(30)], (0, 1, -0.2))
    facing(mesh, "button_red", [(x, y(z, 64.6), z) for x, z in ((-25, 3229), (-19, 3235), (33, 3191), (27, 3185))], (0, 1, -0.2))
    facing(mesh, "satin_plastic", [(x, y(z, 64.3), z) for x, z in ((-20, 3206), (22, 3206), (22, 3214), (-20, 3214))], (0, 1, -0.2))


def blind(mesh, way):
    """Rolled blind over a windscreen with its guide wires, drawn down by a hand on the side of the driver."""
    low = 3290 if way > 0 else 3350
    x0, x1 = way * 110, way * 1010
    point = lambda x, z, out: (x, front_lining(z) + out, z)
    spindle(mesh, "blind_cloth", point(x0, 3452, 46), point(x1, 3452, 46), [(0, 27), (900, 27)], 18)
    for x in (x0, x1):
        end = point(x, 3452, 46)
        chamfered_box(mesh, STEEL, (x - 6, x + 6), (end[1] - 46, end[1] + 32), (end[2] - 36, end[2] + 36), 3)
        rod(mesh, "screw_steel", point(x, 3440, 24), point(x, 2530, 24), 2.4, 6)
        foot = point(x, 2530, 12)
        tube(mesh, STEEL, [point(x, 2530, 0), (foot[0], foot[1] + 10, foot[2]), (foot[0], foot[1] + 16, foot[2] + 14), (foot[0], foot[1] + 6, foot[2] + 22)], 4, 10, 5)
    for out, is_front in ((24, True), (23, False)):
        facing(mesh, "blind_cloth", [point(x0, low, out), point(x1, low, out), point(x1, 3440, out + 20), point(x0, 3440, out + 20)], (0, 1 if is_front else -1, 0))
    rod(mesh, STEEL, point(x0, low, 24), point(x1, low, 24), 8, 10)
    # Cord with its small weight.
    x = way * 980
    rod(mesh, "satin_plastic", point(x, low, 34), point(x, low - 250, 34), 1.8, 5)
    spindle(mesh, "gloss_plastic", point(x, low - 246, 34), point(x, low - 286, 34), [(0, 3), (8, 8), (30, 9), (40, 5)], 24)


def ceiling(mesh, level):
    for (x0, z0), (x1, z1) in zip(ARCH, ARCH[1:]):
        facing(mesh, CEILING, [(x0, front_lining(z0) - 4, z0), (x1, front_lining(z1) - 4, z1), (x1, BULKHEAD, z1), (x0, BULKHEAD, z0)], (-(x0 + x1) * 0.3, 0, -400))
    lamp = [(x * 1.0, place(1560) + y) for x, y in rounded_points(560, 170, 24, 4 if level == 0 else 1)]
    rings = [[(x, y, 3500) for x, y in lamp], [(x * 0.97, place(1560) + (y - place(1560)) * 0.92, 3470) for x, y in lamp]]
    stack(mesh, STEEL, [ring[::-1] for ring in rings])
    mesh.polygon("light_diffuser", rings[1][::-1])
    if level:
        return
    # Air outlets of the cooling unit.
    for x in (-560, 560):
        y0 = place(1180)
        chamfered_box(mesh, GREY, (x - 190, x + 190), (y0 - 110, y0 + 110), (3484, 3502), 5)
        for k in range(8):
            mesh.box("joint_shadow", (x - 170, x + 170), (y0 - 92 + k * 24, y0 - 80 + k * 24), (3483, 3484.5), without=("top",))
    # Reading lamp on its bent arm.
    tube(mesh, "black_steel", [(330, place(1180), 3500), (330, place(1150), 3440), (350, place(1090), 3410)], 7, 12, 6)
    spindle(mesh, STEEL, (348, place(1100), 3416), (360, place(1040), 3382), [(0, 14), (18, 17), (62, 32)], 20)


def floor(mesh, level):
    del level
    limit = side_lining(FLOOR) + 4
    mesh.polygon("floor_plate", [(-limit, place(540), FLOOR), (limit, place(540), FLOOR), (limit, BULKHEAD, FLOOR), (-limit, BULKHEAD, FLOOR)])


def rear_wall(mesh, level):
    """Wall with the door to the car in its middle, cupboards on both sides. Estimated: no photo shows it."""
    face = Face(lambda x, z, rearwards=0: (x, BULKHEAD + rearwards, z))
    half = [(side_lining(z) + 4, z) for z in (FLOOR, 2050, 2600, 3000)] + [(x + 6 * (x > 0) - 6 * (x < 0), z + 6) for x, z in ARCH[:3]]
    outline = half + [(-x, z) for x, z in half[::-1]]
    x0, x1, z0, z1 = DOOR
    leaf = rounded(line(x0, x1, z0 + 30, z1), 40, 5)
    face.sheet(mesh, CREAM, outline, [leaf])
    window = rounded(line(-190, 190, 2420, 3150), 70, 6)
    face.sheet(mesh, BLUE, leaf, [window], depth=14)
    for shape, near, far, paint in ((leaf, 0, 16, "rubber_seal"), (window, 14, 52, "rubber_seal")):
        ring = list(shape.exterior.coords)[:-1]
        ring = ring if shape.exterior.is_ccw else ring[::-1]
        for a, b in zip(ring, ring[1:] + ring[:1]):
            mesh.patch(paint, [face.place(*a, near), face.place(*b, near), face.place(*b, far), face.place(*a, far)])
    behind_the_door(mesh, level)
    if level:
        return
    face.plate(mesh, "rubber_seal", window.buffer(16).difference(window), 6, 14)
    lock = (x0 + 62, 2330)
    face.plate(mesh, STEEL, line(lock[0] - 26, lock[0] + 26, lock[1] - 80, lock[1] + 80), 8, 14)
    place_ = lambda x, z, out: (x, BULKHEAD + 14 - out, z)
    spindle(mesh, STEEL, place_(lock[0], lock[1] + 30, 6), place_(lock[0], lock[1] + 30, 52), [(0, 11), (46, 9)], 20)
    rod(mesh, STEEL, place_(lock[0] - 6, lock[1] + 30, 48), place_(lock[0] + 112, lock[1] + 24, 48), 10, 12)
    for z in (1760, 2440, 3120):
        rod(mesh, STEEL, place_(x1 + 6, z - 60, 18), place_(x1 + 6, z + 60, 18), 10, 12)
    # Left of the door, seen from the seat turned back: the cupboard of the breakers. Right: tools, in the corner. Both clear the seats.
    for a, b, deep, top in ((-1240, -430, 150, 3180), (1000, 1240, 260, 2380)):
        y0 = BULKHEAD - deep
        chamfered_box(mesh, GREY, (a, b), (y0, BULKHEAD), (FLOOR, top), 9)
        count = 2 if b - a > 400 else 1
        for k in range(count):
            c, d = a + 16 + k * (b - a - 20) / count, a + 12 + (k + 1) * (b - a - 20) / count
            for p, q, r, s in ((c, d, FLOOR + 90, FLOOR + 92), (c, d, top - 30, top - 28), (c, c + 2, FLOOR + 90, top - 28), (d - 2, d, FLOOR + 90, top - 28)):
                mesh.box("joint_shadow", (p, q), (y0 - 0.8, y0), (r, s), without=("rear",))
            spindle(mesh, STEEL, (d - 36 if k == 0 else c + 36, y0, 2080), (d - 36 if k == 0 else c + 36, y0 - 24, 2080), [(0, 16), (6, 16), (8, 7), (24, 7)], 24)
    extinguisher(mesh, 1100, BULKHEAD - 120, 2380)
    # Electric box and its conduit above the extinguisher.
    chamfered_box(mesh, GREY, (990, 1210), (BULKHEAD - 110, BULKHEAD), (2940, 3200), 7)
    for x in (1030, 1100, 1170):
        spindle(mesh, "gloss_plastic", (x, BULKHEAD - 110, 3070), (x, BULKHEAD - 132, 3070), [(0, 18), (8, 18), (10, 12), (22, 11)], 28)
    tube(mesh, STEEL, [(1100, BULKHEAD - 50, 3200), (1100, BULKHEAD - 50, 3340), (1100, BULKHEAD - 50, 3490)], 12, 14, 1)


def behind_the_door(mesh, level):
    """What the window of the door shows: the room of the crew, its far wall with a second door, its light."""
    near, far = BULKHEAD + 54, BULKHEAD + 2900
    x, z0, z1 = 760, 1700, 3330
    box_ = [(-x, z0), (x, z0), (x, z1), (-x, z1)]
    for k, paint in enumerate(("deep_shadow", "saloon_dark", "cab_paper", "saloon_dark")):
        (a, b), (c, d) = box_[k], box_[(k + 1) % 4]
        look = {0: (0, 0, 1), 1: (-1, 0, 0), 2: (0, 0, -1), 3: (1, 0, 0)}[k]
        facing(mesh, paint, [(a, near, b), (c, near, d), (c, far, d), (a, far, b)], look)
    face = Face(lambda u, v, rearwards=0: (u, far + rearwards, v))
    face.sheet(mesh, "saloon_dark", line(-x, x, z0, z1))
    back = Face(lambda u, v, forwards=0: (u, near - forwards, v), True)
    hole = rounded(line(-230, 230, 2380, 3190), 70, 2)
    back.sheet(mesh, "saloon_dark", line(-x, x, z0, z1), [hole])
    if level:
        return
    face.sheet(mesh, BLUE, line(-330, 330, z0, 3230), depth=-6)
    face.sheet(mesh, "screen_off", rounded(line(-180, 180, 2300, 3060), 70, 4), depth=-10)
    face.sheet(mesh, STEEL, line(-300, -260, 2100, 2300), depth=-14)
    mesh.box("light_diffuser", (-60, 60), (near + 900, near + 1300), (z1 - 30, z1 - 6))
    for way, y0, deep, top in ((1, near + 300, 300, 2900), (-1, near + 900, 260, 3100)):
        mesh.box(GREY, sorted((way * (x - deep), way * x)), (y0, y0 + 1100), (z0, top))
    rod(mesh, STEEL, (-(x - 320), near + 820, z0), (-(x - 320), near + 820, z1), 17, 10)


def extinguisher(mesh, x, y, z):
    spindle(mesh, "extinguisher_paint", (x, y, z), (x, y, z + 420), [(0, 62), (8, 72), (350, 72), (392, 42), (420, 20)], 30)
    spindle(mesh, "gloss_plastic", (x, y, z + 414), (x, y, z + 466), [(0, 18), (30, 20), (52, 12)], 16)
    mesh.box("gloss_plastic", (x - 9, x + 9), (y - 78, y + 22), (z + 450, z + 462))
    tube(mesh, "rubber_seal", [(x + 16, y, z + 440), (x + 96, y - 10, z + 380), (x + 92, y - 14, z + 220), (x + 78, y - 10, z + 120)], 8, 12, 6)
    for h in (100, 300):
        hoop = [(x + 75 * math.cos(math.tau * k / 24), y + 75 * math.sin(math.tau * k / 24), z + h) for k in range(25)]
        tube(mesh, "pipe_steel", hoop, 4, 10, 1)


def seats(mesh, level):
    """The seat has the shape of the one of the Z 27500. Cloth and leather are those of the photo of the CFL 2000."""
    names = {"seat_cloth": "seat_blue", "armrest_dark": "seat_leather", "armrest_light": "seat_leather", "seat_side_leather": "seat_leather"}
    for (x, y), turn in ((SEAT, 0), (SECOND_SEAT, math.radians(-16))):
        c, s = math.cos(turn), math.sin(turn)
        placed = seat(level).mapped(lambda p: (p[0] * c - (p[1] - 740) * s + x, p[0] * s + (p[1] - 740) * c + y, p[2] + 910 + FLOOR))
        if level == 0:
            # Button on the hinge of each arm rest: the one of the Z 27500 shows its back.
            for way in SIDES:
                button = [(p * c - 252 * s + x, p * s + 252 * c + y, 806 + FLOOR) for p in (way * 268, way * 276)]
                spindle(mesh, "satin_plastic", *button, [(0, 15), (5, 15), (8, 12)], 24)
        for material, polygons in placed.polygons.items():
            mesh.polygons.setdefault(names.get(material, material), []).extend(polygons)


def outside(mesh, level):
    """Nose as it shows through the windscreens: the rim around the glass and the top of the front."""
    del level
    face, field = nose.front_face_(), nose.field_face()
    hollow = nose.field_shape()
    shape = Polygon(nose.outline(nose.EDGE_RADIUS)).buffer(0).intersection(line(-2000, 2000, 2100, 4000))
    face.sheet(mesh, "nose_red", shape, [hollow])
    field.sheet(mesh, "nose_field", hollow, [nose.pane(way, nose.GLASS_INSET - 24) for way in SIDES], rows=(2600, 3030))


def room(level):
    mesh = FacetMesh()
    sides(mesh, level)
    windscreens(mesh, level)
    ceiling(mesh, level)
    floor(mesh, level)
    rear_wall(mesh, level)
    seats(mesh, level)
    outside(mesh, level)
    return mesh

