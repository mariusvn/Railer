"""Checks a cab.ron against its model and the names of the engine, without the game.

python assets/cad/shared/check_desk.py VEHICLE [CAB.ron]

Every node must exist in cab.glb, a lit part needs a finish that gives light, and every declared name must be in names.rs.
"""

import json
import re
import struct
import sys
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[3]
# Parts of the engine that are a lamp, besides the values that are flags.
LAMPS = re.compile(r"Lamp$")
FLAGS = re.compile(r"_lamp|_lamp_\d|active$|raised$|running$|weakened$|applied$|in_circuit$|coupling$|traction_cut")


def main(vehicle, cab=None):
    folder = PROJECT / "content-packs/vehicles" / vehicle
    text = Path(cab or folder / "cab.ron").read_text(encoding="utf-8")
    data = (folder / "cab.glb").read_bytes()
    model = json.loads(data[20 : 20 + struct.unpack("<I", data[12:16])[0]])
    nodes = {node["name"]: node for node in model["nodes"]}
    names = set(re.findall(r'"([a-z_0-9]+)"', (PROJECT / "crates/railer-train/src/names.rs").read_text(encoding="utf-8")))
    faults, seen = [], set()
    for node, represents in re.findall(r'\(node: "([^"]+)", .*?represents: (.+?)(?:, value_range: \([^)]*\))?\),\n', text):
        if node in seen:
            faults.append(f"{node}: twice")
        seen.add(node)
        if node not in nodes:
            faults.append(f"{node}: not in cab.glb")
            continue
        declared = re.match(r'(ControlAt|Control|Value)\((?:name: )?"([^"]+)"', represents)
        if declared and declared[2] not in names:
            faults.append(f"{node}: {declared[2]} is not in names.rs")
        if LAMPS.search(represents) or (declared and declared[1] == "Value" and FLAGS.search(declared[2])):
            finishes = [model["materials"][part["material"]] for part in model["meshes"][nodes[node]["mesh"]]["primitives"]]
            if not any(any(finish.get("emissiveFactor", ())) for finish in finishes):
                faults.append(f"{node}: {', '.join(finish['name'] for finish in finishes)} gives no light")
    print(f"{vehicle}: {len(seen)} parts, {len(faults)} faults", *faults, sep="\n  ")
    return not faults


if __name__ == "__main__":
    sys.exit(0 if main(*sys.argv[1:]) else 1)
