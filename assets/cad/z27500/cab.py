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


def moving_part(part, meshes, origin=(0, 0, 0)):
    """With the parts that it carries, placed from its own origin."""
    place = tuple(a - b for a, b in zip(world(part.origin), origin))
    carried = [moving_part(child, meshes, world(part.origin)) for child in PARTS if child.parent == part.node]
    return placed(assembly("part", [origin_marker(), meshes[part.node].part("shell"), *carried]), part.node, *place)


@model
def z27500_cab():
    meshes = controls()
    parts = [origin_marker(), fixed_part(0), assembly("LOD1", [fixed_part(1)])]
    parts += [moving_part(part, meshes) for part in PARTS if not part.parent]
    return assembly("z27500_cab", [assembly("cab", parts)])


if __name__ == "__main__":
    export(z27500_cab(), RAW_EXPORT)
