"""Paint of the sides, in (s, z): distance behind the buffers and height. Red and grey of the Languedoc-Roussillon region.

Every shape is our own drawing, read on the photos. Only the sculpted model has them: they are baked.
"""

import math
from functools import cache

import shapely
from shapely.affinity import rotate, translate
from shapely.geometry import LineString, Polygon

from ..bb26000.sheets import rectangle
from .dimensions import *

BAND = (1970, 3030)
# Middle of the large orange star, which goes round a window.
STAR = {"m": (4580, 2300), "r": (4000, 2300)}
CAPTION = {"m": (2420, 1655), "r": (3400, 1690)}


def star(centre, inner, outer, width, angles=range(6), start=90):
    rays = [LineString([(inner, 0), (outer, 0)]).buffer(width / 2, quad_segs=3) for _ in angles]
    return [translate(rotate(ray, start + 60 * k, origin=(0, 0)), *centre) for ray, k in zip(rays, angles)]


def lattice(first, last, low, high, pitch=430):
    """Small stars on a triangular net, whose rays nearly touch."""
    rows, rays = pitch * math.sqrt(3) / 2, []
    for row in range(int((high - low) / rows) + 2):
        for column in range(int((last - first) / pitch) + 2):
            centre = first + (column + 0.5 * (row % 2)) * pitch, low + row * rows
            rays += star(centre, 62, 172, 24, start=90)
    return shapely.union_all(rays).intersection(rectangle(first, last, low, high))


def red_zone(car):
    """Red up to the two rays that look at the middle of the train."""
    s, z = STAR[car]
    slope = math.tan(math.radians(30))
    return Polygon([(-500, 700), (s + (z - 700) / slope, 700), (s, z), (s + (WALL_TOP - z) / slope, WALL_TOP), (s + (WALL_TOP - z) / slope, 3800), (-500, 3800)])


def band(car):
    """Dark strip between the windows."""
    last = {"m": 22050, "r": 21990}[car]
    shape = Polygon([(985, BAND[0]), (last, BAND[0]), (last, BAND[1]), (1335, BAND[1])])
    if car == "r":
        # The door of the trailer is plain grey.
        shape = shape.difference(rectangle(DOORS["r"][0][0] - 12, DOORS["r"][0][1] + 12, *BAND))
    return shape


@cache
def layers(car, side):
    """(finish, shape), one over the other."""
    zone = red_zone(car)
    marks = lattice(-200, 7800, 900, 3400).intersection(zone)
    far = lattice(20950, BODY_END, 1060, 3300)
    # Fewer marks towards the middle of the car: they fade there.
    far = shapely.union_all([part for part in getattr(far, "geoms", [far]) if part.centroid.x > 20950 + 900 * abs(math.sin(part.centroid.x * 0.37 + part.centroid.y))])
    rows = [("z2_grey", rectangle(-500, 26000, 700, 3800)), ("z2_grey_mark", far), ("z2_red", zone), ("z2_red_mark", marks)]
    rows += [("z2_orange", ray) for ray in star(STAR[car], 560, 2150, 262)]
    rows.append(("z2_band", band(car)))
    for centre, size, colour in far_stars(car, side):
        rows += [(colour, ray) for ray in star(centre, size * 0.24, size, size * 0.2)]
    rows.append(("z2_sill", rectangle(-500, 26000, 600, SILL_TOP)))
    return tuple(rows)


def far_stars(car, side):
    door = sum(DOORS[car][1]) / 2
    stars = [((door, 1560), 330, "z2_orange")]
    if (car, side) != ("r", -1):
        stars += [((22290, 2720), 300, "z2_orange"), ((23240, 2380), 300, "z2_orange")]
    if side == -1:
        stars.append((({"m": 21380, "r": 22780}[car], 1600), 330, "z2_red"))
    return stars

