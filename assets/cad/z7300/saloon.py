"""Inside of both cars, as it shows through the windows and the open doors. Plain finishes, lit at night by the engine.

Layout and shapes: photos of the Z 9512, refurbished alike. Lengths behind the buffers, as everywhere.
"""

from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500.detail_shapes import across
from .car_body import BENDS, CUT, THICKNESS, along, crew_window, openings, window_shape
from .dimensions import *

WALL, PANEL, CEILING, FLOOR_PAINT, CURTAIN = "interior_wall", "interior_wall_panel", "interior_ceiling", "interior_floor", "interior_blind"
SHELL, GLASS_DOOR, STEEL, MAT, RACK, LIGHT = "interior_seat_shell", "saloon_glass", "interior_stainless", "interior_floor_mat", "interior_rack", "saloon_light"
SECOND, FIRST = ("interior_seat", "interior_seat_headrest"), ("interior_seat_first", "interior_seat_first_headrest")
CROWN = 3440
RACK_HEIGHT = 3090
AISLE, SEAT_HALF = 270, 222
SEATS = (AISLE + 30 + SEAT_HALF, AISLE + 30 + 3 * SEAT_HALF + 30)
# Partitions across the car, with a passage in the middle: glazed ones between the saloons.
PARTITIONS = {"m": ((5480, False), (6820, True), (14560, True), (22200, False), (23380, False)), "r": ((2460, False), (3180, False), (5930, True), (7210, True), (22150, False), (23330, False))}
ROOMS = {"m": ((6820, 14560, FIRST), (14560, 22200, SECOND)), "r": ((3180, 5930, SECOND), (7210, 14700, SECOND), (14700, 22150, SECOND))}
END = BODY_END - 130


def inner(z, depth=0):
    return half_width(min(z, WALL_TOP)) - THICKNESS - depth


def inner_face(way, depth=0):
    """Lining of a side, seen from the saloon."""
    return Face(lambda y, z, inwards=0: (way * (inner(z) - depth + inwards), y, z), way > 0)


def walls(mesh, car, level):
    first = CAB_WALL + 20 if car == "r" else 5480
    for way in SIDES:
        face = inner_face(way)
        doors = [along(s0 - 2, s1 + 2, 700, DOOR_TOP + 2) for s0, s1 in DOORS[car]]
        windows = [(a, b, kind) for a, b, kind in openings(car, way) if a > first]
        holes = [window_shape(a, b, 41) for a, b, kind in windows]
        if car == "r":
            holes.append(crew_window(car).buffer(-18))
            reveal(mesh, face, crew_window(car).buffer(-18), THICKNESS - 22)
        for s0, s1 in ((first, CUT[car]), (CUT[car], END)):
            face.sheet(mesh, WALL, along(s0, s1, 2060, 3300), [*holes, *doors], rows=BENDS[1:])
            face.sheet(mesh, PANEL, along(s0, s1, FLOOR, 2060), [*holes, *doors])
        for a, b, kind in windows:
            if level:
                continue
            # Sides of the opening, out to the frame.
            reveal(mesh, face, window_shape(a, b, 41), THICKNESS - 22)
            if kind == "big":
                curtains(mesh, way, a, b)
            elif kind == "narrow":
                curtains(mesh, way, a, b, (1,))


def reveal(mesh, face, shape, depth, paint="interior_window_frame", is_inwards=False):
    """Side of an opening, from the lining out to the frame of the window."""
    ring = list(shape.exterior.coords)[:-1]
    ring = ring if shape.exterior.is_ccw else ring[::-1]
    # Some faces count their depth inwards.
    depth = -depth if is_inwards else depth
    for p, q in zip(ring, ring[1:] + ring[:1]):
        points = [face.place(*p), face.place(*q), face.place(*q, depth), face.place(*p, depth)]
        mesh.patch(paint, points[::-1] if face.is_reversed else points)


def curtains(mesh, way, a, b, ends=(-1, 1)):
    """Pleated curtains gathered at the ends of a window."""
    for end in ends:
        s = a + 40 if end < 0 else b - 250
        steps = 6
        for k in range(steps):
            y0, y1 = place(s + 210 * k / steps), place(s + 210 * (k + 1) / steps)
            d0, d1 = (26 if k % 2 else 4), (4 if k % 2 else 26)
            quad = lambda out: [(way * (inner(z) - 8 - d + 0.6 * out), y, z) for d, y, z in ((d0, y0, 1990), (d1, y1, 1990), (d1, y1, 3060), (d0, y0, 3060))]
            for out in (-1, 1):
                facing(mesh, CURTAIN, quad(out), (way * out, 0, 0))


def ceiling(mesh, car, level):
    """Arched ceiling, the racks over the windows with their strip of light."""
    first, last = place(2460 if car == "r" else 5480), place(END)
    line_ = [(1310, 3290), (1180, 3350), (800, 3420), (0, CROWN)]
    for way in SIDES:
        for (x0, z0), (x1, z1) in zip(line_, line_[1:]):
            facing(mesh, CEILING, [(way * x0, first, z0), (way * x1, first, z1), (way * x1, last, z1), (way * x0, last, z0)], (-way * 0.1, 0, -1))
        for s0, s1, _ in ROOMS[car]:
            a, b = place(s0 + 30), place(s1 - 30)
            profile = [(1320, RACK_HEIGHT - 30), (960, RACK_HEIGHT + 6), (930, RACK_HEIGHT + 30), (960, RACK_HEIGHT + 44), (1320, RACK_HEIGHT + 10)]
            for paint, k in ((RACK, 0), ("interior_aluminium", 1), ("interior_aluminium", 2), (RACK, 3)):
                (x0, z0), (x1, z1) = profile[k], profile[k + 1]
                facing(mesh, paint, [(way * x0, a, z0), (way * x1, a, z1), (way * x1, b, z1), (way * x0, b, z0)], {0: (0, 0, -1), 1: (-way, 0, -0.5), 2: (-way, 0, 1), 3: (0, 0, 1)}[k])
            facing(mesh, LIGHT, [(way * 1265, a, RACK_HEIGHT - 25), (way * 1190, a, RACK_HEIGHT - 17.5), (way * 1190, b, RACK_HEIGHT - 17.5), (way * 1265, b, RACK_HEIGHT - 25)], (0, 0, -1))
    if level:
        return
    for s in range(7600 if car == "m" else 3900, 22100, 1680):
        mesh.polygon(LIGHT, [(-75, place(s - 130), CROWN - 9), (-75, place(s + 130), CROWN - 9), (75, place(s + 130), CROWN - 9), (75, place(s - 130), CROWN - 9)])
    for which in (0, 1):
        s = sum(DOORS[car][which]) / 2
        mesh.polygon(LIGHT, [(-420, place(s - 60), CROWN - 40), (-420, place(s + 60), CROWN - 40), (420, place(s + 60), CROWN - 40), (420, place(s - 60), CROWN - 40)])


def floor(mesh, car, level):
    first = 2460 if car == "r" else 5480
    edges = [first]
    for s0, s1 in DOORS[car]:
        edges += [s0, s1]
    edges.append(END)
    half = inner(1300)
    for k, (a, b) in enumerate(zip(edges, edges[1:])):
        is_door = k % 2 == 1
        x = 800 if is_door else half
        mesh.polygon(FLOOR_PAINT, [(-x, place(a), FLOOR), (x, place(a), FLOOR), (x, place(b), FLOOR), (-x, place(b), FLOOR)])
        if not is_door:
            continue
        for way in SIDES:
            # Two steps down to the door, with bright edges, between closed cheeks.
            line_ = [(800, FLOOR), (800, 1085), (1080, 1085), (1080, 945), (1330, 945), (1330, 800)]
            for (x0, z0), (x1, z1) in zip(line_, line_[1:]):
                facing(mesh, MAT if z0 == z1 else "interior_floor_plate", [(way * x0, place(a), z0), (way * x1, place(a), z1), (way * x1, place(b), z1), (way * x0, place(b), z0)], (way, 0, 0.01) if x0 == x1 else (0, 0, 1))
            for s, look in ((a, 1), (b, -1)):
                facing(mesh, PANEL, [(way * 800, place(s), 800), (way * 1400, place(s), 800), (way * 1400, place(s), FLOOR), (way * 800, place(s), FLOOR)], (0, look, 0))


def partition(mesh, s, is_glazed, level):
    """Wall across the car. The passage of a glazed one has two glass doors in white frames."""
    z1 = 3300
    half = [(0, FLOOR), (inner(1300) + 4, FLOOR), (inner(2050) + 4, 2050), (inner(3000) + 4, 3000), (1306, z1), (800, 3420), (0, CROWN)]
    shape = Sheet(WALL, half + [(-x, z) for x, z in half[-2:0:-1]]).outline
    door = line(-410, 410, FLOOR, 3080)
    for face in (front_face(place(s) - 0.6), rear_face(place(s) + 0.6)):
        side_panes = [line(*sorted((way * 470, way * 820)), FLOOR + 500, 3000) for way in SIDES] if is_glazed else []
        face.sheet(mesh, WALL, shape, [door, *side_panes])
        if level:
            continue
        for way in SIDES:
            frame = line(*sorted((way * 8, way * 410)), FLOOR, 3080)
            inside = rounded(line(*sorted((way * 70, way * 350)), FLOOR + 130, 3010), 60, 2)
            if is_glazed:
                face.sheet(mesh, SHELL, frame.difference(inside))
            else:
                face.sheet(mesh, SHELL, frame, [inside])
    if level == 0:
        glass = [line(-350, 350, FLOOR + 130, 3010)] + ([line(*sorted((way * 470, way * 820)), FLOOR + 500, 3000) for way in SIDES] if is_glazed else [])
        for shape_ in glass:
            front_face(place(s)).sheet(mesh, GLASS_DOOR, shape_)
            rear_face(place(s)).sheet(mesh, GLASS_DOOR, shape_)


def prism(mesh, paint, outline, x0, x1, facing_way, s):
    """Profile in (forwards for the passenger, height), at a place along the car."""
    points = [(place(s) + facing_way * u, z) for u, z in outline]
    mesh.prism(paint, "x", points, (x0, x1))


def seat(mesh, x, s, way, covers):
    """Moulded shell, cushions and head rest. `way` is where the passenger looks: 1 to the rear of the car."""
    z = FLOOR
    a, b = x - SEAT_HALF + 6, x + SEAT_HALF - 6
    prism(mesh, SHELL, [(-90, z + 330), (20, z + 300), (-40, z + 700), (-130, z + 1160), (-196, z + 1180), (-196, z + 1000)], a, b, way, s)
    prism(mesh, covers[0], [(0, z + 320), (440, z + 330), (452, z + 420), (430, z + 448), (30, z + 428)], a + 8, b - 8, way, s)
    prism(mesh, covers[0], [(8, z + 420), (34, z + 440), (-64, z + 950), (-128, z + 950)], a + 12, b - 12, way, s)
    prism(mesh, covers[1], [(-132, z + 950), (-44, z + 965), (-64, z + 1130), (-112, z + 1186), (-156, z + 1186)], a + 4, b - 4, way, s)


def row(mesh, s, way, covers, sides=SIDES, level=0):
    for side in sides:
        if level:
            x0, x1 = across(side, AISLE + 30, SEATS[1] + SEAT_HALF)
            prism(mesh, covers[0], [(0, FLOOR + 300), (440, FLOOR + 330), (430, FLOOR + 448), (30, FLOOR + 428)], x0, x1, way, s)
            prism(mesh, covers[1] if level == 1 else SHELL, [(20, FLOOR + 420), (-64, FLOOR + 1180), (-180, FLOOR + 1180), (-60, FLOOR + 320)], x0, x1, way, s)
            continue
        for x in SEATS:
            seat(mesh, side * x, s, way, covers)
        arm = side * (AISLE + 16)
        mesh.box(covers[1], (arm - 20, arm + 20), sorted((place(s) - way * 60, place(s) + way * 250)), (FLOOR + 620, FLOOR + 660))
        mesh.box(SHELL, across(side, AISLE + 180, AISLE + 250), sorted((place(s) - way * 40, place(s) + way * 130)), (FLOOR, FLOOR + 310), without=("top", "bottom"))


def seats(mesh, car, level):
    if level == 2:
        return
    for s0, s1, covers in ROOMS[car]:
        pitch = 980 if covers is FIRST else 840
        length = s1 - s0
        count = int((length - 420) / pitch)
        if count < 3:
            # Small room with a bench along each side.
            for side in SIDES:
                x0, x1 = across(side, 880, inner(1500) - 4)
                for box_, paint in (((FLOOR + 300, FLOOR + 450), covers[0]), ((FLOOR, FLOOR + 300), SHELL)):
                    mesh.box(paint, (x0, x1), (place(s0 + 260), place(s1 - 260)), box_)
                mesh.box(covers[0], across(side, inner(1500) - 110, inner(1500) - 2), (place(s0 + 260), place(s1 - 260)), (FLOOR + 450, FLOOR + 760))
            continue
        start = s0 + (length - (count - 1) * pitch) / 2
        for k in range(count):
            # Both halves look at each other.
            way = 1 if k < count // 2 else -1
            row(mesh, start + k * pitch - way * 130, way, covers, level=level)


def vestibules(mesh, car, level):
    """What shows behind the open doors: cupboards, hand rails, the wall of the crew room."""
    for s0, s1 in DOORS[car]:
        for way in SIDES:
            for s in (s0 + 40, s1 - 40):
                if level == 0:
                    mesh.bar(STEEL, [(way * 1290, place(s), 1180), (way * 1290, place(s), 2300)], 30, 6)
    if level:
        return
    # Cupboard beside the toilets, and its doors.
    s0, s1 = PARTITIONS[car][-2][0] + 20, PARTITIONS[car][-1][0] - 20
    for way in SIDES:
        mesh.box(PANEL, across(way, 470, inner(2000) - 2), (place(s0), place(s1)), (FLOOR, 3290), without=("bottom", "top"))


def saloon(level, car):
    mesh = FacetMesh()
    walls(mesh, car, level)
    ceiling(mesh, car, level)
    floor(mesh, car, level)
    for s, is_glazed in PARTITIONS[car]:
        partition(mesh, s, is_glazed, level)
    # Inner end, with the door to the gangway.
    partition(mesh, END - 20, False, level)
    seats(mesh, car, level)
    vestibules(mesh, car, level)
    return mesh


def crew_room(level):
    """Luggage and crew room of the motor car, behind the window of its door."""
    mesh = FacetMesh()
    for way in SIDES:
        face, windows = inner_face(way), [crew_window("m").buffer(-18), window_shape(5140 - NARROW / 2, 5140 + NARROW / 2, 41)]
        face.sheet(mesh, PANEL, along(CAB_WALL + 30, 5480, FLOOR, 3330), windows, rows=BENDS)
        for window in windows:
            reveal(mesh, face, window, THICKNESS - 22)
    a, b = place(CAB_WALL + 30), place(5480)
    mesh.polygon(MAT, [(-1350, a, FLOOR), (1350, a, FLOOR), (1350, b, FLOOR), (-1350, b, FLOOR)])
    mesh.polygon(CEILING, [(-1340, a, 3330), (-1340, b, 3330), (1340, b, 3330), (1340, a, 3330)])
    rear_face(a).sheet(mesh, PANEL, line(-1350, 1350, FLOOR, 3330))
    return mesh


def side_glass(level, car):
    """Panes of the sides. The white one of the toilets is a finish of its own."""
    mesh = FacetMesh()
    for way in SIDES:
        face = Face(lambda y, z, depth=0, way=way: (way * (half_width(z) - depth), y, z), way < 0)
        for a, b, kind in openings(car, way):
            pane = window_shape(a, b, 44)
            face.sheet(mesh, "z2_opal" if kind == "opal" else GLASS_DOOR, pane, depth=26, rows=BENDS[1:])
        face.sheet(mesh, GLASS_DOOR, crew_window(car).buffer(-20), depth=28, rows=BENDS[1:])
    return mesh


def door_glass(level, car, which, way):
    """Pane of a door leaf, in its axes."""
    from .car_body import DOOR_ORIGIN

    mesh = FacetMesh()
    s0, s1 = DOORS[car][which]
    pane = rounded(along(s0 + 240, s1 - 240, 1990, 3010), 105, finely(3, 7)).buffer(-18)
    for depth, is_reversed in ((28, way < 0), (30, way > 0)):
        Face(lambda y, z, inwards=0: (way * (half_width(z) - depth - inwards), y, z), is_reversed).sheet(mesh, GLASS_DOOR, pane, rows=BENDS[1:])
    return mesh.moved(*(-value for value in DOOR_ORIGIN(car, which, way)))
