# /// script
# dependencies = ["shapely>=2.1", "fonttools"]
# ///
"""Whole BB 26000. The front is towards -Y here, which the GLB export turns into +Z.

Origin: middle of the locomotive, at rail level. Only the front half of the body, one bogie and one
wheelset are written: assemble.py adds the others in Blender, so that they share their painted textures.
"""

import importlib
import sys
from functools import partial
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.bb26000"
    importlib.import_module(__package__)

from ..shared.facets import FacetMesh
from . import locomotive_materials  # noqa: F401, adds the finishes before the model is written
from ..z27500.detail_shapes import coarse, lean
from ..z27500.raw_model import RawModel
from . import body, bogies, markings, nose, pantographs, roof
from .locomotive_dimensions import *

# The sculpted model has every bolt, joint and marking. Only the bakes see it: the game model is lean.
IS_SCULPTED = "--sculpted" in sys.argv
RAW_EXPORT = Path(__file__).resolve().parents[3] / f"build/cad/bb26000{'_sculpted' if IS_SCULPTED else ''}.glb"


def with_level(build):
    def built(level):
        with coarse(level == 1), lean(not IS_SCULPTED):
            return None if IS_SCULPTED and level else build(level)

    return built


def body_half(level):
    mesh = body.front_half(level)
    bogies.body_brackets(mesh, level)
    if IS_SCULPTED:
        mesh.add(markings.side_markings())
    return mesh


def nose_and_markings(level):
    mesh = nose.nose(level)
    return mesh.add(markings.end_markings()) if IS_SCULPTED else mesh


def body_details(level):
    """What is not the same in both halves."""
    mesh = FacetMesh()
    body.tank(mesh, level)
    if level == 0:
        mesh.add(markings.cab_number("1")).add(markings.cab_number("2").half_turned())
    return mesh


def add_pantograph(model, prefix, head, is_rear):
    turn = (lambda mesh: mesh and mesh.half_turned()) if is_rear else (lambda mesh: mesh)
    sign = -1 if is_rear else 1
    path, joint = "body", (0, 0, 0)
    for part, offset, build in (
        ("lower_arm", pantographs.HINGE, pantographs.lower_arm),
        ("upper_arm", pantographs.elbow_offset(), pantographs.upper_arm),
        ("head", pantographs.head_offset(), head),
    ):
        path = f"{path}/{prefix}_{part}"
        joint = (0, joint[1] + sign * offset[0], joint[2] + offset[1])
        model.moving_part(path, joint, lambda level, build=build: turn(with_level(build)(level)))


def bb26000():
    model = RawModel()
    middle = (0, 0, 0)
    model.moving_part("body", middle, with_level(body_half))
    model.moving_part("body/body_details", middle, with_level(body_details))
    model.moving_part("body/cab_front", middle, with_level(nose_and_markings))
    model.moving_part("body/roof", middle, with_level(roof.equipment))
    for sign, name in ((1, "left"), (-1, "right")):
        pivot = front(sign * nose.WIPER_PIVOTS[0][0], nose.WIPER_PIVOTS[0][1])
        model.moving_part(f"body/wiper_front_{name}", pivot, with_level(partial(nose.wiper, sign=sign)))
    add_pantograph(model, "pantograph", pantographs.wide_head, True)
    add_pantograph(model, "front_pantograph", pantographs.narrow_head, False)
    model.moving_part("bogie_1", (0, -PIVOT, 0), with_level(bogies.bogie))
    model.moving_part("bogie_1/wheelset_1", (0, -PIVOT - BOGIE_WHEELBASE / 2, WHEEL_RADIUS), with_level(bogies.wheelset))
    return model


if __name__ == "__main__":
    locomotive = bb26000()
    for (low, high), name in zip(locomotive.bounds(), "xyz"):
        print(f"{name}: {low:.0f} to {high:.0f}")
    for path, _, mesh in locomotive.parts:
        if mesh:
            print(f"{path:<62}{sum(len(polygon) - 2 for polygons in mesh.polygons.values() for polygon in polygons):>8}")
    print(f"lowered {pantographs.lowered_height():.0f}, raised to 5500: {pantographs.raised_angles(5500)}")
    locomotive.write(RAW_EXPORT)
