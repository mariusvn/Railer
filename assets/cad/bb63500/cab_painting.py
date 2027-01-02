"""Paints the cab of the BB 63500 with TextureCraft: `<material>.painted` beside cab.glb, for each of cab_materials.PAINTED.

python assets/cad/bb63500/cab_painting.py [DIRECTORY]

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

PAINT = {"clouds": 0.1, "corners": 0.55, "edges": 0.5, "used": 0.3, "chips": 0.8, "under": "#5B5346"}
WEAR = {
    "cab_cream": PAINT,
    "cab_ceiling": PAINT | {"edges": 0.2, "used": 0, "chips": 0, "under": "#6A6455"},
    "desk_ochre": PAINT | {"edges": 0.65, "used": 0.45, "under": "#3A2A1C"},
    "lino_dark": PAINT | {"clouds": 0.2, "edges": 0.3, "used": 0.6, "chips": 0, "under": "#5E5C58", "rubbed": "#3C3A38"},
    "cabinet_cream": PAINT | {"edges": 0.6},
    "stool_vinyl": PAINT | {"corners": 0.4, "edges": 0.3, "used": 0, "chips": 0, "under": "#4A4440"},
    "valve_yellow": PAINT | {"clouds": 0.2, "edges": 0.5, "under": "#7A766C"},
}


def relief(name, places):
    """Brushed paint, in several coats; finer grains for what is not painted."""
    height = {"stool_vinyl": 0.16, "valve_yellow": 0.18}.get(name, 0.05) * noise(places, {"stool_vinyl": 0.003, "valve_yellow": 0.004}.get(name, 0.0035), 3)
    if name == "cab_ceiling":
        # Small holes of the sound lining, in staggered rows.
        x, y, pitch = places[..., 0], places[..., 1], 0.018
        row = np.floor(y / (pitch * 0.866))
        a = (x + 0.5 * pitch * (row % 2)) / pitch
        distance = np.hypot((a - np.floor(a) - 0.5) * pitch, (y / (pitch * 0.866) - row - 0.5) * pitch * 0.866)
        height = height - 0.5 * ramp(distance, 0.0034, 0.0022)
    return height


def used(name, places):
    """Hands on the desk, shoes at the foot of the walls and on the floor between both seats."""
    x, y, z = np.moveaxis(places, -1, 0)
    if name == "desk_ochre":
        return np.maximum(ramp(z, 2.45, 2.56), ramp(z, 1.95, 1.72))
    if name == "lino_dark":
        return np.exp(-((x / 0.95) ** 4) - ((y - 3.95) / 0.5) ** 4)
    return ramp(z, 2.05, 1.7)


if __name__ == "__main__":
    paint_cab("bb63500", Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/bb63500", MATERIALS, PAINTED, WEAR, relief, used)
