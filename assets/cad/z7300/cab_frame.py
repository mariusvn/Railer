"""Places in the cab: x to the left, y to the rear, z up, millimetres, in the axes of the car. Lengths along the car are
first given behind the buffers (`s`), as everywhere.

Plain Python: also used by Blender and by the scripts that draw and paint. Method and confidence: REFERENCES.md.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.z27500.cab_frame import Panel, cross, dot, subtract, unit  # noqa: E402, F401
from assets.cad.z7300.dimensions import CAB_WALL, KNEE, front, half_width, place  # noqa: E402

FLOOR, TABLE, HOOD = 1500, 2200, 2482
# From the skin to the lining, on the sides and behind the front.
SIDE_LINING, FRONT_LINING = 76, 104
BULKHEAD = place(CAB_WALL - 90)
DRIVER = 650
EYE = (DRIVER, place(1640), 2890)
SEAT = (DRIVER, place(1755))
SECOND_SEAT = (-690, place(1600))
# Main panel: its upper and lower edges as (s, height), then its ends. It leans towards the driver.
PANEL_TOP, PANEL_FOOT = (632, 2452), (772, 2206)
PANEL_HEIGHT = math.dist(PANEL_TOP, PANEL_FOOT)
LEFT_HINGE, RIGHT_HINGE = 1070, 230
LEAN = math.atan2(PANEL_FOOT[0] - PANEL_TOP[0], PANEL_TOP[1] - PANEL_FOOT[1])
# Side panels: how much they turn to the driver, and their width at the foot.
LEFT_TURN, LEFT_WIDTH = math.radians(27), 300
RIGHT_TURN, RIGHT_WIDTH = math.radians(-26), 540
TABLE_EDGE, FASCIA_FOOT = 1120, 2072
# Box of the switches below the wheel: its upper edge and the lower one, as (s, height), and its half widths.
BOX_TOP, BOX_FOOT = (1118, 2184), (1262, 2058)
BOX_HALF = (236, 206)
WHEEL = (DRIVER, place(972), 2308)
WHEEL_RADIUS = 212
WHEEL_LEAN = math.radians(9)


def along(turn):
    """Horizontal direction of a side panel, from its hinge outwards to the left."""
    return math.cos(turn), math.sin(turn)


def side_panel(hinge, turn, width):
    """Panel beside the main one. `turn` is positive on the left. Its origin is at the middle of its foot."""
    dx, dy = along(turn)
    way = 1 if turn > 0 else -1
    origin = (hinge + way * dx * width / 2, place(PANEL_FOOT[0]) + way * dy * width / 2, PANEL_FOOT[1])
    return Panel(origin, (-dy * math.cos(LEAN), dx * math.cos(LEAN), math.sin(LEAN)))


def mitre(hinge, turn):
    """Where the edge between the main panel and a side one meets their upper edge."""
    dx, dy = along(turn)
    rise, back = PANEL_TOP[1] - PANEL_FOOT[1], PANEL_TOP[0] - PANEL_FOOT[0]
    return hinge + (dx * math.cos(LEAN) * back + math.sin(LEAN) * rise) / (dy * math.cos(LEAN))


PANELS = {
    "main": Panel((DRIVER, place((PANEL_TOP[0] + PANEL_FOOT[0]) / 2), (PANEL_TOP[1] + PANEL_FOOT[1]) / 2), (0, math.cos(LEAN), math.sin(LEAN))),
    "left": side_panel(LEFT_HINGE, LEFT_TURN, LEFT_WIDTH),
    "right": side_panel(RIGHT_HINGE, RIGHT_TURN, RIGHT_WIDTH),
    # Seen from above, with the front upwards.
    "table": Panel((DRIVER, place(950), TABLE), (0, 0, 1), (0, -1, 0)),
    "fascia": Panel((DRIVER, place(TABLE_EDGE), (TABLE + FASCIA_FOOT) / 2), (0, 1, 0)),
    "switches": Panel((DRIVER, place((BOX_TOP[0] + BOX_FOOT[0]) / 2), (BOX_TOP[1] + BOX_FOOT[1]) / 2), (0, BOX_TOP[1] - BOX_FOOT[1], BOX_FOOT[0] - BOX_TOP[0])),
    "console": Panel(WHEEL, (0, math.sin(WHEEL_LEAN), math.cos(WHEEL_LEAN)), (0, -1, 0.2)),
    # Inside the wheel, just above its rim: from the seat the three gauges are clear.
    "lid": Panel((DRIVER, place(950), 2330), (0, 0.16, 1), (0, -1, 0.2)),
    "post": Panel((0, place(front(3000)) + FRONT_LINING + 60, 3000), (0, 1, -0.27)),
    "left_wall": Panel((half_width(2930) - SIDE_LINING, place(1000), 2930), (-400, 0, -15)),
    "doors": Panel((1205, place(742), 2533), (-math.sin(LEFT_TURN), math.cos(LEFT_TURN), 0.45)),
    "bulkhead": Panel((0, BULKHEAD, 0), (0, -1, 0)),
}
SWITCH_BOX_HEIGHT = math.dist(BOX_TOP, BOX_FOOT)

# Main panel: (u, v) from its middle, read on the photo of the Z 7500 through its four corners.
KVB = (-318, 92)
KVB_BUTTONS = {"VAL": -63.5, "MV": -41.5, "FC": -18.5, "TEST": 4.5, "SF": 60.5}
KVB_ROW, KVB_CAP_TOP = -20.5, 11.4
KVB_LAMPS = {"speed": (19, 18.4), "brake": (34, 18.4), "ground": (23.2, -20.5), "train": (38.2, -20.5)}
KVB_SIGNAL = (61, 20)
INDICATORS = (-166, 92)
INDICATOR_ROWS, INDICATOR_COLUMNS = (24, 0, -24), (-25, 25)
VOLUME = (-288, 30)
GAUGES = {"main": (-352, -52, 66), "pipe": (-236, -36, 50), "cylinder": (-134, -14, 48)}
CLOCK = (-62, 84)
SPEED = (62, 84)
SPEED_WINDOW = (124, 30)
SIGNAL = (196, 84)
STRIPS = {"voltage": (292, 62), "current": (366, 62)}
STRIP_TRAVEL = 88
BATTERY = (330, -80)
# Side panels: u from the middle, v from the foot.
LEFT = {"overcharge": (-78, 190), "neutral_lamp": (0, 190), "isolate": (-78, 104), "neutral": (74, 186)}
# Box of the door buttons above it, on the shelf: from its own middle.
DOOR_BOX = (250, 104)
DOOR_BUTTONS = {"left": -72, "cancel": 0, "right": 72}
DOOR_ROW, LAMP_TEST = -16, 82
RADIO, HANDSET = (-170, 134), (-44, 126)
# Right column of the radio: height from its middle, finish and kind.
RADIO_BUTTONS = {
    "knob_radio_power": (84, "button_yellow", "knob"), "button_radio_signal_test": (46, "button_red", "cap"), "button_radio_controller": (14, "button_yellow", "cap"),
    "button_radio_station": (-18, "button_blue", "cap"), "knob_radio_channel": (-50, "button_yellow", "knob"), "button_radio_alarm": (-92, "button_red", "large"),
}  # fmt: skip
RADIO_COLUMN = 30
RIGHT_LAMPS = {"white": (92, 196), "green": (150, 196), "wipers": (212, 120), "heater": (120, 110)}
# Table: u to the right, v to the front.
DIRECT, EMERGENCY, BRAKE_LEVER = (-460, 54), (-566, -36), (-352, -36)
DIMMER, ACKNOWLEDGE, TEST, ALARM, SCREW = (-262, 92), (244, -104), (212, 52), (292, 62), (176, -66)
LAMP_KNOB = (306, -18)
HORN = (504, 10)
# Two pointers on the right of the housing, in the axes of the console.
POINTERS = {"upper": (148, 52), "lower": (148, -44)}
# Tumblers of the box, row by row. The fifth one of the upper row is a blank plate on the photos.
SWITCH_PITCH = 41
TUMBLERS = (
    ("switch_line_breaker", "switch_breaker_closing", "switch_compressors", "switch_service_reset", "switch_pantograph", "switch_heating", "switch_heated_windscreen", "switch_saloon_light", "switch_service_hold"),
    ("switch_cab_light", "switch_timetable_light", "switch_panel_light", "switch_tail_lights", "switch_headlights", "", "switch_cab_heating", "button_vigilance_alarm_off", "button_vigilance_test"),
)
SANDING = 330
UNDER_DESK = (140, 1012, 1960)


def switch_place(column, row):
    return -182 + column * SWITCH_PITCH, 56 if row == 0 else -56


def side_lining(z):
    return half_width(z) - SIDE_LINING


def front_lining(z):
    """Lining behind the windscreens, which lean back."""
    return place(front(z)) + FRONT_LINING


__all__ = [name for name in dir() if not name.startswith("_")]
assert KNEE < TABLE
