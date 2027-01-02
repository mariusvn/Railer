"""Places in the cab: x to the left, y to the rear, z up, millimetres, in the axes of the locomotive.

Plain Python: also used by Blender and by the scripts that draw and paint. Method and confidence: REFERENCES.md.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb63500.dimensions import *  # noqa: E402, F403
from assets.cad.bb63500.dimensions import CAB_FRONT, CAB_REAR, cab_half_width, roof_height  # noqa: E402
from assets.cad.z27500.cab_frame import Panel, cross, dot, subtract, unit  # noqa: E402, F401

FLOOR = 1660
LINING = 45
FRONT_WALL, REAR_WALL = CAB_FRONT + LINING, CAB_REAR - LINING
# Desk against the wall of the large hood: its section from the wall down to the floor, (y, z).
DESK_HALF = 530
DESK_BACK, DESK_TOP = FRONT_WALL, 2930
DIALS_TOP, DIALS_FOOT = (2990, 2930), (3115, 2652)
TABLE_EDGE = (3545, 2588)
DESK_FACE = 3562
# First post on the left, in front of the large hood. Second one on the right, towards the small hood.
EYE = (935, 3610, 3030)
REAR_EYE = (-935, 3720, 3030)
STOOLS = ((985, 3640), (-985, 3760))
SEAT_HEIGHT = FLOOR + 700
LEVERS = (3330, 2392)
HUB = (DESK_HALF + 14, DESK_HALF + 150)
VALVE = (765, 3010)
VALVE_TOP = 2605


def between(a, b, share=0.5):
    return tuple(p + (q - p) * share for p, q in zip(a, b))


def sloping(top, foot):
    """Panel over a face of the desk, its origin in the middle. It looks at the driver."""
    (y0, z0), (y1, z1) = top, foot
    y, z = between(top, foot)
    return Panel((0, y, z), (0, z0 - z1, y1 - y0))


PANELS = {
    "dials": sloping(DIALS_TOP, DIALS_FOOT),
    "table": sloping(DIALS_FOOT, TABLE_EDGE),
    # Speed recorder on the front wall, beside the pane.
    "recorder": Panel((700, FRONT_WALL + 150, 2840), (0, 1, 0)),
    "front_wall": Panel((0, FRONT_WALL, 0), (0, 1, 0)),
    "rear_wall": Panel((0, REAR_WALL, 0), (0, -1, 0)),
    "left_side": Panel((DESK_HALF, 0, 0), (1, 0, 0)),
    "right_side": Panel((-DESK_HALF, 0, 0), (-1, 0, 0)),
}
TABLE_SIZE = (2 * DESK_HALF - 60, math.dist(DIALS_FOOT, TABLE_EDGE) - 34)
DIALS_SIZE = (2 * DESK_HALF - 60, math.dist(DIALS_TOP, DIALS_FOOT) - 26)
# Gauges on the sloping panel: (u, v, radius of the bezel).
GAUGES = {"main": (-250, 12, 66), "equalising": (-392, -62, 38), "cylinder": (-102, -66, 41), "engine": (72, 44, 55), "charge": (252, 8, 36)}
AMMETER = (80, -72)
RECORDER_DIAL = (0, 62)
# Clock in the dial of the recorder.
RECORDER_CLOCK = (0, 29.2)
# Front of the radio on the desk, which faces the rear.
RADIO_PLACES = {name: (346, 2968, DESK_TOP + height) for name, height in {"button_radio_1": 148, "button_radio_2": 82, "button_radio_3": 24, "knob_radio_1": 182, "knob_radio_2": 112, "knob_radio_3": 52}.items()}
# Row of tumbler switches at each post: first one, then the step. The left post mirrors the right one.
SWITCHES = {"left": (-382, -92), "right": (304, -92)}
SWITCH_STEP = 26
BUTTONS = {"vigilance": (-430, 96), "pump": (-350, 104), "start": (-290, 62), "stop": (-234, 104), "shunt": (-350, 44), "emergency": (-440, 8)}
