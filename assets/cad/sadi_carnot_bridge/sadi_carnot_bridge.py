"""Road bridge beside the Foch bridge at Sète. Sources: REFERENCES.md.

The real bridge (2019) is the work of an architect in activity: this is a plain white bridge of the same place, size
and colour, not a copy. `x` along the road towards the station, `b` to its right (sea side), `h` above sea level.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "road_bridges"))
from deck_shapes import CONCRETE, ROAD, box, swept  # noqa: E402

from structure_shapes import Structure, beam  # noqa: E402

WHITE = "painted_steel_white"
HALF_LENGTH = 26.5
TRUSS = 5.3
ROAD_LEVEL = 4.0
LOW_CHORD = 4.35


def top_chord(x):
    """Higher towards the town, where the portal stands."""
    return LOW_CHORD + 1.4 + 5.4 * min(1.0, (HALF_LENGTH - x) / 34) ** 0.8


def bridge(level):
    structure = Structure("sadi_carnot_bridge", level)
    structure.add(ROAD, box((-HALF_LENGTH - 2, HALF_LENGTH + 2), (-3.6, 3.6), (ROAD_LEVEL - 0.3, ROAD_LEVEL)), plain=True)
    for side in (-1, 1):
        structure.add(CONCRETE, box((-HALF_LENGTH - 2, HALF_LENGTH + 2), sorted((side * 3.6, side * 6.6)), (ROAD_LEVEL - 0.35, ROAD_LEVEL + 0.15)))
        structure.add(WHITE, box((-HALF_LENGTH, HALF_LENGTH), sorted((side * (TRUSS - 0.25), side * (TRUSS + 0.25))), (2.4, LOW_CHORD + 0.35)))
        truss(structure, side * TRUSS)
        structure.add(CONCRETE, box(sorted((side * HALF_LENGTH, side * (HALF_LENGTH + 2.5))), (-7, 7), (-2, ROAD_LEVEL - 0.35)))
    if level < 2:
        count = (18, 7)[level]
        for index in range(count):
            x = -HALF_LENGTH + 0.6 + (2 * HALF_LENGTH - 1.2) * index / (count - 1)
            structure.add(WHITE, box((x - 0.12, x + 0.12), (-TRUSS, TRUSS), (2.7, ROAD_LEVEL - 0.3)), plain=True)
    portal(structure)
    return structure.assembly()


def truss(structure, b):
    panels = (10, 10, 5)[structure.level]
    places = [-HALF_LENGTH + 6.0 + (2 * HALF_LENGTH - 6.0) * index / panels for index in range(panels + 1)]
    for first, second in zip(places, places[1:]):
        structure.add(WHITE, beam((first, b, top_chord(first)), (second, b, top_chord(second)), 0.55, 0.5), plain=True)
    for x in places[1:-1]:
        structure.add(WHITE, box((x - 0.16, x + 0.16), (b - 0.2, b + 0.2), (LOW_CHORD, top_chord(x))), plain=True)
    if structure.level < 2:
        for index, (first, second) in enumerate(zip(places, places[1:])):
            low, high = (second, first) if index % 2 else (first, second)
            structure.add(WHITE, beam((low, b, LOW_CHORD + 0.3), (high, b, top_chord(high) - 0.2), 0.28, 0.3), plain=True)


def portal(structure):
    """Frame over the road on the town side, with the counterweight between its legs."""
    for x in (-HALF_LENGTH + 0.5, -HALF_LENGTH + 6.0):
        for side in (-1, 1):
            structure.add(WHITE, box((x - 0.35, x + 0.35), (side * TRUSS - 0.35, side * TRUSS + 0.35), (LOW_CHORD, 12.2)))
        structure.add(WHITE, box((x - 0.35, x + 0.35), (-TRUSS, TRUSS), (11.4, 12.2)))
    structure.add(WHITE, box((-HALF_LENGTH - 0.6, -HALF_LENGTH + 3.4), (-TRUSS - 0.2, TRUSS + 0.2), (9.2, 12.4)))
    for side in (-1, 1):
        structure.add(WHITE, box((-HALF_LENGTH + 0.5, -HALF_LENGTH + 6.0), (side * TRUSS - 0.2, side * TRUSS + 0.2), (11.5, 12.1)))


MODELS = {"sadi_carnot_bridge": bridge}
