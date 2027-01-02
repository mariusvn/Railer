"""Builds and paints the three Corail coaches, with assets/cad/shared/vehicle_build.py.

python assets/cad/corail/outside_build.py [--scale N] [--only-shapes | --only-paint [UNIT ...]] [DIRECTORY]

DIRECTORY only gives the folder above: the models go to `corail_b11tu`, `corail_a10tu` and `corail_couchette` beside it.
"""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "shared")]

from vehicle_build import Vehicle, main  # noqa: E402

import numpy as np  # noqa: E402
import compartments_layout  # noqa: E402
import dimensions as shells  # noqa: E402
import saloon_layout  # noqa: E402
from painting_tools import noise, ramp  # noqa: E402
from weathering import box, columns, common, runs_below  # noqa: E402

UNITS = {"corail_saloon_body": (4096, 0.016), "corail_couchette_body": (4096, 0.016), "corail_bogie": (4096, 0.016), "corail_ends": (4096, 0.016)}
UNITS |= saloon_layout.UNITS | compartments_layout.UNITS
WHEELBASE, WHEEL_RADIUS = 2.56, 0.46
# Metres, as in dimensions.py and doors.py: outer face of the hinge, hinge and fold of the door, pivot.
DOOR_X, FOLD_X = 1.2565, 0.045
VTU, VU = ([value / 1000 for value in (shell.hinge, shell.fold, shell.pivot)] for shell in (shells.VTU, shells.VU))


def node(*parts, parent=None, place=(0, 0, 0)):
    """A part is a name, or a name and True when it is turned by half a turn."""
    return {"parent": parent, "place": place, "parts": [[part, False] if isinstance(part, str) else list(part) for part in parts]}


def doors(shell, glass):
    """The doors of the right side are those of the left side, turned."""
    hinge, fold, _ = shell
    result = {}
    for side, x in (("left", 1), ("right", -1)):
        for end, y in (("front", -1), ("rear", 1)):
            # Turned, the front door of the left side is the rear door of the right one.
            made_for = end if x > 0 else {"front": "rear", "rear": "front"}[end]
            name = f"door_{side}_{end}"
            result[name] = node((f"door_{glass}_narrow_{made_for}", x < 0), parent="body", place=(x * DOOR_X, y * hinge, 0))
            result[f"{name}_leaf"] = node((f"door_{glass}_wide_{made_for}", x < 0), (f"glass_{glass}_{made_for}", x < 0), parent=name, place=(x * FOLD_X, y * (fold - hinge), 0))
    return result


def coach(shell, glass, saloon, inside, placed, *parts):
    pivot = shell[2]
    return {
        "body": node(*parts, "end", ("end", True), "underframe"),
        "lamps_front": node("lenses", parent="body"),
        "lamps_rear": node(("lenses", True), parent="body"),
        saloon: node(inside, *placed, parent="body"),
        **doors(shell, glass),
        "bogie_1": node("bogie", place=(0, -pivot, 0)),
        "bogie_2": node(("bogie", True), place=(0, pivot, 0)),
        **{f"wheelset_{k + 1}": node("wheelset", parent=f"bogie_{k // 2 + 1}", place=(0, (k % 2 - 0.5) * WHEELBASE, WHEEL_RADIUS)) for k in range(4)},
    }


def saloon_coach(name):
    sides = [(part, turned) for part in ("half", f"class_{name}", "glass_saloon") for turned in (False, True)]
    ends = [("end_plain", True), "end_toilets", (f"class_{name}_end", True), f"class_{name}_end", "glass_toilets", "grille"]
    return coach(VTU, "vtu", f"saloon_{name}", f"inside_{name}", saloon_layout.PARTS[name], *sides, *ends)


MODELS = {
    "corail_b11tu": saloon_coach("second"),
    "corail_a10tu": saloon_coach("first"),
    "corail_couchette": coach(VU, "vu", "saloon_couchettes", "inside_couchette", compartments_layout.PARTS, "side", ("side", True), "glass_compartments", ("glass_corridor", True)),
}


def window_places(shell):
    """(first, last) of the windows along a side, in metres."""
    return [((y - shell.window_width / 2) / 1000, (y + shell.window_width / 2) / 1000) for y in shell.windows]


def looks(painting):
    """Masks and layers of each unit, for the painting of the wagons. Compared with the coaches in service at Cerbere, see
    REFERENCES.md: paint in good order, grey runs from the ribs of the roof, brown dust low down and around the bogies."""

    def body_looks(shell, faded):
        pivot = shell.pivot / 1000

        def masks(node, x, y, z, normals):
            # The ends of a saloon coach go on with the stains of its sides: one number for all, and not the 0 of the wagons.
            walls = painting.wall_masks(np.ones_like(node), x, y, z, normals, dust_top=1.55)
            places = np.stack([x, y, z], -1)
            return {
                "clouds": walls["clouds"],
                "splash": walls["splash"],
                "roof": ramp(z, 3.5, 3.8) * (0.3 + 0.7 * ramp(noise(places, (0.6, 1.2, 0.6), 4), 0.25, 0.7)),
            }

        def dirt(masks, hollows, edges, node, x, y, z, normals):
            result = common(hollows, edges, x, y, z, normals, 0.74, 2.2, chipped=0.2)
            places = np.stack([x, y, z], -1)
            fine = ramp(columns(x, y, z, normals, 0.03, 2.5), 0.4, 0.7)
            patches = ramp(noise(places, (0.5, 0.9, 0.5), 3), 0.28, 0.68)
            on_side = np.abs(x) > 1.3
            # Water of the roof over its white band, and a little below it.
            runs = box(z, 3.27, 3.72, 0.06) * (0.2 + 0.8 * fine) * (0.3 + 0.7 * patches)
            runs = np.maximum(runs, 0.35 * runs_below(x, y, z, normals, -13.1, 13.1, 3.17, 0.5) * patches)
            # From the lower corners of each window, where the rubber lets the water go.
            for first, last in window_places(shell):
                for corner in (first + 0.06, last - 0.06):
                    runs = np.maximum(runs, 0.6 * on_side * runs_below(x, y, z, normals, corner - 0.05, corner + 0.05, 2.03, 0.55))
            # Brake dust: thrown up around each bogie.
            near = np.exp(-(((np.abs(y) - pivot) / 1.9) ** 2))
            brown = near * ramp(z, 1.75, 0.8) * (0.35 + 0.65 * patches) + 0.35 * ramp(z, 1.1, 0.74) * patches
            return result | {"runs": runs, "brown": brown}

        return masks, [
            ("Faded paint", faded, 0.6, 0.0, 0.05, "clouds"), ("Film of dirt", "#564D43", 0.7, 0.0, 0.2, "film"), ("Dust of the roof", "#4A4238", 0.9, 0.0, 0.32, "roof"),
            ("Runs of the roof", "#55524B", 0.75, 0.0, 0.42, "runs"), ("Dust of the track", "#5B4A39", 0.92, 0.0, 0.24, "splash"), ("Brake dust", "#57412F", 0.92, 0.0, 0.42, "brown"),
            ("Dirt in the hollows", "#1D1814", 0.9, 0.0, 0.72, "hollows"), ("Chipped paint", "#463C34", 0.8, 0.0, 0.55, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.3, "rust"),
        ], dirt  # fmt: skip

    def end_masks(node, x, y, z, normals):
        walls = painting.wall_masks(np.ones_like(node), x, y, z, normals, dust_top=1.5)
        # Hoses, buffers and coupling stay dark.
        return {"clouds": walls["clouds"], "splash": walls["splash"] * np.where((node == 0) & (y < -12.84), 0.25, 1)}

    def end_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.6, 2.6, chipped=0.5)
        places = np.stack([x, y, z], -1)
        is_gear = (node == 0) & (z < 1.26)
        patches = ramp(noise(places, (0.7, 0.7, 0.4), 3), 0.28, 0.66)
        drips = ramp(columns(x, y, z, normals, 0.03, 2.0), 0.42, 0.7)
        # Brown water down the end wall, and brown dust over the cases under the floor.
        brown = np.where(node == 0, ramp(z, 2.4, 1.2) * (0.15 + 0.5 * drips + 0.35 * patches), 0.5 + 0.35 * patches + 0.15 * drips)
        return result | {
            "brown": brown * np.where(is_gear, 0.3, 1),
            "grease": is_gear * ramp(-y, 13.0, 13.17) * ramp(noise(places, 0.06, 3), 0.25, 0.6),
        }

    def gear_masks(node, x, y, z, normals):
        places, is_wheel, radius = np.stack([x, y, z], -1), node == 1, np.hypot(y, z)
        near_box = np.exp(-(((np.abs(y) - 1.28) / 0.17) ** 2) - ((z - 0.4) / 0.17) ** 2) * ramp(np.abs(x), 1.1, 1.16)
        clouds = ramp(noise(places, 0.3, 4), 0.36, 0.64)
        rubbed = np.where(is_wheel, radius < 0.44, 1)
        return {
            "clouds": clouds * rubbed,
            "splash": ramp(normals[..., 2], 0.25, 0.8) * (0.55 + 0.45 * clouds) * ~is_wheel,
            "grease": np.where(is_wheel, np.exp(-(((radius - 0.11) / 0.04) ** 2)), near_box) * ramp(noise(places, (0.03, 0.03, 0.12), 4), 0.45, 0.75),
        }

    def gear_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.2, 1.0, hollow_reach=1.25)
        is_wheel = node == 1
        rubbed = np.where(is_wheel, np.hypot(y, z) < 0.44, 1)
        bare = ramp(edges, 0.4, 0.7) * ~is_wheel * ramp(noise(np.stack([x, y, z], -1), 0.05, 3), 0.4, 0.6)
        return {"film": result["film"] * ~is_wheel, "hollows": result["hollows"] * rubbed, "rust": result["rust"] * rubbed, "bare": bare}

    return {
        "corail_saloon_body": body_looks(shells.VTU, "#BDBBB2"),
        "corail_couchette_body": body_looks(shells.VU, "#B4B7BB"),
        "corail_ends": (end_masks, [
            ("Faded paint", "#77746E", 0.6, 0.0, 0.05, "clouds"), ("Film of dirt", "#453C33", 0.78, 0.0, 0.34, "film"), ("Brown water", "#4E3C2B", 0.88, 0.0, 0.42, "brown"),
            ("Dust of the track", "#5B4A39", 0.94, 0.0, 0.36, "splash"), ("Dirt in the hollows", "#171310", 0.9, 0.0, 0.85, "hollows"), ("Grease", "#14110E", 0.38, 0.0, 0.6, "grease"),
            ("Chipped paint", "#463A31", 0.82, 0.0, 0.6, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.5, "rust"),
        ], end_dirt),
        "corail_bogie": (gear_masks, [
            ("Brake dust", "#5F4936", 0.95, 0.0, 0.5, "clouds"), ("Film of dirt", "#2C251F", 0.85, 0.0, 0.42, "film"), ("Dust on the ledges", "#7A6750", 0.97, 0.0, 0.62, "splash"),
            ("Dirt in the hollows", "#120E0B", 0.92, 0.0, 0.92, "hollows"), ("Bare metal", "#7B746B", 0.42, 0.8, 0.35, "bare"), ("Rust", "#6B3A20", 0.92, 0.0, 0.5, "rust"), ("Grease", "#100D0A", 0.3, 0.0, 0.65, "grease"),
        ], gear_dirt),
    } | saloon_layout.looks(painting) | compartments_layout.looks(painting)  # fmt: skip


if __name__ == "__main__":
    main(Vehicle("corail", HERE / "coach.py", UNITS, {}, looks, "corail_fittings", MODELS))
