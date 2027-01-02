"""Paints a unit of the freight wagons with TextureCraft, see build.py.

Blender bakes the colours of the sculpted model, TextureCraft its relief and its shadows, then adds the weather. The
project stays in `build/freight_wagons/<unit>/painted.tcraft`, to open in TextureCraft.
"""

import json

import numpy as np
from PIL import Image

from build import HERE, PROJECT, UNITS, WORK, blender
from one_at_a_time import some_memory
from painting_tools import CORNERS, EDGES, noise, pack, ramp, rasterized, read_model, texture_sets, texturecraft

MESH_MAPS = "normal,worldNormal,ambientOcclusion,curvature,position"
# Metres: reach of the contact shadows, width of the worn edges, and the nodes of a unit, side by side in bake_unit.py.
SHADOW, EDGE, APART = 0.35, 0.005, 10
# The plain finish that becomes the three colours of the French army.
CAMOUFLAGE, CAMOUFLAGE_COLOURS = (0x4F, 0x5B, 0x3A), np.array([(0x46, 0x55, 0x33), (0x5B, 0x43, 0x30), (0x25, 0x27, 0x26)], np.float32)


def tank_masks(node, x, y, z, normals, axis=2.72, radius=1.45, rings_at=(1, 3, 5), is_oily=True):
    """Rain, fuel spilt at the manhole, dust of the track. Stains follow the sheet: measured around the tank, not upright,
    or they would stretch at mid-height and turn to blots on the top."""
    is_half = node == 0
    reach = np.hypot(x, z - axis)
    on_tank = is_half & (reach < radius + 0.06) & (reach > radius - 0.01)
    around = np.where(on_tank, np.arctan2(x, z - axis) * radius, 0)
    masks = wall_masks(node, x, y, z, normals)
    upright = 1 - np.abs(normals[..., 2]) ** 2

    def stain(size, along, octaves=2):
        """Clouds of `size` metres along the wagon and `along` metres down the sheet, the same on both sides of the joint."""
        down = lambda value: noise(np.stack([y, value, np.zeros_like(y)], -1), (size, along, 1), octaves)
        near = ramp(np.abs(y), 0.6, 0)
        return down(around) * (1 - near) + down(np.abs(around)) * near

    fine = stain(0.03, 1.3, 3)
    tank = {
        "streaks": ramp(fine, 0.5, 0.8) * ramp(stain(0.9, 1.5), 0.3, 0.7) * (0.25 + 0.75 * upright),
        "clouds": ramp(stain(0.9, 1.3, 4), 0.35, 0.75),
        "soot": ramp(normals[..., 2], 0.1, 0.9) * ramp(stain(1.6, 0.9, 4), 0.2, 0.85),
    }
    masks |= {kind: np.where(on_tank, mask, masks[kind]) for kind, mask in tank.items()}
    near_ring = np.minimum.reduce([np.abs(np.abs(y) - ring) for ring in rings_at])
    masks["rings"] = np.exp(-((near_ring / 0.11) ** 2)) * ramp(fine, 0.38, 0.75) * on_tank
    spilt = np.exp(-((np.abs(y) / 0.7) ** 2)) * ramp(stain(0.07, 1.6, 3), 0.34, 0.66) * ramp(np.abs(around), 2.4, 0.5)
    masks["spill"] = spilt * on_tank * is_oily
    return masks


def wall_masks(node, x, y, z, normals, dust_top=1.75):
    """Flat sheets: rain runs straight down, dust lies on what is level, the track splashes from below."""
    along = np.where(np.abs(normals[..., 1]) > np.abs(normals[..., 0]), x, y) + 7.3 * node
    stain = lambda size, down, octaves=3: noise(np.stack([along, z, np.zeros_like(z)], -1), (size, down, 1), octaves)
    places = np.stack([x + 7.3 * node, y, z], -1)
    upright = 1 - np.abs(normals[..., 2]) ** 2
    # The boards are wiped now and then.
    clean = np.where((node == 0) & (np.abs(x) > 1.4) & (np.abs(y) > 5.1) & (np.abs(y) < 7.45) & (z > 1.1) & (z < 2.12) & (upright > 0.9), 0.25, 1)
    return {
        "streaks": ramp(stain(0.03, 1.2), 0.5, 0.8) * ramp(stain(0.8, 1.4), 0.3, 0.7) * upright * clean,
        "clouds": ramp(noise(places, 0.9, 4), 0.35, 0.75) * clean,
        "soot": ramp(normals[..., 2], 0.3, 0.9) * ramp(noise(places, 0.8, 4), 0.25, 0.7),
        "splash": ramp(z, dust_top, 0.85) * (0.3 + 0.7 * ramp(noise(places, 0.4, 4), 0.35, 0.65)) * clean,
        "specks": ramp(noise(places, 0.012, 2), 0.76, 0.86) * ramp(z, 2.6, 1.0),
        "blots": ramp(noise(places, 0.16, 4), 0.6, 0.72),
    }


def load_masks(node, x, y, z, normals):
    """A load has its own colours: a little dust on the top."""
    return wall_masks(node, x, y, z + 1, normals)


def gear_masks(node, x, y, z, normals):
    """Brake dust on everything, grease of the boxes, and clean metal where the blocks rub."""
    places, is_wheel = np.stack([x, y, z], -1), node == 1
    radius = np.hypot(y, z)
    near_box = np.exp(-(((np.abs(y) - 0.9) / 0.14) ** 2) - ((z - 0.46) / 0.14) ** 2) * ramp(np.abs(x), 1.05, 1.13)
    clouds = ramp(noise(places, 0.25, 4), 0.38, 0.66)
    rubbed = np.where(is_wheel, radius < 0.44, 1)
    return {
        "streaks": ramp(noise(places, (0.03, 0.03, 0.6)), 0.5, 0.7) * (1 - np.abs(normals[..., 2])) * ~is_wheel,
        "clouds": clouds * rubbed,
        "splash": ramp(normals[..., 2], 0.35, 0.8) * (0.4 + 0.6 * clouds) * ~is_wheel,
        "specks": ramp(noise(places, 0.012, 2), 0.74, 0.84) * rubbed,
        "grease": np.where(is_wheel, np.exp(-(((radius - 0.11) / 0.04) ** 2)), near_box) * ramp(noise(places, 0.05, 3), 0.25, 0.6),
    }


def weathered(fade=0.2, streaks=0.42, soot=0.42, dust=0.5, corners=0.7, rust=0.6, blots=0.0, faded="#C7C6BC"):
    """Layers from the bottom to the top: (name, colour, roughness, metallic, opacity, mask), where a mask is an image or a
    generator."""
    rows = [
        ("Faded paint", faded, 0.6, 0.0, fade, "clouds"),
        ("Rain streaks", "#5A5347", 0.72, 0.0, streaks, "streaks"),
        ("Soot on the top", "#4A443B", 0.88, 0.0, soot, "soot"),
        ("Rust through the paint", "#6A3A22", 0.92, 0.0, blots, "blots"),
        ("Dust of the track", "#66543F", 0.92, 0.0, dust, "splash"),
        ("Dirt in the corners", "#2D2720", 0.92, 0.0, corners, CORNERS(0.42)),
        ("Rust spots", "#6B3A20", 0.9, 0.0, rust, "specks"),
    ]
    return [row for row in rows if row[4]]


OILY = [("Dirt along the rings", "#4F463A", 0.8, 0.0, 0.55, "rings"), ("Fuel spilt at the manhole", "#37302A", 0.4, 0.0, 0.72, "spill")]
GEAR_LAYERS = [
    ("Paint washed by the rain", "#5E564A", 0.7, 0.0, 0.35, "streaks"),
    ("Brake dust", "#5A4030", 0.95, 0.0, 0.42, "clouds"),
    ("Dust on the ledges", "#6E5B45", 0.97, 0.0, 0.5, "splash"),
    ("Dark dirt in the corners", "#241D17", 0.92, 0.0, 0.8, CORNERS(0.48)),
    ("Bare metal", "#7B746B", 0.42, 0.8, 0.55, EDGES(0.1)),
    ("Rust", "#5F3720", 0.92, 0.0, 0.55, "specks"),
    ("Grease", "#16120E", 0.32, 0.0, 0.88, "grease"),
]
gas_masks = lambda *places: tank_masks(*places, axis=2.7, radius=1.515, rings_at=(99,), is_oily=False)
BROWN = "#8A7264"
# Masks and layers of each unit, then, for those that place their dirt by hand, the masks made from the hollows and edges.
LOOKS = {
    "running_gear": (gear_masks, GEAR_LAYERS),
    "heavy_running_gear": (gear_masks, GEAR_LAYERS),
    "zacns_wagon": (tank_masks, [*weathered()[:3], *OILY, *weathered()[3:]]),
    "zags_wagon": (gas_masks, weathered(0.1, 0.34, 0.3, 0.5)),
    "faccns_wagon": (wall_masks, weathered(0.2, 0.5, 0.5, 0.6, blots=0.18)),
    "faccns_load": (load_masks, weathered(0, 0, 0.25, 0, 0.75, 0)),
    "tagnpps_wagon": (wall_masks, weathered(0.16, 0.4, 0.45, 0.5, faded="#7C828A")),
    "tagnpps_load": (load_masks, weathered(0, 0, 0, 0, 0.3, 0)),
    "sgnss_wagon": (wall_masks, weathered(0.16, 0.35, 0.55, 0.5, blots=0.25, faded="#6F7B88")),
    "sgnss_load": (load_masks, weathered(0.07, 0.4, 0.45, 0, 0.55, 0.3, blots=0.22)),
    "shimmns_wagon": (wall_masks, weathered(0.22, 0.45, 0.4, 0.5, faded="#C08A78")),
    "shimmns_load": (load_masks, weathered(0, 0, 0.15, 0, 0.5, 0)),
    "snps_wagon": (wall_masks, weathered(0.18, 0.45, 0.55, 0.55, blots=0.5, faded=BROWN)),
    "snps_load": (load_masks, weathered(0, 0, 0.2, 0, 0.6, 0)),
    "eaos_wagon": (wall_masks, weathered(0.24, 0.5, 0.5, 0.45, blots=0.6, faded=BROWN)),
    "eaos_load": (load_masks, weathered(0, 0, 0.1, 0, 0.8, 0)),
    "samms_wagon": (wall_masks, weathered(0.18, 0.45, 0.45, 0.55, blots=0.4, faded="#77706A")),
    "samms_load": (load_masks, weathered(0.08, 0.2, 0.35, 0, 0.6, 0.15, faded="#8C8468")),
}


def write_masks(name, mesh, folder, side, relief=None):
    """`relief` has the hollows and the edges of the sculpted model, for the looks that place their dirt by hand."""
    rows = next(rows for rows in read_model(mesh).values())
    _, corners, coordinates = next(row for row in rows if row[0] == "painted")
    faces = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    faces /= np.maximum(np.linalg.norm(faces, axis=1, keepdims=True), 1e-12)
    # Soft stains only need half the size, chips do not.
    number, places = rasterized(corners, coordinates, side if relief else side // 2)
    x, y, z = np.moveaxis(places, -1, 0)
    node = np.round(corners[..., 0].mean(1) / APART).astype(int)[number]
    x = x - APART * node
    normals = faces[number].astype(np.float32)
    masks = LOOKS[name][0](node, x, y, z, normals)
    if relief:
        masks |= LOOKS[name][2](masks, *relief, node, x, y, z, normals)
    for kind, mask in masks.items():
        Image.fromarray((np.clip(mask, 0, 1) * 255).astype(np.uint8)).resize((side, side), Image.BILINEAR).save(folder / f"{kind}.png")
    if name == "zags_wagon":
        orange_belt(folder / "color.png", node, x, y, z, side)
    if name == "samms_load":
        camouflage(folder / "color.png", np.stack([x + 3 * node, y, z], -1), side)
    if name == "snps_load":
        bark(folder / "color.png", np.stack([x + 3 * node, y, z], -1), side)


def orange_belt(path, node, x, y, z, side):
    """Of the gas wagons, 330 mm wide, all around the tank. Nothing that is written on it, nor in front of it."""
    image = np.asarray(Image.open(path).convert("RGB"), np.float32)
    reach = np.where(np.abs(y) < 7.34, np.abs(np.hypot(x, z - 2.7) - 1.515), 0)
    share = ramp(np.abs(z - 2.7), 0.168, 0.163) * (node == 0) * (reach < 0.012) * (np.abs(y) < 8.16)
    share = np.asarray(Image.fromarray(share.astype(np.float32)).resize((side, side), Image.BILINEAR))[..., None]
    white = np.clip(1 - np.abs(image - np.array((0xDD, 0xDE, 0xD9), np.float32)).sum(-1, keepdims=True) / 90, 0, 1)
    share = share * white
    Image.fromarray((image * (1 - share) + np.array((0xDD, 0x5B, 0x1B), np.float32) * share).astype(np.uint8)).save(path)


def bark(path, places, side):
    """Long crooked furrows along the log, scales between them, and moss in soft patches. The cut ends keep their rings."""
    image = np.asarray(Image.open(path).convert("RGB"), np.float32)
    large = lambda mask: np.asarray(Image.fromarray(mask.astype(np.float32)).resize((side, side), Image.BILINEAR))[..., None]
    crooked = places + 0.05 * (noise(places, (0.3, 0.3, 0.3), 2)[..., None] - 0.5)
    furrows = large(1 - ramp(np.abs(noise(crooked, (0.045, 0.34, 0.045), 3) - 0.5), 0.005, 0.07))
    scales, moss = large(noise(places, (0.03, 0.09, 0.03), 3)), large(ramp(noise(places, (0.25, 0.7, 0.25), 4), 0.54, 0.7))
    color = lambda *values: np.array(values, np.float32)
    wood = color(0x5E, 0x50, 0x40) * (0.72 + 0.56 * scales)
    wood = wood + (color(0x62, 0x63, 0x44) * (0.75 + 0.5 * scales) - wood) * 0.55 * moss
    wood = wood + (color(0x2F, 0x27, 0x1F) - wood) * 0.85 * furrows
    # Bark is dull and dark, sawn wood is light.
    share = ramp(image.max(-1, keepdims=True), 150, 120)
    Image.fromarray(np.clip(image + (wood - image) * share, 0, 255).astype(np.uint8)).save(path)


def camouflage(path, places, side):
    """Bands of green, brown and black, sharp but uneven, on the finish that stands for them."""
    image = np.asarray(Image.open(path).convert("RGB"), np.float32)
    shape = lambda seed: np.asarray(Image.fromarray(noise(places + seed, (0.8, 1.0, 0.75), 2)).resize((side, side), Image.BILINEAR))
    first, second = shape(3.1), shape(11.7)
    kind = np.where(first > 0.545, 1, np.where(second > 0.57, 2, 0))
    near = np.clip(1 - np.abs(image - np.array(CAMOUFLAGE, np.float32)).sum(-1, keepdims=True) / 20, 0, 1)
    Image.fromarray((image * (1 - near) + CAMOUFLAGE_COLOURS[kind] * near).astype(np.uint8)).save(path)


def layers(name, folder):
    rows = LOOKS[name][1]
    images = ("color", "roughness", "metallic", *dict.fromkeys(mask for *_, mask in rows if isinstance(mask, str)))
    steps = [("resource.import", {"path": (folder / f"{kind}.png").as_posix()}) for kind in images]
    steps.append(("layer.add.fill", {"name": "Plain finishes"}))
    for channel, kind in (("baseColor", "color"), ("roughness", "roughness"), ("metallic", "metallic")):
        steps.append(("layer.fill.set", {"channel": channel, "image": f"{kind}.png"}))
    for title, color, roughness, metallic, opacity, mask in rows:
        steps.append(("layer.add.fill", {"name": title, "color": color, "roughness": roughness, "metallic": metallic}))
        steps.append(("layer.blend", {"channel": "all", "opacity": opacity}))
        if isinstance(mask, str):
            steps.append(("mask.add.bitmap", {"image": f"{mask}.png"}))
        else:
            steps += [("mask.add.black", {}), ("effect.add.generator", {"generator": mask[0], **mask[1]})]
    return steps


def relief_of(project, folder):
    """Hollows and edges of the bakes, from 0 to 1. The grunge of the generators is stretched on a long model: none here."""
    generators = {
        "hollows": {"generator": "dirt", "wearLevel": 0.5, "wearContrast": 0.2, "grungeAmount": 0, "triplanar": True},
        "edges": {"generator": "curvature"},
    }
    steps = [("textureSet.select", {"ts": texture_sets(folder / "mesh.glb").index("painted")})]
    for kind, settings in generators.items():
        steps += [("layer.add.fill", {"name": kind}), ("mask.add.black", {}), ("effect.add.generator", settings), ("mask.export", {"path": (folder / f"{kind}.png").as_posix()})]
    path = folder / "relief.json"
    path.write_text(json.dumps({"open": str(project.relative_to(PROJECT).as_posix()), "steps": [{"id": key, "params": value} for key, value in steps]}), encoding="utf-8")
    texturecraft("batch", path)
    return [np.asarray(Image.open(folder / f"{kind}.png"), np.float32) / 65535 for kind in generators]


def paint(name, scale=1):
    side, folder = UNITS[name][0] // scale, WORK / name
    mesh, project = folder / "mesh.glb", folder / "painted.tcraft"
    blender(HERE / "bake_unit.py", folder / "unit.glb", PROJECT / f"build/cad/{name}_sculpted.glb", folder, side, UNITS[name][1])
    colors = Image.open(folder / "color.png").convert("RGB").resize((side, side), Image.BOX)
    # Short of memory, Blender writes a black image and says nothing.
    assert np.asarray(colors).any(), f"{folder}: the baked colours are black, bake again"
    colors.save(folder / "color.png")
    has_relief = len(LOOKS[name]) > 2
    if not has_relief:
        write_masks(name, mesh, folder, side)
    project.unlink(missing_ok=True)
    texturecraft("new", mesh, project, "--resolution", side)
    names = texture_sets(mesh)
    corners = np.concatenate([corners.reshape(-1, 3) for rows in read_model(mesh).values() for _, corners, _ in rows])
    longest = float((corners.max(0) - corners.min(0)).max())

    def batch(steps, title):
        path = folder / f"{title}.json"
        place = str(project.relative_to(PROJECT).as_posix())
        path.write_text(json.dumps({"open": place, "steps": [{"id": key, "params": value} for key, value in steps], "save": place}, indent=1), encoding="utf-8")
        texturecraft("batch", path, "--in-place")

    size = lambda material: side if material == "painted" else 128
    reach = {"ao": {"rays": 96, "maxDistance": SHADOW / longest}, "patch": {"maps": {"curvature": {"parameters": {"mesh": {"sampling_radius": EDGE / longest}}}}}}
    steps = [("textureSet.resolution", {"ts": index, "resolution": size(material)}) for index, material in enumerate(names)]
    steps.append(("bake.highPoly.add", {"path": (folder / "sculpted.glb").as_posix()}))
    steps.append(("bake.settings", {"ts": "all", "antialiasing": 2, "maxFrontal": UNITS[name][1] / longest, "maxRear": UNITS[name][1] / longest, **reach}))
    steps += [("bake.settings", {"ts": index, "exactTargets": True, "resolution": size(material)}) for index, material in enumerate(names)]
    batch(steps, "setup")
    texturecraft("bake", project, "--maps", MESH_MAPS, "--in-place")
    if has_relief:
        relief = relief_of(project, folder)
        with some_memory():
            write_masks(name, mesh, folder, side, relief)
    batch([("textureSet.select", {"ts": names.index("painted")}), *layers(name, folder)], "layers")
    texturecraft("export", project, folder / "textures", "--preset", "glTF PBR Metal Roughness", "--padding", "infinite")
    pack(folder / "textures", ["painted"], folder)
    (folder / "painted.painted").replace(folder / f"{name}_painted.painted")
