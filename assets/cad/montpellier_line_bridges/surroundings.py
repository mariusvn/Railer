"""Water towers and retaining wall along the line around Montpellier. Sources: REFERENCES.md."""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "road_bridges"))
from deck_shapes import CONCRETE  # noqa: E402

from structure_shapes import APPEARANCES, Structure, box, loft, upright  # noqa: E402

APPEARANCES.update({"tower_concrete": ("#CFC9BC", 0.0, 0.9), "viaduct_stone": ("#B3A78F", 0.0, 0.95)})


def water_tower(name, height, stem, tank, tank_height):
    """Round stem that opens into a wide tank. Radii and heights in metres."""

    def build(level):
        structure = Structure(name, level)
        sides = (32, 14, 8)[level]
        flare = height - tank_height
        profile = [(-1.0, stem * 1.15), (3.0, stem), (flare - tank_height * 0.9, stem), (flare - tank_height * 0.35, stem * 1.35), (flare, tank * 0.72), (flare + tank_height * 0.35, tank), (height - 0.9, tank), (height, tank * 0.94)]
        if level == 2:
            profile = [profile[0], profile[3], profile[5], profile[-1]]
        structure.add("tower_concrete", upright(0, 0, profile, sides), smooth=level < 2, plain=True)
        if level < 2:
            structure.add("tower_concrete", upright(0, 0, [(height, tank * 0.3), (height + 0.8, tank * 0.28)], sides // 2))
            structure.add("window_dark", box((-0.6, 0.6), (stem * 1.05, stem * 1.12), (0, 2.4)))
        return structure

    return build


# Wall on the right between the Citadelle and Antigone: metres after KP 76.0, distance from track V2, top above the rail.
WALL = [
    (45, 5.3, 6.9), (60, 5.6, 7.0), (75, 5.8, 7.1), (90, 5.9, 6.7), (105, 5.9, 6.0), (120, 5.7, 5.2), (135, 5.7, 5.0), (150, 5.7, 4.9), (165, 5.5, 5.2),
    (180, 5.2, 5.7), (195, 4.9, 6.3), (210, 4.8, 6.7), (225, 4.8, 7.2), (240, 4.6, 7.7), (255, 4.4, 8.0), (270, 4.3, 8.2), (284, 4.2, 8.2),
]  # fmt: skip
# The track curves: place of V2 for each station, in the axes of the model. Origin at KP 76.144.
WALL_AXIS = [
    (-98.98, -2.49, 0.0595), (-83.99, -1.71, 0.0388), (-69.0, -1.13, 0.0388), (-54.01, -0.63, 0.0197), (-39.01, -0.34, 0.0197), (-24.01, -0.04, 0.0197), (-9.0, 0.0, 0.0), (6.0, -0.0, 0.0),
    (21.0, 0.0, 0.0), (36.01, -0.01, -0.008), (51.01, -0.13, -0.008), (66.01, -0.25, -0.008), (81.02, -0.37, -0.008), (96.02, -0.46, -0.0051), (111.02, -0.54, -0.0051), (126.03, -0.61, -0.0051), (140.03, -0.68, -0.0051),
]  # fmt: skip


def citadelle_wall(level):
    """Stone retaining wall beside the right-hand track, with a coping and shallow buttresses."""
    structure = Structure("citadelle_retaining_wall", level)
    stations = list(zip(WALL, WALL_AXIS))
    if level == 2:
        stations = stations[::2]
    wall, coping = [], []
    for (_, reach, top), (x, b, slope) in stations:
        normal = (-math.sin(slope), math.cos(slope))
        point = lambda out, height: (x + normal[0] * out, b + normal[1] * out, height)
        wall.append([point(reach, -1.2), point(reach + 2.2, -1.2), point(reach + 1.6, top), point(reach + 0.6, top)])
        coping.append([point(reach + 0.45, top), point(reach + 1.5, top), point(reach + 1.5, top + 0.3), point(reach + 0.45, top + 0.3)])
    structure.add("viaduct_stone", loft(wall))
    structure.add(CONCRETE, loft(coping))
    if level < 2:
        for (_, reach, top), (x, b, slope) in stations[1:-1]:
            normal, along = (-math.sin(slope), math.cos(slope)), (math.cos(slope), math.sin(slope))
            ring = lambda out, height, half: [(x + normal[0] * o + along[0] * a, b + normal[1] * o + along[1] * a, height) for o, a in ((out, -half), (out, half), (reach + 1.5, half), (reach + 1.5, -half))]
            structure.add("viaduct_stone", loft([ring(reach - 0.25, -1.2, 0.8), ring(reach + 0.45, top - 0.3, 0.6)]))
    return structure


MODELS = {
    "le_cres_water_tower": water_tower("le_cres_water_tower", 50.6, 3.6, 10.4, 11.0),
    "villeneuve_water_tower": water_tower("villeneuve_water_tower", 37.0, 3.0, 8.1, 8.0),
    "citadelle_retaining_wall": citadelle_wall,
}
