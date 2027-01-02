# /// script
# dependencies = ["shapely>=2.1", "fonttools"]
# ///
"""Raw models of the BB 63500. cad run assets/cad/bb63500/locomotive.py NAME [--sculpted]

NAME is a unit of build.py. The front, the large hood, is towards -Y here, which the GLB export turns into +Z. The
sculpted model has every bolt, joint and marking: only the bakes see it.
"""

import importlib
import sys
from functools import partial
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.bb63500"
    importlib.import_module(__package__)

from . import materials  # noqa: F401, adds the finishes before a model is written
from ..z27500.detail_shapes import coarse, lean
from ..z27500.raw_model import RawModel
from . import bogies, cab_shell, chassis, ends, hoods, inscriptions, interior

IS_SCULPTED = "--sculpted" in sys.argv


def marked(build, marks):
    """The shape, with its texts in the sculpted model."""
    return lambda level: build(level).add(marks()) if IS_SCULPTED else build(level)


# Nodes of each unit of build.py, and what builds them. `fittings` keeps its plain finishes: glass, lamps, wipers.
NODES = {
    "bb63500_hoods": {"hoods": marked(hoods.hoods, inscriptions.on_hoods)},
    "bb63500_chassis": {"chassis": marked(chassis.chassis, inscriptions.on_chassis), "end": marked(ends.end_gear, inscriptions.on_end)},
    "bb63500_cab": {"cab": marked(cab_shell.cab, inscriptions.on_cab)},
    "bb63500_bogie": {"bogie": bogies.bogie, "wheelset": bogies.wheelset},
    "bb63500_fittings": {
        "glass": cab_shell.glass,
        "inside": interior.interior,
        "lenses": ends.lenses,
        **{f"wiper_{end}_{name}": partial(cab_shell.wiper, is_front=end == "front", side=side) for end in ("front", "rear") for side, name in ((1, "left"), (-1, "right"))},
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
