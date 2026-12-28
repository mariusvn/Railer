"""Paints the sheets of weathered walls with TextureCraft, for the materials that weathered_sides.py puts on models.

    python assets/cad/weathering/paint_sheets.py [SHEET ...]

Writes `<sheet>_painted.painted` for each size in build/weathering, with a preview. The masks are drawn here, because
they must meet on the left and on the right; TextureCraft makes the finishes out of them. Needs TextureCraft, NumPy,
SciPy, Pillow and the NVIDIA Texture Tools.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

ROOT = Path(__file__).resolve().parents[3]
TEXTURECRAFT = Path(os.environ.get("TEXTURECRAFT", "C:/Program Files/TextureCraft/texturecraft-cli.exe"))
SIDE = 1024
# From the top of the wall, 0, to its foot, 1.
DOWN = np.linspace(0, 1, SIDE)[:, None]


def clouds(across, down, seed):
    """Spots of a size in shares of the sheet, 0 to 1, which meet at the borders."""
    noise = np.random.default_rng(seed).standard_normal((SIDE, SIDE))
    spots = sum(gaussian_filter(noise, (down * SIDE / 2**k, across * SIDE / 2**k), mode="wrap") * (across * down) ** 0.5 * SIDE / 4**k * 2**k for k in range(4))
    low, high = np.percentile(spots, [2, 98])
    return np.clip((spots - low) / (high - low), 0, 1)


def above(values, limit, softness=0.15):
    return np.clip((values - limit) / softness, 0, 1)


def runs(width, seed, amount):
    """Upright streaks of a width in shares of the sheet."""
    return above(clouds(width, 0.35, seed), 1 - amount, 0.3)


def fading(reach, power=1.0):
    return np.clip(1 - DOWN / reach, 0, 1) ** power


def concrete_masks():
    boards = np.zeros((SIDE, SIDE))
    for row in range(0, SIDE, SIDE // 16):
        boards[row : row + 2] = 0.5 if row % (SIDE // 4) else 1
    top = fading(0.10, 0.7) * (0.45 + 0.55 * clouds(0.03, 0.05, 1))
    return {
        "pale": above(clouds(0.12, 0.10, 2), 0.5, 0.4),
        "stains": above(clouds(0.05, 0.12, 3), 0.55, 0.35),
        "runs": runs(0.006, 4, 0.45) * (0.25 + 0.75 * fading(0.6)) * above(clouds(0.08, 0.5, 5), 0.35, 0.4),
        "top": top,
        "lime": runs(0.004, 6, 0.12) * fading(0.35) * above(clouds(0.05, 0.6, 7), 0.55),
        "rust": runs(0.003, 8, 0.10) * fading(0.25) * above(clouds(0.04, 0.6, 9), 0.7),
        "joints": boards * (0.4 + 0.6 * clouds(0.2, 0.02, 10)),
    }


def tank_masks():
    across = np.arange(SIDE)[None, :] / SIDE
    ribs = np.abs(((across * 22) % 1) - 0.5) < 0.36
    courses = np.zeros((SIDE, SIDE))
    for course in range(1, 9):
        courses[int(course * SIDE / 9) - 2 : int(course * SIDE / 9) + 1] = 1
    band = ((DOWN > 0.055) & (DOWN < 0.24)) * np.clip(1 - (DOWN - 0.055) / 0.185, 0, 1) ** 0.6
    patches = above(clouds(0.10, 0.2, 21), 0.25, 0.4)
    return {
        "pale": above(clouds(0.1, 0.1, 22), 0.5, 0.4),
        "band": band * np.where(ribs, 1, 0.3) * patches * (0.6 + 0.4 * clouds(0.01, 0.1, 23)),
        "runs": runs(0.004, 24, 0.35) * ((DOWN > 0.055) * np.clip(1 - (DOWN - 0.055) / 0.75, 0, 1)) * above(clouds(0.08, 0.5, 25), 0.3, 0.4),
        "top": ((DOWN < 0.055) * 1.0) * (0.3 + 0.7 * clouds(0.03, 0.02, 26)),
        "grey": runs(0.012, 27, 0.4) * (0.4 + 0.6 * DOWN),
        "foot": np.clip((DOWN - 0.86) / 0.14, 0, 1) * (0.4 + 0.6 * clouds(0.03, 0.03, 28)),
        "joints": courses,
    }


def render_masks():
    return {
        "pale": above(clouds(0.15, 0.15, 41), 0.45, 0.4),
        "stains": above(clouds(0.08, 0.2, 42), 0.6, 0.35),
        "runs": runs(0.006, 43, 0.3) * (0.3 + 0.7 * fading(0.7)) * above(clouds(0.08, 0.5, 44), 0.4, 0.4),
        "top": ((DOWN > 0.0) * fading(0.16, 0.8)) * (0.4 + 0.6 * clouds(0.02, 0.05, 45)),
        "foot": np.clip((DOWN - 0.8) / 0.2, 0, 1) * (0.3 + 0.7 * clouds(0.04, 0.05, 46)),
    }


# Colour and roughness of the wall, then its finishes: mask, name, colour, roughness, opacity.
SHEETS = {
    "bridge_concrete": ("#A59F92", 0.93, concrete_masks, (512, 1024), [
        ("pale", "Bleached concrete", "#BBB5A7", 0.95, 0.55), ("stains", "Damp stains", "#857E70", 0.9, 0.5), ("joints", "Marks of the formwork", "#7F796D", 0.95, 0.45),
        ("runs", "Runs of dirty water", "#5B564C", 0.88, 0.6), ("lime", "Lime", "#CFCABD", 0.85, 0.5), ("rust", "Rust from the steel", "#8A5A38", 0.9, 0.45), ("top", "Black growth under the edge", "#48443B", 0.95, 0.65)]),
    "tank_shell": ("#D3D2CA", 0.6, tank_masks, (512,), [
        ("pale", "Chalky paint", "#DEDCD3", 0.75, 0.5), ("grey", "Grey runs", "#A7A69E", 0.7, 0.45), ("joints", "Welds of the courses", "#A9A69B", 0.7, 0.5),
        ("band", "Rust under the walkway", "#B4701E", 0.9, 0.85), ("runs", "Runs of rust", "#B07A35", 0.85, 0.6), ("top", "Rust of the edge", "#8F6A45", 0.9, 0.5), ("foot", "Dust at the foot", "#A59A84", 0.9, 0.5)]),
    "tower_render": ("#D8BF9C", 0.9, render_masks, (1024,), [
        ("pale", "Bleached render", "#E2CFB2", 0.95, 0.6), ("stains", "Damp stains", "#B79C79", 0.9, 0.45), ("runs", "Runs of dirty water", "#8C7A62", 0.88, 0.45),
        ("top", "Dirt under the louvres", "#7D6F5C", 0.9, 0.5), ("foot", "Splashes", "#93836B", 0.92, 0.5)]),
    "silo_concrete": ("#A8A294", 0.93, concrete_masks, (512,), [
        ("pale", "Bleached concrete", "#BCB6A8", 0.95, 0.55), ("stains", "Damp stains", "#8B8475", 0.9, 0.5), ("joints", "Rings of the formwork", "#8A8476", 0.95, 0.4),
        ("runs", "Runs of dirty water", "#6A6458", 0.88, 0.55), ("top", "Dirt under the gallery", "#5E594E", 0.95, 0.5)]),
}  # fmt: skip


def recipe(name, colour, roughness, finishes):
    steps = [{"id": "resource.import", "params": {"path": f"{name}_{mask}.png"}} for mask, *_ in finishes]
    steps.append({"id": "layer.add.fill", "params": {"name": "Wall", "color": colour, "roughness": roughness, "metallic": 0.0}})
    for mask, label, finish_colour, finish_roughness, opacity in finishes:
        steps += [
            {"id": "layer.add.fill", "params": {"name": label, "color": finish_colour, "roughness": finish_roughness, "metallic": 0.0}},
            {"id": "layer.blend", "params": {"channel": "all", "opacity": opacity}},
            {"id": "mask.add.bitmap", "params": {"image": f"{name}_{mask}.png"}},
        ]
    return steps


def paint(name):
    colour, roughness, masks, sizes, finishes = SHEETS[name]
    folder = ROOT / "build/weathering" / name
    folder.mkdir(parents=True, exist_ok=True)
    for mask, values in masks().items():
        Image.fromarray((np.clip(np.broadcast_to(values, (SIDE, SIDE)), 0, 1) * 255).astype(np.uint8)).save(folder / f"{name}_{mask}.png")
    (folder / "sheet.obj").write_text("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nvn 0 0 1\nf 1/1/1 2/2/1 3/3/1 4/4/1\n")
    project = f"{name}.tcraft"
    (folder / project).unlink(missing_ok=True)
    steps = json.dumps({"open": project, "steps": recipe(name, colour, roughness, finishes), "save": project}, indent=1)
    (folder / "steps.json").write_text(steps)
    # Anything else than Vulkan hangs: storytold/texturecraft issue 1287.
    environment = {**os.environ, "WGPU_BACKEND": "vulkan"}
    for command in (["new", "sheet.obj", project, "--resolution", str(SIDE)], ["batch", "steps.json", "--in-place"], ["export", project, "maps", "--preset", "glTF PBR Metal Roughness"]):
        done = subprocess.run([str(TEXTURECRAFT), *command], cwd=folder, env=environment, capture_output=True, text=True, encoding="utf-8", timeout=300)
        if done.returncode:
            raise SystemExit(f"texturecraft {command[0]} failed for {name}:\n{done.stdout[-800:]}\n{done.stderr[-1500:]}")
    maps = {key: next((folder / "maps").glob(f"*{pattern}*.png")) for key, pattern in (("--color", "aseColor"), ("--normal", "ormal"), ("--orm", "oughness"))}
    for size in sizes:
        arguments = []
        for key, path in maps.items():
            resized = folder / f"{path.stem}_{size}.png"
            Image.open(path).convert("RGB").resize((size, size), Image.BOX).save(resized)
            arguments += [key, str(resized)]
        output = folder / str(size) / f"{name}_painted.painted"
        output.parent.mkdir(exist_ok=True)
        subprocess.run([sys.executable, str(ROOT / "assets/materials/pack_painted.py"), *arguments, "--output", str(output)], check=True)


for sheet in sys.argv[1:] or SHEETS:
    paint(sheet)
