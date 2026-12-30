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


def masonry_masks():
    """Stones and bricks have their joints from the relief of their material: only what the weather leaves."""
    masks = concrete_masks()
    del masks["joints"], masks["rust"]
    masks["foot"] = np.clip((DOWN - 0.55) / 0.45, 0, 1) * above(clouds(0.06, 0.08, 11), 0.35, 0.5)
    masks["lichen"] = above(clouds(0.02, 0.02, 12), 0.8, 0.12) * above(clouds(0.15, 0.15, 13), 0.4, 0.4)
    return masks


def cracks(across, down, seed, width=0.012):
    """Thin lines that wander and meet, as in old asphalt."""
    return np.clip(1 - np.abs(clouds(across, down, seed) - 0.5) / width, 0, 1)


def road_masks():
    """8 m of a road seen from above, its middle in the middle of the sheet. Two lanes of 3 m."""
    across = (np.arange(SIDE)[None, :] / SIDE - 0.5) * 8
    wheels = sum(np.exp(-(((np.abs(across) - place + 0.12 * (clouds(0.5, 0.3, 60 + index) - 0.5)) / 0.28) ** 2)) for index, place in enumerate((0.75, 2.25)))
    lane = np.exp(-(((np.abs(across) - 1.5) / 0.25) ** 2))
    patches, seams = np.zeros((SIDE, SIDE)), np.zeros((SIDE, SIDE))
    for left, top, width, height in ((0.16, 0.12, 0.2, 0.16), (0.55, 0.62, 0.31, 0.09)):
        box = tuple(slice(int(start * SIDE), int((start + size) * SIDE)) for start, size in ((top, height), (left, width)))
        patches[box] = 1
        inside = np.zeros((SIDE, SIDE))
        inside[box] = 1
        seams = np.maximum(seams, np.clip(gaussian_filter(inside, 2) * (1 - gaussian_filter(inside, 2)) * 4, 0, 1))
    fine = np.random.default_rng(50).random((SIDE, SIDE))
    lines = np.maximum(cracks(0.22, 0.22, 51) * above(clouds(0.3, 0.3, 52), 0.45, 0.1), cracks(0.07, 0.07, 53, 0.02) * above(clouds(0.25, 0.2, 54), 0.72, 0.08))
    grain = above(gaussian_filter(fine, 0.8, mode="wrap"), 0.55, 0.1)
    return {
        "pale": above(clouds(0.2, 0.3, 55), 0.35, 0.5),
        "stones": grain * (0.55 + 0.45 * clouds(0.1, 0.1, 56)),
        "wheels": wheels * (0.55 + 0.45 * clouds(0.1, 0.35, 57)),
        "patches": patches * (0.8 + 0.2 * clouds(0.03, 0.03, 58)),
        "oil": lane * above(clouds(0.05, 0.12, 59), 0.55, 0.3),
        "edges": np.clip((np.abs(across) - 2.5) / 1.2, 0, 1) * above(clouds(0.05, 0.08, 62), 0.25, 0.5),
        "cracks": np.maximum(lines, seams),
        "height": 0.5 + 0.10 * (gaussian_filter(fine, 0.8, mode="wrap") - 0.5) * 4 + 0.03 * patches - 0.35 * lines,
    }


def panel_masks():
    """4 m of a track along the sheet, and its panels from one side to the other: 3.9 m."""
    from_rail = np.abs(np.abs((DOWN - 0.5) * 3.9) - 0.745)
    joints = np.zeros((SIDE, SIDE))
    for index in range(4):
        joints[:, index * SIDE // 4 : index * SIDE // 4 + 5] = 1
    inside = np.abs((DOWN - 0.5) * 3.9) < 0.6
    joints = np.maximum(joints, (np.abs(DOWN - 0.5) < 0.0025) * 1.0)
    fine = np.random.default_rng(70).random((SIDE, SIDE))
    studs = (np.sin(np.arange(SIDE)[None, :] / SIDE * np.pi * 160) * np.sin(DOWN * np.pi * 156) > 0.35) * 1.0
    return {
        "pale": above(clouds(0.12, 0.12, 71), 0.4, 0.5),
        "stones": above(gaussian_filter(fine, 0.8, mode="wrap"), 0.55, 0.1) * 0.8,
        "studs": studs * inside,
        "worn": above(clouds(0.3, 0.1, 72), 0.45, 0.4),
        "rust": np.exp(-((from_rail / 0.11) ** 2)) * (0.45 + 0.55 * clouds(0.03, 0.02, 73)),
        "grime": np.clip(gaussian_filter(joints, 6, mode="wrap") * 5, 0, 1) * (0.5 + 0.5 * clouds(0.05, 0.05, 74)),
        "joints": joints,
        "height": 0.5 + 0.08 * studs * inside + 0.15 * (gaussian_filter(fine, 0.8, mode="wrap") - 0.5) - 0.4 * joints,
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




def masonry(pale, stain, run):
    """Finishes of an old wall, from the colours of its bleached, damp and dirty parts."""
    return [
        ("pale", "Bleached faces", pale, 0.95, 0.55), ("stains", "Damp stains", stain, 0.9, 0.55), ("foot", "Earth at the foot", stain, 0.95, 0.4),
        ("runs", "Runs of dirty water", run, 0.88, 0.6), ("lime", "Lime from the joints", "#CFC8B8", 0.85, 0.4), ("lichen", "Lichen", "#B9AE84", 0.95, 0.35), ("top", "Black growth under the edge", run, 0.95, 0.7),
    ]  # fmt: skip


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
    # Of the generated structures, with bridge_concrete: copy the size 1024 of each to content-packs/materials/structures.
    "weathered_stone": ("#A39A8A", 0.95, masonry_masks, (1024,), masonry("#B8AF9E", "#7C7363", "#4C473D")),
    "crossing_road": ("#56554F", 0.93, road_masks, (1024,), [
        ("pale", "Bleached binder", "#75736B", 0.96, 0.6), ("stones", "Bare stones", "#8E8A7F", 0.9, 0.5), ("wheels", "Polished by the wheels", "#454440", 0.72, 0.45),
        ("edges", "Dust of the verge", "#8C8371", 0.97, 0.5), ("patches", "New patches", "#403F40", 0.88, 0.4), ("oil", "Drops of oil", "#2B2A28", 0.55, 0.4), ("cracks", "Cracks and tar", "#201F1D", 0.8, 0.8)]),
    "crossing_panel": ("#4E4C48", 0.93, panel_masks, (1024,), [
        ("pale", "Dust", "#6F6B62", 0.96, 0.55), ("stones", "Grit", "#7F7A70", 0.92, 0.35), ("studs", "Studs", "#5B5852", 0.85, 0.4), ("worn", "Polished by the wheels", "#3C3B38", 0.7, 0.4),
        ("rust", "Rust from the rails", "#6B4630", 0.92, 0.65), ("grime", "Dirt in the joints", "#33302B", 0.95, 0.6), ("joints", "Joints", "#191817", 0.95, 0.9)]),
    "rubble_stone": ("#857C70", 0.95, masonry_masks, (1024,), masonry("#9C9384", "#655D51", "#403B33")),
    "brick": ("#8A4B3B", 0.9, masonry_masks, (1024,), masonry("#A0634F", "#653A2E", "#3B2A24")),
}  # fmt: skip


def recipe(name, colour, roughness, finishes, has_height):
    steps = [{"id": "resource.import", "params": {"path": f"{name}_{mask}.png"}} for mask, *_ in finishes]
    steps.append({"id": "layer.add.fill", "params": {"name": "Wall", "color": colour, "roughness": roughness, "metallic": 0.0}})
    if has_height:
        steps.insert(0, {"id": "textureSet.settings", "params": {"heightStrength": 0.05}})
        steps += [{"id": "resource.import", "params": {"path": f"{name}_height.png"}}, {"id": "layer.fill.set", "params": {"channel": "height", "image": f"{name}_height.png"}}]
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
    drawn = masks()
    for mask, values in drawn.items():
        Image.fromarray((np.clip(np.broadcast_to(values, (SIDE, SIDE)), 0, 1) * 255).astype(np.uint8)).save(folder / f"{name}_{mask}.png")
    (folder / "sheet.obj").write_text("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nvn 0 0 1\nf 1/1/1 2/2/1 3/3/1 4/4/1\n")
    project = f"{name}.tcraft"
    (folder / project).unlink(missing_ok=True)
    steps = json.dumps({"open": project, "steps": recipe(name, colour, roughness, finishes, "height" in drawn), "save": project}, indent=1)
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
