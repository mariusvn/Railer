"""Packs the textures painted for one material of a model in a `.painted` file.

    uv run --with numpy --with pillow assets/materials/pack_painted.py --color C.png --normal N.png \\
        --orm ORM.png --output cab_desk.painted

ORM is occlusion, roughness and metallic, and the green of the normal map is up, as in the `glTF PBR
Metal Roughness` export of TextureCraft. Needs the NVIDIA Texture Tools: `nvcompress` in the PATH, or its
full path in the NVCOMPRESS variable. `--preview FOLDER` also writes PNG images decoded from the file.

The file holds, in little-endian: `RLMP`, the version, the width and the height in texels on 4 bytes
each, then two BC7 textures with all their levels, from the largest to 1 x 1 texel:
- colour in sRGB, and the ambient occlusion in the alpha;
- normal x and y from 0 to 1, with 128 of 255 for a flat surface, roughness, metallic.
"""

import argparse
import io
import os
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

VERSION = 1
DDS_HEADER_SIZE = 148
SMALLEST_SIDE = 4
LARGEST_SIDE = 8192

# 4096 x 4096 is above the size that Pillow trusts.
Image.MAX_IMAGE_PIXELS = LARGEST_SIDE**2


def level_size(width, height):
    """In bytes. A BC7 block is 16 bytes for 4 x 4 texels."""
    return max((width + 3) // 4, 1) * max((height + 3) // 4, 1) * 16


def compress(images):
    """The levels of a texture in BC7, one after the other."""
    encoder = os.environ.get("NVCOMPRESS") or shutil.which("nvcompress")
    if encoder is None:
        raise SystemExit("nvcompress was not found: install the NVIDIA Texture Tools or set NVCOMPRESS")
    blocks = []
    with tempfile.TemporaryDirectory() as directory:
        for level, image in enumerate(images):
            source, target = Path(directory) / f"{level}.png", Path(directory) / f"{level}.dds"
            Image.fromarray(image).save(source, compress_level=1)
            alpha = "-alpha" if image.shape[-1] == 4 else "-noalpha"
            command = [encoder, "-silent", "-nomips", "-bc7", alpha, str(source), str(target)]
            subprocess.run(command, check=True, stdout=subprocess.DEVNULL)
            level_blocks = target.read_bytes()[DDS_HEADER_SIZE:]
            expected_size = level_size(image.shape[1], image.shape[0])
            if len(level_blocks) != expected_size:
                raise SystemExit(f"nvcompress wrote {len(level_blocks)} bytes instead of {expected_size}")
            blocks.append(level_blocks)
    return b"".join(blocks)


def halved(values):
    if values.shape[0] > 1:
        values = 0.5 * (values[::2] + values[1::2])
    if values.shape[1] > 1:
        values = 0.5 * (values[:, ::2] + values[:, 1::2])
    return values


def to_linear(srgb):
    return np.where(srgb <= 0.04045, srgb / 12.92, ((srgb + 0.055) / 1.055) ** 2.4)


def to_srgb(linear):
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * np.maximum(linear, 1e-9) ** (1 / 2.4) - 0.055)


def on_8_bits(values):
    return np.round(np.clip(values, 0.0, 1.0) * 255.0).astype(np.uint8)


def levels_of(color_image, normal_image, orm_image):
    """The colour and the surface images of each level, on 8 bits."""
    color = to_linear(color_image.astype(np.float32) / 255.0)
    tilt = (normal_image[..., :2].astype(np.float32) - 128.0) / 127.0
    up = np.sqrt(np.maximum(1.0 - np.sum(tilt * tilt, axis=-1, keepdims=True), 0.0))
    normal = np.concatenate([tilt, up], axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    occlusion, roughness, metallic = np.moveaxis(orm_image.astype(np.float32) / 255.0, 2, 0)
    color_levels, surface_levels = [], []
    while True:
        length = np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-4)
        # A smaller level hides normals that differ: the surface looks rougher instead.
        variance = np.clip((1.0 - length[..., 0]) / length[..., 0], 0.0, 0.5)
        seen_roughness = np.minimum(roughness**4 + variance, 1.0) ** 0.25
        tilt = (normal[..., :2] / length * 127.0 + 128.0) / 255.0
        color_levels.append(on_8_bits(np.dstack([to_srgb(color), occlusion])))
        surface_levels.append(on_8_bits(np.dstack([tilt, seen_roughness, metallic])))
        if color.shape[:2] == (1, 1):
            return color_levels, surface_levels
        color, normal = halved(color), halved(normal)
        occlusion, roughness, metallic = map(halved, (occlusion, roughness, metallic))


def read_image(path, label):
    try:
        with Image.open(path) as image:
            return np.asarray(image.convert("RGB"))
    except (OSError, Image.DecompressionBombError) as error:
        raise SystemExit(f"--{label}: cannot read {path}: {error}") from error


def decoded(blocks, width, height):
    """A single level of BC7 blocks as an RGBA image."""
    header = struct.pack("<4s7I44x", b"DDS ", 124, 0x81007, height, width, len(blocks), 0, 1)
    header += struct.pack("<2I4s5I", 32, 4, b"DX10", 0, 0, 0, 0, 0)
    header += struct.pack("<5I5I", 0x1000, 0, 0, 0, 0, 98, 3, 0, 1, 0)
    return np.asarray(Image.open(io.BytesIO(header + blocks)).convert("RGBA"))


def write_preview(path, folder):
    data = path.read_bytes()
    _, _, width, height = struct.unpack("<4s3I", data[:16])
    texture_size = (len(data) - 16) // 2
    first_level = level_size(width, height)
    color = decoded(data[16 : 16 + first_level], width, height)
    surface = decoded(data[16 + texture_size :][:first_level], width, height)
    folder.mkdir(parents=True, exist_ok=True)
    parts = {
        "color": color[..., :3],
        "occlusion": color[..., 3],
        "normal": np.dstack([surface[..., :2], np.full((height, width), 255, np.uint8)]),
        "roughness": surface[..., 2],
        "metallic": surface[..., 3],
    }
    for part, image in parts.items():
        Image.fromarray(image).save(folder / f"{path.stem}_{part}.png")


def main():
    parser = argparse.ArgumentParser(description="Packs painted textures in a .painted file.")
    parser.add_argument("--color", type=Path, required=True, help="sRGB")
    parser.add_argument("--normal", type=Path, required=True, help="OpenGL convention: green up")
    parser.add_argument("--orm", type=Path, required=True, help="occlusion, roughness, metallic")
    parser.add_argument("--output", type=Path, required=True, help="named after the glTF material")
    parser.add_argument("--preview", type=Path, help="folder for PNG images decoded from the file")
    arguments = parser.parse_args()
    if arguments.output.suffix != ".painted":
        parser.error(f"--output: expected a .painted file, got {arguments.output}")
    images = [read_image(getattr(arguments, label), label) for label in ("color", "normal", "orm")]
    height, width = images[0].shape[:2]
    for label, image in zip(("color", "normal", "orm"), images):
        if image.shape[:2] != (height, width):
            parser.error(f"--{label}: {image.shape[1]} x {image.shape[0]}, but the colour is {width} x {height}")
    for side in (width, height):
        if side & (side - 1) or not SMALLEST_SIDE <= side <= LARGEST_SIDE:
            parser.error(
                f"the images are {width} x {height}: each side must be a power of 2 "
                f"from {SMALLEST_SIDE} to {LARGEST_SIDE}"
            )
    color_levels, surface_levels = levels_of(*images)
    header = struct.pack("<4s3I", b"RLMP", VERSION, width, height)
    data = header + compress(color_levels) + compress(surface_levels)
    arguments.output.parent.mkdir(parents=True, exist_ok=True)
    arguments.output.write_bytes(data)
    if arguments.preview:
        write_preview(arguments.output, arguments.preview)
    print(f"{arguments.output}: {width} x {height}, {len(color_levels)} levels, {len(data) / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
