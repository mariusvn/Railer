"""Builds and paints the outside of the BB 7200, with assets/cad/shared/vehicle_build.py.

python assets/cad/bb7200/outside_build.py [--scale N] [--only-shapes | --only-paint [UNIT ...]] [DIRECTORY]

Without a directory, writes in `build/look/vehicles/bb7200/`.
"""

import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "shared")]

from vehicle_build import Vehicle, main  # noqa: E402

import numpy as np  # noqa: E402
from painting_tools import noise, ramp  # noqa: E402
from weathering import around, box, columns, common, runs_below  # noqa: E402

UNITS = {"bb7200_body": (4096, 0.016), "bb7200_gear": (2048, 0.018), "bb7200_roof": (4096, 0.016), "bb7200_bogie": (4096, 0.02)}
PIVOT, WHEELBASE, WHEEL_RADIUS = 4.847, 2.8, 0.625
# Metres. Joints of the pantograph over cab 1, each one from the one before: see pantographs.py. The axis of each wiper.
LOWERED, LOWER_ARM, UPPER_ARM = (math.radians(4.4), math.radians(0.3)), 1.48, 2.03
JOINTS = [("lower_arm", -4.5, 4.01), ("upper_arm", LOWER_ARM * math.cos(LOWERED[0]), LOWER_ARM * math.sin(LOWERED[0])), ("head", -UPPER_ARM * math.cos(LOWERED[1]), UPPER_ARM * math.sin(LOWERED[1]))]
WIPER = (0.655, -7.9445, 3.262)
# Ends of the filters of the sides along the locomotive, their foot and their top. Louvres of the hood on the roof.
FILTERS, LOUVRES = (-4.352, 4.352, 1.977, 3.088), (-1.68, 1.56)


def node(*parts, parent=None, place=(0, 0, 0), is_turned=False):
    return {"parent": parent, "place": place, "parts": [[part, is_turned] for part in parts]}


def pantograph(prefix, sign):
    parents = ["body", *(f"{prefix}_{name}" for name, _, _ in JOINTS)]
    return {f"{prefix}_{name}": node(name, parent=parents[k], place=(0, sign * y, z), is_turned=sign < 0) for k, (name, y, z) in enumerate(JOINTS)}


NODES = {
    "body": {"parent": None, "place": (0, 0, 0), "parts": [["middle", False], ["middle", True], ["equipment", False], ["tanks", False], ["number_1", False], ["number_2", True]]},
    "cab_front": node("shell", "gear", "lenses", "glass", "inside", parent="body"),
    "cab_rear": node("shell", "gear", "lenses", "glass", "inside", parent="body", is_turned=True),
    **pantograph("front_pantograph", 1),
    **pantograph("pantograph", -1),
    **{f"wiper_{end}_{side}": node(f"wiper_{side}", parent="body", place=(sign * x * WIPER[0], sign * WIPER[1], WIPER[2]), is_turned=sign < 0) for end, sign in (("front", 1), ("rear", -1)) for side, x in (("left", 1), ("right", -1))},
    "bogie_1": node("bogie", place=(0, -PIVOT, 0)),
    "bogie_2": node("bogie", place=(0, PIVOT, 0), is_turned=True),
    **{f"wheelset_{k + 1}": node("wheelset", parent=f"bogie_{k // 2 + 1}", place=(0, (k % 2 - 0.5) * WHEELBASE, WHEEL_RADIUS)) for k in range(4)},
}


def looks(painting):
    """Masks and layers of each unit, for the painting of the wagons. Compared with BB 7338 at Sete in 2018, a clean locomotive:
    pale dust on the sides, dark water below the filters, brown ends and bogies."""
    patches_of = lambda places, size: ramp(noise(places, size, 3), 0.25, 0.7)

    def body_masks(node, x, y, z, normals):
        masks = painting.wall_masks(node, x, y, z, normals, dust_top=1.5)
        return {"clouds": masks["clouds"], "splash": masks["splash"], "roof": ramp(z, 3.38, 3.5) * (0.35 + 0.65 * ramp(noise(np.stack([x, y, z], -1), 0.5, 4), 0.25, 0.7))}

    def body_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 1.1, 2.9, chipped=0.2)
        on_side, patches = np.abs(x) > 1.3, patches_of(np.stack([x, y, z], -1), 0.12)
        first, last, foot, top = FILTERS
        in_filter = on_side * box(y, first, last) * box(z, foot, top)
        below = np.maximum(runs_below(x, y, z, normals, first, last, foot, 0.5), 0.6 * around(y, z, first, last, foot, top, 0.03) * patches)
        # Water of the groove of the roof, down the white strip. Below the corners of the doors.
        strip = runs_below(x, y, z, normals, -8.1, 8.1, 3.4, 0.3)
        doors = sum(runs_below(x, y, z, normals, sign * at - 0.05, sign * at + 0.05, 1.33, 0.2) for sign in (-1, 1) for at in (6.0, 6.75))
        result["film"] = result["film"] * (1 - 0.7 * in_filter)
        result["runs"] = np.maximum(below, np.maximum(0.55 * strip, 0.7 * doors)) * on_side
        result["lint"] = in_filter * (0.3 + 0.7 * patches) * ramp(z, top, foot + 0.3)
        return result

    def roof_masks(node, x, y, z, normals):
        masks = painting.wall_masks(node, x, y, z, normals)
        # Carbon and copper of the strips around the pantographs.
        carbon = (node == 0) * np.exp(-(((np.abs(y) - 4.3) / 1.5) ** 2)) * ramp(noise(np.stack([x, y, z], -1), 0.3, 4), 0.2, 0.65)
        return {"clouds": masks["clouds"], "soot": masks["soot"], "carbon": carbon}

    def roof_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 3.6, 4.3, chipped=0.3)
        patches = patches_of(np.stack([x, y, z], -1), 0.15)
        # The hot air of the resistors browns the louvres and the deck beside them.
        beside = (node == 0) * box(y, *LOUVRES, 0.1) * (np.abs(x) > 0.3)
        result["burnt"] = beside * np.where(z > 3.64, 0.45 + 0.55 * patches, np.exp(-((np.abs(x) - 0.44) / 0.25)) * patches).clip(0, 1)
        return result

    def gear_masks(node, x, y, z, normals):
        masks = painting.wall_masks(node, x, y, z, normals, dust_top=1.3)
        # Hoses, coupling and buffers stay dark: oil and grease rather than dust.
        is_dark = (np.abs(y) > 8.16) & (z < 1.38)
        return {name: masks[name] * np.where(is_dark, 0.15, 1) for name in ("clouds", "splash")}

    def gear_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.4, 1.5, chipped=0.6)
        places = np.stack([x, y, z], -1)
        drips = ramp(columns(x, y, z, normals, 0.035, 2.0), 0.42, 0.7)
        is_dark = (np.abs(y) > 8.16) & (z < 1.38)
        # The deflector is brown all over, the beam gets darker towards its foot.
        result["brown"] = np.where(is_dark, 0.15, (0.1 + 0.9 * ramp(z, 1.25, 0.6)) * (0.35 + 0.35 * patches_of(places, 0.4) + 0.3 * drips))
        result["grease"] = ramp(np.abs(y), 8.55, 8.7) * ramp(noise(places, 0.06, 3), 0.25, 0.6) * (z < 1.35)
        return result

    def bogie_masks(node, x, y, z, normals):
        places, is_wheel, radius = np.stack([x, y, z], -1), node == 1, np.hypot(y, z)
        clouds = ramp(noise(places, 0.3, 4), 0.36, 0.64)
        near_box = np.exp(-(((np.abs(y) - 1.4) / 0.16) ** 2) - ((z - 0.625) / 0.18) ** 2) * ramp(np.abs(x), 1.2, 1.3)
        return {
            "clouds": clouds * np.where(is_wheel, radius < 0.6, 1),
            "splash": ramp(normals[..., 2], 0.25, 0.8) * (0.55 + 0.45 * clouds) * ~is_wheel,
            "grease": np.where(is_wheel, np.exp(-(((radius - 0.15) / 0.05) ** 2)), near_box) * ramp(noise(places, (0.03, 0.03, 0.12), 4), 0.4, 0.7),
        }

    def bogie_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.2, 1.1, hollow_reach=1.25)
        is_wheel = node == 1
        rubbed = np.where(is_wheel, np.hypot(y, z) < 0.6, 1)
        bare = ramp(edges, 0.4, 0.7) * ~is_wheel * ramp(noise(np.stack([x, y, z], -1), 0.05, 3), 0.4, 0.6)
        return {"film": result["film"] * ~is_wheel, "hollows": result["hollows"] * rubbed, "rust": result["rust"] * rubbed, "bare": bare}

    return {
        "bb7200_body": (body_masks, [
            ("Faded paint", "#D0CFC4", 0.62, 0.0, 0.1, "clouds"), ("Film of dirt", "#5E564B", 0.74, 0.0, 0.2, "film"), ("Dust of the roof", "#4F4A42", 0.9, 0.0, 0.34, "roof"), ("Dirty water", "#3D352C", 0.74, 0.0, 0.42, "runs"),
            ("Dust in the filters", "#5B5044", 0.95, 0.0, 0.3, "lint"), ("Dust of the track", "#6A5A47", 0.92, 0.0, 0.22, "splash"), ("Dirt in the hollows", "#1F1A16", 0.9, 0.0, 0.8, "hollows"),
            ("Chipped paint", "#5B4A3E", 0.8, 0.0, 0.7, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.35, "rust"),
        ], body_dirt),
        "bb7200_gear": (gear_masks, [
            ("Faded paint", "#8D867A", 0.65, 0.0, 0.12, "clouds"), ("Film of dirt", "#453C33", 0.78, 0.0, 0.36, "film"), ("Brown water", "#43321F", 0.88, 0.0, 0.55, "brown"), ("Dust of the track", "#5B4A39", 0.94, 0.0, 0.34, "splash"),
            ("Dirt in the hollows", "#1B1613", 0.9, 0.0, 0.88, "hollows"), ("Grease", "#14110E", 0.38, 0.0, 0.6, "grease"), ("Chipped paint", "#3E2C22", 0.82, 0.0, 0.8, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.5, "rust"),
        ], gear_dirt),
        "bb7200_roof": (roof_masks, [
            ("Faded paint", "#A9A89E", 0.65, 0.0, 0.14, "clouds"), ("Film of dirt", "#453E36", 0.82, 0.0, 0.4, "film"), ("Soot on the top", "#2B2624", 0.88, 0.0, 0.4, "soot"), ("Burnt dust of the resistors", "#57402E", 0.92, 0.0, 0.5, "burnt"),
            ("Carbon of the strips", "#1E1C1B", 0.9, 0.0, 0.5, "carbon"), ("Dirt in the hollows", "#1A1613", 0.9, 0.0, 0.88, "hollows"), ("Chipped paint", "#5B4A3E", 0.8, 0.0, 0.7, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.5, "rust"),
        ], roof_dirt),
        "bb7200_bogie": (bogie_masks, [
            ("Brake dust", "#54402F", 0.95, 0.0, 0.46, "clouds"), ("Film of dirt", "#2C251F", 0.85, 0.0, 0.5, "film"), ("Dust on the ledges", "#74624C", 0.97, 0.0, 0.55, "splash"),
            ("Dirt in the hollows", "#120E0B", 0.92, 0.0, 0.94, "hollows"), ("Bare metal", "#7B746B", 0.42, 0.8, 0.4, "bare"), ("Rust", "#6B3A20", 0.92, 0.0, 0.6, "rust"), ("Grease", "#100D0A", 0.3, 0.0, 0.8, "grease"),
        ], bogie_dirt),
    }  # fmt: skip


if __name__ == "__main__":
    main(Vehicle("bb7200", HERE / "locomotive.py", UNITS, NODES, looks, "bb7200_fittings"))
