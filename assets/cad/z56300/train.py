# /// script
# dependencies = ["shapely>=2.1", "fonttools"]
# ///
"""Raw models of the outside of the Z 56300. cad run assets/cad/z56300/train.py NAME [--sculpted]

NAME is a unit of outside_build.py. The front is towards -Y here, which the GLB export turns into +Z. The sculpted model has
every joint, screw and colour of the livery: only the bakes see it.
"""

import importlib
import sys
from functools import partial
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.z56300"
    importlib.import_module(__package__)

from . import materials  # noqa: F401, adds the finishes before a model is written
from ..z27500.detail_shapes import coarse, lean
from ..z27500.raw_model import RawModel
from . import cars, nose, running_gear, saloon
from .dimensions import BODY_MIDDLES, TRAIN_LENGTH

IS_SCULPTED = "--sculpted" in sys.argv
LONG, SHORT = 15445, 13695


def centred(build, car):
    """An end car, drawn from its coupler, brought to the middle of its two pivots."""
    shift = BODY_MIDDLES[0] if car == 1 else TRAIN_LENGTH - BODY_MIDDLES[5]
    return lambda level: build(level).moved(y=-shift)


def end_glass(sides):
    return lambda level: cars.glass(level, sides["left"]).add(cars.glass(level, sides["right"]).mirrored())




# Nodes of each unit of outside_build.py, and what builds them. `fittings` keeps its plain finishes: glass, lamps, insides.
NODES = {
    "z56300_nose": {"nose": nose.nose},
    "z56300_ends": {
        "end_single": centred(partial(cars.end_car, sides=cars.END_SINGLE), 1),
        "end_double": centred(partial(cars.end_car, sides=cars.END_DOUBLE), 6),
        "navy_leaf_front": partial(cars.leaf, is_front=True, paint="line_navy"),
        "navy_leaf_rear": partial(cars.leaf, is_front=False, paint="line_navy"),
    },
    "z56300_double": {"double_long": partial(cars.double_half, length=LONG), "double_short": partial(cars.double_half, length=SHORT)},
    "z56300_single": {
        "single": cars.single_half,
        "red_leaf_front": partial(cars.leaf, is_front=True, paint="door_red"),
        "red_leaf_rear": partial(cars.leaf, is_front=False, paint="door_red"),
    },
    "z56300_running": {
        "end_bogie": running_gear.end_bogie,
        "jacobs_bogie": running_gear.jacobs_bogie,
        "wheelset": running_gear.wheelset,
        "pantograph_base": running_gear.pantograph_base,
        **{f"arm_{name}": build for name, _, build in running_gear.pantograph_parts()},
    },
    "z56300_fittings": {
        "nose_glass": nose.glass,
        "nose_inside": saloon.cab_from_outside,
        "lenses": nose.lenses,
        "wiper": nose.wiper,
        "leaf_glass": cars.leaf_glass,
        "end_single_glass": centred(end_glass(cars.END_SINGLE), 1),
        "end_double_glass": centred(end_glass(cars.END_DOUBLE), 6),
        "double_long_glass": lambda level: cars.glass(level, cars.double_side(LONG)).moved(y=-LONG / 2),
        "double_short_glass": lambda level: cars.glass(level, cars.double_side(SHORT)).moved(y=-SHORT / 2),
        "single_glass": lambda level: cars.glass(level, cars.SINGLE).moved(y=-5010),
        "saloon_end_single": centred(saloon.end_single, 1),
        "saloon_end_double": centred(saloon.end_double, 6),
        "saloon_double_long": partial(saloon.double, length=LONG),
        "saloon_double_short": partial(saloon.double, length=SHORT),
        "saloon_single": saloon.single,
    },
}


def with_level(build):
    def built(level):
        with coarse(level > 0), lean(not IS_SCULPTED):
            return None if IS_SCULPTED and level else build(level)

    return built


if __name__ == "__main__":
    name = next(argument for argument in sys.argv[1:] if not argument.startswith("--"))
    model = RawModel()
    for node, build in NODES[name].items():
        model.moving_part(node, (0, 0, 0), with_level(build))
    print([f"{low:.0f} to {high:.0f}" for low, high in model.bounds()])
    for path, _, mesh in model.parts:
        if mesh:
            print(f"{path:<32}{mesh.triangles():>8}")
    model.write(Path(__file__).resolve().parents[3] / f"build/cad/{name}{'_sculpted' if IS_SCULPTED else ''}.glb", is_painted=False)
