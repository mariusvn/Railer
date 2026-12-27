"""Whole 4-car train. The front is towards -Y here, which the GLB export turns into +Z.

Origin: middle of the train, at rail level. A group named LOD1 or LOD2 is a level of detail made by
hand; assets/blender/optimize.py makes the others.
"""

import importlib
import sys
from functools import lru_cache, partial
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.z27500"
    importlib.import_module(__package__)

from . import bogies, cars, nose, pantograph, saloon, side_layout
from .body_shape import front_panel
from .detail_shapes import coarse
from .raw_model import RawModel
from .train_dimensions import *

RAW_EXPORT = Path(__file__).resolve().parents[3] / "build/cad/z27500.glb"
FIRST_CLASS_CAR = "m1"
FIRST_CLASS, SECOND_CLASS = "1", "2"
OPPOSITE = {"left": "right", "right": "left", "front": "rear", "rear": "front"}


def moved(position, offset):
    return tuple(a + b for a, b in zip(position, offset))


def with_level(build, level):
    with coarse(level == 1):
        return build(level)


def add_doors(model, car, car_position, door, is_turned, passenger_class):
    """Four leaves. In a car turned by half a turn, left and front become right and rear."""
    for side in ("left", "right"):
        for position in ("front", "rear"):
            x, y, z = cars.left_door_leaves(0, door)[position][1]
            x = x if side == "left" else -x

            def build(level):
                mesh = cars.left_door_leaves(level, door, is_mirrored=side == "right", passenger_class=passenger_class)[position][0]
                mesh = mesh if side == "left" else mesh.mirrored()
                return mesh.half_turned() if is_turned else mesh

            names = (OPPOSITE[side], OPPOSITE[position]) if is_turned else (side, position)
            if is_turned:
                x, y = -x, -y
            path = f"car_{car}/door_{car}_{names[0]}_{names[1]}"
            model.moving_part(path, moved(car_position, (x, y, z)), build)


def add_saloon(model, name, position, build):
    """Inside of a car, a node of its own so that the engine chooses its level of detail alone."""
    model.moving_part(f"car_{name}/saloon_{name}", position, build)


def add_motor_car(model, name, position, is_turned):
    def build(level):
        mesh = cars.motor_car(level)
        return mesh.half_turned() if is_turned else mesh

    def blade(level):
        mesh = nose.wiper(level)
        return mesh.half_turned() if is_turned else mesh

    model.moving_part(f"car_{name}", position, build)
    pivot = front_panel(nose.WIPER_PIVOT[1], nose.WIPER_PIVOT[0])
    x, y, z = pivot[0], pivot[1] - MOTOR_CAR_MIDDLE, pivot[2]
    if is_turned:
        x, y = -x, -y
    model.moving_part(f"car_{name}/wiper_{name}", moved(position, (x, y, z)), blade)
    door = side_layout.MOTOR_DOOR
    shifted_door = (door[0] - MOTOR_CAR_MIDDLE, door[1] - MOTOR_CAR_MIDDLE, *door[2:])
    add_doors(model, name, position, shifted_door, is_turned, FIRST_CLASS if name == FIRST_CLASS_CAR else SECOND_CLASS)

    def inside(level):
        mesh = saloon.motor_saloon(level, first_class=name == FIRST_CLASS_CAR).moved(y=-MOTOR_CAR_MIDDLE)
        return mesh.half_turned() if is_turned else mesh

    add_saloon(model, name, position, inside)


def add_trailer(model, name, position, has_pantograph):
    model.moving_part(f"car_{name}", position, lambda level: cars.trailer(level, has_pantograph))
    add_doors(model, name, position, side_layout.TRAILER_DOOR, False, SECOND_CLASS)
    add_saloon(model, name, position, saloon.trailer_saloon)
    if has_pantograph:
        path, joint = f"car_{name}", position
        for part, offset, build in (
            ("pantograph_lower_arm", pantograph.HINGE, pantograph.lower_arm),
            ("pantograph_upper_arm", pantograph.elbow_offset(), pantograph.upper_arm),
            ("pantograph_head", pantograph.head_offset(), pantograph.head),
        ):
            path, joint = f"{path}/{part}", moved(joint, (0, *offset))
            model.moving_part(path, joint, partial(with_level, build))


@lru_cache(maxsize=None)
def bogie_frame(level, is_motor, is_turned):
    if level == 2:
        return bogies.simple_bogie(is_motor)
    with coarse(level == 1):
        mesh = bogies.motor_bogie() if is_motor else bogies.jacobs_bogie()
    return mesh.half_turned() if is_turned else mesh


def add_bogie(model, number, position):
    is_motor = number in (1, 5)
    half = (MOTOR_BOGIE_WHEELBASE if is_motor else JACOBS_BOGIE_WHEELBASE) / 2
    model.moving_part(f"bogie_{number}", position, lambda level: bogie_frame(level, is_motor, number == 5))
    for index, y in enumerate((-half, half)):
        path = f"bogie_{number}/wheelset_{2 * number - 1 + index}"
        model.moving_part(path, moved(position, (0, y, WHEEL_RADIUS)), lambda level: bogies.wheelset(level, is_motor))


def z27500():
    model = RawModel()
    front = -TRAIN_LENGTH / 2
    add_motor_car(model, "m1", (0, front + MOTOR_CAR_MIDDLE, 0), False)
    add_trailer(model, "r1", (0, front + MOTOR_CAR_LENGTH + TRAILER_LENGTH / 2, 0), True)
    add_trailer(model, "r2", (0, front + MOTOR_CAR_LENGTH + TRAILER_LENGTH * 1.5, 0), False)
    add_motor_car(model, "m2", (0, front + TRAIN_LENGTH - MOTOR_CAR_MIDDLE, 0), True)
    for number, pivot in enumerate(BOGIE_PIVOTS, 1):
        add_bogie(model, number, (0, front + pivot, 0))
    return model


if __name__ == "__main__":
    train = z27500()
    width, length, height = (high - low for low, high in train.bounds())
    print(f"length {length:.1f}, width {width:.1f}, height {height:.1f}")
    train.write(RAW_EXPORT)
    print(f"wrote {RAW_EXPORT}")
