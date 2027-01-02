"""Sizes of the BB 63500, millimetres. x to the left, y to the rear, z above the rails. The front is the large hood.

Read on a scale drawing and on photos, see REFERENCES.md. Plain Python: Blender and the painting scripts read it too.
"""

import math

LENGTH = 14680
PIVOT, WHEELBASE, WHEEL_RADIUS = 3750, 2600, 525
# Frame: its sill carries the walkways, its side beams are lower and set back.
HALF_WIDTH, PLATFORM = 1415, 1620
SILL_BOTTOM, BEAM_BOTTOM = 1430, 1105
BEAM_WEB, BEAM_FLANGE = 1255, 1375
FRAME_END, BOX_END = 6720, 6130
END_HALF_WIDTH, STEP_HEIGHT = 1185, 570
# Hoods. `SEAM` is where their roof covers their sides.
HOOD_HALF_WIDTH = 865
LARGE_FRONT, LARGE_REAR, LARGE_TOP, LARGE_SEAM = -6125, 2730, 3295, 3115
SMALL_FRONT, SMALL_REAR, SMALL_TOP_LOW, SMALL_SEAM = 4730, 6360, 3135, 3015
PANEL_TOP, PANEL_BOTTOM = 3025, 1650
PANEL = 586
JOINTS = (-3090, -630, 2420)
# Cab.
CAB_FRONT, CAB_REAR, BELT, EAVES, ROOF_TOP = 2730, 4730, 2910, 3725, 3980
EAVES_HALF_WIDTH = 1253
VISOR = 240
HALF_WIDTH_BELOW_BELT = HALF_WIDTH
# Coloured bands.
BROWN_BOTTOM, HOOD_BROWN, HOOD_WHITE = 1755, 2867, 3030
CAB_BROWN, CAB_WHITE = 2780, 2962
SIDES = (-1, 1)


def cab_half_width(z):
    """Side of the cab: upright up to the belt, then leaning inwards."""
    if z <= BELT:
        return HALF_WIDTH
    return HALF_WIDTH + (EAVES_HALF_WIDTH - HALF_WIDTH) * (z - BELT) / (EAVES - BELT)


def roof_height(x):
    """Top of the roof of the cab, over its curve and its round shoulders."""
    x = abs(x)
    shoulder, low = 1150, 3830
    if x <= shoulder:
        return ROOF_TOP - (ROOF_TOP - low) * (x / shoulder) ** 2
    t = min(1, (x - shoulder) / (EAVES_HALF_WIDTH - shoulder))
    return low - (low - EAVES) * (1 - math.sqrt(1 - t * t))


def overhang(x):
    """Of the roof, beyond the end walls."""
    x = abs(x)
    flat = 850
    if x <= flat:
        return VISOR
    t = min(1, (x - flat) / (EAVES_HALF_WIDTH - flat))
    return VISOR * math.sqrt(max(0, 1 - t**2.2))


def wall_top(x):
    """Where an end wall meets the slanted underside of the roof."""
    return roof_height(x) - 215 * overhang(x) / VISOR


def small_top(y):
    """The small hood goes down towards its end."""
    return SMALL_TOP_LOW + (LARGE_TOP - SMALL_TOP_LOW) * (SMALL_REAR - y) / (SMALL_REAR - SMALL_FRONT)
