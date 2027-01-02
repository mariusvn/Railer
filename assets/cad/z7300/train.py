# /// script
# dependencies = ["shapely>=2.1", "fonttools"]
# ///
"""Raw models of the Z 7300. cad run assets/cad/z7300/train.py NAME [--sculpted]

NAME is a unit of outside_build.py. Both cars are made with their cab towards -Y: the trailer is turned in the game. The
sculpted model has every bolt, joint, marking and the livery: only the bakes see it.
"""

import importlib
import sys
from functools import partial
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.z7300"
    importlib.import_module(__package__)

from . import materials  # noqa: F401, adds the finishes before a model is written
from ..z27500.detail_shapes import coarse, lean
from ..z27500.raw_model import RawModel
from . import bogies, cab_view, cab_wall, car_body, ends, inscriptions, nose, roof, saloon, underframe
from .dimensions import CARS

IS_SCULPTED = "--sculpted" in sys.argv
NAMES = {1: "left", -1: "right"}


def marked(build, marks, **values):
    """The shape, with its texts in the sculpted model."""
    return lambda level: build(level, **values).add(marks(**values)) if IS_SCULPTED else build(level, **values)


def framed(level, car, way, part):
    """Parts 0 and 3 of a side also carry what surrounds the doors, once for both sides."""
    mesh = car_body.body_side(level, car, way, part)
    if (way, part) == (1, 1):
        car_body.door_frames(mesh, car, level)
    return mesh


def side_unit(car):
    nodes = {}
    for way, name in NAMES.items():
        nodes[f"cab_wall_{name}"] = marked(cab_wall.cab_wall, inscriptions.on_cab_wall, car=car, way=way)
        for part in range(4):
            nodes[f"side_{name}_{part}"] = marked(framed, inscriptions.on_body, car=car, way=way, part=part)
        for which, end in enumerate(("front", "rear")):
            nodes[f"door_{name}_{end}"] = partial(car_body.door_leaf, car=car, which=which, way=way)
    nodes["plate"] = marked(nose.number_plate, inscriptions.on_plate, car=car)
    return {f"{car}_{name}": build for name, build in nodes.items()}


PARTS = roof.PANTOGRAPH
NODES = {
    "z7300_side_m": side_unit("m"),
    "z7300_side_r": side_unit("r"),
    "z7300_ends": {"nose": nose.nose, "front_gear": ends.front_gear, "gangway": ends.gangway},
    "z7300_roof": {**{f"roof_{car}": partial(roof.roof, car=car) for car in CARS}, **{f"underframe_{car}": partial(underframe.underframe, car=car) for car in CARS}},
    "z7300_bogie": {"bogie_m": bogies.bogie, "bogie_r": partial(bogies.bogie, is_motor=False), "wheelset": bogies.wheelset, "wheelset_discs": partial(bogies.wheelset, has_discs=True)},
    "z7300_fittings": {
        "windscreen": nose.glass, "lenses": nose.lenses, "cab_panes": cab_wall.panes, "cab_inside": cab_view.cab_inside, "crew_room": saloon.crew_room,
        "wiper_left": partial(nose.wiper, way=1), "wiper_right": partial(nose.wiper, way=-1), "pantograph_base": roof.pantograph_base,
        **{f"pantograph_{name}": build for name, build in PARTS.items()},
        **{f"saloon_{car}": partial(saloon.saloon, car=car) for car in CARS},
        **{f"glass_{car}": partial(saloon.side_glass, car=car) for car in CARS},
        **{f"pane_{car}_{name}_{end}": partial(saloon.door_glass, car=car, which=which, way=way) for car in CARS for way, name in NAMES.items() for which, end in enumerate(("front", "rear"))},
    },
}  # fmt: skip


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
    totals = {}
    for path, _, mesh in model.parts:
        if mesh:
            level = path.split("/")[1] if "LOD" in path else "LOD0"
            totals[level] = totals.get(level, 0) + mesh.triangles()
            print(f"{path:<32}{mesh.triangles():>8}")
    print(totals)
    model.write(Path(__file__).resolve().parents[3] / f"build/cad/{name}{'_sculpted' if IS_SCULPTED else ''}.glb", is_painted=False)

