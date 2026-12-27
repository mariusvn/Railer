"""Draws the ground materials and the ballast stones into content-packs/materials/.

    uv run --with numpy --with scipy --with pillow assets/materials/generate.py

Always gives the same images. Needs the NVIDIA Texture Tools for the BC7 compression: `nvcompress` in
the PATH, or its full path in the NVCOMPRESS variable. `--preview FOLDER` also writes PNG images.

Each `<name>.material` holds, in little-endian: `RLMT`, the version and the side in texels on 4 bytes
each, then two BC7 textures with all their levels, from the largest to 1 texel:
- colour in sRGB, and the height from 0 to 1 in the alpha;
- normal towards +u and +v from 0 to 1, then the roughness.
Materials are periodic by construction. Their real size is in shaders/ground_materials.wgsl.
"""

import argparse
import os
import shutil
import struct
import subprocess
import tempfile
import zlib
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.spatial import ConvexHull, cKDTree

SIDE = 1024
VERSION = 1
DDS_HEADER_SIZE = 148
OUTPUT_DIRECTORY = Path(__file__).resolve().parents[2] / "content-packs" / "materials"

materials = {}


def material(period_metres, relief_metres):
    """`relief_metres` is the difference between the heights 0 and 1."""

    def register(draw):
        materials[draw.__name__] = (draw, period_metres, relief_metres)
        return draw

    return register


def smooth_step(start, end, value):
    progress = np.clip((value - start) / (end - start), 0.0, 1.0)
    return progress * progress * (3.0 - 2.0 * progress)


def mix(first, second, share):
    share = np.asarray(share)
    if share.ndim == 2:
        share = share[..., None]
    return np.asarray(first) * (1.0 - share) + np.asarray(second) * share


def noise(random, coarsest, finest, falloff=1.0):
    """Periodic noise from 0 to 1, mostly between 0.2 and 0.8. Sizes are in cells per side."""
    frequency_u = np.fft.rfftfreq(SIDE, 1.0 / SIDE)
    frequency_v = np.fft.fftfreq(SIDE, 1.0 / SIDE)[:, None]
    frequency = np.maximum(np.hypot(frequency_u, frequency_v), 0.5)
    band = 1.0 / (1.0 + (coarsest / frequency) ** 8) / (1.0 + (frequency / finest) ** 8)
    spectrum = np.fft.rfft2(random.standard_normal((SIDE, SIDE))) * band / frequency**falloff
    spectrum[0, 0] = 0.0
    values = np.fft.irfft2(spectrum, (SIDE, SIDE))
    return np.clip(0.5 + 0.18 * values / values.std(), 0.0, 1.0)


def cells(random, count, distortion=0.0):
    """Distance to the edge between the two nearest points, in periods, and the nearest point."""
    points = random.random((count, 2))
    axis = (np.arange(SIDE) + 0.5) / SIDE
    u, v = np.meshgrid(axis, axis)
    if distortion > 0.0:
        u = u + (noise(random, 6, 60) - 0.5) * distortion
        v = v + (noise(random, 6, 60) - 0.5) * distortion
    places = np.stack([u, v], axis=-1).reshape(-1, 2) % 1.0
    distances, nearest = cKDTree(points, boxsize=1.0).query(places, k=2, workers=-1)
    shape = (SIDE, SIDE)
    return ((distances[:, 1] - distances[:, 0]) * 0.5).reshape(shape), nearest[:, 0].reshape(shape)


def scatter_stones(random, count, sizes, height, flatness=0.7, bury=0.35):
    """Lays angular stones on `height`, all in periods. Returns the new height, and the number of the
    stone seen at each texel, or -1."""
    height = height.copy()
    owner = np.full((SIDE, SIDE), -1)
    for stone in range(count):
        radius = 0.5 * random.uniform(*sizes)
        reach = int(np.ceil(radius * 1.5 * SIDE))
        column, row = random.integers(0, SIDE, 2)
        offsets = np.arange(-reach, reach + 1)
        x, y = np.meshgrid(offsets / SIDE / radius, offsets / SIDE / radius)
        angle = random.uniform(0.0, np.pi)
        x, y = x * np.cos(angle) + y * np.sin(angle), y * np.cos(angle) - x * np.sin(angle)
        y = y * random.uniform(1.0, 1.5)
        # Broken rock is the inside of a few planes around a ball.
        facet_angles = np.arange(7) * 2.0 * np.pi / 7.0 + random.uniform(-0.4, 0.4, 7)
        steepness = random.uniform(1.2, 3.5, 7)
        distances = random.uniform(0.75, 1.05, 7)
        top = 0.75 + random.uniform(-0.25, 0.25) * x + random.uniform(-0.25, 0.25) * y
        for facet in range(7):
            across = x * np.cos(facet_angles[facet]) + y * np.sin(facet_angles[facet])
            top = np.minimum(top, (distances[facet] - across) * steepness[facet])
        rows = ((row + offsets) % SIDE)[:, None]
        columns = ((column + offsets) % SIDE)[None, :]
        base = np.median(height[rows, columns]) - bury * radius * flatness
        top = np.where(top > 0.0, base + top * radius * flatness, -np.inf)
        seen = top > height[rows, columns]
        height[rows, columns] = np.where(seen, top, height[rows, columns])
        owner[rows, columns] = np.where(seen, stone, owner[rows, columns])
    return height, owner


def draw_strokes(random, count, length, width, curl):
    """Thin blades lying on one another. Returns their height from 0 to 1 and their number, or -1."""
    steps = max(int(length * SIDE * 1.4), 2)
    order = np.linspace(0.0, 1.0, count)
    heading = random.uniform(0.0, 2.0 * np.pi, count)
    turn = random.normal(0.0, curl, count)
    lengths = length * random.uniform(0.5, 1.0, count)
    height = np.zeros((SIDE, SIDE))
    owner = np.full((SIDE, SIDE), -1)
    u, v = random.random((2, count))
    for step in range(steps):
        progress = step / steps
        angle = heading + turn * progress
        u += np.cos(angle) * lengths / steps
        v += np.sin(angle) * lengths / steps
        half_width = width * (1.0 - 0.8 * progress)
        for side in (-1, 0, 1):
            column = ((u - np.sin(angle) * half_width * side) * SIDE).astype(int) % SIDE
            row = ((v + np.cos(angle) * half_width * side) * SIDE).astype(int) % SIDE
            top = 0.25 + 0.75 * order - 0.05 * abs(side)
            higher = top > height[row, column]
            # The strokes are sorted, so that the highest one is written last.
            height[row[higher], column[higher]] = top[higher]
            owner[row[higher], column[higher]] = np.flatnonzero(higher)
    return height, owner


def blurred(values, texels):
    frequency_u = np.fft.rfftfreq(SIDE)
    frequency_v = np.fft.fftfreq(SIDE)[:, None]
    falloff = np.exp(-2.0 * (np.pi * texels) ** 2 * (frequency_u**2 + frequency_v**2))
    return np.fft.irfft2(np.fft.rfft2(values) * falloff, (SIDE, SIDE))


def spread(height):
    """From 0 to 1, and the difference between both in periods."""
    return (height - height.min()) / np.ptp(height)


def hollows(height, texels, strength):
    """How much of the sky a hollow sees. The renderer has no occlusion for details this small."""
    return np.clip(1.0 + (height - blurred(height, texels)) * strength, 0.3, 1.15)[..., None]


def with_average(color, average):
    """Only the ratio between texels is drawn, the average is the one measured or published."""
    return np.clip(color * np.asarray(average) / color.mean(axis=(0, 1)), 0.0, 1.0)


def stone_colors(random, owner, palette, variation):
    count = owner.max() + 2
    chosen = np.asarray(palette)[random.integers(0, len(palette), count)]
    shades = random.lognormal(0.0, variation, (count, 1))
    return (chosen * shades)[owner]


# Linear colours. Averages are measured on the orthophoto of the line once corrected, or estimated
# from the photos in REFERENCES.md.


@material(2.0, 0.07)
def ballast(random):
    height = 0.004 * noise(random, 8, 60)
    owner = np.full((SIDE, SIDE), -1)
    for layer in range(3):
        height, seen = scatter_stones(random, 6000, (0.015, 0.031), height, 0.8, 0.55)
        owner = np.where(seen >= 0, seen + layer * 6000, owner)
    palette = [(0.20, 0.20, 0.20), (0.15, 0.155, 0.16), (0.27, 0.26, 0.24), (0.22, 0.19, 0.16)]
    height = spread(height)
    grain = noise(random, 90, 400, 0.3)
    color = stone_colors(random, owner, palette, 0.28) * (0.75 + 0.5 * grain)[..., None]
    color *= hollows(height, 9.0, 2.6) * (0.55 + 0.45 * smooth_step(0.25, 0.6, height))[..., None]
    return with_average(color, (0.165, 0.158, 0.146)), height, 0.86 + 0.1 * grain


@material(1.0, 0.004)
def concrete_sleeper(random):
    pores = smooth_step(0.86, 0.98, noise(random, 20, 200, 0.9))
    stains = noise(random, 2, 30, 1.2)
    grain = noise(random, 150, 500, 0.0)
    height = np.clip(0.75 + 0.2 * (grain - 0.5) - 0.7 * pores, 0.0, 1.0)
    color = mix((0.41, 0.37, 0.315), (0.30, 0.27, 0.225), smooth_step(0.3, 0.9, stains))
    color = color * (0.85 + 0.3 * grain - 0.35 * pores)[..., None]
    return with_average(color, (0.36, 0.325, 0.275)), height, 0.84 + 0.12 * grain


@material(5.0, 0.002)
def rail(random):
    """Multiplies the colour of the steel, given in track_mesh.rs, and is 0.6 on average. u goes around
    the rail, from one foot to the other through the top. v goes along it."""
    from_top = np.abs((np.arange(SIDE) + 0.5) / SIDE - 0.5) * 2.0
    # The texture covers 9 times more metres along the rail than around it.
    along = np.arange(SIDE) * 8 % SIDE
    grain = noise(random, 40, 400, 0.4)
    patches = smooth_step(0.3, 0.7, noise(random, 3, 60)[along])
    rust = mix((1.25, 1.18, 1.0), (0.68, 0.75, 0.84), patches) * (0.7 + 0.6 * grain)[..., None]
    # Only slow changes along the rail are kept, which leaves the marks of the wheels.
    spectrum = np.fft.rfft(noise(random, 3, 200, 0.8), axis=0)
    spectrum[6:] = 0.0
    polished = np.ones(3) * (0.86 + 0.28 * np.fft.irfft(spectrum, SIDE, axis=0))[..., None]
    # The wheels do not reach the edges of the head: its steel turns brown there.
    edge = 0.14 + 0.03 * (noise(random, 4, 80)[along] - 0.5)
    brown = 0.75 * smooth_step(edge - 0.015, edge + 0.015, from_top)
    head = polished * mix((1.0, 1.0, 1.0), (0.45, 0.30, 0.2), brown)
    is_head = from_top < 0.161
    color = np.empty((SIDE, SIDE, 3))
    for part, source in ((is_head, head), (~is_head, rust)):
        color[:, part] = with_average(source[:, part], (0.6, 0.6, 0.6))
    return color, 0.5 + 0.4 * (grain - 0.5), np.full((SIDE, SIDE), 0.85)


@material(2.5, 0.06)
def dry_grass(random):
    soil = noise(random, 4, 120)
    lying, owner = draw_strokes(random, 26000, 0.075, 0.0010, 1.2)
    tufts = smooth_step(0.42, 0.62, noise(random, 5, 24))
    height = np.maximum(0.25 * soil, lying * (0.45 + 0.55 * tufts))
    is_blade = height > 0.25 * soil
    palette = [(0.36, 0.30, 0.17), (0.28, 0.24, 0.13), (0.42, 0.36, 0.22), (0.17, 0.19, 0.08), (0.12, 0.15, 0.055)]
    ground = mix((0.20, 0.15, 0.10), (0.27, 0.21, 0.15), soil)
    color = np.where(is_blade[..., None], stone_colors(random, owner, palette, 0.2), ground)
    color = color * hollows(height, 5.0, 1.1)
    height = blurred(height, 0.7).clip(0.0, 1.0)
    return with_average(color, (0.165, 0.147, 0.085)), height, np.full((SIDE, SIDE), 0.92)


@material(4.0, 0.08)
def garrigue_soil(random):
    ground = 0.012 * noise(random, 3, 200, 1.9)
    height, owner = scatter_stones(random, 6000, (0.003, 0.012), ground, 0.5, 0.5)
    height, large_owner = scatter_stones(random, 90, (0.018, 0.05), height, 0.45, 0.6)
    owner = np.where(large_owner >= 0, large_owner, owner)
    grain = noise(random, 80, 400, 0.3)
    earth = mix((0.30, 0.155, 0.085), (0.22, 0.14, 0.09), noise(random, 3, 40))
    palette = [(0.37, 0.33, 0.28), (0.31, 0.27, 0.23), (0.32, 0.23, 0.17), (0.28, 0.17, 0.11)]
    color = np.where((owner >= 0)[..., None], stone_colors(random, owner, palette, 0.12), earth)
    height = spread(height)
    color = color * (0.75 + 0.5 * grain)[..., None] * hollows(height, 8.0, 2.0)
    return with_average(color, (0.27, 0.19, 0.13)), height, 0.9 + 0.08 * grain


@material(5.0, 0.22)
def limestone(random):
    to_large_edge, large = cells(random, 26, 0.025)
    to_small_edge, small = cells(random, 260, 0.012)
    level = random.random(26)[large] * 0.55 + random.random(260)[small] * 0.18
    width = 0.0015 + 0.010 * smooth_step(0.4, 0.8, noise(random, 3, 20))
    cracks = smooth_step(0.0, width, to_large_edge) * (0.75 + 0.25 * smooth_step(0.0, 0.4 * width, to_small_edge))
    grain = noise(random, 30, 500, 0.7)
    height = (0.2 + level + 0.12 * (noise(random, 3, 60) - 0.5) + 0.06 * (grain - 0.5)) * cracks
    height = blurred(height, 1.2).clip(0.0, 1.0)
    lichen = smooth_step(0.52, 0.68, noise(random, 6, 90)) * 0.6
    color = mix((0.44, 0.42, 0.38), (0.20, 0.195, 0.18), lichen) * (0.8 + 0.4 * grain)[..., None]
    color = mix((0.16, 0.12, 0.085), color, cracks)
    return with_average(color, (0.33, 0.31, 0.275)), height, 0.85 + 0.1 * grain


@material(2.0, 0.03)
def sand(random):
    ripples = noise(random, 3, 14, 0.5)
    grain = noise(random, 200, 500, 0.0)
    height, shells = scatter_stones(random, 260, (0.003, 0.009), 0.012 * ripples, 0.35, 0.4)
    color = mix((0.42, 0.355, 0.265), (0.36, 0.30, 0.215), ripples) * (0.8 + 0.4 * grain)[..., None]
    color = np.where((shells >= 0)[..., None], (0.55, 0.50, 0.43), color)
    return with_average(color, (0.40, 0.34, 0.25)), spread(height), 0.88 + 0.1 * grain


@material(5.0, 0.06)
def salt_marsh(random):
    to_edge, plate = cells(random, 1500, 0.02)
    crust = smooth_step(0.55, 0.72, noise(random, 3, 30))
    plants, owner = draw_strokes(random, 16000, 0.02, 0.0012, 0.8)
    growth = smooth_step(0.50, 0.60, noise(random, 4, 26))
    plants = plants * growth
    cracks = smooth_step(0.0, 0.0022, to_edge)
    mud = (0.30 + 0.12 * random.random(1500)[plate]) * (0.35 + 0.65 * cracks)
    height = np.maximum(mud, plants)
    grain = noise(random, 100, 500, 0.3)
    color = mix((0.16, 0.14, 0.11), (0.40, 0.385, 0.345), crust * cracks) * (0.8 + 0.4 * grain)[..., None]
    palette = [(0.09, 0.12, 0.045), (0.13, 0.13, 0.06), (0.19, 0.075, 0.05), (0.07, 0.10, 0.05)]
    is_plant = plants > mud
    color = np.where(is_plant[..., None], stone_colors(random, owner, palette, 0.2), color)
    color = color * hollows(height, 5.0, 1.0)
    return with_average(color, (0.155, 0.142, 0.108)), height, 0.75 + 0.2 * growth


@material(4.0, 0.10)
def field_soil(random):
    ground = 0.018 * noise(random, 4, 120, 2.0)
    height, owner = scatter_stones(random, 9000, (0.004, 0.018), ground, 0.6, 0.6)
    grain = noise(random, 60, 500, 0.4)
    color = mix((0.31, 0.235, 0.165), (0.21, 0.155, 0.105), noise(random, 2, 40))
    shades = random.lognormal(0.0, 0.1, owner.max() + 2)[owner]
    height = spread(height)
    color = color * (shades * (0.75 + 0.5 * grain))[..., None] * hollows(height, 8.0, 1.8)
    return with_average(color, (0.265, 0.205, 0.145)), height, 0.92 + 0.06 * grain


@material(2.0, 0.03)
def gravel_path(random):
    ground = 0.004 * noise(random, 4, 60, 2.0)
    height, owner = scatter_stones(random, 24000, (0.004, 0.012), ground, 0.7, 0.5)
    dust = smooth_step(0.4, 0.75, noise(random, 4, 60)) * 0.5
    palette = [(0.32, 0.30, 0.27), (0.22, 0.21, 0.195), (0.40, 0.37, 0.32), (0.27, 0.23, 0.18)]
    height = spread(height)
    color = stone_colors(random, owner, palette, 0.15) * hollows(height, 5.0, 2.2)
    color = mix(color, (0.33, 0.285, 0.225), dust)
    return with_average(color, (0.27, 0.245, 0.205)), height * (1.0 - 0.4 * dust), 0.9 + 0.05 * dust


@material(2.5, 0.008)
def asphalt(random):
    to_edge, chip = cells(random, 40000)
    shades = random.lognormal(0.0, 0.32, 40000)[chip]
    worn = noise(random, 2, 20)
    chips = smooth_step(0.0, 0.0012, to_edge)
    height = 0.3 + 0.6 * chips * (0.6 + 0.4 * random.random(40000)[chip])
    color = mix((0.06, 0.06, 0.06), (0.16, 0.155, 0.15), chips) * (shades * (0.8 + 0.4 * worn))[..., None]
    return with_average(color, (0.125, 0.122, 0.118)), height, 0.78 + 0.1 * chips


@material(5.0, 0.12)
def water_ripples(random):
    """Only its normal is used: waves in every direction, most of them along v."""
    axis = 2.0 * np.pi * (np.arange(SIDE) + 0.5) / SIDE
    u, v = np.meshgrid(axis, axis)
    height = np.zeros((SIDE, SIDE))
    for _ in range(90):
        waves = 4.0 * 2.0 ** random.uniform(0.0, 3.6)
        heading = random.normal(0.5 * np.pi, 0.7)
        phase = random.uniform(0.0, 2.0 * np.pi)
        height += np.sin(round(waves * np.cos(heading)) * u + round(waves * np.sin(heading)) * v + phase) / waves
    return np.full((SIDE, SIDE, 3), 0.02), spread(height), np.full((SIDE, SIDE), 0.05)


def surface_normals(height, period_metres, relief_metres):
    to_slope = relief_metres * SIDE / (2.0 * period_metres)
    slope_u = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * to_slope
    slope_v = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * to_slope
    normal = np.stack([-slope_u, -slope_v, np.ones_like(height)], axis=-1)
    return normal / np.linalg.norm(normal, axis=-1, keepdims=True)


def halved(values):
    return 0.25 * (values[::2, ::2] + values[1::2, ::2] + values[::2, 1::2] + values[1::2, 1::2])


def to_srgb(linear):
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * np.maximum(linear, 1e-9) ** (1 / 2.4) - 0.055)


def images_of(name):
    """The colour and the surface images of each level, on 8 bits."""
    draw, period_metres, relief_metres = materials[name]
    color, height, roughness = draw(np.random.default_rng(zlib.crc32(name.encode())))
    normal = surface_normals(height, period_metres, relief_metres)
    color_images, surface_images = [], []
    while True:
        length = np.linalg.norm(normal, axis=-1, keepdims=True)
        # A smaller level hides normals that differ: the surface looks rougher instead.
        variance = np.minimum((1.0 - length[..., 0]) / length[..., 0], 0.5)
        seen_roughness = np.minimum(np.clip(roughness, 0.0, 1.0) ** 4 + variance, 1.0) ** 0.25
        surface = np.concatenate([normal[..., :2] / length * 0.5 + 0.5, seen_roughness[..., None]], axis=-1)
        color_image = np.concatenate([to_srgb(np.clip(color, 0.0, 1.0)), height[..., None]], axis=-1)
        color_images.append(np.round(color_image * 255.0).astype(np.uint8))
        surface_images.append(np.round(surface * 255.0).astype(np.uint8))
        if len(color) == 1:
            return color_images, surface_images
        color, height, normal, roughness = map(halved, (color, height, normal, roughness))


def compress(images, directory):
    """All the images in BC7, one after the other."""
    encoder = os.environ.get("NVCOMPRESS") or shutil.which("nvcompress")
    if encoder is None:
        raise SystemExit("nvcompress was not found: install the NVIDIA Texture Tools or set NVCOMPRESS")
    blocks = b""
    for level, image in enumerate(images):
        source, target = directory / f"{level}.png", directory / f"{level}.dds"
        Image.fromarray(image).save(source)
        alpha = "-alpha" if image.shape[-1] == 4 else "-noalpha"
        command = [encoder, "-silent", "-nomips", "-bc7", alpha, str(source), str(target)]
        subprocess.run(command, check=True, stdout=subprocess.DEVNULL)
        level_blocks = target.read_bytes()[DDS_HEADER_SIZE:]
        expected_size = max(len(image) // 4, 1) ** 2 * 16
        if len(level_blocks) != expected_size:
            raise SystemExit(f"nvcompress wrote {len(level_blocks)} bytes instead of {expected_size}")
        blocks += level_blocks
    return blocks


def write_stones(path):
    """A few broken stones, as convex hulls that fit in a ball of radius 1. Y is up."""
    random = np.random.default_rng(zlib.crc32(b"stones"))
    lines = ["// Written by assets/materials/generate.py.", "["]
    for _ in range(6):
        directions = random.standard_normal((11, 3))
        points = directions / np.linalg.norm(directions, axis=1, keepdims=True)
        points *= random.uniform(0.8, 1.0, (11, 1)) * np.asarray((1.0, random.uniform(0.55, 0.7), 0.78))
        hull = ConvexHull(points)
        kept = {point: index for index, point in enumerate(hull.vertices)}
        triangles = []
        for triangle, plane in zip(hull.simplices, hull.equations):
            first, second, third = points[triangle]
            is_outward = np.dot(np.cross(second - first, third - first), plane[:3]) > 0.0
            triangles.append([kept[point] for point in (triangle if is_outward else triangle[::-1])])
        point_list = ", ".join("({:.3f}, {:.3f}, {:.3f})".format(*points[point]) for point in hull.vertices)
        triangle_list = ", ".join("({}, {}, {})".format(*triangle) for triangle in triangles)
        lines += ["    (", f"        points: [{point_list}],", f"        triangles: [{triangle_list}],", "    ),"]
    path.write_text("\n".join([*lines, "]", ""]), encoding="utf-8", newline="\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("names", nargs="*", help="materials to draw, all of them by default")
    parser.add_argument("--preview", type=Path)
    arguments = parser.parse_args()
    OUTPUT_DIRECTORY.mkdir(parents=True, exist_ok=True)
    write_stones(OUTPUT_DIRECTORY / "ballast_stones.ron")
    for name in arguments.names or materials:
        color_images, surface_images = images_of(name)
        if arguments.preview:
            arguments.preview.mkdir(parents=True, exist_ok=True)
            Image.fromarray(color_images[0][..., :3]).save(arguments.preview / f"{name}_color.png")
            Image.fromarray(surface_images[0]).save(arguments.preview / f"{name}_surface.png")
        with tempfile.TemporaryDirectory() as directory:
            blocks = compress(color_images, Path(directory)) + compress(surface_images, Path(directory))
        header = struct.pack("<4sII", b"RLMT", VERSION, SIDE)
        (OUTPUT_DIRECTORY / f"{name}.material").write_bytes(header + blocks)
        average = color_images[-1][0, 0]
        print(f"{name}: average colour {tuple(int(value) for value in average[:3])}, height {average[3] / 255:.2f}")


if __name__ == "__main__":
    main()
