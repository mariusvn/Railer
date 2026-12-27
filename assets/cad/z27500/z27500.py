"""Whole 4-car train. The front is towards -Y here, which the GLB export turns into +Z.

Origin: middle of the train, at rail level. A group named LOD1 or LOD2 is a level of detail made by
hand; assets/blender/optimize.py makes the others.
"""

from pathlib import Path

import build123d as bd
from cad import export, model

from ..shared.steel_shapes import assembly, origin_marker
from . import bogies, cars, nose, pantograph, saloon, side_layout
from .body_shape import front_panel
from .train_dimensions import *

RAW_EXPORT = Path(__file__).resolve().parents[3] / "build/cad/z27500.glb"
LEVELS = (0, 1, 2)


def placed(shape, label, x=0, y=0, z=0):
    part = shape.moved(bd.Location((x, y, z)))
    part.label = label
    return part


def levels(build):
    """Parts of a moving group: full detail, then the hand-made levels. A missing one is automatic."""
    parts = [origin_marker()]
    for level in LEVELS:
        mesh = build(level)
        if mesh:
            part = mesh.part("shell")
            parts.append(assembly(f"LOD{level}", [part]) if level else part)
    return parts


def door_groups(car, door, turned):
    """Four leaves. In a car turned by half a turn, left and front become right and rear."""
    groups = []
    opposite = {"left": "right", "right": "left", "front": "rear", "rear": "front"}
    for side in ("left", "right"):
        for position in ("front", "rear"):
            place = cars.left_door_leaves(0, door)[position][1]
            x, y, z = place if side == "left" else (-place[0], *place[1:])

            def build(level):
                mesh = cars.left_door_leaves(level, door)[position][0]
                mesh = mesh if side == "left" else mesh.mirrored()
                return mesh.half_turned() if turned else mesh

            names = (opposite[side], opposite[position]) if turned else (side, position)
            if turned:
                x, y = -x, -y
            groups.append(placed(assembly("door", levels(build)), f"door_{car}_{names[0]}_{names[1]}", x, y, z))
    return groups


def shifted(door, offset):
    return (door[0] - offset, door[1] - offset, *door[2:])


def saloon_group(name, build, offset=0, turned=False):
    """Inside of a car, a node of its own so that the engine chooses its level of detail alone."""

    def moved(level):
        mesh = build(level).moved(y=offset)
        return mesh.half_turned() if turned else mesh

    return assembly(f"saloon_{name}", levels(moved))


def motor_car(name, turned):
    def build(level):
        mesh = cars.motor_car(level)
        return mesh.half_turned() if turned else mesh

    pivot = front_panel(nose.WIPER_PIVOT[1], nose.WIPER_PIVOT[0])
    x, y, z = pivot[0], pivot[1] - MOTOR_CAR_MIDDLE, pivot[2]
    if turned:
        x, y = -x, -y

    def blade(level):
        mesh = nose.wiper(level)
        return mesh.half_turned() if turned else mesh

    wiper = placed(assembly("wiper", levels(blade)), f"wiper_{name}", x, y, z)
    doors = door_groups(name, shifted(side_layout.MOTOR_DOOR, MOTOR_CAR_MIDDLE), turned)
    inside = saloon_group(name, lambda level: saloon.motor_saloon(level, first_class=name == "m1"), -MOTOR_CAR_MIDDLE, turned)
    return assembly(f"car_{name}", [*levels(build), wiper, *doors, inside])


def pantograph_arms():
    elbow, pivot = pantograph.elbow_offset(), pantograph.head_offset()
    head = placed(assembly("head", levels(pantograph.head)), "pantograph_head", 0, *pivot)
    upper = assembly("upper", [*levels(pantograph.upper_arm), head])
    upper = placed(upper, "pantograph_upper_arm", 0, *elbow)
    lower = assembly("lower", [*levels(pantograph.lower_arm), upper])
    return placed(lower, "pantograph_lower_arm", 0, *pantograph.HINGE)


def trailer(name, with_pantograph):
    parts = levels(lambda level: cars.trailer(level, with_pantograph)) + door_groups(name, side_layout.TRAILER_DOOR, False)
    parts.append(saloon_group(name, saloon.trailer_saloon))
    return assembly(f"car_{name}", parts + ([pantograph_arms()] if with_pantograph else []))


def complete_bogie(number):
    motor = number in (1, 5)
    half = (MOTOR_BOGIE_WHEELBASE if motor else JACOBS_BOGIE_WHEELBASE) / 2

    def frame(level):
        if level == 1:
            return None
        if level == 2:
            return bogies.simple_bogie(motor)
        mesh = bogies.motor_bogie() if motor else bogies.jacobs_bogie()
        return mesh.half_turned() if number == 5 else mesh

    wheels = [
        placed(assembly("wheelset", levels(bogies.wheelset)), f"wheelset_{2 * number - 1 + index}", 0, y, WHEEL_RADIUS)
        for index, y in enumerate((-half, half))
    ]
    return assembly(f"bogie_{number}", [*levels(frame), *wheels])


@model
def z27500():
    middles = {
        "m1": MOTOR_CAR_MIDDLE,
        "r1": MOTOR_CAR_LENGTH + TRAILER_LENGTH / 2,
        "r2": MOTOR_CAR_LENGTH + TRAILER_LENGTH * 1.5,
        "m2": TRAIN_LENGTH - MOTOR_CAR_MIDDLE,
    }
    vehicles = {
        "m1": motor_car("m1", False),
        "r1": trailer("r1", True),
        "r2": trailer("r2", False),
        "m2": motor_car("m2", True),
    }
    front = -TRAIN_LENGTH / 2
    parts = [placed(shape, f"car_{name}", 0, front + middles[name]) for name, shape in vehicles.items()]
    parts += [placed(complete_bogie(number), f"bogie_{number}", 0, front + pivot) for number, pivot in enumerate(BOGIE_PIVOTS, 1)]
    train = assembly("z27500", parts)
    size = train.bounding_box().size
    print(f"length {size.Y:.1f}, width {size.X:.1f}, height {size.Z:.1f}")
    return train


if __name__ == "__main__":
    export(z27500(), RAW_EXPORT)
