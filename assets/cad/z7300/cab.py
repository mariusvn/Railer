# /// script
# dependencies = ["shapely>=2.1", "fonttools"]
# ///
"""Driving cab, seen from the seat. Same origin and axes as the cars: the one of the trailer is the same, turned by half a
turn. cab_build.py runs every step."""

import importlib
import sys
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.z7300"
    importlib.import_module(__package__)

from ..shared.facets import FacetMesh
from ..shared.steel_shapes import APPEARANCES
from ..z27500 import cab_shapes  # noqa: F401, adds the common finishes of a cab
from ..z27500.raw_model import RawModel
from . import materials  # noqa: F401
from .cab_controls import controls
from .cab_desk import desk
from .cab_materials import MATERIALS
from .cab_parts import PARENTS, PARTS
from .cab_room import room

RAW_EXPORT = Path(__file__).resolve().parents[3] / "build/cad/z7300_cab.glb"


def cab():
    APPEARANCES.update(MATERIALS)
    model, meshes = RawModel(), controls()
    model.moving_part("cab", (0, 0, 0), lambda level: FacetMesh().add(desk(level)).add(room(level)) if level < 2 else None)
    for part in PARTS:
        parent = PARENTS.get(part.node)
        path = f"cab/{parent}/{part.node}" if parent else f"cab/{part.node}"
        model.moving_part(path, part.origin, lambda level, mesh=meshes[part.node]: None if level else mesh)
    return model


if __name__ == "__main__":
    model = cab()
    for path, _, mesh in model.parts:
        if mesh and mesh.triangles() > 1500:
            print(f"{path:<40}{mesh.triangles():>8}")
    model.write(RAW_EXPORT)
