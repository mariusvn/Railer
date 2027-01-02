"""What shows through the windows and the open doors, as light as possible. Names that start with `interior_` are lit at night.

A half is the left one, like in cars.py. The cab as it shows from outside is here too, in finishes that are not lit.
"""

from shapely.geometry import box

from ..shared.facets import FacetMesh
from . import cars, nose
from .dimensions import *
from .skin import SKIN, area, facing, outline, reveal, sheet

LINING = 95
WALL, CEILING, FLOOR, SEAT, HEAD, SHELL, STEEL = (f"interior_{name}" for name in ("wall", "ceiling", "floor", "seat", "seat_headrest", "seat_shell", "stainless"))
LIGHT = "saloon_light"
AISLE = 320
LOW_CEILING, DOOR_CEILING, MIDDLE_CEILING = 2235, 2790, 2960
ROWS = BENDS


def inner(z):
    """Half width inside. The lower floor is narrower, over the sloping foot of the body."""
    return 1095 if z < 400 else half_width(z) - LINING


def level_sheet(mesh, material, s0, s1, z, up, x0=0, x1=None):
    x1 = inner(z) if x1 is None else x1
    points = [(x0, s0, z), (x1, s0, z), (x1, s1, z), (x0, s1, z)]
    facing(mesh, material, points, (0, 0, 1 if up else -1))


def lowest_floor(mesh, s0, s1, steps=(200, 200)):
    """Floor of a lower room. At its ends the trough of the body rises: a step covers it."""
    a, b = s0 + steps[0], s1 - steps[1]
    level_sheet(mesh, FLOOR, a, b, LOW_FLOOR, True)
    for start, end, to_rear in ((s0, a, True), (b, s1, False)):
        if end > start:
            level_sheet(mesh, FLOOR, start, end, 625, True)
            across(mesh, "interior_floor_plate", a if to_rear else b, LOW_FLOOR, 625, to_rear, x1=1095)


def across(mesh, material, s, z0, z1, to_rear, x0=0, x1=None):
    """Partition of the left half, drawn on both sides, 1 cm apart."""
    right = lambda z: inner(z) if x1 is None else x1
    points = [(x0, s, z0), (right(z0), s, z0), (right(z1), s, z1), (x0, s, z1)]
    direction = 1 if to_rear else -1
    facing(mesh, material, points, (0, direction, 0))
    facing(mesh, material, [(x, y - 10 * direction, z) for x, y, z in points], (0, -direction, 0))


def lining(mesh, side, s0, s1, z0, z1, rows=ROWS):
    """Side wall with the holes of the windows."""
    if z0 < 400:
        facing(mesh, WALL, [(inner(z0), s0, z0), (inner(z0), s1, z0), (inner(600), s1, 600), (inner(600), s0, 600)], (-1, 0, 1))
    holes = [pane for window in side.windows if window[0] < s1 and window[1] > s0 and window[2] < z1 and window[3] > z0 for pane in cars.panes(window, 1)]
    doors = [cars.door_hole(middle, 1) for middle in side.doors if s0 < middle < s1]
    part = FacetMesh()
    sheet(part, SKIN, WALL, area(s0, s1, z0, z1), [*holes, *doors], depth=LINING, rows=rows)
    mesh.add(part.reversed())
    for hole in holes:
        reveal(mesh, SKIN, "interior_window_frame", hole, LINING, 34, rows=ROWS)


def pair(mesh, level, s, z, direction, x0=AISLE, x1=1370):
    """Two seats side by side whose backs are at `s`. They look to the rear when `direction` is 1."""
    at = lambda *values: sorted(s + direction * value for value in values)
    if level:
        mesh.box(SEAT, (x0, x1), at(-90, 60), (z + 300, z + 1160), without=("bottom",))
        return
    mesh.box(SEAT, (x0 + 30, x1), at(0, 460), (z + 320, z + 450), without=("left",))
    mesh.box(SHELL, (x0 + 200, x0 + 300), at(60, 300), (z, z + 320), without=("top", "bottom"))
    middle = (x0 + x1) / 2
    lean = [(0, 430), (70, 430), (-20, 930), (-80, 930)]
    top = [(-20, 930), (-50, 1180), (-95, 1175), (-80, 930)]
    for a, b in ((x0 + 30, middle - 15), (middle + 15, x1)):
        mesh.prism(SEAT, "x", [(s + direction * p, z + q) for p, q in lean], (a, b))
        mesh.prism(HEAD, "x", [(s + direction * p, z + q) for p, q in top], (a + 10, b - 10))
        back = [(a, s + direction * -3, z + 440), (b, s + direction * -3, z + 440), (b, s + direction * -84, z + 930), (a, s + direction * -84, z + 930)]
        facing(mesh, SHELL, back, (0, -direction, -0.2))
    mesh.box(SHELL, (x0, x0 + 34), at(20, 380), (z + 590, z + 630))


def seats(mesh, level, s0, s1, z, pitch=872):
    """Rows that look at the middle of the room, back to its ends."""
    count = max(1, int((s1 - s0) // pitch))
    step = (s1 - s0) / count
    for k in range(count):
        is_first_half = k < count / 2
        pair(mesh, level, s0 + k * step + 120 if is_first_half else s0 + (k + 1) * step - 120, z, 1 if is_first_half else -1)


def lights(mesh, s0, s1, z, x=560):
    facing(mesh, LIGHT, [(x - 45, s0, z), (x + 45, s0, z), (x + 45, s1, z), (x - 45, s1, z)], (0, 0, -1))


def stairs(mesh, s0, z0, s1, z1, x0, x1, count):
    """Steps that go up from (s0, z0) to (s1, z1)."""
    direction = 1 if s1 > s0 else -1
    run, rise = (s1 - s0) / count, (z1 - z0) / count
    for k in range(count):
        a, b, low, high = s0 + k * run, s0 + (k + 1) * run, z0 + k * rise, z0 + (k + 1) * rise
        riser = [(x0, a, low), (x1, a, low), (x1, a, high), (x0, a, high)]
        facing(mesh, "interior_floor_plate", riser, (0, -direction, 0))
        tread = [(x0, min(a, b), high), (x1, min(a, b), high), (x1, max(a, b), high), (x0, max(a, b), high)]
        facing(mesh, FLOOR, tread, (0, 0, 1))
    # What is under them, and their side towards the aisle.
    facing(mesh, WALL, [(x0, s0, z0), (x1, s0, z0), (x1, s1, z1 - 20), (x0, s1, z1 - 20)], (0, direction, -1))


def gangway(mesh, level, side):
    """Lining of the passage, from the end wall to the middle of the joint."""
    line = [(0, 985), (960, 985), (1060, 1150), (1060, 2750), (900, 2990), (0, 2990)]
    for joint in side.joint_at:
        is_rear = joint > side.start + 1000
        s0, s1 = (side.end - 60, joint) if is_rear else (joint, side.start + 60)
        for k, (a, b) in enumerate(zip(line, line[1:])):
            points = [(a[0], s0, a[1]), (b[0], s0, b[1]), (b[0], s1, b[1]), (a[0], s1, a[1])]
            facing(mesh, "interior_floor_plate" if k == 0 else "interior_gangway", points, (-(a[0] + b[0]), 0, 3900 - a[1] - b[1]))
        s = side.end - 60 if is_rear else side.start + 60
        # Frame around the passage, seen from the saloon.
        for a, b in (((1060, 905), (1060, 2990)),):
            across(mesh, WALL, s, MIDDLE_FLOOR, MIDDLE_CEILING, not is_rear, 1060)


def simple(mesh, side, rooms):
    """From farther away: floors, ceilings, and a wall along the middle that closes the view."""
    for s0, s1, z0, z1 in rooms:
        width = inner(z1) - 60
        facing(mesh, WALL, [(12, s0, z0), (12, s1, z0), (12, s1, z1), (12, s0, z1)], (1, 0, 0))
        facing(mesh, FLOOR, [(0, s0, z0), (width, s0, z0), (width, s1, z0), (0, s1, z0)], (0, 0, 1))


def far(side, rooms):
    """From afar: pale walls just behind the windows."""
    mesh = FacetMesh()
    for s0, s1, z0, z1 in rooms:
        low, high = inner(z0) - 30, inner(z1) - 30
        facing(mesh, WALL, [(low, s0, z0), (low, s1, z0), (high, s1, z1), (high, s0, z1)], (1, 0, 0))
    return mesh


def double_rooms(length):
    last = length - 2390
    return [(2390, last, LOW_FLOOR, LOW_CEILING), (2390, last, HIGH_FLOOR, 4100), (last, length - 300, MIDDLE_FLOOR, MIDDLE_CEILING)]


def double(level, length):
    mesh, side = FacetMesh(), cars.double_side(length)
    rooms = double_rooms(length)
    last = length - 2390
    if level == 2:
        mesh.add(far(side, rooms))
        return mesh.moved(y=-length / 2)
    seats(mesh, level, 3600, last - 250, LOW_FLOOR)
    seats(mesh, level, 4450, last - 250, HIGH_FLOOR)
    pair(mesh, level, length - 1990, MIDDLE_FLOOR, 1)
    pair(mesh, level, length - 430, MIDDLE_FLOOR, -1)
    if level == 1:
        simple(mesh, side, rooms)
        return mesh.moved(y=-length / 2)
    # Lower room, upper room, platform at the rear, stairs at the front.
    lowest_floor(mesh, 2390, last)
    lining(mesh, side, 2390, last, LOW_FLOOR, LOW_CEILING)
    level_sheet(mesh, CEILING, 2390, last, LOW_CEILING, False)
    lights(mesh, 3000, last - 200, LOW_CEILING - 4)
    level_sheet(mesh, FLOOR, 2390, last, HIGH_FLOOR, True)
    lining(mesh, side, 2390, last, HIGH_FLOOR, TOP)
    lights(mesh, 2800, last - 200, 3985, 700)
    # Up to the floor above: no gap between the two rooms.
    across(mesh, WALL, last, LOW_FLOOR, HIGH_FLOOR, False, AISLE)
    across(mesh, WALL, last, HIGH_FLOOR, 4150, False)
    across(mesh, WALL, 2390, LOW_FLOOR, HIGH_FLOOR, True)
    across(mesh, WALL, 2390, HIGH_FLOOR, 4150, True)
    stairs(mesh, last - 260 * 2, LOW_FLOOR, last, MIDDLE_FLOOR, 0, AISLE, 3)
    stairs(mesh, 1750, MIDDLE_FLOOR, 3600, HIGH_FLOOR, 420, inner(2000), 8)
    for s0, s1 in ((last, side.end - 60), (side.start + 60, 1750)):
        level_sheet(mesh, FLOOR, s0, s1, MIDDLE_FLOOR, True)
        level_sheet(mesh, CEILING, s0, s1, MIDDLE_CEILING, False)
        lining(mesh, side, s0, s1, MIDDLE_FLOOR, MIDDLE_CEILING)
        lights(mesh, s0 + 100, s1 - 100, MIDDLE_CEILING - 4)
    level_sheet(mesh, WALL, 1750, 2390, MIDDLE_CEILING, False)
    lining(mesh, side, 1750, 2390, MIDDLE_FLOOR, MIDDLE_CEILING)
    across(mesh, WALL, last, MIDDLE_FLOOR, MIDDLE_CEILING, True, AISLE)
    gangway(mesh, level, side)
    # Rail of the stairs and luggage rack.
    mesh.bar(STEEL, [(420, 1760, MIDDLE_FLOOR + 900), (420, 3500, HIGH_FLOOR + 850)], 36, 6)
    return mesh.moved(y=-length / 2)


def vestibule(mesh, side, s0, s1, floor_x=None):
    """Low floor in front of the doors, with the screens and the bars beside them."""
    level_sheet(mesh, FLOOR, s0, s1, DOOR_FLOOR, True, x1=half_width(DOOR_FLOOR) - 20)
    level_sheet(mesh, CEILING, s0, s1, DOOR_CEILING, False)
    lining(mesh, side, s0, s1, DOOR_FLOOR, DOOR_CEILING)
    lights(mesh, s0 + 200, s1 - 200, DOOR_CEILING - 4)
    for middle in side.doors:
        if s0 < middle < s1:
            # Lintel, between the ceiling and the top of the opening.
            low, high = inner(DOOR_CEILING) - 2, inner(DOOR[1]) - 2
            facing(mesh, CEILING, [(low, middle - DOOR_HALF - 10, DOOR_CEILING), (low, middle + DOOR_HALF + 10, DOOR_CEILING), (high, middle + DOOR_HALF + 10, DOOR[1] + 20), (high, middle - DOOR_HALF - 10, DOOR[1] + 20)], (1, 0, 0))
            # Between the lining and the door, the sides of the opening are those of the body.
            facing(mesh, "interior_rubber", [(half_width(DOOR_FLOOR) - 20, middle - 880, DOOR_FLOOR + 1), (half_width(DOOR_FLOOR) + 0, middle - 880, DOOR_FLOOR + 1), (half_width(DOOR_FLOOR), middle + 880, DOOR_FLOOR + 1), (half_width(DOOR_FLOOR) - 20, middle + 880, DOOR_FLOOR + 1)], (0, 0, 1))
            mesh.bar("interior_rail", [(560, middle, DOOR_FLOOR), (560, middle, DOOR_CEILING)], 38, 8)
            for s in (middle - 940, middle + 940):
                mesh.box("interior_etched_glass", (760, inner(1500)), (s - 10, s + 10), (DOOR_FLOOR + 350, 2250), without=("bottom",))
                mesh.bar("interior_rail", [(745, s, DOOR_FLOOR), (745, s, 1500), (900, s, DOOR_CEILING)], 34, 6)


def platform(mesh, level, side, s0, s1, faces_rear_first=True):
    """Floor of the gangways, with two pairs of seats face to face."""
    level_sheet(mesh, FLOOR, s0, s1, MIDDLE_FLOOR, True)
    level_sheet(mesh, CEILING, s0, s1, MIDDLE_CEILING, False)
    lining(mesh, side, s0, s1, MIDDLE_FLOOR, MIDDLE_CEILING)
    lights(mesh, s0 + 100, s1 - 100, MIDDLE_CEILING - 4)


def single(level):
    mesh, side = FacetMesh(), cars.SINGLE
    rooms = [(300, 2150, MIDDLE_FLOOR, MIDDLE_CEILING), (2150, 7870, DOOR_FLOOR, DOOR_CEILING), (7870, 9720, MIDDLE_FLOOR, MIDDLE_CEILING)]
    if level == 2:
        return far(side, rooms).moved(y=-5010)
    for a, b in ((480, 1950), (8070, 9540)):
        pair(mesh, level, a, MIDDLE_FLOOR, 1)
        pair(mesh, level, b, MIDDLE_FLOOR, -1)
    if level == 1:
        simple(mesh, side, rooms)
        return mesh.moved(y=-5010)
    platform(mesh, level, side, 310, 2150)
    platform(mesh, level, side, 7870, 9710)
    vestibule(mesh, side, 2150, 7870)
    for s, to_rear in ((2150, True), (7870, False)):
        across(mesh, "interior_wall_panel", s, DOOR_FLOOR, MIDDLE_FLOOR, to_rear)
        across(mesh, CEILING, s, DOOR_CEILING, MIDDLE_CEILING, not to_rear)
    # Folding seats under the low window.
    for s in (4560, 5020):
        mesh.box(SEAT, (1180, inner(1000)), (s, s + 420), (DOOR_FLOOR + 430, DOOR_FLOOR + 880))
    gangway(mesh, level, side)
    return mesh.moved(y=-5010)


def end_half(level, side, is_double):
    mesh = FacetMesh()
    door = side.doors[0]
    joint = side.joint_at[0]
    front_room = (4400, 5950, MIDDLE_FLOOR, MIDDLE_CEILING - 160)
    if is_double:
        last = joint - 2390
        first = door + 1150
        rooms = [front_room, (5950, first, DOOR_FLOOR, DOOR_CEILING), (first, last + (700 if side.hatches else 0), LOW_FLOOR, LOW_CEILING), (first, last, HIGH_FLOOR, 4100), (last, joint - 300, MIDDLE_FLOOR, MIDDLE_CEILING)]
    else:
        rooms = [front_room, (5950, door + 1150, DOOR_FLOOR, DOOR_CEILING), (door + 1150, joint - 300, MIDDLE_FLOOR, MIDDLE_CEILING)]
    if level == 2:
        return far(side, rooms)
    pair(mesh, level, 5800, MIDDLE_FLOOR, -1)
    if is_double:
        seats(mesh, level, first + 150, last - 150, LOW_FLOOR)
        seats(mesh, level, first + 150, last - 150, HIGH_FLOOR)
        pair(mesh, level, joint - 1990, MIDDLE_FLOOR, 1)
    pair(mesh, level, joint - 430, MIDDLE_FLOOR, -1)
    if not is_double:
        pair(mesh, level, joint - 1950, MIDDLE_FLOOR, 1)
    if level == 1:
        simple(mesh, side, rooms)
        return mesh
    s0, s1, z0, z1 = front_room
    level_sheet(mesh, FLOOR, s0, s1, z0, True)
    level_sheet(mesh, CEILING, s0, s1, z1, False)
    lining(mesh, side, s0, s1, z0, z1)
    lights(mesh, s0 + 200, s1 - 100, z1 - 4)
    across(mesh, WALL, s0, z0, z1, True)
    across(mesh, "interior_wall_panel", s1, DOOR_FLOOR, MIDDLE_FLOOR, True)
    vestibule(mesh, side, 5950, door + 1150)
    if is_double:
        for floor, ceiling in ((LOW_FLOOR, LOW_CEILING), (HIGH_FLOOR, TOP)):
            if floor == LOW_FLOOR:
                lowest_floor(mesh, first, last, (0, 200))
            else:
                level_sheet(mesh, FLOOR, first, last, floor, True)
            lining(mesh, side, first, last, floor, ceiling)
        level_sheet(mesh, CEILING, first, last, LOW_CEILING, False)
        lights(mesh, first + 200, last - 200, LOW_CEILING - 4)
        lights(mesh, first + 200, last - 200, 3985, 700)
        across(mesh, WALL, first, LOW_FLOOR, LOW_CEILING, True, AISLE)
        across(mesh, WALL, first, HIGH_FLOOR, 4150, True)
        # Up to the floor above: no gap between the two rooms.
        across(mesh, WALL, last, LOW_FLOOR, HIGH_FLOOR, False, AISLE)
        across(mesh, WALL, last, HIGH_FLOOR, 4150, False)
        across(mesh, "interior_wall_panel", first, DOOR_FLOOR, DOOR_CEILING, False, AISLE)
        stairs(mesh, last - 520, LOW_FLOOR, last, MIDDLE_FLOOR, 0, AISLE, 3)
        across(mesh, WALL, last, MIDDLE_FLOOR, MIDDLE_CEILING, True, AISLE)
        platform(mesh, level, side, last, side.end - 60)
    else:
        across(mesh, "interior_wall_panel", door + 1150, DOOR_FLOOR, MIDDLE_FLOOR, False)
        across(mesh, CEILING, door + 1150, DOOR_CEILING, MIDDLE_CEILING, True)
        for s in (6500, 6960, 7420):
            mesh.box(SEAT, (1130, inner(1000)), (s, s + 430), (DOOR_FLOOR + 430, DOOR_FLOOR + 800))
        platform(mesh, level, side, door + 1150, side.end - 60)
    gangway(mesh, level, side)
    return mesh


def end_single(level):
    return end_half(level, cars.END_SINGLE["left"], False).add(end_half(level, cars.END_SINGLE["right"], False).mirrored())


def end_double(level):
    return end_half(level, cars.END_DOUBLE["left"], True).add(end_half(level, cars.END_DOUBLE["right"], True).mirrored())


def cab_from_outside(level):
    """Bulk of the cab behind the windscreen: linings, rear wall, desk, cabinets, seat."""
    mesh, half = FacetMesh(), FacetMesh()
    floor, top, rear = 1180, 3560, 3700
    if level == 2:
        sheet(half, nose.FACE, "cabin_dark", nose.windscreen(), depth=80, rows=nose.FAR_ROWS, columns=nose.FAR_COLUMNS)
        return mesh.add(half).add(half.mirrored())
    facing(half, "cabin_lining", [(0, rear, floor), (1400, rear, floor), (1390, rear, 3200), (1360, rear, 3260), (0, rear, 3260)], (0, -1, 0))
    facing(half, "cabin_dark", [(0, 1500, floor), (1180, 1700, floor), (1380, 2450, floor), (1400, rear, floor), (0, rear, floor)], (0, 0, 1))
    facing(half, "cabin_lining", [(0, 1750, top), (900, 1950, top), (1060, 2150, top), (1330, 2700, 3260), (0, 2700, 3260)], (0, 0, -1))
    facing(half, "cabin_lining", [(0, 2700, 3260), (1380, 2700, 3260), (1360, rear, 3260), (0, rear, 3260)], (0, 0, -1))
    facing(half, "cabin_dark", [(0, 1750, top), (900, 1950, top), (860, 2080, 3715), (0, 1890, 3715)], (0, -1, 0))
    # Linings: the skin of the nose and of the side, seen from inside.
    lined = FacetMesh()
    rows, columns = (2700, 3300, 3700), (450, 800, 1180, 1590)
    around = box(0, 2300, nose.EDGE, 3950).difference(nose.windscreen())
    sheet(lined, nose.FACE, "cabin_lining", around, depth=75, rows=rows, columns=columns)
    sheet(lined, SKIN, "cabin_lining", outline((2440, 1180), (rear, 1180), (rear, 3270), (2440, 3270)), [area(*nose.DOOR_GLASS)], depth=75, rows=ROWS)
    half.add(lined.reversed())
    reveal(half, SKIN, "cabin_dark", area(*nose.DOOR_GLASS), 75, 38, rows=ROWS)
    edge = [(0, 1560), (420, 1600), (760, 1800), (1000, 2150), (1150, 2450)]
    back = [(0, 860), (420, 880), (760, 1000), (1050, 1380), (1230, 1900)]
    # Shelf from the desk to the skin.
    skin = [nose.FACE.place(u, 2240, 60) for u in (0, 450, 800, 1180, 1590, 1900)]
    facing(half, "cabin_dark", [*skin, (1390, 2450, 2240), (1150, 2450, 2240), *[(x, s, 2240) for x, s in reversed(back)]], (0, 0, 1))
    for (a, b), (c, d) in zip(zip(edge, edge[1:]), zip(back, back[1:])):
        for three in ([(a[0], a[1], 2060), (c[0], c[1], 2240), (d[0], d[1], 2240)], [(a[0], a[1], 2060), (d[0], d[1], 2240), (b[0], b[1], 2060)]):
            facing(half, "cabin_desk", three, (0, 0, 1))
        facing(half, "cabin_dark", [(b[0], b[1], floor), (a[0], a[1], floor), (a[0], a[1], 2060), (b[0], b[1], 2060)], (-0.1, 1, 0))
    # Cabinets with the screens, on both sides of the windscreen.
    low = [(820, 1480), (760, 1850), (1010, 2550), (1290, 2550), (1180, 1900)]
    high = [(790, 2050), (740, 2200), (960, 2650), (1160, 2650), (980, 2250)]
    half.closed("cabin_dark", [[(x, s, 2240) for x, s in low][::-1], [(x, s, 3400) for x, s in high], *([(*low[k], 2240), (*low[(k + 1) % 5], 2240), (*high[(k + 1) % 5], 3400)] for k in range(5)), *([(*low[k], 2240), (*high[(k + 1) % 5], 3400), (*high[k], 3400)] for k in range(5))])
    mesh.add(half).add(half.mirrored())
    if level == 0:
        mesh.box("cabin_dark", (-260, 260), (2560, 3050), (1620, 1750))
        mesh.prism("cabin_dark", "x", [(3000, 1740), (3090, 1740), (3190, 2520), (3120, 2530)], (-250, 250))
        mesh.prism("cabin_dark", "x", [(3130, 2540), (3200, 2540), (3200, 2760), (3140, 2760)], (-150, 150))
        mesh.box("cabin_dark", (-120, 120), (2700, 2900), (floor, 1620), without=("top", "bottom"))
    return mesh
