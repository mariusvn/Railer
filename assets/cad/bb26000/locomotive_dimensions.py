"""Dimensions of the locomotive in millimetres. Sources and confidence: REFERENCES.md.

x to the left, y to the rear from the middle of the locomotive, z above the top of the rail. The front
is cab 1. Both halves are the same by half a turn, but for the roof.
"""

from ..z27500.body_shape import interpolate

LENGTH = 17710
PIVOT = 4847
BOGIE_WHEELBASE = 2800
WHEEL_RADIUS = 625
BUFFER_SPACING = 1750
BUFFER_HEIGHT = 1040

BODY_BOTTOM = 1095
# Cross-section: (height, half width).
SECTION = [(780, 1430), (1095, 1441), (2050, 1463), (3330, 1392), (3750, 1175)]
KNEE = 2050
BAND = 2110
CAP = 3337
GUTTER = 3565
ROOF_EDGE = 3750

# Joint between the middle of the body and a cab.
CAB_JOINT = -5970
# Nose, seen from the side: rear edge of its corner sheet, then its front edge. (height, y)
CORNER_REAR = [(790, -7746), (KNEE, -7907), (3324, -7218), (ROOF_EDGE, -6996)]
CORNER_FRONT = [(790, -7780), (1330, -8250), (KNEE, -8408), (3690, -7454)]
# Half width of the front face, between the corner sheets.
FRONT_WIDTH = [(790, 1429), (1330, 1235), (KNEE, 1250), (3690, 1185)]
FRONT_BOTTOM = 1330
FRONT_TOP = 3690

HOOD_TOP = 4085
HOOD_HALF_WIDTH = 610
HOOD_FRONT = -6515
WELL_FLOOR = 3600
WELL_HALF_WIDTH = 1010
WELL_EDGE = 3790

RADIATOR_END = 2500
RADIATOR_TOP = 4200
RADIATOR_HALF_WIDTH = 620

CAB_FLOOR = 1560
CAB_BULKHEAD = -6010


def half_width(z):
    return interpolate(SECTION, z)


def corner_rear(z):
    return interpolate(CORNER_REAR, z)


def corner_front(z):
    return interpolate(CORNER_FRONT, z)


def front_width(z):
    return interpolate(FRONT_WIDTH, z)


def side(y, z, depth=0):
    """Point of the left side, `depth` behind its skin."""
    return half_width(z) - depth, y, z


def front(x, z, depth=0):
    """Point of the front face, `depth` behind its skin along the normal of the sheet."""
    low, high = (FRONT_BOTTOM, KNEE) if z <= KNEE else (KNEE, FRONT_TOP)
    slope = (corner_front(high) - corner_front(low)) / (high - low)
    length = (1 + slope * slope) ** 0.5
    return x, corner_front(z) + depth / length, z - depth * slope / length
