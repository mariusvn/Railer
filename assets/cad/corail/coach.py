# /// script
# dependencies = ["shapely>=2.1", "fonttools"]
# ///
"""Raw models of the Corail coaches. cad run assets/cad/corail/coach.py NAME [--sculpted]

NAME is a unit of outside_build.py. The front is towards -Y here, which the GLB export turns into +Z. The sculpted model
has every joint, rib and marking: only the bakes see it.
"""

import importlib
import sys
from pathlib import Path

if not __package__:
    # `cad run` finds the package of a script only when it declares a CAD model.
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
    __package__ = "assets.cad.corail"
    importlib.import_module(__package__)

from . import materials  # noqa: F401, adds the finishes before a model is written
from ..z27500.detail_shapes import coarse, lean
from ..z27500.raw_model import RawModel
from . import bogies, body, compartments, doors, ends, inscriptions, inside, underframe
from .dimensions import END, VTU, VU

IS_SCULPTED = "--sculpted" in sys.argv


def marked(build, marks):
    """The shape, with its texts in the sculpted model."""
    return lambda level: build(level).add(marks()) if IS_SCULPTED else build(level)


def panels(shell):
    name = "vtu" if shell is VTU else "vu"
    return {f"door_{name}_{part}_{end}": build(shell, end == "rear") for end in ("front", "rear") for part, build in (("narrow", doors.narrow), ("wide", doors.wide))}


EDGE = VTU.recess[1]
CLASSES = {"first": ("coach_yellow", "1", "11 - 68", ("Salle", "Non fumeurs"), "50 87 10-77 142-5", 58), "second": ("coach_green", "2", "11 - 98", ("Salle", "Non fumeurs"), "50 87 21-77 318-2", 88)}


def class_half(paint, number, places, kind, coach_number, seats):
    plates, panel = inscriptions.class_plates(number, places, kind), inscriptions.number_panel(coach_number, seats, True)
    return lambda level: body.band(level, paint, -EDGE, EDGE).add(plates(level)).add(panel(level))


# Nodes of each unit, and what builds them. `corail_fittings` keeps its plain finishes: glass, lamps, what is inside.
NODES = {
    "corail_saloon_body": {
        "half": marked(body.vtu_half, inscriptions.on_vtu_half),
        "end_plain": lambda level: body.vtu_end(level, False),
        "end_toilets": lambda level: body.vtu_end(level, True),
        "grille": body.side_grille,
        **{f"class_{name}": class_half(*values) for name, values in CLASSES.items()},
        **{f"class_{name}_end": (lambda level, paint=values[0]: body.band(level, paint, EDGE, END, 2)) for name, values in CLASSES.items()},
        **panels(VTU),
    },
    "corail_couchette_body": {"side": marked(body.vu_half, inscriptions.on_vu_half), **panels(VU)},
    "corail_bogie": {"bogie": bogies.bogie, "wheelset": bogies.wheelset},
    "corail_ends": {"end": ends.end, "underframe": underframe.underframe},
    "corail_fittings": {
        "lenses": ends.lenses,
        "glass_saloon": body.vtu_glass,
        "glass_toilets": body.vtu_small_glass,
        "glass_compartments": body.vu_glass(body.ETCHED),
        "glass_corridor": body.vu_glass(body.GLASS),
        **{f"glass_{name}_{end}": doors.glass(shell, end == "rear") for name, shell in (("vtu", VTU), ("vu", VU)) for end in ("front", "rear")},
        "inside_first": inside.saloon(True),
        "inside_second": inside.saloon(False),
        "inside_couchette": compartments.compartments,
    },
}
NODES |= inside.NODES | compartments.NODES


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
