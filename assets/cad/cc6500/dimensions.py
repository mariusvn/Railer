"""Sizes of the CC 6500, millimetres. x to the left, y to the rear, z above the rails. The front is cab 1.

Read on the longitudinal section and the type drawing of the maker, and on a side and a front photo whose camera was
solved from them: see REFERENCES.md. Plain Python: Blender and the painting scripts read it too.
"""

import math

LENGTH = 20190
PIVOT, AXLE_SPACING, WHEEL_RADIUS = 5995, 1608, 570
SIDES = (-1, 1)

# Body, the same from end to end up to the cabs, which narrow towards the nose.
HALF_WIDTH, BODY_BOTTOM, EAVES = 1476, 1112, 3262
CAB_JOINT = 7335
TAPER = 0.0406
STRIPE_TOP = 1146
# Roof: its lip over the sides, its slope with the joint of the light band, its top with a slight camber.
LIP, LIP_TOP, SEAM_HEIGHT, ROOF_EDGE, ROOF_TOP = 14, 3285, 3415, 3642, 3752
# Last facet, painted slate: how far it goes inwards, and its height at the sides and on the axis of a nose.
ROOF_FACET, FACET_TOP, FRONT_TOP = 70, 3668, 3680
ROOF_SLOPE = 0.536
ROOF_JOINT = 3400

# Livery: heights of the bands, and corners of the arrow as (distance ahead of the middle, height).
ORANGE_LOW, RED_LOW, RED_TOP = 1843, 1945, 3165
ARROW_OUTER = [(6840, EAVES), (7300, EAVES), (6725, 2606), (9228, 2240), (9285, 2118), (9052, ORANGE_LOW), (0, ORANGE_LOW), (0, EAVES)]
ARROW_INNER = [(0, RED_TOP), (6935, RED_TOP), (6300, 2447), (9170, 2168), (9182, 2140), (9005, RED_LOW), (0, RED_LOW)]
SLATE_LOW = 2606

# Long louvre of the side: half of its foot and of its head, its slats.
LOUVRE_FOOT, LOUVRE_HEAD, LOUVRE_LOW, SLATS, SLAT_OUT = 5330, 6210, 2285, 14, 25
# Air intake of the motors, on the right of cab 1 and on the left of cab 2: its frame and its ten scoops.
SCOOP_FRAME = (4366, 7239, 1485, 2185)
SCOOPS = (4386, 7222, 1508, 2122)
SCOOP_COUNT = 10

# Nose, on the axis of the locomotive, as (distance ahead of the middle, height).
HOOD_JOINT, HOOD_LOW, HOOD_TOP = 8846, 1475, 2600
HOOD_PROFILE = [(8930, 2614), (9604, 2451), (9650, 2428), (9676, 2370), (9734, 2212), (9748, 2165), (9743, 2137), (9575, HOOD_LOW)]
# What the rounding of the corners takes from each of these points, ahead and upwards, where it meets the side.
HOOD_ROUNDING = [(50, -70), (-215, -130), (-255, -135), (-275, -115), (-288, -38), (-290, 0), (-290, 0), (-290, 0)]
FRONT_HALF_WIDTH = 1195
HOOD_V, CAB_V = 0.112, 0.112
HOOD_INSET = 9
APRON_LOW = 1190
HEADSTOCK, HEADSTOCK_LOW = 9455, 850
SKIRT_START, SKIRT_FLAT = 7350, 8930
# Front face of the cab: its foot on the axis, and how much it leans ahead for each millimetre of height.
WINDSCREEN_FOOT, WINDSCREEN_LEAN = 8993, 0.409
VISOR_FRONT, VISOR_LEAN = 9290, -0.518
CORNER_DEPTH = 250
# Rubber of a windscreen: inner and outer sides at the foot, then at the head.
WINDSCREEN = ((127, 2700), (1206, 2700), (1168, 3286), (122, 3286))
GLASS_MARGIN = 62

DOOR = (7432, 7984, 1530, 3222)
DOOR_WINDOW = (7512, 7894, 2628, 3184)
STEP_HOLE = (7566, 7866, 1206, 1342)
RAILS = (7388, 8028)
CAB_FLOOR, CAB_WALL = 1500, 7335


def half_width(y):
    """Of the body at a place, which narrows along the cabs."""
    return HALF_WIDTH - TAPER * max(0, abs(y) - CAB_JOINT)


def roof_height(x, y=0):
    """Top of the roof, which goes down towards the noses."""
    share = max(0, abs(y) - CAB_JOINT) / (9030 - CAB_JOINT)
    middle, edge = ROOF_TOP + (FRONT_TOP - ROOF_TOP) * share, FACET_TOP - 10 * share
    return middle - (middle - edge) * (min(abs(x), 1229) / 1229) ** 2


def skirt_bottom(y):
    share = (abs(y) - SKIRT_START) / (SKIRT_FLAT - SKIRT_START)
    return BODY_BOTTOM + (HEADSTOCK_LOW - BODY_BOTTOM) * min(1, max(0, share))


# Pantograph AM 18 B: hinge of the lower arm in the front half, as (y, z), arms, and angles once lowered.
PANTOGRAPH_HINGE = (-5060, 4030)
LOWER_ARM, UPPER_ARM, HEAD_HEIGHT = 1482, 2090, 130
LOWERED = (2.5, 1.6)


def elbow_offset():
    angle = math.radians(LOWERED[0])
    return LOWER_ARM * math.cos(angle), LOWER_ARM * math.sin(angle)


def head_offset():
    angle = math.radians(LOWERED[1])
    return -UPPER_ARM * math.cos(angle), UPPER_ARM * math.sin(angle)


def raised_angles(strip_height):
    """Angles of both arms that bring the strips straight up to a height."""
    setback = -(elbow_offset()[0] + head_offset()[0])
    rise = strip_height - HEAD_HEIGHT - PANTOGRAPH_HINGE[1]
    span = math.hypot(setback, rise)
    lower = math.atan2(rise, -setback) - math.acos((LOWER_ARM**2 + span**2 - UPPER_ARM**2) / (2 * LOWER_ARM * span))
    upper = math.asin((rise - LOWER_ARM * math.sin(lower)) / UPPER_ARM)
    return math.degrees(lower), math.degrees(upper)
