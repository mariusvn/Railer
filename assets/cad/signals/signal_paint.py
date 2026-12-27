"""Paints the weather on the sheets of a target with TextureCraft.

`paint(name, pixels, folder, output)` reads what signal_unwrap.py wrote in `folder` and writes
`<output>/<name>_painted.painted`. Needs TextureCraft, NumPy, Pillow and the NVIDIA Texture Tools.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE), str(HERE.parent / "z27500" / "texturecraft")]
from signal_shapes import APPEARANCES  # noqa: E402
from train_maps import filled, fractal, rasterized, save_grey  # noqa: E402

TEXTURECRAFT = Path(os.environ.get("TEXTURECRAFT", "C:/Program Files/TextureCraft/texturecraft-cli.exe"))
THREADS = "5"


def draw_masks(name, pixels, folder, lamps):
    """Plain finishes, and where rain, dust and sun reach. Places are (x, away from the driver, height)."""
    triangles = json.loads((folder / f"{name}.json").read_text())
    number, place = rasterized(triangles, pixels)
    known = number >= 0
    looks = [APPEARANCES[material] for _, material, _, _ in triangles]
    colours = np.array([[int(look[0][k : k + 2], 16) for k in (1, 3, 5)] for look in looks], dtype=np.uint8)
    roughness = np.array([round(look[2] * 255) for look in looks], dtype=np.uint8)
    Image.fromarray(filled(colours[number] * known[..., None], known.copy())).save(folder / f"{name}_color.png")
    Image.fromarray(filled(roughness[number] * known, known.copy())).save(folder / f"{name}_roughness.png")

    edges = np.array([corners for _, _, corners, _ in triangles], dtype=np.float32)
    normals = np.cross(edges[:, 1] - edges[:, 0], edges[:, 2] - edges[:, 0])
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)
    upwards, forwards = normals[number][..., 2], -normals[number][..., 1]
    x, height = place[..., 0], place[..., 2]
    clouds = fractal(place, 0.22, 5)
    # Water leaves the foot of each hood and runs down the plate.
    stretched = place * np.array([1, 1, 0.05], dtype=np.float32)
    runs = np.clip((fractal(stretched, 0.03, 11) - 0.46) * 5, 0, 1)
    below = np.zeros_like(height)
    for lamp_x, lamp_height in lamps:
        drop = lamp_height - 0.09 - height
        across = np.abs(np.abs(x - lamp_x) - 0.115)
        below = np.maximum(below, np.exp(-((across / 0.022) ** 2)) * np.clip(1 - drop / 0.45, 0, 1) * (drop > 0))
    front = np.clip((forwards - 0.6) / 0.3, 0, 1)
    save_grey(folder / f"{name}_runs.png", runs * (0.25 + 0.3 * clouds + 0.75 * below) * front, known)
    ledges = np.clip((upwards - 0.3) / 0.5, 0, 1)
    save_grey(folder / f"{name}_dust.png", ledges * (0.4 + 0.6 * clouds) + 0.25 * np.clip((clouds - 0.55) * 4, 0, 1), known)
    save_grey(folder / f"{name}_faded.png", np.clip((clouds - 0.3) * 1.6, 0, 1) * (0.35 + 0.65 * np.maximum(front, ledges)), known)


def recipe(name):
    mask = lambda suffix: {"id": "mask.add.bitmap", "params": {"image": f"{name}_{suffix}.png"}}
    fill = lambda label, color, roughness, opacity: [
        {"id": "layer.add.fill", "params": {"name": label, "color": color, "roughness": roughness, "metallic": 0.0}},
        {"id": "layer.blend", "params": {"channel": "all", "opacity": opacity}},
    ]
    generator = lambda kind, level, contrast, grunge: [
        {"id": "mask.add.black", "params": {}},
        {"id": "effect.add.generator", "params": {"generator": kind, "wearLevel": level, "wearContrast": contrast, "grungeAmount": grunge, "grungeScale": 3, "triplanar": True}},
    ]
    return [
        {"id": "textureSet.settings", "params": {"normalMixing": "replace"}},
        *({"id": "resource.import", "params": {"path": f"{name}_{suffix}.png"}} for suffix in ("color", "roughness", "runs", "dust", "faded")),
        {"id": "layer.add.fill", "params": {"name": "Plain finishes", "metallic": 0.0}},
        {"id": "layer.fill.set", "params": {"channel": "baseColor", "image": f"{name}_color.png"}},
        {"id": "layer.fill.set", "params": {"channel": "roughness", "image": f"{name}_roughness.png"}},
        *fill("Paint faded by the sun", "#454C4A", 0.72, 0.22), mask("faded"),
        *fill("Dirt in the corners", "#2E2A24", 0.85, 0.55), *generator("dirt", 0.42, 0.3, 0.6),
        *fill("Runs of dirty water", "#6F6B61", 0.8, 0.24), mask("runs"),
        *fill("Dust", "#7A7264", 0.92, 0.2), mask("dust"),
        *fill("Worn edges", "#7E8280", 0.55, 0.4), *generator("edgeWear", 0.1, 0.6, 0.2),
    ]  # fmt: skip


def paint(name, pixels, folder, output, lamps):
    draw_masks(name, pixels, folder, lamps)
    project = f"{name}.tcraft"
    (folder / project).unlink(missing_ok=True)
    (folder / f"{name}_steps.json").write_text(json.dumps({"open": project, "steps": recipe(name), "save": project}, indent=1))
    settings = json.dumps({"ao": {"maxDistance": 0.12, "rays": 256}, "curvatureMethod": "mesh", "maxFrontal": 0.0005, "maxRear": 0.001})
    commands = [
        ["new", f"{name}.glb", project, "--resolution", str(pixels)],
        ["run", project, "bake.settings", settings, "-o", project, "--in-place"],
        ["bake", project, "--in-place", "--resolution", str(pixels), "--maps", "worldNormal,id,ambientOcclusion,curvature,position,thickness", "--threads", THREADS],
        ["batch", f"{name}_steps.json", "--in-place"],
        ["export", project, f"{name}_maps", "--preset", "glTF PBR Metal Roughness"],
    ]
    # Anything else than Vulkan hangs: storytold/texturecraft issue 1287.
    environment = {**os.environ, "WGPU_BACKEND": "vulkan"}
    for command in commands:
        done = subprocess.run([str(TEXTURECRAFT), *command], cwd=folder, env=environment, capture_output=True, text=True, encoding="utf-8", timeout=300)
        if done.returncode:
            raise SystemExit(f"texturecraft {command[0]} failed for {name}:\n{done.stdout[-800:]}\n{done.stderr[-1500:]}")
    maps = {key: next((folder / f"{name}_maps").glob(f"*{pattern}*.png")) for key, pattern in (("--color", "aseColor"), ("--normal", "ormal"), ("--orm", "oughness"))}
    arguments = [part for key, path in maps.items() for part in (key, str(path))]
    subprocess.run([sys.executable, str(ROOT / "assets/materials/pack_painted.py"), *arguments, "--output", str(output / f"{name}_painted.painted")], check=True)
