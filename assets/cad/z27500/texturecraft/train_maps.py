"""Images that a painting starts from, in the coordinates of train_unwrap.py.

python assets/cad/z27500/texturecraft/train_maps.py FOLDER [NAME ...]

For each painted material: `<name>_color.png`, `_roughness.png` and `_metallic.png`, the plain
finishes of the parts, and `_grease.png`, `_height.png`, `_streaks.png`, `_clouds.png`,
`_speckles.png` and `_ledges.png`, grey masks made from the place of each point on the train. The seats also get `_relief.png`, a height. Needs NumPy and Pillow.
"""

import json
import math
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
PIXELS = {"bogie_painted": 4096, "coupler_painted": 2048, "roof_painted": 2048, "interior_seat_painted": 1024, "interior_shell_painted": 1024}
# Greasy places, in metres from the middle of the part: (source, x or None for any, y, z, radius).
GREASE = [
    *(("motor_bogie", x, y, 0.42, 0.24) for x in (-1.05, 1.05) for y in (-1.15, 1.15)),
    *(("jacobs_bogie", x, y, 0.42, 0.22) for x in (-1.05, 1.05) for y in (-1.4, 1.4)),
    *(("motor_bogie", 0.45, y, 0.36, 0.42) for y in (-0.95, 0.95)),
    *(("motor_bogie", x, 0.33, 0.44, 0.2) for x in (-1.15, 1.15)),
    *(("jacobs_bogie", x, y, 0.3, 0.17) for x in (-1.15, 1.15) for y in (-0.355, -0.165, 0.165, 0.355)),
    ("coupler", 0.142, 0.05, 1.02, 0.2), ("coupler", -0.14, 0.0, 1.02, 0.16), ("coupler", None, 0.75, 1.02, 0.25),
]  # fmt: skip


def finishes():
    """The table of train_materials.py and of the files it adds to, read as text: they need the CAD library."""
    table = {}
    for path in (HERE.parents[1] / "shared/steel_shapes.py", HERE.parent / "saloon_materials.py", HERE.parent / "train_materials.py"):
        for name, colour, metallic, roughness in re.findall(r'"(\w+)": \("(#\w{6})", ([\d.]+), ([\d.]+)\)', path.read_text(encoding="utf-8")):
            table[name] = ([int(colour[k : k + 2], 16) for k in (1, 3, 5)], float(metallic), float(roughness))
    return table


def filled(image, known, distance=12):
    """Spreads the edges of the islands outwards."""
    for _ in range(distance):
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            other, there = np.roll(image, step, axis), np.roll(known, step, axis)
            new = there & ~known
            image[new] = other[new]
            known = known | new
    return image


def rasterized(triangles, side):
    """Number of the triangle and place on the part for each pixel."""
    number = np.full((side, side), -1, dtype=np.int32)
    place = np.zeros((side, side, 3), dtype=np.float32)
    for index, (_, _, corners, row) in enumerate(triangles):
        (ax, ay), (bx, by), (cx, cy) = ((u * side - 0.5, v * side - 0.5) for u, v in row)
        area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
        if abs(area) < 1e-6:
            continue
        x0, x1 = max(math.floor(min(ax, bx, cx)), 0), min(math.ceil(max(ax, bx, cx)) + 1, side)
        y0, y1 = max(math.floor(min(ay, by, cy)), 0), min(math.ceil(max(ay, by, cy)) + 1, side)
        y, x = np.mgrid[y0:y1, x0:x1]
        b = ((x - ax) * (cy - ay) - (y - ay) * (cx - ax)) / area
        c = ((bx - ax) * (y - ay) - (by - ay) * (x - ax)) / area
        # A little over the edges, so that thin faces have pixels.
        inside = (b >= -0.02) & (c >= -0.02) & (b + c <= 1.02)
        weights = np.stack([1 - b - c, b, c], axis=-1)[inside]
        number[y0:y1, x0:x1][inside] = index
        place[y0:y1, x0:x1][inside] = weights @ np.array(corners, dtype=np.float32)
    return number, place


def noise(place, size, seed):
    """Smooth noise in space, 0 to 1, with spots of a size in metres."""
    random = np.random.default_rng(seed).random((32, 32, 32), dtype=np.float32)
    scaled = place / size + 100
    low = np.floor(scaled).astype(np.int32)
    share = scaled - low
    share = share * share * (3 - 2 * share)
    result = np.zeros(place.shape[:-1], dtype=np.float32)
    for corner in np.ndindex(2, 2, 2):
        weight = np.prod([share[..., k] if corner[k] else 1 - share[..., k] for k in range(3)], axis=0)
        result += weight * random[tuple((low[..., k] + corner[k]) % 32 for k in range(3))]
    return result


def fractal(place, size, seed):
    return sum(noise(place, size / 2**k, seed + k) * 0.5**k for k in range(4)) / 1.875


def save_grey(path, values, known):
    grey = (np.clip(values, 0, 1) * 255).astype(np.uint8)
    Image.fromarray(filled(grey, known.copy())).save(path)


def seat_relief(place):
    """Seams of the cover and soft folds of the cloth, around a middle grey."""
    x, y, z = np.abs(place[..., 0]), place[..., 1], place[..., 2]
    groove = lambda distance, width: np.exp(-((distance / width) ** 2))
    is_back = z > 0.47
    seams = groove(x - 0.135, 0.0035) + np.where(is_back, groove(z - 0.80, 0.0035) * (x < 0.137), groove(y - 0.33, 0.0035) * (x < 0.137))
    folds = fractal(place * np.array([1.4, 0.45, 0.45], dtype=np.float32), 0.075, 21) - 0.5
    corner = groove(z - 0.45, 0.09) * groove(y - 0.02, 0.12)
    padding = 0.10 * np.cos(np.clip(x / 0.135, 0, 1) * math.pi)
    return 0.5 + padding - 0.3 * np.clip(seams, 0, 1) + folds * (0.18 + 0.7 * corner + 0.35 * np.clip(x - 0.13, 0, 0.08) / 0.08)


def draw(folder, name):
    triangles = json.loads((folder / f"{name}.json").read_text())
    side = PIXELS[name]
    number, place = rasterized(triangles, side)
    known = number >= 0
    table = finishes()
    looks = [table[material] for _, material, _, _ in triangles]
    for suffix, values in (
        ("color", np.array([look[0] for look in looks], dtype=np.uint8)),
        ("metallic", np.array([round(look[1] * 255) for look in looks], dtype=np.uint8)),
        ("roughness", np.array([round(look[2] * 255) for look in looks], dtype=np.uint8)),
    ):  # fmt: skip
        Image.fromarray(filled(values[number] * (known[..., None] if values.ndim > 1 else known), known.copy())).save(folder / f"{name}_{suffix}.png")
    names = sorted({source for source, *_ in triangles})
    source = np.array([names.index(item[0]) for item in triangles])[number]
    grease = np.zeros((side, side), dtype=np.float32)
    for part, x, y, z, radius in GREASE:
        if part in names:
            offset = place - np.array([x or 0, y, z], dtype=np.float32)
            if x is None:
                offset[..., 0] = 0
            near = np.clip(1.25 - np.linalg.norm(offset, axis=-1) / radius, 0, 1)
            grease = np.maximum(grease, near * (source == names.index(part)))
    clouds = fractal(place, 0.16, 5)
    save_grey(folder / f"{name}_grease.png", np.clip((grease * 1.3 - (1 - clouds) * 1.25) * 1.3, 0, 1) * 0.7, known)
    low, high = np.percentile(place[..., 2][known], [1, 99])
    save_grey(folder / f"{name}_height.png", (place[..., 2] - low) / max(high - low, 1e-6), known)
    # Runs of water: long along the height, thin across.
    stretched = place * np.array([1, 1, 0.09], dtype=np.float32)
    save_grey(folder / f"{name}_streaks.png", (fractal(stretched, 0.035, 11) - 0.5) * 3 + 0.35, known)
    save_grey(folder / f"{name}_clouds.png", (clouds - 0.5) * 2 + 0.5, known)
    # Drops of mud and insects.
    save_grey(folder / f"{name}_speckles.png", (np.maximum(noise(place, 0.007, 31), noise(place, 0.013, 32) - 0.06) - 0.8 + 0.12 * (clouds - 0.5)) * 9, known)
    if name == "interior_shell_painted":
        # Shoes and bags: marks near the floor and on the outer sides, faint elsewhere.
        low_part = np.clip((0.62 - place[..., 2]) / 0.3, 0, 1)
        marks = np.clip((fractal(place * np.array([1, 0.35, 1], dtype=np.float32), 0.05, 41) - 0.52) * 5, 0, 1)
        save_grey(folder / f"{name}_scuffs.png", marks * (0.15 + 0.85 * low_part), known)
    if name == "interior_seat_painted":
        save_grey(folder / f"{name}_relief.png", seat_relief(place), known)
    # Faces turned upwards, where the dust stays.
    edges = np.array([corners for _, _, corners, _ in triangles], dtype=np.float32)
    normals = np.cross(edges[:, 1] - edges[:, 0], edges[:, 2] - edges[:, 0])
    upwards = normals[:, 2] / np.maximum(np.linalg.norm(normals, axis=1), 1e-12)
    ledges = np.clip((upwards - 0.35) / 0.5, 0, 1)
    save_grey(folder / f"{name}_ledges.png", ledges[number] * (0.55 + 0.45 * clouds), known)


if __name__ == "__main__":
    for wanted in sys.argv[2:] or PIXELS:
        draw(Path(sys.argv[1]), wanted)
        print(wanted)
