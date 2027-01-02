"""Paints the cab of the CC 6500 with TextureCraft: `<material>.painted` beside cab.glb, for each of cab_materials.PAINTED.

python assets/cad/cc6500/cab_painting.py [DIRECTORY]

DIRECTORY holds the cab.glb of cab_build.py: run this again after every build of the cab.
"""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROJECT = HERE.parents[2]
sys.path[:0] = [str(PROJECT / "assets/cad/shared")]

import numpy as np  # noqa: E402

from cab_materials import MATERIALS, PAINTED  # noqa: E402
from cab_texturing import paint_cab  # noqa: E402
from painting_tools import noise, ramp  # noqa: E402

# A cab in service: paint in good order, dark dirt in the hollows, few chips, worn where hands and shoes go.
PAINT = {"clouds": 0.1, "corners": 0.55, "edges": 0.3, "used": 0.28, "chips": 0.35, "under": "#6E6A54"}
WEAR = {
    "desk_black": PAINT | {"clouds": 0.14, "corners": 0.22, "edges": 0.9, "nicked": True, "used": 0.25, "under": "#8E8D88", "rubbed": "#2E3031"},
    "panel_black": PAINT | {"corners": 0.22, "edges": 0.85, "nicked": True, "used": 0.1, "chips": 0.12, "under": "#8E8D88", "rubbed": "#2E3031"},
    "lining_olive": PAINT,
    "lining_holes": PAINT | {"edges": 0.1, "chips": 0},
    "ceiling_olive": PAINT | {"edges": 0, "used": 0, "chips": 0},
    "cupboard_olive": PAINT | {"edges": 0.45},
    "floor_brown": PAINT | {"clouds": 0.22, "edges": 0, "used": 0.55, "chips": 0, "under": "#6A5A54", "rubbed": "#5E4C47"},
    "floor_studs": PAINT | {"corners": 0.7, "edges": 0.7, "used": 0.5, "under": "#8D8C84", "rubbed": "#6C6856"},
    "seat_cloth_brown": PAINT | {"clouds": 0.18, "corners": 0.35, "edges": 0, "used": 0.25, "chips": 0, "rubbed": "#57423F"},
    "seat_vinyl": PAINT | {"corners": 0.4, "edges": 0.2, "used": 0, "chips": 0, "under": "#4A3C3A"},
    "pipe_olive": PAINT | {"edges": 0.5},
}


def holes(along, up, pitch, radius, depth):
    """Small holes in staggered rows, in millimetres of relief."""
    row = np.floor(up / (pitch * 0.866))
    a = (along + 0.5 * pitch * (row % 2)) / pitch
    distance = np.hypot((a - np.floor(a) - 0.5) * pitch, (up / (pitch * 0.866) - row - 0.5) * pitch * 0.866)
    return -depth * ramp(distance, radius * 1.1, radius * 0.7)


def relief(name, places):
    """Brushed paint, in several coats; holes of the sound linings; threads of the cloth; grain of the leathercloth."""
    x, y, z = np.moveaxis(places, -1, 0)
    size, strength = {"desk_black": (0.0022, 0.03), "seat_vinyl": (0.003, 0.16), "floor_brown": (0.004, 0.1)}.get(name, (0.0035, 0.05))
    height = strength * noise(places, size, 3)
    if name == "lining_holes":
        height = height + holes(y, z, 0.012, 0.0028, 0.5)
    if name == "seat_cloth_brown":
        height = height + 0.3 * np.sin(x * 2 * np.pi / 0.004) * np.sin((y + z) * 2 * np.pi / 0.004)
    return height


def used(name, places):
    """Hands on the desk, shoes at the foot of the walls and on the floor."""
    x, y, z = np.moveaxis(places, -1, 0)
    if name == "desk_black":
        # The lid of the console, where papers and elbows rub, then the edge of the desk.
        lid = np.exp(-(((x - 0.62) / 0.13) ** 4) - ((y + 8.4) / 0.17) ** 4) * (z > 2.5)
        return np.maximum(lid, 0.7 * ramp(y, -8.24, -8.17) * (z > 2.3))
    if name == "floor_brown":
        return np.exp(-(((x - 0.1) / 1.1) ** 4) - ((y + 8.0) / 0.45) ** 4)
    if name in ("floor_studs", "seat_cloth_brown"):
        return np.ones_like(x)
    return ramp(z, 1.95, 1.6)


if __name__ == "__main__":
    paint_cab("cc6500", Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/cc6500", MATERIALS, PAINTED, WEAR, relief, used)
