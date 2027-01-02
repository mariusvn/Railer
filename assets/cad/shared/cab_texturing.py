"""Paints the finishes of a cab with TextureCraft: `<material>.painted` beside cab.glb. See assets/cad/bb63500/cab_painting.py."""

import json
import os
import shutil
import sys
from concurrent.futures import ProcessPoolExecutor
from contextlib import nullcontext
from pathlib import Path

SHARED = Path(__file__).resolve().parent
PROJECT = SHARED.parents[2]
sys.path[:0] = [str(PROJECT / "assets/cad/freight_wagons"), str(SHARED)]

import numpy as np  # noqa: E402
from PIL import Image  # noqa: E402

from build import blender  # noqa: E402
from one_at_a_time import some_memory  # noqa: E402
from painting_tools import noise, pack, ramp, rasterized, read_model, texture_sets, texturecraft  # noqa: E402

# Shares of the longest side of the cab: contact shadows of 20 cm, edges of 3 mm.
OCCLUSION_REACH, EDGE_REACH = 0.055, 0.0009
DIRT = "#3E372C"
# Read from the bakes, without the grunge of the generators: it is stretched on a long model, into thin dashes.
RELIEF = {"hollows": {"generator": "dirt", "wearLevel": 0.5, "wearContrast": 0.2, "grungeAmount": 0, "triplanar": True}, "sharp": {"generator": "curvature"}}


def normal_map(height, texel):
    """Height in millimetres. Green goes up on the image, as in glTF."""
    rows, columns = np.gradient(height, texel)
    normal = np.stack([-columns, rows, np.ones_like(height)], -1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return ((normal * 0.5 + 0.5) * 255 + 0.5).astype(np.uint8)


def write_images(folder, name, side, corners, coordinates, relief, used):
    _, places = rasterized(corners, coordinates, side)
    area = np.linalg.norm(np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]), axis=1).sum() / 2
    first, second = coordinates[:, 1] - coordinates[:, 0], coordinates[:, 2] - coordinates[:, 0]
    flat = np.abs(first[:, 0] * second[:, 1] - first[:, 1] * second[:, 0]).sum() / 2
    texel = 1000 * (area / (flat * side * side)) ** 0.5
    clouds = ramp(noise(places, 0.16, 4), 0.4, 0.68)
    chips = ramp(noise(places, (0.011, 0.011, 0.016), 3), 0.69, 0.73) * ramp(noise(places, 0.35, 2), 0.52, 0.64)
    save = lambda kind, values: Image.fromarray(np.clip(values, 0, 255).astype(np.uint8)).save(folder / f"{name}_{kind}.png")
    save("normal", normal_map(relief(name, places) - 0.12 * chips, texel))
    save("clouds", clouds * 255)
    save("chips", chips * 255)
    save("nicks", ramp(noise(places, 0.007, 3), 0.6, 0.65) * ramp(noise(places, 0.09, 2), 0.5, 0.6) * 255)
    save("used", used(name, places) * ramp(noise(places, 0.05, 3), 0.25, 0.65) * 255)
    # How uneven the dirt of the hollows and the wear of the edges are: see `relief_masks`.
    save("corners", (0.45 + 0.55 * ramp(noise(places, 0.1, 3), 0.25, 0.7)) * 255)
    # Hands and trousers rub an edge all along: soft and nearly even, never in blots.
    save("edges", (0.45 + 0.55 * ramp(noise(places, 0.3, 2), 0.3, 0.7)) * (0.93 + 0.07 * ramp(noise(places, 0.006, 2), 0.3, 0.65)) * 255)


def relief_masks(folder, name, side, nicked=False):
    """The hollows and the edges of the bakes, times what write_images gave. `nicked`: the edges only show hard, bare nicks."""
    for kind, source, low, high in (("corners", "hollows", 0.08, 0.75), ("edges", "sharp", 0.25, 0.95)):
        relief = np.asarray(Image.open(folder / f"{name}_{source}.png").resize((side, side)), np.float32) / 65535
        uneven = np.asarray(Image.open(folder / f"{name}_{kind}.png"), np.float32)
        if nicked and kind == "edges":
            # Bare paint or metal right on the edge, here and there, over a thin line rubbed smooth.
            uneven = np.asarray(Image.open(folder / f"{name}_nicks.png"), np.float32) + 40
            low, high = 0.8, 1.0
        Image.fromarray((ramp(relief, low, high) * uneven).astype(np.uint8)).save(folder / f"{name}_{kind}.png")


def layers(folder, name, finish, wear):
    colour, metallic, roughness = finish
    tinted = lambda factor: "#" + "".join(f"{min(255, round(int(colour[k : k + 2], 16) * factor)):02X}" for k in (1, 3, 5))
    steps = [("resource.import", {"path": (folder / f"{name}_{kind}.png").as_posix()}) for kind in ("normal", "clouds", "chips", "used", "corners", "edges")]
    steps += [("layer.add.fill", {"name": "Finish", "color": colour, "roughness": roughness, "metallic": metallic}), ("layer.fill.set", {"channel": "normal", "image": f"{name}_normal.png", "normalFormat": "openGl"})]

    def layer(title, paint, rough, opacity, *mask):
        if opacity:
            steps.extend([("layer.add.fill", {"name": title, "color": paint, "roughness": round(rough, 3), "metallic": metallic}), *mask, ("layer.blend", {"channel": "all", "opacity": opacity})])

    bitmap = lambda kind: ("mask.add.bitmap", {"image": f"{name}_{kind}.png"})
    layer("Uneven tone", tinted(0.82), min(1, roughness + 0.1), wear["clouds"], bitmap("clouds"))
    layer("Hands and shoes", wear.get("rubbed") or tinted(0.72), roughness * 0.85, wear["used"], bitmap("used"))
    layer("Dirt in the corners", DIRT, 0.92, wear["corners"], bitmap("corners"))
    layer("Chipped edges", wear["under"], min(1, roughness + 0.15), wear["edges"], bitmap("edges"))
    layer("Chips", wear["under"], min(1, roughness + 0.15), wear.get("chips", 0), bitmap("chips"))
    return steps


def paint_cab(name, directory, materials, painted, wear, relief, used):
    """`painted` gives the side of each texture in pixels. `wear` gives, for each finish, strengths from 0 to 1: clouds (uneven tone),
    corners (dirt), edges, chips, used (hands and shoes), then `under`, the colour below the chips, and if wanted `rubbed`, that of the
    used places, and `nicked`, for a hard paint whose edges lose small chips instead of wearing softly. `relief(finish, places)` is in millimetres, `used(finish, places)` from 0 to 1, for `places` in metres: x left, y rear,
    z up. Both are functions of a module, so that other processes can run them."""
    # PAINT_SCALE=4 in the environment divides the size of the textures, for a quick look.
    scale = int(os.environ.get("PAINT_SCALE", 1))
    painted = {finish: side // scale for finish, side in painted.items()}
    folder = PROJECT / "build" / name / "cab_texturecraft"
    project = folder / "cab.tcraft"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    mesh = folder / "cab_paint.glb"
    parts = {finish: (corners, coordinates) for finish, corners, coordinates in read_model(directory / "cab.glb")["cab"] if finish in painted}
    # NumPy and SciPy crash in threads here. Each process takes about 1.5 GB for a texture of 4096 pixels.
    with nullcontext() if scale > 1 else some_memory(), ProcessPoolExecutor(3) as pool:
        images = [pool.submit(write_images, folder, finish, painted[finish], *shape, relief, used) for finish, shape in parts.items()]
        blender(PROJECT / "assets/cad/z27500/cab_paint_mesh.py", directory / "cab.glb", mesh, *painted)
        for image in images:
            image.result()
    names = []
    size = lambda finish: painted.get(finish, 128)
    place = project.relative_to(PROJECT).as_posix()

    def batch(title, items):
        script = folder / f"{title}.json"
        script.write_text(json.dumps({"open": place, "steps": [{"id": key, "params": value} for key, value in items], "save": place}, indent=1), encoding="utf-8")
        texturecraft("batch", script, "--in-place")

    texturecraft("new", mesh, project, "--resolution", 1024)
    names = texture_sets(mesh)
    steps = [("textureSet.resolution", {"ts": index, "resolution": size(finish)}) for index, finish in enumerate(names)]
    steps.append(("bake.settings", {"ts": "all", "antialiasing": 2, "ao": {"rays": 96, "maxDistance": OCCLUSION_REACH}, "patch": {"maps": {"curvature": {"parameters": {"mesh": {"sampling_radius": EDGE_REACH}}}}}}))
    steps += [("bake.settings", {"ts": index, "exactTargets": True, "resolution": min(2048, size(finish))}) for index, finish in enumerate(names)]
    batch("setup", steps)
    texturecraft("bake", project, "--maps", "normal,worldNormal,ambientOcclusion,curvature,position", "--in-place")
    reading = [("textureSet.select", {"ts": 0})]
    for index, finish in enumerate(names):
        if finish in painted:
            reading.append(("textureSet.select", {"ts": index}))
            for kind, generator in RELIEF.items():
                reading += [("layer.add.fill", {"name": kind}), ("mask.add.black", {}), ("effect.add.generator", generator), ("mask.export", {"path": (folder / f"{finish}_{kind}.png").as_posix()})]
    script = folder / "relief.json"
    script.write_text(json.dumps({"open": place, "steps": [{"id": key, "params": value} for key, value in reading]}), encoding="utf-8")
    # Nothing is saved: these layers only exist to be read.
    texturecraft("batch", script)
    for finish in parts:
        relief_masks(folder, finish, painted[finish], wear[finish].get("nicked", False))
    batch("paint", [step for index, finish in enumerate(names) if finish in painted for step in (("textureSet.select", {"ts": index}), *layers(folder, finish, materials[finish], wear[finish]))])
    texturecraft("export", project, folder / "textures", "--preset", "glTF PBR Metal Roughness", "--padding", "infinite")
    pack(folder / "textures", painted, directory)
