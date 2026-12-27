"""Where each painted face is on the livery image. Used by assets/blender/optimize.py --unwrap.

Only the proportions count: an image of any size with this layout works.

The image shows the sides unrolled, at a constant scale, in four strips, from top to bottom:

1. left side, cars M1 and R1        3. right side, cars M1 and R1
2. left side, cars R2 and M2        4. right side, cars R2 and M2

A strip shows a side as seen from outside: the front of the train is on the left of the left side
strips, and on the right of the right side strips. Vertically it follows the curve of the side.
At the nose, a strip goes on around the corner up to the middle of the front panel. The two roof
caps above the windscreens are seen from above, below the strips: M1, then M2.
"""

import math
from functools import lru_cache

try:
    from .body_shape import PANEL_HALF_WIDTH, corner_depth, corner_length, front_edge, half_width, nose_angle
    from .train_dimensions import *
except ImportError:  # loaded by Blender or a plain Python, outside the package
    from body_shape import PANEL_HALF_WIDTH, corner_depth, corner_length, front_edge, half_width, nose_angle
    from train_dimensions import *

IMAGE_SIZE = (6144, 3072)
PIXELS_PER_MILLIMETRE = 0.162
STRIP_PITCH = 660
STRIP_MARGIN = 21
STRIP_TOP = 4020
# Seam of the cab on the strip of a motor car, from the edge of the image.
SEAM_POSITION = 4650
CAP_ORIGINS = ((90, 2685), (690, 2685))
CAP_HEIGHT = 3510
CAP_START = 1700


@lru_cache(maxsize=None)
def height_on_strip(z):
    """Length along the cross-section, from the top of the painted area down to a height."""
    steps = max(1, round((3935 - z) / 25))
    heights = [3935 + (z - 3935) * step / steps for step in range(steps + 1)]
    points = [(half_width(height), height) for height in heights]
    return sum(math.dist(a, b) for a, b in zip(points, points[1:]))


@lru_cache(maxsize=None)
def corner_position(z, x):
    return corner_length(z, nose_angle(z, x))


def along_strip(x, s, z):
    """Position along the strip of a motor car. `s` is the distance from its coupler face."""
    x = abs(x)
    if x < PANEL_HALF_WIDTH - 0.5:
        return SEAM_POSITION - (CAB_SEAM - side_start(z)) - corner_position(round(z, 1), PANEL_HALF_WIDTH) - (PANEL_HALF_WIDTH - x)
    if s < side_start(z) - 0.5:
        return SEAM_POSITION - (CAB_SEAM - side_start(z)) - corner_position(round(z, 1), round(x, 1))
    return SEAM_POSITION + s - CAB_SEAM


def side_start(z):
    z = min(max(z, 270), 3935)
    return front_edge(z) + corner_depth(z)


def strip_pixel(strip, along, z):
    """Pixel for a length along a strip, counted from the end of the train it starts at."""
    row, from_right = strip
    x = along * PIXELS_PER_MILLIMETRE
    x = IMAGE_SIZE[0] - x if from_right else x
    return x, row * STRIP_PITCH + STRIP_MARGIN + height_on_strip(round(min(z, 3935), 1)) * PIXELS_PER_MILLIMETRE


def side_pixel(on_left, s_train, x, z):
    """Pixel of a point of a side. `s_train` is the distance from the front of the train."""
    rear_half = s_train > TRAIN_LENGTH / 2
    s = TRAIN_LENGTH - s_train if rear_half else s_train
    # Outer ends of the train: left edge for the front of the left side, and so on.
    from_right = rear_half == on_left
    return strip_pixel((int(rear_half) + (0 if on_left else 2), from_right), along_strip(x, s, z), z)


def cap_pixel(s_train, x):
    rear = s_train > TRAIN_LENGTH / 2
    s = TRAIN_LENGTH - s_train if rear else s_train
    x = -x if rear else x
    left, top = CAP_ORIGINS[rear]
    return left + (PANEL_HALF_WIDTH + x) * PIXELS_PER_MILLIMETRE * 1.9, top + (s - CAP_START) * PIXELS_PER_MILLIMETRE * 1.2


def texture_coordinates(node, position, centre, normal):
    s_train = position[1] + TRAIN_LENGTH / 2
    s_centre = centre[1] + TRAIN_LENGTH / 2
    near_end = min(s_centre, TRAIN_LENGTH - s_centre)
    if abs(centre[0]) < PANEL_HALF_WIDTH - 1 and centre[2] > CAP_HEIGHT and near_end < CAB_SEAM:
        x, y = cap_pixel(s_train, position[0])
    else:
        x, y = side_pixel(centre[0] > 0, s_train, position[0], position[2])
    return x / IMAGE_SIZE[0], y / IMAGE_SIZE[1]
