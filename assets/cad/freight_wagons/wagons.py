# /// script
# dependencies = ["shapely>=2.1", "fonttools"]
# ///
"""Raw models of the freight wagons. cad run assets/cad/freight_wagons/wagons.py NAME [--sculpted]

NAME is a unit of build.py: a running gear, the body of a wagon or its load. The front is towards -Y here,
which the GLB export turns into +Z. The sculpted model has every bolt, weld and marking: only the bakes see it.
"""

import importlib
import sys
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.freight_wagons"
    importlib.import_module(__package__)

from . import wagon_materials  # noqa: F401, adds the finishes before a model is written
from ..z27500.detail_shapes import coarse, lean
from ..z27500.raw_model import RawModel
from . import coil_wagon, flat_wagons, gas_wagon, grain_wagon, hopper_wagon, loads, military, open_wagon, running_gear, tank_wagon

IS_SCULPTED = "--sculpted" in sys.argv
# Nodes of each unit of build.py, and what builds them.
NODES = {
    "running_gear": {"bogie": running_gear.bogie, "wheelset": running_gear.wheelset},
    "heavy_running_gear": {"bogie": running_gear.heavy_bogie, "wheelset": running_gear.wheelset},
    "faccns_load": {"ballast": loads.ballast},
    "tagnpps_load": {"wheat": loads.wheat},
    "sgnss_load": loads.CONTAINERS,
    "shimmns_load": {"coil": loads.coil},
    "snps_load": {f"log_{letter}": loads.log(seed) for seed, letter in enumerate("abc", 21)},
    "eaos_load": {"scrap": loads.scrap, "coal": loads.coal},
    "samms_load": {"leclerc": military.leclerc, "vab": military.vab},
    **{name: {"half": module.half, "details": module.details} for name, module in {
        "zacns_wagon": tank_wagon,
        "zags_wagon": gas_wagon,
        "faccns_wagon": hopper_wagon,
        "tagnpps_wagon": grain_wagon,
        "sgnss_wagon": flat_wagons.SGNSS,
        "shimmns_wagon": coil_wagon,
        "snps_wagon": flat_wagons.SNPS,
        "samms_wagon": flat_wagons.SAMMS,
        "eaos_wagon": open_wagon,
    }.items()},
}


def with_level(build):
    def built(level):
        with coarse(level == 1), lean(not IS_SCULPTED):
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
            print(f"{path:<24}{mesh.triangles():>8}")
    model.write(Path(__file__).resolve().parents[3] / f"build/cad/{name}{'_sculpted' if IS_SCULPTED else ''}.glb", is_painted=False)
