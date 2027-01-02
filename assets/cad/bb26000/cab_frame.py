"""Places in the cab 1, in the axes of the locomotive: x to the left, y to the rear, z up, millimetres.

Plain Python: also used by Blender and by the scripts that draw and paint. Method and confidence: REFERENCES.md.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb26000.locomotive_dimensions import corner_front, corner_rear, front_width, half_width  # noqa: E402
from assets.cad.z27500.cab_frame import Panel, cross, dot, subtract, unit  # noqa: E402, F401

FLOOR = 1520
DESK = 2310
CEILING = 3560
BULKHEAD = -6032
# The driver sits behind the left window, in the middle of an arc of seven panels.
DRIVER = 560
CENTRE_Y = -7120
ARC = 720
LEAN = math.radians(24)
PANEL_HEIGHT = 288
PANEL_FOOT = 12
# Name: (bearing from straight ahead towards the left, width at the foot, width at the top).
PANEL_SHAPES = {
    "speaker_left": (51.5, 136, 108), "gauges": (33.5, 246, 206), "kvb": (11, 226, 206), "speed": (-10.5, 226, 202),
    "switches": (-32, 236, 214), "blank": (-54, 236, 206), "speaker_right": (-73, 150, 122),
}  # fmt: skip
EYE = (DRIVER, -6885, 2895)
WHEEL = (DRIVER, -7420, 2410)
WHEEL_RADIUS = 212
# Low and nearly flat: the wheels of the KVB show above the rim, as on the photos taken from the seat.
CONSOLE_LEAN, LID_LEAN = math.radians(11), math.radians(9)
DESK_EDGE = [(1336, -6830), (1240, -6816), (945, -7080), (880, -7126), (730, -7154), (560, -7162), (390, -7154), (240, -7126), (175, -7080), (-90, -6860), (-330, -6860)]


def bearing_place(bearing, radius):
    turn = math.radians(bearing)
    return DRIVER + radius * math.sin(turn), CENTRE_Y - radius * math.cos(turn)


def fascia(bearing):
    """Panel of the arc: its origin is at the middle of its foot."""
    x, y = bearing_place(bearing, ARC)
    turn = math.radians(bearing)
    back = (-math.sin(turn), math.cos(turn))
    return Panel((x, y, DESK + PANEL_FOOT), (back[0] * math.cos(LEAN), back[1] * math.cos(LEAN), math.sin(LEAN)))


def low_panel(x, y, bearing, lean, z):
    turn, tilt = math.radians(bearing), math.radians(lean)
    return Panel((x, y, z), (-math.sin(turn) * math.cos(tilt), math.cos(turn) * math.cos(tilt), math.sin(tilt)))


PANELS = {name: fascia(bearing) for name, (bearing, *_) in PANEL_SHAPES.items()}
PANELS |= {
    "desk": Panel((0, 70, DESK), (0, 0, 1), (0, -1, 0)),
    # Boxes below both wings of the desk, turned towards the knees.
    "low_left": low_panel(1112, -6946, 44, 28, 2110),
    "low_right": low_panel(18, -6962, -44, 28, 2110),
    # Console in the wheel: its lid, and the strip in front of it.
    "lid": Panel((DRIVER, -7416, 2448), (0, math.sin(LID_LEAN), math.cos(LID_LEAN)), (0, -1, 0.2)),
    "lid_front": Panel((DRIVER, -7287, 2391), (0, math.cos(math.radians(28)), math.sin(math.radians(28)))),
    "console": Panel((DRIVER, -7420, 2403), (0, math.sin(CONSOLE_LEAN), math.cos(CONSOLE_LEAN)), (0, -1, 0.2)),
}
# Between the two windows, seen from the seat.
PANELS["post_middle"] = Panel((0, corner_front(3010) + 108, 3010), unit((0, 1, -0.594)))


def side_lining(y, z, depth=0):
    return half_width(z) - 74 - depth, y, z


def front_lining(x, z, depth=0):
    return x, corner_front(z) + 108 + depth, z


KVB = (0, 82)
KVB_BUTTONS = {"VAL": -63.5, "MV": -41.5, "FC": -18.5, "TEST": 4.5, "SF": 60.5}
KVB_ROW, KVB_CAP_TOP = -20.5, 11.4
KVB_LAMPS = {"speed": (19, 18.4), "brake": (34, 18.4), "ground": (23.2, -20.5), "train": (38.2, -20.5)}
KVB_SIGNAL = (61, 20)
INDICATORS = (0, 202)
INDICATOR_COLUMNS, INDICATOR_ROWS = tuple(-79 + k * 22.6 for k in range(8)), (32, 11, -10, -31)
INDICATOR_NAMES = (
    ("DJ", "LS(PT)", "LS(CC)", "SIGNAL", "LS(MT)", "VENT", "AUX", "BA"), ("URG", "FP", "FD", "FE", "FR", "CVS", "CP", "RG"),
    ("PATIN", "SA", "ANTI E", "PCA", "VMA", "RS", "KVB", "BL"), ("M1", "M2", "HA1", "HA2", "OND1", "OND2", "TFP", "LIGNE"),
)  # fmt: skip
STRIPS = (-92, -69, -46, -23)
SPEED_DIAL = (46, 205)
GAUGES = {"main": (6, 205, 53), "cylinder": (-52, 92, 41), "equalising": (58, 92, 41)}


def post_edges(z):
    """Edges of the corner post on the left of the driver: on the side wall, then on the front one."""
    return side_lining(corner_rear(z) + 62, z), front_lining(front_width(z) - 52, z)


def post_panel():
    (a, b), (c, _) = post_edges(3000), post_edges(3300)
    normal = unit(cross(subtract(b, a), subtract(c, a)))
    normal = normal if normal[1] > 0 else tuple(-value for value in normal)
    return Panel(tuple((p + q) / 2 for p, q in zip(a, b)), normal)


PANELS["post"] = post_panel()
