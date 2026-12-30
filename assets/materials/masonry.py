"""Walls of the generated structures and linings of the tunnels, from scans of Poly Haven, under CC0.

    uv run --with numpy --with pillow assets/materials/masonry.py [name...]

Writes `content-packs/materials/structures/<name>_painted.painted`, and the picture that the example
`draw_structures` shows in build/weathering/<name>/. The images are downloaded once into
build/material_sources/. Needs `nvcompress`, see pack_painted.py. A sheet is as large as four repetitions
of its scan along the wall and two up, but nothing in it is repeated in a line: it is made of pieces of
the scan taken at random, cut where they look the same, which is mostly along the joints. The size of a
sheet in metres is also in crates/railer-scenery/src/structures/materials.rs.
"""

import json
import struct
import sys
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

from pack_painted import VERSION, compress, levels_of, to_linear, to_srgb

ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / "build" / "material_sources"
# Texels of one repetition of the scan, then of the sheet.
SIDE = 1024
WIDTH, HEIGHT = 4 * SIDE, 2 * SIDE
# Of the pieces, and of what two of them share, where the cut is.
PIECE = 512
OVERLAP = 160
# How many places of the scan are tried for each piece.
TRIED = 48
# Pieces before the same part of the scan can come back.
RECENT = 2
MAPS = {"color": "Diffuse", "normal": "nor_gl", "roughness": "Rough", "occlusion": "AO"}
# Name of the scan, average colour in sRGB, strength of the stains, whether it has level courses, which must
# go on from one piece to the next, and the smallest patches whose tone is evened out, in patches for one
# repetition: a single pale stone is seen from far each time it comes back.
SHEETS = {
    "masonry_concrete": ("concrete_layers_02", (138, 133, 124), 0.10, True, 3),
    "masonry_shotcrete": ("rough_concrete", (128, 125, 117), 0.08, False, 3),
    "masonry_cut_stone": ("sandstone_blocks_05", (150, 140, 122), 0.14, True, 2),
    "masonry_rubble": ("rock_wall_04", (122, 112, 97), 0.12, False, 2),
    "masonry_rock_blocks": ("japanese_stone_wall", (122, 117, 107), 0.14, True, 7),
    "masonry_brick": ("brick_wall_006", (130, 86, 70), 0.14, True, 3),
    "masonry_dark_brick": ("brick_wall_001", (92, 70, 62), 0.12, True, 3),
    "masonry_rock": ("rock_face_03", (128, 117, 102), 0.14, False, 4),
}


def download(address):
    request = urllib.request.Request(address, headers={"User-Agent": "material-downloader/1.0"})
    with urllib.request.urlopen(request, timeout=90) as reply:
        return reply.read()


def fetch(scan):
    folder = SOURCES / f"{scan}_2k"
    if not all((folder / f"{kind}.jpg").exists() for kind in MAPS):
        files = json.loads(download(f"https://api.polyhaven.com/files/{scan}"))
        folder.mkdir(parents=True, exist_ok=True)
        for kind, word in MAPS.items():
            (folder / f"{kind}.jpg").write_bytes(download(files[word]["2k"]["jpg"]["url"]))
    return folder


def stains(random):
    """From about -1 to 1, without a seam: wide patches, and smaller ones in them."""
    down = np.fft.fftfreq(HEIGHT, 1.0 / HEIGHT)[:, None] * 2.0
    along = np.fft.rfftfreq(WIDTH, 1.0 / WIDTH)[None, :]
    distance = np.hypot(down, along)
    strength = np.where((distance >= 1.0) & (distance < 48), np.maximum(distance, 1.0) ** -1.5, 0.0)
    phase = np.exp(2j * np.pi * random.random(strength.shape))
    values = np.fft.irfft2(strength * phase, (HEIGHT, WIDTH))
    return np.tanh(values / values.std() * 0.8)


def best_cut(difference):
    """For each row, the column where a path from the first row to the last one meets the least
    difference."""
    cost = difference.copy()
    for row in range(1, len(cost)):
        above = np.pad(cost[row - 1], 1, constant_values=np.inf)
        cost[row] += np.minimum(np.minimum(above[:-2], above[1:-1]), above[2:])
    columns = np.empty(len(cost), int)
    columns[-1] = np.argmin(cost[-1])
    for row in range(len(cost) - 2, -1, -1):
        low = max(columns[row + 1] - 1, 0)
        columns[row] = low + np.argmin(cost[row, low : columns[row + 1] + 2])
    return columns


def joined(first, second):
    """Two images that share OVERLAP columns, the end of one and the start of the other. The first three
    channels are the colour."""
    old, new = first[:, -OVERLAP:], second[:, :OVERLAP]
    difference = np.sum((old[..., :3] - new[..., :3]) ** 2, axis=-1) + 0.15 * (old[..., 7] - new[..., 7]) ** 2
    columns = best_cut(difference)
    share = np.clip((np.arange(OVERLAP)[None, :] - columns[:, None]) / 4.0 + 0.5, 0.0, 1.0)[..., None]
    shared = old * (1.0 - share) + new * share
    return np.concatenate([first[:, :-OVERLAP], shared, second[:, OVERLAP:]], axis=1)


def apart(first, second):
    """Between two places of a scan, which goes on after its end."""
    return abs((first - second + SIDE // 2) % SIDE - SIDE // 2)


def closed(image):
    """Its end goes on with its start."""
    middle = image.shape[1] // 2
    return joined(image[:, middle:], image[:, :middle])


def quilted(scan, has_courses, random):
    """A sheet made of pieces of a scan without seams. Its images are the channels."""
    height = SIDE + OVERLAP
    mirrored = scan[:, ::-1].copy()
    mirrored[..., 3] = 1.0 - mirrored[..., 3]
    sources = [np.tile(image, (3, 2, 1)) for image in (scan, mirrored)]
    strips = []
    used = []
    # Never both in one strip: a piece would be put against its own reflection.
    for strip in range(2):
        # Each closing takes the width of an overlap.
        row = None
        for _ in range(WIDTH // (PIECE - OVERLAP) + 2):
            places = np.column_stack([np.full(TRIED, strip), random.integers(0, SIDE, (TRIED, 2))])
            if has_courses:
                places[:, 2] = 0
            # Not again what is still beside it.
            is_new = [
                not any(
                    apart(x, place[1]) < PIECE // 2 and apart(y, place[2]) < SIDE // 3
                    for other, x, y in used[-RECENT:]
                    if other == place[0]
                )
                for place in places
            ]
            places = places[is_new] if any(is_new) else places
            if row is None:
                chosen = places[0]
            else:
                end = row[::4, -OVERLAP::4, :3]
                errors = [
                    np.mean((sources[which][y : y + height, x : x + OVERLAP][::4, ::4, :3] - end) ** 2)
                    for which, x, y in places
                ]
                # One of the best, or the same few would always win.
                chosen = places[random.choice(np.argsort(errors)[:4])]
            which, x, y = chosen
            used.append((which, x, y))
            piece = sources[which][y : y + height, x : x + PIECE]
            row = piece if row is None else joined(row, piece)
        strips.append(closed(row[:, : WIDTH + OVERLAP]))
    # The same from one strip to the other, turned.
    sheet = joined(*(image.swapaxes(0, 1) for image in strips))
    sheet = closed(sheet).swapaxes(0, 1)
    return np.roll(sheet, sheet.shape[0] // 2, axis=0)


def make(name):
    scan, average, stain, has_courses, evenness = SHEETS[name]
    folder = fetch(scan)

    def read(kind, mode):
        image = Image.open(folder / f"{kind}.jpg").convert(mode).resize((SIDE, SIDE), Image.Resampling.LANCZOS)
        return np.asarray(image, dtype=np.float32) / 255.0

    color = to_linear(read("color", "RGB"))
    color *= to_linear(np.asarray(average) / 255.0) / color.mean(axis=(0, 1))
    # Wide changes of tone in the scan would show the repetition: only its details are kept.
    luminance = color.mean(axis=2)
    wide = np.fft.irfft2(
        np.fft.rfft2(luminance)
        * np.exp(-((np.hypot(np.fft.fftfreq(SIDE, 1 / SIDE)[:, None], np.fft.rfftfreq(SIDE, 1 / SIDE)) / evenness) ** 2)),
        (SIDE, SIDE),
    )
    color *= (luminance.mean() / np.maximum(wide, 0.2 * luminance.mean()))[..., None]
    # Compared as they are seen.
    scan_images = np.dstack(
        [to_srgb(np.clip(color, 0.0, 1.0)), read("normal", "RGB"), read("roughness", "L"), read("occlusion", "L")]
    ).astype(np.float32)
    random = np.random.default_rng(sum(name.encode()))
    sheet = quilted(scan_images, has_courses, random)
    if sheet.shape[:2] != (HEIGHT, WIDTH):
        raise SystemExit(f"{name}: the sheet is {sheet.shape[1]} x {sheet.shape[0]}")
    patches = stains(random)
    # Soot and damp darken more than the clean places are pale.
    color = to_linear(sheet[..., :3]) * (1.0 + stain * np.where(patches < 0.0, patches, 0.45 * patches))[..., None]
    color = np.round(to_srgb(np.clip(color, 0.0, 1.0)) * 255.0).astype(np.uint8)
    normal = np.round(sheet[..., 3:6] * 255.0).astype(np.uint8)
    rough = np.clip(sheet[..., 6] + 0.05 * patches, 0.0, 1.0)
    orm = np.round(np.dstack([sheet[..., 7], rough, np.zeros_like(rough)]) * 255.0).astype(np.uint8)
    levels = levels_of(color, normal, orm)

    target = ROOT / "content-packs" / "materials" / "structures" / f"{name}_painted.painted"
    target.parent.mkdir(parents=True, exist_ok=True)
    header = struct.pack("<4s3I", b"RLMP", VERSION, WIDTH, HEIGHT)
    target.write_bytes(header + compress(levels[0]) + compress(levels[1]))
    shown = ROOT / "build" / "weathering" / name
    shown.mkdir(parents=True, exist_ok=True)
    Image.fromarray(color).resize((1024, 512)).save(shown / "mesh_Default_BaseColor_1024.png")
    return f"{name}: {target.stat().st_size / 1e6:.0f} MB"


def main():
    names = sys.argv[1:] or list(SHEETS)
    unknown = [name for name in names if name not in SHEETS]
    if unknown:
        raise SystemExit(f"unknown: {', '.join(unknown)}. Expected some of: {', '.join(SHEETS)}")
    with ThreadPoolExecutor(3) as pool:
        for line in pool.map(make, names):
            print(line, flush=True)


if __name__ == "__main__":
    main()
