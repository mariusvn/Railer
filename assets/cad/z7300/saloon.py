"""Inside of both cars: saloons, partitions, vestibules, and the room of the crew.

Each piece is drawn once, on the left side, around its own origin: see saloon_layout.py for its places. `x` is the distance
from the middle, `z` the height above the rails. Seats look to the rear: `u` goes forwards for the passenger. Glass and lamps
keep plain finishes, in `saloon`. Shapes and colours: photos of the Z 9512, see REFERENCES.md.
"""

from functools import partial

from shapely.affinity import translate
from shapely.geometry import LineString, Polygon

from ..bb63500.surfaces import *
from ..bb63500.surfaces import polygons_of
from ..freight_wagons.inscriptions import Board
from ..shared.facets import FacetMesh, cross, dot, subtract
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, resampled, smooth_path, spindle
from ..z27500.saloon_shapes import bent
from . import saloon_layout as layout
from .car_body import BENDS, THICKNESS, along, crew_window, openings, window_shape
from .dimensions import *

GLASS, LIGHT = "saloon_glass", "saloon_light"
WHITE, CARPET, HEATER, HEADER, CEILING, JOINT = "z2i_wall", "z2i_carpet", "z2i_heater", "z2i_header", "z2i_ceiling", "z2i_joint"
SLATS, ALUMINIUM, STEEL, SHELL, FLAP, NAVY = "z2i_slats", "z2i_aluminium", "z2i_steel", "z2i_shell", "z2i_flap", "z2i_navy"
VIOLET, YELLOW, NAPKIN, CURTAIN, TABLE = "z2i_violet", "z2i_yellow", "z2i_napkin", "z2i_curtain", "z2i_table"
RUBBER, DARK, SEAM, PLATE, DOOR, POSTER = "z2i_rubber", "z2i_dark", "z2i_seam", "z2i_plate", "z2i_door", "z2i_poster"
BLUE, RED, GREEN, WARNING, TREAD = "z2i_blue", "z2i_red", "z2i_green", "z2i_warning", "z2i_tread"

# From the wall to the strip in the middle. The first points stand behind the lining.
ARCH = [(1330, 3118), (1298, 3150), (1282, 3212), (1250, 3290), (1196, 3354), (1124, 3400), (1020, 3434), (850, 3462), (540, 3486), (190, 3498)]
LOW_CEILING, HEADER_FOOT, WALL_HEAD = 3258, 3262, 3130
DOOR_HALF = (DOORS["m"][0][1] - DOORS["m"][0][0]) / 2 * SCALE
VESTIBULE_HALF, PASSAGE_HALF = 652, 520
PASSAGE_END = layout.PASSAGE_LENGTH * SCALE
GANGWAY_HALF, GANGWAY_TOP = 560, 3200


def by_detail(lean, sculpted):
    return lean if detail_shapes.is_lean else sculpted


def inner(z):
    return half_width(min(z, WALL_TOP)) - THICKNESS


def lining(depth=0):
    """Left wall seen from the saloon: along the car, height."""
    return Face(lambda y, z, outwards=0: (inner(z) - depth + outwards, y, z), True)


def upright(x):
    """Flat wall along the car, seen from the middle."""
    return Face(lambda y, z, depth=0: (x + depth, y, z), True)


def reveal(mesh, face, shape, depth, paint="interior_window_frame", is_inwards=False):
    """Side of an opening, from the lining out to the frame of the window. cab_view.py uses it too."""
    ring = list(shape.exterior.coords)[:-1]
    ring = ring if shape.exterior.is_ccw else ring[::-1]
    # Some faces count their depth inwards.
    depth = -depth if is_inwards else depth
    for p, q in zip(ring, ring[1:] + ring[:1]):
        points = [face.place(*p), face.place(*q), face.place(*q, depth), face.place(*p, depth)]
        mesh.patch(paint, points[::-1] if face.is_reversed else points)


def extrude(mesh, paint, profile, y0, y1):
    """Sheet with one (x, z) profile along the car. Its visible side is on the left of the profile."""
    for (x0, z0), (x1, z1) in zip(profile, profile[1:]):
        facing(mesh, paint, [(x0, y0, z0), (x1, y0, z1), (x1, y1, z1), (x0, y1, z0)], (z0 - z1, 0, x1 - x0))


def rounded_line(points, radius, lean=3, sculpted=10):
    """Open line whose corners are arcs."""
    result, steps = [points[0]], by_detail(lean, sculpted)
    for before, corner, after in zip(points, points[1:], points[2:]):
        lengths = [math.dist(before, corner), math.dist(corner, after)]
        reach = min(radius, *(0.48 * length for length in lengths))
        start, end = (tuple(c + (o - c) * reach / length for c, o in zip(corner, other)) for other, length in zip((before, after), lengths))
        result += [tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * c + t * t * b for a, c, b in zip(start, corner, end)) for t in (k / steps for k in range(steps + 1))]
    return [*result, points[-1]]


def outline(a0, a1, b0, b1, radius, lean=3, rows=()):
    """Counter-clockwise rectangle with round corners. Two calls with the same `lean` and `rows` give as many points."""
    steps, points = by_detail(lean, 10), []
    radius = max(min(radius, (a1 - a0) / 2 - 0.1, (b1 - b0) / 2 - 0.1), 0.1)
    for a, b, start in ((a1 - radius, b0 + radius, -90), (a1 - radius, b1 - radius, 0), (a0 + radius, b1 - radius, 90), (a0 + radius, b0 + radius, 180)):
        points += arc((a, b), radius, start, start + 90, steps)
        if start == -90:
            points += [(a1, row) for row in rows]
        if start == 90:
            points += [(a0, row) for row in rows[::-1]]
    return points


def rings(mesh, face, paint, levels):
    """Skin between outlines, (points, depth) each, from the outer edge on the wall inwards."""
    for (low, a), (high, b) in zip(levels, levels[1:]):
        lower, upper = ([face.place(*point, depth) for point in points] for points, depth in ((low, a), (high, b)))
        for k in range(len(lower)):
            j = (k + 1) % len(lower)
            quad = [lower[k], lower[j], upper[j], upper[k]]
            mesh.patch(paint, quad[::-1] if face.is_reversed else quad)


def pad(mesh, face, paint, a0, a1, b0, b1, corner, height, edge=6, lean=1, soft_steps=1, depth=0):
    """Plate with round corners and a round edge, `height` out of the face."""
    steps = by_detail(soft_steps, 8)
    levels = [(outline(a0, a1, b0, b1, corner, lean), depth)]
    for k in range(steps + 1):
        turn = math.pi / 2 * k / steps
        inset = edge * (1 - math.cos(turn))
        levels.append((outline(a0 + inset, a1 - inset, b0 + inset, b1 - inset, corner - inset, lean), depth - height + edge * (1 - math.sin(turn))))
    rings(mesh, face, paint, levels)
    points = [face.place(*point, depth - height) for point in levels[-1][0]]
    mesh.patch(paint, points[::-1] if face.is_reversed else points)


def opening_rim(mesh, face, paint, a0, a1, b0, b1, corner, depth, lip=5, lean=3, rows=(), proud=0, throat=0):
    """Round edge of an opening, then its side, `throat` narrower at its end. Returns the hole to cut in the wall."""
    grown = lambda by: outline(a0 - by, a1 + by, b0 - by, b1 + by, corner + by, lean, rows)
    steps, edge = by_detail(1, 8), 4 if proud else lip
    levels = [(grown(lip + 9), 0), *([] if detail_shapes.is_lean else [(grown(lip + 4), -proud)]), (grown(edge), -proud)] if proud else [(grown(lip), 0)]
    for k in range(1, steps + 1):
        turn = math.pi / 2 * k / steps
        levels.append((grown(edge * (1 - math.sin(turn))), -proud + lip * (1 - math.cos(turn))))
    rings(mesh, face, paint, [*levels, (grown(-throat), depth)])
    return Polygon(levels[0][0])


def tube(mesh, paint, points, radius, bend=40, sides=7):
    mesh.bar(paint, bent(points, bend, by_detail(45, 8)), 2 * radius, by_detail(sides, 20))


# What follows is only in the sculpted model.
def joint(mesh, face, *points, width=3, paint=SEAM, depth=-0.5):
    if not detail_shapes.is_lean:
        for polygon in polygons_of(LineString(points).buffer(width / 2, cap_style="flat", join_style="mitre")):
            face.sheet(mesh, paint, polygon, depth=depth, rows=BENDS)


def screws(mesh, face, points, size=7):
    for a, b in () if detail_shapes.is_lean else points:
        face.stud(mesh, STEEL, a, b, [(-1, size), (1, size), (2.2, size * 0.7)], 12)
        face.sheet(mesh, DARK, line(a - size * 0.5, a + size * 0.5, b - 0.8, b + 0.8), depth=-2.6)


def board(mesh, face):
    """Texts for someone who looks at a wall across the car. Their `a` goes to the right of the reader."""
    way = -1 if face.is_reversed else 1
    return Board(mesh, lambda a, b, depth: face.place(way * a, b, depth), WHITE)


def little_sign(mesh, face, a, b, paint=BLUE, width=70, height=62, words=""):
    """Sticker, with a picture too small to be read."""
    if detail_shapes.is_lean:
        return
    face.sheet(mesh, WHITE, rounded(line(a - width / 2, a + width / 2, b, b + height), 8, 4), depth=-0.6)
    face.sheet(mesh, paint, rounded(line(a - width / 2 + 3, a + width / 2 - 3, b + 3, b + height - 3), 6, 4), depth=-1.1)
    if words:
        board(mesh, face).text(-a if face.is_reversed else a, b + height * 0.28, height * 0.5, words, WHITE, lift=1.6, is_centred=True, weight=0.03)
        return
    for shift in (-width * 0.16, width * 0.16):
        face.sheet(mesh, WHITE, disc(a + shift, b + height * 0.72, height * 0.08), depth=-1.6)
        face.sheet(mesh, WHITE, [(a + shift - 4, b + height * 0.2), (a + shift + 9, b + height * 0.2), (a + shift + 5, b + height * 0.6), (a + shift - 5, b + height * 0.6)], depth=-1.6)


def slots(mesh, face, a0, a1, b0, b1, count, is_upright=False):
    """Openings of a grille: dark, between rounded slats."""
    if detail_shapes.is_lean:
        return
    face.sheet(mesh, DARK, rounded(line(a0, a1, b0, b1), 8, 4), depth=-0.6)
    low, high = (a0, a1) if is_upright else (b0, b1)
    pitch = (high - low) / count
    for k in range(count):
        c = low + pitch * (k + 0.5)
        limits = (c - pitch * 0.28, c + pitch * 0.28, b0 + 3, b1 - 3) if is_upright else (a0 + 3, a1 - 3, c - pitch * 0.28, c + pitch * 0.28)
        pad(mesh, face, PLATE, *limits, pitch * 0.2, 4, 3)


def doors_in(mesh, face, a0, a1, z0, z1, count):
    """Cupboard doors, with their hinges and locks."""
    width = (a1 - a0) / count
    for k in range(0 if detail_shapes.is_lean else count):
        left = a0 + k * width
        joint(mesh, face, (left, z0), (left, z1), (left + width, z1), (left + width, z0), (left - 2, z0), width=5, paint=DARK)
        pad(mesh, face, WHITE, left + 6, left + width - 6, z0 + 6, z1 - 6, 6, 3, 2.5)
        for z in (z0 + 90, z1 - 90):
            pad(mesh, face, STEEL, left + 4, left + 14, z - 32, z + 32, 4, 6, 4)
        pad(mesh, face, DARK, left + width - 52, left + width - 30, (z0 + z1) / 2 - 12, (z0 + z1) / 2 + 12, 11, 5, 3)


def warning(mesh, face, a, b):
    if not detail_shapes.is_lean:
        face.sheet(mesh, DARK, [(a - 44, b), (a + 44, b), (a, b + 78)], depth=-3.6)
        face.sheet(mesh, WARNING, [(a - 36, b + 5), (a + 36, b + 5), (a, b + 68)], depth=-4.2)
        face.sheet(mesh, DARK, [(a - 7, b + 12), (a + 9, b + 32), (a + 1, b + 32), (a + 6, b + 48), (a - 7, b + 27), (a + 1, b + 27)], depth=-4.8)


# Walls.
def wall_foot(mesh, half, level):
    """Heater along the floor, grey carpet, and the sill below the windows."""
    x = inner(FLOOR)
    if level == 1:
        for paint, a, b in ((HEATER, (x - 92, FLOOR), (x, 1462)), (CARPET, (x, 1462), (x, 1900)), (WHITE, (x, 1900), (x, 1954))):
            extrude(mesh, paint, [a, b], -half, half)
    if level:
        return
    extrude(mesh, HEATER, rounded_line([(x - 92, FLOOR), (x - 92, 1448), (x, 1466)], 60), -half, half)
    face = lining()
    face.sheet(mesh, CARPET, line(-half, half, 1466, 1884))
    extrude(mesh, WHITE, rounded_line([(x, 1884), (x - 27, 1893), (x - 27, 1948), (x, 1956)], 14, 2), -half, half)
    front = upright(x - 92)
    joint(mesh, front, (-half + 6, 1252), (half - 6, 1252), width=4)
    joint(mesh, face, (-half, 1471), (half, 1471), width=6, paint=DARK)
    joint(mesh, face, (-half, 1880), (half, 1880), width=5, paint=DARK)
    count = max(1, round(2 * half / 300))
    screws(mesh, upright(x - 27), [(-half + 2 * half * (k + 0.5) / count, 1921) for k in range(count)], 5)


def wall_sheet(mesh, half, level, holes=()):
    lining().sheet(mesh, WHITE, line(-half, half, FLOOR if level == 2 else 1954 if level else 1956, WALL_HEAD), holes, rows=() if level else BENDS[1:])
    wall_foot(mesh, half, level)


def window_lining(level, half, window):
    """Wall around a window, with its rounded frame out to the one of the outer wall."""
    mesh = FacetMesh()
    if level:
        wall_sheet(mesh, half, level, [line(-window, window, 2042, 2988)])
        if level == 1:
            reveal(mesh, lining(), line(-window, window, 2042, 2988), THICKNESS - 22, WHITE)
        return mesh
    wall_sheet(mesh, half, level, [opening_rim(mesh, lining(), WHITE, -window, window, 2042, 2988, 83, THICKNESS - 22, lip=8, rows=(2600,), proud=9, throat=6)])
    if window > 400:
        # Catch of the sliding pane, on the bar at mid height.
        bar = Face(lambda y, z, depth=0: (half_width(z) - 15 + depth, y, z), True)
        pad(mesh, bar, STEEL, -34, 34, 2490, 2520, 8, 12, 5)
    return mesh


def pillar(level, width):
    mesh = FacetMesh()
    wall_sheet(mesh, width * SCALE / 2, level)
    return mesh


def curtain(level, width):
    """Gathered curtain, seen from both sides: wide folds in its shape, narrow pleats in the relief."""
    mesh, foot, head, half = FacetMesh(), 1968, 3042, width / 2
    if level:
        for shift, look in ((-26, -1), (-20, 1)):
            facing(mesh, CURTAIN, [(inner(z) + shift, y, z) for y, z in ((-half, foot), (half, foot), (half, head), (-half, head))], (look, 0, 0))
        return mesh
    folds = round(width / 110)
    count = by_detail(4, 40) * folds
    heights = by_detail([foot, 2420, head], [foot, foot + 12, foot + 26, *range(2020, 3000, 60), 3016, 3030, head])

    def point(share, z):
        up, phase = (z - foot) / (head - foot), 2 * math.pi * folds * share
        # The folds open towards the foot, and lean a little.
        wave = (17 - 7 * up) * math.cos(phase + 0.5 * math.sin(3 * share + 2 * up))
        y = (share * 2 - 1) * half * (0.9 + 0.1 * abs(2 * up - 0.9)) + 5 * math.sin(phase) * (1 - up)
        if not detail_shapes.is_lean:
            wave += 2.2 * math.sin(phase * 5 + 1.3 * math.sin(4 * up + 9 * share)) + (1.5 if foot + 10 < z < foot + 20 else 0)
        return (inner(z) - 30 - wave, y, z)

    for low, high in zip(heights, heights[1:]):
        for k in range(count):
            a, b = k / count, (k + 1) / count
            facing(mesh, CURTAIN, [point(a, low), point(b, low), point(b, high), point(a, high)], (-1, 0, 0))
    # The same triangles from the window: the folds never cross.
    edges = [(share, look, low, high) for share, look in ((0, -1), (1, 1)) for low, high in zip(heights, heights[1:])]
    mesh.add(mesh.reversed().moved(2.5))
    for share, look, low, high in edges:
        a, b = point(share, low), point(share, high)
        facing(mesh, CURTAIN, [a, (a[0] + 2.5, *a[1:]), (b[0] + 2.5, *b[1:]), b], (0, look, 0))
    return mesh


RACK_WALL, RACK_NOSE = (1326, 3070), (905, 3168)


def rack(level):
    """Shelf of slats with a round edge, along the wall above the windows, and the rail of the curtains."""
    mesh, half = FacetMesh(), layout.MODULE / 2
    if level:
        profile = [RACK_WALL, (900, 3141), (880, 3168), (900, 3196), (1326, 3106)]
        for a, b, paint in zip(profile, profile[1:], (SLATS, ALUMINIUM, ALUMINIUM, SLATS)):
            if level == 1 or paint == SLATS:
                extrude(mesh, paint, [a, b], -half, half)
        return mesh
    # From below, around the edge, to its top.
    edge = [(RACK_NOSE[0] - 29 * math.sin(t), RACK_NOSE[1] - 29 * math.cos(t)) for t in (math.radians(10 + 160 * k / by_detail(5, 20)) for k in range(by_detail(5, 20) + 1))]
    under = [RACK_WALL, edge[0]]
    if not detail_shapes.is_lean:
        # Slats with a gap between them.
        under, count = [RACK_WALL], 19
        for k in range(count):
            a, b = ((RACK_WALL[0] + (edge[0][0] - RACK_WALL[0]) * t, RACK_WALL[1] + (edge[0][1] - RACK_WALL[1]) * t) for t in ((k + 0.12) / count, (k + 0.88) / count))
            under += [(a[0], a[1] + 9), a, ((3 * a[0] + b[0]) / 4, (3 * a[1] + b[1]) / 4 - 3), ((a[0] + 3 * b[0]) / 4, (a[1] + 3 * b[1]) / 4 - 3), b, (b[0], b[1] + 9)]
        under.append(edge[0])
    extrude(mesh, SLATS, under, -half, half)
    extrude(mesh, ALUMINIUM, edge, -half, half)
    extrude(mesh, SLATS, [edge[-1], (1326, 3106)], -half, half)
    extrude(mesh, ALUMINIUM, rounded_line([(1334, 3034), (1284, 3034), (1284, 3070), (1322, 3074)], 14, 2), -half, half)
    if not detail_shapes.is_lean:
        for y0, y1 in ((-half, -half + 2), (half - 2, half)):
            extrude(mesh, SEAM, [(x - 0.7, z) for x, z in edge], y0, y1)
    return mesh


def rack_end(level):
    """Plate at the end of a rack that stops before a wall, seen from both sides."""
    mesh = FacetMesh()
    points = [(1326, 3062), (900, 3134), (1326, 3114)]
    if level < 2:
        points[2:2] = [(868, 3168)] if level else [(902 - 36 * math.sin(t), 3168 - 36 * math.cos(t)) for t in (math.radians(20 + 140 * k / 6) for k in range(7))]
        points.insert(-1, (900, 3204))
    for look in (-1, 1):
        facing(mesh, ALUMINIUM, [(x, look * 1.5, z) for x, z in points], (0, look, 0))
    return mesh


def ceiling(level):
    """One side, from the top of the wall to the strip of the lamps."""
    mesh, half = FacetMesh(), layout.CEILING_MODULE / 2
    profile = ([ARCH[0], ARCH[3], ARCH[6], ARCH[-1]] if level == 1 else [ARCH[0], ARCH[4], ARCH[-1]] if level else ARCH) if detail_shapes.is_lean else smooth_path(ARCH, 6)
    extrude(mesh, CEILING, profile, -half, half)
    if not detail_shapes.is_lean:
        lowered = [(x - 0.6, z - 1.2) for x, z in profile]
        for y0, y1 in ((-half, -half + 7), (half - 7, half)):
            extrude(mesh, JOINT, lowered, y0, y1)
        extrude(mesh, JOINT, [(204, ARCH[-1][1] - 2), (190, ARCH[-1][1] - 1)], -half, half)
    return mesh


def ceiling_middle(level):
    """Strip between both sides, with a lamp and a grille."""
    mesh, half, top = FacetMesh(), layout.CEILING_MODULE / 2, ARCH[-1][1]
    face = bottom_face(top)
    face.sheet(mesh, CEILING, line(-190, 190, -half, half))
    if level:
        return mesh
    pad(mesh, face, PLATE, -132, 132, -52, 52, 30, 15, 12, lean=3)
    pad(mesh, face, PLATE, -142, 142, 74, 176, 24, 12, 8)
    slots(mesh, bottom_face(top - 12), -118, 118, 92, 158, 34, True)
    for x in (-186.5, 186.5):
        joint(mesh, face, (x, -half), (x, half), width=7, paint=JOINT, depth=-1)
    for y in (-half + 3, half - 3):
        joint(mesh, face, (-183, y), (183, y), width=6, paint=JOINT, depth=-1)
    return mesh


# Walls across the car.
def section(top=None):
    """Outline of the saloon, a little beyond its lining."""
    half = [(inner(FLOOR) + 8, FLOOR - 6), *((inner(z) + 8, z) for z in (*BENDS, 3112)), *((x + 2, z + 5) for x, z in ARCH[1:]), (0, ARCH[-1][1] + 5)]
    shape = Polygon(half + [(-x, z) for x, z in half[-2::-1]])
    return shape.intersection(line(-2000, 2000, FLOOR - 6, top)) if top else shape


# Glass of a leaf: its edges from the middle, its foot and its head. Then the glass beside the doors.
LEAF_GLASS = (64, 372, FLOOR + 105, 3160)
SIDE_LIGHT = (470, 832, FLOOR + 62, 3222)
CREW_GLASS = (-110, 110, 2640, 2900)


def leaves(mesh, face):
    """Both glass doors, seen from one side. Returns their holes."""
    x0, x1, z0, z1 = LEAF_GLASS
    holes = [opening_rim(mesh, face, WHITE, *across(way, x0, x1), z0, z1, 66, 17, lip=7) for way in SIDES]
    # Round plate with the handle, beside the joint of the doors.
    middle, steps = FLOOR + 1150, by_detail(6, 24)
    plate = [(-14 - 92 * math.cos(t), middle + 92 * math.sin(t)) for t in (math.pi * (k / steps - 0.5) for k in range(steps + 1))]
    face.plate(mesh, WHITE, Polygon(plate), 11)
    rear_face(-16).sheet(mesh, WHITE, plate)
    pad(mesh, face, WHITE, -46, -20, middle - 65, middle + 65, 12, 30, 9, lean=2)
    joint(mesh, face, (0, FLOOR), (0, 3240), width=14, paint=RUBBER, depth=-1)
    for way in SIDES:
        joint(mesh, face, (way * 12, FLOOR), (way * 12, 3240), width=3, depth=-1.4)
        joint(mesh, face, (way * 432, FLOOR), (way * 432, 3240), width=5, paint=DARK)
        for z in (FLOOR + 52, 3200):
            screws(mesh, face, [(way * a, z) for a in (40, 395)], 5)
    if not detail_shapes.is_lean:
        face.sheet(mesh, DARK, [(-88, middle + 20), (-72, middle + 6), (-72, middle + 15), (-54, middle + 15), (-54, middle + 25), (-72, middle + 25), (-72, middle + 34)], depth=-11.8)
    joint(mesh, face, (-430, FLOOR + 6), (430, FLOOR + 6), width=12, paint=PLATE, depth=-2)
    return holes


def header(mesh, face):
    """Beam above the doors, up to the ceiling, with its small signs."""
    shape = Sheet(HEADER, section().intersection(line(-1232, 1232, HEADER_FOOT, 3600)).buffer(-4)).outline
    points = list(shape.exterior.coords)[:-1]
    if not shape.exterior.is_ccw:
        points.reverse()
    steps = by_detail(1, 8)
    inset = lambda by: [(a * (1 - by / 1232), b + (by if b < HEADER_FOOT + 10 else -by * 0.6)) for a, b in points]
    turns = [math.pi / 2 * k / steps for k in range(steps + 1)]
    rings(mesh, face, HEADER, [(points, 0), *((inset(12 * (1 - math.cos(t))), -18 - 12 * math.sin(t)) for t in turns)])
    face.sheet(mesh, HEADER, inset(12), depth=-30)
    front = Face(lambda a, b, depth=0: face.place(a, b, depth - 30), face.is_reversed)
    screws(mesh, front, [(way * 1080, 3296) for way in SIDES], 11)
    for way in SIDES:
        joint(mesh, front, (way * 1040, 3276), (way * 1040, 3400), width=3)
    little_sign(mesh, front, -560, 3296, width=130)
    little_sign(mesh, front, 470, 3296, RED, 74)
    if not detail_shapes.is_lean:
        pad(mesh, front, RED, 560, 596, 3308, 3344, 17, 8, 6)
        pad(mesh, front, HEADER, -45, 45, 3318, 3400, 8, 4, 2)


def frame(mesh, face, a0, a1, b0, b1, sheet=POSTER):
    """Poster holder with a clipped frame."""
    pad(mesh, face, POSTER, a0, a1, b0, b1, 16, 15, 9, lean=2)
    if not detail_shapes.is_lean:
        face.sheet(mesh, sheet, line(a0 + 30, a1 - 30, b0 + 30, b1 - 30), depth=-15.4)
        joint(mesh, face, (a0 + 30, b0 + 30), (a1 - 30, b0 + 30), (a1 - 30, b1 - 30), (a0 + 30, b1 - 30), (a0 + 30, b0 + 27), width=4, depth=-15.9)


def partition(level, kind):
    """One side, which looks to the front of the car: turned, it makes the other one."""
    mesh, face = FacetMesh(), front_face(-17)
    if level == 2:
        face.sheet(mesh, WHITE, [(-1350, FLOOR), (1350, FLOOR), (1330, 3100), (1120, 3400), (-1120, 3400), (-1330, 3100)], [line(-400, 400, FLOOR + 105, 3160)] if kind != "crew" else [])
        return mesh
    if kind == "crew":
        holes = [line(*CREW_GLASS) if level else opening_rim(mesh, face, RUBBER, *CREW_GLASS, 60, 17, lip=9, proud=8)]
    else:
        holes = [line(*across(way, *LEAF_GLASS[:2]), *LEAF_GLASS[2:]) for way in SIDES] if level else leaves(mesh, face)
    if kind == "glazed":
        x0, x1, z0, z1 = SIDE_LIGHT
        holes += [line(*across(way, x0, x1), z0, z1) if level else opening_rim(mesh, face, WHITE, *across(way, x0, x1), z0, z1, 14, 17, lip=5, lean=1) for way in SIDES]
    face.sheet(mesh, WHITE, section(), holes, [(DOOR, line(-400, 400, FLOOR, 3180))] if kind == "crew" else [])
    if level:
        return mesh
    header(mesh, face)
    for way in SIDES:
        little_sign(mesh, face, way * 1010, 2100, width=130)
        joint(mesh, face, (way * 880, FLOOR), (way * 880, 3250), width=3)
        screws(mesh, face, [(way * 1200, z) for z in (1700, 2200, 2700)], 6)
    if kind == "crew":
        joint(mesh, face, (-404, FLOOR), (-404, 3184), (404, 3184), (404, FLOOR), width=7, paint=DARK)
        pad(mesh, face, STEEL, 318, 352, FLOOR + 930, FLOOR + 1120, 12, 8, 5)
        tube(mesh, STEEL, [face.place(a, FLOOR + 1060, d) for a, d in ((335, 0), (335, -42), (225, -42))], 9, 14, 6)
        little_sign(mesh, face, 0, 2950, DARK, 240, 90, "SERVICE")
    elif kind == "glazed":
        # Holder over the glass beside the doors, and its back.
        frame(mesh, face, 452, 850, 2420, 3150)
        rear_face(-16).sheet(mesh, WHITE, line(453, 849, 2421, 3149))
    else:
        # In the passage, the cupboards hide the map and the hammer.
        frame(mesh, face, -862, -470, 2260, 2980, WHITE)
        pad(mesh, face, HEADER, -1160, -1085, 2500, 2790, 10, 14, 8, lean=2)
        if not detail_shapes.is_lean:
            region = [(-720, 2330), (-600, 2380), (-540, 2500), (-580, 2640), (-540, 2780), (-620, 2900), (-740, 2880), (-800, 2760), (-760, 2620), (-800, 2480)]
            face.sheet(mesh, "z2i_map", Polygon(smooth_path([*region, region[0]], 5)[:-1]).buffer(0), depth=-16.2)
            for a, b in zip(region[::3], region[2::3]):
                joint(mesh, face, a, (-670, 2620), b, width=3, paint=RED, depth=-16.8)
            face.sheet(mesh, DARK, rounded(line(-1148, -1097, 2514, 2776), 8, 4), depth=-14.6)
            face.sheet(mesh, RED, rounded(line(-1127, -1117, 2530, 2760), 4, 3), depth=-15.2)
            face.sheet(mesh, RED, rounded(line(-1145, -1099, 2726, 2752), 6, 3), depth=-15.8)
    return mesh


def partition_glass(level, kind, is_closed=False):
    """Panes of a partition, in the plain finishes. That of the cab is a closed panel."""
    mesh = FacetMesh()
    if level == 2:
        return mesh
    grown = lambda x0, x1, z0, z1: line(x0 - 4, x1 + 4, z0 - 4, z1 + 4)
    shapes = [grown(*CREW_GLASS)] if kind == "crew" else [grown(*across(way, *LEAF_GLASS[:2]), *LEAF_GLASS[2:]) for way in SIDES]
    if kind == "glazed":
        shapes += [grown(*across(way, *SIDE_LIGHT[:2]), *SIDE_LIGHT[2:]) for way in SIDES]
    for shape in shapes:
        front_face(-1).sheet(mesh, "interior_wall" if is_closed else GLASS, shape)
        rear_face(1).sheet(mesh, "interior_wall" if is_closed else GLASS, shape)
    return mesh


def corner_post(mesh, paint, x, y, radius, z0, z1, level):
    """Round upright edge between a wall along the car at `x` and a wall across it at `y` that looks to the rear."""
    way, steps = 1 if x > 0 else -1, 1 if level else by_detail(3, 10)
    ring = [(x + way * radius * (1 - math.cos(t)), y - radius + radius * math.sin(t)) for t in (math.pi / 2 * k / steps for k in range(steps + 1))]
    for a, b in zip(ring, ring[1:]):
        facing(mesh, paint, [(*a, z0), (*b, z0), (*b, z1), (*a, z1)], (-way, 1, 0))


CUPBOARD_X = 300


def cupboard_side(level):
    """Doors of the electrical cupboard, along the aisle."""
    mesh, half, face, top = FacetMesh(), layout.CUPBOARD_LENGTH * SCALE / 2, upright(CUPBOARD_X), 3497
    face.sheet(mesh, WHITE, line(-half + 34, half - 34, FLOOR, top))
    if level == 0:
        doors_in(mesh, face, -half + 50, half - 50, FLOOR + 110, 3150, 3)
        slots(mesh, face, -half + 60, half - 100, 3210, 3420, 12)
        slots(mesh, face, -half + 60, half - 100, FLOOR + 25, FLOOR + 90, 5)
        warning(mesh, face, -half + 270, 2420)
    return mesh


def cupboard_end(level, way):
    """End of the same cupboard, towards the seats: a poster, and a grille below the ceiling."""
    mesh, face, x = FacetMesh(), rear_face(0), CUPBOARD_X + 34
    face.sheet(mesh, WHITE, section().intersection(line(*across(way, x, 2000), FLOOR, 4000)))
    corner_post(mesh, ALUMINIUM, way * CUPBOARD_X, 0, 34, FLOOR, 3497, level)
    if level:
        return mesh
    frame(mesh, face, *across(way, 400, 850), 2340, 3060, WHITE)
    little_sign(mesh, face, way * 1060, 2480, width=130)
    joint(mesh, face, (way * x, 3250), (way * 1240, 3250), width=4)
    joint(mesh, face, (way * 1180, FLOOR), (way * 1180, 3240), width=3)
    screws(mesh, face, [(way * 1120, z) for z in (1700, 2200, 3150)], 6)
    if not detail_shapes.is_lean:
        slots(mesh, face, *across(way, 400, 760), 3290, 3420, 7)
        slots(mesh, face, *across(way, 790, 1060), 3290, 3390, 6)
        for k, text in enumerate(("Voyageons ensemble", "en toute tranquillité")):
            board(mesh, face).text(-way * 625, 2460 - 38 * k, 27, text, BLUE, lift=16, is_centred=True, weight=0.02)
        for k, (a, b, paint) in enumerate(((-120, 2900, NAVY), (70, 2910, WARNING), (-30, 2770, VIOLET), (-130, 2640, "z2i_map"), (90, 2650, RED))):
            tilt = (0.15 if k % 2 else -0.13) * way
            face.sheet(mesh, paint, [(way * 625 + a + u - v * tilt, b + v + u * tilt) for u, v in ((-46, -36), (46, -36), (46, 36), (-46, 36))], depth=-16)
    return mesh


def wall_rail(mesh, face, a0, a1):
    """Level hand rail on a wall across the car."""
    z = FLOOR + 980
    tube(mesh, STEEL, [face.place(a, z, d) for a, d in ((a0, 2), (a0, -52), (a1, -52), (a1, 2))], 15, 34)
    for a in (a0, a1):
        pad(mesh, face, STEEL, a - 24, a + 24, z - 40, z + 40, 10, 5, 3)


def passage(level, way):
    """One side of the passage to the rear vestibule, half of its ceiling, and the wall that looks at the doors."""
    mesh, x, last = FacetMesh(), way * PASSAGE_HALF, PASSAGE_END
    face = Face(lambda y, z, depth=0: (x + way * depth, y, z), way > 0)
    face.sheet(mesh, WHITE, line(0, last - 34, FLOOR, LOW_CEILING + 5))
    corner_post(mesh, WHITE, x, last, 34, FLOOR - 6, LOW_CEILING + 5, level)
    end = rear_face(last)
    end.sheet(mesh, WHITE, section(LOW_CEILING + 8).intersection(line(*across(way, PASSAGE_HALF + 34, 2000), FLOOR - 6, 4000)))
    bottom_face(LOW_CEILING + 1.5).sheet(mesh, PLATE, line(*across(way, 0, PASSAGE_HALF + 4), 0, last))
    if level:
        return mesh
    wall_rail(mesh, end, way * 680, way * 1180)
    frame(mesh, end, *across(way, 700, 1160), 2380, 3040)
    if way > 0:
        doors_in(mesh, face, 30, last - 60, FLOOR + 560, 3190, 2)
        doors_in(mesh, face, 30, last - 60, FLOOR + 150, FLOOR + 540, 2)
        warning(mesh, face, 240, 2500)
        slots(mesh, face, 120, last - 160, FLOOR + 86, FLOOR + 122, 3)
        return mesh
    # Door of the toilets.
    first, second = 190, 900
    joint(mesh, face, (first, FLOOR), (first, 3170), (second, 3170), (second, FLOOR), width=8, paint=DARK)
    pad(mesh, face, STEEL, second - 72, second - 32, FLOOR + 940, FLOOR + 1140, 14, 8, 5)
    tube(mesh, STEEL, [face.place(a, FLOOR + 1070, d) for a, d in ((second - 52, 0), (second - 52, -44), (second - 160, -44))], 9, 14, 6)
    if not detail_shapes.is_lean:
        slots(mesh, face, first + 130, second - 130, FLOOR + 110, FLOOR + 240, 6)
        for z in (FLOOR + 300, 2280, 3000):
            pad(mesh, face, STEEL, first - 8, first + 8, z - 45, z + 45, 6, 7, 5)
        # Its reader looks to the right side of the car, and has the front on the right.
        words = Board(mesh, lambda a, b, depth: face.place(-a, b, depth), WHITE) if face.is_reversed else Board(mesh, face.place, WHITE)
        words.area(rounded(line(450, 640, 2650, 2800), 14, 4), BLUE, 1.2)
        words.text(545, 2690, 78, "WC", WHITE, lift=2, is_centred=True, weight=0.04)
    return mesh


def vestibule(level):
    """Left half of the lobby behind a pair of doors: posts, cover of the door gear, ceiling and hand rails."""
    mesh, half, face = FacetMesh(), VESTIBULE_HALF, lining(-4)
    extrude(mesh, WHITE, [(1352, 3226), (1222, LOW_CEILING)] if level else rounded_line([(1352, 3226), (1222, 3226), (1222, LOW_CEILING)], 24), -half, half)
    roof = bottom_face(LOW_CEILING)
    roof.sheet(mesh, PLATE, line(0, 1222, -half, half))
    radius, steps = 16, by_detail(3, 10)
    bottom_face(DOOR_TOP - 1).sheet(mesh, PLATE, line(inner(3200), half_width(DOOR_TOP) - 4, -DOOR_HALF, DOOR_HALF))
    for way in SIDES:
        if level:
            face.sheet(mesh, WHITE, line(*across(way, DOOR_HALF, half), FLOOR - 3, 3230))
            continue
        face.sheet(mesh, WHITE, line(*across(way, DOOR_HALF + radius, half), FLOOR - 3, 3230), rows=BENDS)
        # Round edge of the post towards the door.
        ring = [(DOOR_HALF + radius * (1 - math.sin(t)), radius * (1 - math.cos(t))) for t in (math.pi / 2 * k / steps for k in range(steps + 1))]
        for low, high in zip((FLOOR - 3, *BENDS), (*BENDS, 3230)):
            for (a, c), (b, d) in zip(ring, ring[1:]):
                facing(mesh, WHITE, [face.place(way * a, low, c), face.place(way * b, low, d), face.place(way * b, high, d), face.place(way * a, high, c)], (-1, -way, 0))
            # Side of the opening, out to the leaf.
            facing(mesh, PLATE, [(x, way * (DOOR_HALF - 1), z) for x, z in ((inner(low) + 4, low), (half_width(low) - 4, low), (half_width(high) - 4, high), (inner(high) + 4, high))], (0, -way, 0))
        # Rubber lip over the gap around the leaf.
        for low, high in zip((806, *BENDS), (*BENDS, DOOR_TOP - 1)):
            facing(mesh, RUBBER, [(half_width(z) - 45, way * (DOOR_HALF - shift), z) for shift, z in ((1, low), (20, low), (20, high), (1, high))], (-1, 0, 0))
        y, x = way * (DOOR_HALF + 58), inner(1750)
        tube(mesh, STEEL, [(x + 4, y, 1700), (x - 58, y, 1700), (x - 74, y, 2640), (x - 4, y, 2640)], 16, 40, 6)
        for z in (1700, 2640):
            face.stud(mesh, STEEL, y, z, [(0, 30), (8, 28)], by_detail(11, 30))
        screws(mesh, face, [(y, z) for z in (1500, 2900)], 6)
    if level:
        return mesh
    spindle(mesh, PLATE, (300, 0, LOW_CEILING), (300, 0, LOW_CEILING - 1), [(0, 92), (6, 92), (13, 84), (15, 74)], by_detail(15, 48))
    if not detail_shapes.is_lean:
        joint(mesh, roof, (0, 0), (190, 0), width=4)
        joint(mesh, roof, (410, 0), (1222, 0), width=4)
        joint(mesh, roof, (620, -half), (620, half), width=4)
        # Perforated sheet.
        for k in range(26):
            for j in range(40):
                a, b = 650 + k * 22 + 11 * (j % 2), -half + 20 + j * 31
                if abs(b) > 12:
                    roof.sheet(mesh, DARK, disc(a, b, 4.2, 2), depth=-0.6)
        screws(mesh, roof, [(a, b) for a in (60, 1180) for b in (-half + 30, half - 30)], 7)
    return mesh


def end_wall(level):
    """Inner end, with its opening to the gangway."""
    mesh, face = FacetMesh(), front_face(0)
    if level == 2:
        face.sheet(mesh, WHITE, section(LOW_CEILING + 8), [line(-GANGWAY_HALF, GANGWAY_HALF, FLOOR - 1, GANGWAY_TOP)])
        return mesh
    depth, quarter = 118, arc((GANGWAY_HALF - 70, GANGWAY_TOP - 70), 70, 0, 90, by_detail(3, 10))
    ring = [(GANGWAY_HALF, FLOOR - 4), *quarter, *((-a, b) for a, b in quarter[::-1]), (-GANGWAY_HALF, FLOOR - 4)]
    wide = [(a + math.copysign(12, a), b + (12 if b > FLOOR else 0)) for a, b in ring]
    face.sheet(mesh, WHITE, section(LOW_CEILING + 8), [Polygon(wide)])
    for a, b, c, d in zip(ring, ring[1:], wide, wide[1:]):
        for quad in ([(c, 0), (d, 0), (b, 12), (a, 12)], [(a, 12), (b, 12), (b, depth), (a, depth)]):
            points = [face.place(*point, back) for point, back in quad]
            facing(mesh, ALUMINIUM, points, (-(a[0] + b[0]), -400, 2 * 2200 - a[1] - b[1]))
    facing(mesh, TREAD, [(-572, 0, FLOOR - 4), (572, 0, FLOOR - 4), (572, depth, FLOOR - 4), (-572, depth, FLOOR - 4)], (0, 0, 1))
    if level:
        return mesh
    for way in SIDES:
        wall_rail(mesh, face, way * 700, way * 1180)
        joint(mesh, face, (way * 640, FLOOR), (way * 640, 3250), width=4)
        screws(mesh, face, [(way * 1230, z) for z in (1500, 2000, 2500, 3000)], 6)
    frame(mesh, face, 690, 1150, 2380, 3040)
    little_sign(mesh, face, -900, 2600, RED, 110, 90)
    return mesh


def tunnel(level):
    """Lining of the gangway, just inside the opening of the end wall, up to the middle of the gap between the cars."""
    mesh, last, half, top = FacetMesh(), place(CAR_END) - place(layout.TUNNEL) - 1, GANGWAY_HALF - 1.5, GANGWAY_TOP - 1.5
    side = [(half, 1224), *arc((half - 70, top - 70), 70, 0, 90, 1 if level else by_detail(3, 10))]
    for a, b, paint in ((0, last - 62, PLATE), (last - 62, last, RUBBER)):
        extrude(mesh, paint, [*side, *((-x, z) for x, z in side[::-1])], a, b)
    facing(mesh, TREAD, [(-half, 0, FLOOR - 2.5), (half, 0, FLOOR - 2.5), (half, last, FLOOR - 2.5), (-half, last, FLOOR - 2.5)], (0, 0, 1))
    if level:
        return mesh
    for way in SIDES:
        face = Face(lambda y, z, depth=0, way=way: (way * (half + depth), y, z), way > 0)
        for z in (1560, 2000):
            tube(mesh, DARK, [(way * half, 30, z + 130), (way * (half - 34), 40, z + 120), (way * (half - 34), last - 90, z + 20), (way * half, last - 78, z + 10)], 9, 16, 5)
        screws(mesh, face, [(y, z) for y in (18, last - 76) for z in range(1330, 3100, 190)], 8)
    return mesh


# Seats.
def soft(mesh, paint, profile, half_section, relief=None, spacing=5):
    """Padded skin. `profile` lists (u, z, half width, share of the depths), from the front to the back or upwards, and
    `half_section` gives (share of the half width, distance from the profile). The sculpted one is smooth, with its
    `relief(x, u, z)`."""
    lines, section_ = profile, half_section + [(-share, depth) for share, depth in half_section[::-1] if share]
    if not detail_shapes.is_lean:
        lines = [(u, z, half, fade / 60) for u, z, half, fade in resampled(smooth_path([(u, z, half, 60 * fade) for u, z, half, fade in profile], 8), spacing)]
        widest = max(row[2] for row in profile)
        section_ = [(x / widest, depth) for x, depth in resampled(smooth_path([(share * widest, depth) for share, depth in section_], 8), spacing)]
    skin = []
    for index, (u, z, half, fade) in enumerate(lines):
        before, after = lines[max(index - 1, 0)], lines[min(index + 1, len(lines) - 1)]
        length = math.dist(before[:2], after[:2])
        normal = (after[1] - before[1]) / length, (before[0] - after[0]) / length
        ring = []
        for share, depth in section_:
            reach = depth * fade + (relief(share * half, u, z) if relief and not detail_shapes.is_lean else 0)
            ring.append((share * half, u + normal[0] * reach, z + normal[1] * reach))
        skin.append(ring)
    quads, outwards = [], 0
    for first, second in zip(skin, skin[1:]):
        centre = [sum(axis) / (2 * len(first)) for axis in zip(*first, *second)]
        for k in range(len(first) - 1):
            quad = [first[k], first[k + 1], second[k + 1], second[k]]
            outwards += dot(cross(subtract(quad[2], quad[0]), subtract(quad[3], quad[1])), subtract(quad[0], centre))
            quads.append(quad)
    for quad in quads:
        middle = [sum(axis) / 4 for axis in zip(*quad)]
        mesh.patch(paint(*middle) if callable(paint) else paint, quad if outwards > 0 else quad[::-1])


def groove(distance, width=3.0, depth=3.5):
    return -depth * math.exp(-((distance / width) ** 2))


def piping(x, edge=205):
    return -groove(abs(x) - edge, 4, 2.2)


def wrinkles(x, z, strength=1.0):
    return strength * 0.9 * math.sin(x * 0.031 + 2.1 * math.sin(z * 0.017)) * math.sin(z * 0.043 + 1.3 * math.sin(x * 0.02))


F = FLOOR
BACK = [(36, F + 398, 178, 1), (28, F + 426, 207, 1), (-27, F + 700, 214, 1), (-84, F + 958, 216, 1), (-94, F + 976, 190, 1)]
BACK_SECTION = [(0.9, -66), (1, -20), (0.93, 4), (0.74, 9), (0, -2)]
HEAD = [(-94, F + 950, 206, 0.9), (-66, F + 984, 222, 1), (-80, F + 1086, 225, 1), (-112, F + 1150, 216, 0.9), (-152, F + 1175, 200, 0.55), (-198, F + 1180, 172, 0.05)]
HEAD_SECTION = [(0.92, -72), (1, -14), (0.93, 20), (0.74, 22), (0, 2)]
CUSHION = [(440, F + 335, 200, 1), (462, F + 392, 209, 1), (426, F + 442, 212, 1), (20, F + 428, 210, 1), (-70, F + 408, 176, 1)]
CUSHION_SECTION = [(0.86, -74), (1, -22), (0.93, -3), (0.7, 2), (0, -7)]
SHELL_LINE = [(390, F + 336, 150, 0.5), (-50, F + 304, 176, 1), (-116, F + 450, 184, 1), (-146, F + 700, 201, 1), (-192, F + 1100, 213, 0.9), (-203, F + 1142, 207, 0.8), (-204, F + 1166, 194, 0.5), (-199, F + 1184, 172, 0.3), (-160, F + 1171, 168, 0)]
SHELL_SECTION = [(1, 84), (1, 30), (0.93, 6), (0.74, 0)]


def back_relief(x, u, z):
    """Two seams up the back, one across it, and the piping along the edges."""
    side = 148 - (z - F - 420) * 0.05
    return groove(abs(x) - side) + (groove(z - F - 655) if abs(x) < side else 0) + wrinkles(x, z) + piping(x)


def cushion_relief(x, u, z):
    return (groove(abs(x) - 150) if z > F + 400 else groove(z - F - 385)) + wrinkles(x, u, 1.3) + piping(x)


def head_relief(x, u, z):
    """Stitched oval in the middle of the head rest."""
    return groove((math.hypot(x / 158, (z - F - 1072) / 74) - 1) * 90, 2.5, 2.5) + wrinkles(x * 1.6, z * 1.6, 0.6)


def shell_relief(x, u, z):
    """Hollow around the flap, and the pocket below it."""
    if u > 0 or z < F + 340:
        return 0
    edge = lambda inside: 1 / (1 + math.exp(-max(min(inside / 2.5, 40), -40)))
    return (9 if z > F + 560 else 12) * edge(118 + (z - F - 400) * 0.06 - abs(x)) * edge(F + 930 - z) * edge(z - F - 385)


def strip(mesh, paint, half, profile):
    """Plain sheet across a seat along (u, z) points, for the reduced levels. Its visible side is on the left, towards the passenger
    when the points go up."""
    for (u0, z0), (u1, z1) in zip(profile, profile[1:]):
        facing(mesh, paint, [(-half, u0, z0), (half, u0, z0), (half, u1, z1), (-half, u1, z1)], (0, z1 - z0, u0 - u1))


def seat(level, is_first):
    """Moulded shell with its flap."""
    mesh = FacetMesh()
    if level == 2:
        # The back seen from the side.
        facing(mesh, SHELL, [(-2, u, z) for u, z in ((-196, F + 1180), (-62, F + 322), (8, F + 322), (-120, F + 1180))], (-1, 0, 0))
        return mesh
    if level:
        strip(mesh, SHELL, 205, [(-190, F + 1188), (-116, F + 450), (-62, F + 300), (390, F + 336)])
        for side in SIDES:
            facing(mesh, SHELL, [(side * 205, u, z) for u, z in ((-70, F + 330), (-44, F + 440), (-124, F + 1160), (-190, F + 1170))], (side, 0, 0))
        return mesh
    soft(mesh, SHELL, SHELL_LINE, SHELL_SECTION, shell_relief)
    # Flap of the folding table, on the slope of the back.
    slope = lambda z: -116 - 30 * (z - F - 450) / 250 if z < F + 700 else -146 - 38 * (z - F - 700) / 360
    face, flap = Face(lambda x, z, depth=0: (x, slope(z) + depth, z)), []
    for a, b, start in ((94, F + 642, -90), (112, F + 885, 0), (-112, F + 885, 90), (-94, F + 642, 180)):
        flap += arc((a, b), 20, start, start + 90, by_detail(1, 10))
    inset = [(a * 0.965, F + 763 + (b - F - 763) * 0.97) for a, b in flap]
    rings(mesh, face, FLAP, [(flap, 2), (inset, -7)])
    face.sheet(mesh, FLAP, inset, depth=-7)
    # Bar that holds papers over the pocket.
    bar = by_detail([(F + 530, 4), (F + 534, -24), (F + 558, -24), (F + 562, 4)], rounded_line([(F + 530, 4), (F + 532, -26), (F + 560, -26), (F + 562, 4)], 12))
    for (z0, d0), (z1, d1) in zip(bar, bar[1:]):
        facing(mesh, SHELL, [face.place(x, z, d) for x, z, d in ((-128, z0, d0), (128, z0, d0), (128, z1, d1), (-128, z1, d1))], (0, -1, (z0 + z1) / 2 - F - 546))
    for side in SIDES:
        facing(mesh, SHELL, [face.place(side * 128, z, d) for z, d in bar], (side, 0, 0))
    joint(mesh, face, (-106, F + 614), (106, F + 614), width=4, paint=DARK, depth=-3)
    if not detail_shapes.is_lean:
        pad(mesh, face, DARK, -16, 16, F + 640, F + 652, 5, 9, 2)
    if is_first:
        # Foot rest for the passenger behind.
        strip(mesh, RUBBER, 120, [(-250, F + 84), *rounded_line([(-250, F + 112), (-330, F + 92), (-330, F + 62)], 9, 2), (-250, F + 84)])
        strip(mesh, SHELL, 20, [(-96, F + 304), (-262, F + 92)])
        strip(mesh, SHELL, 20, [(-258, F + 88), (-92, F + 300)])
    return mesh


def head(level):
    """Head rest of the second class, in smooth imitation leather."""
    mesh = FacetMesh()
    if level == 2:
        mesh.polygon(NAVY, [(-200, -70, F + 980), (-200, -120, F + 1170), (200, -95, F + 1075)])
    elif level:
        strip(mesh, NAVY, 214, [(-60, F + 965), (-90, F + 1160), (-190, F + 1190)])
    else:
        soft(mesh, NAVY, HEAD, HEAD_SECTION, head_relief)
    return mesh


def cushions(level, is_first):
    mesh, cloth = FacetMesh(), YELLOW if is_first else VIOLET
    if level == 2:
        # Turned a little, so that the back also shows from the side.
        facing(mesh, cloth, [(x, u, z) for x, u, z in ((-210, -110, F + 430), (210, 30, F + 430), (210, -60, F + 1180), (-210, -190, F + 1180))], (0, 1, 0))
        facing(mesh, cloth, [(x, u, F + 440) for x, u in ((-210, 10), (210, 10), (210, 440), (-210, 440))], (0, 0, 1))
        return mesh
    if level:
        strip(mesh, cloth, 210, [(440, F + 335), (452, F + 438), (20, F + 424), (-84, F + 972)] + ([(-90, F + 1160), (-186, F + 1190)] if is_first else []))
        for side in SIDES:
            facing(mesh, cloth, [(side * 210, u, z) for u, z in ((440, F + 335), (452, F + 438), (20, F + 424), (-20, F + 330))], (side, 0, 0))
        return mesh
    soft(mesh, cloth, BACK, BACK_SECTION, back_relief)
    soft(mesh, cloth, CUSHION, CUSHION_SECTION, cushion_relief)
    if is_first:
        # Its white cloth is laid over the top.
        is_napkin = lambda x, z: abs(x) < 88 and z > F + 1010 - 6 * math.sin(x * 0.05)
        soft(mesh, lambda x, u, z: NAPKIN if is_napkin(x, z) else cloth, HEAD, HEAD_SECTION, lambda x, u, z: wrinkles(x, z, 0.8) + (1.8 + 1.2 * math.sin(x * 0.11) if is_napkin(x, z) else 0))
    return mesh


# Place along the arm, how far it drops, half width and half height.
ARM = [(-64, 0, 16, 17), (70, 3, 18, 23), (262, 12, 17, 20), (306, 17, 12, 13)]


def arm_rings(rows, turns, grow=0):
    return [[((width + grow) * math.cos(t), u, F + 642 - drop + (height + grow) * math.sin(t)) for t in turns] for u, drop, width, height in rows]


def arm(level, is_first):
    """Arm on a round hub, with a padded top and a white tip."""
    mesh, top = FacetMesh(), SHELL if is_first else NAVY
    if level == 2:
        mesh.polygon(top, [(0, -40, F + 655), (0, 300, F + 630), (0, -40, F + 625)])
        return mesh
    if level:
        facing(mesh, top, [(-18, -50, F + 664), (18, -50, F + 664), (14, 300, F + 640), (-14, 300, F + 640)], (0, 0, 1))
        for side in SIDES:
            facing(mesh, SHELL, [(side * 18, -60, F + 610), (side * 18, 300, F + 612), (side * 18, 300, F + 640), (side * 18, -60, F + 664)], (side, 0, 0))
        return mesh
    sides = by_detail(6, 32)
    rows = arm_rings(by_detail(ARM, smooth_path(ARM, 8)), [2 * math.pi * (k + 0.5) / sides for k in range(sides)])
    for a, b in zip(rows, rows[1:]):
        for k in range(sides):
            j = (k + 1) % sides
            out = ((a[k][0] + a[j][0]) / 2, 0.01, math.sin(2 * math.pi * (k + 1) / sides) * 20)
            facing(mesh, top if out[2] > 6 and b[k][1] < 266 else SHELL, [a[k], a[j], b[j], b[k]], out)
    facing(mesh, SHELL, rows[-1], (0, 1, 0))
    hub = by_detail([(-19, 0), (-19, 35), (19, 35), (19, 0)], [(-19, 0), (-19, 30), (-16, 36), (-12, 38), (12, 38), (16, 36), (19, 30), (19, 0)])
    spindle(mesh, SHELL, (0, -60, F + 628), (1, -60, F + 628), hub, by_detail(7, 36))
    return mesh


def arm_pad(level):
    """Yellow cloth over an arm of the first class."""
    mesh = FacetMesh()
    if level:
        facing(mesh, YELLOW, [(-17, -44, F + 667), (17, -44, F + 667), (14, 262, F + 655), (-14, 262, F + 655)], (0, 0, 1))
        return mesh
    steps = by_detail(4, 20)
    turns = [math.radians(4 + 172 * k / steps) for k in range(steps + 1)]
    rows = arm_rings(by_detail(ARM, smooth_path(ARM, 10))[: by_detail(3, 21)], turns, 3)
    # It is sewn down at its front end.
    rows += [[(x, u + 5, z) for x, u, z in ring] for ring in arm_rings([ARM[2]], turns, -2)]
    for a, b in zip(rows, rows[1:]):
        for k in range(steps):
            facing(mesh, YELLOW, [a[k], a[k + 1], b[k + 1], b[k]], ((a[k][0] + a[k + 1][0]) / 2, 0, 6))
    return mesh


def seat_stand(level):
    """Foot near the aisle and beam to the wall, for two seats. The same from both ends."""
    mesh = FacetMesh()
    if level == 2:
        mesh.polygon(SHELL, [(500, -60, F), (500, 60, F), (500, 0, F + 290)])
        return mesh
    half = [(102, 0), (88, 20), (48, 110), (52, 220), (84, 296)]
    half = [half[0], half[2], half[4]] if level else by_detail(half, smooth_path(half, 6))
    for x, look in ((530, 1), (482, -1)):
        # In quarters: the outline is hollow.
        for (y0, z0), (y1, z1) in zip(half, half[1:]):
            facing(mesh, SHELL, [(x, -y0, F + z0), (x, y0, F + z0), (x, y1, F + z1), (x, -y1, F + z1)], (look, 0, 0))
    for (y0, z0), (y1, z1) in zip(half, half[1:]):
        for side in SIDES:
            facing(mesh, SHELL, [(482, side * y0, F + z0), (530, side * y0, F + z0), (530, side * y1, F + z1), (482, side * y1, F + z1)], (0, side, 0))
    beam = [(-36, F + 292), (0, F + 246), (36, F + 292)] if level else rounded_line([(-36, F + 292), (-36, F + 246), (36, F + 246), (36, F + 292)], 12, 1)
    for (y0, z0), (y1, z1) in zip(beam, beam[1:] + beam[:1]):
        facing(mesh, PLATE, [(530, y0, z0), (530, y1, z1), (1262, y1, z1), (1262, y0, z0)], (0, (y0 + y1) / 2, (z0 + z1) / 2 - F - 270))
    return mesh


def table(level):
    """Table with round ends between two rows, on one foot."""
    mesh, top, x0, x1, half = FacetMesh(), F + 724, 352, 1236, 205
    if level:
        mesh.box(TABLE, (x0, x1), (-half, half), (top - 28, top), without=("bottom", "right", "left") if level == 2 else ("left",))
        return mesh
    pad(mesh, top_face(top - 30), TABLE, x0, x1, -half, half, 110, 30, 13, lean=4, soft_steps=2)
    mesh.polygon(DARK, [(x, y, top - 30) for x, y in outline(x0, x1, -half, half, 110, 4)][::-1])
    foot = [(0, 150), (10, 148), (26, 60), (60, 42), (600, 38), (694, 90)]
    spindle(mesh, SHELL, (700, 0, F), (700, 0, F + 1), by_detail(foot, smooth_path(foot, 4)), by_detail(11, 40), is_open=True)
    joint(mesh, top_face(top), (x0 + 30, 0), (x1 - 20, 0), width=5, paint=DARK)
    return mesh


# The bench stands clear of the curtains.
WALL, BENCH_GAP, BENCH_HALF = HALF_WIDTH - THICKNESS, 54, 860


def towards_aisle(mesh, wall):
    """A seat that looked to the rear, now with its back to the wall."""
    return mesh.mapped(lambda point: (wall - point[1], point[0], point[2]))


def bench_cloth(level):
    """One of the two lengths of the bench: cushion and leaning back."""
    mesh, half = FacetMesh(), BENCH_HALF / 2 - 4
    if level:
        strip(mesh, VIOLET, half, [(470, F + 330), (470, F + 450), (100, F + 430), (36, F + 860)])
        for side in SIDES:
            facing(mesh, VIOLET, [(side * half, u, z) for u, z in ((100, F + 430), (20, F + 330), (470, F + 330), (470, F + 450))], (side, 0, 0))
        return towards_aisle(mesh, WALL - BENCH_GAP)
    seat_line = [(440, F + 318, half, 1), (478, F + 372, half, 1), (446, F + 444, half, 1), (280, F + 452, half, 1), (40, F + 428, half, 1)]
    back_line = [(118, F + 424, half, 1), (96, F + 580, half, 1), (66, F + 790, half, 1), (40, F + 852, half, 0.8), (8, F + 866, half, 0.1)]
    for profile in (seat_line, back_line):
        soft(mesh, VIOLET, profile, [(0.94, -72), (1, -66), (1, -16), (0.965, 0), (0, 0)], lambda x, u, z: wrinkles(x * 0.7, z + u, 1.2) + piping(x, half - 6))
    # Seen from the window.
    facing(mesh, VIOLET, [(-half + 20, 7, F + 440), (half - 20, 7, F + 440), (half - 20, 7, F + 860), (-half + 20, 7, F + 860)], (0, -1, 0))
    return towards_aisle(mesh, WALL - BENCH_GAP)


def bench(level):
    """Frame and feet of the bench."""
    mesh, back = FacetMesh(), WALL - BENCH_GAP
    if level:
        mesh.box(SHELL, (back - 440, back - 96), (-BENCH_HALF + 10, BENCH_HALF - 10), (F + 290, F + 345), without=("top", "left", "front", "rear"))
        return mesh
    frame_ = rounded_line([(WALL - 12, F + 292), (back - 440, F + 292), (back - 440, F + 350)], 20)
    extrude(mesh, SHELL, frame_, -BENCH_HALF + 8, BENCH_HALF - 8)
    for side in SIDES:
        facing(mesh, SHELL, [(x, side * (BENCH_HALF - 8), z) for x, z in [*frame_[:-1], (back - 440, F + 392), (WALL - 12, F + 392)]], (0, side, 0))
    # Curved feet.
    front = smooth_path([(back - 430, F), (back - 372, F + 120), (back - 330, F + 292)], by_detail(2, 10))
    for y in (-620, 0, 620):
        for (xa, za), (xb, zb) in zip(front, front[1:]):
            for look in SIDES:
                facing(mesh, SHELL, [(xa, y + look * 26, za), (xa + 64, y + look * 26, za), (xb + 64, y + look * 26, zb), (xb, y + look * 26, zb)], (0, look, 0))
                shift = 0 if look < 0 else 64
                facing(mesh, SHELL, [(xa + shift, y - 26, za), (xa + shift, y + 26, za), (xb + shift, y + 26, zb), (xb + shift, y - 26, zb)], (look, 0, 0))
    return mesh


def folding(level):
    """Folded seat on its post: the raised pan, the frame of the back and the box below."""
    mesh, wall = FacetMesh(), WALL - 96
    if level:
        mesh.box(SHELL, (-165, 165), (40, 230), (F, F + 420), without=("bottom", "front"))
        strip(mesh, SHELL, 180, [(282, F + 430), (216, F + 842)])
        return towards_aisle(mesh, wall)
    front = Face(lambda x, z, depth=0: (x, 30 - depth, z), True)
    pad(mesh, front, SHELL, -165, 165, F, F + 418, 14, 200, 14, lean=2, soft_steps=2)
    pad(mesh, Face(lambda x, z, depth=0: (x, 2 - depth, z), True), SHELL, -182, 182, F + 396, F + 880, 34, 40, 12, lean=3, soft_steps=2)
    front_face(2).sheet(mesh, SHELL, line(-178, 178, F + 400, F + 876))
    mesh.prism(DARK, "x", [(24, F + 426), (196, F + 426), (150, F + 842), (30, F + 868)], (-146, 146))
    # The pan leans back against the cushion.
    pan = Face(lambda x, z, depth=0: (x, 232 - (z - F - 430) * 0.16 - depth, z), True)
    pad(mesh, pan, SHELL, -182, 182, F + 430, F + 842, 34, 50, 18, lean=3, soft_steps=2)
    joint(mesh, pan, (-150, F + 470), (150, F + 470), (150, F + 805), (-150, F + 805), (-150, F + 468), width=4, depth=-50.6)
    screws(mesh, pan, [(0, F + 825)], 8)
    return towards_aisle(mesh, wall)


def folding_cloth(level):
    """Its back and its cushion, pressed together."""
    mesh, wall = FacetMesh(), WALL - 96
    if level:
        strip(mesh, VIOLET, 170, [(98, F + 440), (100, F + 800), (50, F + 888)])
        return towards_aisle(mesh, wall)
    edge, relief = [(1, -56), (1, -14), (0.94, 0), (0, 0)], lambda x, u, z: wrinkles(x, z)
    soft(mesh, VIOLET, [(98, F + 440, 170, 1), (100, F + 800, 172, 1), (90, F + 862, 168, 0.9), (50, F + 888, 150, 0.2)], edge, relief)
    # The cushion looks back to it, on the pan.
    cushion = FacetMesh()
    soft(cushion, VIOLET, [(-130, F + 444, 170, 1), (-110, F + 790, 172, 1), (-122, F + 832, 168, 0.9), (-162, F + 850, 150, 0.2)], edge, relief)
    return towards_aisle(mesh.add(cushion.half_turned()), wall)


# Room of the crew.
def crew_lining(level, car):
    """Around the window of the service door."""
    window = translate(crew_window(car).buffer(-18), -place(sum(SERVICE_DOOR[car][:2]) / 2 + (5 if car == "m" else 0)))
    a0, b0, a1, b1 = window.bounds
    mesh, face, half = FacetMesh(), lining(), layout.LININGS[f"window_crew_{car}"] * SCALE
    hole = line(a0, a1, b0, b1) if level else opening_rim(mesh, face, WHITE, a0, a1, b0, b1, 67, THICKNESS - 22, lip=8, rows=(2600,), proud=9, throat=8)
    face.sheet(mesh, WHITE, line(-half, half, FLOOR, WALL_HEAD), [hole], rows=() if level else BENDS)
    joint(mesh, face, (-half + 6, FLOOR), (-half + 6, 3080), (half - 6, 3080), (half - 6, FLOOR), width=7, paint=DARK)
    # Ends of the heaters beside the door.
    x = inner(FLOOR)
    for side in SIDES if level < 2 else ():
        facing(mesh, HEATER, [(a, side * (half - 1), z) for a, z in ((x + 6, FLOOR), (x - 96, FLOOR), (x - 96, 1452), (x + 6, 1470))], (0, -side, 0))
    if level == 0:
        pad(mesh, face, STEEL, half - 74, half - 44, 1880, 1960, 8, 10, 6)
    return mesh


def crew_cabinet(level):
    """Metal cabinet for the tools, along the wall."""
    mesh, x = FacetMesh(), inner(FLOOR) - 92
    if level:
        mesh.box(DOOR, (x - 328, x), (-330, 330), (F, F + 980), without=("bottom", "left"))
        return mesh
    pad(mesh, upright(x), DOOR, -330, 330, F, F + 980, 14, 328, 14, lean=2, soft_steps=2)
    front = upright(x - 328)
    for a in (-300, 0, 300):
        joint(mesh, front, (a, F + 30), (a, F + 950), width=4, paint=DARK)
    for a in (-60, 60):
        pad(mesh, front, STEEL, a - 9, a + 9, F + 500, F + 610, 7, 14, 7)
    return mesh


# Floors.
def studs(mesh, x0, x1, y0, y1, z, rows, inside=lambda x, y: True):
    """Rubber floor with rounded studs, one row out of two moved by half a step."""
    face, pitch = top_face(z), 62
    for row in range(rows):
        y = y0 + (y1 - y0) * (row + 0.5) / rows
        for k in range(math.ceil((x1 - x0) / pitch) + 1):
            x = x0 + pitch * (k + 0.5 * (row % 2))
            if x0 + 26 < x < x1 - 26 and inside(x, y):
                pad(mesh, face, "z2i_studs", x - 24, x + 24, y - 15, y + 15, 11, 2.4, 2)


def floor(level, is_first):
    mesh, half, edge = FacetMesh(), layout.MODULE / 2, inner(FLOOR) - 60
    top_face(FLOOR).sheet(mesh, "z2i_lino" if is_first else "z2i_studs", line(-edge, edge, -half, half))
    if is_first:
        for x in (-690, 690):
            joint(mesh, top_face(FLOOR), (x, -half), (x, half), width=2.5, depth=-0.4)
    elif not detail_shapes.is_lean:
        studs(mesh, -edge, edge, -half, half, FLOOR, 18)
    return mesh


def vestibule_floor(level):
    """Left half: the landing, then two steps down to the door between closed cheeks."""
    mesh, half, z, first = FacetMesh(), VESTIBULE_HALF, FLOOR - 3, 786
    top_face(z).sheet(mesh, "z2i_studs", line(0, 1356, -half, half).difference(line(first, 1500, -DOOR_HALF, DOOR_HALF)))
    for side in SIDES:
        # Up to the floors beside it.
        facing(mesh, PLATE, [(0, side * 644, z), (1356, side * 644, z), (1356, side * 644, FLOOR), (0, side * 644, FLOOR)], (0, -side, 0))
    stairs = []
    for x, high, low in ((first, z, 1085), (1068, 1085, 945), (1322, 945, 806)):
        nose = [(x, high), (x + 14, high), (x + 14, high - 30), (x + 4, high - 34), (x + 4, low)]
        stairs += [nose[0], nose[1], nose[-1]] if level else rounded_line(nose, 8, 2)
    stairs.append((1398, 806))
    for (x0, z0), (x1, z1) in zip(stairs, stairs[1:]):
        facing(mesh, TREAD, [(x0, -DOOR_HALF, z0), (x1, -DOOR_HALF, z1), (x1, DOOR_HALF, z1), (x0, DOOR_HALF, z0)], (z0 - z1, 0, x1 - x0))
    for side in SIDES:
        facing(mesh, PLATE, [(first, side * (DOOR_HALF - 1), 800), (1400, side * (DOOR_HALF - 1), 800), (1400, side * (DOOR_HALF - 1), z), (first, side * (DOOR_HALF - 1), z)], (0, -side, 0))
    if not detail_shapes.is_lean:
        studs(mesh, 0, 1356, -half, half, z, 27, lambda x, y: x < first - 46 or abs(y) > DOOR_HALF + 20)
        # Chequer plate.
        for x0, count, height in ((830, 7, 1085), (1100, 7, 945)):
            for k in range(count):
                for j in range(34):
                    x, y, tilt = x0 + 30 * k + 15 * (j % 2), -DOOR_HALF + 20 + j * 31.5, 9 if (k + j) % 2 else -9
                    top_face(height).plate(mesh, TREAD, LineString([(x - 2, y - tilt), (x + 2, y + tilt)]).buffer(3.2), 2.5)
    return mesh


CLOTH = {
    "cushions_first": partial(cushions, is_first=True),
    "cushions_second": partial(cushions, is_first=False),
    "arm_first_pad": arm_pad,
    "bench_cloth": bench_cloth,
    "folding_cloth": folding_cloth,
    "curtain": partial(curtain, width=440),
    "curtain_single": partial(curtain, width=270),
}
HARD = {
    "window": partial(window_lining, half=layout.LININGS["window"] * SCALE, window=(WINDOW / 2 - 42) * SCALE),
    "window_narrow": partial(window_lining, half=layout.LININGS["window_narrow"] * SCALE, window=(NARROW / 2 - 42) * SCALE),
    **{f"window_crew_{car}": partial(crew_lining, car=car) for car in CARS},
    **{name: partial(pillar, width=width) for name, width in layout.PILLARS},
    "rack": rack,
    "rack_end": rack_end,
    "ceiling": ceiling,
    "ceiling_middle": ceiling_middle,
    **{f"partition_{kind}": partial(partition, kind=kind) for kind in ("glazed", "end", "crew")},
    "cupboard_side": cupboard_side,
    "cupboard_end_left": partial(cupboard_end, way=1),
    "cupboard_end_right": partial(cupboard_end, way=-1),
    "passage_cupboards": partial(passage, way=1),
    "passage_toilets": partial(passage, way=-1),
    "vestibule": vestibule,
    "end_wall": end_wall,
    "tunnel": tunnel,
    "seat_first": partial(seat, is_first=True),
    "seat_second": partial(seat, is_first=False),
    "arm_first": partial(arm, is_first=True),
    "arm_second": partial(arm, is_first=False),
    "head_second": head,
    "seat_stand": seat_stand,
    "table": table,
    "bench": bench,
    "folding": folding,
    "crew_cabinet": crew_cabinet,
}
FLOORS = {"floor_first": partial(floor, is_first=True), "floor_second": partial(floor, is_first=False), "vestibule_floor": vestibule_floor}
# Painted units of saloon_layout.py.
NODES = {"interior_z7300_cloth": CLOTH, "interior_z7300_hard": HARD, "interior_z7300_floor": FLOORS}


def saloon(level, car):
    """Glass of the partitions and every lamp, in plain finishes, and the closet behind the window of the passage."""
    mesh = FacetMesh()
    for s, kind in layout.PARTITIONS[car]:
        mesh.add(partition_glass(level, kind, s == layout.PARTITIONS[car][0][0]).moved(y=place(s)))
    # Front of the cupboard, behind the glass of the partition.
    way, middle = layout.CUPBOARDS[car]
    y = place(middle - layout.CUPBOARD_LENGTH / 2) + 2
    facing(mesh, "interior_wall", [(way * x, y, z) for x, z in ((CUPBOARD_X, FLOOR), (1350, FLOOR), (1326, 3110), (1200, 3350), (CUPBOARD_X, 3480))], (0, -1, 0))
    facing(mesh, "interior_wall", [(way * CUPBOARD_X, a, z) for a, z in ((y, FLOOR), (y + 32, FLOOR), (y + 32, 3497), (y, 3497))], (-way, 0, 0))
    under = lambda x: RACK_WALL[1] + (RACK_WALL[0] - x) * 71 / 426
    for way in SIDES:
        for first, last in layout.RACKS[car]:
            stops = [place(first) + 24, place(last) - 24]
            side, middle = layout.CUPBOARDS[car]
            if way == side and first < middle < last:
                stops[1:1] = [place(middle - layout.CUPBOARD_LENGTH / 2), place(middle + layout.CUPBOARD_LENGTH / 2)]
            for y0, y1 in zip(stops[::2], stops[1::2]):
                # Glow behind the slats, along the wall.
                facing(mesh, LIGHT, [(way * x, y, under(x) - 6) for x, y in ((1284, y0), (1256, y0), (1256, y1), (1284, y1))], (0, 0, -1))
    if level == 2:
        return mesh
    for y in layout.lamps(car):
        bottom_face(ARCH[-1][1] - 17).sheet(mesh, LIGHT, Polygon(outline(-102, 102, y - 29, y + 29, 20, 3)))
    for doors in DOORS[car]:
        for x in (-300, 300):
            bottom_face(LOW_CEILING - 16).sheet(mesh, LIGHT, disc(x, place(sum(doors) / 2), 68, 4))
    if car == "r":
        first, last, wall, top = place(layout.PASSAGES["r"]) + 85, place(layout.PASSAGES["r"]) + PASSAGE_END - 40, PASSAGE_HALF + 30, 3120
        facing(mesh, "interior_wall", [(wall, first, FLOOR), (wall, last, FLOOR), (wall, last, top), (wall, first, top)], (1, 0, 0))
        facing(mesh, "interior_wall", [(wall, first, top), (1330, first, top), (1330, last, top), (wall, last, top)], (0, 0, -1))
        for y, look in ((first, 1), (last, -1)):
            facing(mesh, "interior_wall", [(wall, y, FLOOR), (1356, y, FLOOR), (1330, y, top), (wall, y, top)], (0, look, 0))
    return mesh


def side_glass(level, car):
    """Panes of the sides. The white one of the toilets is a finish of its own."""
    mesh = FacetMesh()
    for way in SIDES:
        face = Face(lambda y, z, depth=0, way=way: (way * (half_width(z) - depth), y, z), way < 0)
        for a, b, kind in openings(car, way):
            pane = window_shape(a, b, 44)
            face.sheet(mesh, "z2_opal" if kind == "opal" else GLASS, pane, depth=26, rows=BENDS[1:])
        face.sheet(mesh, GLASS, crew_window(car).buffer(-20), depth=28, rows=BENDS[1:])
    return mesh


def door_glass(level, car, which, way):
    """Pane of a door leaf, in its axes."""
    from .car_body import DOOR_ORIGIN

    mesh = FacetMesh()
    s0, s1 = DOORS[car][which]
    pane = rounded(along(s0 + 240, s1 - 240, 1990, 3010), 105, finely(3, 7)).buffer(-18)
    for depth, is_reversed in ((28, way < 0), (30, way > 0)):
        Face(lambda y, z, inwards=0: (way * (half_width(z) - depth - inwards), y, z), is_reversed).sheet(mesh, GLASS, pane, rows=BENDS[1:])
    return mesh.moved(*(-value for value in DOOR_ORIGIN(car, which, way)))
