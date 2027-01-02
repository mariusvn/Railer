# /// script
# dependencies = ["shapely>=2.1", "fonttools"]
# ///
"""Driving cab, seen from the seat. Same origin and axes as the motor car `car_m1`.

The sources are cab_frame.py (measured places), cab_materials.py (finishes), cab_dials.py (printed faces),
cab_parts.py (moving parts), cab_desk.py, cab_room.py, cab_bulkhead.py, cab_seat.py and cab_controls.py.
cab_build.py runs every step.
"""

import importlib
import sys
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.z27500"
    importlib.import_module(__package__)

from ..shared.facets import FacetMesh
from ..shared.steel_shapes import APPEARANCES, OPACITIES as SHARED_OPACITIES
from .cab_controls import controls
from .cab_desk import desk
from .cab_frame import world
from .cab_materials import MATERIALS, OPACITIES
from .cab_parts import PARTS
from .cab_room import room
from .raw_model import RawModel

RAW_EXPORT = Path(__file__).resolve().parents[3] / "build/cad/z27500_cab.glb"


def cab():
    APPEARANCES.update(MATERIALS)
    SHARED_OPACITIES.update(OPACITIES)
    model, meshes = RawModel(), controls()
    model.moving_part("cab", (0, 0, 0), lambda level: FacetMesh().add(desk(level)).add(room(level)).mapped(world) if level < 2 else None)
    for part in PARTS:
        path = f"cab/{part.parent}/{part.node}" if part.parent else f"cab/{part.node}"
        model.moving_part(path, world(part.origin), lambda level, mesh=meshes[part.node]: None if level else mesh)
    return model


if __name__ == "__main__":
    cab().write(RAW_EXPORT)
