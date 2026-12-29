"""Ground materials made from scans of Poly Haven and ambientCG, all under CC0. Imported by generate.py.

The images are downloaded once into build/material_sources/. Only their relief, their grain and the
ratios between their colours are kept: the average colour is chosen for the line, as for the others.
"""

import io
import json
import urllib.request
import zipfile
from pathlib import Path

import numpy as np
from PIL import Image

from drawing import SIDE, hollows, material, noise, spread, with_average
from pack_painted import to_linear

SOURCES = Path(__file__).resolve().parents[2] / "build" / "material_sources"
MAPS = {
    "color": ("Diffuse", "Color"),
    "normal": ("nor_gl", "NormalGL"),
    "roughness": ("Rough", "Roughness"),
    "height": ("Displacement", "Displacement"),
}


def download(address):
    request = urllib.request.Request(address, headers={"User-Agent": "railer-materials/1.0"})
    with urllib.request.urlopen(request, timeout=60) as reply:
        return reply.read()


def fetch(name):
    """Names of ambientCG start with a capital letter."""
    folder = SOURCES / name
    if all((folder / f"{kind}.jpg").exists() for kind in MAPS):
        return folder
    if name[0].isupper():
        archive = zipfile.ZipFile(io.BytesIO(download(f"https://ambientcg.com/get?file={name}_1K-JPG.zip")))
        images = {kind: archive.read(f"{name}_1K-JPG_{words[1]}.jpg") for kind, words in MAPS.items()}
    else:
        files = json.loads(download(f"https://api.polyhaven.com/files/{name}"))
        images = {kind: download(files[words[0]]["1k"]["jpg"]["url"]) for kind, words in MAPS.items()}
    folder.mkdir(parents=True, exist_ok=True)
    for kind, image in images.items():
        (folder / f"{kind}.jpg").write_bytes(image)
    return folder


def scanned(name, average, contrast=1.0):
    folder = fetch(name)

    def read(kind, mode):
        image = Image.open(folder / f"{kind}.jpg").convert(mode).resize((SIDE, SIDE), Image.Resampling.LANCZOS)
        return np.asarray(image, dtype=float) / 255.0

    height = spread(read("height", "L"))
    color = to_linear(read("color", "RGB"))
    mean = color.mean(axis=(0, 1))
    color = np.clip(mean + (color - mean) * contrast, 0.0, None) * hollows(height, 8.0, 1.2)
    normal = read("normal", "RGB") * 2.0 - 1.0
    # Theirs goes towards the top of the image, ours towards +v, which is its bottom.
    normal[..., 1] *= -1.0
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return with_average(color, to_linear(np.asarray(average) / 255.0)), height, read("roughness", "L"), normal


@material(4.0)
def ploughed_soil(random):
    """Clods of a scan of 2 m, in furrows drawn every 50 cm. They run along u, like the next one."""
    color, clods, roughness, normal = scanned("farm_soil", (120, 104, 88))
    color, clods, roughness, normal = (
        np.tile(image[::2, ::2], (2, 2) + (1,) * (image.ndim - 2)) for image in (color, clods, roughness, normal)
    )
    # A little crooked, and not all as deep.
    v = np.arange(SIDE)[:, None] / SIDE + 0.03 * (noise(random, 2, 12, 1.0) - 0.5)
    depth = 0.045 * (0.7 + 0.6 * noise(random, 3, 10))
    turn = 2.0 * np.pi * 8.0 * v
    furrows = 0.5 + 0.5 * np.cos(turn)
    normal[..., 1] += depth * np.sin(turn) * 2.0 * np.pi * 8.0 / 4.0
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    # The bottom of a furrow is shaded and stays damp.
    color = color * (0.62 + 0.5 * furrows)[..., None]
    height = spread(0.7 * furrows + 0.3 * clods)
    return with_average(color, to_linear(np.asarray((120, 104, 88)) / 255.0)), height, roughness, normal


@material(2.5)
def crop_rows(random):
    return scanned("Ground104", (150, 134, 104))


@material(2.5)
def meadow(random):
    return scanned("grass_ground", (112, 108, 76), 1.3)


@material(2.0)
def withered_grass(random):
    return scanned("withered_grass", (140, 126, 98), 1.2)


@material(1.25)
def green_grass(random):
    return scanned("Grass004", (88, 96, 62))


@material(2.5)
def leaf_litter(random):
    return scanned("forest_leaves_03", (96, 84, 64))


@material(2.0)
def pine_litter(random):
    return scanned("forrest_ground_03", (116, 94, 72), 1.3)


@material(3.125)
def stony_soil(random):
    return scanned("forest_ground_04", (136, 120, 100))
