"""Sizes of the Corail coaches, millimetres. x to the left, y to the rear, z above the rails.

Measured on photos, see REFERENCES.md. Plain Python: the painting scripts read it too.
"""

import math
from bisect import bisect_right
from dataclasses import dataclass

LENGTH = 26400
SIDES = (-1, 1)
# End wall, and the round corner between it and the sides and the roof.
END, CORNER = 13050, 200
HALF_WIDTH = 1412.5
ROOF_TOP = 4050
SKIRT_BOTTOM = 740
# Livery, as distances along the section: the same as the height up to the roof.
WHITE_BOTTOM, WAIST, BAND_BOTTOM, BAND_TOP, WHITE_TOP = 1000, 1930, 3170, 3253, 3668
SILL = 1220
WINDOW_BOTTOM, WINDOW_TOP = 2045, 3030
# Seam between the floor frame and the side.
FRAME_SEAM = 1150
DOOR_DEPTH = 110
DOOR_BOTTOM, DOOR_TOP = SILL + 4, 3046
RECESS_TOP = 3140
LEAF = 40
WHEELBASE, WHEEL_RADIUS = 2560, 460
FLOOR, CEILING = 1235, 3560


@dataclass(frozen=True)
class Shell:
    """What tells a coach with a saloon (Vtu) from one with compartments (Vu)."""

    pivot: float
    # Middle of each window of the side, its glass.
    windows: tuple
    window_width: float
    # Small windows beyond the doors, or between them and the first window.
    small_windows: tuple
    small_width: float
    # Recess of the door: its edge towards the middle and the one towards the end.
    recess: tuple
    # Door: where it is hinged, where it ends, and its fold.
    hinge: float
    fold: float
    lock: float
    # Opening above the bogie, towards the middle and towards the end.
    bogie_opening: tuple
    # Where the skin is cut in lengths, between two windows: one length is one piece of texture, and a piece as long as the
    # coach would decide of the resolution of all the others.
    joints: tuple


VTU = Shell(9153, tuple(round(1964 * (k - 4.5)) for k in range(10)), 1440, (11930,), 740, (10410, 11510), 10625, 10930, 11498, (8100, 10040), (-11510, -7856, -3928, 0, 3928, 7856, 11510))
VU = Shell(9500, tuple(1890 * (k - 5) for k in range(11)), 1170, (11080,), 740, (11700, 12630), 12620, 12362, 11810, (8450, 10400), (-13050, -8505, -4725, -945, 2835, 6615, 10600, 13050))


# Half section of the body from the skirt to the top of the roof: (distance along it, x, z, normal x, normal z).
SHOULDER, ROOF = (662.5, 3049, 750), (0, 2300, 1750)


def section(shoulder_steps, roof_steps):
    rows = [(SKIRT_BOTTOM, 1352, SKIRT_BOTTOM, 0.97, -0.25), (WHITE_BOTTOM, 1396, WHITE_BOTTOM, 0.995, -0.1), (1170, HALF_WIDTH, 1170, 1, 0), (3049, HALF_WIDTH, 3049, 1, 0)]
    top = math.acos(SHOULDER[0] / (ROOF[2] - SHOULDER[2]))
    length = 3049
    for k in range(1, shoulder_steps + 1):
        turn = top * k / shoulder_steps
        rows.append((length + SHOULDER[2] * turn, SHOULDER[0] + SHOULDER[2] * math.cos(turn), SHOULDER[1] + SHOULDER[2] * math.sin(turn), math.cos(turn), math.sin(turn)))
    length += SHOULDER[2] * top
    for k in range(1, roof_steps + 1):
        turn = top + (math.pi / 2 - top) * k / roof_steps
        rows.append((length + ROOF[2] * (turn - top), ROOF[2] * math.cos(turn), ROOF[1] + ROOF[2] * math.sin(turn), math.cos(turn), math.sin(turn)))
    return rows


def lengths(shell, y0, y1):
    """Pieces from y0 to y1. They overlap by a tenth of a millimetre, or Blender would weld them again."""
    stops = [y0, *(y for y in shell.joints if y0 + 1 < y < y1 - 1), y1]
    return [(a - 0.1 * (a > y0), b) for a, b in zip(stops, stops[1:])]


class Section:
    """Places points on the faceted body: `along` the section, `y` along the coach, `depth` inwards."""

    def __init__(self, shoulder_steps, roof_steps, corner_steps):
        self.points = section(shoulder_steps, roof_steps)
        self.rows = [point[0] for point in self.points[1:-1]]
        self.top = self.points[-1][0]
        self.corner = [(END - CORNER + CORNER * math.sin(math.pi / 2 * k / corner_steps), CORNER * (1 - math.cos(math.pi / 2 * k / corner_steps))) for k in range(corner_steps + 1)]
        self.columns = [sign * y for y, _ in self.corner[:-1] for sign in SIDES]

    def inset(self, y):
        """Of the round corner at the end."""
        y = abs(y)
        for (y0, d0), (y1, d1) in zip(self.corner, self.corner[1:]):
            if y0 <= y <= y1 + 1:
                return d0 + (d1 - d0) * (y - y0) / (y1 - y0)
        return 0

    def flat(self, along, depth=0):
        """(x, z) of the left half."""
        keys = [point[0] for point in self.points]
        k = min(max(bisect_right(keys, along) - 1, 0), len(keys) - 2)
        a, b = self.points[k], self.points[k + 1]
        t = (along - a[0]) / (b[0] - a[0])
        x, z, nx, nz = (p + (q - p) * t for p, q in zip(a[1:], b[1:]))
        return x - depth * nx, z - depth * nz

    def place(self, side, y, along, depth=0):
        x, z = self.flat(along, depth + self.inset(y))
        return side * x, y, z

    def outline(self, depth, lowest):
        """Of an end wall, from its lower left corner over the roof: (x, z)."""
        half = [self.flat(point[0], depth) for point in self.points if point[0] >= lowest]
        half.insert(0, (self.flat(lowest, depth)[0], lowest))
        return half + [(-x, z) for x, z in half[-2::-1]]
