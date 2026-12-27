"""Outer surface of the bodies as plain functions, shared by the model and the livery projection."""

import math
from bisect import bisect_right

try:
    from .train_dimensions import CAB_SEAM, PANEL_HALF_WIDTH
except ImportError:  # loaded by Blender or a plain Python, outside the package
    from train_dimensions import CAB_SEAM, PANEL_HALF_WIDTH

# Cross-section: (height, half width).
SECTION = [
    (240, 1265), (420, 1335), (550, 1365), (700, 1400), (930, 1435), (1150, 1457), (1350, 1470),
    (1500, 1475), (2100, 1475), (2340, 1465), (2450, 1453), (2750, 1415), (3040, 1350), (3120, 1329),
    (3310, 1275), (3540, 1203), (3700, 1140), (3820, 1066), (3885, 985), (3935, 800),
]  # fmt: skip
# Under the cab the sides turn inwards more than along the car.
NOSE_SECTION = [(270, 1105), (330, 1180), (420, 1253), (550, 1325), (740, 1395)] + SECTION[4:]
# Edge of the central front panel, seen from the side: (height, distance from the coupler face).
FRONT_EDGE = [
    (270, 1350), (330, 1050), (420, 760), (550, 540), (740, 440), (930, 400), (1150, 370), (1350, 345),
    (1475, 330), (1600, 370), (1860, 470), (2020, 530), (2335, 680), (2750, 960), (3070, 1240), (3340, 1540),
    (3510, 1770), (3610, 1930), (3710, 2120), (3830, 2430), (3890, 2700), (3920, 2930), (3935, 3150),
]  # fmt: skip
# How far the rounded corner reaches behind that edge.
CORNER_DEPTH = [
    (270, 500), (420, 800), (930, 900), (1860, 930), (2750, 1130), (3160, 1120), (3510, 1150), (3830, 900), (3935, 400),
]  # fmt: skip
# Rear edge of the nose skirt, in front of the motor bogie.
SKIRT_END = [(270, 2050), (330, 2250), (420, 2460), (550, 2560), (740, 2690), (930, 2850)]


def interpolate(table, value):
    index = min(max(bisect_right(table, (value, math.inf)) - 1, 0), len(table) - 2)
    (x0, y0), (x1, y1) = table[index], table[index + 1]
    return y0 + (y1 - y0) * (value - x0) / (x1 - x0)


def smooth(table, value):
    """Cubic interpolation without overshoot, so that the nose has no visible facets."""
    index = min(max(bisect_right(table, (value, math.inf)) - 1, 0), len(table) - 2)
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
        y0 * (1 + 2 * t) * (1 - t) ** 2
        + span * tangent(index) * t * (1 - t) ** 2
        + y1 * t * t * (3 - 2 * t)
        + span * tangent(index + 1) * t * t * (t - 1)
    )


def half_width(z):
    return interpolate(SECTION, z)


def nose_half_width(z):
    return smooth(NOSE_SECTION, z) if z < 930 else half_width(z)


def front_edge(z):
    return smooth(FRONT_EDGE, z)


def corner_depth(z):
    return smooth(CORNER_DEPTH, z)


def nose_end(z):
    return CAB_SEAM if z >= 930 else interpolate(SKIRT_END, z)


def nose_corner(z, angle):
    """Point (half width, s) of the rounded corner, from 0 at the front panel to 90 degrees at the side."""
    turn = math.radians(angle)
    return (
        PANEL_HALF_WIDTH + (nose_half_width(z) - PANEL_HALF_WIDTH) * math.sin(turn),
        front_edge(z) + corner_depth(z) * (1 - math.cos(turn)),
    )


def nose_angle(z, x):
    share = (abs(x) - PANEL_HALF_WIDTH) / max(nose_half_width(z) - PANEL_HALF_WIDTH, 1e-6)
    return math.degrees(math.asin(min(max(share, 0), 1)))


def corner_length(z, angle):
    """Length along the corner from the side of the car to the given angle."""
    steps = 24
    points = [nose_corner(z, 90 + (angle - 90) * step / steps) for step in range(steps + 1)]
    return sum(math.dist(a, b) for a, b in zip(points, points[1:]))


def front_panel(z, x):
    """Point (x, s, z) of the central front panel, slightly bulged."""
    step = 5
    ds = front_edge(min(z + step, 3935)) - front_edge(z - step)
    dz = min(z + step, 3935) - (z - step)
    length = math.hypot(ds, dz)
    bulge = 55 * (1 - (x / PANEL_HALF_WIDTH) ** 2)
    return x, front_edge(z) - bulge * dz / length, z + bulge * ds / length
