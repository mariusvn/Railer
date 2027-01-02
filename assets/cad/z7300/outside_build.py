"""Builds and paints the outside of the Z 7300, with assets/cad/shared/vehicle_build.py.

python assets/cad/z7300/outside_build.py [--scale N] [--only-shapes | --only-paint [UNIT ...]] [DIRECTORY]

Without a directory, writes in `build/look/vehicles/z7300/`.
"""

import json
import struct
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "shared"), str(HERE.parents[2])]

from vehicle_build import PROJECT, Vehicle, main  # noqa: E402

import numpy as np  # noqa: E402
from painting_tools import noise, ramp  # noqa: E402
from weathering import around, box, columns, common, runs_below  # noqa: E402

from assets.cad.z7300 import saloon_layout  # noqa: E402
from assets.cad.z7300.dimensions import (  # noqa: E402
    BIG_WINDOWS, CAR_LENGTH, DOORS, GRILLE, NARROW, NARROW_WINDOWS, NOSE, PIVOTS, SMALL_RADIUS, WHEEL_RADIUS, WHEELBASE, WINDOW, front, place as place_,
)  # fmt: skip

UNITS = {"z7300_side_m": (4096, 0.016), "z7300_side_r": (4096, 0.016), "z7300_ends": (4096, 0.016), "z7300_roof": (4096, 0.016), "z7300_bogie": (4096, 0.02)}
UNITS |= saloon_layout.UNITS
# Metres from the middle of the train to the origin of each car. The trailer looks to the rear.
CAR_PLACE = (CAR_LENGTH - NOSE) / 1000
WIPER = (0.609, (place_(front(3545)) + 42) / 1000, 3.545)


def node(*parts, parent=None, place=(0, 0, 0), is_turned=False):
    return {"parent": parent, "place": place, "parts": [[part, is_turned] for part in parts]}


def turned(place):
    return (-place[0], -place[1], place[2])


def nodes():
    """The joints of the pantograph are written by roof.py: see `pantograph_places` there."""
    result = {}
    for car, is_turned in (("m", False), ("r", True)):
        at = turned if is_turned else tuple
        body = f"car_{car}"
        sides = [f"{car}_side_{side}_{part}" for side in ("left", "right") for part in range(4)]
        result[body] = node(*sides, "gangway", f"roof_{car}", f"underframe_{car}", f"glass_{car}", *(["pantograph_base"] if car == "m" else []), is_turned=is_turned, place=(0, CAR_PLACE if is_turned else -CAR_PLACE, 0))
        result[f"nose_{car}"] = node("nose", "front_gear", f"{car}_plate", f"{car}_cab_wall_left", f"{car}_cab_wall_right", "windscreen", "lenses", "cab_panes", "cab_inside", parent=body, is_turned=is_turned)
        result[f"saloon_{car}"] = node(f"saloon_{car}", parent=body, is_turned=is_turned)
        result[f"saloon_{car}"]["parts"] += [[part, half_turn != is_turned, at(where)] for part, half_turn, where in saloon_layout.PARTS[car]]
        for side, way in (("left", 1), ("right", -1)):
            result[f"wiper_{car}_{side}"] = node(f"wiper_{side}", parent=f"nose_{car}", is_turned=is_turned, place=at((way * WIPER[0], *WIPER[1:])))
            for which, end in enumerate(("front", "rear")):
                middle = place_(sum(DOORS[car][which]) / 2) / 1000
                result[f"door_{car}_{side}_{end}"] = node(f"{car}_door_{side}_{end}", f"pane_{car}_{side}_{end}", parent=body, is_turned=is_turned, place=at((way * 1.404, middle, 0)))
        for which in (0, 1):
            number = (1 + which) if car == "m" else (4 - which)
            bogie = f"bogie_{number}"
            pivot = at((0, (which - 0.5) * PIVOTS[car] / 1000, 0))
            # The front of a bogie, with its first axle, is the one that looks to the end of the train.
            result[bogie] = node(f"bogie_{car}", place=(0, pivot[1] + (CAR_PLACE if is_turned else -CAR_PLACE), 0), is_turned=is_turned != (which == 1))
            for k in (0, 1):
                result[f"wheelset_{2 * number - 1 + k}"] = node("wheelset" if car == "m" else "wheelset_discs", parent=bogie, place=(0, (k - 0.5) * WHEELBASE / 1000, (WHEEL_RADIUS if car == "m" else SMALL_RADIUS) / 1000))
    from assets.cad.z7300.pantograph_joints import JOINTS

    for name, parent in (("lower_arm", "car_m"), ("upper_arm", "pantograph_lower_arm"), ("head", "pantograph_upper_arm")):
        result[f"pantograph_{name}"] = node(f"pantograph_{name}", parent=parent, place=JOINTS[name])
    return result


def looks(painting):
    """Masks and layers of each unit, then the dirt placed by hand from the hollows of the bakes: see shared/weathering.py. A set that
    goes through the washing machine: clean sides, dark joints, brown foot, sooty roof, dusty bogies."""
    at_ = lambda s: place_(s) / 1000

    def side_masks(number, x, y, z, normals):
        masks = painting.wall_masks(number, x, y, z, normals, dust_top=1.45)
        return {kind: masks[kind] for kind in ("clouds", "splash")}

    def side_dirt(car):
        windows = [(s, WINDOW / 2000) for s in BIG_WINDOWS[car]] + [(s, NARROW / 2000) for s in NARROW_WINDOWS[car]]

        def dirt(masks, hollows, edges, number, x, y, z, normals):
            result = common(hollows, edges, x, y, z, normals, 0.85, 2.6, chipped=0.25)
            places = np.stack([x, y, z], -1)
            # A door has its own origin.
            is_wall = np.abs(x) > 1.2
            patches = ramp(noise(places, 0.1, 3), 0.25, 0.7)
            runs = np.zeros_like(z)
            for s, half in windows:
                for corner in (at_(s) - half, at_(s) + half):
                    runs = np.maximum(runs, runs_below(x, y, z, normals, corner - 0.06, corner + 0.06, 2.02, 0.55))
            # Wet dirt of the gutter, above each door and here and there.
            gutter = runs_below(x, y, z, normals, -11.5, 12.1, 3.26, 0.3) * ramp(noise(np.stack([y, z * 0, x], -1), (0.2, 1, 1), 2), 0.5, 0.75)
            first, last, low, high = (value / 1000 for value in GRILLE)
            first, last = at_(first * 1000), at_(last * 1000)
            inside = box(y, first, last, 0.004) * box(z, low, high, 0.004)
            louvres = np.maximum(inside * (0.3 + 0.5 * patches), 0.5 * around(y, z, first, last, low, high, 0.05) * (0.4 + 0.6 * patches))
            drips = ramp(columns(x, y, z, normals, 0.04, 1.6), 0.42, 0.7)
            foot = ramp(z, 1.2, 0.78) * (0.3 + 0.35 * ramp(noise(places, (0.9, 0.9, 0.3), 3), 0.28, 0.65) + 0.35 * drips)
            return result | {"runs": np.maximum(runs, 0.5 * gutter) * is_wall, "louvres": louvres * is_wall * (car == "m"), "brown": foot}

        return dirt

    def end_masks(number, x, y, z, normals):
        masks = painting.wall_masks(number, x, y, z, normals, dust_top=1.3)
        places = np.stack([x, y, z], -1)
        # Buffers, coupler and hoses stay dark: grease rather than dust.
        return {
            "clouds": masks["clouds"],
            "splash": masks["splash"] * np.where(z < 1.2, 0.35, 0.6),
            "flies": ramp(noise(places, 0.011, 2), 0.72, 0.8) * ramp(-normals[..., 1], 0.5, 0.9) * ramp(z, 1.25, 1.5),
        }

    def end_dirt(masks, hollows, edges, number, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.7, 2.4, chipped=0.35)
        places = np.stack([x, y, z], -1)
        # Water from the lower corners of the windscreens, and from the grille below them.
        at_front = (y < -11.6) & (z > 1.2)
        runs = np.zeros_like(z)
        for middle in (0.1, 1.17):
            runs = np.maximum(runs, box(np.abs(x), middle - 0.05, middle + 0.05, 0.02) * ramp(z, 1.75, 2.45) * (z < 2.5) * ramp(columns(x, y, z, normals, 0.03, 2.5), 0.38, 0.68))
        result["grease"] = (z < 1.2) * (y < -11.6) * ramp(noise(places, 0.06, 3), 0.25, 0.6)
        result["brown"] = (y > 11) * (0.35 + 0.4 * ramp(noise(places, (0.4, 0.4, 0.8), 3), 0.28, 0.65)) * ramp(z, 3.6, 1.0) + (z < 1.2) * 0.4 * ramp(noise(places, 0.2, 3), 0.3, 0.65)
        return result | {"runs": runs * at_front}

    def roof_masks(number, x, y, z, normals):
        places = np.stack([x, y, z], -1)
        is_roof = z > 3.2
        slope = is_roof & (np.abs(x) > 0.99) & (z < 3.68)
        masks = painting.wall_masks(number, x, y, z, normals, dust_top=1.2)
        return {
            "clouds": masks["clouds"],
            "soot": ramp(normals[..., 2], 0.25, 0.9) * (0.45 + 0.55 * ramp(noise(places, 0.6, 4), 0.3, 0.7)) * np.where(slope, 0.25, 1) * is_roof,
            "brown": ramp(noise(places, (0.3, 0.6, 0.3), 4), 0.35, 0.7) * is_roof * ~slope,
            "splash": ramp(noise(places, 0.4, 4), 0.3, 0.65) * ~is_roof,
        }

    def roof_dirt(masks, hollows, edges, number, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 2.9, 3.9, chipped=0.4)
        # Copper and carbon dust around the pantograph of the motor car.
        worn = np.exp(-(((y - at_(20760)) / 1.3) ** 2)) * (z > 3.2) * (number == 0) * (0.5 + 0.5 * ramp(noise(np.stack([x, y, z], -1), 0.3, 3), 0.3, 0.7))
        drips = ramp(columns(x, y, z, normals, 0.04, 1.6), 0.42, 0.7)
        return result | {"carbon": worn, "drips": drips * (z < 1.3)}

    def gear_masks(number, x, y, z, normals):
        places, is_wheel, radius = np.stack([x, y, z], -1), number >= 2, np.hypot(y, z)
        near_box = np.exp(-(((np.abs(y) - 1.3) / 0.16) ** 2) - ((z - 0.5) / 0.18) ** 2) * ramp(np.abs(x), 1.06, 1.14)
        clouds = ramp(noise(places, 0.3, 4), 0.36, 0.64)
        # Bare tread, 20 mm inside the rim.
        rubbed = np.where(is_wheel, radius < np.where(number == 2, WHEEL_RADIUS, SMALL_RADIUS) / 1000 - 0.02, 1)
        return {
            "clouds": clouds * rubbed,
            "splash": ramp(normals[..., 2], 0.25, 0.8) * (0.55 + 0.45 * clouds) * ~is_wheel,
            "grease": np.where(is_wheel, np.exp(-(((radius - 0.13) / 0.05) ** 2)), near_box) * ramp(noise(places, (0.03, 0.03, 0.12), 4), 0.4, 0.7),
            "rubbed": rubbed,
        }

    def gear_dirt(masks, hollows, edges, number, x, y, z, normals):
        result, rubbed = common(hollows, edges, x, y, z, normals, 0.2, 1.0, hollow_reach=1.25), masks["rubbed"]
        is_wheel = number >= 2
        return {"film": result["film"] * ~is_wheel, "hollows": result["hollows"] * rubbed, "rust": result["rust"] * rubbed, "bare": ramp(edges, 0.4, 0.7) * ~is_wheel * ramp(noise(np.stack([x, y, z], -1), 0.05, 3), 0.4, 0.6)}

    body = lambda faded, film, *extra: [
        ("Faded paint", faded, 0.6, 0.0, 0.06, "clouds"), ("Film of dirt", "#4D4138", 0.72, 0.0, film, "film"), ("Dirty water", "#2E251F", 0.72, 0.0, 0.5, "runs"),
        ("Brown foot", "#4B3A28", 0.88, 0.0, 0.6, "brown"), ("Dust of the track", "#5B4A39", 0.92, 0.0, 0.3, "splash"), ("Dirt in the hollows", "#1D1714", 0.9, 0.0, 0.82, "hollows"),
        *extra, ("Chipped paint", "#3B2C25", 0.8, 0.0, 0.7, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.45, "rust"),
    ]
    louvres = ("Soot of the louvres", "#15110F", 0.85, 0.0, 0.85, "louvres")
    return {
        "z7300_side_m": (side_masks, body("#C9B7AE", 0.24, louvres), side_dirt("m")),
        "z7300_side_r": (side_masks, body("#C9B7AE", 0.24, louvres), side_dirt("r")),
        "z7300_ends": (end_masks, body("#D0A59C", 0.28, ("Insects", "#3A3128", 0.9, 0.0, 0.4, "flies"), ("Grease", "#14110E", 0.38, 0.0, 0.6, "grease")), end_dirt),
        "z7300_roof": (roof_masks, [
            ("Faded paint", "#A39B8E", 0.6, 0.0, 0.12, "clouds"), ("Film of dirt", "#4D4138", 0.78, 0.0, 0.45, "film"), ("Soot on the top", "#35302B", 0.9, 0.0, 0.55, "soot"),
            ("Brake dust of the roof", "#55402F", 0.95, 0.0, 0.45, "brown"), ("Carbon of the pantograph", "#1B1817", 0.9, 0.0, 0.5, "carbon"), ("Dust of the track", "#5B4A39", 0.94, 0.0, 0.5, "splash"),
            ("Brown water", "#43321F", 0.88, 0.0, 0.5, "drips"), ("Dirt in the hollows", "#1B1613", 0.9, 0.0, 0.85, "hollows"), ("Chipped paint", "#3E2C22", 0.82, 0.0, 0.7, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.6, "rust"),
        ], roof_dirt),
        "z7300_bogie": (gear_masks, [
            ("Brake dust", "#5A4534", 0.95, 0.0, 0.5, "clouds"), ("Film of dirt", "#2C251F", 0.85, 0.0, 0.5, "film"), ("Dust on the ledges", "#7A6750", 0.97, 0.0, 0.62, "splash"),
            ("Dirt in the hollows", "#120E0B", 0.92, 0.0, 0.94, "hollows"), ("Bare metal", "#7B746B", 0.42, 0.8, 0.4, "bare"), ("Rust", "#6B3A20", 0.92, 0.0, 0.6, "rust"), ("Grease", "#100D0A", 0.3, 0.0, 0.8, "grease"),
        ], gear_dirt),
    } | saloon_layout.looks(painting)  # fmt: skip


def plain_names(path):
    """Blender numbers the finishes that a painted unit also had, such as `rubber.001`: the engine would not know them."""
    data = path.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    model, rest = json.loads(data[20 : 20 + length]), data[20 + length :]
    names = [material["name"].split(".")[0] for material in model["materials"]]
    assert len(set(names)) == len(names), names
    for material, name in zip(model["materials"], names):
        material["name"] = name
    text = json.dumps(model, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    path.write_bytes(struct.pack("<IIIII", 0x46546C67, 2, 20 + len(text) + len(rest), len(text), 0x4E4F534A) + text + rest)


if __name__ == "__main__":
    vehicle = Vehicle("z7300", HERE / "train.py", UNITS, nodes(), looks, "z7300_fittings")
    main(vehicle)
    folder = next((Path(argument) for argument in sys.argv[1:] if Path(argument).is_dir()), PROJECT / "build/look/vehicles/z7300")
    plain_names(folder / "model.glb")
