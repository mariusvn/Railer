"""Bodies of the six cars without their noses, door leaves, bogies and insides.

The cars between two joints are the same seen from both ends: one half is drawn, and used twice, the second time turned by half
a turn. Each end car has its own two sides.
"""

import math
from dataclasses import dataclass, field

from shapely.geometry import Point
from shapely.ops import unary_union

from ..freight_wagons.inscriptions import Board
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import rod
from . import roof
from .dimensions import *
from .nose import NOSE_LENGTH
from .skin import SKIN, area, disc, facing, groove, heads, outline, reveal, sheet

GLASS_DEPTH = 12
WINDOW_HALF, SMALL_HALF = 640, 205
CORNER_RADIUS = 70
CURB = 3345


@dataclass
class Side:
    """`windows` are (s0, s1, z0, z1, whether its top opens). `panels` are dark areas around windows, `domes` the lengths with
    an upper floor."""

    start: float
    end: float
    windows: list
    doors: list
    domes: list = field(default_factory=list)
    panels: list = field(default_factory=list)
    hatches: list = field(default_factory=list)
    joint_at: tuple = ()
    ring: float | None = None
    # On which side of the ring the red disc is: 1 towards the rear.
    disc: int = -1
    door_paint: str = "line_navy"
    number: str = ""
    plain_windows: list = field(default_factory=list)


def row(first, count, heights, half=WINDOW_HALF, pitch=1744, opens=()):
    return [(first + k * pitch - half, first + k * pitch + half, *heights, k in opens) for k in range(count)]


def small(middle, heights):
    return (middle - SMALL_HALF, middle + SMALL_HALF, *heights, False)


def double_side(length):
    """Left side of a car with two floors, between two joints."""
    count = 4 if length < 14500 else 5
    last = 4290 + (count - 1) * 1744
    lower = [*row(4290, count, LOW_GLASS, opens=(1,)), small(last + 1290, LOW_GLASS)]
    upper = [small(4730, HIGH_GLASS), *row(6034, count - 1, HIGH_GLASS, opens=(count - 2,)), small(last + 1260, HIGH_GLASS)]
    middle = [(length - 1870, length - 600, *MIDDLE_GLASS, True)]
    return Side(
        HALF_JOINT, length - HALF_JOINT, [*lower, *upper, *middle], [], [(1750, length - 1750)], [(3560, last + 1580, 1030, 1972)], [(2610, 3180, 1060, 1880)],
        (0, length), last - 940, number="94 87 0056 154-9" if count == 4 else "94 87 0056 554-0",
    )  # fmt: skip


SINGLE = Side(
    HALF_JOINT, 10020 - HALF_JOINT,
    [(640, 1870, *MIDDLE_GLASS, False), (4535, 5485, *DOOR_GLASS_LOW, False), (8150, 9380, *MIDDLE_GLASS, True)],
    [3200, 6820], joint_at=(0, 10020), door_paint="door_red", number="94 87 0056 621-7",
)  # fmt: skip
# Distances from the coupler, in the axes of a car whose cab is in front: the rear car is used turned by half a turn.
SQUARE = (4880, 5665, 2290, 2765, False)
END_SINGLE = {
    "left": Side(NOSE_LENGTH, 14300 - HALF_JOINT, [SQUARE, (6400, 7680, *DOOR_GLASS_LOW, False), (12390, 13660, *MIDDLE_GLASS, True)], [10950], panels=[(6330, 9490, 1270, 2250)], joint_at=(14300,), number="94 87 0056 300-8"),
    "right": Side(NOSE_LENGTH, 14300 - HALF_JOINT, [SQUARE, (6500, 7780, *DOOR_GLASS_LOW, False), (8250, 9530, *DOOR_GLASS_LOW, True), (12390, 13660, *MIDDLE_GLASS, True)], [10950], panels=[(6430, 9600, 1270, 2250)], joint_at=(14300,), number="94 87 0056 300-8"),
}  # fmt: skip
_back = lambda s: 19215 - s
END_DOUBLE = {
    side: Side(
        NOSE_LENGTH, 19215 - HALF_JOINT,
        [SQUARE]
        + [(_back(4216 + k * 1742 + WINDOW_HALF), _back(4216 + k * 1742 - WINDOW_HALF), *LOW_GLASS, k == 1) for k in range(4)]
        + [(_back(4216 + k * 1742 + WINDOW_HALF), _back(4216 + k * 1742 - WINDOW_HALF), *HIGH_GLASS, k == 3) for k in range(1, 4)]
        + [small(_back(4690), HIGH_GLASS)]
        + ([(_back(1870), _back(600), *MIDDLE_GLASS, True)] if side == "left" else []),
        [_back(11990)], [(_back(11050), _back(1750))], [(_back(10130), _back(3520), 1030, 1972)], [(_back(2830), _back(2260), 1060, 1880)] if side == "right" else [], (19215,), _back(8850), 1 if side == "right" else -1, number="94 87 0056 384-7",
    )
    for side in ("left", "right")
}  # fmt: skip


def panes(window, level):
    """Holes of a window: two when its top opens."""
    s0, s1, z0, z1, opens = window
    radius = CORNER_RADIUS if level == 0 else 0
    if not opens or level:
        return [area(s0, s1, z0, z1, radius)]
    bar = z0 + (z1 - z0) * 0.7
    return [area(s0, s1, z0, bar - 24, radius), area(s0, s1, bar + 24, z1, radius)]


def far_windows(side):
    """From afar, the windows of a row are one dark band."""
    rows = {}
    for s0, s1, z0, z1, _ in side.windows:
        rows.setdefault((z0, z1), []).append((s0, s1))
    bands = []
    for (z0, z1), spans in rows.items():
        spans.sort()
        current = list(spans[0])
        for s0, s1 in spans[1:]:
            if s0 - current[1] < 700:
                current[1] = s1
            else:
                bands.append((*current, z0, z1, False))
                current = [s0, s1]
        bands.append((*current, z0, z1, False))
    return bands


def door_hole(middle, level=0):
    return area(middle - DOOR_HALF, middle + DOOR_HALF, *DOOR, 25 if level == 0 else 0)


def joint_cuts(side):
    cuts = []
    for joint in side.joint_at:
        sign = 1 if joint < (side.start + side.end) / 2 else -1
        ends = (joint, joint + sign * JOINT_CUT)
        cuts.append(outline((ends[0] - sign * 10, 560), (ends[1], 560), (ends[1], CUT_TOP - 130), (ends[1] - sign * 130, CUT_TOP), (ends[0] - sign * 10, CUT_TOP)))
    if side.start == NOSE_LENGTH:
        cuts.append(outline((NOSE_LENGTH - 10, 560), (END_CUT[1], 560), (END_CUT[1], CUT_TOP - 130), (END_CUT[1] - 130, CUT_TOP), (NOSE_LENGTH - 10, CUT_TOP)))
    return cuts


def livery(side):
    """Paints over the silver, from the lowest to the top one."""
    length = (side.start - 400, side.end + 400)
    windows = [window for window in side.windows if window[2] == HIGH_GLASS[0]]
    paints = [("skirt_silver", area(*length, 500, SKIRT_LINE))]
    if side.domes:
        paints.append(("roof_silver", area(*length, RED_TOP, TOP)))
    paints.append(("line_red", area(*length, RED_FOOT, RED_TOP)))
    if windows:
        first, last = min(w[0] for w in windows) - 190, max(w[1] for w in windows) + 190
        paints.append(("line_red", outline((first, RED_UNDER_WINDOWS), (last, RED_UNDER_WINDOWS), (last + 120, RED_FOOT + 5), (last + 120, RED_TOP), (first, RED_TOP))))
    if side.start == NOSE_LENGTH:
        # Over the vestibule and the cab the red goes up to the covers.
        top = 6500 if side.domes else 10400
        paints.append(("line_red", outline((NOSE_LENGTH - 50, RED_FOOT - 40), (top, RED_FOOT - 40), (top + 300, RED_FOOT + 5), (top + 300, CURB), (top, 3500), (NOSE_LENGTH - 50, 3500))))
    paints += [("window_panel", area(*panel)) for panel in side.panels]
    if side.ring is not None:
        middle = Point(side.ring, along(1645))
        paints.append(("line_navy", middle.buffer(1015, quad_segs=40).difference(middle.buffer(725, quad_segs=40))))
        paints.append(("line_red", Point(side.ring + side.disc * 1250, along(2560)).buffer(125, quad_segs=16)))
    for window in side.windows:
        shape = area(*window[:4], CORNER_RADIUS)
        if window[2] in (MIDDLE_GLASS[0], DOOR_GLASS_LOW[0], SQUARE[2]):
            paints.append(("window_panel", shape.buffer(95, join_style="mitre")))
        paints.append(("window_surround", shape.buffer(34, quad_segs=4)))
        paints.append(("joint_dark", shape.buffer(8, quad_segs=4)))
        if window[4]:
            bar = window[2] + (window[3] - window[2]) * 0.7
            paints.append(("window_surround", area(window[0], window[1], bar - 24, bar + 24)))
    for middle in side.doors:
        paints.append(("joint_dark", door_hole(middle).buffer(14)))
    return paints


def details(mesh, side, reading):
    """Joints, screws, hatches, signs: only for the bakes. `reading` is 1 on the left side, -1 on the right one."""
    for s0, s1, z0, z1 in side.hatches:
        shape = area(s0, s1, z0, z1, 12)
        groove(mesh, SKIN, list(shape.exterior.coords), 6)
        sheet(mesh, SKIN, "joint_dark", disc(s0 + 150, z1 - 190, 32), depth=-1)
        groove(mesh, SKIN, list(area(s0, s1, z0 - 230, z0 - 20).exterior.coords), 4)
    for middle in side.doors:
        low, high = middle - DOOR_HALF, middle + DOOR_HALF
        sheet(mesh, SKIN, "window_surround", area(low - 90, high + 130, 3085, 3112), depth=-2)
        sheet(mesh, SKIN, "window_surround", area(middle - 120, middle + 100, 2990, 3060), depth=-2)
        for k in range(4):
            sheet(mesh, SKIN, "joint_dark", area(middle - 100, middle + 20, 3000 + 14 * k, 3006 + 14 * k), depth=-3)
        sheet(mesh, SKIN, "lamp_lens", disc(middle + 170, 3030, 26), depth=-2)
        groove(mesh, SKIN, [(low - 30, along(600)), (low - 30, along(3060)), (high + 30, along(3060)), (high + 30, along(600))], 5)
    edge = side.start + 16
    for s in (edge, side.end - 16):
        if s > NOSE_LENGTH + 100:
            groove(mesh, SKIN, [(s, along(CUT_TOP + 20)), (s, along(3330))], 5)
    for s in range(round(side.start) + 1400, round(side.end) - 700, 2300):
        sheet(mesh, SKIN, "number_white", outline((s - 26, 640), (s + 26, 640), (s, 685)), depth=-0.8)
        roof.lifting_eye(mesh, s, 3250)
    groove(mesh, SKIN, [(side.start, along(SKIRT_LINE)), (side.end, along(SKIRT_LINE))], 3)
    if side.number:
        texts, start = FacetMesh(), side.start + (0.55 if side.start == NOSE_LENGTH and side.domes else 0.36) * (side.end - side.start)
        board = Board(texts, lambda a, b, depth: SKIN.place(reading * a, b, depth), "number_white")
        start = start if reading > 0 else -start - 1700
        board.text(start, along(850), 74, side.number, lift=1)
        board.text(start + 1020, along(780), 30, "V160  KE-GPR-E mZ (D)", lift=1)
        board.text(start + 1020, along(830), 30, "24.5 t", lift=1)
        board.text(start + 430, along(700), 62, "F", lift=1)
        mesh.add(texts if reading > 0 else texts.reversed())
    if side.start == NOSE_LENGTH:
        shape = area(4930, 6230, 1190, 1835, 10)
        groove(mesh, SKIN, list(shape.exterior.coords), 8)
        groove(mesh, SKIN, [(5250, along(1190)), (5250, along(1835))], 5)
        heads(mesh, SKIN, [(s, along(z)) for s in range(4990, 6200, 200) for z in (1212, 1813)], 7)
        sheet(mesh, SKIN, "joint_dark", disc(6060, 1630, 36), depth=-1)
        SKIN.stud(mesh, "galvanised", 4760, along(1500), [(0, 40), (8, 40), (12, 26), (22, 20), (24, 0)], 12)


def under(mesh, s0, s1, bottom, slopes, ends=(True, True)):
    """Trough below the floor: its chamfer, its bottom and its sloping ends."""
    a, b = s0 + slopes[0], s1 - slopes[1]
    foot, edge = half_width(600), half_width(600) - 372 * (600 - bottom) / 260
    facing(mesh, "boot_brown", [(edge, a, bottom), (edge, b, bottom), (foot, s1, 600), (foot, s0, 600)], (1, 0, -1))
    facing(mesh, "boot_brown", [(edge, a, bottom), (0, a, bottom), (0, b, bottom), (edge, b, bottom)], (0, 0, -1))
    for (s, t, is_rear), wanted in zip(((s0, a, False), (s1, b, True)), ends):
        if wanted:
            face = [(0, t, bottom), (edge, t, bottom), (foot, s, 600), (foot, s, CUT_TOP - 130), (half_width(CUT_TOP) - 10, s + (130 if is_rear else -130), CUT_TOP), (0, s + (130 if is_rear else -130), CUT_TOP)]
            for p, q, r in ((face[0], face[1], face[2]), (face[0], face[2], face[3]), (face[0], face[3], face[4]), (face[0], face[4], face[5])):
                facing(mesh, "boot_brown", [p, q, r], (0, 1 if is_rear else -1, -0.2))


def belly(mesh, side, level):
    """What is seen under the car: the troughs, and the ceiling over the bogies."""
    starts = [side.start, side.end]
    first = JOINT_CUT + side.joint_at[0] if side.joint_at[0] < side.start + 1000 else END_CUT[1]
    last = side.joint_at[-1] - JOINT_CUT
    dark = lambda s0, s1: facing(mesh, "hollow_dark", [(half_width(CUT_TOP), s0, CUT_TOP), (0, s0, CUT_TOP), (0, s1, CUT_TOP), (half_width(CUT_TOP), s1, CUT_TOP)], (0, 0, -1))
    dark(starts[0], first - 130)
    dark(last + 130, starts[1])
    if side.start == NOSE_LENGTH and side.domes:
        under(mesh, first, 8160, 470, (120, 0), (True, False))
        facing(mesh, "boot_brown", [(0, 8160, 340), (half_width(600) - 372, 8160, 340), (half_width(600) - 186, 8160, 470), (0, 8160, 470)], (0, -1, 0))
        under(mesh, 8160, last, 340, (0, 420), (False, True))
    else:
        under(mesh, first, last, 340 if side.domes else 430, (420, 420) if side.domes else (30, 30))


def joint_end(mesh, s, is_rear, level):
    """Wall at the end of a body, around the gangway."""
    outer = [(half_width(z), z) for z in ((CUT_TOP, 2000, 3080, 3220, CURB) if level < 2 else (CUT_TOP, CURB))]
    passage = [(960, 985), (1060, 1150), (1060, 2750), (900, 2990), (0, 2990)]
    loop = [(0, CUT_TOP), *outer, (0, CURB), *passage[::-1]] if level < 2 else [(0, CUT_TOP), *outer, (0, CURB)]
    if level < 2:
        loop = [(0, CUT_TOP), *outer, (0, CURB), *passage[::-1], (0, 985)]
    facing(mesh, "joint_dark", [(x, s, z) for x, z in loop], (0, 1 if is_rear else -1, 0))
    # Its top, seen from the roof.
    x = half_width(CURB) - 10
    facing(mesh, "joint_dark", [(0, s, roof.DECK), (x, s, roof.DECK), (x, s, CURB), (0, s, CURB)], (0, -1 if is_rear else 1, 0))


def bellows(level, direction):
    """Left half of the bellows, from a body to the middle of the joint."""
    mesh = FacetMesh()
    line = [(0, 815), (1180, 815), (1300, 930), (1345, 1150), (1352, 2200), (1345, 2950), (1270, 3180), (1120, 3290), (0, 3300)]
    if level:
        line = [line[k] for k in (0, 2, 5, 7, 8)]
    folds = {0: 4, 1: 1, 2: 1}[level]
    steps = [(0, 0), (0.35, 52), (0.65, 52)] if level == 0 else [(0, 0)]
    rings = []
    for fold in range(folds):
        rings += [((fold + share) / folds, inset) for share, inset in steps]
    rings.append((1, 0))
    at = lambda share, inset: [(max(0, x - inset) if x else 0, direction * (share - 1) * HALF_JOINT, z + inset * (0.6 if z < 1500 else -0.6)) for x, z in line]
    for (a, i), (b, j) in zip(rings, rings[1:]):
        first, second = at(a, i), at(b, j)
        for p, q, r, t in zip(first, first[1:], second[1:], second):
            # From the body towards the joint: rear for the rear end of a car.
            corners = [p, q, r, t] if direction < 0 else [p, t, r, q]
            mesh.patch("bellows_fabric", corners)
    return mesh


def side_half(level, side, reading=1):
    """Left half of a body, in the axes of its `Side`."""
    mesh = FacetMesh()
    shapes = [area(side.start, side.end, FOOT, CURB)] + [area(s0, s1, CURB - 1, TOP) for s0, s1 in side.domes]
    is_end = side.start == NOSE_LENGTH
    top = (6500 if side.domes else 10400) if is_end else 0
    if is_end:
        shapes.append(outline((NOSE_LENGTH, CURB - 1), (top + 300, CURB - 1), (top, 3500), (NOSE_LENGTH, 3500)))
    windows = side.windows if level < 2 else far_windows(side)
    holes = [pane for window in windows for pane in panes(window, level)]
    doors = [door_hole(middle, level) for middle in side.doors]
    options = {} if level == 0 else {"rows": [along(z) for z in ((3080, 3345, 3745, 4130) if level == 1 else (3080, 3600, 4020))]}
    sheet(mesh, SKIN, "body_silver", unary_union(shapes), [*holes, *(doors if level < 2 else []), *joint_cuts(side)], livery(side), **options)
    if level == 0:
        for hole in holes:
            reveal(mesh, SKIN, "window_rubber", hole, 34)
    if level < 2:
        for middle, hole in zip(side.doors, doors):
            reveal(mesh, SKIN, "door_edge", hole, 96, rows=BENDS if level == 0 else ())
            x = SKIN.place(0, along(DOOR[0]), 0)[0]
            if level == 0:
                mesh.box("window_surround", (x - 90, x + 42), (middle - 840, middle + 840), (560, 604))
    belly(mesh, side, level)
    for joint in side.joint_at:
        is_rear = joint > side.start + 1000
        joint_end(mesh, side.end if is_rear else side.start, is_rear, level)
        mesh.add(bellows(level, 1 if is_rear else -1).moved(y=joint))
    roof_gear(mesh, side, level, top)
    if level == 0:
        for s0, s1 in side.domes:
            roof.ribs(mesh, s0, s1)
        if not detail_shapes.is_lean:
            details(mesh, side, reading)
    return mesh


def roof_gear(mesh, side, level, top):
    """Everything between and behind the domes."""
    for s0, s1 in side.domes:
        roof.dome_end(mesh, level, s0, False)
        roof.dome_end(mesh, level, s1, True)
    if side.domes:
        first, last = side.domes[0][0], side.domes[-1][1]
        rear = side.end
        roof.deck(mesh, level, last, rear)
        # Air conditioning against the dome, then the slanted radiator over the joint.
        roof.air_conditioning(mesh, level, last, last + 860, 1)
        roof.radiator(mesh, level, rear - 110, -1)
        if side.start == NOSE_LENGTH:
            roof.deck(mesh, level, top + 300, first)
            roof.air_conditioning(mesh, level, first - 1500, first, -1)
            tail_of_covers(mesh, level, top)
            roof.cover(mesh, level, NOSE_LENGTH + 30, 5000, holes=[(4390, 4530, 3570, 3790)], slats=[(4600, 4940, 3600, 3900)])
            roof.cover(mesh, level, 5030, 5750, holes=[(5130, 5290, 3570, 3790), (5490, 5650, 3570, 3790)])
            roof.pipes(mesh, level, 5800, 6640)
        else:
            roof.deck(mesh, level, side.start, first)
            roof.air_conditioning(mesh, level, first - 860, first, -1)
            roof.radiator(mesh, level, side.start + 110, 1)
    elif side.start == NOSE_LENGTH:
        for k, (s0, s1) in enumerate(((4330, 5400), (5430, 6600), (6630, 7800), (7830, 9000), (9030, 10200))):
            vents = [(s0 + 130, s0 + 300, 3570, 3790), (s1 - 320, s1 - 150, 3570, 3790)]
            roof.cover(mesh, level, s0, s1, holes=vents if k != 1 else [], slats=[(s0 + 380, s1 - 400, 3600, 3920)] if k in (1, 3) else [])
        tail_of_covers(mesh, level, top)
        roof.deck(mesh, level, top + 300, side.end)
        roof.box(mesh, level, (0, 980), (10450, 11900), (roof.DECK, 3960), louvres=9)
        roof.box(mesh, level, (420, 1160), (12050, 12750), (roof.DECK, 3780), "roof_cover")
        roof.radiator(mesh, level, side.end - 110, -1)
        chopper(mesh, level, 12900, 13350)
    else:
        single_roof(mesh, level)


def tail_of_covers(mesh, level, top):
    """Floor below the covers up to where the red side steps down."""
    x, z = on_skin(along(3500))
    low, low_z = on_skin(along(CURB))
    facing(mesh, "roof_box", [(x, NOSE_LENGTH, z), (x - 260, NOSE_LENGTH, z - 20), (x - 260, top, z - 20), (x, top, z)], (0, 0, 1))
    facing(mesh, "roof_box", [(x, top, z), (x - 260, top, z - 20), (low - 260, top + 300, low_z - 20), (low, top + 300, low_z)], (0, 0, 1))
    facing(mesh, "roof_shadow", [(x - 260, NOSE_LENGTH, z - 20), (0, NOSE_LENGTH, z - 20), (0, top, z - 20), (x - 260, top, z - 20)], (0, 0, 1))
    facing(mesh, "roof_shadow", [(x - 260, top, z - 20), (0, top, z - 20), (0, top + 300, low_z - 20), (low - 260, top + 300, low_z - 20)], (0, 0, 1))


def chopper(mesh, level, s0, s1):
    """Row of small boxes with cables between them."""
    for k, x in enumerate((180, 620, 1020)):
        roof.box(mesh, level, (x - 150, x + 150), (s0, s1), (roof.DECK, 3520 + 60 * (k % 2)))
        if level == 0:
            rod(mesh, "gear_hose", (x, s1, roof.DECK + 90), (x, s1 + 260, roof.DECK + 50), 22, 6)


def single_roof(mesh, level):
    """Car with one floor: covers in the middle, resistors, converters, and a flat place for a pantograph at each end. Each car
    carries one pantograph only."""
    length = 10020
    roof.deck(mesh, level, HALF_JOINT, length - HALF_JOINT)
    roof.cover(mesh, level, 3950, 4990, foot=3560, holes=[(4060, 4220, 3600, 3830), (4700, 4860, 3600, 3830)], slats=[(4290, 4630, 3620, 3940)])
    roof.cover(mesh, level, 5020, 6060, foot=3560, holes=[(5150, 5310, 3600, 3830), (5780, 5940, 3600, 3830)])
    for s0, s1 in ((HALF_JOINT + 60, 640), (length - 640, length - HALF_JOINT - 60)):
        roof.box(mesh, level, (760, 1260), (s0, s1), (roof.DECK, 3560), "roof_cover", louvres=5)
    roof.box(mesh, level, (980, 1330), (6150, 7200), (roof.DECK, 3600), louvres=7)
    roof.box(mesh, level, (1000, 1330), (2900, 3800), (roof.DECK, 3680), "roof_cover", louvres=8)
    if level < 2:
        roof.box(mesh, level, (980, 1330), (8900, 9300), (roof.DECK, 3520))
    if level == 0:
        # Vented rail along the curb, clear on the photos.
        x, z = on_skin(along(CURB))
        for s0, s1 in ((2900, 7200),):
            mesh.box("roof_cover", (x - 46, x - 16), (s0, s1), (z + 30, z + 120))
            for s in range(s0 + 100, s1, 480):
                mesh.box("roof_box", (x - 42, x - 20), (s, s + 40), (z - 20, z + 34), without=("bottom", "top"))
        for s in (7350, 8450):
            roof.insulator(mesh, level, 1200, s, roof.DECK, roof.DECK + 260, 62)
        rod(mesh, "copper_bar", (1200, 7290, roof.DECK + 275), (1200, 8510, roof.DECK + 275), 16, 6)
        for s in (1000, 1500, 2000):
            rod(mesh, "gear_hose", (1180, s, roof.DECK + 24), (1180, s + 420, roof.DECK + 24), 24, 6)


def double_half(level, length):
    return side_half(level, double_side(length)).moved(y=-length / 2)


def single_half(level):
    return side_half(level, SINGLE).moved(y=-5010)


def end_car(level, sides):
    mesh = side_half(level, sides["left"])
    return mesh.add(side_half(level, sides["right"], -1).mirrored())


LEAF_DEPTH = 10


def leaf(level, is_front, paint):
    """Door leaf of a left side, its origin at the middle of its foot on the outer skin. `is_front`: it goes to the front."""
    mesh = FacetMesh()
    half = DOOR_HALF / 2 - 4
    shape = area(-half, half, DOOR[0] + 6, DOOR[1] - 6, 0)
    glass = leaf_glass_shape(level)
    edge = half if is_front else -half
    paints = [("skirt_silver", area(-half, half, 500, DOOR_LINE)), ("joint_dark", glass.buffer(26)), ("window_rubber", area(edge - 16, edge + 16, 500, 3000))]
    sheet(mesh, SKIN, paint, shape, [glass] if level < 2 else [], paints, depth=LEAF_DEPTH, rows=BENDS if level == 0 else ())
    if level < 2:
        reveal(mesh, SKIN, "window_rubber", glass, 52, LEAF_DEPTH, rows=())
        back = FacetMesh()
        sheet(back, SKIN, "door_edge", shape, [glass], [("joint_dark", glass.buffer(30))], depth=52, rows=())
        mesh.add(back.reversed())
        rim = FacetMesh()
        reveal(rim, SKIN, "window_rubber", shape, 52, LEAF_DEPTH, rows=BENDS if level == 0 else ())
        mesh.add(rim.reversed())
    if level == 0 and not detail_shapes.is_lean:
        sheet(mesh, SKIN, "bare_steel", disc(edge - math.copysign(70, edge), 1980, 34), depth=LEAF_DEPTH - 3)
        sheet(mesh, SKIN, "button_green", disc(edge - math.copysign(70, edge), 1980, 20), depth=LEAF_DEPTH - 4)
        sheet(mesh, SKIN, "bare_steel", disc(-edge * 0.55, 1290, 26), depth=LEAF_DEPTH - 2)
    x, z = on_skin(along(DOOR[0]))
    return mesh.moved(-x, 0, -z)


def leaf_glass_shape(level):
    return area(-215, 215, *LEAF_GLASS, 0 if level else 150, 4)


def leaf_glass(level):
    mesh = FacetMesh()
    sheet(mesh, SKIN, "glass", leaf_glass_shape(level), depth=LEAF_DEPTH + 16, rows=())
    x, z = on_skin(along(DOOR[0]))
    return mesh.moved(-x, 0, -z)


def glass(level, side):
    """Panes of a left half."""
    mesh = FacetMesh()
    for window in side.windows if level < 2 else far_windows(side):
        for pane in panes(window, level):
            sheet(mesh, SKIN, "glass", pane, depth=GLASS_DEPTH, rows=BENDS if level == 0 else [along(3400)])
    return mesh
