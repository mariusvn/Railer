"""Paints a repeating texture of old concrete or masonry with TextureCraft, for large plain surfaces.

python assets/cad/structure_paint/paint_tile.py NAME PIXELS FOLDER OUTPUT

NAME is one of TILES. Used with the coordinates of `unwrap_structure.py ... tile=METRES`. Every mask repeats without
a seam. Writes `OUTPUT/NAME.painted`. Needs what paint_structure.py needs.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

from paint_structure import ROOT, TEXTURECRAFT

# Colour of the clean surface, share of each kind of dirt, and joints of the formwork in a tile (across, up).
TILES = {
    "station_concrete_painted": ("#A6A197", {"clouds": 0.35, "damp": 0.3, "runs": 0.45, "lime": 0.3}, (3, 3)),
    "soffit_concrete_painted": ("#9B9486", {"clouds": 0.45, "damp": 0.55, "runs": 0.3, "lime": 0.45}, (6, 2)),
    "bridge_concrete_painted": ("#B1AA9C", {"clouds": 0.35, "damp": 0.35, "runs": 0.6, "lime": 0.2}, (3, 3)),
    "bridge_masonry_painted": ("#A39478", {"clouds": 0.5, "damp": 0.4, "runs": 0.5, "lime": 0.25}, (0, 0)),
    "tunnel_lining_painted": ("#4A453E", {"clouds": 0.5, "damp": 0.65, "runs": 0.6, "lime": 0.35}, (0, 0)),
    "shed_ceiling_painted": ("#8E8A80", {"clouds": 0.3, "damp": 0.3, "runs": 0.55, "lime": 0.0}, (6, 0)),
    "shed_ceiling_brown_painted": ("#6B584A", {"clouds": 0.35, "damp": 0.35, "runs": 0.5, "lime": 0.05}, (6, 0)),
}
COLOURS = {"clouds": "#8D8676", "damp": "#4B473F", "runs": "#49443B", "lime": "#CFCBC0", "joints": "#4B473F"}


def spots(side, across, up, seed):
    """Smooth noise that repeats, from 0 to 1, with this many spots across and up."""
    noise = np.fft.rfft2(np.random.default_rng(seed).standard_normal((side, side)))
    rows, columns = np.fft.fftfreq(side)[:, None] * side, np.fft.rfftfreq(side)[None] * side
    distance = np.sqrt((columns / across) ** 2 + (rows / up) ** 2)
    values = np.fft.irfft2(noise * np.exp(-(distance**2) / 2) + 0.3 * noise * np.exp(-((distance / 4) ** 2) / 2), s=(side, side))
    return np.argsort(np.argsort(values, axis=None), axis=None).reshape(side, side) / side**2


def draw(name, side, folder):
    _, _, (across, up) = TILES[name]
    save = lambda suffix, values: Image.fromarray((np.clip(values, 0, 1) * 255).astype(np.uint8)).save(folder / f"{name}_{suffix}.png")
    clouds = spots(side, 5, 5, 1)
    save("clouds", clouds)
    save("damp", (spots(side, 4, 3, 2) - 0.72) * 5 * (0.6 + 0.4 * spots(side, 40, 40, 3)))
    save("runs", (spots(side, 34, 1.5, 4) - 0.7) * 2.6 * np.clip(clouds * 1.8 - 0.5, 0, 1))
    save("lime", (spots(side, 30, 4, 5) - 0.9) * 8 * (spots(side, 5, 4, 6) > 0.45))
    height = 0.5 + 0.12 * (spots(side, 24, 24, 7) - 0.5)
    joints = np.zeros((side, side))
    for count, axis in ((across, 1), (up, 0)):
        for index in range(count):
            line = round((index + 0.5) * side / count)
            slot = [slice(None), slice(None)]
            slot[axis] = slice(line, line + max(1, side // 512))
            height[tuple(slot)] -= 0.3
            joints[tuple(slot)] = 1
    save("height", height)
    save("joints", joints)


def recipe(name):
    colour, shares, _ = TILES[name]
    steps = [
        {"id": "textureSet.settings", "params": {"heightStrength": 0.06}},
        *({"id": "resource.import", "params": {"path": f"{name}_{suffix}.png"}} for suffix in (*shares, "joints", "height")),
        {"id": "layer.add.fill", "params": {"name": "Clean surface", "color": colour, "roughness": 0.88, "metallic": 0.0}},
        {"id": "layer.fill.set", "params": {"channel": "height", "image": f"{name}_height.png"}},
    ]
    for label, share in (*shares.items(), ("joints", 0.35)):
        steps += [
            {"id": "layer.add.fill", "params": {"name": label, "color": COLOURS[label], "roughness": 0.7 if label == "damp" else 0.93, "metallic": 0.0}},
            {"id": "layer.blend", "params": {"channel": "all", "opacity": share}},
            {"id": "mask.add.bitmap", "params": {"image": f"{name}_{label}.png"}},
        ]
    return steps


def main():
    name, pixels, folder, output = sys.argv[1], int(sys.argv[2]), Path(sys.argv[3]).resolve(), Path(sys.argv[4]).resolve()
    draw(name, pixels, folder)
    (folder / f"{name}.obj").write_text("o tile\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nvn 0 0 1\nf 1/1/1 2/2/1 3/3/1 4/4/1\n")
    project = f"{name}.tcraft"
    (folder / project).unlink(missing_ok=True)
    (folder / f"{name}_steps.json").write_text(json.dumps({"open": project, "steps": recipe(name), "save": project}, indent=1))
    # Anything else than Vulkan hangs: storytold/texturecraft issue 1287.
    environment = {**os.environ, "WGPU_BACKEND": "vulkan"}
    for command in (
        ["new", f"{name}.obj", project, "--resolution", str(pixels)],
        ["batch", f"{name}_steps.json", "--in-place"],
        ["export", project, f"{name}_maps", "--preset", "glTF PBR Metal Roughness"],
    ):
        done = subprocess.run([str(TEXTURECRAFT), *command], cwd=folder, env=environment, capture_output=True, text=True, encoding="utf-8", timeout=300)
        if done.returncode:
            raise SystemExit(f"texturecraft {command[0]} failed:\n{done.stdout[-800:]}\n{done.stderr[-1500:]}")
    maps = {key: next((folder / f"{name}_maps").glob(f"*{pattern}*.png")) for key, pattern in (("--color", "aseColor"), ("--normal", "ormal"), ("--orm", "oughness"))}
    arguments = [part for key, path in maps.items() for part in (key, str(path))]
    subprocess.run([sys.executable, str(ROOT / "assets/materials/pack_painted.py"), *arguments, "--output", str(output / f"{name}.painted")], check=True)


main()
