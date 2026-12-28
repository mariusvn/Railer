"""Level crossings: surface, two half barriers, lights and bells. One shape, sizes in CROSSINGS. Sources: REFERENCES.md.

Same frame as the road bridges, see deck_shapes.py. The track is V1 at `b` 0. The panels, the machines
and the arms follow the tracks, even where the road is not square to them. Each arm is a node with its origin on its
axis, drawn raised.
"""

import math
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "road_bridges"))
from deck_shapes import CONCRETE, ROAD, box, round_bar, swept  # noqa: E402

from structure_shapes import APPEARANCES, ARRISES, Structure, circle, prism, turned  # noqa: E402

APPEARANCES.update({
    "crossing_panel": ("#4E4C48", 0.0, 0.95),
    "crossing_kerb": ("#D5D2C6", 0.0, 0.85),
    "barrier_grey": ("#9AA0A0", 0.1, 0.6),
    "barrier_white": ("#E8E7E1", 0.0, 0.5),
    "barrier_red": ("#B3201F", 0.0, 0.5),
    "crossing_target_black": ("#17181A", 0.0, 0.6),
    "crossing_lamp_red": ("#8E1512", 0.0, 0.25),
    "marking_yellow": ("#C9A23A", 0.0, 0.8),
})  # fmt: skip
ARRISES.update({"barrier_grey": 0.012})
AXIS_HEIGHT = 0.98
RAISED_DEGREES = 82
SPACE_BETWEEN_RAILS = 1.507


@dataclass
class Barrier:
    """`side` is 1 when the arm goes towards Sète, -1 towards Nîmes."""

    name: str
    x: float
    b: float
    reach: float
    side: int
    ground: float
    # Of the light, towards the road and away from the track.
    light: tuple = (-0.95, -0.35)


@dataclass
class Crossing:
    # Middle of the road from left to right of the tracks: (x, b, height).
    road: list
    half_road: float
    barriers: tuple
    # Relay hut: middle, sides and height.
    hut: tuple
    second_track: float = 3.72
    # How much higher the left rail of each track is.
    cant: float = 0.0
    # Of the white kerbs, from the track. The whole road without one.
    kerb: float = None
    has_yellow_lines: bool = False
    # Lights on the other side of the road: (x, b, ground).
    more_lights: tuple = ()


CROSSINGS = {
    "pn64_level_crossing": Crossing(
        [(0.4, -13.0, -0.35), (0.2, -9.0, -0.16), (0.0, -5.0, -0.04), (-0.1, -2.0, 0.0), (-0.6, 3.7, 0.0), (-0.8, 6.0, 0.04), (-1.1, 8.0, 0.12), (-1.4, 12.0, 0.11)],
        2.55,
        (Barrier("half_barrier_sea", -3.45, -5.9, 3.55, 1, -0.1), Barrier("half_barrier_town", 2.9, 7.6, 3.7, -1, 0.1)),
        (-7.85, -6.35, 2.7, 1.3, 2.1),
    ),
    "pn39_level_crossing": Crossing(
        [(-4.1, -13.0, -0.24), (-2.2, -6.0, -0.1), (-0.65, -2.0, 0.0), (0.0, 0.0, 0.0), (1.2, 3.7, 0.0), (1.85, 5.7, 0.0), (2.3, 7.0, 0.02), (3.9, 12.0, -0.06), (4.9, 15.0, -0.18)],
        4.25,
        (Barrier("half_barrier_sea", -9.3, -4.0, 7.4, 1, -0.05, (0.6, 0.9)), Barrier("half_barrier_town", 7.2, 7.2, 4.9, -1, -0.1, (0.6, 0.9))),
        (10.8, 10.0, 2.6, 2.2, 2.5),
        second_track=3.73, kerb=6.0, has_yellow_lines=True,
        more_lights=((-4.0, 8.2, 0.0), (3.4, -4.9, -0.1)),
    ),
    "pn45_level_crossing": Crossing(
        [(-6.0, -13.0, 0.75), (-4.5, -10.0, 0.58), (-3.2, -7.0, 0.44), (-1.9, -4.0, 0.24), (-1.0, -2.0, 0.09), (0.0, 0.0, 0.035), (2.4, 3.7, 0.035), (3.6, 5.65, 0.0), (5.0, 8.0, -0.02), (8.3, 13.0, 0.4)],
        2.55,
        (Barrier("half_barrier_sea", -5.7, -3.5, 4.3, 1, 0.1, (0.6, 0.9)), Barrier("half_barrier_town", 9.6, 6.4, 5.4, -1, -0.25, (0.6, 0.9))),
        (-8.6, -4.0, 2.4, 2.4, 2.8),
        second_track=3.70, cant=0.07, kerb=2.6,
    ),
    "pn47_level_crossing": Crossing(
        [(8.1, -15.0, -0.38), (4.9, -9.0, -0.37), (3.1, -5.0, -0.14), (1.2, -2.0, 0.0), (0.0, 0.0, 0.0), (-2.0, 3.7, 0.0), (-3.1, 5.7, 0.03), (-4.4, 8.0, 0.0), (-7.2, 13.0, -0.33)],
        2.55,
        (Barrier("half_barrier_sea", -4.6, -2.95, 6.0, 1, -0.1, (0.9, 0.9)), Barrier("half_barrier_town", 0.9, 6.6, 5.0, -1, -0.05, (0.5, 0.9))),
        (-7.2, -3.8, 2.4, 2.4, 2.9),
        second_track=3.70, kerb=2.6, has_yellow_lines=True,
    ),
}  # fmt: skip


def level_crossing(crossing, name):
    def build(level):
        structure = Structure(name, level)
        surface(structure, crossing)
        # Each barrier closes the half of the road used by the vehicles that arrive on its side.
        arms = []
        for barrier in crossing.barriers:
            outward = 1 if barrier.b > 0 else -1
            towards_road, away = barrier.light
            machine(structure, barrier.x, barrier.b, barrier.side, barrier.ground)
            light(structure, barrier.x + barrier.side * towards_road, barrier.b + outward * away, outward, barrier.ground)
            arms.append(arm(barrier.name, barrier.x, barrier.b, barrier.reach, barrier.side, level))
        for x, b, ground in crossing.more_lights:
            light(structure, x, b, 1 if b > 0 else -1, ground)
        x, b, width, depth, height = crossing.hut
        around = lambda margin: ((x - width / 2 - margin, x + width / 2 + margin), (b - depth / 2 - margin, b + depth / 2 + margin))
        structure.add("render_grey", box(*around(0), (-1.0, height)))
        structure.add(CONCRETE, box(*around(0.15), (height, height + 0.15)))
        return structure.assembly(*arms)

    return build


def road_middle(crossing, b):
    """Place, height and half width along the track of the road, at a distance from the track."""
    points = crossing.road
    index = next((i for i in range(1, len(points) - 1) if b <= points[i][1]), len(points) - 1)
    first, second = points[index - 1], points[index]
    share = (b - first[1]) / (second[1] - first[1])
    x, height = (first[axis] + (second[axis] - first[axis]) * share for axis in (0, 2))
    skew = (points[-1][0] - points[0][0]) / (points[-1][1] - points[0][1])
    return x, height, crossing.half_road * math.hypot(1, skew)


def rail_plane(crossing, track, b):
    """The panels of a track lean with its rails."""
    return crossing.cant * (0.5 - (b - track) / SPACE_BETWEEN_RAILS)


def patch(structure, material, crossing, ends, tops, depth, sides=(-1, 1), margin=0.0, plain=False):
    """Slab between two parallels of the track, across the road or between two shares of its half width."""
    corners = []
    for b, top, order in zip(ends, tops, (1, -1)):
        x, _, half = road_middle(crossing, b)
        corners += [(x + side * half + math.copysign(margin, side), b, top) for side in sides[::order]]
    structure.add(material, swept(corners, (0, 0, -depth)), plain=plain)


def surface(structure, crossing):
    tracks = (0.0, crossing.second_track)
    near, far = tracks[0] - 1.95, tracks[1] + 1.95
    lean = lambda track, b: rail_plane(crossing, track, b) - 0.004
    edges = [(near, road_middle(crossing, near)[1] - 0.004)]
    for track in tracks:
        edges += [(track + b, lean(track, track + b)) for b in (-0.83, -0.655, 0.655, 0.83)]
    edges.append((far, road_middle(crossing, far)[1] - 0.004))
    for first, second in zip(edges[::2], edges[1::2]):
        ends, tops = zip(first, second)
        patch(structure, "crossing_panel", crossing, ends, tops, 0.156, margin=0.25)
        if crossing.has_yellow_lines and structure.level < 2:
            for side in (-1, 1):
                patch(structure, "marking_yellow", crossing, ends, [top + 0.004 for top in tops], 0.004, sorted((side * 0.88, side * 0.92)), plain=True)
    for outward, start in ((-1, near), (1, far)):
        beyond = sorted((point[1] for point in crossing.road if (point[1] - start) * outward > 0.05), key=abs)
        stops = [start, *beyond]
        for first, second in zip(stops, stops[1:]):
            ends = sorted((first, second))
            tops = [road_middle(crossing, b)[1] for b in ends]
            patch(structure, ROAD, crossing, ends, tops, 0.95, plain=True)
        kerbs(structure, crossing, start + outward * 0.8, stops, outward)


def kerbs(structure, crossing, start, stops, outward):
    if structure.level == 2:
        return
    end = stops[-1] if crossing.kerb is None else start + outward * crossing.kerb
    inner = [b for b in stops if (b - start) * outward > 0.05 and (end - b) * outward > 0.05]
    line = [start, *inner, end]
    for first, second in zip(line, line[1:]):
        ends = sorted((first, second))
        tops = [road_middle(crossing, b)[1] + 0.1 for b in ends]
        for side in (-1, 1):
            width = 0.09 / crossing.half_road
            patch(structure, "crossing_kerb", crossing, ends, tops, 1.05, sorted((side * (1 - width), side * (1 + width))))


def machine(structure, x, b, side, ground):
    """Grey cabinet with a rounded lid."""
    structure.add(CONCRETE, box((x - 0.45, x + 0.4), (b - 0.4, b + 0.4), (-1.0, ground + 0.08)))
    structure.add("barrier_grey", box((x - 0.24, x + 0.24), (b - 0.2, b + 0.2), (ground + 0.08, 0.78)))
    lid = [(b - 0.27, 0.78), (b + 0.27, 0.78), (b + 0.27, 1.08), (b + 0.15, 1.18), (b - 0.15, 1.18), (b - 0.27, 1.08)]
    structure.add("barrier_grey", prism("x", lid, (x - 0.36, x + 0.36)))


def light(structure, x, b, facing, ground):
    """Red light in a black disc, seen from the road, over its bell and its plate."""
    sides = (16, 8, 6)[structure.level]
    structure.add("barrier_grey", round_bar((x, b, -1.0), (x, b, 2.35), 0.055, (8, 6, 4)[structure.level]))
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


MODELS = {name: level_crossing(crossing, name) for name, crossing in CROSSINGS.items()}
