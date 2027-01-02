"""Paints the cab of the Z 56300 with TextureCraft: `<material>.painted` beside cab.glb, for each of cab_materials.PAINTED.

python assets/cad/z56300/cab_painting.py [DIRECTORY]

DIRECTORY holds the cab.glb of cab_build.py: run this again after every build of the cab.
"""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROJECT = HERE.parents[2]
sys.path[:0] = [str(PROJECT / "assets/cad/shared"), str(HERE)]

import numpy as np  # noqa: E402

from cab_materials import MATERIALS, PAINTED  # noqa: E402
from cab_texturing import paint_cab  # noqa: E402
from painting_tools import noise, ramp  # noqa: E402

# A recent cab, kept clean: a little wear where hands and shoes pass.
PAINT = {"clouds": 0.07, "corners": 0.35, "edges": 0.18, "used": 0.2, "chips": 0, "under": "#6E7278"}
WEAR = {
    "lining_grey": PAINT,
    "lining_light": PAINT | {"clouds": 0.06},
    "ceiling_mesh": PAINT | {"edges": 0, "used": 0, "corners": 0.25},
    "desk_slate": PAINT | {"edges": 0.25, "used": 0.1, "under": "#50565E", "rubbed": "#3A4047"},
    "desk_lip": PAINT | {"edges": 0.25, "used": 0.1, "under": "#4A4A55", "rubbed": "#363742"},
    "panel_charcoal": PAINT | {"edges": 0.25, "under": "#43484F"},
    "cabinet_slate": PAINT | {"edges": 0.25, "under": "#4C5259"},
    "floor_rubber": PAINT | {"clouds": 0.15, "corners": 0.55, "used": 0.3, "under": "#5E5C58", "rubbed": "#4A4A49"},
    "door_grey": PAINT | {"edges": 0.3, "used": 0.3},
}


def relief(name, places):
    """Grain of the moulded plastics, studs of the floor, holes of the ceiling."""
    size, depth = {"lining_grey": (0.0022, 0.05), "lining_light": (0.0022, 0.04), "floor_rubber": (0.003, 0.08), "ceiling_mesh": (0.004, 0.02), "door_grey": (0.003, 0.03)}.get(name, (0.0016, 0.07))
    height = depth * noise(places, size, 3)
    # No chips in this cab: takes away the dents that write_images of cab_texturing.py always cuts for them.
    height = height + 0.12 * ramp(noise(places, (0.011, 0.011, 0.016), 3), 0.69, 0.73) * ramp(noise(places, 0.35, 2), 0.52, 0.64)
    x, y = places[..., 0], places[..., 1]
    if name == "ceiling_mesh":
        # Holes of the perforated sheet, in staggered rows.
        pitch = 0.014
        row = np.floor(y / (pitch * 0.866))
        a = (x + 0.5 * pitch * (row % 2)) / pitch
        distance = np.hypot((a - np.floor(a) - 0.5) * pitch, (y / (pitch * 0.866) - row - 0.5) * pitch * 0.866)
        height = height - 0.9 * ramp(distance, 0.0046, 0.0032)
    if name == "floor_rubber":
        a, b = (value / 0.025 - np.floor(value / 0.025) - 0.5 for value in (x, y))
        height = height + 0.5 * ramp(np.hypot(a, b), 0.36, 0.26)
    return height


def used(name, places):
    """Hands on the edge of the desk, shoes between the doors. `y` is in the axes of the front car, whose middle is 9.3 m behind
    the coupler."""
    x, y, z = np.moveaxis(places, -1, 0)
    s = y + 9.3
    if name in ("desk_slate", "desk_lip"):
        return ramp(s, 1.32, 1.46) * ramp(np.abs(x), 0.75, 0.4)
    if name == "floor_rubber":
        return np.exp(-(((s - 3.0) / 0.45) ** 4))
    return ramp(z, 1.75, 1.35)


if __name__ == "__main__":
    paint_cab("z56300", Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/z56300", MATERIALS, PAINTED, WEAR, relief, used)
