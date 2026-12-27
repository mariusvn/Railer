"""Motor car and trailer at each level of detail, and their moving parts."""

from ..shared.facets import FacetMesh
from . import exterior, nose, pantograph, roof, side_layout, underframe_equipment
from .car_body import FLOOR_OVER_BOGIE, across, bench, door_leaf, fairing, flat, gangway, interior_side, low_floor, place, side, underframe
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
    if level == 0:
        high = [window for window in windows if window[0] < HIGH_FLOOR_END]
        low = [window for window in windows if window[0] > HIGH_FLOOR_END]
        mesh.add(interior_side(CAB_BULKHEAD, HIGH_FLOOR_END, high, None, HIGH_FLOOR))
        mesh.add(interior_side(HIGH_FLOOR_END, END, low, side_layout.MOTOR_DOOR, LOW_FLOOR, side_layout.motor_car_cutouts()[1:]))
        for y, facing in ((4300, 1), (5650, -1), (6050, 1), (7420, -1), (7820, 1), (9180, -1), (9580, 1), (10750, -1)):
            bench(mesh, y, HIGH_FLOOR, facing)
        rows = ((14050, 1), (15300, -1), (15800, 1), (17050, -1), (17550, 1), (18800, -1), (19300, 1), (20550, -1))
        for y, facing in rows if name == "left" else rows[3:]:
            bench(mesh, y, LOW_FLOOR, facing)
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
    across(mesh, "roof_dark", END, JACOBS_CUTOUT_TOP, FAIRING_BOTTOM, True)
    mesh.add(gangway(level, END, 1))
    if level == 0:
        flat(mesh, "interior_floor", 1370, CAB_BULKHEAD, HIGH_FLOOR_END, HIGH_FLOOR)
        low_floor(mesh, HIGH_FLOOR_END, END, HIGH_FLOOR_END, MOTOR_CAR_LENGTH - JACOBS_CUTOUT)
        flat(mesh, "roof_dark", 1300, 700, CAB_BULKHEAD, HIGH_FLOOR - 15)
        flat(mesh, "interior_ceiling", 1215, CAB_BULKHEAD, END, CEILING, up=False)
        across(mesh, "interior_wall", CAB_BULKHEAD, HIGH_FLOOR, CEILING, True, 80)
        across(mesh, "interior_wall", CAB_BULKHEAD - 60, HIGH_FLOOR - 15, FAIRING_BOTTOM, False)
        across(mesh, "interior_wall", END - 60, FLOOR_OVER_BOGIE, CEILING, False, 80)
        mesh.polygon("interior_wall", [(1360, HIGH_FLOOR_END, LOW_FLOOR), (-1360, HIGH_FLOOR_END, LOW_FLOOR), (-1360, HIGH_FLOOR_END, HIGH_FLOOR), (1360, HIGH_FLOOR_END, HIGH_FLOOR)])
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
    if level == 0:
        mesh.add(interior_side(-end, end, windows, side_layout.TRAILER_DOOR, LOW_FLOOR, side_layout.trailer_cutouts()))
        for y, facing in ((2050, 1), (3400, -1), (3900, 1), (5250, -1), (5750, 1), (7050, -1)):
            for direction in (-1, 1):
                bench(mesh, direction * y, LOW_FLOOR, direction * facing)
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
        across(mesh, "roof_dark", direction * end, JACOBS_CUTOUT_TOP, FAIRING_BOTTOM, rear)
        flat(mesh, "roof_dark", 1395, *sorted((direction * cutout, direction * end)), JACOBS_CUTOUT_TOP, up=False)
        mesh.add(gangway(level, direction * end, direction))
        if level == 0:
            across(mesh, "interior_wall", direction * (end - 60), FLOOR_OVER_BOGIE, CEILING, not rear, 80)
    if level == 0:
        low_floor(mesh, -end, end, -cutout, cutout)
        flat(mesh, "interior_ceiling", 1215, -end, end, CEILING, up=False)
    return mesh


def left_door_leaves(level, door, is_mirrored=False):
    """Two leaves, each with its origin at the middle of its bottom edge, on the outer skin."""
    first, last, bottom, _ = door
    middle = (first + last) / 2
    leaves = {}
    for name, start, end in (("front", first, middle), ("rear", middle, last)):
        x, y, z = place((start + end) / 2, bottom)
        leaves[name] = (door_leaf(level, start, end, middle, -1 if is_mirrored else 1).moved(-x, -y, -z), (x, y, z))
    return leaves
