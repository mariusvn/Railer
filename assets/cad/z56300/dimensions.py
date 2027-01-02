"""Dimensions of the train in millimetres. Sources and confidence: REFERENCES.md.

`s` is a distance towards the rear: from the coupler face for the nose and the end cars, from the middle of the front joint
for the cars between two joints. `z` is the height above the top of the rails.
"""

import math

CAR_LENGTHS = (14300, 15445, 10020, 13695, 10020, 19215)
TRAIN_LENGTH = sum(CAR_LENGTHS)
END_PIVOT = 4300
JOINTS = tuple(sum(CAR_LENGTHS[:count]) for count in range(1, 6))
BOGIE_PIVOTS = (END_PIVOT, *JOINTS, TRAIN_LENGTH - END_PIVOT)
# Middle of a body, between its two pivots, from the front of the train.
BODY_MIDDLES = tuple((a + b) / 2 for a, b in zip(BOGIE_PIVOTS, BOGIE_PIVOTS[1:]))
END_WHEELBASE, JACOBS_WHEELBASE = 2550, 2800
WHEEL_RADIUS = 430
SIDES = (-1, 1)

# Outer skin: half width and height, from the foot of the sides to the top of the roof. Read on the vector cross-section of
# the maker's leaflet, smoothed at the shoulder.
SECTION = (
    (1457, 600), (1464, 1000), (1474, 2000), (1484, 2900), (1484, 3080), (1470, 3220), (1447, 3342), (1408, 3470), (1350, 3600),
    (1262, 3745), (1150, 3890), (1010, 4020), (840, 4130), (640, 4215), (420, 4275), (180, 4314), (0, 4320),
)  # fmt: skip
FOOT, TOP = SECTION[0][1], SECTION[-1][1]
# Half of the gap between two bodies.
HALF_JOINT = 250
# Top of the cut of the skirt over the bogies, and their length from a joint and around an end bogie.
CUT_TOP = 950
JOINT_CUT = 2150
END_CUT = (2405, 5900)
BOOT_BOTTOM = 340

LOW_GLASS = (1080, 1925)
HIGH_GLASS = (3010, 3770)
MIDDLE_GLASS = (1790, 2620)
DOOR_GLASS_LOW = (1340, 2190)
DOOR = (610, 2960)
DOOR_HALF = 905
LEAF_GLASS = (1660, 2600)
LOW_FLOOR, HIGH_FLOOR, MIDDLE_FLOOR, DOOR_FLOOR = 375, 2325, 985, 622
# Livery.
SKIRT_LINE, DOOR_LINE = 1005, 1030
RED_FOOT, RED_UNDER_WINDOWS, RED_TOP = 3140, 2925, 3345


def interpolate(table, value):
    """Straight lines through (value, result) pairs in increasing order."""
    for (a, p), (b, q) in zip(table, table[1:]):
        if value <= b:
            break
    return p + (q - p) * (value - a) / (b - a)


_LENGTHS = [0.0]
for first, second in zip(SECTION, SECTION[1:]):
    _LENGTHS.append(_LENGTHS[-1] + math.dist(first, second))
# Distance along the skin from its foot: a side and half of the roof unroll as one flat sheet.
ROOF_MIDDLE = _LENGTHS[-1]
BENDS = tuple(_LENGTHS[1:-1])


def along(z):
    """Distance along the skin at a height."""
    return interpolate([(height, length) for (_, height), length in zip(SECTION, _LENGTHS)], min(max(z, FOOT), TOP))


def on_skin(t, depth=0):
    """(x, z) of a place of the left half of the skin, `depth` inwards."""
    for index, (a, b) in enumerate(zip(_LENGTHS, _LENGTHS[1:])):
        if t <= b or index == len(SECTION) - 2:
            break
    (x0, z0), (x1, z1) = SECTION[index], SECTION[index + 1]
    share = (t - a) / (b - a)
    length = b - a
    return x0 + (x1 - x0) * share - depth * (z1 - z0) / length, z0 + (z1 - z0) * share + depth * (x1 - x0) / length


def half_width(z):
    return interpolate([(height, width) for width, height in SECTION], min(max(z, FOOT), TOP))


def smooth(table, value):
    """Cubic interpolation without overshoot."""
    index = next((k for k, (a, _) in enumerate(table[1:]) if value <= a), len(table) - 2)
    slopes = [(b[1] - a[1]) / (b[0] - a[0]) for a, b in zip(table, table[1:])]

    def tangent(point):
        if point in (0, len(table) - 1):
            return slopes[min(point, len(slopes) - 1)]
        before, after = slopes[point - 1], slopes[point]
        return 0 if before * after <= 0 else 2 * before * after / (before + after)

    (x0, y0), (x1, y1) = table[index], table[index + 1]
    span = x1 - x0
    t = (value - x0) / span
    return (
        y0 * (1 + 2 * t) * (1 - t) ** 2 + span * tangent(index) * t * (1 - t) ** 2
        + y1 * t * t * (3 - 2 * t) + span * tangent(index + 1) * t * t * (t - 1)
    )  # fmt: skip


# Nose. Its front line on the middle plane: (z, s).
FRONT_LINE = (
    (380, 330), (470, 250), (700, 200), (1000, 215), (1300, 300), (1500, 375), (1800, 490), (2107, 629), (2385, 775), (2747, 983), (3302, 1407),
    (3730, 1830), (3950, 2110), (4070, 2290), (4160, 2470), (4240, 2700), (4295, 2960), (4320, 3260),
)  # fmt: skip
# Where the nose meets the sides and the roof.
NOSE_END = ((380, 2405), (2900, 2405), (3200, 2490), (3560, 2700), (3900, 2900), (4150, 3060), (4320, 3260))
# Flat middle of the nose, then a rounded corner.
PANEL_HALF = 450
CORNER = 1600
# Half width under the foot of the sides: the skirt of the nose comes in.
SKIRT_WIDTH = ((380, 1180), (470, 1300), (620, 1385), (800, 1435), (1000, 1464))


def nose_half_width(z):
    return smooth(SKIRT_WIDTH, z) if z < 1000 else half_width(z)


def nose_point(u, z, depth=0):
    """A place of the left half of the nose. `u` is the distance from the middle up to PANEL_HALF, then along the corner, up to
    PANEL_HALF + CORNER at the joint with the sides. `depth` goes inwards, straight to the rear and the middle."""
    width, front, end = nose_half_width(z), smooth(FRONT_LINE, z), interpolate(NOSE_END, z)
    panel = min(PANEL_HALF, 0.45 * width)
    if u <= PANEL_HALF:
        share, turn = u / PANEL_HALF, 0
        x, s = panel * share, front
    else:
        turn = math.pi / 2 * (u - PANEL_HALF) / CORNER
        x, s = panel + (width - panel) * math.sin(turn), front + (end - front) * (1 - math.cos(turn))
    # The middle bulges a little, so that it is not flat.
    s -= 35 * max(0, 1 - (x / (1.6 * panel)) ** 2) if panel else 0
    return x - depth * math.sin(turn), s + depth * max(math.cos(turn), 0.15 if depth else 0), z


def nose_u(x, z):
    """The `u` of a place seen from the front."""
    width = nose_half_width(z)
    panel = max(min(PANEL_HALF, 0.45 * width), 1e-6)
    if x <= panel:
        return PANEL_HALF * x / panel
    return PANEL_HALF + CORNER * math.asin(min(1, (x - panel) / (width - panel))) / (math.pi / 2)
