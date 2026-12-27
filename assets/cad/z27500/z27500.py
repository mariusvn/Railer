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

from ..shared.facets import FacetMesh
from . import bogies, cars, coupler, nose, pantograph, roof, saloon, side_layout
from .body_shape import front_panel
from .detail_shapes import coarse
from .painted_parts import SHAPES, fingerprint, painted_triangles, tagged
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


@lru_cache(maxsize=None)
def motor_roof(level):
    mesh = roof.motor_car_roof(level).moved(y=-MOTOR_CAR_MIDDLE)
    return mesh if level else tagged(mesh, "motor_car_roof")


@lru_cache(maxsize=None)
def nose_coupler(level):
    """Its origin is on its axis, at the coupler face and at rail level."""
    end = nose.RECESS_END - nose.COUPLER_CONE
    if level:
        with coarse(level == 1):
            return coupler.coupler(level, end)
    return tagged(coupler.coupler(level, end), "coupler")


def trailer_roof(level, has_pantograph):
    mesh = roof.trailer_roof(level, has_pantograph)
    if has_pantograph and level < 2:
        with coarse(level == 1):
            mesh.add(pantograph.base())
    if level:
        return mesh
    return tagged(mesh, "pantograph_car_roof" if has_pantograph else "trailer_roof")


def add_motor_car(model, name, position, is_turned):
    def build(level):
        mesh = cars.motor_car(level)
        return mesh.half_turned() if is_turned else mesh

    def blade(level):
        mesh = nose.wiper(level)
        return mesh.half_turned() if is_turned else mesh

    def roof_build(level):
        mesh = motor_roof(level)
        return mesh.half_turned() if is_turned else mesh

    def coupler_build(level):
        mesh = nose_coupler(level)
        return mesh.half_turned() if is_turned else mesh

    model.moving_part(f"car_{name}", position, build)
    model.moving_part(f"car_{name}/roof_{name}", position, roof_build)
    middle = nose.COUPLER_CONE - MOTOR_CAR_MIDDLE
    model.moving_part(f"car_{name}/coupler_{name}", moved(position, (0, -middle if is_turned else middle, 0)), coupler_build)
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
    model.moving_part(f"car_{name}", position, cars.trailer)
    model.moving_part(f"car_{name}/roof_{name}", position, partial(trailer_roof, has_pantograph=has_pantograph))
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
def wheelset(level, is_motor):
    mesh = bogies.wheelset(level, is_motor)
    return mesh if level else tagged(mesh, "motor_wheelset" if is_motor else "trailer_wheelset")


@lru_cache(maxsize=None)
def full_bogie(is_motor):
    return tagged(bogies.motor_bogie(), "motor_bogie") if is_motor else tagged(bogies.jacobs_bogie(), "jacobs_bogie")


@lru_cache(maxsize=None)
def bogie_frame(level, is_motor, is_turned):
    if level == 2:
        return bogies.simple_bogie(is_motor)
    if level == 1:
        with coarse():
            mesh = bogies.motor_bogie() if is_motor else bogies.jacobs_bogie()
    else:
        mesh = full_bogie(is_motor)
    return mesh.half_turned() if is_turned else mesh


def add_bogie(model, number, position):
    is_motor = number in (1, 5)
    half = (MOTOR_BOGIE_WHEELBASE if is_motor else JACOBS_BOGIE_WHEELBASE) / 2
    model.moving_part(f"bogie_{number}", position, lambda level: bogie_frame(level, is_motor, number == 5))
    for index, y in enumerate((-half, half)):
        path = f"bogie_{number}/wheelset_{2 * number - 1 + index}"
        model.moving_part(path, moved(position, (0, y, WHEEL_RADIUS)), lambda level: wheelset(level, is_motor))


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


def painting_model():
    """What texturecraft/train_unwrap.py needs: the painted triangles of each source in their order,
    and what stands around them, which keeps the light away from their corners."""
    z27500()
    model = RawModel()
    half = {True: MOTOR_BOGIE_WHEELBASE / 2, False: JACOBS_BOGIE_WHEELBASE / 2}
    seats = [saloon.full_seat(220, saloon.SECOND_CLASS, False, -1), saloon.full_seat(saloon.FIRST_CLASS_HALF, saloon.FIRST_CLASS, False, -1)]
    meshes = {
        "motor_bogie": full_bogie(True), "jacobs_bogie": full_bogie(False), "coupler": nose_coupler(0), "motor_car_roof": motor_roof(0),
        "pantograph_car_roof": trailer_roof(0, True), "trailer_roof": trailer_roof(0, False), "second_class_seat": seats[0], "first_class_seat": seats[1],
        "second_class_shell": seats[0], "first_class_shell": seats[1],
    }  # fmt: skip
    for index, (source, mesh) in enumerate(meshes.items()):
        place = (index * (1200 if source.endswith(("seat", "shell")) else 4000), 0, 0)
        painted, around = FacetMesh(), FacetMesh()
        for material, _, corners in painted_triangles(mesh, source):
            painted.polygon(material, corners)
        for key, polygons in mesh.polygons.items():
            if source not in key.split("|"):
                around.polygons[key] = polygons
        if source.endswith("bogie"):
            is_motor = source == "motor_bogie"
            for y in (-half[is_motor], half[is_motor]):
                around.add(bogies.wheelset(0, is_motor).moved(y=y, z=WHEEL_RADIUS))
            low = 932 if is_motor else JACOBS_CUTOUT_TOP + 2
            around.box("roof_dark", (-1400, 1400), (-2300, 2300), (low, low + 20))
        if source == "coupler":
            around.add(nose.recess().moved(y=-nose.COUPLER_CONE))
        model.add(source, place, painted)
        if around.polygons:
            model.add(f"{source}_around", place, around)
        model.notes[source] = {"fingerprint": fingerprint(SHAPES[source])}
    return model


if __name__ == "__main__":
    if "--painting" in sys.argv:
        painting_model().write(RAW_EXPORT.with_name("z27500_painting.glb"), is_painted=False)
        sys.exit()
    train = z27500()
    width, length, height = (high - low for low, high in train.bounds())
    print(f"length {length:.1f}, width {width:.1f}, height {height:.1f}")
    train.write(RAW_EXPORT)
    print(f"wrote {RAW_EXPORT}")
