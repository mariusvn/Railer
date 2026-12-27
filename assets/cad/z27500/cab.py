"""Driving cab, seen from the seat. Same origin and axes as the motor car `car_m1`.

The sources are cab_frame.py (measured places), cab_materials.py (finishes), cab_dials.py (printed faces),
cab_parts.py (moving parts), cab_desk.py, cab_room.py, cab_bulkhead.py, cab_seat.py and cab_controls.py.
cab_build.py runs every step.
"""

from pathlib import Path

import build123d as bd
from cad import export, model

from ..shared.facets import FacetMesh
from ..shared.steel_shapes import assembly, origin_marker
from .cab_controls import controls
from .cab_desk import desk
from .cab_frame import world
from .cab_parts import PARTS
from .cab_room import room

RAW_EXPORT = Path(__file__).resolve().parents[3] / "build/cad/z27500_cab.glb"


def placed(shape, label, x, y, z):
    part = shape.moved(bd.Location((x, y, z)))
    part.label = label
    return part


def fixed_part(level):
    return FacetMesh().add(desk(level)).add(room(level)).mapped(world).part("shell")


@model
def z27500_cab():
    meshes = controls()
    parts = [origin_marker(), fixed_part(0), assembly("LOD1", [fixed_part(1)])]
    parts += [placed(assembly("part", [origin_marker(), meshes[part.node].part("shell")]), part.node, *world(part.origin)) for part in PARTS]
    return assembly("z27500_cab", [assembly("cab", parts)])


if __name__ == "__main__":
    export(z27500_cab(), RAW_EXPORT)
