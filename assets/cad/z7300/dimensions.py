"""Sizes of the Z 7300, millimetres. x to the left, y to the rear, z above the rails.

Both cars are modelled in the same frame: their cab towards -Y, the origin halfway between the pivots, which is the one of
the game. `place(s)` turns a distance behind the buffers, as read on the photos, into y. Method and confidence: REFERENCES.md.
Plain Python: Blender and the painting scripts read it too.
"""

import math

# The 50.2 m of the set go from coupler to coupler, which stand ahead of the buffers.
SET_LENGTH, COUPLER = 50200, 165
# From the buffers to the middle of the gap between the cars, and what the readings on the photos count for it.
CAR_LENGTH, CAR_END = SET_LENGTH // 2 - COUPLER, 25100
SCALE = CAR_LENGTH / CAR_END
# From the buffers to the origin: the same for both cars, since the game draws one cab for both ends.
NOSE = 12560
PIVOTS = {"m": 17850, "r": 18250}
WHEELBASE, WHEEL_RADIUS = 2600, 500
# Of the trailer.
SMALL_RADIUS = 445
HALF_WIDTH = 1424
BODY_END = 24870
SIDES = (-1, 1)
CARS = ("m", "r")


def place(s):
    return s * SCALE - NOSE


# Side wall: (height, half width). Upright up to the belt, then slightly curved inwards.
SECTION = ((760, 1424), (2050, 1424), (2600, 1416), (3000, 1401), (3270, 1382))
BENDS = tuple(z for z, _ in SECTION[1:-1])
# Roof, from the top of the side to the middle: (x, z). The first slope has three mouldings.
ROOF = ((1382, 3270), (1355, 3330), (1255, 3440), (1130, 3560), (980, 3650), (600, 3705), (0, 3725))
WALL_TOP = 3270
SILL_TOP, SILL_BOTTOM, SILL_SHALLOW = 1005, 760, 890
FLOOR = 1230

# Nose. The front is a plane that leans back above the knee. `s` is the distance behind the buffers.
KNEE, FRONT_FOOT, LEAN = 1993, 234, 0.27
APRON_BOTTOM, APRON_MIDDLE = 1207, 1390
EDGE_RADIUS = 55
# Outline of the front before its soft edge: (x, z), then the matching points of the body behind the joint.
FRONT_OUTLINE = ((1350, 3240), (1322, 3330), (1211, 3480), (1090, 3570), (949, 3629), (600, 3652), (0, 3665))
# Joint between the nose and the body: (height, s).
JOINT = ((1183, 291), (1231, 311), (2558, 673), (3270, 930), (3330, 950), (3440, 990), (3560, 1030), (3650, 1045), (3725, 1045))

# Openings of the sides: outer edges of the frames, as (first, last) behind the buffers.
WINDOW_HEIGHTS = (2000, 3030)
WINDOW, NARROW = 1330, 655
DOOR_BOTTOM, DOOR_TOP = 800, 3222
DOORS = {"m": ((5600, 6680), (23500, 24580)), "r": ((6030, 7110), (23450, 24530))}
DOOR_TRAVEL, DOOR_OUTWARDS = 740, 62
BIG_WINDOWS = {"m": (7690, 9650, 11630, 13550, 15490, 17150, 18840, 20540), "r": (4000, 8770, 10430, 12080, 13770, 15470, 17150, 18830, 20490)}
NARROW_WINDOWS = {"m": (5140, 21720), "r": (5420, 7590, 21670)}
# On one side only: the blank panel in the place of a window, and what the toilets have.
BLANK = {"m": (-1, 13550), "r": (1, 12080)}
SMALL_WINDOW = {"m": (-1, 22880), "r": (1, 22820)}
SERVICE_DOOR = {"m": (3490, 4560, 1265, 3115), "r": (2482, 2970, 1204, 3150)}
GRILLE = (1960, 2410, 1215, 2520)
# Last part of the cab wall that goes with the nose.
CAB_WALL = 2440
CAB_WINDOW = ((1186, 2547), (1715, 2547), (1880, 3190), (1362, 3190))
WHEELSET_PLACES = tuple(sign * WHEELBASE / 2 for sign in (-1, 1))


def half_width(z):
    points = SECTION
    if z <= points[0][0]:
        return points[0][1]
    for (z0, x0), (z1, x1) in zip(points, points[1:]):
        if z <= z1:
            return x0 + (x1 - x0) * (z - z0) / (z1 - z0)
    return points[-1][1]


def roof_height(x):
    x = abs(x)
    for (x1, z1), (x0, z0) in zip(ROOF, ROOF[1:]):
        if x >= x0:
            return z0 + (z1 - z0) * (x - x0) / (x1 - x0)
    return ROOF[-1][1]


def joint(z):
    """Distance behind the buffers of the joint between the nose and the body."""
    points = JOINT
    if z <= points[0][0]:
        return points[0][1]
    for (z0, s0), (z1, s1) in zip(points, points[1:]):
        if z <= z1:
            return s0 + (s1 - s0) * (z - z0) / (z1 - z0)
    return points[-1][1]


def front(z):
    """Distance behind the buffers of the front face."""
    return FRONT_FOOT + LEAN * max(0, z - KNEE)


def pivot(car, index):
    return (index - 0.5) * PIVOTS[car]


__all__ = [name for name in dir() if not name.startswith("_")]
assert math.isclose(half_width(3270), ROOF[0][0])
