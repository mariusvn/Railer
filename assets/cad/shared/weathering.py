"""Wear of a maintained SNCF locomotive, placed by hand from the hollows and the edges of its bakes: no generator, whose
patterns are stretched on a long model. Used by the `looks` of a vehicle, see assets/cad/bb63500/outside_build.py.

Places are metres (x left, y rear, z up). Masks go from 0 to 1.
"""

import numpy as np

from painting_tools import noise, ramp


def box(value, low, high, soft=0.01):
    """1 between both limits."""
    return ramp(value, low - soft, low + soft) * ramp(value, high + soft, high - soft)


def columns(x, y, z, normals, width=0.02, height=0.9, octaves=3):
    """Fine upright streaks, as rain leaves on a side."""
    along = np.where(np.abs(normals[..., 1]) > np.abs(normals[..., 0]), x, y)
    return noise(np.stack([along, z, np.zeros_like(z)], -1), (width, height, 1), octaves)


def common(hollows, edges, x, y, z, normals, low, high, hollow_reach=1.0, chipped=1.0):
    """Masks that every part has. Dirt grows from the height `high` down to `low`. `chipped` from 0 to 1 is for the edges."""
    places = np.stack([x, y, z], -1)
    fine, middle, large = noise(places, 0.03, 3), noise(places, 0.16, 3), noise(places, 0.8, 3)
    upright = 1 - np.abs(normals[..., 2]) ** 2
    depth = ramp(z, high, low)
    streaks = ramp(columns(x, y, z, normals), 0.42, 0.72)
    return {
        "film": (0.25 + 0.45 * ramp(large, 0.3, 0.7) + 0.5 * streaks * upright) * (0.35 + 0.65 * depth),
        "hollows": np.clip(ramp(hollows, 0.08, 0.75 / hollow_reach) * (0.55 + 0.9 * ramp(middle, 0.25, 0.75)), 0, 1),
        "chips": np.maximum(ramp(edges, 0.55, 0.8) * ramp(fine, 0.7 - 0.14 * chipped, 0.75 - 0.14 * chipped) * ramp(middle, 0.42, 0.6), ramp(noise(places, 0.016, 2), 0.83, 0.87) * depth),
        "rust": ramp(noise(places + 5, 0.012, 2), 0.8, 0.86) * ramp(middle, 0.45, 0.7) * (0.3 + 0.7 * depth),
    }


def runs_below(x, y, z, normals, first, last, foot, length=0.35):
    """Dirty water that ran from the foot of an opening which goes from `first` to `last` along the vehicle."""
    below = np.clip((foot - z) / length, 0, 1)
    return box(y, first, last, 0.02) * (z < foot) * (1 - below) ** 1.5 * ramp(columns(x, y, z, normals, 0.03, 2.5), 0.38, 0.68)


def around(y, z, first, last, low, high, reach=0.05):
    """Dirt around an opening, outside it."""
    away = np.hypot(np.maximum(np.maximum(first - y, y - last), 0), np.maximum(np.maximum(low - z, z - high), 0))
    return np.exp(-((away / reach) ** 1.3)) * (away > 1e-4)
