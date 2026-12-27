"""Equipment under the floor, between the bogies: cases, air tanks, pipes, beams.

No photo shows this side of the train well: the shapes are those of similar trains, kept above the
clearance of the real one.
"""

from .detail_shapes import bolt, bolts, chamfered_box, corrugated_hose, louvres, rod, spindle, tube
from .train_dimensions import *

LOW = UNDERFRAME_BOTTOM
CASE, STEEL = "underframe_grey", "dirty_steel"


def sloped_skirt(mesh, start, end, side):
    """Lower edge of the skirt, turned inwards, in panels with stiffeners behind."""
    count = max(1, round((end - start) / 1450))
    pitch = (end - start) / count
    for index in range(count):
        first, last = start + index * pitch + 4, start + (index + 1) * pitch - 4
        outline = [(1335, 421), (1331, 424), (1246, 268), (1238, 246), (1244, 243), (1252, 264)]
        mesh.prism(CASE, "y", [(side * x, z) for x, z in outline], (first, last))
        for share in (0.12, 0.88):
            y = first + share * (last - first)
            bolt(mesh, "galvanised", (side * 1296, y, 345), (side * 0.88, 0, -0.47), 20, 6)


def case(mesh, start, end, x_range, depth, has_louvres=False):
    """Equipment case hanging below the floor, with ribs, a hinged cover and its latches."""
    x0, x1 = x_range
    z = LOW - depth
    chamfered_box(mesh, CASE, x_range, (start, end), (z, LOW + 4), 12)
    count = max(2, round((end - start) / 260))
    for index in range(1, count):
        y = start + (end - start) * index / count
        mesh.prism(CASE, "y", [(x0 + 40, z), (x0 + 48, z - 9), (x1 - 48, z - 9), (x1 - 40, z)], (y - 14, y + 14))
    for y in (start + 70, end - 70):
        chamfered_box(mesh, "galvanised", (x1 - 6, x1 + 9), (y - 16, y + 16), (z + depth * 0.25, z + depth * 0.75), 3)
    if has_louvres:
        louvres(mesh, STEEL, lambda along, share, inwards: (x1 + 8 - inwards, start + 130 + along * (end - start - 260), z + 12 + share * (depth - 24)), 5, 8)


def air_tank(mesh, start, end, x, radius):
    z = LOW - radius * 0.35
    profile = [(0, radius * 0.45), (radius * 0.14, radius * 0.8), (radius * 0.36, radius)]
    length = end - start
    profile += [(length - along, r) for along, r in reversed(profile)]
    spindle(mesh, STEEL, (x, start, z), (x, end, z), profile, 20)
    for y in (start + length * 0.22, end - length * 0.22):
        spindle(mesh, "galvanised", (x, y - 18, z), (x, y + 18, z), [(0, radius + 3), (36, radius + 3)], 20)
        chamfered_box(mesh, STEEL, (x - radius - 30, x - radius + 8), (y - 18, y + 18), (z, LOW + 4), 3)
        chamfered_box(mesh, STEEL, (x + radius - 8, x + radius + 30), (y - 18, y + 18), (z, LOW + 4), 3)
    spindle(mesh, "brass", (x, start + length / 2, z - radius + 4), (x, start + length / 2, z - radius - 34), [(0, 16), (18, 16), (20, 10), (38, 10)], 6)


def under_car(mesh, start, end):
    """`y` runs from the front to the rear of the flat part of the floor."""
    first, last = start + 380, end - 380
    length = last - first
    for side in (-1, 1):
        sloped_skirt(mesh, start + 40, end - 40, side)
        chamfered_box(mesh, STEEL, sorted((side * 610, side * 690)), (first, last), (LOW - 34, LOW + 4), 6)
    count = round(length / 1100)
    for index in range(count + 1):
        y = first + length * index / count
        chamfered_box(mesh, STEEL, (-1180, 1180), (y - 30, y + 30), (LOW - 22, LOW + 4), 5)
        bolts(mesh, "galvanised", [(x, y, LOW - 22) for x in (-1100, -650, 650, 1100)], (0, 0, -1), 24, 12, washer=False)
    for low, high, x_range, depth, has_louvres in (
        (0.03, 0.2, (760, 1170), 62, True), (0.26, 0.44, (740, 1150), 48, False), (0.62, 0.86, (760, 1170), 60, True),
        (0.05, 0.3, (-1160, -760), 58, False), (0.52, 0.66, (-1150, -740), 62, False), (0.71, 0.95, (-1160, -760), 46, False),
    ):  # fmt: skip
        case(mesh, first + low * length, first + high * length, x_range, depth, has_louvres)
    air_tank(mesh, first + 0.36 * length, first + 0.36 * length + 1250, -960, 105)
    for index, x in enumerate((-420, -370, -320, 300, 352)):
        tube(mesh, "galvanised" if index % 2 else STEEL, [(x, start + 60, LOW + 120), (x, first - 120, LOW - 4), (x, first + 60, LOW - 40), (x, last - 60, LOW - 40), (x, last + 120, LOW - 4), (x, end - 60, LOW + 120)], 15, 6, 2)
    for x in (120, 175, 230):
        tube(mesh, "conduit", [(x, start + 40, LOW + 130), (x, first, LOW - 14), (x, last, LOW - 14), (x, end - 40, LOW + 130)], 20, 6, 3)
    clamps = round(length / 900)
    for index in range(clamps):
        y = first + length * (index + 0.5) / clamps
        chamfered_box(mesh, "galvanised", (-450, -290), (y - 12, y + 12), (LOW - 62, LOW - 54), 2)
        chamfered_box(mesh, "galvanised", (90, 260), (y - 12, y + 12), (LOW - 42, LOW - 34), 2)
    # Leads to the bogies.
    for y, direction in ((start, -1), (end, 1)):
        for x in (-560, -500, 520):
            hose = [(x, y - direction * 90, LOW + 150), (x, y + direction * 60, LOW + 210), (x, y + direction * 190, LOW + 180), (x, y + direction * 330, LOW + 260)]
            corrugated_hose(mesh, "conduit", hose, 19, 24, 6)
        rod(mesh, STEEL, (-700, y - direction * 40, 470), (700, y - direction * 40, 470), 24, 10)
