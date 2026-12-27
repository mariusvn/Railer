import math

import build123d as bd
from cad import model, paint

from ..shared.steel_shapes import assembly, origin_marker, steel, turned

# (distance from the middle of the axle, radius): flange inside, 1360 mm between backs,
# rolling circle of radius 460 at 750 mm.
WHEEL_PROFILE = [
    (680, 404), (680, 476), (689, 487), (702, 487), (712, 470), (724, 461), (750, 460),
    (802, 458.5), (815, 450), (815, 404), (770, 380), (774, 165), (800, 114), (835, 112),
    (835, 88), (662, 88), (662, 112), (704, 118), (742, 165), (740, 380),
]  # fmt: skip
AXLE_PROFILE = [
    (-1085, 0), (-1085, 62), (-930, 62), (-920, 85), (-650, 90), (-600, 80),
    (600, 80), (650, 90), (920, 85), (930, 62), (1085, 62), (1085, 0),
]  # fmt: skip


def wheel(label, side):
    profile = [(side * distance, radius) for distance, radius in WHEEL_PROFILE]
    part = turned(label, "bogie_steel", "x", (0, 0, 0), profile)
    running_faces = [
        face
        for face in part.faces()
        if math.hypot(face.center().Y, face.center().Z) > 445 and 681 < abs(face.center().X) < 814
    ]
    paint(part, running_faces, steel("bare_steel"))
    return part


@model
def wheelset():
    axle = turned("axle", "bogie_steel", "x", (0, 0, 0), AXLE_PROFILE)
    return assembly("wheelset", [origin_marker(), axle, wheel("wheel_left", 1), wheel("wheel_right", -1)])


if __name__ == "__main__":
    wheelset()
