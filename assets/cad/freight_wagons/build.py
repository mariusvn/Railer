"""Builds and paints freight wagons.

python assets/cad/freight_wagons/build.py [--scale N] [--only-shapes | --only-paint] NAME [NAME ...]

NAME is a wagon, with its loads, or a running gear: that one comes before the wagons that stand on it, or with them. The
models go to `content-packs/vehicles/NAME/`. SCALE divides the size of the textures, for a quick look.
"""

import argparse
import json
import shutil
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROJECT = HERE.parents[2]
BLENDER = Path("C:/Program Files/Blender Foundation/Blender 5.3/blender.exe")
WORK = PROJECT / "build/freight_wagons"
PACKS = PROJECT / "content-packs/vehicles"
sys.path.insert(0, str(PROJECT / "assets/cad/shared"))
# What shares one texture: its side in pixels, and how far in metres the sculpted model stands from the one of the game.
UNITS = {
    "running_gear": (2048, 0.016),
    "heavy_running_gear": (2048, 0.016),
    "zacns_wagon": (4096, 0.016),
    "zags_wagon": (4096, 0.03),
    "faccns_wagon": (4096, 0.016),
    "faccns_load": (2048, 0.05),
    "tagnpps_wagon": (4096, 0.016),
    "tagnpps_load": (1024, 0.03),
    "sgnss_wagon": (2048, 0.016),
    "sgnss_load": (4096, 0.045),
    "shimmns_wagon": (2048, 0.03),
    "shimmns_load": (1024, 0.016),
    "snps_wagon": (2048, 0.016),
    "snps_load": (2048, 0.03),
    "eaos_wagon": (4096, 0.016),
    "eaos_load": (2048, 0.08),
    "samms_wagon": (2048, 0.016),
    "samms_load": (4096, 0.02),
}


def wagon(pivot_distance, load=None, loads=(), body=None, gear="running_gear", wheelbase=1.8):
    """`loads` gives the nodes of vehicle.ron: {node: [(piece of the load, place in millimetres, turn in degrees)]}."""
    return {"half_distance": pivot_distance / 2, "load": load, "loads": dict(loads), "body": body, "gear": gear, "wheelbase": wheelbase}


CONTAINERS = {
    "load_containers": [("container_40", (0, -3080, 1160), 0), ("container_20", (0, 6140, 1160), 180)],
    "load_fruit": [("reefer_40", (0, -3080, 1160), 0), ("reefer_20", (0, 6140, 1160), 180)],
}
# Three stacks of logs, each layer in the hollows of the one below.
LOGS = [
    (f"log_{'abc'[(layer + index + stack) % 3]}", (round(x), stack * 6250 - 6250 + 60 * ((index * 7 + layer * 3) % 5 - 2), z), 180 * ((index + layer) % 2))
    for stack in range(3)
    for layer, (z, places) in enumerate(((1610, (-1020, -340, 340, 1020)), (2145, (-690, 0, 690)), (2680, (-1020, -345, 340, 1010))))
    for index, x in enumerate(places)
]
WAGONS = {
    "zacns_wagon": wagon(11.46),
    "zags_wagon": wagon(12.0),
    "faccns_wagon": wagon(6.78, "faccns_load", {"load_ballast": [("ballast", (0, 0, 0), 0)]}),
    "tagnpps_wagon": wagon(10.0, "tagnpps_load", {"load_wheat": [("wheat", (0, 0, 0), 0)]}),
    "sgnss_wagon": wagon(14.06, "sgnss_load", CONTAINERS),
    "shimmns_wagon": wagon(7.0, "shimmns_load", {"load_coils": [("coil", (0, y, 2092), turn) for y, turn in ((0, 0), (2115, 180), (4230, 0))]}),
    "snps_wagon": wagon(15.8, "snps_load", {"load_logs": LOGS}),
    "eaos_wagon": wagon(9.0, "eaos_load", {"load_scrap": [("scrap", (0, 0, 0), 0)], "load_coal": [("coal", (0, 0, 0), 0)]}),
    "samms_wagon": wagon(8.4, "samms_load", {"load_leclerc": [("leclerc", (0, 0, 1330), 0)]}, gear="heavy_running_gear", wheelbase=3.4),
    "samms_vab_wagon": wagon(8.4, "samms_load", {"load_vab": [("vab", (0, -3500, 1330), 0), ("vab", (0, 3500, 1330), 0)]}, body="samms_wagon", gear="heavy_running_gear", wheelbase=3.4),
}
# Of the surface of a node, for its texture. The farthest level is a few pixels high.
LARGEST_STRETCH = {"": 0.03, "_LOD1": 0.1, "_LOD2": 0.35}
# Units made side by side. The others wait: the graphics card paints them all.
AT_ONCE = 4
POOL = ThreadPoolExecutor(AT_ONCE)


def run(*command):
    """Prints what a command said only when it fails."""
    result = subprocess.run([str(part) for part in command], cwd=PROJECT, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if result.returncode or "Traceback" in result.stderr:
        sys.exit(f"{command[0]} failed:\n{result.stdout[-3000:]}\n{result.stderr[-3000:]}")
    return result.stdout


def blender(script, *arguments):
    return run(BLENDER, "--background", "--factory-startup", "--python-exit-code", 1, "--python", script, "--", *arguments)


def nodes_of(raw):
    data = raw.read_bytes()
    nodes = json.loads(data[20 : 20 + struct.unpack_from("<I", data, 12)[0]])["nodes"]
    return [node["name"].removesuffix("/origin") for node in nodes if node["name"].endswith("/origin")]


def shapes(name):
    """A unit with its texture coordinates, and its plain finishes."""
    folder, raw = WORK / name, PROJECT / f"build/cad/{name}.glb"
    folder.mkdir(parents=True, exist_ok=True)
    cad = shutil.which("cad.cmd") or shutil.which("cad") or Path.home() / ".local/bin/cad.cmd"
    sculpted = POOL.submit(run, cad, "run", HERE / "wagons.py", name, "--sculpted")
    run(cad, "run", HERE / "wagons.py", name)
    blender(PROJECT / "assets/blender/optimize.py", "--input", raw, "--output", folder / "optimized.glb", "--expect", *nodes_of(raw))
    blender(HERE / "assemble.py", "unit", folder / "optimized.glb", UNITS[name][0], folder / "unit.glb")
    sculpted.result()
    from painting_tools import stretched_share

    for node, share in stretched_share(folder / "unit.glb").items():
        level = next((level for level in ("_LOD1", "_LOD2") if node.endswith(level)), "")
        if share > LARGEST_STRETCH[level]:
            sys.exit(f"{name}: the texture is stretched on {share:.1%} of {node}")


def units_of(name):
    return [name] if name not in WAGONS else [unit for unit in (WAGONS[name]["body"] or name, WAGONS[name]["load"]) if unit]


def assemble(name):
    """The model of the game: the body, its loads, and the running gear that stands under it."""
    settings, model = WAGONS[name], PACKS / name / "model.glb"
    model.parent.mkdir(parents=True, exist_ok=True)
    (WORK / name).mkdir(parents=True, exist_ok=True)
    body, gear, load = settings["body"] or name, settings["gear"], settings["load"]
    units = [str(WORK / unit / "unit.glb") for unit in (body, gear, load) if unit]
    plan = WORK / name / "wagon.json"
    plan.write_text(json.dumps(settings | {"units": units, "materials": [f"{unit or gear}_painted" for unit in (body, gear, load)]}), encoding="utf-8")
    report = blender(HERE / "assemble.py", "wagon", plan, model)
    print(name, *(line for line in report.splitlines() if line.startswith("node triangles")), sep="\n  ")


def install(name):
    """The textures beside the model."""
    for unit in (*units_of(name), WAGONS[name]["gear"]):
        painted = f"{unit}_painted.painted"
        shutil.copy(WORK / unit / painted, PACKS / name / painted)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("names", nargs="+", choices=sorted({*UNITS, *WAGONS}))
    parser.add_argument("--scale", type=int, default=1)
    parser.add_argument("--only-shapes", action="store_true")
    parser.add_argument("--only-paint", action="store_true")
    options = parser.parse_args()
    units = list(dict.fromkeys(unit for name in options.names for unit in units_of(name)))
    wagons = [name for name in options.names if name in WAGONS]
    with ThreadPoolExecutor(AT_ONCE) as steps:
        if not options.only_paint:
            list(steps.map(shapes, units))
            list(steps.map(assemble, wagons))
        if options.only_shapes:
            return
        from painting import paint

        list(steps.map(lambda unit: paint(unit, options.scale), units))
    for name in wagons:
        install(name)


if __name__ == "__main__":
    main()
