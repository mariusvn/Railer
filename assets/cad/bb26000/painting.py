"""Paints the outside of the BB 26000 with TextureCraft: `<group>.painted` beside model.glb.

python assets/cad/bb26000/painting.py [DIRECTORY [SCALE]]

Run it after build.py. The colours of the sculpted model are baked by Blender, its relief by TextureCraft, which then
adds the weather. SCALE divides the size of the images, for a
quick look. Needs Blender, TextureCraft, NumPy, SciPy and Pillow. The project stays in
`build/bb26000/texturecraft/locomotive.tcraft`, its script in texturecraft/steps.json.
"""

import json
import os
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, map_coordinates

from build import HERE, PROJECT, WORK, blender, run

TEXTURECRAFT = "C:/Program Files/TextureCraft/texturecraft-cli.exe"
FOLDER = WORK / "texturecraft"
PROJECT_FILE = FOLDER / "locomotive.tcraft"
STEPS = HERE / "texturecraft/steps.json"
GROUPS = json.loads((HERE / "painted_groups.json").read_text(encoding="utf-8"))["groups"]
MESH_MAPS = "normal,worldNormal,ambientOcclusion,curvature,position"
# Shares of the longest side of the locomotive: contact shadows of 35 cm, edges of 5 mm.
OCCLUSION_REACH, EDGE_REACH = 0.02, 0.0003
# Farthest that the sculpted model stands from the one of the game: 28 mm.
RELIEF = 0.0016
GRAIN = np.random.default_rng(26000).random((64, 64, 64)).astype(np.float32)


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
        cells = places / (np.asarray(size, np.float32) / 2**octave) + 17.3 * (octave + 1)
        total = total + map_coordinates(GRAIN, np.moveaxis(cells, -1, 0), order=1, mode="grid-wrap") / 2**octave
        weight += 1 / 2**octave
    return total / weight


def ramp(value, start, end):
    share = np.clip((value - start) / (end - start), 0, 1)
    return share * share * (3 - 2 * share)


def masks_of(group, places, normals):
    """Grey images of what the weather, the brakes and the rails leave, from the place on the locomotive."""
    x, y, z = np.moveaxis(places, -1, 0)
    upright = 1 - np.abs(normals[..., 2])
    streaks = ramp(noise(places, (0.035, 0.035, 2.2)), 0.52, 0.72) * upright
    clouds = ramp(noise(places, 0.55, 4), 0.42, 0.66)
    speckles = ramp(noise(places, 0.012, 2), 0.74, 0.84)
    if group == "nose_painted":
        ahead = ramp(-y, 7.85, 8.1) * ramp(-normals[..., 1], 0.3, 0.7)
        splash = ramp(z, 1.55, 0.75) * (0.35 + 0.65 * clouds)
        return {
            "streaks": streaks * (0.35 + 0.65 * ramp(z, 3.6, 2.4)), "clouds": clouds, "splash": splash,
            "specks": np.maximum(speckles * ahead * ramp(z, 3.5, 1.9), 0), "soot": ramp(normals[..., 2], 0.25, 0.7) * ramp(noise(places, 0.4, 4), 0.32, 0.62),
        }  # fmt: skip
    if group == "body_painted":
        below_grilles = ramp(z, 1.35, 2.2) * ramp(z, 2.32, 2.24) * (((y > -5.87) & (y < -3.73)) | (y > -2.67))
        return {
            "streaks": np.maximum(streaks * 0.55, ramp(noise(places, (0.05, 0.05, 3)), 0.42, 0.66) * below_grilles), "clouds": clouds,
            "splash": ramp(z, 1.75, 1.0) * (0.25 + 0.75 * clouds), "specks": speckles * ramp(z, 1.5, 1.0),
            "soot": ramp(z, 3.3, 3.75) * ramp(noise(places, (0.6, 0.6, 0.3), 4), 0.4, 0.68),
        }  # fmt: skip
    if group == "locomotive_roof_painted":
        flat = ramp(normals[..., 2], 0.5, 0.9)
        return {
            "streaks": streaks, "clouds": clouds, "splash": flat * ramp(noise(places, 0.22, 4), 0.36, 0.6), "specks": speckles * flat,
            "soot": ramp(noise(places, 0.3, 4), 0.5, 0.7) * ramp(np.abs(x), 0.9, 0.2),
        }  # fmt: skip
    if group == "locomotive_bogie_painted":
        along = np.minimum(np.abs(y + 4.847 - 1.4), np.abs(y + 4.847 + 1.4))
        grease = np.exp(-((along / 0.13) ** 2) - ((z - 0.625) / 0.13) ** 2) * ramp(np.abs(x), 1.1, 1.25)
        return {
            "streaks": streaks, "clouds": clouds, "splash": ramp(normals[..., 2], 0.35, 0.8) * (0.4 + 0.6 * clouds), "specks": speckles,
            "soot": np.maximum(grease * ramp(noise(places, 0.06, 3), 0.25, 0.6), 0.8 * ramp(np.abs(x), 0.62, 0.4) * clouds),
        }  # fmt: skip
    radius = np.hypot(y + 6.247, z - 0.625)
    turn = np.stack([np.arctan2(z - 0.625, y + 6.247) * 0.9, radius * 0.25, np.zeros_like(x)], -1)
    web = ramp(radius, 0.16, 0.24) * ramp(radius, 0.6, 0.56)
    return {"streaks": ramp(noise(turn, 0.09, 3), 0.46, 0.68) * web, "clouds": clouds, "splash": web * (0.4 + 0.6 * clouds), "specks": speckles * web, "soot": np.exp(-(((radius - 0.13) / 0.05) ** 2)) * ramp(noise(places, 0.05, 3), 0.3, 0.6)}


def write_masks(group, model, scale):
    """In the texture coordinates of the group."""
    node, pixels, names = GROUPS[group]
    side = pixels // scale
    parts = [(name, corners, coordinates) for name, corners, coordinates in model[node] if name in names]
    corners = np.concatenate([corners for _, corners, _ in parts])
    coordinates = np.concatenate([coordinates for *_, coordinates in parts])
    faces = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    faces /= np.maximum(np.linalg.norm(faces, axis=1, keepdims=True), 1e-12)
    number, places = rasterized(corners, coordinates, side)
    for kind, mask in masks_of(group, places, faces[number].astype(np.float32)).items():
        Image.fromarray((np.clip(mask, 0, 1) * 255).astype(np.uint8)).save(FOLDER / f"{group}_{kind}.png")

# Layers from the bottom to the top: (name, colour, roughness, metallic, opacity, mask), where a mask is an image or a generator.
EDGES = lambda level, contrast=0.5: ("edgeWear", {"wearLevel": level, "wearContrast": contrast, "grungeAmount": 0.7, "grungeScale": 10, "triplanar": True})
CORNERS = lambda level: ("dirt", {"wearLevel": level, "wearContrast": 0.3, "grungeAmount": 0.5, "grungeScale": 8, "triplanar": True})
LAYERS = {
    "nose_painted": [
        ("Faded paint", "#B9A79A", 0.62, 0.0, 0.16, "clouds"), ("Rain streaks", "#4E4942", 0.7, 0.0, 0.2, "streaks"), ("Dust of the track", "#5B4C3C", 0.88, 0.0, 0.5, "splash"),
        ("Soot on the roof", "#3E3B37", 0.9, 0.0, 0.34, "soot"), ("Dirt in the corners", "#2F2A24", 0.9, 0.0, 0.6, CORNERS(0.4)), ("Worn edges", "#8D8B86", 0.42, 0.35, 0.45, EDGES(0.09)),
        ("Insects", "#2B241D", 0.8, 0.0, 0.75, "specks"),
    ],
    "body_painted": [
        ("Faded paint", "#C4BFB4", 0.62, 0.0, 0.14, "clouds"), ("Rain streaks", "#4A443C", 0.75, 0.0, 0.3, "streaks"), ("Dust of the track", "#5E5040", 0.9, 0.0, 0.5, "splash"),
        ("Soot under the roof", "#4C423A", 0.88, 0.0, 0.32, "soot"), ("Dirt in the corners", "#2F2A24", 0.9, 0.0, 0.65, CORNERS(0.4)), ("Worn edges", "#8D8B86", 0.42, 0.35, 0.28, EDGES(0.08)),
        ("Stone chips", "#4B4036", 0.8, 0.0, 0.5, "specks"),
    ],
    "locomotive_roof_painted": [
        ("Bleached dust", "#8C8068", 0.86, 0.15, 0.28, "clouds"), ("Brown dust of the strips", "#5A4A39", 0.86, 0.15, 0.42, "splash"), ("Oil and carbon", "#25211D", 0.6, 0.0, 0.6, "soot"),
        ("Dirt in the corners", "#2A231C", 0.92, 0.0, 0.8, CORNERS(0.48)), ("Bare metal", "#A5A29A", 0.42, 0.8, 0.6, EDGES(0.14)), ("Grains", "#2E241B", 0.9, 0.0, 0.6, "specks"),
    ],
    "locomotive_bogie_painted": [
        ("Paint washed by the rain", "#43403A", 0.66, 0.0, 0.4, "streaks"), ("Blotches of dust", "#6E5C45", 0.96, 0.0, 0.5, "clouds"), ("Dust on the ledges", "#7D6A50", 0.97, 0.0, 0.7, "splash"),
        ("Dark dirt in the corners", "#28211A", 0.92, 0.0, 0.85, CORNERS(0.5)), ("Bare metal", "#77726A", 0.4, 0.85, 0.7, EDGES(0.1)), ("Rust", "#5A3420", 0.92, 0.0, 0.55, "specks"), ("Grease", "#17130F", 0.32, 0.0, 0.9, "soot"),
    ],
    "locomotive_wheel_painted": [
        ("Brake dust", "#4A3527", 0.9, 0.0, 0.75, "splash"), ("Streaks", "#6E6258", 0.7, 0.3, 0.5, "streaks"), ("Dirt in the corners", "#231C16", 0.92, 0.0, 0.7, CORNERS(0.4)),
        ("Rust", "#5A3420", 0.92, 0.0, 0.5, "specks"), ("Grease", "#15110D", 0.35, 0.0, 0.85, "soot"),
    ],
}  # fmt: skip


def painting(group):
    images = ("color", "roughness", "metallic", *dict.fromkeys(mask for *_, mask in LAYERS[group] if isinstance(mask, str)))
    steps = [("resource.import", {"path": (FOLDER / f"{group}_{kind}.png").as_posix()}) for kind in images]
    steps += [("layer.add.fill", {"name": "Plain finishes"})]
    steps += [("layer.fill.set", {"channel": channel, "image": f"{group}_{kind}.png"}) for channel, kind in (("baseColor", "color"), ("roughness", "roughness"), ("metallic", "metallic"))]
    for name, color, roughness, metallic, opacity, mask in LAYERS[group]:
        steps.append(("layer.add.fill", {"name": name, "color": color, "roughness": roughness, "metallic": metallic}))
        steps.append(("layer.blend", {"channel": "all", "opacity": opacity}))
        if isinstance(mask, str):
            steps.append(("mask.add.bitmap", {"image": f"{group}_{mask}.png"}))
        else:
            steps += [("mask.add.black", {}), ("effect.add.generator", {"generator": mask[0], **mask[1]})]
    return steps


def texturecraft(*arguments):
    # Any other backend can block for ever beside Vulkan.
    subprocess.run([TEXTURECRAFT, *map(str, arguments)], cwd=PROJECT, check=True, env=os.environ | {"WGPU_BACKEND": "vulkan"}, stdout=subprocess.DEVNULL, timeout=600)


def texture_sets(mesh):
    data = mesh.read_bytes()
    model = json.loads(data[20 : 20 + int.from_bytes(data[12:16], "little")])
    return [model["materials"][primitive["material"]]["name"] for primitive in model["meshes"][0]["primitives"]]


def pack(textures, names, directory):
    """A `.painted` file for each name, three at a time."""

    def one(name):
        color, normal, others = (textures / f"mesh_{name}_{kind}.png" for kind in ("BaseColor", "Normal", "OcclusionRoughnessMetallic"))
        run(sys.executable, PROJECT / "assets/materials/pack_painted.py", "--color", color, "--normal", normal, "--orm", others, "--output", directory / f"{name}.painted")

    with ThreadPoolExecutor(3) as pool:
        list(pool.map(one, names))


def main():
    directory = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/bb26000"
    scale = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    FOLDER.mkdir(parents=True, exist_ok=True)
    mesh, source = FOLDER / "locomotive.glb", WORK / "finishes.glb"
    model = read_model(source)
    with ThreadPoolExecutor() as pool:
        steps = [pool.submit(write_masks, group, model, scale) for group in GROUPS]
        steps.append(pool.submit(blender, HERE / "paint_mesh.py", source, mesh))
        steps.append(pool.submit(blender, HERE / "bake_finishes.py", source, PROJECT / "build/cad/bb26000_sculpted.glb", FOLDER, scale))
        for step in steps:
            step.result()
    PROJECT_FILE.unlink(missing_ok=True)
    texturecraft("new", mesh, PROJECT_FILE, "--resolution", 1024)
    names = texture_sets(mesh)
    size = lambda name: GROUPS[name][1] // scale if name in GROUPS else 128
    steps = [("textureSet.resolution", {"ts": index, "resolution": size(name)}) for index, name in enumerate(names)]
    steps.append(("bake.highPoly.add", {"path": (FOLDER / "sculpted.glb").as_posix()}))
    steps.append(("bake.settings", {"ts": "all", "antialiasing": 2, "maxFrontal": RELIEF, "maxRear": RELIEF, "ao": {"rays": 96, "maxDistance": OCCLUSION_REACH}, "patch": {"maps": {"curvature": {"parameters": {"mesh": {"sampling_radius": EDGE_REACH}}}}}}))
    steps += [("bake.settings", {"ts": index, "exactTargets": True, "resolution": size(name)}) for index, name in enumerate(names)]
    script = lambda items: json.dumps({"open": str(PROJECT_FILE.relative_to(PROJECT).as_posix()), "steps": [{"id": key, "params": value} for key, value in items], "save": str(PROJECT_FILE.relative_to(PROJECT).as_posix())}, indent=1)
    setup = FOLDER / "setup.json"
    setup.write_text(script(steps), encoding="utf-8")
    texturecraft("batch", setup, "--in-place")
    texturecraft("bake", PROJECT_FILE, "--maps", MESH_MAPS, "--in-place")
    steps = []
    for index, name in enumerate(names):
        if name in GROUPS:
            steps += [("textureSet.select", {"ts": index}), *painting(name)]
    STEPS.parent.mkdir(exist_ok=True)
    STEPS.write_text(script(steps).replace(PROJECT.as_posix() + "/", "") + "\n", encoding="utf-8", newline="\n")
    texturecraft("batch", STEPS, "--in-place")
    texturecraft("export", PROJECT_FILE, FOLDER / "textures", "--preset", "glTF PBR Metal Roughness", "--padding", "infinite")
    pack(FOLDER / "textures", GROUPS, directory)


if __name__ == "__main__":
    main()
