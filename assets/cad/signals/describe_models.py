"""Writes in models.json what the renderer has to know of the supports, the signs and the track parts.

python assets/cad/signals/describe_models.py build/signals

Run it after building them: it reads the triangles in their files. It keeps the heads and the keys as they are.
"""

import json
import struct
import sys
from pathlib import Path

FOLDER = Path(__file__).resolve().parent
sys.path[:0] = [str(FOLDER), str(FOLDER.parent / "sete_station")]
import signal_signs  # noqa: E402
import signal_supports  # noqa: E402
import signal_track_parts  # noqa: E402

MANIFEST = FOLDER / "models.json"
TEXT_NODES = ("plate_text", "sign_text")


def in_game(point):
    x, b, h = (round(float(value), 4) for value in point)
    return [x, h, b]


def box_of(structures):
    points = [point for structure in structures for solids in structure.solids.values() for solid in solids for point in solid.points()]
    return {"minimum": in_game(map(min, *points)), "maximum": in_game(map(max, *points))}


def triangles_of(path):
    """By name of node."""
    data = path.read_bytes()
    gltf = json.loads(data[20 : 20 + struct.unpack_from("<I", data, 12)[0]])
    count = lambda node: sum(gltf["accessors"][part["indices"]]["count"] // 3 for part in gltf["meshes"][node["mesh"]]["primitives"])
    return {node["name"]: count(node) for node in gltf["nodes"] if "mesh" in node}


def describe(entry, name, make, build):
    structure = make(0)
    nodes = [structure, *structure.children]
    entry["bounding_box"] = box_of(nodes)
    counts = triangles_of(build / entry["file"])
    names = [node.label for node in nodes]
    assert all(name + suffix in counts for name in names for suffix in ("", "_LOD1", "_LOD2")), f"{name}: build it again"
    entry["nodes"] = names
    entry["triangles"] = [sum(counts[name + suffix] for name in names) for suffix in ("", "_LOD1", "_LOD2")]
    written = next((node for node in structure.children if node.label in TEXT_NODES), None)
    if "text" in entry:
        entry["text"] = None
    if written:
        area = box_of([written])
        front = area["maximum"][2]
        entry["text"] = {"node": written.label, "minimum": [*area["minimum"][:2], front], "maximum": area["maximum"]}


def main():
    build = Path(sys.argv[1])
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    models = manifest["models"]
    for script in (signal_supports, signal_signs, signal_track_parts):
        for name, make in script.MODELS.items():
            new = {"file": f"structures/signals/{name}.glb", "use": "sign", "attachments": {"back": [0, 0, 0]}, "text": None, "signs": ["Plate"]}
            entry = models.setdefault(name, new)
            if name in signal_signs.WRITES:
                entry["writes"] = signal_signs.WRITES[name]
            if name in signal_supports.ATTACHMENTS:
                entry["attachments"] = {key: in_game(place) for key, place in signal_supports.ATTACHMENTS[name].items()}
            describe(entry, name, make, build)
    MANIFEST.write_text(json.dumps(manifest, indent=1, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")


main()
