"""Paints the weather on a structure with TextureCraft.

python assets/cad/structure_paint/paint_structure.py NAME PIXELS FOLDER OUTPUT GROUND

Reads what unwrap_structure.py wrote in FOLDER and writes `OUTPUT/NAME.painted`. GROUND is the height, in the model,
of the ground that splashes the feet of the walls. Needs TextureCraft, NumPy, Pillow and the NVIDIA Texture Tools.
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
sys.path.insert(0, str(HERE.parent / "z27500" / "texturecraft"))
from train_maps import filled, fractal, rasterized, save_grey  # noqa: E402

TEXTURECRAFT = Path(os.environ.get("TEXTURECRAFT", "C:/Program Files/TextureCraft/texturecraft-cli.exe"))
THREADS = "5"
# Mouldings go a little into their wall: the buried part of their thin sides is black, and spreads to the part one sees.
LEAST_OCCLUSION = 0.45
MASKS = ("runs", "splash", "clouds", "ledges")


def draw_masks(name, pixels, folder, ground):
    """Plain finishes, and where water runs, splashes and leaves dirt. Places are (along, away, height)."""
    description = json.loads((folder / f"{name}.json").read_text())
    triangles = description["triangles"]
    number, place = rasterized(triangles, pixels)
    known = number >= 0
    looks = [description["finishes"][material] for _, material, _, _ in triangles]
    colours = np.array([look[0] for look in looks], dtype=np.uint8)
    roughness = np.array([round(look[1] * 255) for look in looks], dtype=np.uint8)
    Image.fromarray(filled(colours[number] * known[..., None], known.copy())).save(folder / f"{name}_color.png")
    Image.fromarray(filled(roughness[number] * known, known.copy())).save(folder / f"{name}_roughness.png")
    edges = np.array([corners for _, _, corners, _ in triangles], dtype=np.float32)
    normals = np.cross(edges[:, 1] - edges[:, 0], edges[:, 2] - edges[:, 0])
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)
    upwards = normals[number][..., 2]
    upright = np.clip((0.5 - np.abs(upwards)) / 0.3, 0, 1)
    height = place[..., 2] - ground
    clouds = fractal(place, 2.4, 5)
    stretched = place * np.array([1, 1, 0.06], dtype=np.float32)
    runs = np.clip((fractal(stretched, 0.35, 11) - 0.5) * 4, 0, 1)
    save_grey(folder / f"{name}_runs.png", runs * upright * np.clip(clouds * 1.6 - 0.3, 0, 1), known)
    save_grey(folder / f"{name}_splash.png", np.exp(-np.clip(height, 0, None) / 0.45) * (0.35 + 0.9 * fractal(place, 0.5, 23)) * upright, known)
    save_grey(folder / f"{name}_clouds.png", (clouds - 0.5) * 2.2 + 0.5, known)
    save_grey(folder / f"{name}_ledges.png", np.clip((upwards - 0.3) / 0.4, 0, 1) * (0.5 + 0.5 * fractal(place, 0.6, 31)), known)


def recipe(name):
    """The layers, from the bottom."""
    mask = lambda suffix: {"id": "mask.add.bitmap", "params": {"image": f"{name}_{suffix}.png"}}
    fill = lambda label, color, roughness, opacity: [
        {"id": "layer.add.fill", "params": {"name": label, "color": color, "roughness": roughness, "metallic": 0.0}},
        {"id": "layer.blend", "params": {"channel": "all", "opacity": opacity}},
    ]
    generator = lambda kind, level, contrast, grunge: [
        {"id": "mask.add.black", "params": {}},
        {"id": "effect.add.generator", "params": {"generator": kind, "wearLevel": level, "wearContrast": contrast, "grungeAmount": grunge, "grungeScale": 2, "triplanar": True}},
    ]
    return [
        {"id": "textureSet.settings", "params": {"normalMixing": "replace"}},
        *({"id": "resource.import", "params": {"path": f"{name}_{suffix}.png"}} for suffix in ("color", "roughness", *MASKS)),
        {"id": "layer.add.fill", "params": {"name": "Plain finishes", "metallic": 0.0}},
        {"id": "layer.fill.set", "params": {"channel": "baseColor", "image": f"{name}_color.png"}},
        {"id": "layer.fill.set", "params": {"channel": "roughness", "image": f"{name}_roughness.png"}},
        *fill("Older parts", "#A89D8A", 0.92, 0.2), mask("clouds"),
        *fill("Dirt in the corners", "#4A4337", 0.95, 0.5), *generator("dirt", 0.4, 0.35, 0.5),
        *fill("Runs of dirty water", "#5D564A", 0.92, 0.36), mask("runs"),
        *fill("Dust and soot on the ledges", "#5A5449", 0.96, 0.55), mask("ledges"),
        *fill("Splashes at the foot", "#625A4C", 0.95, 0.5), mask("splash"),
        *fill("Worn edges", "#E9E2D2", 0.8, 0.3), *generator("edgeWear", 0.12, 0.5, 0.4),
    ]  # fmt: skip


def lightened(path, folder, name):
    """The packed map with its occlusion, in red, brought between LEAST_OCCLUSION and 1."""
    image = np.array(Image.open(path).convert("RGB"))
    image[..., 0] = np.round(255 * LEAST_OCCLUSION + image[..., 0] * (1 - LEAST_OCCLUSION))
    result = folder / f"{name}_orm.png"
    Image.fromarray(image).save(result)
    return result


def paint(name, pixels, folder, output, ground):
    draw_masks(name, pixels, folder, ground)
    project = f"{name}.tcraft"
    (folder / project).unlink(missing_ok=True)
    (folder / f"{name}_steps.json").write_text(json.dumps({"open": project, "steps": recipe(name), "save": project}, indent=1))
    settings = json.dumps({"ao": {"maxDistance": 0.8, "rays": 128}, "curvatureMethod": "mesh", "maxFrontal": 0.002, "maxRear": 0.004})
    commands = [
        ["new", f"{name}.glb", project, "--resolution", str(pixels)],
        ["run", project, "bake.settings", settings, "-o", project, "--in-place"],
        ["bake", project, "--in-place", "--resolution", str(min(pixels, 2048)), "--maps", "worldNormal,id,ambientOcclusion,curvature,position,thickness", "--threads", THREADS],
        ["batch", f"{name}_steps.json", "--in-place"],
        ["export", project, f"{name}_maps", "--preset", "glTF PBR Metal Roughness"],
    ]
    # Anything else than Vulkan hangs: storytold/texturecraft issue 1287.
    environment = {**os.environ, "WGPU_BACKEND": "vulkan"}
    for command in commands:
        done = subprocess.run([str(TEXTURECRAFT), *command], cwd=folder, env=environment, capture_output=True, text=True, encoding="utf-8", timeout=600)
        print(f"texturecraft {command[0]}: {done.returncode}", flush=True)
        if done.returncode:
            raise SystemExit(f"{done.stdout[-800:]}\n{done.stderr[-1500:]}")
    maps = {key: next((folder / f"{name}_maps").glob(f"*{pattern}*.png")) for key, pattern in (("--color", "aseColor"), ("--normal", "ormal"), ("--orm", "oughness"))}
    maps["--orm"] = lightened(maps["--orm"], folder, name)
    arguments = [part for key, path in maps.items() for part in (key, str(path))]
    subprocess.run([sys.executable, str(ROOT / "assets/materials/pack_painted.py"), *arguments, "--output", str(output / f"{name}.painted")], check=True)


if __name__ == "__main__":
    name, pixels, folder, output, ground = sys.argv[1:]
    paint(name, int(pixels), Path(folder).resolve(), Path(output).resolve(), float(ground))
