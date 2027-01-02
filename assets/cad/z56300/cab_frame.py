"""Places in the cab: x to the left, s to the rear from the coupler, z up, millimetres. Plain Python: also used by Blender and by
the scripts that draw and paint. Method and confidence: REFERENCES.md.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.z27500.cab_frame import Panel, cross, dot, subtract, unit  # noqa: E402, F401
from assets.cad.z56300.dimensions import BODY_MIDDLES, CORNER, PANEL_HALF, half_width, nose_point  # noqa: E402

FLOOR, CEILING = 1180, 3240
BULKHEAD = 3620
EYE = (0, 2080, 2580)
# The seat and the eye keep the heights of the cab of the Z 27500, whose desk frame this moves: see cab_room.py.
SEAT_SHIFT = (0, 1430, 2090)
DESK = 2105
# Foot of the instrument panels on the desk, left half: (x, s).
FOOT = ((0, 1100), (310, 1100), (590, 1245), (800, 1600))
PANEL_HEIGHT, LEAN = 262, 22
# Edge of the desk, left half.
EDGE = [(0, 1468), (150, 1468), (290, 1478), (400, 1505), (480, 1548), (545, 1612), (596, 1690), (640, 1772), (700, 1830), (770, 1850), (830, 1850)]
LEDGE = 2352
# Cabinets with the monitors, beside the windscreen: foot of their face, left half.
CABINET = ((585, 1300), (805, 1655))
CABINET_HEIGHTS = (2400, 3130)
# They lean towards the driver, like the windscreen beside them.
CABINET_LEAN = 13


def leaning(a, b, z, lean):
    """Panel that stands on a line of the plan, seen from the driver. Its origin is in the middle of its foot."""
    along = unit((b[0] - a[0], b[1] - a[1], 0))
    flat = (-along[1], along[0], 0)
    flat = flat if flat[1] > 0 else tuple(-v for v in flat)
    turn = math.radians(lean)
    return Panel(((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, z), (flat[0] * math.cos(turn), flat[1] * math.cos(turn), math.sin(turn)))


PANELS = {
    "centre": leaning((-310, 1100), (310, 1100), DESK, LEAN),
    "screen_left": leaning(FOOT[1], FOOT[2], DESK, LEAN),
    "side_left": leaning(FOOT[2], FOOT[3], DESK, LEAN),
    "monitors_left": leaning(*CABINET, CABINET_HEIGHTS[0], -CABINET_LEAN),
    "desk": Panel((0, 1300, DESK), (0, 0, 1), (0, -1, 0)),
    "bulkhead": Panel((0, BULKHEAD, FLOOR), (0, -1, 0)),
    "corner_left": leaning((420, 1005), (560, 1120), LEDGE, 35),
}
for name in ("screen_left", "side_left", "monitors_left", "corner_left"):
    PANELS[name.replace("left", "right")] = PANELS[name].mirrored()
WIDTHS = {"centre": 620, "screen": math.dist(*FOOT[1:3]), "side": math.dist(*FOOT[2:4]), "monitors": math.dist(*CABINET)}


def on_desk(x, s, w=0):
    """(u, v, w) of a place of the desk, as the other panels give them."""
    return -x, 1300 - s, w


def nose_side(s, z, depth):
    """Distance from the middle to the lining of the nose, `depth` inside its skin."""
    low, high = 0.0, float(PANEL_HALF + CORNER)
    for _ in range(30):
        middle = (low + high) / 2
        if nose_point(middle, z, depth)[1] < s:
            low = middle
        else:
            high = middle
    return nose_point(low, z, depth)[0]


def side_wall(s, z, depth=78):
    """Half width of the lining of the cab."""
    outer = half_width(z) - depth
    return min(outer, nose_side(s, z, depth)) if s < 2760 else outer


# Instruments: places on their panels (u, v), millimetres.
DMI = (62, 128)
DMI_GLASS = (204, 150)
DIAL, KVB = (DMI[0] - 42, DMI[1] + 24), (DMI[0] - 42, DMI[1] - 52)
DIAL_RADIUS = 44
GAUGES = {"cylinder": (-152, 176, 43), "pipe": (-152, 74, 43)}
INFORMATION = (-28, 130)
RADIO = (-90, 128)
RADIO_GLASS = (80, 84)
TRAIN_SCREEN = (-8, 130)
# Monitors of the doors: (v, width, height).
MONITORS = {"high": (560, 300, 225), "low": (205, 260, 195)}
SET_SPEED = (-286, 1385)
# Round controls near the edge of the desk, (x, s): each ring stays whole on the top.
EMERGENCY, ACKNOWLEDGE, BRAKE, HORN = (420, 1462), (-318, 1462), (-360, 1395), (-432, 1372)


def body_axes(point):
    """From here to the axes of the front car, in metres of the engine: x left, y up, z forward."""
    x, s, z = point
    return x / 1000, z / 1000, (BODY_MIDDLES[0] - s) / 1000
