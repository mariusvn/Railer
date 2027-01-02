"""Paints the cab of the Z 7300 with TextureCraft: `<material>.painted` beside cab.glb, for each of cab_materials.PAINTED.

python assets/cad/z7300/cab_painting.py [DIRECTORY]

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

PAINT = {"clouds": 0.08, "corners": 0.5, "edges": 0.18, "used": 0.3, "chips": 0.15, "under": "#5B5346"}
WEAR = {
    "desk_black": PAINT | {"clouds": 0.12, "corners": 0.35, "edges": 0.24, "used": 0.4, "chips": 0.2, "under": "#77756D", "rubbed": "#3E3F40"},
    "panel_black": PAINT | {"clouds": 0.1, "corners": 0.4, "edges": 0.16, "used": 0, "chips": 0, "under": "#77756D"},
    "hood_grey": PAINT | {"edges": 0.18, "used": 0, "chips": 0.15, "under": "#8D8C86"},
    "cab_blue": PAINT | {"edges": 0.25, "used": 0.3, "under": "#B4B2A6"},
    "cab_cream": PAINT | {"edges": 0.12, "chips": 0.1},
    "cab_ceiling": PAINT | {"edges": 0.1, "used": 0, "chips": 0},
    "cab_grey": PAINT | {"edges": 0.22},
    "floor_plate": PAINT | {"clouds": 0.3, "corners": 0.6, "edges": 0.2, "used": 0.5, "chips": 0, "under": "#55534E", "rubbed": "#A3A29B"},
    "pedal_black": PAINT | {"corners": 0.5, "edges": 0.4, "used": 0.5, "chips": 0.3, "under": "#9A978E"},
    "seat_blue": PAINT | {"corners": 0.3, "edges": 0, "used": 0, "chips": 0},
    "seat_leather": PAINT | {"corners": 0.3, "edges": 0.25, "used": 0, "chips": 0, "under": "#3E4048"},
}


def relief(name, places):
    """Grained paint of the desk, chequered floor, sound holes of the ceiling, cloth: in millimetres."""
    x, y, z = np.moveaxis(places, -1, 0)
    if name in ("desk_black", "panel_black", "seat_leather"):
        # Fine orange skin.
        return 0.16 * noise(places, 0.0022, 2)
    if name == "floor_plate":
        # Raised almonds, turned by a right angle from one to the next.
        pitch = 0.036
        column, row = np.floor(x / pitch), np.floor(y / pitch)
        a, b = (x / pitch - column - 0.5) * pitch, (y / pitch - row - 0.5) * pitch
        turned = (column + row) % 2 == 0
        along = np.where(turned, a + b, a - b) * 0.7071
        across = np.where(turned, a - b, a + b) * 0.7071
        return 1.5 * ramp(np.hypot(along / 0.0165, across / 0.0042), 1, 0.55)
    if name == "seat_blue":
        return 0.25 * noise(places, 0.0016, 2)
    height = 0.05 * noise(places, 0.0035, 3)
    if name == "cab_ceiling":
        # Small holes of the sound lining, in staggered rows.
        pitch = 0.014
        row = np.floor(y / (pitch * 0.866))
        a = (x + 0.5 * pitch * (row % 2)) / pitch
        distance = np.hypot((a - np.floor(a) - 0.5) * pitch, (y / (pitch * 0.866) - row - 0.5) * pitch * 0.866)
        height = height - 0.5 * ramp(distance, 0.0026, 0.0016)
    return height


def used(name, places):
    """Hands on the table and its edge, shoes on the floor and at the foot of the walls."""
    x, y, z = np.moveaxis(places, -1, 0)
    if name == "desk_black":
        return ramp(y, -11.85, -11.5) * ramp(np.abs(x - 0.65), 0.62, 0.3)
    if name == "floor_plate":
        return np.exp(-(((x - 0.1) / 0.7) ** 4)) * ramp(y, -11.9, -11.3)
    if name == "pedal_black":
        return ramp(z, 1.75, 1.6)
    return ramp(z, 1.95, 1.55)


if __name__ == "__main__":
    paint_cab("z7300", Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/z7300", MATERIALS, PAINTED, WEAR, relief, used)
