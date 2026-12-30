"""Paints the cab of the BB 26000 with TextureCraft: `<material>.painted` beside cab.glb, for each of cab_materials.PAINTED.

python assets/cad/bb26000/cab_painting.py [DIRECTORY]

DIRECTORY holds the cab.glb of cab_build.py: run this again after every build of the cab. The holes of the linings, the
pattern of the floor and the cloth are drawn from the place of each texel, so they have their real size.
"""

import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

from build import PROJECT, WORK, blender
from cab_materials import MATERIALS, PAINTED
from painting import noise, pack, ramp, rasterized, read_model, texturecraft

FOLDER = WORK / "cab_texturecraft"
PROJECT_FILE = FOLDER / "cab.tcraft"
STEPS = Path(__file__).resolve().parent / "texturecraft/cab_steps.json"
# Shares of the longest side of the cab: contact shadows of 25 cm, edges of 3 mm.
OCCLUSION_REACH, EDGE_REACH = 0.07, 0.0009
DIRT, DUST = "#4B463E", "#A39C90"
# Strength from 0 to 1 of (uneven tone, dirt in the corners, worn edges, hands and shoes).
WEAR = {
    "desk_blue_grey": (0.06, 0.45, 0.4, 0.35), "fascia_dark": (0.5, 0.4, 0.4, 0.0), "dash_grey": (0.1, 0.4, 0.2, 0.0), "dash_edge": (0.1, 0.3, 0.5, 0.0),
    "lining_white": (0.05, 0.4, 0.1, 0.0), "lining_yellow": (0.08, 0.45, 0.1, 0.0), "lining_yellow_plain": (0.05, 0.45, 0.35, 0.3), "post_grey": (0.05, 0.4, 0.15, 0.0),
    "bulkhead_cream": (0.06, 0.45, 0.25, 0.0), "ceiling_white": (0.05, 0.4, 0.0, 0.0), "floor_chequer": (0.4, 0.6, 0.3, 0.6), "pedal_black": (0.1, 0.45, 0.6, 0.0),
    "houndstooth_cloth": (0.1, 0.35, 0.0, 0.0), "brown_leather": (0.25, 0.45, 0.35, 0.0),
}  # fmt: skip


def perforated(places, pitch=0.0105, radius=0.0021):
    """Holes in staggered rows on an upright sheet: depth in millimetres, and their share of the colour."""
    along, up = places[..., 1], places[..., 2]
    row = np.floor(up / (pitch * 0.866))
    a = along / pitch + 0.5 * (row % 2)
    distance = np.hypot((a - np.floor(a) - 0.5) * pitch, up - (row + 0.5) * pitch * 0.866)
    # Plain borders at the joints of the sheets.
    border = np.abs((along + 6.9) % 0.86 - 0.43) > 0.405
    hole = ramp(distance, radius + 0.0005, radius - 0.0004) * ~border
    return -1.2 * hole, hole


def chequered(places):
    """Tear plate: groups of five bars, turned by a right angle from one square to the next."""
    size = 0.055
    x, y = places[..., 0] / size, places[..., 1] / size
    turned = (np.floor(x) + np.floor(y)) % 2 == 0
    a, b = x - np.floor(x) - 0.5, y - np.floor(y) - 0.5
    a, b = np.where(turned, a, b), np.where(turned, b, a)
    line = b * 5
    across = np.abs(line - np.round(line)) / 5 * size
    inside = ramp(np.abs(a), 0.42, 0.34) * (np.abs(b) < 0.5)
    bar = ramp(across, 0.0028, 0.0012) * inside
    return 1.4 * bar * (places[..., 2] < 1.53), bar


def houndstooth(places):
    """Dark and peach checks with broken corners, in cells of 26 mm."""
    u, v = places[..., 0] / 0.026, (places[..., 1] * 0.9 - places[..., 2]) / 0.026
    a, b = np.floor(u * 4).astype(int) % 4, np.floor(v * 4).astype(int) % 4
    pattern = np.array([[1, 1, 1, 1], [1, 1, 1, 0], [0, 1, 0, 0], [1, 0, 0, 0]])
    return pattern[b, a].astype(np.float32)


def normal_map(height, texel):
    """Height in millimetres. Green goes up on the image, as in glTF."""
    rows, columns = np.gradient(height, texel)
    normal = np.stack([-columns, rows, np.ones_like(height)], -1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return ((normal * 0.5 + 0.5) * 255 + 0.5).astype(np.uint8)


def write_images(name, corners, coordinates):
    side = PAINTED[name]
    number, places = rasterized(corners, coordinates, side)
    area = np.linalg.norm(np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]), axis=1).sum() / 2
    flat = np.abs(np.cross(coordinates[:, 1] - coordinates[:, 0], coordinates[:, 2] - coordinates[:, 0])).sum() / 2
    texel = 1000 * (area / (flat * side * side)) ** 0.5
    colour, _, roughness = MATERIALS[name]
    base = np.array([int(colour[k : k + 2], 16) for k in (1, 3, 5)], np.float32)
    image, rough = np.broadcast_to(base, (side, side, 3)).copy(), np.full((side, side), roughness, np.float32)
    # Orange peel of the paint.
    height = 0.035 * noise(places, 0.0032, 2)
    if name in ("lining_white", "lining_yellow"):
        depth, hole = perforated(places)
        height += depth
        image *= (1 - 0.86 * hole)[..., None]
        rough += 0.3 * hole
    elif name == "floor_chequer":
        relief, bar = chequered(places)
        height += relief
        rough -= 0.16 * bar
        image *= (0.82 + 0.3 * bar)[..., None]
    elif name == "houndstooth_cloth":
        dark = houndstooth(places)
        image = np.where(dark[..., None] > 0.5, np.array([38, 38, 44], np.float32), np.array([198, 158, 134], np.float32))
        height = 0.25 * noise(places, 0.0018, 1)
    elif name == "brown_leather":
        height = 0.12 * noise(places, 0.0035, 3)
    elif name == "fascia_dark":
        # Structured paint, polished and dusty in patches on every photo.
        height = 0.06 * noise(places, 0.0012, 1)
    x, y, z = np.moveaxis(places, -1, 0)
    if name == "desk_blue_grey":
        used = np.exp(-(((x - 0.56) / 0.42) ** 2) - ((y + 7.22) / 0.09) ** 2)
    elif name == "floor_chequer":
        used = np.exp(-(((x - 0.3) / 0.5) ** 2) - ((y + 6.75) / 0.6) ** 2)
    else:
        used = ramp(z, 1.95, 1.55)
    clouds = ramp(noise(places, 0.16, 4), 0.4, 0.68)
    save = lambda kind, values: Image.fromarray(np.clip(values, 0, 255).astype(np.uint8)).save(FOLDER / f"{name}_{kind}.png")
    save("color", image)
    save("roughness", rough * 255)
    save("normal", normal_map(height, texel))
    save("clouds", clouds * 255)
    save("used", used * ramp(noise(places, 0.05, 3), 0.25, 0.65) * 255)


def painting(name):
    colour, metallic, roughness = MATERIALS[name]
    tinted = lambda factor: "#" + "".join(f"{min(255, round(int(colour[k : k + 2], 16) * factor)):02X}" for k in (1, 3, 5))
    clouds, corners, edges, used = WEAR[name]
    steps = [("resource.import", {"path": (FOLDER / f"{name}_{kind}.png").as_posix()}) for kind in ("color", "roughness", "normal", "clouds", "used")]
    steps += [
        ("layer.add.fill", {"name": "Finish", "color": colour, "roughness": roughness, "metallic": metallic}),
        ("layer.fill.set", {"channel": "baseColor", "image": f"{name}_color.png"}),
        ("layer.fill.set", {"channel": "roughness", "image": f"{name}_roughness.png"}),
        ("layer.fill.set", {"channel": "normal", "image": f"{name}_normal.png", "normalFormat": "openGl"}),
    ]

    def layer(title, colour, roughness, opacity, *mask):
        if opacity:
            steps.extend([("layer.add.fill", {"name": title, "color": colour, "roughness": round(roughness, 3), "metallic": metallic}), *mask, ("layer.blend", {"channel": "all", "opacity": opacity})])

    generator = lambda kind, **values: (("mask.add.black", {}), ("effect.add.generator", {"generator": kind, **values}))
    layer("Uneven tone", tinted(1.35 if name == "fascia_dark" else 0.84), min(1, roughness + 0.1), clouds, ("mask.add.bitmap", {"image": f"{name}_clouds.png"}))
    layer("Dirt in the corners", DIRT, 0.92, corners, *generator("dirt", wearLevel=0.42, wearContrast=0.3, grungeAmount=0.3, grungeScale=6, triplanar=True))
    layer("Hands and shoes", tinted(0.8), roughness * 0.75, used, ("mask.add.bitmap", {"image": f"{name}_used.png"}))
    layer("Worn edges", tinted(1.3), roughness * 0.75, edges, *generator("edgeWear", wearLevel=0.25, wearContrast=0.5, grungeAmount=0.4, grungeScale=8, triplanar=True))
    return steps


def main():
    directory = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/bb26000"
    FOLDER.mkdir(parents=True, exist_ok=True)
    mesh = FOLDER / "cab_paint.glb"
    parts = {name: (corners, coordinates) for name, corners, coordinates in read_model(directory / "cab.glb")["cab"] if name in PAINTED}
    with ProcessPoolExecutor(8) as pool:
        images = [pool.submit(write_images, name, *shape) for name, shape in parts.items()]
        blender(PROJECT / "assets/cad/z27500/cab_paint_mesh.py", directory / "cab.glb", mesh, *PAINTED)
        for image in images:
            image.result()
    PROJECT_FILE.unlink(missing_ok=True)
    texturecraft("new", mesh, PROJECT_FILE, "--resolution", 1024)
    data = mesh.read_bytes()
    model = json.loads(data[20 : 20 + int.from_bytes(data[12:16], "little")])
    names = [model["materials"][primitive["material"]]["name"] for primitive in model["meshes"][0]["primitives"]]
    size = lambda name: PAINTED.get(name, 128)
    steps = [("textureSet.resolution", {"ts": index, "resolution": size(name)}) for index, name in enumerate(names)]
    steps.append(("bake.settings", {"ts": "all", "antialiasing": 2, "ao": {"rays": 96, "maxDistance": OCCLUSION_REACH}, "patch": {"maps": {"curvature": {"parameters": {"mesh": {"sampling_radius": EDGE_REACH}}}}}}))
    steps += [("bake.settings", {"ts": index, "exactTargets": True, "resolution": min(2048, size(name))}) for index, name in enumerate(names)]
    place = PROJECT_FILE.relative_to(PROJECT).as_posix()
    script = lambda items: json.dumps({"open": place, "steps": [{"id": key, "params": value} for key, value in items], "save": place}, indent=1)
    setup = FOLDER / "setup.json"
    setup.write_text(script(steps), encoding="utf-8")
    texturecraft("batch", setup, "--in-place")
    texturecraft("bake", PROJECT_FILE, "--maps", "normal,worldNormal,ambientOcclusion,curvature,position", "--in-place")
    steps = []
    for index, name in enumerate(names):
        if name in PAINTED:
            steps += [("textureSet.select", {"ts": index}), *painting(name)]
    STEPS.parent.mkdir(exist_ok=True)
    STEPS.write_text(script(steps).replace(PROJECT.as_posix() + "/", "") + "\n", encoding="utf-8", newline="\n")
    texturecraft("batch", STEPS, "--in-place")
    texturecraft("export", PROJECT_FILE, FOLDER / "textures", "--preset", "glTF PBR Metal Roughness", "--padding", "infinite")
    pack(FOLDER / "textures", PAINTED, directory)


if __name__ == "__main__":
    main()
