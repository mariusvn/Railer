"""Builds and paints the outside of the Z 56300, with assets/cad/shared/vehicle_build.py.

python assets/cad/z56300/outside_build.py [--scale N] [--only-shapes | --only-paint [UNIT ...]] [DIRECTORY]

Without a directory, writes in `build/look/vehicles/z56300/`.
"""

import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "shared"), str(HERE)]

from vehicle_build import Vehicle, main  # noqa: E402

import numpy as np  # noqa: E402
import dimensions as size  # noqa: E402
import saloon_layout  # noqa: E402
from painting_tools import noise, ramp  # noqa: E402
from weathering import columns, common  # noqa: E402

UNITS = {"z56300_nose": (4096, 0.05), "z56300_ends": (4096, 0.016), "z56300_double": (4096, 0.016), "z56300_single": (4096, 0.016), "z56300_running": (4096, 0.02)}
UNITS |= saloon_layout.UNITS
FRONT = -size.TRAIN_LENGTH / 2
# Places of the doors, in the axes of cars.py, and of the hinge of each pantograph from the middle of its car.
END_DOORS, SINGLE_DOORS = {1: 10950, 6: 7225}, (3200, 6820)
PANTOGRAPHS = {3: -2710, 5: 3290}
HINGE_Z, LOWER_ARM, UPPER_ARM, LOWERED = 3960, 1500, 2040, (1.5, 2.0)
ELBOW = (LOWER_ARM * math.cos(math.radians(LOWERED[0])), LOWER_ARM * math.sin(math.radians(LOWERED[0])))
HEAD = (-UPPER_ARM * math.cos(math.radians(LOWERED[1])), UPPER_ARM * math.sin(math.radians(LOWERED[1])))
WIPER = (0, size.nose_point(0, 2290, 45)[1], 2290)


def node(*parts, parent=None, place=(0, 0, 0)):
    """`parts` are names, or (name, whether it is turned by half a turn)."""
    return {"parent": parent, "place": tuple(round(value / 1000, 5) for value in place), "parts": [[part, False] if isinstance(part, str) else list(part) for part in parts]}


def add_doors(nodes, car, middle, color):
    """Four leaves around each door, named after the sides of the train. `middle` is that of the door in the axes of the car."""
    x, z = size.on_skin(size.along(size.DOOR[0]))
    for side in (1, -1):
        for is_front in (True, False):
            y = middle + (-1 if is_front else 1) * size.DOOR_HALF / 2
            # A leaf is drawn for the left side. Half a turn brings it to the right one, where the front becomes the rear.
            drawn = "front" if is_front == (side > 0) else "rear"
            name = f"door_{car}_{'left' if side > 0 else 'right'}_{'front' if is_front else 'rear'}"
            nodes[name] = node((f"{color}_leaf_{drawn}", side < 0), ("leaf_glass", side < 0), parent=f"car_{car.split('_')[0]}", place=(side * x, y, z))


def build_nodes():
    nodes = {}
    for car, length in enumerate(size.CAR_LENGTHS, 1):
        place = (0, FRONT + size.BODY_MIDDLES[car - 1], 0)
        if car in (1, 6):
            # The nose is drawn from the coupler, which is not at the same distance from the middle of both bodies.
            is_rear, name = car == 6, {1: "end_single", 6: "end_double"}[car]
            coupler = (0, (size.TRAIN_LENGTH if is_rear else 0) - size.BODY_MIDDLES[car - 1], 0)
            nodes[f"car_{car}"] = node((name, is_rear), (f"{name}_glass", is_rear), place=place)
            nodes[f"nose_{car}"] = node(("nose", is_rear), ("nose_glass", is_rear), ("nose_inside", is_rear), ("lenses", is_rear), parent=f"car_{car}", place=coupler)
            nodes[f"wiper_{car}"] = node(("wiper", is_rear), parent=f"nose_{car}", place=(0, (-1 if is_rear else 1) * WIPER[1], WIPER[2]))
            nodes[f"saloon_{car}"] = node(*saloon_layout.PARTS[car], parent=f"car_{car}")
            sign = -1 if is_rear else 1
            add_doors(nodes, f"{car}", coupler[1] + sign * END_DOORS[car], "navy")
            continue
        name = {2: "double_long", 4: "double_short"}.get(car, "single")
        both = lambda part: ((part, False), (part, True))
        nodes[f"car_{car}"] = node(*both(name), *both(f"{name}_glass"), place=place)
        nodes[f"saloon_{car}"] = node(*saloon_layout.PARTS[car], parent=f"car_{car}")
        if car in PANTOGRAPHS:
            for index, door in enumerate(SINGLE_DOORS, 1):
                add_doors(nodes, f"{car}_{index}", door - length / 2, "red")
            y = PANTOGRAPHS[car]
            # The elbow points to the front of the train, at both ends.
            nodes[f"pantograph_base_{car}"] = node(("pantograph_base", True), parent=f"car_{car}", place=(0, y, 0))
            carrier, above = f"car_{car}", (0, y, HINGE_Z)
            for part, offset in (("lower_arm", above), ("upper_arm", (0, -ELBOW[0], ELBOW[1])), ("head", (0, -HEAD[0], HEAD[1]))):
                nodes[f"pantograph_{car}_{part}"] = node((f"arm_pantograph_{part}", True), parent=carrier, place=offset)
                carrier = f"pantograph_{car}_{part}"
    for number, pivot in enumerate(size.BOGIE_PIVOTS, 1):
        is_end = number in (1, 7)
        nodes[f"bogie_{number}"] = node(("end_bogie" if is_end else "jacobs_bogie", number == 7), place=(0, FRONT + pivot, 0))
        half = (size.END_WHEELBASE if is_end else size.JACOBS_WHEELBASE) / 2
        for index, y in enumerate((-half, half)):
            nodes[f"wheelset_{2 * number - 1 + index}"] = node("wheelset", parent=f"bogie_{number}", place=(0, y, size.WHEEL_RADIUS))
    return nodes


def looks(painting):
    """Masks and layers of each unit, for the painting of the wagons. A passenger train goes through the washer: clean sides with a
    little water below the roof, dust on the skirts, and the dirt stays on the roof, in the joints and on the bogies."""

    def body_masks(node, x, y, z, normals):
        masks, places = painting.wall_masks(node, x, y, z, normals, dust_top=1.25), np.stack([x, y, z], -1)
        on_roof = ramp(z, 3.25, 3.32)
        return {
            "clouds": masks["clouds"],
            "soot": ramp(z, 3.3, 3.9) * ramp(normals[..., 2], 0.1, 0.8) * ramp(noise(places, 0.5, 4), 0.2, 0.75),
            "splash": ramp(z, 1.15, 0.45) * (0.3 + 0.7 * ramp(noise(places, 0.35, 4), 0.35, 0.65)),
            "roof_dirt": on_roof * (0.3 + 0.7 * ramp(noise(places, 0.3, 4), 0.3, 0.7)),
        }

    def body_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.45, 3.3, chipped=0.2)
        places, upright = np.stack([x, y, z], -1), 1 - normals[..., 2] ** 2
        drips, patches = ramp(columns(x, y, z, normals, 0.03, 2.2), 0.45, 0.72), ramp(noise(places, 0.45, 3), 0.3, 0.7)
        # Water of the roof runs over the red band, brown water dries on the skirts.
        below_roof = ramp(z, 2.5, 3.3) ** 1.5 * (z < 3.32) * drips * patches
        skirts = ramp(z, 1.0, 0.5) * (0.25 + 0.75 * drips) * (0.35 + 0.65 * patches)
        # Insects on what meets the air.
        insects = ramp(-normals[..., 1], 0.25, 0.7) * ramp(z, 0.9, 1.5) * ramp(noise(places, 0.009, 2), 0.78, 0.84) * ramp(noise(places, 0.3, 2), 0.3, 0.6)
        return result | {"runs": below_roof * upright, "skirts": skirts * upright, "insects": insects}

    def gear_masks(node, x, y, z, normals):
        places = np.stack([x + 3 * node, y, z], -1)
        # Nodes in the order of their names: arms of the pantograph, end bogie, Jacobs bogie, base, wheelset.
        is_wheel, is_roof, radius = node == 6, (node <= 2) | (node == 5), np.hypot(y, z)
        clouds, low = ramp(noise(places, 0.25, 4), 0.38, 0.66), np.where(is_roof, 0.25, 1)
        rubbed = np.where(is_wheel, radius < 0.41, 1)
        return {
            "clouds": clouds * rubbed * low,
            "splash": ramp(normals[..., 2], 0.35, 0.8) * (0.4 + 0.6 * clouds) * ~is_wheel * low,
            "grease": np.where(is_wheel, np.exp(-(((radius - 0.1) / 0.04) ** 2)), 0) * ramp(noise(places, 0.03, 4), 0.45, 0.75),
        }

    def gear_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.2, 1.0, hollow_reach=1.25)
        is_wheel, is_roof = node == 6, (node <= 2) | (node == 5)
        rubbed, low = np.where(is_wheel, np.hypot(y, z) < 0.41, 1), np.where(is_roof, 0.35, 1)
        bare = ramp(edges, 0.45, 0.75) * ~is_wheel * ramp(noise(np.stack([x, y, z], -1), 0.05, 3), 0.42, 0.62)
        return {"film": result["film"] * ~is_wheel * low, "hollows": result["hollows"] * rubbed * np.where(is_roof, 0.6, 1), "rust": result["rust"] * rubbed * low, "bare": bare}

    body = lambda *extra: [
        ("Faded paint", "#A5A6A4", 0.45, 0.1, 0.05, "clouds"), ("Film of dirt", "#57514A", 0.6, 0.0, 0.11, "film"), ("Grime of the roof", "#4C4943", 0.85, 0.0, 0.34, "roof_dirt"),
        ("Soot on the top", "#3A3631", 0.88, 0.0, 0.36, "soot"), ("Water below the roof", "#4A443C", 0.62, 0.0, 0.24, "runs"), ("Dust of the track", "#6A5A47", 0.9, 0.0, 0.34, "splash"),
        ("Brown water", "#4A3A28", 0.85, 0.0, 0.36, "skirts"), ("Dirt in the hollows", "#221F1B", 0.9, 0.0, 0.6, "hollows"), *extra, ("Chipped paint", "#6E7072", 0.6, 0.2, 0.4, "chips"),
    ]
    sides = (body_masks, body(), body_dirt)
    return {
        "z56300_nose": (body_masks, body(("Insects", "#8A8268", 0.8, 0.0, 0.5, "insects")), body_dirt),
        "z56300_ends": sides,
        "z56300_double": sides,
        "z56300_single": sides,
        "z56300_running": (gear_masks, [
            ("Brake dust", "#54433A", 0.95, 0.0, 0.45, "clouds"), ("Film of dirt", "#2C251F", 0.85, 0.0, 0.42, "film"), ("Dust on the ledges", "#75644F", 0.97, 0.0, 0.52, "splash"),
            ("Dirt in the hollows", "#15110D", 0.92, 0.0, 0.88, "hollows"), ("Bare metal", "#7B746B", 0.42, 0.8, 0.32, "bare"), ("Rust", "#6B3A20", 0.92, 0.0, 0.4, "rust"), ("Grease", "#16120E", 0.36, 0.0, 0.7, "grease"),
        ], gear_dirt),
    } | saloon_layout.looks(painting)  # fmt: skip


if __name__ == "__main__":
    main(Vehicle("z56300", HERE / "train.py", UNITS, build_nodes(), looks, "z56300_fittings"))
