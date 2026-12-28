"""Level crossing PN 64, KP 94.465: crossing surface, two half barriers, lights and bells. Sources: REFERENCES.md.

Same frame as the road bridges, see deck_shapes.py. The track is V1 at `b` 0 and V2 at 3.72. Each arm is a node
with its origin on its axis, drawn raised.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "road_bridges"))
from deck_shapes import CONCRETE, ROAD, Way, box, round_bar, strip, swept  # noqa: E402

from structure_shapes import APPEARANCES, ARRISES, Structure, circle, prism, turned  # noqa: E402

APPEARANCES.update({
    "crossing_panel": ("#4E4C48", 0.0, 0.95),
    "crossing_kerb": ("#D5D2C6", 0.0, 0.85),
    "barrier_grey": ("#9AA0A0", 0.1, 0.6),
    "barrier_white": ("#E8E7E1", 0.0, 0.5),
    "barrier_red": ("#B3201F", 0.0, 0.5),
    "crossing_target_black": ("#17181A", 0.0, 0.6),
    "crossing_lamp_red": ("#8E1512", 0.0, 0.25),
})  # fmt: skip
ARRISES.update({"barrier_grey": 0.012})
TRACKS = (0.0, 3.72)
HALF_ROAD = 2.55
# Towards -b, the road is slightly skewed and goes down.
ROAD_MIDDLE = [(0.4, -13.0, -0.35), (0.2, -9.0, -0.16), (0.0, -5.0, -0.04), (-0.1, -2.0, 0.0), (-0.6, 3.7, 0.0), (-0.8, 6.0, 0.04), (-1.1, 8.0, 0.12), (-1.4, 12.0, 0.11)]
AXIS_HEIGHT = 0.98
RAISED_DEGREES = 82


def level_crossing(level):
    structure = Structure("pn64_level_crossing", level)
    way = Way(ROAD_MIDDLE)
    surface(structure, way)
    # Each barrier closes the half of the road used by the vehicles that arrive on its side.
    arms = []
    for name, x, b, reach, side in (("half_barrier_sea", -3.45, -5.9, 3.55, 1), ("half_barrier_town", 2.9, 7.6, 3.7, -1)):
        ground = -0.1 if b < 0 else 0.1
        machine(structure, x, b, side, ground)
        light(structure, x - side * 0.95, b - 0.35 * (1 if b > 0 else -1), 1 if b > 0 else -1, ground)
        arms.append(arm(name, x, b, reach, side, level))
    structure.add("render_grey", box((-9.2, -6.5), (-7.0, -5.7), (-0.9, 2.1)))
    structure.add(CONCRETE, box((-9.35, -6.35), (-7.15, -5.55), (2.1, 2.25)))
    return structure.assembly(*arms)


def surface(structure, way):
    rail_gaps = [-1.95]
    for track in TRACKS:
        rail_gaps += [track - 0.83, track - 0.655, track + 0.655, track + 0.83]
    rail_gaps.append(TRACKS[1] + 1.95)
    station = way.station_at
    for start, end in zip(rail_gaps[::2], rail_gaps[1::2]):
        structure.add("crossing_panel", strip(way, (-HALF_ROAD - 0.25, HALF_ROAD + 0.25), (-0.16, -0.004), station(start), station(end)))
    for start, end in ((0, station(rail_gaps[0])), (station(rail_gaps[-1]), way.length)):
        structure.add(ROAD, strip(way, (-HALF_ROAD, HALF_ROAD), (-0.95, 0), start, end), plain=True)
        if structure.level < 2:
            for edge in (-HALF_ROAD, HALF_ROAD):
                near, far = (start, end - 0.8) if start == 0 else (start + 0.8, end)
                structure.add("crossing_kerb", strip(way, (edge - 0.09, edge + 0.09), (-0.95, 0.1), near, far))


def machine(structure, x, b, side, ground):
    """Grey cabinet with a rounded lid."""
    structure.add(CONCRETE, box((x - 0.45, x + 0.4), (b - 0.4, b + 0.4), (ground - 0.6, ground + 0.08)))
    structure.add("barrier_grey", box((x - 0.24, x + 0.24), (b - 0.2, b + 0.2), (ground + 0.08, 0.78)))
    lid = [(b - 0.27, 0.78), (b + 0.27, 0.78), (b + 0.27, 1.08), (b + 0.15, 1.18), (b - 0.15, 1.18), (b - 0.27, 1.08)]
    structure.add("barrier_grey", prism("x", lid, (x - 0.36, x + 0.36)))


def light(structure, x, b, facing, ground):
    """Red light in a black disc, seen from the road, over its bell and its plate."""
    sides = (16, 8, 6)[structure.level]
    structure.add("barrier_grey", round_bar((x, b, ground - 0.5), (x, b, 2.35), 0.055, (8, 6, 4)[structure.level]))
    place = lambda out, height=2.3: (x, b + facing * out, height)
    structure.add("barrier_white", swept(circle(place(0.06), 0.31, (0, facing, 0), sides), (0, facing * 0.03, 0)), plain=True)
    structure.add("crossing_target_black", swept(circle(place(0.09), 0.26, (0, facing, 0), sides), (0, facing * 0.02, 0)), plain=True)
    structure.add("crossing_lamp_red", swept(circle(place(0.11), 0.1, (0, facing, 0), sides), (0, facing * 0.02, 0)), plain=True)
    if structure.level < 2:
        visor = [(-0.13, 0.04), (-0.12, 0.12), (0, 0.17), (0.12, 0.12), (0.13, 0.04), (0.1, 0.04), (0.09, 0.09), (0, 0.13), (-0.09, 0.09), (-0.1, 0.04)]
        structure.add("crossing_target_black", swept([(x + across, b + facing * 0.11, 2.3 + up) for across, up in visor], (0, facing * 0.38, -0.05)), plain=True)
        structure.add("barrier_grey", turned(place(0.06, 1.83), place(0.2, 1.83), [(0, 0.13), (0.6, 0.12), (1, 0.05)], sides))
    structure.add("barrier_white", box((x - 0.38, x + 0.38), sorted((b + facing * 0.07, b + facing * 0.09)), (1.1, 1.6)), plain=True)


def arm(name, x, b, reach, side, level):
    """Red and white bar with its counterweights."""
    structure = Structure(name, level)
    turn = side * math.radians(RAISED_DEGREES)

    def raised(x_range, b_range, h_range):
        lowered = box(x_range, b_range, h_range)
        spin = lambda along, up: (along * math.cos(turn) - up * math.sin(turn), along * math.sin(turn) + up * math.cos(turn))
        corners = [(spin(px - x, height - AXIS_HEIGHT), pb) for px, pb, height in lowered.outline]
        along, across, up = lowered.direction
        (dx, dh) = spin(along, up)
        return swept([(x + px, pb, AXIS_HEIGHT + height) for (px, height), pb in corners], (dx, across, dh))

    stripe = 0.42 if level < 2 else reach
    start, index = 0.35, 0
    while start < reach - 0.01:
        end = min(start + stripe, reach)
        structure.add(("barrier_white", "barrier_red")[index % 2], raised((x + side * start, x + side * end), (b - 0.035, b + 0.035), (AXIS_HEIGHT - 0.07, AXIS_HEIGHT + 0.07)), plain=True)
        start, index = end, index + 1
    for plate in (-0.3, 0.3):
        structure.add("barrier_grey", raised((x - side * 0.75, x + side * 0.4), (b + plate - 0.02, b + plate + 0.02), (AXIS_HEIGHT - 0.1, AXIS_HEIGHT + 0.1)))
        structure.add("barrier_grey", raised((x - side * 0.95, x - side * 0.55), (b + plate - 0.05, b + plate + 0.05), (AXIS_HEIGHT - 0.3, AXIS_HEIGHT + 0.14)))
    structure.add("barrier_grey", raised((x + side * 0.3, x + side * 0.4), (b - 0.3, b + 0.3), (AXIS_HEIGHT - 0.06, AXIS_HEIGHT + 0.06)))
    return structure.assembly(origin=(x, b, AXIS_HEIGHT))


MODELS = {"pn64_level_crossing": level_crossing}
