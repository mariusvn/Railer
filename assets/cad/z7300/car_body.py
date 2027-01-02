"""Sides, roof and inner end of a car. Each side is cut at the doors, so that its texture fits in the image."""

from ..bb26000.bent_tube import bent_tube
from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, chamfered_box
from . import livery
from .dimensions import *

GREY, FRAME, RUBBER, SEAM, SHADOW, STEEL = "z2_grey", "z2_frame", "z2_rubber", "z2_seam", "z2_shadow", "z2_steel"
GLASS_DEPTH = 26
# Of the walls, from their skin to the lining of the saloon.
THICKNESS = 74
# Half of the middle section of a side: where the texture is cut, in the middle of a pillar.
CUT = {"m": 14520, "r": 14620}


def side(way):
    """Side wall: a along the car in model axes, b the height."""
    return Face(lambda y, z, depth=0: (way * (half_width(z) - depth), y, z), way < 0)


def along(s0, s1, z0, z1):
    """Rectangle given behind the buffers."""
    return line(place(s0), place(s1), z0, z1)


def shifted_to_car(shape):
    from shapely.affinity import affine_transform

    return affine_transform(shape, [SCALE, 0, 0, 1, -NOSE, 0])


def openings(car, way):
    """(first, last, kind) of every window of a side."""
    found = [(s - WINDOW / 2, s + WINDOW / 2, "big") for s in BIG_WINDOWS[car] if (way, s) != BLANK[car]]
    found += [(s - NARROW / 2, s + NARROW / 2, "narrow") for s in NARROW_WINDOWS[car]]
    if car == "r" and way > 0:
        found.append((SMALL_WINDOW["r"][1] - NARROW / 2, SMALL_WINDOW["r"][1] + NARROW / 2, "narrow"))
    else:
        if (car, way) != ("m", 1):
            found.append((SMALL_WINDOW[car][1] - 320, SMALL_WINDOW[car][1] + 320, "opal"))
    return sorted(found)


def window_shape(s0, s1, shrink=0):
    low, high = WINDOW_HEIGHTS
    return rounded(along(s0 + shrink, s1 - shrink, low + shrink, high - shrink), max(125 - shrink, 20), finely(3, 6))


def window_frame(mesh, face, s0, s1, kind, level):
    """Aluminium frame, its bar at mid height, and the side of the opening."""
    outer, inner = window_shape(s0, s1), window_shape(s0, s1, 46)
    if level == 2:
        return
    if level:
        face.sheet(mesh, FRAME, outer.difference(inner), depth=-4, rows=BENDS)
        return
    face.plate(mesh, FRAME, outer.difference(inner), 12)
    opening(mesh, face, RUBBER, inner, GLASS_DEPTH + 4)
    if kind != "opal":
        middle = sum(WINDOW_HEIGHTS) / 2 - 10
        face.box(mesh, FRAME, (place(s0 + 40), place(s1 - 40)), (middle - 21, middle + 21), 20, 14)
        way = -1 if face.is_reversed else 1
        Face(lambda y, z, depth=0: (way * (half_width(z) - 14), y, z), way > 0).sheet(mesh, FRAME, line(place(s0 + 40), place(s1 - 40), middle - 21, middle + 21))
    if not detail_shapes.is_lean:
        # Groove between the two rails of the frame, and the dark seal around it.
        for shrink, width, paint, lift in ((20, 7, RUBBER, 12.8), (-5, 8, SEAM, 0.8)):
            line_ = window_shape(s0, s1, shrink).exterior.buffer(width / 2)
            face.sheet(mesh, paint, line_, depth=-lift, rows=BENDS)


def blank_panel(mesh, face, s, level):
    """Cover in the place of a window, in front of the electrical cupboard."""
    outline = line(place(s - 585), place(s + 585), 1985, 3045)
    cut = [(place(s - 585) + a, b) for a, b in ((90, 1985), (1080, 1985), (1170, 2075), (1170, 2955), (1080, 3045), (90, 3045), (0, 2955), (0, 2075))]
    if level == 0:
        face.plate(mesh, "z2_band", Sheet("z2_band", cut).outline, 16)
        face.plate(mesh, "z2_band", outline.buffer(-95), 8, -16)
        if not detail_shapes.is_lean:
            for a, b in cut:
                face.stud(mesh, STEEL, a + (place(s) - a) * 0.06, b + (2515 - b) * 0.06, [(15, 9), (20, 8)], 6)


def louvre_panel(mesh, face, s0, s1, z0, z1, level, count=12):
    if level:
        face.sheet(mesh, "z2_band", along(s0, s1, z0, z1), depth=-4)
        return
    outer = rounded(along(s0, s1, z0, z1), 26, 2)
    face.plate(mesh, "z2_band", outer.difference(along(s0 + 26, s1 - 26, z0 + 26, z1 - 26)), 10)
    face.sheet(mesh, SHADOW, along(s0 + 26, s1 - 26, z0 + 26, z1 - 26), depth=-1)
    louvres(mesh, face, "z2_band", (place(s0 + 26), place(s1 - 26)), (z0 + 26, z1 - 26), count, 12, SHADOW)


def joint_line(mesh, face, *points, width=6, paint=SEAM, lift=0.8):
    """Dark joint through points (s, z). Baked."""
    if detail_shapes.is_lean:
        return
    from shapely.geometry import LineString

    shape = LineString([(place(s), z) for s, z in points]).buffer(width / 2, cap_style="flat", join_style="mitre")
    face.sheet(mesh, paint, shape, depth=-lift, rows=BENDS)


def wall(mesh, way, outline, holes, bands):
    side(way).sheet(mesh, GREY, outline, holes, bands, rows=BENDS)


def paint_of(car, way):
    return [(paint, shifted_to_car(shape)) for paint, shape in livery.layers(car, way)]


def body_side(level, car, way, part):
    """`part`: 0 up to the front door, 1 and 2 between the doors, 3 from the rear door to the end."""
    mesh, face = FacetMesh(), side(way)
    (front0, front1), (rear0, rear1) = DOORS[car]
    limits = (CAB_WALL, front0, CUT[car], rear0, BODY_END - 60)
    starts = (CAB_WALL, front1, CUT[car] + 0.05, rear1)
    s0, s1 = starts[part], limits[part + 1]
    low = {0: SILL_SHALLOW, 1: 800, 2: 800, 3: 800}[part]
    shape = along(s0, s1, low, WALL_TOP)
    deep_end = rear0 - 5900
    if part == 2:
        shape = Sheet(GREY, [(place(s0), 800), (place(deep_end), 800), (place(deep_end + 90), SILL_SHALLOW), (place(s1), SILL_SHALLOW), (place(s1), WALL_TOP), (place(s0), WALL_TOP)]).outline
    found = [row for row in openings(car, way) if s0 < row[0] < s1]
    holes = [window_shape(a, b, 46) for a, b, _ in found]
    bands = paint_of(car, way) if not detail_shapes.is_lean else []
    hole = service_opening(car) if part == 0 else None
    if hole is not None:
        holes.append(hole if level < 2 else crew_window(car).buffer(-24))
    face.sheet(mesh, GREY, shape, holes, bands, rows=BENDS if level < 2 else BENDS[1:2])
    for a, b, kind in found:
        window_frame(mesh, face, a, b, kind, level)
    if s0 < BLANK[car][1] < s1 and way == BLANK[car][0]:
        blank_panel(mesh, face, BLANK[car][1], level)
    if part == 0:
        service_door(mesh, face, car, level)
    if level < 2:
        foot(mesh, face, shape, level)
    if part in (0, 2):
        small_things(mesh, face, car, way, part, level)
    if part == 3:
        corner_post(mesh, way, level)
    return mesh


def foot(mesh, face, shape, level):
    """Folded lower edge of the wall, and its line of joints."""
    ring = list(shape.exterior.coords)[:-1]
    if not shape.exterior.is_ccw:
        ring.reverse()
    for (a0, b0), (a1, b1) in zip(ring, ring[1:] + ring[:1]):
        if max(b0, b1) > 1000:
            continue
        points = [face.place(a0, b0, 0), face.place(a1, b1, 0), face.place(a1, b1, 60), face.place(a0, b0, 60)]
        mesh.patch("z2_sill", points if face.is_reversed else points[::-1])


def service_opening(car):
    s0, s1, z0, z1 = SERVICE_DOOR[car]
    return rounded(along(s0, s1, z0, z1), 35, 2)


def crew_window(car):
    """Window in the door of the crew."""
    s0, s1, _, _ = SERVICE_DOOR[car]
    return rounded(along(*((s0 + 185, s1 - 175, 2010, 3020) if car == "m" else (s0 + 60, s1 - 60, 2030, 3020))), 85, finely(3, 6))


def service_door(mesh, face, car, level):
    """Door of the crew, with its window and its two long handrails."""
    s0, s1, z0, z1 = SERVICE_DOOR[car]
    if level == 2:
        return
    shape = service_opening(car)
    window = crew_window(car)
    bands = [(paint, area) for paint, area in paint_of(car, 1)] if not detail_shapes.is_lean else []
    opening(mesh, face, RUBBER, shape, 14)
    face.sheet(mesh, GREY, shape, [window], bands, depth=12, rows=BENDS)
    face.plate(mesh, RUBBER, window.difference(window.buffer(-24)), 8, 12)
    opening(mesh, face, RUBBER, window.buffer(-24), GLASS_DEPTH + 4)
    if level:
        return
    # Threshold.
    face.box(mesh, STEEL, (place(s0 + 10), place(s1 - 10)), (z0 - 34, z0 - 4), 26)
    rails = (4520, 4700) if car == "m" else (2380, 2952 + 60)
    top, bottom = (2600, 1690) if car == "m" else (2530, 1165)
    for s in rails:
        y = place(s)
        points = [face.place(y, top, 0), face.place(y, top, -62), face.place(y, bottom, -62), face.place(y, bottom, 0)]
        bent_tube(mesh, STEEL, points, 15, 45, 6 if detail_shapes.is_lean else 12)
        for z in (top, bottom):
            face.stud(mesh, STEEL, y, z, [(0, 30), (8, 30), (10, 20)], finely(8, 16))
    footstep(mesh, face, *((4080, 4560) if car == "m" else (2450, 2880)))
    if car == "m":
        face.box(mesh, STEEL, (place(s1 - 70), place(s1 - 46)), (1980, 2110), 22, 12)
    else:
        face.box(mesh, STEEL, (place(s0 + 60), place(s0 + 84)), (1560, 1690), 22, 12)


def footstep(mesh, face, s0, s1):
    """Frame with two treads below the door of the crew."""
    way, x = -1 if face.is_reversed else 1, HALF_WIDTH + 8
    for y in (place(s0), place(s1)):
        bent_tube(mesh, "z2_gear", [(way * (x - 190), y, 880), (way * (x - 190), y, 430), (way * x, y, 430), (way * x, y, 740), (way * (x - 190), y, 740)], 15, 40, 6)
    for z in (430, 740):
        mesh.box("step_zinc", across(way, x - 190, x), (place(s0), place(s1)), (z - 7, z + 7))
        for k in range(6) if not detail_shapes.is_lean else ():
            mesh.box("step_zinc", across(way, x - 180 + 30 * k, x - 170 + 30 * k), (place(s0 + 16), place(s1 - 16)), (z + 7, z + 13), without=("bottom",))


def small_things(mesh, face, car, way, part, level):
    """Louvres, hatches, studs of the walls: where the photos show them."""
    if part == 2:
        if (car, way) == ("m", 1):
            louvre_panel(mesh, face, 14830, 16150, 1200, 1730, level, 10)
            louvre_panel(mesh, face, 22450, 23380, 1300, 1930, level, 12)
        if (car, way) == ("m", -1):
            outline = rounded(along(22410, 23350, 1215, 1860), 40, 2)
            if level == 0:
                face.plate(mesh, "z2_mark", outline, 6)
    if level or detail_shapes.is_lean:
        return
    rows = (1760, 1690, 1620) if part == 2 else ()
    for k, z in enumerate(rows):
        face.stud(mesh, SEAM, place(8600 + 4000 * k), z, [(-1, 18), (8, 16)], 8)


def corner_post(mesh, way, level):
    """Round upright edge between the side and the inner end."""
    steps, radius = 2 if level else finely(4, 9), 60
    heights = [800, *BENDS, WALL_TOP] if level < 2 else [800, WALL_TOP]
    ring = lambda z: [(way * (half_width(z) - radius + radius * math.cos(t)), place(BODY_END) - radius + radius * math.sin(t), z) for t in (math.pi / 2 * k / steps for k in range(steps + 1))]
    for low, high in zip(heights, heights[1:]):
        a, b = ring(low), ring(high)
        for k in range(steps):
            face = [a[k], a[k + 1], b[k + 1], b[k]]
            mesh.patch(GREY if low >= SILL_TOP or detail_shapes.is_lean else "z2_sill", face if way > 0 else face[::-1])


DOOR_ORIGIN = lambda car, which, way: (way * (HALF_WIDTH - 20), place(sum(DOORS[car][which]) / 2), 0)


def door_leaf(level, car, which, way):
    """Passenger door, which comes out and slides along the wall. Its origin is in the middle of the leaf, on the wall."""
    mesh, face = FacetMesh(), side(way)
    s0, s1 = DOORS[car][which]
    s0, s1 = s0 + 8, s1 - 8
    shape = rounded(along(s0, s1, DOOR_BOTTOM + 8, DOOR_TOP - 8), 22, 2)
    pane = rounded(along(s0 + 232, s1 - 232, 1990, 3010), 105, finely(3, 7))
    bands = paint_of(car, way) if not detail_shapes.is_lean else []
    lip = pane.buffer(-22)
    if level == 2:
        face.sheet(mesh, GREY, shape, [lip])
    else:
        face.sheet(mesh, GREY, shape, [lip], bands, rows=BENDS)
        opening(mesh, face, RUBBER, lip, 42)
        ring = list(shape.exterior.coords)[:-1]
        if not shape.exterior.is_ccw:
            ring.reverse()
        for a, b in zip(ring, ring[1:] + ring[:1]):
            points = [face.place(*a, 0), face.place(*b, 0), face.place(*b, 42), face.place(*a, 42)]
            mesh.patch(RUBBER, points if face.is_reversed else points[::-1])
        # Its inner side, red as on the photos.
        Face(lambda y, z, depth=0: (way * (half_width(z) - 42), y, z), way > 0).sheet(mesh, "z2_door_inside", shape, [lip], rows=BENDS)
    if level == 0:
        # Handle towards the opening, emergency lock on the other edge.
        opens_towards = 1 if which == 0 else -1
        middle, half = (s0 + s1) / 2, (s1 - s0) / 2
        handle, lock = middle + opens_towards * (half - 78), middle - opens_towards * (half - 82)
        face.plate(mesh, STEEL, rounded(along(handle - 27, handle + 27, 1640, 1900), 20, 2), 9)
        face.plate(mesh, STEEL, rounded(along(lock - 27, lock + 27, 1680, 1790), 18, 2), 7)
        if not detail_shapes.is_lean:
            face.sheet(mesh, SHADOW, along(handle - 10, handle + 10, 1740, 1870), depth=-9.8)
            face.stud(mesh, RUBBER, place(handle), 1690, [(9, 16), (15, 15)], 16)
            face.sheet(mesh, RUBBER, pane.difference(lip), depth=-3, rows=BENDS)
            face.sheet(mesh, "hook_yellow", along(handle - 24, handle + 24, 1960, 2110), depth=-1)
    origin = DOOR_ORIGIN(car, which, way)
    return mesh.moved(*(-value for value in origin))


def door_frames(mesh, car, level):
    """Strip above the doors, the side of their openings and the folding step below."""
    for way in SIDES:
        face = side(way)
        for which in (0, 1):
            s0, s1 = DOORS[car][which]
            face.sheet(mesh, GREY, along(s0, s1, DOOR_TOP, WALL_TOP))
            if level == 2:
                continue
            # Towards the vestibule: its lining goes on from here.
            ring = [(place(s0), DOOR_BOTTOM), (place(s0), DOOR_TOP), (place(s1), DOOR_TOP), (place(s1), DOOR_BOTTOM)]
            for a, b in zip(ring, ring[1:]):
                points = [face.place(*a, 0), face.place(*b, 0), face.place(*b, THICKNESS + 4), face.place(*a, THICKNESS + 4)]
                mesh.patch(STEEL, points if face.is_reversed else points[::-1])
            # Below the steps of the vestibule.
            facing(mesh, SHADOW, [(way * 760, place(s0), 792), (way * 1345, place(s0), 792), (way * 1345, place(s1), 792), (way * 760, place(s1), 792)], (0, 0, -1))
            for a, b, look in (((760, s0), (760, s1), (-way, 0, 0)), ((760, s0), (1345, s0), (0, -1, 0)), ((760, s1), (1345, s1), (0, 1, 0))):
                facing(mesh, SHADOW, [(way * a[0], place(a[1]), 792), (way * b[0], place(b[1]), 792), (way * b[0], place(b[1]), 990), (way * a[0], place(a[1]), 990)], look)
            if level == 0:
                face.box(mesh, SEAM, (place(s0 - 40), place(s1 + 40)), (WALL_TOP - 20, WALL_TOP - 6), 16)
                y = place((s0 + s1) / 2)
                x = HALF_WIDTH
                chamfered_box(mesh, "step_zinc", across(way, x - 190, x + 15), (y - 400, y + 400), (588, 606), 4)
                for shift in (-250, 250):
                    chamfered_box(mesh, "z2_bogie", across(way, x - 170, x - 120), (y + shift - 24, y + shift + 24), (600, 800), 4)
                mesh.box("z2_bogie", across(way, x - 110, x - 60), (y - 470, y + 470), (690, 740))


__all__ = [name for name in dir() if not name.startswith("_")]
