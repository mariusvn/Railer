"""Builds and paints the outside of the CC 6500, with assets/cad/shared/vehicle_build.py.

python assets/cad/cc6500/outside_build.py [--scale N] [--only-shapes | --only-paint [UNIT ...]] [DIRECTORY]

Without a directory, writes in `build/look/vehicles/cc6500/`.
"""

import importlib.util
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "shared")]

from vehicle_build import Vehicle, main  # noqa: E402

import numpy as np  # noqa: E402
from painting_tools import noise, ramp  # noqa: E402
from weathering import around, box, columns, common, runs_below  # noqa: E402

# By its path: painting tools of other folders have modules with the same name.
_specification = importlib.util.spec_from_file_location("cc6500_dimensions", HERE / "dimensions.py")
size = importlib.util.module_from_spec(_specification)
_specification.loader.exec_module(size)

UNITS = {"cc6500_body": (4096, 0.02), "cc6500_cab": (4096, 0.02), "cc6500_roof": (4096, 0.02), "cc6500_bogie": (4096, 0.02)}
PIVOT, AXLE, WHEEL_RADIUS = size.PIVOT / 1000, size.AXLE_SPACING / 1000, size.WHEEL_RADIUS / 1000
# Metres: the axis of each wiper, on the front of cab 1. The other end is turned by half a turn.
WIPER = (0.636, -9.224, 3.322)


def node(*parts, parent=None, place=(0, 0, 0), is_turned=False):
    return {"parent": parent, "place": place, "parts": [[part, is_turned] for part in parts]}


def pantograph(prefix, is_turned):
    """Its three moving parts, each on the joint that carries it."""
    way = -1 if is_turned else 1
    (y, z), elbow, head = size.PANTOGRAPH_HINGE, size.elbow_offset(), size.head_offset()
    metres = lambda a, b: (0, way * a / 1000, b / 1000)
    return {
        f"{prefix}_lower_arm": node("lower_arm", parent="body", place=metres(y, z), is_turned=is_turned),
        f"{prefix}_upper_arm": node("upper_arm", parent=f"{prefix}_lower_arm", place=metres(*elbow), is_turned=is_turned),
        f"{prefix}_head": node("pantograph_head", parent=f"{prefix}_upper_arm", place=metres(*head), is_turned=is_turned),
    }


x, y, z = WIPER
NODES = {
    "body": {"parent": None, "place": (0, 0, 0), "parts": [["half", False], ["half", True], ["roof_half", False], ["roof_half", True], ["roof_middle", False], ["underframe", False], ["underframe", True], ["tank", False], ["cab_numbers", False]]},
    "cab_front": node("cab_shell", "end_gear", "lenses", "glass", "inside", parent="body"),
    "cab_rear": node("cab_shell", "end_gear", "lenses", "glass", "inside", parent="body", is_turned=True),
    "wiper_front_left": node("wiper_left", parent="body", place=(x, y, z)),
    "wiper_front_right": node("wiper_right", parent="body", place=(-x, y, z)),
    "wiper_rear_left": node("wiper_left", parent="body", place=(-x, -y, z), is_turned=True),
    "wiper_rear_right": node("wiper_right", parent="body", place=(x, -y, z), is_turned=True),
    **pantograph("pantograph", True),
    **pantograph("front_pantograph", False),
    "bogie_1": node("bogie", place=(0, -PIVOT, 0)),
    "bogie_2": node("bogie", place=(0, PIVOT, 0), is_turned=True),
    **{f"wheelset_middle_{k}": node("wheelset", parent=f"bogie_{k}", place=(0, 0, WHEEL_RADIUS)) for k in (1, 2)},
    **{f"wheelset_{k + 1}": node("wheelset", parent=f"bogie_{k // 2 + 1}", place=(0, (k % 2 * 2 - 1) * AXLE, WHEEL_RADIUS)) for k in range(4)},
}


def looks(painting):
    """Masks and layers of each unit, for the painting of the wagons: a locomotive in service that is washed and repainted, with
    brake dust on its bogies, black louvres, and brown water below them."""
    metres = lambda *values: [value / 1000 for value in values]
    louvre_low, eaves = metres(size.LOUVRE_LOW, size.EAVES)
    scoop_first, scoop_last, scoop_low, scoop_high = metres(*size.SCOOPS)
    window_first, window_last, window_low, _ = metres(*size.DOOR_WINDOW)

    def side_masks(node, x, y, z, normals):
        masks = painting.wall_masks(node, x, y, z, normals, dust_top=1.55)
        below = (node > 0) | (z < 1.11)
        return {
            "clouds": masks["clouds"],
            "splash": np.where(below, 0.5 * ramp(normals[..., 2], -0.2, 0.8) + 0.5 * masks["splash"], masks["splash"]),
            "soot": masks["soot"] * (z > 3.3),
        }

    def side_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 1.1, 2.6, chipped=0.15)
        places, is_wall = np.stack([x, y, z], -1), node == 0
        patches = ramp(noise(places, 0.25, 3), 0.25, 0.7)
        # Each slat is washed at its lip, and dark where it goes under the next one.
        up_the_slat = ((z - louvre_low) / ((eaves - louvre_low) / size.SLATS)) % 1
        end = metres(size.LOUVRE_FOOT)[0] + (z - louvre_low) * (size.LOUVRE_HEAD - size.LOUVRE_FOOT) / (size.EAVES - size.LOUVRE_LOW)
        on_louvre = is_wall & (np.abs(x) > 1.4) & (z > louvre_low) & (z < eaves) & (np.abs(y) < end)
        louvres = on_louvre * np.maximum(0.9 * ramp(up_the_slat, 0.5, 0.95), 0.3 * patches)
        # The air intakes of the motors, on one side only.
        on_intake = is_wall & (x < -1.3) & (y < 0)
        blades = on_intake * box(-y, scoop_first, scoop_last, 0.005) * box(z, scoop_low, scoop_high, 0.005) * (0.2 + 0.5 * patches)
        rim = on_intake * around(-y, z, scoop_first, scoop_last, scoop_low, scoop_high, 0.05) * patches
        runs = np.maximum(runs_below(x, y, z, normals, -5.35, 5.35, louvre_low + 0.005, 0.5), on_intake * runs_below(x, y, z, normals, -scoop_last, -scoop_first, scoop_low, 0.3))
        brown = ~is_wall * (0.45 + 0.35 * patches + 0.2 * ramp(columns(x, y, z, normals, 0.035, 2.0), 0.42, 0.7))
        return result | {"louvres": np.maximum(louvres, np.maximum(blades, 0.6 * rim)), "runs": runs * is_wall, "brown": brown}

    def cab_masks(node, x, y, z, normals):
        masks = painting.wall_masks(node, x, y, z, normals, dust_top=1.4)
        places = np.stack([x, y, z], -1)
        return {
            "clouds": masks["clouds"],
            # Buffers, hoses and coupling stay dark.
            "splash": masks["splash"] * np.where((node == 1) & (y < -9.5) & (z < 1.3), 0.25, 1),
            "insects": ramp(-normals[..., 1], 0.5, 0.95) * (y < -8.6) * (z > 1.48) * ramp(noise(places, 0.011, 2), 0.74, 0.8) * ramp(noise(places, 0.5, 3), 0.35, 0.6),
            "walked": ramp(normals[..., 2], 0.8, 0.95) * ((z > 1.43) & (z < 1.49) | (z > 2.3) & (z < 2.62)) * ramp(noise(places, 0.12, 3), 0.35, 0.65),
        }

    def cab_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 1.1, 2.6, chipped=0.15)
        # Below both lower corners of the windows of the doors, and below the windscreens on the nose.
        sides = np.maximum(runs_below(x, y, z, normals, -window_last - 0.03, -window_last + 0.06, window_low, 0.6), runs_below(x, y, z, normals, -window_first - 0.06, -window_first + 0.03, window_low, 0.6)) * (np.abs(x) > 1.3)
        nose = box(z, 1.5, 2.62, 0.02) * (y < -8.9) * ramp(columns(x, y, z, normals, 0.03, 2.5), 0.5, 0.75) * 0.5
        grease = (node == 1) * ramp(-y, 9.6, 9.9) * (z < 1.3) * ramp(noise(np.stack([x, y, z], -1), 0.06, 3), 0.25, 0.6)
        return result | {"runs": np.maximum(sides, nose), "grease": grease}

    def roof_masks(node, x, y, z, normals):
        places = np.stack([x + 3.1 * node, y, z], -1)
        up = ramp(normals[..., 2], 0.1, 0.9)
        masks = painting.wall_masks(node, x, y, z, normals, dust_top=0.1)
        # Copper and carbon worn off the wire fall around the pantographs.
        near = np.where(node == 0, np.exp(-(((np.abs(y) - 5.5) / 1.4) ** 2)), 0.5)
        return {
            "clouds": masks["clouds"],
            "rubbings": up * near * ramp(noise(places, 0.22, 4), 0.3, 0.68),
            "soot": up * ramp(noise(places, 0.6, 4), 0.25, 0.7),
            "droplets": up * ramp(noise(places, 0.05, 2), 0.72, 0.8),
        }

    def roof_dirt(masks, hollows, edges, node, x, y, z, normals):
        return common(hollows, edges, x, y, z, normals, 3.3, 4.2, chipped=0.3)

    def gear_masks(node, x, y, z, normals):
        places, is_wheel = np.stack([x, y, z], -1), node > 0
        radius = np.hypot(y, z - np.where(node == 2, WHEEL_RADIUS, 0))
        axle = np.minimum.reduce([np.abs(y - shift) for shift in (-AXLE, 0, AXLE)])
        near_box = np.exp(-((axle / 0.17) ** 2) - ((z - 0.5) / 0.2) ** 2) * ramp(np.abs(x), 1.1, 1.18)
        clouds = ramp(noise(places, 0.25, 4), 0.36, 0.64)
        return {
            "clouds": clouds * np.where(is_wheel, radius < 0.545, 1),
            "splash": ramp(normals[..., 2], 0.25, 0.8) * (0.5 + 0.5 * clouds) * ~is_wheel,
            "grease": np.where(is_wheel, np.exp(-(((radius - 0.15) / 0.05) ** 2)), near_box) * ramp(noise(places, 0.03, 4), 0.42, 0.72),
        }

    def gear_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.2, 1.1, hollow_reach=1.25)
        is_wheel = node > 0
        rubbed = np.where(is_wheel, np.hypot(y, z - np.where(node == 2, WHEEL_RADIUS, 0)) < 0.545, 1)
        bare = ramp(edges, 0.4, 0.7) * ~is_wheel * ramp(noise(np.stack([x, y, z], -1), 0.05, 3), 0.4, 0.6)
        return {"film": result["film"] * ~is_wheel, "hollows": result["hollows"] * rubbed, "rust": result["rust"] * rubbed, "bare": bare}

    def painted(*extra):
        return [
            ("Faded paint", "#BDB9AE", 0.55, 0.0, 0.1, "clouds"), ("Film of dirt", "#4B453C", 0.66, 0.0, 0.26, "film"), ("Dust of the track", "#5B4A39", 0.9, 0.0, 0.34, "splash"),
            ("Dirt in the hollows", "#1F1B18", 0.9, 0.0, 0.8, "hollows"), *extra, ("Chipped paint", "#3B302A", 0.8, 0.0, 0.8, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.35, "rust"),
        ]  # fmt: skip

    water = ("Dirty water", "#332B25", 0.72, 0.0, 0.5, "runs")
    return {
        "cc6500_body": (side_masks, painted(water, ("Brown water", "#43352A", 0.88, 0.0, 0.62, "brown"), ("Dust of the louvres", "#1E1716", 0.86, 0.0, 0.72, "louvres"), ("Soot on the top", "#2B2826", 0.88, 0.0, 0.3, "soot")), side_dirt),
        "cc6500_cab": (cab_masks, painted(water, ("Insects", "#4B463C", 0.8, 0.0, 0.4, "insects"), ("Shoes", "#6E6A62", 0.75, 0.0, 0.35, "walked"), ("Grease", "#14110E", 0.38, 0.0, 0.5, "grease")), cab_dirt),
        # No dust of the track up there.
        "cc6500_roof": (roof_masks, [layer for layer in painted(("Soot", "#2F2C2A", 0.9, 0.0, 0.5, "soot"), ("Rubbings of the wire", "#5A4536", 0.88, 0.0, 0.45, "rubbings"), ("Droplets of grease", "#25201C", 0.5, 0.0, 0.45, "droplets")) if layer[-1] != "splash"], roof_dirt),
        "cc6500_bogie": (gear_masks, [
            ("Brake dust", "#57473A", 0.95, 0.0, 0.6, "clouds"), ("Film of dirt", "#33291F", 0.85, 0.0, 0.6, "film"), ("Dust on the ledges", "#73644F", 0.97, 0.0, 0.62, "splash"),
            ("Dirt in the hollows", "#14100D", 0.92, 0.0, 0.9, "hollows"), ("Bare metal", "#7B746B", 0.42, 0.8, 0.35, "bare"), ("Rust", "#6B3A20", 0.92, 0.0, 0.5, "rust"), ("Grease", "#120F0C", 0.32, 0.0, 0.75, "grease"),
        ], gear_dirt),
    }  # fmt: skip


if __name__ == "__main__":
    main(Vehicle("cc6500", HERE / "locomotive.py", UNITS, NODES, looks, "cc6500_fittings"))
