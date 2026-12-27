"""Motor car and trailer at each level of detail, and their moving parts."""

from ..shared.facets import FacetMesh
from . import exterior, nose, pantograph, roof, side_layout, underframe_equipment
from .car_body import across, door_leaf, end_wall, fairing, flat, gangway, place, side, underframe
from .saloon_fittings import TUNNEL
from .train_dimensions import *

END = side_layout.MOTOR_CAR_END


def motor_side(level, name):
    grille = side_layout.GRILLE if name == "right" else None
    windows = side_layout.motor_car_windows(name)
    mesh = side(
        level, CAB_SEAM, END, windows, side_layout.MOTOR_DOOR, side_layout.motor_car_bands(name),
        side_layout.motor_car_displays(name), side_layout.motor_car_cutouts(), grille, [side_layout.MOTOR_POCKET],
    )  # fmt: skip
    if level == 0:
        exterior.motor_side(mesh, name)
        exterior.car_end(mesh, END, 1)
    mesh.add(fairing(level, CAB_SEAM, END, side_layout.motor_car_slots()))
    return mesh


def motor_car(level):
    """`y` is the distance from the coupler face."""
    mesh = motor_side(level, "left").add(motor_side(level, "right").mirrored())
    mesh.add(nose.nose(level)).add(roof.motor_car_roof(level))
    underframe(mesh, MOTOR_CUTOUT_END, MOTOR_CAR_LENGTH - JACOBS_CUTOUT)
    if level == 0:
        underframe_equipment.under_car(mesh, MOTOR_CUTOUT_END, MOTOR_CAR_LENGTH - JACOBS_CUTOUT)
    for end, low in ((MOTOR_CUTOUT_END, 420), (MOTOR_CAR_LENGTH - JACOBS_CUTOUT, 420)):
        across(mesh, "roof_dark", end, low, MOTOR_CUTOUT_TOP if end == MOTOR_CUTOUT_END else JACOBS_CUTOUT_TOP, end > 10000)
    flat(mesh, "roof_dark", 1430, 1500, MOTOR_CUTOUT_END, MOTOR_CUTOUT_TOP, up=False)
    flat(mesh, "roof_dark", 1395, MOTOR_CAR_LENGTH - JACOBS_CUTOUT, END, JACOBS_CUTOUT_TOP, up=False)
    end_wall(mesh, level, END, True, TUNNEL)
    mesh.add(gangway(level, END, 1))
    if level == 0:
        flat(mesh, "roof_dark", 1300, 700, CAB_BULKHEAD, HIGH_FLOOR - 15)
        across(mesh, "interior_wall", CAB_BULKHEAD - 60, HIGH_FLOOR - 15, FAIRING_BOTTOM, False)
    return mesh.moved(y=-MOTOR_CAR_MIDDLE)


def trailer_side(level, name="left"):
    end = side_layout.TRAILER_END
    windows = side_layout.trailer_windows()
    mesh = side(
        level, -end, end, windows, side_layout.TRAILER_DOOR, side_layout.trailer_bands(),
        side_layout.trailer_displays(), side_layout.trailer_cutouts(), pockets=side_layout.trailer_pockets(),
    )  # fmt: skip
    if level == 0:
        exterior.trailer_side(mesh, 1 if name == "left" else -1, "ZR 271501")
        for direction in (-1, 1):
            exterior.car_end(mesh, direction * end, direction)
    mesh.add(fairing(level, -end, end, side_layout.trailer_slots()))
    return mesh


def trailer(level, with_pantograph):
    """`y` is measured from the middle of the car."""
    end, cutout = side_layout.TRAILER_END, TRAILER_LENGTH / 2 - JACOBS_CUTOUT
    mesh = FacetMesh().add(trailer_side(level)).add(trailer_side(level, "right").mirrored())
    mesh.add(roof.trailer_roof(level, with_pantograph))
    if with_pantograph and level < 2:
        mesh.add(pantograph.base())
    underframe(mesh, -cutout, cutout)
    if level == 0:
        underframe_equipment.under_car(mesh, -cutout, cutout)
    for direction in (-1, 1):
        rear = direction > 0
        across(mesh, "roof_dark", direction * cutout, BODY_BOTTOM, JACOBS_CUTOUT_TOP, rear)
        end_wall(mesh, level, direction * end, rear, TUNNEL)
        flat(mesh, "roof_dark", 1395, *sorted((direction * cutout, direction * end)), JACOBS_CUTOUT_TOP, up=False)
        mesh.add(gangway(level, direction * end, direction))
    return mesh


def left_door_leaves(level, door, is_mirrored=False, passenger_class="2"):
    """Two leaves, each with its origin at the middle of its bottom edge, on the outer skin."""
    first, last, bottom, _ = door
    middle = (first + last) / 2
    leaves = {}
    for name, start, end in (("front", first, middle), ("rear", middle, last)):
        x, y, z = place((start + end) / 2, bottom)
        leaves[name] = (door_leaf(level, start, end, middle, -1 if is_mirrored else 1, passenger_class).moved(-x, -y, -z), (x, y, z))
    return leaves
