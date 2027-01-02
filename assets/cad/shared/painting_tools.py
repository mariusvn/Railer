"""What the scripts that paint a vehicle with TextureCraft share: reading a model, places and noise in its texture
coordinates, running the program, packing its images. Plain Python: NumPy, SciPy and Pillow."""

import json
import os
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from scipy.ndimage import distance_transform_edt, map_coordinates

sys.path.insert(0, str(Path(__file__).resolve().parent))
from one_at_a_time import graphics_card  # noqa: E402

PROJECT = Path(__file__).resolve().parents[3]
TEXTURECRAFT = "C:/Program Files/TextureCraft/texturecraft-cli.exe"
GRAIN = np.random.default_rng(26000).random((64, 64, 64)).astype(np.float32)
EDGES = lambda level, contrast=0.5: ("edgeWear", {"wearLevel": level, "wearContrast": contrast, "grungeAmount": 0.7, "grungeScale": 10, "triplanar": True})
CORNERS = lambda level: ("dirt", {"wearLevel": level, "wearContrast": 0.3, "grungeAmount": 0.5, "grungeScale": 8, "triplanar": True})


def read_model(path):
    """For each node: (material, corners, texture coordinates) of its primitives, in metres: x left, y rear, z up."""
    data = path.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    model, blob = json.loads(data[20 : 20 + length]), data[28 + length :]

    def values(index):
        accessor = model["accessors"][index]
        view = model["bufferViews"][accessor["bufferView"]]
        count = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[accessor["type"]]
        kind = {5126: "<f4", 5123: "<u2", 5125: "<u4", 5121: "u1"}[accessor["componentType"]]
        return np.frombuffer(blob, kind, accessor["count"] * count, view.get("byteOffset", 0) + accessor.get("byteOffset", 0)).reshape(-1, count)

    parents = {child: index for index, node in enumerate(model["nodes"]) for child in node.get("children", ())}
    result = {}
    for index, node in enumerate(model["nodes"]):
        if "mesh" not in node:
            continue
        place, above = np.zeros(3), index
        while above is not None:
            place = place + np.array(model["nodes"][above].get("translation", (0, 0, 0)))
            above = parents.get(above)
        rows = []
        for primitive in model["meshes"][node["mesh"]]["primitives"]:
            order, attributes = values(primitive["indices"]).ravel(), primitive["attributes"]
            corners = values(attributes["POSITION"])[order].reshape(-1, 3, 3) + place
            corners = np.stack([corners[..., 0], -corners[..., 2], corners[..., 1]], -1).astype(np.float32)
            coordinates = values(attributes["TEXCOORD_0"])[order].reshape(-1, 3, 2) if "TEXCOORD_0" in attributes else None
            rows.append((model["materials"][primitive["material"]]["name"], corners, coordinates))
        result[node["name"]] = rows
    return result


def stretched_share(path, limit=1.8):
    """Share of the painted surface of each node whose texture is longer one way than the other, above `limit` times."""
    result = {}
    for node, rows in read_model(path).items():
        total = bad = 0
        for _, corners, coordinates in rows:
            if coordinates is None:
                continue
            first, second = corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]
            normal = np.cross(first, second)
            size = np.linalg.norm(normal, axis=1)
            across = first / np.maximum(np.linalg.norm(first, axis=1, keepdims=True), 1e-9)
            up = np.cross(normal / np.maximum(size[:, None], 1e-12), across)
            flat = np.stack([np.stack([(edge * axis).sum(1) for edge in (first, second)], -1) for axis in (across, up)], 1)
            drawn = np.stack([coordinates[:, 1] - coordinates[:, 0], coordinates[:, 2] - coordinates[:, 0]], -1)
            kept = size > 1e-5
            values = np.linalg.svd(drawn[kept].astype(float) @ np.linalg.inv(flat[kept].astype(float)), compute_uv=False)
            total += size[kept].sum()
            bad += size[kept][values[:, 0] > limit * np.maximum(values[:, 1], 1e-9)].sum()
        result[node] = bad / max(total, 1e-9)
    return result


def rasterized(corners, coordinates, side):
    """Number of the triangle and place of every texel. Those between the islands take the nearest one."""
    number = np.full((side, side), -1, np.int32)
    places = np.zeros((side, side, 3), np.float32)
    for index, (triangle, row) in enumerate(zip(corners, coordinates * side - 0.5)):
        low = np.maximum(np.floor(row.min(0)).astype(int), 0)
        high = np.minimum(np.ceil(row.max(0)).astype(int) + 1, side)
        (ax, ay), (bx, by), (cx, cy) = row
        area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
        if abs(area) < 1e-9 or (high <= low).any():
            continue
        columns, rows = np.meshgrid(np.arange(low[0], high[0]), np.arange(low[1], high[1]))
        second = ((columns - ax) * (cy - ay) - (cx - ax) * (rows - ay)) / area
        third = ((bx - ax) * (rows - ay) - (columns - ax) * (by - ay)) / area
        inside = (second > -0.02) & (third > -0.02) & (second + third < 1.02)
        weights = np.stack([1 - second - third, second, third], -1)[inside]
        places[rows[inside], columns[inside]] = weights @ triangle
        number[rows[inside], columns[inside]] = index
    nearest = distance_transform_edt(number < 0, return_distances=False, return_indices=True)
    return number[tuple(nearest)], places[tuple(nearest)]


def noise(places, size, octaves=3):
    """From 0 to 1, in clouds of about `size` metres (a number, or one for each axis)."""
    total, weight = 0, 0
    for octave in range(octaves):
        cells = (places / (np.asarray(size, np.float32) / 2**octave)).astype(np.float32) + np.float32(17.3 * (octave + 1))
        total = total + map_coordinates(GRAIN, np.moveaxis(cells, -1, 0), order=1, mode="grid-wrap") / 2**octave
        weight += 1 / 2**octave
    return total / weight


def ramp(value, start, end):
    share = np.clip((value - start) / (end - start), 0, 1)
    return share * share * (3 - 2 * share)


def texturecraft(*arguments):
    # Any other backend can block for ever beside Vulkan.
    with graphics_card():
        subprocess.run([TEXTURECRAFT, *map(str, arguments)], cwd=PROJECT, check=True, env=os.environ | {"WGPU_BACKEND": "vulkan"}, stdout=subprocess.DEVNULL, timeout=600)


def texture_sets(mesh):
    data = mesh.read_bytes()
    model = json.loads(data[20 : 20 + int.from_bytes(data[12:16], "little")])
    return [model["materials"][primitive["material"]]["name"] for primitive in model["meshes"][0]["primitives"]]


def pack(textures, names, directory):
    """A `.painted` file for each name, three at a time."""

    def one(name):
        color, normal, others = (textures / f"mesh_{name}_{kind}.png" for kind in ("BaseColor", "Normal", "OcclusionRoughnessMetallic"))
        subprocess.run([sys.executable, PROJECT / "assets/materials/pack_painted.py", "--color", color, "--normal", normal, "--orm", others, "--output", directory / f"{name}.painted"], check=True)

    with ThreadPoolExecutor(3) as pool:
        list(pool.map(one, names))
