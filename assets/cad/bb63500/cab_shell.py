"""Cab seen from outside: walls, windows, roof with its visors, exhaust stacks, horns and doors."""

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, rod, spindle, tube
from .dimensions import *
from .surfaces import *

ORANGE, BROWN, WHITE, ROOF, RUBBER, GLASS, SHADOW = "shunter_orange", "shunter_brown", "shunter_white", "shunter_roof", "window_rubber", "shunter_glass", "deep_shadow"
BANDS = [(BROWN, PLATFORM, BROWN_BOTTOM), (ORANGE, BROWN_BOTTOM, CAB_BROWN), (BROWN, CAB_BROWN, 2900), (WHITE, 2900, CAB_WHITE), (BROWN, CAB_WHITE, 4000)]
SIDE_WINDOWS = ((3010, 3690), (3722, 4402))
SIDE_WINDOW_HEIGHTS = (2985, 3605)
STACKS = {1: (635, 880), -1: (680, 860)}
# The doors are on a diagonal: the right of the front wall, the left of the rear one.
DOOR = (885, 1385)
RECESS = 26


def side_windows(grow=0):
    low, high = SIDE_WINDOW_HEIGHTS
    return [rounded(line(a - grow, b + grow, low - grow, high + grow), 85 + grow, finely(3, 6)) for a, b in SIDE_WINDOWS]


def end_windows(grow=0):
    """Panes beside the hood, then the wide window over it."""
    pane = [(905 - grow, 2862 - grow), (1326 + grow, 2862 - grow), (1232 + grow, 3450 + grow), (905 - grow, 3450 + grow)]
    steps = finely(3, 6)
    left = rounded(Sheet(GLASS, pane).outline, 105 + grow, steps)
    right = rounded(Sheet(GLASS, [(-x, z) for x, z in pane[::-1]]).outline, 105 + grow, steps)
    arch = lambda x: 3706 - 78 * (x / 610) ** 2 + grow
    top = [(x, arch(x)) for x in (610 + grow, 420, 210, 0, -210, -420, -610 - grow)]
    middle = rounded(Sheet(GLASS, [(-610 - grow, 3315 - grow), (610 + grow, 3315 - grow), *top]).outline, 75 + grow, steps)
    return [left, right, middle]


def leaning(side):
    """Side wall: upright, then leaning above the belt."""
    return Face(lambda y, z, depth=0: (side * (cab_half_width(z) - depth), y, z), side < 0)


def glaze(mesh, face, windows, grown, rows=()):
    """Rubber around each window, and its glass set back."""
    for window, outer in zip(windows, grown):
        if detail_shapes.is_coarse:
            face.sheet(mesh, RUBBER, outer.difference(window), depth=-2, rows=rows)
            continue
        face.plate(mesh, RUBBER, outer.difference(window), 11)
        opening(mesh, face, RUBBER, window, RECESS)


def side_wall(mesh, side, level):
    face, windows = leaning(side), side_windows()
    bands = [(paint, line(0, 9000, low, high)) for paint, low, high in BANDS]
    face.sheet(mesh, ORANGE, line(CAB_FRONT, CAB_REAR, PLATFORM, EAVES), windows, bands, rows=(BELT,))
    glaze(mesh, face, windows, side_windows(26))
    if level == 2:
        return
    # Gutter under the roof.
    face.box(mesh, ROOF, (CAB_FRONT + 105, CAB_REAR - 105), (3672, 3690), 22)
    if detail_shapes.is_lean or level:
        return
    face.sheet(mesh, SHADOW, line(CAB_FRONT, CAB_REAR, BELT - 3, BELT + 3), depth=-0.8)
    for y in (CAB_FRONT + 22, CAB_REAR - 22):
        for z in range(1700, 2900, 150):
            face.stud(mesh, ORANGE if BROWN_BOTTOM < z < CAB_BROWN else BROWN, y, z, [(-1, 7), (3, 6)], 6)


def end_outline():
    curve = [1253, 1215, 1150, 1050, 950, 850, 700, 500, 250, 0]
    top = [(x, wall_top(x)) for x in curve]
    half = [(HALF_WIDTH, PLATFORM), (HALF_WIDTH, BELT), *top]
    return half + [(-x, z) for x, z in half[::-1] if x]


def end_wall(mesh, is_front, level):
    face = front_face(CAB_FRONT) if is_front else rear_face(CAB_REAR)
    windows = end_windows()
    bands = [(paint, line(-9000, 9000, low, high)) for paint, low, high in BANDS]
    face.sheet(mesh, ORANGE, end_outline(), [*windows, line(-800, 800, 1000, 3200)], bands)
    glaze(mesh, face, windows, end_windows(26))
    side = -1 if is_front else 1
    if level:
        return
    first, last = across(side, *DOOR)
    low, high = PLATFORM + 40, 3500
    if not detail_shapes.is_lean:
        slope = lambda z: min(DOOR[1], cab_half_width(z) - 32)
        ring = [(DOOR[0], low), (DOOR[1], low), (DOOR[1], BELT), (slope(high), high), (DOOR[0], high)]
        shape = Sheet(SHADOW, [(side * x, z) for x, z in ring]).outline
        face.sheet(mesh, SHADOW, shape.buffer(4).difference(shape.buffer(-4)), depth=-0.8)
        for z in (1800, 2050, 2600):
            face.stud(mesh, BROWN if z < BROWN_BOTTOM else ORANGE, side * 1340, z, [(-1, 8), (4, 7)], 6)
    # Hinges beside the corner, lock towards the hood.
    for z in (1850, 2450, 2790):
        x = side * (DOOR[1] + 4)
        spindle(mesh, ORANGE, face.place(x, z - 45, -10), face.place(x, z + 45, -10), [(0, 13), (90, 13)], 7)
    face.box(mesh, "dirty_steel", (side * 925 - 24, side * 925 + 24), (2560, 2680), 14)
    rod(mesh, "galvanised", face.place(side * 925, 2640, -40), face.place(side * 1030, 2640, -40), 9, 7)
    rod(mesh, "galvanised", face.place(side * 925, 2640, 0), face.place(side * 925, 2640, -42), 9, 7)
    # Upright grab bar at the corner, on the side of the door.
    bar = side * 900
    tube(mesh, WHITE, [face.place(bar, 1800, 0), face.place(bar, 1800, -55), face.place(bar, 2480, -55), face.place(bar, 2480, 0)], 11, 7, 1)
    # Wiper motor housings above the panes.
    for way in SIDES:
        face.box(mesh, BROWN, (way * 1085 - 45, way * 1085 + 45), (3492, 3560), 24)


def roof(mesh, level):
    """Curved sheet that goes beyond both end walls as visors, with their slanted undersides."""
    count = 10 if level else finely(18, 40)
    stations = [EAVES_HALF_WIDTH * math.sin(math.pi / 2 * (2 * k / count - 1)) for k in range(count + 1)]
    edge = lambda x, way: CAB_FRONT - overhang(x) if way < 0 else CAB_REAR + overhang(x)
    lip = lambda x: roof_height(x) - 48 * overhang(x) / VISOR
    for a, b in zip(stations, stations[1:]):
        facing(mesh, ROOF, [(a, edge(a, -1), roof_height(a)), (b, edge(b, -1), roof_height(b)), (b, edge(b, 1), roof_height(b)), (a, edge(a, 1), roof_height(a))], (0, 0, 1))
        for way, wall in ((-1, CAB_FRONT), (1, CAB_REAR)):
            facing(mesh, ROOF, [(a, edge(a, way), lip(a)), (b, edge(b, way), lip(b)), (b, edge(b, way), roof_height(b)), (a, edge(a, way), roof_height(a))], (0, way, 0))
            facing(mesh, BROWN, [(a, edge(a, way), lip(a)), (b, edge(b, way), lip(b)), (b, wall + way * 2, wall_top(b) - 6), (a, wall + way * 2, wall_top(a) - 6)], (0, way * 0.5, -1))
    if detail_shapes.is_lean or level:
        return
    for y in (CAB_FRONT + 60, CAB_REAR - 60, (CAB_FRONT + CAB_REAR) / 2):
        for a, b in zip(stations, stations[1:]):
            facing(mesh, SHADOW, [(a, y - 3, roof_height(a) + 0.8), (b, y - 3, roof_height(b) + 0.8), (b, y + 3, roof_height(b) + 0.8), (a, y + 3, roof_height(a) + 0.8)], (0, 0, 1))


def stacks(mesh, level):
    """Two exhaust ducts against the front wall, which come out through the visor: not the same size, as on the real one."""
    for side, (inner, outer) in STACKS.items():
        x0, x1 = across(side, inner, outer)
        y0, y1 = CAB_FRONT - 205, CAB_FRONT + 4
        rim = roof_height(inner) + (75 if side > 0 else 30)
        mesh.box(BROWN, (x0, x1), (y0, y1), (LARGE_TOP - 60, rim), without=("bottom", "top"))
        face = top_face(rim)
        hole = line(x0 + 42, x1 - 42, y0 + 50, y1 - 50)
        face.sheet(mesh, ROOF, line(x0, x1, y0, y1), [hole] if level == 0 else [])
        if level == 0:
            opening(mesh, face, "soot", hole, 130, SHADOW)
            if not detail_shapes.is_lean:
                bolts(mesh, "dirty_steel", [(x, y, rim) for x in (x0 + 18, (x0 + x1) / 2, x1 - 18) for y in (y0 + 22, y1 - 22)], (0, 0, 1), 16, 7, washer=False)
    if level == 0 and not detail_shapes.is_lean:
        front_face(CAB_FRONT).sheet(mesh, "sign_white", line(-650, -625, 3340, 3400), depth=-1)


def horn(mesh, way, level):
    """Air horn on its bracket, in the middle of a visor."""
    y, z = (CAB_FRONT - 30, ROOF_TOP) if way < 0 else (CAB_REAR + 30, ROOF_TOP)
    mesh.box("horn_black", (-85, 85), (y - 5, y + 5), (z - 4, z + 125))
    mesh.box("horn_black", (-85, 85), sorted((y, y - way * 110)), (z - 4, z + 8))
    for x, length, radius in ((-38, 250, 58), (42, 200, 50)):
        start, end = (x, y - way * 60, z + 82), (x, y - way * 60 + way * length, z + 82)
        spindle(mesh, "horn_black", start, end, [(0, 26), (30, 30), (44, 17), (length * 0.55, 19), (length * 0.85, 34), (length, radius), (length + 4, radius - 4), (length - 20, 24)], finely(12, 24))


def roof_equipment(mesh, level):
    horn(mesh, -1, level)
    horn(mesh, 1, level)
    # Radio aerial on a plate over the rear visor, and its cable.
    y = CAB_REAR + 250
    mesh.box("horn_black", (-640, -420), (y - 200, y + 90), (roof_height(530) + 4, roof_height(530) + 14))
    spindle(mesh, "sign_white", (-530, y, roof_height(530) + 14), (-530, y, roof_height(530) + 200), [(0, 44), (20, 44), (24, 34), (160, 30), (186, 16)], finely(10, 20))
    for side in SIDES:
        for y in (CAB_FRONT + 300, CAB_REAR - 300):
            z = roof_height(1040)
            tube(mesh, ROOF, [(side * 1040, y - 60, z - 4), (side * 1040, y - 50, z + 40), (side * 1040, y + 50, z + 40), (side * 1040, y + 60, z - 4)], 8, 6, 1)


def cab(level):
    """Everything opaque. `glass` has the panes."""
    mesh = FacetMesh()
    for side in SIDES:
        side_wall(mesh, side, level)
    for is_front in (True, False):
        end_wall(mesh, is_front, level)
    roof(mesh, level)
    stacks(mesh, level)
    if level < 2:
        roof_equipment(mesh, level)
    return mesh


def glass(level):
    mesh = FacetMesh()
    for side in SIDES:
        for window in side_windows():
            leaning(side).sheet(mesh, GLASS, window, depth=RECESS - 4)
    for face in (front_face(CAB_FRONT), rear_face(CAB_REAR)):
        for window in end_windows():
            face.sheet(mesh, GLASS, window, depth=RECESS - 4)
    return mesh


WIPER_PIVOT = (1085, 3500)


def wiper(level, is_front, side):
    """Arm and blade that hang from above a pane. The origin is on the axis, against the wall."""
    mesh = FacetMesh()
    way = -1 if is_front else 1
    place = lambda a, b, out: (side * a, way * out, b)
    rod(mesh, "wiper_arm", place(0, 0, -10), place(0, 0, 34), 13, 7)
    rod(mesh, "wiper_arm", place(0, 0, 30), place(22, -300, 22), 6, 5)
    low, high = place(8, -520, 12), place(26, -150, 12)
    rod(mesh, "wiper_arm", low, high, 6, 4)
    a, b = place(8, -522, 5), place(26, -148, 5)
    rod(mesh, "window_rubber", a, b, 5, 4)
    return mesh
