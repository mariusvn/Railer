"""Where windows, doors and openings are on the sides. `s` runs towards the rear, `z` upwards.

Every rectangle is (first s, last s, bottom, top). The right side of a motor car has one window
less than the left side. The second motor car is the first one turned by half a turn.
"""

try:
    from .train_dimensions import *
except ImportError:  # loaded by Blender or a plain Python, outside the package
    from train_dimensions import *

HIGH_WINDOWS = [(centre - 680, centre + 680, *HIGH_GLASS) for centre in (4850, 6610, 8370, 10130)]
TALL_WINDOWS = {
    "left": [(first, first + 1300, *LOW_GLASS) for first in (13800, 15550, 17300)],
    "right": [(first, first + 1300, *LOW_GLASS) for first in (15350, 17150)],
}
SHORT_WINDOW = (19050, 20350, *SHORT_GLASS)
LOW_BAND_START = {"left": 13550, "right": 15100}
MOTOR_CAR_END = MOTOR_CAR_LENGTH - HALF_GANGWAY
MOTOR_DOOR = (MOTOR_DOOR_CENTRE - DOOR_HALF_WIDTH, MOTOR_DOOR_CENTRE + DOOR_HALF_WIDTH, *DOOR_HEIGHTS)
# Only on the right side, behind the motor bogie.
GRILLE = (7350, 8750, 470, 880)

# Foothold in the skirt, in front of the Jacobs bogie.
MOTOR_POCKET = (MOTOR_CAR_LENGTH - JACOBS_CUTOUT - 306, MOTOR_CAR_LENGTH - JACOBS_CUTOUT - 16, 460, 760)

TRAILER_END = TRAILER_LENGTH / 2 - HALF_GANGWAY
TRAILER_DOOR = (-DOOR_HALF_WIDTH, DOOR_HALF_WIDTH, *DOOR_HEIGHTS)
TRAILER_HALF_WINDOWS = [
    (1350, 1700, *LOW_GLASS),
    (2100, 3400, *LOW_GLASS),
    (3900, 5200, *LOW_GLASS),
    (5700, 7000, *SHORT_GLASS),
]


def motor_car_windows(side):
    return HIGH_WINDOWS + TALL_WINDOWS[side] + [SHORT_WINDOW]


def motor_car_bands(side):
    return [(4000, 10980, *HIGH_BAND), (LOW_BAND_START[side], MOTOR_CAR_END, *LOW_BAND)]


def motor_car_displays(side):
    return [(15850, 16550, 2750, 2870)]


def motor_car_cutouts():
    return [
        (CAB_SEAM, MOTOR_CUTOUT_END, 0, MOTOR_CUTOUT_TOP),
        (MOTOR_CAR_LENGTH - JACOBS_CUTOUT, MOTOR_CAR_LENGTH, 0, JACOBS_CUTOUT_TOP),
    ]


def trailer_windows():
    return TRAILER_HALF_WINDOWS + [(-last, -first, *heights) for first, last, *heights in TRAILER_HALF_WINDOWS]


def trailer_bands():
    return [(1200, TRAILER_END, *LOW_BAND), (-TRAILER_END, -1200, *LOW_BAND)]


def trailer_displays():
    return [(-3500, -2800, 2750, 2870)]


def trailer_cutouts():
    limit = TRAILER_LENGTH / 2 - JACOBS_CUTOUT
    return [(limit, TRAILER_LENGTH, 0, JACOBS_CUTOUT_TOP), (-TRAILER_LENGTH, -limit, 0, JACOBS_CUTOUT_TOP)]


def trailer_pockets():
    first, last, low, high = MOTOR_POCKET
    first, last = first - MOTOR_CAR_LENGTH + TRAILER_LENGTH / 2, last - MOTOR_CAR_LENGTH + TRAILER_LENGTH / 2
    return [(-last, -first, low, high), (first, last, low, high)]


LOW_SLOTS = [(3570, 3605), (3635, 3670)]
HIGH_SLOTS = [(3725, 3757), (3785, 3810), (3838, 3864)]


def fairing_slots(start, end, solid_until, high_only_until):
    """Openings of the roof fairing panels between two positions."""
    count = round((end - solid_until) / 1290)
    pitch = (end - solid_until) / count
    slots = []
    for panel in range(count):
        first = solid_until + panel * pitch
        middle = first + pitch / 2
        rows = HIGH_SLOTS if middle < high_only_until else LOW_SLOTS + HIGH_SLOTS
        for low, high in rows:
            slots += [(first + 70, middle - 35, low, high), (middle + 35, first + pitch - 70, low, high)]
    return slots


def motor_car_slots():
    return fairing_slots(CAB_SEAM, MOTOR_CAR_END, 5350, 13400)


def trailer_slots():
    return fairing_slots(-TRAILER_END, TRAILER_END, -TRAILER_END, -TRAILER_END)
