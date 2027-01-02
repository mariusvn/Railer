"""Paints the cab of the BB 7200 with TextureCraft: `<material>.painted` beside cab.glb, for each of cab_materials.PAINTED.

python assets/cad/bb7200/cab_painting.py [DIRECTORY]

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

PAINT = {"clouds": 0.1, "corners": 0.55, "edges": 0.4, "used": 0.3, "chips": 0.15, "under": "#7A7263"}
SOFT = PAINT | {"edges": 0.3, "chips": 0}
WEAR = {
    "desk_brown": PAINT | {"corners": 0.35, "edges": 0.35, "used": 0.4, "chips": 0.12, "under": "#6B655C", "rubbed": "#3A302A"},
    "fascia_black": PAINT | {"corners": 0.4, "edges": 0.3, "chips": 0.12, "used": 0.2, "under": "#65656A", "rubbed": "#303134"},
    "dash_black": SOFT | {"clouds": 0.2, "edges": 0.2, "under": "#3A3B3E", "rubbed": "#2A2B2E"},
    "switch_steel": PAINT | {"clouds": 0.3, "edges": 0.8, "chips": 0.9, "used": 0.5, "under": "#7A4A30", "rubbed": "#6B655C"},
    "lining_cream": PAINT | {"chips": 0},
    "lining_cream_plain": PAINT,
    "bulkhead_cream": PAINT,
    "ceiling_cream": SOFT | {"used": 0},
    "floor_chequer": PAINT | {"clouds": 0.3, "corners": 0.75, "used": 0.6, "chips": 0, "under": "#B5B1A8", "rubbed": "#A39F96"},
    "pedal_black": PAINT | {"edges": 0.8, "used": 0.5, "under": "#8C8A84", "rubbed": "#4A4A4A"},
    "houndstooth_cloth": SOFT | {"clouds": 0.15, "corners": 0.4, "used": 0.92, "under": "#3A302C", "rubbed": "#232329"},
    "brown_leather": SOFT | {"corners": 0.4, "used": 0.35, "under": "#6B4B3E", "rubbed": "#5A4034"},
}


def holes(a, b, pitch, radius, depth):
    """Round holes in staggered rows, in millimetres of height."""
    row = np.floor(b / (pitch * 0.866))
    along = (a + 0.5 * pitch * (row % 2)) / pitch
    distance = np.hypot((along - np.floor(along) - 0.5) * pitch, (b / (pitch * 0.866) - row - 0.5) * pitch * 0.866)
    return -depth * ramp(distance, radius * 1.25, radius * 0.75)


def relief(name, places):
    """Brushed paint, the perforated lining of the walls, the grain of the leather, the ribs of the floor."""
    x, y, z = np.moveaxis(places, -1, 0)
    grain = {"desk_brown": (0.12, 0.0022), "dash_black": (0.2, 0.0025), "brown_leather": (0.14, 0.004), "fascia_black": (0.03, 0.002)}.get(name, (0.05, 0.0035))
    height = grain[0] * noise(places, grain[1], 3)
    if name == "lining_cream":
        height = height + holes(y, z, 0.011, 0.0022, 0.5) * (z < 3.26)
    if name == "houndstooth_cloth":
        height = height + 0.12 * (np.sin(x * 1400) * np.sin((y + z) * 1400))
    if name == "floor_chequer":
        # Raised almonds, one way then the other.
        pitch = 0.032
        column, row = np.floor(x / pitch), np.floor(y / pitch)
        a, b = x / pitch - column - 0.5, y / pitch - row - 0.5
        turned = (column + row) % 2 == 0
        along, across = np.where(turned, a + b, a - b) * 0.707, np.where(turned, a - b, a + b) * 0.707
        height = height + 1.1 * ramp(np.hypot(along / 0.42, across / 0.12), 1, 0.45)
    return height


def used(name, places):
    """Hands on the edges of the desk, shoes at the foot of the walls and on the floor before the seats."""
    x, y, z = np.moveaxis(places, -1, 0)
    if name in ("desk_brown", "fascia_black", "switch_steel", "dash_black"):
        return ramp(y, -7.1, -6.9)
    if name == "floor_chequer":
        return np.exp(-(((y + 6.5) / 0.55) ** 4))
    if name == "houndstooth_cloth":
        # Its dark checks, with broken corners, in cells of 26 mm. Far above 1: full strength everywhere.
        a, b = (np.floor(value / 0.0065).astype(int) % 4 for value in (x, y * 0.9 - z))
        return 60.0 * np.array([[1, 1, 1, 1], [1, 1, 1, 0], [0, 1, 0, 0], [1, 0, 0, 0]])[b, a]
    if name in ("brown_leather", "pedal_black"):
        return np.ones_like(x) * 0.6
    return ramp(z, 2.0, 1.65)


if __name__ == "__main__":
    paint_cab("bb7200", Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/bb7200", MATERIALS, PAINTED, WEAR, relief, used)
