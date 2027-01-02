"""Places in cab 1, in the axes of the locomotive: x to the left, y to the rear, z up, millimetres.

Plain Python: also used by Blender and by the scripts that draw and paint. Method and confidence: REFERENCES.md. The floor and
the rear wall stand where those of the BB 26000 do, which took over this cab: doors, machine room and extinguisher are shared.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb7200.dimensions import EAVE, GLASS_FOOT, HALF_WIDTH, windscreen  # noqa: E402
from assets.cad.z27500.cab_frame import Panel, cross, dot, subtract, unit  # noqa: E402, F401

FLOOR, BULKHEAD, CEILING = 1520, -6032, 3520
TABLE = 2440
PANEL_TOP = 2740
# The driver sits behind the left window.
DRIVER = 640
EYE = (DRIVER, -6630, 2950)
SEAT_Y = -6540
# 13 mm clear of the instruments at its top, 20 mm above the table at its foot.
WHEEL = (DRIVER, -7064, 2556)
WHEEL_RADIUS = 230
WHEEL_LEAN = math.radians(20)
# Seen from above, the tops of the panels from left to right, and how far their feet are in front of them.
TOPS = [(1372, -7160), (1200, -7320), (868, -7364), (600, -7354), (250, -7296), (88, -7238), (-76, -7172), (-262, -7036)]
NAMES = ("wing", "gauges", "speed", "meters", "screen", "speakers", "switches")
SETBACK = 120
# Front edge of the table, from the left wall to the right end.
TABLE_EDGE = [(1386, -6786), (1168, -6806), (1040, -6846), (900, -6884), (380, -6884), (200, -6868), (-60, -6856), (-322, -6856)]
# Right end of the desk, where its cheek stands.
RIGHT_END = -322
LINING = 62


def offset_line(points, distance):
    """A line beside another one, towards the driver, with its corners on the bisectors."""
    result = []
    for index, (x, y) in enumerate(points):
        normals = []
        for a, b in zip(points[max(index - 1, 0) : index + 1], points[max(index, 1) : index + 2]):
            dx, dy = b[0] - a[0], b[1] - a[1]
            length = math.hypot(dx, dy)
            normals.append((dy / length, -dx / length) if -dx > 0 else (-dy / length, dx / length))
        nx, ny = (sum(n[k] for n in normals) / len(normals) for k in (0, 1))
        share = distance / (nx * nx + ny * ny)
        result.append((x + nx * share, y + ny * share))
    return result


FEET = offset_line(TOPS, SETBACK)


def fascia(index):
    """Panel between two corners: its origin is at the middle of its foot, v goes up its slope."""
    (a, b), (c, d) = FEET[index : index + 2], TOPS[index : index + 2]
    foot, top = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, TABLE), ((c[0] + d[0]) / 2, (c[1] + d[1]) / 2, PANEL_TOP)
    across = unit((b[0] - a[0], b[1] - a[1], 0))
    slope = subtract(top, foot)
    normal = cross(across, slope)
    return Panel(foot, normal if normal[1] > 0 else tuple(-value for value in normal), slope)


PANELS = {name: fascia(index) for index, name in enumerate(NAMES)}
PANEL_HEIGHT = math.hypot(PANEL_TOP - TABLE, SETBACK)
SHAPES = {}
for _index, _name in enumerate(NAMES):
    _corners = [PANELS[_name].local((*p, z))[:2] for p, z in ((FEET[_index], TABLE), (FEET[_index + 1], TABLE), (TOPS[_index + 1], PANEL_TOP), (TOPS[_index], PANEL_TOP))]
    SHAPES[_name] = _corners
BOX_LEAN = math.radians(52)
PANELS |= {
    # Seen from the seat: u to the right is -x, v away from the driver is -y.
    "table": Panel((0, 0, TABLE), (0, 0, 1), (0, -1, 0)),
    # Box of the switches, below the wheel, which leans towards the knees.
    "box": Panel((DRIVER, -6812, 2358), (0, math.cos(BOX_LEAN), math.sin(BOX_LEAN)), (0, -1, 0)),
    "console": Panel(WHEEL, (0, math.sin(WHEEL_LEAN), math.cos(WHEEL_LEAN)), (0, -1, 0.2)),
    # Nearly flat, its head just above the rim of the wheel, as on BB 22200: the instruments stay clear.
    "lid": Panel((DRIVER, -7058, 2588), (0, math.sin(math.radians(12)), math.cos(math.radians(12))), (0, -1, 0.3)),
    "edge": Panel((0, -6872 + 1, TABLE - 42), (0, 1, 0)),
    "left_wall": Panel((HALF_WIDTH - LINING, 0, 0), (-1, 0, 0)),
}


def side_lining(y, z, depth=0):
    """Inner face of the left wall. Near the front it follows the post of the windscreen."""
    return HALF_WIDTH - LINING - depth, y, z


def front_lining(x, z, depth=0):
    """Inner face of the front, parallel to the panes."""
    return x, -windscreen(x, z) + 112 + depth, z


# A flat cover hides the edge between both halves of the front: it carries the notices.
POST_COVER = (82, 11)
PANELS["post_middle"] = Panel(front_lining(0, 2990, POST_COVER[1]), unit((0, 1, 0.218)))

GAUGES = {"main": (-76, 88, 60), "pipe": (32, 122, 42), "cylinder": (114, 148, 37)}
KVB, KVB_BUTTONS = (-52, 268), {"VAL": -63.5, "MV": -41.5, "FC": -18.5, "TEST": 4.5, "SF": 60.5}
KVB_ROW, KVB_CAP_TOP = -20.5, 11.4
KVB_LAMPS = {"speed": (19, 18.4), "brake": (34, 18.4), "ground": (23.2, -20.5), "train": (38.2, -20.5)}
KVB_SIGNAL = (62, 22)
WHEELS = (-52, 212)
SIGNAL_BOX = (106, 254)
SIGNAL_SQUARES = {
    "line_breaker": (-23, 22), "emergency_brake": (0, 22), "ventilation": (23, 22), "doors": (-20, 0), "brake_applied": (12, 0), "sanding": (-24, -22), "wheel_slide": (0, -22), "fep": (24, -22),
}  # fmt: skip
CLOCK, DIGITS = (-86, 246), (38, 252)
SPEED_DIAL = (-96, 224, 66)
STRIP_COLUMNS, STRIP_ROWS = (20, 76, 132), (256, 96)
SCREEN = (0, 196)
GRIDS = ((-16, 236), (-16, 106))
# Box of the switches: nine columns, from left to right, in two rows.
SWITCH_FIRST, SWITCH_STEP, SWITCH_ROWS = -130, 27, (38, -38)
# Wheels of the KVB: place along their strip and digit that they show at rest, those of a locomotive alone.
DRUMS = {"v1": (-76, 1), "v2": (-65, 0), "l": (-36, 0), "d1": (-13, 0), "d2": (-2.5, 5), "d3": (8, 7)}
DRUM_LIFT, DRUM_FACE = 6.2, 9.2
DRUM_RADIUS = DRUM_FACE / 2 / math.tan(math.radians(18))
CLASS_KNOB = (72, -6)
# On the table, seen from above: (x, y).
BRAKE, DIRECT, REVERSER = (1210, -7026), (1036, -6984), (1036, -7118)
EMERGENCY, HORN, ACKNOWLEDGE, SET_SPEED = (1322, -7026), (112, -7020), (338, -6936), (-64, -6944)
FEP_RESET, QUICK_FILL, OVERCHARGE_LAMP, OVERCHARGE, KEYS, RELEASE = (922, -7004), (1108, -6930), (1113, -7068), (1108, -7002), ((334, -7120), (276, -7104)), (236, -6966)
FEP_ISOLATION, LAMP_TEST = (922, -7150), (386, -6930)
# Chromed buttons of the front edge, on their black plates.
SANDING, SANDING_OFF = (960, -6856), (196, -6850)
PANELS |= {"sanding": Panel((SANDING[0], SANDING[1] + 9, TABLE - 43), (0, 1, 0)), "sanding_off": Panel((SANDING_OFF[0], SANDING_OFF[1] + 9, TABLE - 43), (0, 1, 0))}
# Grey box of the cab heating, under the right wing: its three ranges.
HEATER = ((30, 190), (-7010, -6882), (2070, TABLE - 92))
# Hands of the clock at rest, clockwise from the top: eight minutes past ten.
CLOCK_ANGLES = {"hours": 304, "minutes": 48, "seconds": 14}
# Single tumblers of the switch box that the game does not know yet: node, column, row.
TUMBLERS = (
    ("switch_line_breaker_closing", 1, 0), ("switch_compressor_auto", 2, 0), ("switch_compressor_direct", 3, 0), ("switch_fan", 4, 0), ("switch_heating", 5, 0), ("switch_heated_windscreen", 6, 0), ("switch_tail_lights", 7, 0),
    ("switch_timetable_light", 1, 1), ("switch_desk_light", 2, 1), ("switch_lamp_left", 3, 1), ("switch_lamp_right", 4, 1), ("button_vigilance_alarm_off", 7, 1), ("button_vigilance_test", 8, 1),
)  # fmt: skip
