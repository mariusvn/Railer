# /// script
# dependencies = ["shapely>=2.1", "fonttools"]
# ///
"""Raw models of the BB 7200. cad run assets/cad/bb7200/locomotive.py NAME [--sculpted]

NAME is a unit of outside_build.py. The front, cab 1, is towards -Y here, which the GLB export turns into +Z. The sculpted model
has every bolt, joint, colour band and marking: only the bakes see it.
"""

import importlib
import sys
from functools import partial
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.bb7200"
    importlib.import_module(__package__)

from . import materials  # noqa: F401, adds the finishes before a model is written
from ..z27500.detail_shapes import coarse, lean
from ..z27500.raw_model import RawModel
from . import body, bogies, ends, inscriptions, interior, nose, pantographs, roof

IS_SCULPTED = "--sculpted" in sys.argv


def marked(build, marks):
    """The shape, with its texts in the sculpted model."""
    return lambda level: build(level).add(marks()) if IS_SCULPTED else build(level)


# Nodes of each unit of outside_build.py, and what builds them. `fittings` keeps its plain finishes: glass, lamps, wipers.
NODES = {
    "bb7200_body": {"middle": marked(body.middle, inscriptions.on_middle), "shell": marked(nose.end_shell, inscriptions.on_shell)},
    "bb7200_gear": {"gear": ends.end_gear, "tanks": body.tanks},
    "bb7200_roof": {"equipment": roof.equipment, "lower_arm": pantographs.lower_arm, "upper_arm": pantographs.upper_arm, "head": pantographs.head},
    "bb7200_bogie": {"bogie": bogies.bogie, "wheelset": bogies.wheelset},
    "bb7200_fittings": {
        "glass": nose.glass,
        "lenses": nose.lenses,
        "inside": interior.interior,
        "number_1": partial(inscriptions.cab_number, "1"),
        "number_2": partial(inscriptions.cab_number, "2"),
        **{f"wiper_{name}": partial(nose.wiper, side=side) for side, name in ((1, "left"), (-1, "right"))},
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
