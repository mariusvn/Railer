"""Makes the cars of the roads from the traffic of AWSIM, in `content-packs/cars/`.

    uv run --with numpy --with pillow assets/cars/build_cars.py

Downloads four models and keeps them in `build/cars/`: a second run only makes what is missing. Needs Blender
5.3, looked for in the BLENDER variable, in the PATH, then where Windows installs it. `--only NAME` makes
some cars again, `--preview FOLDER` also writes their textures as images.

Each car gets a folder with `model.glb` and `car.painted`. Its body colour is taken out of the texture, and the
game gives it back: the material `car_tinted` takes the colour of each car. `cars.ron` lists all that.
"""

import argparse
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ASSETS = Path(__file__).resolve().parents[1]
ROOT = ASSETS.parent
sys.path[:0] = [str(ASSETS / folder) for folder in ("materials", "shared")]

import bc7
import pack_painted
from glb import FLOAT, UNSIGNED_INT, Glb
from sources import Source, run_blender

# The files never change under this commit.
AWSIM = (
    "https://raw.githubusercontent.com/tier4/AWSIM/b81faa9920d52636c6c34c502f9655ba5077f6e1/"
    "Assets/Awsim/Models/Entity/Vehicle/NpcVehicle/"
)
COPYRIGHT = "AWSIM, (c) 2025 TIER IV, Inc., CC BY-NC 4.0. Converted for Railer."
DOWNLOADS = ROOT / "build" / "cars"
SOURCE = Source(AWSIM, DOWNLOADS)
OUTPUT = ROOT / "content-packs" / "cars"
TEXTURE_SIZE = 2048
BODY_TRIANGLES = [20_000, 3_000, 700]
WHEEL_TRIANGLES = [600, 140, 40]

# Colours of cars sold in France, in sRGB, and how common each one is.
PAINTS = [
    ((236, 236, 234), 26), ((52, 54, 57), 20), ((140, 143, 147), 18), ((18, 19, 21), 16), ((190, 192, 194), 8),
    ((34, 62, 110), 7), ((150, 28, 30), 5),
]  # fmt: skip
WORK_PAINTS = [((236, 236, 234), 80), ((140, 143, 147), 12), ((34, 62, 110), 8)]
TRUCK_PAINTS = [((255, 255, 255), 1)]

CARS = {
    "hatchback": {
        "model": "HatchbackCar/Hatchback.fbx",
        "color": "HatchbackCar/Textures/HatchbackBaseColor.png",
        "normal": "HatchbackCar/Textures/HatchbackNormal.png",
        "paint": (232, 34, 0),
        "paints": PAINTS,
        "weight": 62,
        "plates": (0.42, 0.50),
        "lamp_glass": ("window", 1.0),
    },
    "small_car": {
        "model": "SmallCar/Models/SmallCar.fbx",
        "color": "SmallCar/Textures/SmallCar-BaseMap.png",
        "normal": "SmallCar/Textures/SmallCar-Normal.png",
        "mask": "SmallCar/Textures/SmallCar-MaskMap.png",
        "paint": (184, 211, 224),
        "paints": PAINTS,
        "weight": 16,
        "plates": (0.42, 0.86),
        "lamp_glass": ("window", 1.0),
    },
    "van": {
        "model": "Van/Model/Van.fbx",
        "color": "Van/Textures/Van-BaseMap.png",
        "normal": "Van/Textures/Van-Normal.png",
        "mask": "Van/Textures/Van-MaskMap.png",
        "paint": (190, 190, 190),
        "paints": WORK_PAINTS,
        "weight": 16,
        "plates": (0.48, 0.92),
        "lamp_glass": ("white", 1.3),
    },
    "truck": {
        "model": "Truck_2t/Model/Truck_2t.fbx",
        "color": "Truck_2t/Texture/Truck_2t-BaseMap.png",
        "normal": "Truck_2t/Texture/Truck_2t-Normal.png",
        "mask": "Truck_2t/Texture/Truck_2t-MaskMap.png",
        "paint": None,
        "paints": TRUCK_PAINTS,
        "weight": 6,
        "plates": (0.50, 0.72),
        "lamp_glass": ("window", 1.25),
    },
}

# The lights and the windows have materials of their own in the game, with a plain colour.
PLAIN_MATERIALS = {
    "car_window": {"color": (0.012, 0.015, 0.018), "roughness": 0.06, "metallic": 0.0},
    "car_headlight": {"color": (0.62, 0.64, 0.66), "roughness": 0.15, "metallic": 0.0},
    # Never lit: no car goes backwards.
    "car_reverse_light": {"color": (0.5, 0.5, 0.5), "roughness": 0.15, "metallic": 0.0},
    "car_tail_light": {"color": (0.22, 0.006, 0.006), "roughness": 0.18, "metallic": 0.0},
    "car_brake_light": {"color": (0.28, 0.008, 0.008), "roughness": 0.18, "metallic": 0.0},
    "car_signal_left": {"color": (0.45, 0.16, 0.02), "roughness": 0.2, "metallic": 0.0},
    "car_signal_right": {"color": (0.45, 0.16, 0.02), "roughness": 0.2, "metallic": 0.0},
    "car_plate": {"color": (0.78, 0.78, 0.76), "roughness": 0.45, "metallic": 0.0},
    "car_plate_band": {"color": (0.01, 0.05, 0.32), "roughness": 0.45, "metallic": 0.0},
}
MATERIALS = ["car", "car_tinted", *PLAIN_MATERIALS]
PLATE_SIZE = (0.52, 0.11)
PLATE_BAND = 0.045


def material_of(name):
    words = name.lower().replace("_", "")
    for word, material in (
        ("window", "car_window"), ("stop", "car_brake_light"), ("brake", "car_brake_light"), ("head", "car_headlight"),
        ("turn", "car_signal_left"), ("reverse", "car_reverse_light"), ("rear", "car_tail_light"),
    ):  # fmt: skip
        if word in words:
            return material
    return "car"


def read_image(path, mode):
    with Image.open(SOURCE.download(path)) as image:
        return np.asarray(image.convert(mode).resize((TEXTURE_SIZE, TEXTURE_SIZE), Image.Resampling.BOX))


def paint_share(colors, paint):
    """How much each texel belongs to the body colour, from 0 to 1, and how bright it is there."""
    colors, paint = colors.astype(np.float32), np.array(paint, np.float32)
    brightness = np.clip(colors @ paint / (paint @ paint), 0.0, 1.25)
    distance = np.linalg.norm(colors - brightness[..., None] * paint, axis=-1)
    is_near = np.clip(1.0 - (distance - 14.0) / 30.0, 0.0, 1.0)
    return is_near * np.clip((brightness - 0.45) / 0.2, 0.0, 1.0), brightness


def build_texture(car, output, preview):
    color = read_image(car["color"], "RGB").copy()
    share = np.zeros(color.shape[:2], np.float32)
    if car["paint"]:
        share, brightness = paint_share(color, car["paint"])
        neutral = np.clip(brightness * 250.0, 0, 255)[..., None]
        color = np.round(color * (1.0 - share[..., None]) + neutral * share[..., None]).astype(np.uint8)
    normal = read_image(car["normal"], "RGB")
    surface = np.zeros_like(color)
    if "mask" in car:
        # Metallic, occlusion, nothing and smoothness, as Unity wants them.
        mask = read_image(car["mask"], "RGBA").astype(np.float32)
        surface[..., 0], surface[..., 2] = mask[..., 1], mask[..., 0] * (1.0 - share)
        surface[..., 1] = np.clip(255.0 - mask[..., 3], 40, 255)
    else:
        surface[..., 0], surface[..., 1] = 255, 150
    # A clean varnish, whatever the source says.
    surface[..., 1] = np.round(surface[..., 1] * (1.0 - share) + 62.0 * share).astype(np.uint8)
    color_levels, surface_levels = pack_painted.levels_of(color, normal, surface)
    header = struct.pack("<4s3I", b"RLMP", pack_painted.VERSION, TEXTURE_SIZE, TEXTURE_SIZE)
    output.write_bytes(header + b"".join(bc7.compress(level) for level in (*color_levels, *surface_levels)))
    if preview:
        pack_painted.write_preview(output, preview / output.parent.name)
    return share


def hides_lamps(car, arrays, level, color):
    """The glass in front of the lamps, which the game would show opaque, over lamps modelled below it. It is a
    window below a height, or the white places of the texture at both ends of the body."""
    kind, height = car["lamp_glass"]
    middles = arrays[f"body_positions_{level}"].reshape(-1, 3, 3).mean(1)
    names = [material_of(str(name)) for name in arrays["body_material_names"]]
    materials = np.array(names)[arrays[f"body_materials_{level}"]]
    is_low = middles[:, 1] < height
    if kind == "window":
        return is_low & (materials == "car_window")
    places = arrays[f"body_uvs_{level}"].reshape(-1, 3, 2).mean(1)
    rows, columns = (np.stack([1.0 - places[:, 1], places[:, 0]]) % 1.0 * TEXTURE_SIZE).astype(int)
    is_white = color[rows, columns].min(1) > 235
    along = np.abs(middles[:, 2]) / np.abs(middles[:, 2]).max()
    is_lamp_place = (along > 0.75) & (np.abs(middles[:, 0]) > 0.5) & (middles[:, 1] > 0.7)
    return is_low & is_white & is_lamp_place & (materials == "car")


def without_lamp_glass(car, arrays):
    color = read_image(car["color"], "RGB")
    for level in range(len(BODY_TRIANGLES)):
        kept = ~hides_lamps(car, arrays, level, color)
        arrays[f"body_materials_{level}"] = arrays[f"body_materials_{level}"][kept]
        for key in ("positions", "normals", "uvs"):
            arrays[f"body_{key}_{level}"] = arrays[f"body_{key}_{level}"][np.repeat(kept, 3)]


def split_materials(car_arrays, part, level, tinted_texels):
    """The material of each triangle among `MATERIALS`. Triangles that show some of the body colour take it."""
    names = [material_of(str(name)) for name in car_arrays[f"{part}_material_names"]]
    materials = np.array([MATERIALS.index(name) for name in names])[car_arrays[f"{part}_materials_{level}"]]
    uvs = car_arrays[f"{part}_uvs_{level}"].reshape(-1, 3, 2)
    middle = uvs.mean(1, keepdims=True)
    samples = np.concatenate([middle, *(middle + (uvs - middle) * reach for reach in (0.45, 0.85))], 1)
    places = np.clip(np.stack([1.0 - samples[..., 1], samples[..., 0]]) * TEXTURE_SIZE, 0, TEXTURE_SIZE - 1).astype(int)
    shows_paint = tinted_texels[places[0], places[1]].max(1) > 0.5
    materials = np.where((materials == 0) & shows_paint, 1, materials)
    # X goes to the left of the car.
    is_right = car_arrays[f"{part}_positions_{level}"].reshape(-1, 3, 3).mean(1)[:, 0] < 0.0
    left, right = MATERIALS.index("car_signal_left"), MATERIALS.index("car_signal_right")
    return np.where((materials == left) & is_right, right, materials)


def plates(positions, heights):
    """White plates with a blue band on each side and nothing written on them, just off the body."""
    triangles = positions.reshape(-1, 3, 3)
    parts = []
    for height, facing in zip(heights, (1.0, -1.0)):
        z = max(
            (height_crossing(triangles, x, height + y, facing) for x in (-0.2, 0.0, 0.2) for y in (-0.04, 0.0, 0.04)),
            key=lambda place: place * facing,
        )
        z += 0.012 * facing
        half_width, half_height = PLATE_SIZE[0] / 2, PLATE_SIZE[1] / 2
        for left, right, material in (
            (-half_width, -half_width + PLATE_BAND, "car_plate_band"),
            (-half_width + PLATE_BAND, half_width - PLATE_BAND, "car_plate"),
            (half_width - PLATE_BAND, half_width, "car_plate_band"),
        ):
            low, high = height - half_height, height + half_height
            corners = [(left, low), (right, low), (right, high), (left, high)]
            if facing < 0:
                corners = [(x, y) for x, y in reversed(corners)]
            quad = np.array([(x, y, z) for x, y in corners], np.float32)
            parts.append((quad[[0, 1, 2, 0, 2, 3]], np.tile((0, 0, facing), (6, 1)).astype(np.float32), MATERIALS.index(material)))
    return parts


def height_crossing(triangles, x, y, facing):
    """Where a line along the car first meets it, coming from the front or from the rear."""
    a, b, c = triangles[:, 0], triangles[:, 1], triangles[:, 2]
    point = np.array((x, y))

    def side(p, q):
        return (q[:, 0] - p[:, 0]) * (point[1] - p[:, 1]) - (q[:, 1] - p[:, 1]) * (point[0] - p[:, 0])

    weights = np.stack([side(b, c), side(c, a), side(a, b)], 1)
    is_inside = np.all(weights >= 0, 1) | np.all(weights <= 0, 1)
    total = weights.sum(1)
    is_inside &= np.abs(total) > 1e-9
    z = np.sum(weights[is_inside] * triangles[is_inside, :, 2], 1) / total[is_inside]
    return float((z * facing).max() * facing) if len(z) else 0.0


def write_model(path, arrays, tinted_texels, plate_heights):
    glb = Glb(COPYRIGHT)
    document = glb.document
    document["materials"] = [
        {"name": name, "pbrMetallicRoughness": {"baseColorFactor": [*plain["color"], 1.0] if plain else [1, 1, 1, 1],
                                                "metallicFactor": plain["metallic"] if plain else 0.0,
                                                "roughnessFactor": plain["roughness"] if plain else 0.5}}
        for name, plain in ((name, PLAIN_MATERIALS.get(name)) for name in MATERIALS)
    ]  # fmt: skip
    document["meshes"] = []
    counts = []

    def add_node(name, part, level, translation=None):
        positions, normals = arrays[f"{part}_positions_{level}"], arrays[f"{part}_normals_{level}"]
        uvs, materials = arrays[f"{part}_uvs_{level}"], split_materials(arrays, part, level, tinted_texels)
        pieces = []
        for material in range(len(MATERIALS)):
            chosen = np.repeat(materials == material, 3)
            if chosen.any():
                pieces.append((positions[chosen], normals[chosen], uvs[chosen], material))
        if part == "body" and level < 2:
            pieces += [(quad, normal, np.zeros((6, 2), np.float32), material) for quad, normal, material in plates(positions, plate_heights)]
        primitives = []
        for piece_positions, piece_normals, piece_uvs, material in pieces:
            coordinates = np.column_stack([piece_uvs[:, 0], 1.0 - piece_uvs[:, 1]])
            lengths = np.maximum(np.linalg.norm(piece_normals, axis=1, keepdims=True), 1e-6)
            rows = np.column_stack([piece_positions, piece_normals / lengths, coordinates]).astype("<f4")
            _, first, indices = np.unique(np.round(rows, 4), axis=0, return_index=True, return_inverse=True)
            kept = rows[first]
            attributes = {
                "POSITION": glb.add(kept[:, :3].copy(), FLOAT, "VEC3", has_bounds=True),
                "NORMAL": glb.add(kept[:, 3:6].copy(), FLOAT, "VEC3"),
                "TEXCOORD_0": glb.add(kept[:, 6:8].copy(), FLOAT, "VEC2"),
            }
            triangles = glb.add(indices.reshape(-1).astype("<u4"), UNSIGNED_INT, "SCALAR")
            primitives.append({"attributes": attributes, "indices": triangles, "material": material})
        document["meshes"].append({"name": name, "primitives": primitives})
        node = {"name": name, "mesh": len(document["meshes"]) - 1}
        if translation is not None:
            node["translation"] = [float(value) for value in translation]
        document["nodes"].append(node)
        return len(positions) // 3

    for level in range(len(BODY_TRIANGLES)):
        counts.append(add_node(f"body_LOD{level}" if level else "body", "body", level))
    places = arrays["wheel_places"]
    for index, place in enumerate(places):
        side = "left" if place[0] > 0 else "right"
        end = "front" if place[2] > places[:, 2].mean() else "rear"
        for level in range(len(WHEEL_TRIANGLES)):
            name = f"wheel_{end}_{side}"
            add_node(f"{name}_LOD{level}" if level else name, f"wheel{index}", level, place)
    document["scenes"] = [{"nodes": list(range(len(document["nodes"])))}]
    glb.write(path)
    return counts


def describe(name, car, arrays):
    positions, places = arrays["body_positions_0"], arrays["wheel_places"]
    front, rear = places[:, 2].max(), places[:, 2].min()
    paints = ", ".join(f"(color: ({red}, {green}, {blue}), weight: {weight})" for (red, green, blue), weight in car["paints"])
    return (
        f'        (\n            name: "{name}",\n            weight: {car["weight"]},\n'
        f"            front_bumper: {positions[:, 2].max():.3f},\n            rear_bumper: {positions[:, 2].min():.3f},\n"
        f"            front_axle: {front:.3f},\n            rear_axle: {rear:.3f},\n"
        f"            wheel_radius: {places[:, 1].mean():.3f},\n            paints: [{paints}],\n        ),"
    )


def main():
    parser = argparse.ArgumentParser(description="Makes the cars of the roads from the traffic of AWSIM.")
    parser.add_argument("--only", nargs="*", choices=CARS, help="names of cars")
    parser.add_argument("--preview", type=Path, help="folder for images of the textures")
    arguments = parser.parse_args()
    jobs = []
    for name, car in CARS.items():
        for key in ("model", "color", "normal", "mask"):
            if key in car and SOURCE.download(car[key]) is None:
                raise SystemExit(f"AWSIM has no file {car[key]}")
        jobs.append({
            "source": str(DOWNLOADS / car["model"]), "output": str(DOWNLOADS / f"{name}.npz"),
            "body_triangles": BODY_TRIANGLES, "wheel_triangles": WHEEL_TRIANGLES,
        })  # fmt: skip
    print("reading the FBX files with Blender", flush=True)
    run_blender(ASSETS / "cars" / "extract_cars.py", jobs, DOWNLOADS)

    OUTPUT.mkdir(parents=True, exist_ok=True)
    entries = []
    for name, car in CARS.items():
        with np.load(DOWNLOADS / f"{name}.npz") as file:
            arrays = dict(file)
        entries.append(describe(name, car, arrays))
        folder = OUTPUT / name
        texture = folder / "car.painted"
        if texture.is_file() and not arguments.preview and name not in (arguments.only or []):
            continue
        folder.mkdir(exist_ok=True)
        tinted_texels = build_texture(car, texture, arguments.preview)
        without_lamp_glass(car, arrays)
        counts = write_model(folder / "model.glb", arrays, tinted_texels, car["plates"])
        print(f"{name}: {' / '.join(map(str, counts))} triangles without the wheels", flush=True)
    text = "// Made by assets/cars/build_cars.py.\n(\n    version: 1,\n    cars: [\n" + "\n".join(entries) + "\n    ],\n)\n"
    (OUTPUT / "cars.ron").write_text(text, encoding="utf-8", newline="\n")
    print(f"{len(entries)} cars in {OUTPUT}")


if __name__ == "__main__":
    main()
