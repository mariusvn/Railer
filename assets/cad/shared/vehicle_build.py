"""Builds and paints the outside of a vehicle, with the tools of the freight wagons. See assets/cad/bb63500/outside_build.py.

A unit is what shares one texture. Its raw models come from `cad run SCRIPT UNIT [--sculpted]`, as in
assets/cad/bb63500/locomotive.py: the lean one of the game and the sculpted one of the bakes. The fittings (glass, lamps,
wipers, what shows inside) have no texture.
"""

import argparse
import json
import shutil
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

SHARED = Path(__file__).resolve().parent
PROJECT = SHARED.parents[2]
WAGONS = PROJECT / "assets/cad/freight_wagons"
sys.path[:0] = [str(WAGONS), str(SHARED)]

import build  # noqa: E402
from build import blender, nodes_of, run  # noqa: E402
from one_at_a_time import held  # noqa: E402
from painting_tools import stretched_share  # noqa: E402


@dataclass
class Vehicle:
    # Folder of the vehicle in content-packs/vehicles and in build/.
    name: str
    # Script of the raw models.
    script: Path
    # Unit: (side of its texture in pixels, metres between the sculpted model and the one of the game).
    units: dict
    # Node of the game: {"parent": name or None, "place": metres in the axes of the model, "parts": [[source node, is turned by half a turn]]},
    # with a place in metres after it for a part that is there several times.
    nodes: dict
    # Called once the painting module is there: returns its LOOKS for the units, (masks, layers).
    looks: callable
    fittings: str = ""
    # More than one model, such as the cars of a train that share their units: {folder: nodes}.
    models: dict = field(default_factory=dict)

    @property
    def work(self):
        return PROJECT / "build" / self.name


def shapes(vehicle, name):
    """A unit with its texture coordinates and its plain finishes."""
    folder, raw = vehicle.work / name, PROJECT / f"build/cad/{name}.glb"
    folder.mkdir(parents=True, exist_ok=True)
    cad = shutil.which("cad") or Path.home() / ".local/bin/cad.exe"
    run(cad, "run", vehicle.script, name)
    blender(PROJECT / "assets/blender/optimize.py", "--input", raw, "--output", folder / "optimized.glb", "--expect", *nodes_of(raw))
    if name == vehicle.fittings:
        return
    run(cad, "run", vehicle.script, name, "--sculpted")
    blender(WAGONS / "assemble.py", "unit", folder / "optimized.glb", vehicle.units[name][0], folder / "unit.glb")
    for node, share in stretched_share(folder / "unit.glb").items():
        level = next((level for level in ("_LOD1", "_LOD2") if node.endswith(level)), "")
        if share > build.LARGEST_STRETCH[level]:
            sys.exit(f"{name}: the texture is stretched on {share:.1%} of {node}")


def assemble(vehicle, nodes, output):
    output.parent.mkdir(parents=True, exist_ok=True)
    files = [vehicle.work / name / "unit.glb" for name in vehicle.units] + ([vehicle.work / vehicle.fittings / "optimized.glb"] if vehicle.fittings else [])
    plan = vehicle.work / f"{output.parent.name}_nodes.json"
    plan.write_text(json.dumps({"files": [str(file) for file in files], "nodes": nodes}), encoding="utf-8")
    report = blender(SHARED / "vehicle_assemble.py", plan, output)
    print(output.parent.name, *(line for line in report.splitlines() if line.startswith("node ")), sep="\n  ")


def main(vehicle):
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", nargs="?", type=Path, default=PROJECT / "build/look/vehicles" / vehicle.name, help="folder of the model; those of `models` go beside it")
    parser.add_argument("--scale", type=int, default=1, help="divides the size of the textures, for a quick look")
    parser.add_argument("--only-shapes", action="store_true")
    parser.add_argument("--only-paint", nargs="*", choices=list(vehicle.units))
    parser.add_argument("--units", nargs="+", choices=list(vehicle.units), help="only these, with the fittings: the others keep their shapes and their textures")
    options = parser.parse_args()
    output = options.directory.resolve()
    models = vehicle.models or {output.name: vehicle.nodes}
    build.UNITS.update(vehicle.units)
    vehicle.work.mkdir(parents=True, exist_ok=True)
    units = options.units or list(vehicle.units)
    with ThreadPoolExecutor(3) as steps:
        if options.only_paint is None:
            list(steps.map(lambda name: shapes(vehicle, name), units))
            # Two programs can build units of the same vehicle.
            with held(f"{vehicle.name}_model", 1):
                if vehicle.fittings:
                    shapes(vehicle, vehicle.fittings)
                list(steps.map(lambda folder: assemble(vehicle, models[folder], output.parent / folder / "model.glb"), models))
        if options.only_shapes:
            return
        import painting

        painting.WORK = vehicle.work
        painting.LOOKS |= vehicle.looks(painting)
        names = options.only_paint or units
        list(steps.map(lambda name: painting.paint(name, options.scale), names))
    for folder, nodes in models.items():
        used = {part for node in nodes.values() for part, *_ in node["parts"]}
        for name in names:
            # A model only carries the textures of its own units.
            if used & set(nodes_of(PROJECT / f"build/cad/{name}.glb")):
                (output.parent / folder).mkdir(parents=True, exist_ok=True)
                shutil.copy(vehicle.work / name / f"{name}_painted.painted", output.parent / folder / f"{name}_painted.painted")
