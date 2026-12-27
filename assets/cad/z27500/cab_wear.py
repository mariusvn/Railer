"""Where the cab is touched, kicked and dusty: grey images for the masks of cab_paint.py.

Every texel knows its place in the cab (desk frame, millimetres), from the unwrapped model.
"""

import json
import struct

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import distance_transform_edt, map_coordinates

from cab_frame import BULKHEAD, DESK_EDGE, DESK_FOOT, DESK_HEIGHT, FLOOR, PANELS
from cab_parts import PARTS
from train_dimensions import MOTOR_CAR_MIDDLE

GRAIN = np.random.default_rng(27500).random((64, 64, 64)).astype(np.float32)


def noise(places, size, octaves=3):
    """From 0 to 1, in clouds of about `size` millimetres (a number, or one for each axis)."""
    total, weight = 0, 0
    for octave in range(octaves):
        cells = places / (np.asarray(size, dtype=np.float32) / 2**octave) + 17.3 * octave
        total = total + map_coordinates(GRAIN, np.moveaxis(cells, -1, 0), order=1, mode="grid-wrap") / 2**octave
        weight += 1 / 2**octave
    return total / weight


def ramp(value, start, end):
    share = np.clip((value - start) / (end - start), 0, 1)
    return share * share * (3 - 2 * share)


def near(places, points):
    """Largest of the soft balls (x, s, z, radius, strength)."""
    result = np.zeros(places.shape[:-1], np.float32)
    for x, s, z, radius, strength in points:
        squared = ((places - np.asarray((x, s, z), np.float32)) ** 2).sum(-1)
        result = np.maximum(result, strength * np.exp(-squared / radius**2))
    return result


def on(panel, u, v, radius, strength=1.0):
    return *PANELS[panel].place(u, v), radius, strength


def read_model(path):
    data = path.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    model, blob = json.loads(data[20 : 20 + length]), data[28 + length :]

    def values(index):
        accessor = model["accessors"][index]
        view = model["bufferViews"][accessor["bufferView"]]
        count = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[accessor["type"]]
        kind = {5126: "<f4", 5123: "<u2", 5125: "<u4"}[accessor["componentType"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        return np.frombuffer(blob, kind, accessor["count"] * count, start).reshape(-1, count)

    cab = next(node for node in model["nodes"] if node["name"] == "cab")
    for primitive in model["meshes"][cab["mesh"]]["primitives"]:
        indices = values(primitive["indices"]).ravel()
        attributes = primitive["attributes"]
        name = model["materials"][primitive["material"]]["name"]
        yield name, values(attributes["POSITION"])[indices].reshape(-1, 3, 3), values(attributes["TEXCOORD_0"])[indices].reshape(-1, 3, 2)


def places_of_texels(corners, coordinates, side):
    """Place of every texel; those between the islands take the nearest one."""
    x, up, front = np.moveaxis(corners * 1000, -1, 0)
    corners = np.stack([x, -front - DESK_FOOT + MOTOR_CAR_MIDDLE, up - DESK_HEIGHT], -1)
    places = np.zeros((side, side, 3), np.float32)
    is_drawn = np.zeros((side, side), bool)
    for triangle, places_uv in zip(corners, coordinates * side - 0.5):
        low = np.maximum(np.floor(places_uv.min(0)).astype(int), 0)
        high = np.minimum(np.ceil(places_uv.max(0)).astype(int) + 1, side)
        (ax, ay), (bx, by), (cx, cy) = places_uv
        area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
        if abs(area) < 1e-9 or (high <= low).any():
            continue
        columns, rows = np.meshgrid(np.arange(low[0], high[0]), np.arange(low[1], high[1]))
        second = ((columns - ax) * (cy - ay) - (cx - ax) * (rows - ay)) / area
        third = ((bx - ax) * (rows - ay) - (columns - ax) * (by - ay)) / area
        first = 1 - second - third
        inside = (first > -0.02) & (second > -0.02) & (third > -0.02)
        weights = np.stack([first, second, third], -1)[inside]
        places[rows[inside], columns[inside]] = weights @ triangle
        is_drawn[rows[inside], columns[inside]] = True
    nearest = distance_transform_edt(~is_drawn, return_distances=False, return_indices=True)
    return places[tuple(nearest)]


def controls(radius, strength=1.0):
    return [(*part.origin, radius, strength) for part in PARTS if part.node.startswith(("lever", "button", "switch"))]


FIXED_BUTTONS = [
    on(panel, u, v, 42, 0.8)
    for panel, u, v in (
        ("left", -161, -94), ("left", -39, -96), ("left", 32, -97), ("centre", 139, -78), ("centre", -10, -96), ("right", -137, -99), ("right", -62, -101),
        ("right", -11, -60), ("right", 66, -98), ("right", 72, 200), ("right", -26, 100), ("outer_left", -4, 88), ("outer_left", 42, -4), ("outer_left", -30, -4),
        ("outer_left", -153, -14), ("outer_left", -7, -104), ("outer_right", -5, 213), ("outer_right", 46, 213), ("outer_right", 205, 279), ("outer_right", 47, -95),
        ("overhead_left", -166, 91), ("overhead_left", -164, 173), ("overhead_right", 214, 230), ("overhead_right", 224, 58), ("overhead_right", 299, 69),
        ("overhead_right", 416, 82), ("overhead_right", 473, 88),
    )
]  # fmt: skip
HANDSET = [on("right", 154, 90, 90, 1.0), on("right", 154, -20, 60, 0.6)]


def along(points, radius, strength=1.0, step=40):
    """Soft balls along a line."""
    result = []
    for start, end in zip(points, points[1:]):
        count = max(1, int(np.linalg.norm(np.subtract(end, start)) / step))
        result += [(*(np.asarray(start) + np.subtract(end, start) * k / count), radius, strength) for k in range(count + 1)]
    return result


def touched(name, places):
    x, s, z = np.moveaxis(places, -1, 0)
    side = np.abs(x)
    if name == "desk_skin":
        rim = along([(x, s, -4) for x, s in DESK_EDGE], 34, 0.95) + along([(-x, s, -4) for x, s in DESK_EDGE], 34, 0.95)
        box = along([(-176, 372, 56), (176, 372, 56)], 34, 0.7) + along([(-176, 60, 60), (-176, 372, 60)], 26, 0.6)
        return near(places, rim + box + controls(70, 0.9) + [(527, 312, 0, 80, 0.7), (-608, 375, 0, 170, 0.5)])
    if name == "panel_laminate":
        return near(places, controls(44, 0.9) + FIXED_BUTTONS + HANDSET)
    if name == "dash_skin":
        return near(places, along([(-700, -10, 470), (-300, -90, 330)], 40, 0.5) + along([(700, -10, 470), (300, -90, 330)], 40, 0.5))
    if name == "cab_lining_paint":
        window = [(sign * 1370, s, 40, 70, 0.9) for sign in (1, -1) for s in (600, 720, 820, 920, 1040)]
        rails = [(sign * 1340, 1228, z, 90, 0.6) for sign in (1, -1) for z in (-60, 100, 300, 500, 704)]
        return near(places, window + rails + [(-490, BULKHEAD, 200, 90, 0.8), (-530, BULKHEAD, 560, 90, 0.7), (470, BULKHEAD, 50, 130, 0.5), (470, BULKHEAD, 300, 130, 0.5)])
    if name == "cupboard_paint":
        latches = [(sign * 390, 470, -420, 80, 0.9) for sign in (1, -1)] + [(740, 1290, -100, 130, 0.9), (1080, 1290, -100, 130, 0.9), (900, 1276, -100, 120, 0.9)]
        latches += [(sign * 1000, 1030, -520, 80, 0.8) for sign in (1, -1)] + [(-1095, 820, -120, 210, 0.5), (1190, 700, -25, 150, 0.4)]
        return near(places, latches)
    if name == "cab_door_paint":
        return near(places, [(-306, BULKHEAD - 42, FLOOR + 1000, 120, 1.0), (-320, BULKHEAD - 42, FLOOR + 1250, 110, 0.7), (-250, BULKHEAD - 42, FLOOR + 1120, 130, 0.5)])
    if name == "cab_floor_vinyl":
        path = along([(0, 380, FLOOR), (-330, 640, FLOOR), (-420, 1000, FLOOR), (-300, 1350, FLOOR), (0, 1600, FLOOR)], 190, 0.9)
        return near(places, path + along([(-330, 640, FLOOR), (-760, 900, FLOOR)], 170, 0.6) + along([(420, 700, FLOOR), (420, 1200, FLOOR)], 150, 0.5))
    if name == "seat_cloth":
        return near(places, [(0, 730, -318, 190, 1.0), (0, 1000, 60, 170, 0.8), (0, 1030, 480, 90, 0.8)])
    if name == "seat_side_leather":
        return near(places, along([(-240, 520, -290), (-240, 900, -290)], 70, 1.0) + along([(240, 520, -290), (240, 900, -290)], 70, 0.8) + along([(-225, 960, -150), (-225, 1040, 260)], 70, 0.7))
    if name.startswith("armrest"):
        return ramp(s, 800, 580) * ramp(z, -110, -70)
    if name == "moulded_plastic":
        return near(places, [on("right", 154, 90, 75), on("right", 154, 160, 60, 0.6), on("right", 154, 20, 60, 0.6), on("outer_right", 47, -85, 70, 0.7), on("outer_right", 200, 28, 60, 0.4)])
    if name == "window_frame_paint":
        rails = [(sign * 1290, 1228, z, 140, 0.9) for sign in (1, -1) for z in (0, 150, 300, 450, 600)] + [(470, BULKHEAD - 60, z, 120, 0.9) for z in (-150, 0, 150, 280)]
        return near(places, rails + [(sign * 1370, 820, 60, 170, 0.9) for sign in (1, -1)])
    if name in ("cab_floor_plate", "pedal_steel"):
        return near(places, [(0, 120, FLOOR + 160, 170, 1.0), (-1, 1290, FLOOR, 260, 0.6), (-960, 820, FLOOR + 60, 200, 0.7)])
    return np.zeros(side.shape, np.float32)


def kicked(name, places):
    """Marks of shoes and bags: long, level, near the floor."""
    x, s, z = np.moveaxis(places, -1, 0)
    height = z - FLOOR
    if name == "cab_floor_vinyl":
        marks = noise(places, (120, 9, 50), 2)
        return ramp(marks, 0.70, 0.82) * ramp(noise(places, 260), 0.45, 0.65)
    marks = noise(places, (90, 90, 5), 2)
    low = ramp(height, 330, 60) + 0.5 * ramp(height, 700, 300)
    if name in ("cupboard_paint", "cab_lining_paint", "cab_door_paint", "moulded_plastic", "cab_floor_plate"):
        return np.clip(ramp(marks, 0.68, 0.80) * low * ramp(noise(places, 160), 0.35, 0.6), 0, 1)
    return np.zeros(height.shape, np.float32)


def clouds(name, places):
    """Slow variation of the tone. On the ceiling and the linings, stretched along the way water and dust run."""
    if name == "cab_ceiling_paint":
        return ramp(noise(places, (60, 700, 300)), 0.42, 0.72)
    if name in ("cab_lining_paint", "cupboard_paint", "cab_door_paint"):
        return ramp(noise(places, (110, 110, 900)), 0.42, 0.74)
    return ramp(noise(places, 170), 0.38, 0.72)


def scratches(name, side, touched_places):
    """Thin straight marks, more of them where the hands and the bags pass."""
    random = np.random.default_rng(sum(name.encode()))
    count = {"desk_skin": 900, "cab_floor_vinyl": 700, "pedal_steel": 500, "cab_floor_plate": 500}.get(name, 220)
    image = Image.new("L", (side, side))
    draw = ImageDraw.Draw(image)
    half = touched_places.shape[0]
    for _ in range(count):
        x, y = random.uniform(0, side, 2)
        if random.random() > 0.12 + touched_places[int(y * half / side), int(x * half / side)]:
            continue
        length, angle = side * random.lognormal(-5.3, 0.7), random.uniform(0, np.pi)
        end = x + length * np.cos(angle), y + length * np.sin(angle)
        draw.line([(x, y), end], fill=int(random.uniform(60, 255)), width=1 + (side > 2048))
    return image


# Millimetres.
SCRATCH_DEPTH = 0.09


def normals(places, scratched):
    """Of the scratches, in tangent space, green upwards on the image. The grain comes from the tiling surfaces."""
    texel = float(np.median(np.linalg.norm(np.diff(places, axis=1), axis=-1)[::4, ::4])) * places.shape[1] / scratched.width
    by_row, by_column = np.gradient(np.asarray(scratched, np.float32) / -255 * SCRATCH_DEPTH / max(texel, 1e-3))
    normal = np.stack([-by_column, by_row, np.ones_like(by_row)], -1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return Image.fromarray(np.round(normal * 127 + 128).astype(np.uint8))


# Red letters stuck on the right overhead panel: (panel, u, v, degrees, width, height, lines of (v, size, text)).
STENCIL = ("overhead_right", 130, 124, 6, 150, 70, ((15, 11, "Vitesse limite"), (-13, 15, "160 km/h")))


def stencil(places):
    name, u, v, degrees, width, height, lines = STENCIL
    scale = 6
    image = Image.new("L", (width * scale, height * scale))
    for y, size, text in lines:
        font = ImageFont.load_default(size=size * scale * 1.4)
        ImageDraw.Draw(image).text((width * scale / 2, (height / 2 - y) * scale), text, fill=255, font=font, anchor="mm", stroke_width=round(size * scale * 0.05))
    panel, turn = PANELS[name], np.radians(degrees)
    offset = places - np.asarray(panel.origin, np.float32)
    x, y, lift = (offset @ np.asarray(axis, np.float32) for axis in (panel.u, panel.v, panel.w))
    x, y = x - u, y - v
    column = ((x * np.cos(turn) + y * np.sin(turn)) + width / 2) * scale
    row = (height / 2 - (y * np.cos(turn) - x * np.sin(turn))) * scale
    letters = map_coordinates(np.asarray(image, np.float32), [row, column], order=1, cval=0)
    return Image.fromarray(np.where(np.abs(lift) < 0.5, letters, 0).astype(np.uint8))


def write_masks(model, sides, directory):
    """`<material>_<kind>.png`, at half the side of the texture, and the scratches at its full side."""
    directory.mkdir(parents=True, exist_ok=True)
    for name, corners, coordinates in read_model(model):
        if name not in sides:
            continue
        places = places_of_texels(corners, coordinates, sides[name] // 2)
        uneven = 0.55 + 0.9 * (noise(places, 45) - 0.5) + 0.7 * (noise(places, 9, 2) - 0.5)
        hands = np.clip(touched(name, places) * np.clip(uneven, 0, 1) * 1.6, 0, 1)
        masks = {"touched": hands, "kicked": kicked(name, places), "clouds": clouds(name, places)}
        for kind, mask in masks.items():
            Image.fromarray(np.round(mask * 255).astype(np.uint8)).save(directory / f"{name}_{kind}.png")
        scratched = scratches(name, sides[name], hands)
        scratched.save(directory / f"{name}_scratched.png")
        normals(places, scratched).save(directory / f"{name}_normal.png")
        if name == "panel_laminate":
            stencil(places_of_texels(corners, coordinates, sides[name])).save(directory / "stencil.png")
