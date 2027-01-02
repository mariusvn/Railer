"""Sizes of the BB 7200 in millimetres. x to the left, y to the rear from the middle, z above the rails. The front is cab 1.

Measured on photos whose cameras were solved together, see REFERENCES.md. Plain Python: Blender and the painting scripts
read it too. Both halves are the same by half a turn, but for the roof and the numbers.
"""

LENGTH = 17480
PIVOT, WHEELBASE, WHEEL_RADIUS = 4847, 2800, 625
SIDES = (-1, 1)
HALF_WIDTH = 1465
BODY_BOTTOM, EAVE, GROOVE, ROOF_EDGE, DECK = 1072, 3245, 3402, 3662, 3615
# Of the white strip and of the slanted edge of the roof.
EAVE_HALF_WIDTH, GROOVE_HALF_WIDTH, ROOF_HALF_WIDTH = 1492, 1432, 1300
# Box of the end beam, below the nose, and the lower edge of the body that rises from it.
BOX_FRONT, BOX_BOTTOM, NOSE_FOOT = -8105, 818, 1432
BOX_LINE = [(-7273, 836), (-6142, BODY_BOTTOM)]
SHELL_JOINT = -7610
# Lines of the livery.
BAND_LOW, BAND_TOP, GLASS_FOOT = 1985, 2185, 2575
CREST, FOLD = BAND_TOP, 2405
# The sides are flat behind this.
CORNER_END = -7450
GLASS_EDGE = 1222

# Middle of the front seen from the side: (height, distance ahead of the middle of the locomotive). The nose leans back
# below its crest, the windscreen leans forward above it. The crest and the fold are a little round.
_BELOW, _ABOVE, _TOP = (lambda z: 8272 + 0.1527 * (z - NOSE_FOOT)), (lambda z: 8387 - 0.432 * (z - CREST)), (lambda z: 7794 + 2.929 * (GLASS_FOOT - z))
NOSE = [(NOSE_FOOT, 8272), (CREST - 20, _BELOW(CREST - 20)), (CREST + 20, _ABOVE(CREST + 20)), (FOLD - 24, _ABOVE(FOLD - 24)), (FOLD + 14, _TOP(FOLD + 14)), (GLASS_FOOT, 7794)]
WINDSCREEN = [(GLASS_FOOT, 7794), (EAVE, 7940)]
# How far both halves of the front are swept back: one for so many across.
NOSE_SWEEP, GLASS_SWEEP = 0.07, 0.1
# Shoulder of the nose: (height, half width of its side).
SHOULDER = [(NOSE_FOOT, 1452), (2200, 1455), (2290, 1443), (2370, 1408), (FOLD, 1385), (2450, 1335), (2510, 1275), (GLASS_FOOT, GLASS_EDGE)]


def interpolate(table, value):
    for (a, low), (b, high) in zip(table, table[1:]):
        if value <= b:
            break
    return low + (high - low) * (value - a) / (b - a)


def nose(x, z):
    """Front face: distance ahead of the middle."""
    share = max(0, (z - FOLD) / (GLASS_FOOT - FOLD))
    return interpolate(NOSE, z) - (NOSE_SWEEP + (GLASS_SWEEP - NOSE_SWEEP) * share) * abs(x)


def windscreen(x, z):
    return interpolate(WINDSCREEN, z) - GLASS_SWEEP * abs(x)


def quadratic(a, b, c, steps):
    return [tuple((1 - t) ** 2 * p + 2 * t * (1 - t) * q + t * t * r for p, q, r in zip(a, b, c)) for t in (k / steps for k in range(1, steps + 1))]


def corner(z, steps, is_nose):
    """Left half of the outline at a height, from the front to the flat side: points (x, distance ahead)."""
    if is_nose:
        front, width, start = nose, interpolate(SHOULDER, z), 1110
        radius = (width - start) * 0.95 * min(1, (GLASS_FOOT - z) / (GLASS_FOOT - FOLD))
    else:
        front, width, start, radius = windscreen, GLASS_EDGE, GLASS_EDGE, 0
    first = (start, front(start, z))
    side = (width, front(width, z) - radius)
    points = [first, *quadratic(first, (width, front(width, z)), side, steps)]
    narrow = HALF_WIDTH - width
    return points + quadratic(side, (HALF_WIDTH - narrow * 0.25, side[1] - narrow * 0.2 - 2), (HALF_WIDTH, -CORNER_END), steps)


def eave(row, steps):
    """Left half of the edges of the roof over the front: 0 the lip, 1 the groove, 2 the top."""
    middle, width, z = ((8010, EAVE_HALF_WIDTH, EAVE), (7950, GROOVE_HALF_WIDTH, GROOVE), (7828, ROOF_HALF_WIDTH, ROOF_EDGE))[row]
    front = lambda x: middle - GLASS_SWEEP * x
    start = width - 270
    points = [(0, front(0)), (start, front(start)), *quadratic((start, front(start)), (width, front(width)), (width, -CORNER_END), steps)]
    return [(x, -ahead, z) for x, ahead in points]
