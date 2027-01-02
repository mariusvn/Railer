"""Places in cab 1, in the axes of the locomotive: x to the left, y to the rear, z up, millimetres.

Heights and distances were read on the longitudinal section of the maker, widths on photos of the desk, set by the size
of the gauges. Plain Python: also used by Blender and by the scripts that draw and paint.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.cc6500.dimensions import *  # noqa: E402, F403
from assets.cad.cc6500.dimensions import CAB_V, FRONT_HALF_WIDTH, WINDSCREEN_FOOT, WINDSCREEN_LEAN, half_width  # noqa: E402
from assets.cad.z27500.cab_frame import Panel, cross, dot, subtract, unit  # noqa: E402, F401

FLOOR = 1500
# Top of the desk of the driver, and of the table on its right.
DESK, TABLE = 2466, 2440
DESK_FRONT, DESK_BACK = -8165, -8800
SILL, SOFFIT, CEILING = 2642, 3262, 3475
REAR_WALL = -7352
LINING = 62
DRIVER = 623
EYE = (DRIVER + 10, -8040, 2860)
PANEL_HEIGHT = 285
LEAN = math.radians(22)
# Instrument panels, from left to right: width and bearing from straight ahead towards the left.
PANEL_SHAPES = {"gauges": (336, 20), "meters": (258, 0), "notches": (176, -8), "speed": (196, -22)}
FIRST_JOINT = (1067.7, -8489.0)


def arc_of_panels():
    """Foot of each panel, one after the other."""
    x, y = FIRST_JOINT
    places = {}
    for name, (width, bearing) in PANEL_SHAPES.items():
        turn = math.radians(bearing)
        ahead, left = (-math.cos(turn), -math.sin(turn)), turn
        places[name] = ((x + ahead[0] * width / 2, y + ahead[1] * width / 2), left)
        x, y = x + ahead[0] * width, y + ahead[1] * width
    return places


def leaning(x, y, z, turn, lean=LEAN):
    return Panel((x, y, z), (-math.sin(turn) * math.cos(lean), math.cos(turn) * math.cos(lean), math.sin(lean)))


PANELS = {name: leaning(x, y, DESK + 6, turn) for name, ((x, y), turn) in arc_of_panels().items()}
WHEEL = (DRIVER, -8390, 2534)
WHEEL_RADIUS = 226
CONSOLE_LEAN, LID_LEAN = math.radians(13), math.radians(9)
PANELS |= {
    # (u, v) = (-x, distance ahead of the middle) on both tables.
    "desk": Panel((0, 0, DESK), (0, 0, 1), (0, -1, 0)),
    "side_top": Panel((0, 0, DESK + 8), (0, 0, 1), (0, -1, 0)),
    "table": Panel((0, 0, TABLE), (0, 0, 1), (0, -1, 0)),
    "console": Panel(WHEEL, (0, math.sin(CONSOLE_LEAN), math.cos(CONSOLE_LEAN)), (0, -1, 0.2)),
    "lid": Panel((DRIVER, -8396, 2574), (0, math.sin(LID_LEAN), math.cos(LID_LEAN)), (0, -1, 0.2)),
    # Row of switches on the slanted front edge, below the wheel.
    "switches": Panel((DRIVER, -8171.5, 2405.5), (0, 121, 87)),
    "apron": Panel((0, DESK_FRONT, 0), (0, 1, 0)),
    "side_box": Panel((1203, -8640, 2580), (0, 1, 0)),
    "radio": leaning(-96, -8585, TABLE + 4, math.radians(-13), math.radians(24)),
    "left_wall": Panel((half_width(8240) - LINING - 6, -8240, 2960), unit((-1, 0.0406, 0))),
    "rear_wall": Panel((0, REAR_WALL, 0), (0, -1, 0)),
}


def board_corners(name):
    """Corners of an instrument panel in its own axes: the panels lean back from an arc, so their heads open like a fan."""
    names = list(PANEL_SHAPES)
    index, half = names.index(name), PANEL_SHAPES[name][0] / 2
    head = []
    for sign, other in ((-1, index - 1), (1, index + 1)):
        corner = PANELS[name].place(sign * half, PANEL_HEIGHT)
        if 0 <= other < len(names):
            beside = PANELS[names[other]].place(-sign * PANEL_SHAPES[names[other]][0] / 2, PANEL_HEIGHT)
            corner = tuple((p + q) / 2 for p, q in zip(corner, beside))
        head.append(PANELS[name].onto(corner))
    return [(-half, 0), (half, 0), head[1], head[0]]


def front_depth(z):
    return WINDSCREEN_FOOT + WINDSCREEN_LEAN * (z - 2600)


def front_lining(x, z, depth=0):
    """Inner side of the front face. Depth goes outwards."""
    return x, -(front_depth(z) - CAB_V * abs(x)) + LINING - depth, z


def post_edges(z):
    """Flat lining between the side wall and a windscreen, on the left."""
    side_d = front_depth(z) - CAB_V * FRONT_HALF_WIDTH - 235
    return (half_width(side_d) - LINING, -side_d, z), front_lining(1196, z)


def post_panel():
    (a, b), (c, _) = post_edges(2800), post_edges(3200)
    normal = unit(cross(subtract(b, a), subtract(c, a)))
    normal = normal if normal[1] > 0 else tuple(-value for value in normal)
    return Panel(tuple((p + q) / 2 for p, q in zip(*post_edges(2960))), normal)


PANELS["post"] = post_panel()
PANELS["pillar"] = Panel(front_lining(0, 2900), unit((0, 1, -WINDSCREEN_LEAN)))

KVB, WHEELS, SCREEN = (-72, 236), (-70, 182), (94, 222)
KVB_BUTTONS = {"VAL": -63.5, "MV": -41.5, "FC": -18.5, "TEST": 4.5, "SF": 60.5}
KVB_ROW, KVB_CAP_TOP = -20.5, 11.4
KVB_LAMPS = {"speed": (19, 18.4), "brake": (34, 18.4), "ground": (23.2, -20.5), "train": (38.2, -20.5)}
KVB_SIGNAL = (61, 20)
GAUGES = {"main": (-98, 76, 58), "pipe": (14, 92, 46), "cylinder": (110, 118, 43)}
# Box of twelve signs: four columns, three rows.
LAMP_COLUMNS, LAMP_ROWS = (-37.5, -12.5, 12.5, 37.5), (25, 0, -25)
# Wheels of the KVB: middle from that of their panel, digit at rest. One side of the drum carries one digit.
KVB_DRUMS = {"kvb_wheel_v1": (-76, 1), "kvb_wheel_v2": (-65, 0), "kvb_wheel_l": (-36, 0), "kvb_wheel_d1": (-13, 0), "kvb_wheel_d2": (-3, 5), "kvb_wheel_d3": (7, 7)}
DRUM_ROW, DRUM_WIDTH, DRUM_SIDE, DRUM_LIFT = -4, 8.4, 8.7, 5.6
DRUM_RADIUS = DRUM_SIDE / 2 / math.tan(math.pi / 10)
METERS, METER_V, METER_HEIGHT = (-102, -51, 0, 51, 102), 163, 108
SPEED_DIAL = (0, 196)
CLOCK = (23, 186, 20)
# Repeater of the notches: middle of its disc, and lift of the numbers behind its window.
REPEATER, REPEATER_LIFT, NOTCHES = (0, 182), 11.5, 48
BATTERY, BATTERY_ROOM = (0, 62), 82
BOX_DEPTH = 46
# Tumblers of the slanted edge: two rows of nine, then the switch with a key. The strip goes farther to the right of the wheel.
TUMBLERS, TUMBLER_ROWS = tuple(-134 + 27 * k for k in range(9)), (33, -33)
STRIP_LEFT, STRIP_RIGHT, STRIP_KEY = 200, 240, (166, 0)
# On the desk, as (x, distance ahead).
CONTROLS = {
    "surcharge": (1000, 8462), "socket": (936, 8474), "screw_button": (1016, 8392), "big_flow": (1026, 8318), "brake": (954, 8352), "cut_out": (890, 8494), "rearm": (898, 8372),
    "key_left": (884, 8254), "alert": (306, 8452), "alert_off": (248, 8446), "desk_light": (226, 8366), "acknowledge": (292, 8240), "wipers": (192, 8246), "plug": (352, 8262),
}  # fmt: skip
# On the radio box.
RADIO_FLAPS, WIPER_SELECTOR, WIPER_FLOW = {"left": 72, "room": 118, "right": 164}, (118, 88), (118, 16)
WIPER_BUTTONS = {"wipers": (86, 42), "washer": (150, 42)}
RADIO_KNOBS, RADIO_ALARM = {"mode": (-166, 158), "volume": (-166, 124)}, (-160, 36)
APRON_BUTTONS = {"left": (-905, 2400), "right": (-345, 2400)}
SOUND_KNOB = (20, 0)
HEATING_KNOB = (20, -8378, 2230)
# From the seat its head stays just below the meters, as on the photo of CC 6558.
LID = (264, 300, 36)
EMERGENCY, DIRECT_BRAKE = (1170, 8540), (1172, 8316)
HORN, PANTOGRAPH = (48, 8420), (-96, 8440)
