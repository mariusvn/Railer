"""Whole wagon. The front is towards -Y here, which the GLB export turns into +Z."""

from pathlib import Path

import build123d as bd
from cad import export, model

from ..shared.steel_shapes import assembly, origin_marker
from .body import body
from .bogie import bogie
from .wagon_dimensions import BOGIE_WHEELBASE, PIVOT_DISTANCE, WHEEL_RADIUS
from .wheelset import wheelset


RAW_EXPORT = Path(__file__).resolve().parents[3] / "build/cad/eaos_wagon.glb"


def placed(shape, label, y, z=0):
    part = shape.moved(bd.Location((0, y, z)))
    part.label = label
    return part


def complete_bogie(number, y):
    wheelsets = [
        placed(wheelset().shape, f"wheelset_{2 * number - 1}", -BOGIE_WHEELBASE / 2, WHEEL_RADIUS),
        placed(wheelset().shape, f"wheelset_{2 * number}", BOGIE_WHEELBASE / 2, WHEEL_RADIUS),
    ]
    frame = placed(bogie().shape, "frame", 0)
    return placed(assembly("bogie", [origin_marker(), frame, *wheelsets]), f"bogie_{number}", y)


@model
def eaos_wagon():
    wagon = assembly("eaos_wagon", [
        body().shape,
        complete_bogie(1, -PIVOT_DISTANCE / 2),
        complete_bogie(2, PIVOT_DISTANCE / 2),
    ])  # fmt: skip
    size = wagon.bounding_box().size
    assert abs(size.Y - 14040) < 1, f"length over buffers is {size.Y}"
    assert abs(size.X - 3036) < 1, f"width is {size.X}"
    return wagon


if __name__ == "__main__":
    export(eaos_wagon(), RAW_EXPORT)
