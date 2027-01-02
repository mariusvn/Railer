"""Builds and paints the outside of the BB 63500, with assets/cad/shared/vehicle_build.py.

python assets/cad/bb63500/outside_build.py [--scale N] [--only-shapes | --only-paint [UNIT ...]] [DIRECTORY]

Without a directory, writes in `build/look/vehicles/bb63500/`.
"""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "shared")]

from vehicle_build import Vehicle, main  # noqa: E402

import numpy as np  # noqa: E402
from dimensions import JOINTS, PANEL, SIDES  # noqa: E402
from painting_tools import noise, ramp  # noqa: E402
from weathering import around, box, columns, common, runs_below  # noqa: E402

UNITS = {"bb63500_hoods": (4096, 0.016), "bb63500_chassis": (4096, 0.016), "bb63500_cab": (4096, 0.016), "bb63500_bogie": (4096, 0.02)}
PIVOT, WHEELBASE, WHEEL_RADIUS = 3.75, 2.6, 0.525
# Metres: the axis of each wiper, against the wall of the cab.
WIPERS = {"front": (1.085, 2.73, 3.5), "rear": (1.085, 4.73, 3.5)}


def node(*parts, parent=None, place=(0, 0, 0), is_turned=False):
    return {"parent": parent, "place": place, "parts": [[part, is_turned] for part in parts]}


NODES = {
    "body": node("chassis", "hoods"),
    "cab": node("cab", "glass", "inside", parent="body"),
    "end_front": node("end", "lenses", parent="body"),
    "end_rear": node("end", "lenses", parent="body", is_turned=True),
    **{f"wiper_{end}_{side}": node(f"wiper_{end}_{side}", parent="body", place=(x if side == "left" else -x, y, z)) for end, (x, y, z) in WIPERS.items() for side in ("left", "right")},
    "bogie_1": node("bogie", place=(0, -PIVOT, 0)),
    "bogie_2": node("bogie", place=(0, PIVOT, 0), is_turned=True),
    **{f"wheelset_{k + 1}": node("wheelset", parent=f"bogie_{k // 2 + 1}", place=(0, (k % 2 - 0.5) * WHEELBASE, WHEEL_RADIUS)) for k in range(4)},
}


def louvre_places():
    """Ends of each row of louvres along the locomotive, on its right side and on its left side, in metres."""
    near = [JOINTS[0] - 30 - PANEL * k for k in (2, 1, 0)]
    middle = [JOINTS[0] + 58 + PANEL * k for k in range(5)]
    large = [((a + b) / 2 - 238, (a + b) / 2 + 238) for row in (near, middle) for a, b in zip(row, row[1:])]
    small = [(a + 62, b - 62) for a, b in ((4955, 5560), (5590, 6215))]
    rows = lambda places: [(a / 1000, b / 1000) for a, b in places]
    return rows(large + small), rows(large[1:] + small)


def opening_places():
    """Filters and radiator, as (side, first, last, low, high) in metres."""
    far = [JOINTS[1] + 30 + PANEL * k for k in range(6)]
    filters = [(side, far[2], far[4], 1690, 2965) for side in SIDES] + [(1, JOINTS[0] - 30 - 2 * PANEL, JOINTS[0] - 30 - PANEL, 1690, 2965)]
    radiators = [(side, -5330, -4370, 1800, 2610) for side in SIDES]
    return [(side, *(value / 1000 for value in row)) for side, *row in filters + radiators]


def looks(painting):
    """Masks and layers of each unit, for the painting of the wagons. Compared with 63728 and 63915 in service, see
    REFERENCES.md: louvres black with soot, brown film on the frame, dusty bogies, but paint that is kept in order."""

    def hood_masks(node, x, y, z, normals):
        masks = painting.wall_masks(node, x, y, z, normals, dust_top=2.0)
        # Exhaust falls on the roofs around the cab, oil runs below the louvres.
        places = np.stack([x, y, z], -1)
        return {
            **{kind: masks[kind] for kind in ("clouds", "soot", "splash")},
            "exhaust": np.exp(-(((y - 2.2) / 1.9) ** 2)) * ramp(normals[..., 2], 0.2, 0.9) * ramp(noise(places, 0.5, 4), 0.2, 0.7),
            "oil": ramp(z, 1.95, 1.7) * ramp(y, 0.4, -0.8) * ramp(y, -3.4, -2.6) * ramp(noise(np.stack([y, z, x], -1), (0.05, 0.9, 1), 3), 0.42, 0.7) * (np.abs(normals[..., 0]) > 0.5),
        }

    def hood_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 1.62, 2.7, chipped=0.35)
        places = np.stack([x, y, z], -1)
        on_side = np.abs(x) > 0.83
        patches = ramp(noise(places, 0.1, 3), 0.25, 0.7)
        # Each slat is clean at its lip, and black where it meets the sheet.
        up_the_slat = ((z - 1.722) / (0.28 / 6)) % 1
        louvres = np.zeros_like(z)
        for side, rows in zip(SIDES, louvre_places()):
            for index, (first, last) in enumerate(rows):
                heavy = 0.55 + 0.45 * np.sin(index * 2.4 + side) ** 2
                inside = box(y, first, last, 0.004) * box(z, 1.722, 2.0, 0.004)
                slats = np.maximum(ramp(up_the_slat, 0.12, 0.62), 0.55 * heavy * patches)
                # The soot of the engine goes out and up.
                plume = box(y, first - 0.01, last + 0.01, 0.03) * np.exp(-(np.clip(z - 2.0, 0, 1) / (0.09 * heavy))) * (z >= 1.99) * (0.35 + 0.65 * patches)
                near = 0.5 * around(y, z, first, last, 1.722, 2.0, 0.035)
                louvres = np.maximum(louvres, np.where((x * side > 0) & on_side, np.maximum(inside * slats, heavy * np.maximum(plume, near)), 0))
        runs = np.zeros_like(z)
        for side, first, last, low, high in opening_places():
            here = np.maximum(runs_below(x, y, z, normals, first, last, low + 0.02), 0.75 * around(y, z, first, last, low, high, 0.04) * (0.4 + 0.6 * patches))
            runs = np.maximum(runs, np.where((x * side > 0) & on_side, here, 0))
        # Water runs from the gutter over the brown band, at each bolt.
        gutter = runs_below(x, y, z, normals, -6.1, 6.3, 3.03, 0.55) * ramp(noise(np.stack([y, z * 0, x], -1), (0.14, 1, 1), 2), 0.5, 0.75)
        return result | {"louvres": louvres, "runs": np.maximum(runs, 0.5 * gutter)}

    def cab_masks(node, x, y, z, normals):
        masks = hood_masks(node, x, y, z, normals)
        masks.pop("oil")
        return masks

    def cab_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 1.62, 3.0, chipped=0.35)
        # Below the corners of the windows, where the rubber lets the water go.
        runs = np.maximum(runs_below(x, y, z, normals, 2.95, 3.06, 3.05, 0.6), runs_below(x, y, z, normals, 4.38, 4.5, 3.05, 0.6))
        return result | {"runs": runs * (np.abs(x) > 1.3)}

    def frame_masks(node, x, y, z, normals):
        masks = painting.wall_masks(node, x, y, z, normals, dust_top=1.5)
        # Shoes wear the walkway between the hood and the railing.
        walked = ramp(normals[..., 2], 0.7, 0.95) * np.exp(-(((np.abs(x) - 1.14) / 0.16) ** 2)) * ramp(noise(np.stack([x, y, z], -1), 0.12, 3), 0.3, 0.65)
        # Hoses, coupling and buffers stay dark: oil and grease rather than dust.
        return {"clouds": masks["clouds"], "splash": masks["splash"] * np.where(np.abs(y) > 6.74, 0.3, 1), "walked": walked}

    def frame_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.9, 1.65, hollow_reach=1.8)
        places = np.stack([x, y, z], -1)
        # Gloves keep the railings cleaner than the rest, without streaks across them.
        railing = (z > 1.625) & ((np.abs(x) > 1.41) | (np.abs(y) > 6.3))
        calm = 0.3 * ramp(noise(places, 0.25, 3), 0.3, 0.7)
        result["film"] = np.where(railing, calm, result["film"])
        result["chips"] = np.where(railing, ramp(noise(places, 0.02, 3), 0.66, 0.7), result["chips"])
        # Brown water from the walkway: on the sill in drips, on the web of the beam nearly everywhere.
        drips = ramp(columns(x, y, z, normals, 0.035, 2.0), 0.42, 0.7)
        patches = ramp(noise(places, (0.9, 0.9, 0.5), 3), 0.28, 0.65)
        on_sill = box(z, 1.43, 1.62, 0.01) * (0.25 + 0.75 * drips) * (0.35 + 0.65 * patches)
        on_beam = (z < 1.43) * (np.abs(x) < 1.4) * (0.15 + 0.55 * patches + 0.3 * drips)
        # The ends only get darker towards their foot, and their buffers are black with grease.
        on_end = (0.15 + 0.85 * ramp(z, 1.62, 0.7)) * (0.3 + 0.35 * patches + 0.35 * drips) * np.where(np.abs(y) > 6.78, 0.25, 1)
        upright = 1 - np.abs(normals[..., 2]) ** 2
        result["brown"] = np.where(railing, 0, np.where(np.abs(y) > 6.11, on_end, np.maximum(on_sill, on_beam)) * (0.5 + 0.5 * upright))
        result["grease"] = ramp(np.abs(y), 6.9, 7.1) * ramp(noise(places, 0.06, 3), 0.25, 0.6) * (z < 1.35)
        return result

    def gear_masks(node, x, y, z, normals):
        places, is_wheel, radius = np.stack([x, y, z], -1), node == 1, np.hypot(y, z)
        near_box = np.exp(-(((np.abs(y) - 1.3) / 0.24) ** 2) - (np.clip(0.55 - z, -1, 1) / 0.28) ** 2 - (np.clip(z - 0.55, 0, 1) / 0.08) ** 2) * ramp(np.abs(x), 1.06, 1.14)
        clouds = ramp(noise(places, 0.35, 4), 0.44, 0.62)
        rubbed = np.where(is_wheel, radius < 0.5, 1)
        return {
            "clouds": clouds * rubbed,
            "splash": ramp(normals[..., 2], 0.25, 0.8) * (0.55 + 0.45 * clouds) * ~is_wheel,
            "grease": np.where(is_wheel, np.exp(-(((radius - 0.13) / 0.05) ** 2)), near_box) * ramp(noise(places, (0.03, 0.03, 0.12), 4), 0.4, 0.7),
        }

    def gear_dirt(masks, hollows, edges, node, x, y, z, normals):
        result = common(hollows, edges, x, y, z, normals, 0.2, 1.0, hollow_reach=2.4)
        is_wheel = node == 1
        rubbed = np.where(is_wheel, np.hypot(y, z) < 0.5, 1)
        return {"film": result["film"] * ~is_wheel, "hollows": result["hollows"] * rubbed, "rust": result["rust"] * rubbed, "bare": ramp(edges, 0.4, 0.7) * ~is_wheel * ramp(noise(np.stack([x, y, z], -1), 0.05, 3), 0.4, 0.6)}

    body = lambda *extra: [
        ("Faded paint", "#D9A98C", 0.6, 0.0, 0.14, "clouds"), ("Film of dirt", "#4D4138", 0.72, 0.0, 0.34, "film"), ("Soot on the top", "#2B2624", 0.88, 0.0, 0.42, "soot"),
        ("Dirty water", "#2E251F", 0.72, 0.0, 0.62, "runs"), ("Dust of the track", "#5B4A39", 0.92, 0.0, 0.34, "splash"), ("Dirt in the hollows", "#1D1714", 0.9, 0.0, 0.88, "hollows"),
        *extra, ("Chipped paint", "#3B2C25", 0.8, 0.0, 0.9, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.6, "rust"),
    ]
    exhaust = ("Exhaust", "#171413", 0.9, 0.0, 0.55, "exhaust")
    return {
        "bb63500_hoods": (hood_masks, body(("Soot of the louvres", "#15110F", 0.85, 0.0, 0.94, "louvres"), ("Oil below the louvres", "#1D1814", 0.45, 0.0, 0.5, "oil"), exhaust), hood_dirt),
        "bb63500_cab": (cab_masks, body(exhaust), cab_dirt),
        "bb63500_chassis": (frame_masks, [
            ("Faded paint", "#A9A79A", 0.65, 0.0, 0.16, "clouds"), ("Film of dirt", "#453C33", 0.78, 0.0, 0.72, "film"), ("Brown water", "#43321F", 0.88, 0.0, 0.74, "brown"),
            ("Dust of the track", "#5B4A39", 0.94, 0.0, 0.42, "splash"), ("Worn walkway", "#77716A", 0.6, 0.3, 0.5, "walked"), ("Dirt in the hollows", "#1B1613", 0.9, 0.0, 0.9, "hollows"),
            ("Grease", "#14110E", 0.38, 0.0, 0.6, "grease"), ("Chipped paint", "#3E2C22", 0.82, 0.0, 0.85, "chips"), ("Rust", "#6B3A20", 0.92, 0.0, 0.7, "rust"),
        ], frame_dirt),
        "bb63500_bogie": (gear_masks, [
            ("Film of dirt", "#1F1A15", 0.8, 0.0, 0.68, "film"), ("Brake dust", "#6A4E38", 0.96, 0.0, 0.46, "clouds"), ("Dust on the ledges", "#86725A", 0.97, 0.0, 0.66, "splash"),
            ("Dirt in the hollows", "#120E0B", 0.92, 0.0, 0.94, "hollows"), ("Bare metal", "#857D72", 0.4, 0.8, 0.55, "bare"), ("Rust", "#6B3A20", 0.92, 0.0, 0.6, "rust"), ("Grease", "#100D0A", 0.3, 0.0, 0.8, "grease"),
        ], gear_dirt),
    }  # fmt: skip


if __name__ == "__main__":
    main(Vehicle("bb63500", HERE / "locomotive.py", UNITS, NODES, looks, "bb63500_fittings"))
