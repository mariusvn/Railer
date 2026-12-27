"""Draws the painted textures of the wheelsets: polished tread, scored discs, dirt thrown outwards.

python assets/cad/z27500/texturecraft/train_wheelset.py FOLDER

Everything here turns around the axle: rows of the image follow the profile (WHEEL_ROWS in
painted_parts.py) and its columns go around. Needs NumPy and Pillow.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIDE = 1024
# Same as WHEEL_ROWS in painted_parts.py.
ROWS = {"tread": (0.01, 0.29), "rim": (0.31, 0.39), "outer_web": (0.41, 0.59), "inner_web": (0.61, 0.74), "disc": (0.76, 0.88), "axle": (0.90, 0.99)}
random = np.random.default_rng(840)


def noise(rows, columns):
    """Smooth noise, 0 to 1, that closes on itself around the wheel."""
    grid = random.random((rows + 3, columns)).astype(np.float32)
    grid = np.concatenate([grid, grid[:, :3]], axis=1)
    y, x = np.mgrid[0:SIDE, 0:SIDE].astype(np.float32) / SIDE
    y, x = y * rows, x * columns
    j, i = y.astype(int), x.astype(int)
    b, a = y - j, x - i
    b, a = b * b * (3 - 2 * b), a * a * (3 - 2 * a)
    top = grid[j, i] * (1 - a) + grid[j, i + 1] * a
    return top * (1 - b) + (grid[j + 1, i] * (1 - a) + grid[j + 1, i + 1] * a) * b


def layered(rows, columns):
    return sum(noise(rows * 2**k, columns * 2**k) * 0.5**k for k in range(4)) / 1.875


def fade(values, start, end):
    share = np.clip((values - start) / (end - start), 0, 1)
    return share * share * (3 - 2 * share)


def main(folder):
    v = (np.arange(SIDE) + 0.5)[:, None] / SIDE
    color = np.zeros((SIDE, SIDE, 3), dtype=np.float32)
    roughness, metallic, height = (np.zeros((SIDE, SIDE), dtype=np.float32) for _ in range(3))
    occlusion = np.ones((SIDE, SIDE), dtype=np.float32)
    clouds, spots = layered(12, 14), layered(48, 60)
    scores = np.repeat(np.convolve(random.random(SIDE), [0.2, 0.6, 0.2], "same")[:, None], SIDE, axis=1).astype(np.float32)
    runs = noise(5, 170) * 0.6 + noise(3, 60) * 0.4

    def paint(row, colour, metal, rough, share=1.0):
        low, high = ROWS[row]
        rows = ((v > low - 0.01) & (v < high + 0.01)).repeat(SIDE, axis=1)
        share = np.broadcast_to(share, (SIDE, SIDE)) * rows
        color[:] += (np.array(colour, dtype=np.float32) - color) * share[..., None]
        metallic[:] += (metal - metallic) * share
        roughness[:] += (rough - roughness) * share

    place = {row: np.clip((v - low) / (high - low), 0, 1) for row, (low, high) in ROWS.items()}
    # Tread: from the back of the flange (0) to the outer edge (1). The rail polishes its middle.
    paint("tread", (96, 86, 76), 0.7, 0.55)
    paint("tread", (190, 187, 181), 1, 0.2, fade(place["tread"], 0.2, 0.3) * (1 - fade(place["tread"], 0.84 + 0.05 * (clouds - 0.5), 0.93)))
    paint("tread", (150, 145, 138), 1, 0.32, fade(place["tread"], 0.08, 0.14) * (1 - fade(place["tread"], 0.2, 0.26)) * 0.8)
    paint("tread", (120, 112, 104), 0.9, 0.42, fade(spots, 0.62, 0.8) * 0.5)
    # Side of the rim: rolled steel with light rust, darker at its foot.
    paint("rim", (92, 76, 62), 0.45, 0.72)
    paint("rim", (112, 78, 52), 0.1, 0.85, fade(clouds, 0.45, 0.7) * 0.6)
    paint("rim", (140, 134, 126), 0.95, 0.35, fade(place["rim"], 0.72, 0.8) * 0.7)
    for row in ("outer_web", "inner_web"):
        paint(row, (84, 71, 58), 0.1, 0.86)
        paint(row, (62, 50, 40), 0.1, 0.9, fade(runs, 0.5, 0.72) * 0.75)
        paint(row, (106, 88, 68), 0, 0.93, fade(clouds, 0.5, 0.72) * 0.5)
        # Grease that leaves the hub.
        paint(row, (26, 21, 17), 0, 0.36, (1 - fade(place[row], 0.12, 0.3 + 0.35 * runs)) * 0.85)
    # Brake discs: scored in circles, a little rust and the marks of heat.
    paint("disc", (142, 139, 134), 1, 0.3)
    paint("disc", (108, 104, 99), 1, 0.4, fade(scores, 0.45, 0.8) * 0.75)
    paint("disc", (104, 92, 98), 0.95, 0.34, fade(noise(6, 9), 0.6, 0.85) * 0.35)
    paint("disc", (112, 76, 50), 0.2, 0.75, np.maximum(1 - fade(place["disc"], 0.03, 0.09), fade(place["disc"], 0.92, 0.98)))
    paint("axle", (70, 60, 50), 0.15, 0.85)
    paint("axle", (100, 82, 62), 0, 0.93, fade(clouds, 0.45, 0.7) * 0.6)
    for row, depth in (("disc", 1.0), ("tread", 0.35)):
        low, high = ROWS[row]
        height += scores * depth * ((v > low) & (v < high))
    for row in ("outer_web", "inner_web"):
        low, high = ROWS[row]
        occlusion -= ((v > low) & (v < high)) * 0.45 * (np.maximum(1 - fade(place[row], 0, 0.25), fade(place[row], 0.8, 1)))
    slope = np.gradient(height, axis=0) * 0.35
    normal = np.stack([np.zeros_like(slope), slope, np.ones_like(slope)], axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    folder.mkdir(parents=True, exist_ok=True)
    grain = (0.94 + 0.12 * layered(120, 150))[..., None]
    save = lambda name, values: Image.fromarray(np.clip(values, 0, 255).astype(np.uint8)).save(folder / f"mesh_wheelset_painted_{name}.png")
    save("BaseColor", color * grain)
    save("Normal", normal * 127.5 + 127.5)
    save("OcclusionRoughnessMetallic", np.stack([occlusion, roughness, metallic], axis=-1) * 255)


main(Path(sys.argv[1]))
