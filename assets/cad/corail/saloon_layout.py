"""Painted units of the saloons and the platforms of the Vtu: sizes, places, dirt. Plain Python, outside_build.py reads it.

A finish is lit at night when its name starts with `interior_`: so do the names of these units.
"""

# Unit: (side of its texture in pixels, metres between the sculpted model and the one of the game).
UNITS = {}
# What a coach has besides its plain `inside_...`: (node, is turned by half a turn, place in metres).
PARTS = {"first": [], "second": []}


def looks(painting):
    """Masks and layers of each unit, see outside_build.py."""
    return {}
