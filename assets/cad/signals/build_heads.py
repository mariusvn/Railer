"""Builds every target: model, painted sheets, and its entry in models.json.

python assets/cad/signals/build_heads.py [NAME ...]

Writes in build/signals/structures/signals/. `--plain` leaves the paint, for a quick look at the shapes.
"""

import json
import os
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
import signal_heads  # noqa: E402
import signal_paint  # noqa: E402

BLENDER = os.environ.get("BLENDER", "C:/Program Files/Blender Foundation/Blender 5.3/blender.exe")
OUTPUT = ROOT / "build/signals/structures/signals"
PAINTING = ROOT / "build/signals/painting"
MOST_TRIANGLES = 16_000
PIXELS = 1024
# Which target the game takes: (kind of signal, reduced speeds it can show, None for a signal that shows none).
SIGNALS = {
    "head_a": [("Block", None)],
    "head_violet": [("Shunting", None)],
    "head_c": [("ProtectedStop", None)],
    "head_f": [],
    "head_h": [("Block", 30), ("Block", 60), ("ProtectedStop", 30), ("ProtectedStop", 60)],
    "head_dwarf": [("Shunting", None)],
}


def blender(script, *arguments):
    command = [BLENDER, "--background", "--factory-startup", "--gpu-backend", "vulkan", "--python-exit-code", "1", "--python", str(ROOT / script), "--", *map(str, arguments)]
    done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if done.returncode:
        raise SystemExit(f"{script} failed:\n{done.stdout[-3000:]}\n{done.stderr[-3000:]}")


def lamps_of(name):
    """Middle of the glass (x, y, z) and radius of each lamp, in the axes of the model."""
    if name == "head_dwarf":
        return {lamp: ((x, h, signal_heads.DWARF_FACE + 0.012), signal_heads.DWARF_RADIUS) for lamp, (x, h) in signal_heads.DWARF_LAMPS.items()}
    _, places, _, has_eyelet = signal_heads.HEADS[name]
    lamps = {lamp: ((x, h, signal_heads.LENS_FRONT), signal_heads.LENS_RADIUS) for lamp, (x, h) in places.items()}
    if has_eyelet:
        x, h = signal_heads.EYELET
        lamps["eyelet"] = ((x, h, signal_heads.LENS_FRONT), signal_heads.EYELET_RADIUS)
    return lamps


def measured(path, name):
    """Box, nodes and triangles per level of detail of a finished model."""
    data = path.read_bytes()
    gltf = json.loads(data[20 : 20 + struct.unpack_from("<I", data, 12)[0]])
    parents = {child: index for index, node in enumerate(gltf["nodes"]) for child in node.get("children", [])}

    def place(index):
        moves = []
        while index is not None:
            moves.append(gltf["nodes"][index].get("translation", (0, 0, 0)))
            index = parents.get(index)
        return [sum(move[axis] for move in moves) for axis in range(3)]

    low, high, triangles, nodes = [9e9] * 3, [-9e9] * 3, [0, 0, 0], []
    for index, node in enumerate(gltf["nodes"]):
        level = int(node["name"][-1]) if "_LOD" in node["name"] else 0
        if not level:
            nodes.append(node["name"])
        for primitive in gltf["meshes"][node["mesh"]]["primitives"]:
            triangles[level] += gltf["accessors"][primitive["indices"]]["count"] // 3
            box = gltf["accessors"][primitive["attributes"]["POSITION"]]
            if not level:
                offset = place(index)
                low = [min(a, b + c) for a, b, c in zip(low, box["min"], offset)]
                high = [max(a, b + c) for a, b, c in zip(high, box["max"], offset)]
    nodes.sort(key=lambda node: (node != name, node))
    return {"minimum": rounded(low), "maximum": rounded(high)}, nodes, triangles


def rounded(values):
    return [round(value, 3) + 0.0 for value in values]


def write_entry(name):
    path = HERE / "models.json"
    manifest = json.loads(path.read_text(encoding="utf-8"))
    box, nodes, triangles = measured(OUTPUT / f"{name}.glb", name)
    manifest["models"][name].update(
        signals=[{"kind": kind, "shows_reduced_speed": speed} for kind, speed in SIGNALS[name]],
        lamps={lamp: {"center": rounded(centre), "radius": radius} for lamp, (centre, radius) in lamps_of(name).items()},
        attachments={"fixing": [0, 0, 0]}, bounding_box=box, nodes=nodes, triangles=triangles,
    )  # fmt: skip
    path.write_text(json.dumps(manifest, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")


def main():
    names = [name for name in sys.argv[1:] if not name.startswith("--")] or list(SIGNALS)
    PAINTING.mkdir(parents=True, exist_ok=True)
    for name in names:
        model = OUTPUT / f"{name}.glb"
        lamps = lamps_of(name)
        blender("assets/blender/optimize_building.py", "--script", HERE / "signal_heads.py", "--model", name, "--output", model,
                "--max-triangles", MOST_TRIANGLES, "--expect", name, *(f"lamp_{lamp}" for lamp in lamps))  # fmt: skip
        if "--plain" not in sys.argv:
            blender("assets/cad/signals/signal_unwrap.py", model, name, PIXELS, PAINTING)
            hoods = [(centre[0], centre[1]) for lamp, (centre, _) in lamps.items() if lamp != "eyelet" and name != "head_dwarf"]
            signal_paint.paint(name, PIXELS, PAINTING, OUTPUT, hoods)
        write_entry(name)
        print(name, "done", flush=True)


if __name__ == "__main__":
    main()
