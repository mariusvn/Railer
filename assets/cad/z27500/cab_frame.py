"""Places in the driving cab, as measured on photos. Plain Python: also used by Blender and by the texture.

Positions are (x, s, z) in millimetres from the desk frame: x to the left, s towards the rear, z
upwards, from the foot of the centre panel, on the desk. Method and confidence: REFERENCES.md.
"""

import math

try:
    from .body_shape import smooth
    from .train_dimensions import MOTOR_CAR_MIDDLE
except ImportError:  # loaded by Blender or a plain Python, outside the package
    from body_shape import smooth
    from train_dimensions import MOTOR_CAR_MIDDLE

# Desk frame, from the coupler face and the rail.
DESK_FOOT = 1980
DESK_HEIGHT = 2380
FLOOR = 1470 - DESK_HEIGHT
CEILING = 3480 - DESK_HEIGHT
BULKHEAD = 3625 - DESK_FOOT
EYE = (0, 650, 480)

# Joints between the panels of the left half, from the desk to the top.
CENTRE_JOINT = ((218, 15, 0), (256, -123, 290))
OUTER_JOINT = ((604, 207, 0), (748, 24, 466))
# Inner edge of the overhead panel, and direction of its lower edge.
OVERHEAD_EDGE = ((692, -100, 470), (675, 182, 1100))
OVERHEAD_FOOT = (271, 612, 59)
# Upper edge of the left panel: (x, z). The same curve bounds the humps on both sides of the windscreen.
HUMP = [(256, 290), (268, 302), (283, 315), (303, 338), (325, 364), (357, 389), (395, 409), (446, 425), (504, 440), (592, 455), (661, 460), (748, 466)]
RIDGE = -230
# Edge of the desk top on the left half, from the middle to the end behind the outer panel: (x, s).
DESK_EDGE = [(0, 379), (180, 379), (205, 374), (262, 364), (290, 367), (312, 380), (350, 430), (415, 510), (468, 560), (510, 584), (560, 590), (620, 580), (700, 556), (770, 540)]


def subtract(a, b):
    return tuple(i - j for i, j in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return sum(i * j for i, j in zip(a, b))


def unit(a):
    length = math.sqrt(dot(a, a))
    return tuple(i / length for i in a)


def world(point):
    """From the desk frame to the frame of the motor car: x left, y rear, z up, from the pivot middle."""
    x, s, z = point
    return x, s + DESK_FOOT - MOTOR_CAR_MIDDLE, z + DESK_HEIGHT


class Panel:
    """Flat surface with its own axes: u to the right of the viewer, v upwards, w towards the viewer."""

    def __init__(self, origin, normal, up=(0, 0, 1)):
        self.origin, self.w = origin, unit(normal)
        across = dot(up, self.w)
        self.v = unit(tuple(a - across * b for a, b in zip(up, self.w)))
        self.u = cross(self.v, self.w)

    def direction(self, u, v, w=0):
        return tuple(u * a + v * b + w * c for a, b, c in zip(self.u, self.v, self.w))

    def place(self, u, v, w=0):
        return tuple(a + b for a, b in zip(self.origin, self.direction(u, v, w)))

    def local(self, point):
        offset = subtract(point, self.origin)
        return dot(offset, self.u), dot(offset, self.v), dot(offset, self.w)

    def onto(self, point):
        """Nearest point of the panel, as (u, v)."""
        return self.local(point)[:2]

    def mirrored(self):
        flip = lambda a: (-a[0], a[1], a[2])
        return Panel(flip(self.origin), flip(self.w), flip(self.v))


def through(foot, top, third, measured):
    """Panel through three points, with its origin at the foot of the measured one."""
    normal = unit(cross(subtract(top, foot), subtract(third, foot)))
    normal = normal if normal[1] > 0 else tuple(-a for a in normal)
    distance = dot(subtract(measured, foot), normal)
    return Panel(tuple(a - distance * b for a, b in zip(measured, normal)), normal)


def front_panel():
    return through(*CENTRE_JOINT, OUTER_JOINT[0], (426, 37, 147))


def outer_panel():
    foot, top = OUTER_JOINT
    return through(foot, top, (foot[0] + 66, foot[1] + 128, foot[2]), (737, 285, 182))


def overhead_panel():
    foot, top = OVERHEAD_EDGE
    return through(foot, top, tuple(a + b for a, b in zip(foot, OVERHEAD_FOOT)), (700, -80, 485))


PANELS = {
    "left": front_panel(),
    "centre": Panel((0, -63, 164), (0, 0.903, 0.43)),
    "outer_left": outer_panel(),
    "overhead_left": overhead_panel(),
    "desk": Panel((0, 0, 0), (0, 0, 1), (0, -1, 0)),
    "rest": Panel((0, 200, 62), (0, 0, 1), (0, -1, 0)),
    "rest_front": Panel((0, 376, 0), (0, 1, 0)),
    "keyboard": Panel((-608, 375, 26), (0.203, 0.084, 0.976), (-0.904, -0.375, 0.206)),
    "cabinet": Panel((-1095, 820, -120), (1, 0, 1)),
    "breakers": Panel((-1000, 820, -560), (1, 0, 0)),
    "bulkhead": Panel((0, BULKHEAD, 0), (0, -1, 0)),
}
for name in ("left", "outer_left", "overhead_left"):
    PANELS[name.replace("left", "right")] = PANELS[name].mirrored()


# KVB panel, on the centre panel: its middle, then (x, y) from it. Measured on the close-up of REFERENCES.md.
KVB = (-3.5, -76)
KVB_BUTTONS = {"VAL": -63.5, "MV": -41.5, "FC": -18.5, "TEST": 4.5, "SF": 60.5}
KVB_BUTTON_ROW, KVB_CAP_TOP = -20.5, 11.4
KVB_LAMPS = {"speed": (19, 18.4), "brake": (34, 18.4), "ground": (23.2, -20.5), "train": (38.2, -20.5)}
KVB_SIGNAL = (61, 20)


def hump_height(x):
    x = min(max(abs(x), HUMP[0][0]), HUMP[-1][0])
    return smooth(HUMP, x)


def hump_stations(level):
    """Distances from the middle where the curve of a hump is drawn, from its foot to its outer end."""
    fine = [*range(HUMP[0][0], 460, 12), *range(460, 600, 28), *range(600, HUMP[-1][0] - 20, 45), HUMP[-1][0]]
    return fine if not level else [*fine[::4], fine[-1]]


def panel_of(x):
    """Name of the front panel at this distance from the middle of the desk."""
    if abs(x) <= CENTRE_JOINT[1][0]:
        return "centre"
    return "left" if x > 0 else "right"


def on_front(x, z, name=None):
    """Point of a front panel at this height, seen along s."""
    panel = PANELS[name or panel_of(x)]
    offset = panel.w[0] * (x - panel.origin[0]) + panel.w[2] * (z - panel.origin[2])
    return x, panel.origin[1] - offset / panel.w[1], z
