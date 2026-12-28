"""Road bridges over the line between Vic-Mireval and Sète. Sources and measurements: REFERENCES.md.

Roads follow the heights of the LiDAR surface model and end on the banks of the terrain. Offsets across a deck are
those of `deck_shapes.Way`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from deck_shapes import (  # noqa: E402
    CONCRETE, DARK, MARKING, ROAD, Way, bar_railing, box, column_pier, crossing_range, flat_post, paved_slope, rail_barrier,
    ribbon, round_bar, screen, spread, strip, swept, wall_pier,
)  # fmt: skip

from structure_shapes import Structure  # noqa: E402

BROWN, BEIGE, BLUE, RUST = "bridge_railing_brown", "bridge_railing_beige", "bridge_railing_blue", "bridge_rust"
GALVANISED, BOARDWALK, TIMBER = "galvanised_steel", "bridge_boardwalk", "timber"


def markings(structure, way, lines, start, end):
    if structure.level == 0:
        for offset in lines:
            structure.add(MARKING, strip(way, (offset - 0.07, offset + 0.07), (0.002, 0.012), start, end), plain=True)


def beam_deck(structure, way, edges, kerbs, stations, soffit, beam_count, kerb=0.15):
    """Slab on precast beams, one set per span between the `stations` of the supports."""
    left, right = edges
    start, end = stations[0], stations[-1]
    if structure.level == 2:
        structure.add(CONCRETE, strip(way, edges, (-soffit, kerb), start, end))
        structure.add(ROAD, strip(way, kerbs, (0, kerb + 0.02), start, end))
        return
    structure.add(CONCRETE, strip(way, edges, (-0.34, -0.06), start, end))
    structure.add(ROAD, strip(way, (left + 0.02, right - 0.02), (-0.06, 0), start, end), plain=True)
    for edge, inner in zip(edges, kerbs):
        structure.add(CONCRETE, strip(way, sorted((edge, inner)), (-0.05, kerb), start, end))
    half = 0.24
    for index in range(beam_count):
        middle = left + 0.35 + half + (right - left - 0.7 - 2 * half) * index / (beam_count - 1)
        is_outer = index in (0, beam_count - 1)
        section = [(middle - half, -soffit), (middle + half, -soffit), (middle + half, -soffit + 0.16), (middle + 0.09, -soffit + 0.28), (middle + 0.09, -0.34),
                   (middle - 0.09, -0.34), (middle - 0.09, -soffit + 0.28), (middle - half, -soffit + 0.16)]  # fmt: skip
        for first, last in zip(stations, stations[1:]):
            shape = section if structure.level == 0 and not is_outer else [(middle - half, -soffit), (middle + half, -soffit), (middle + half, -0.34), (middle - half, -0.34)]
            structure.add(CONCRETE if is_outer else DARK, ribbon(way, shape, first + 0.04, last - 0.04), plain=True)


def abutments(structure, way, edges, soffit, depth=1.6, reach=2.5):
    """Bearing walls under both ends of a deck, and the cheeks that hold the road behind them."""
    for near, far in ((0.0, 1.0), (way.length, way.length - 1.0)):
        structure.add(CONCRETE, strip(way, (edges[0] + 0.1, edges[1] - 0.1), (-soffit - depth, -soffit), *sorted((near, far))))
        for edge, inward in zip(edges, (0.35, -0.35)):
            beyond = sorted((near, near + (reach if near == 0 else -reach)))
            structure.add(CONCRETE, strip(way, sorted((edge + inward * 0.02, edge + inward)), (-soffit - depth, -0.34), *beyond))


def d114(level):
    """Precast beams on cap beams, a cycle path on its north side and another one below it, beside the track."""
    structure = Structure("d114_road_bridge", level)
    way = Way([(1.62, 21.0, 6.47), (1.65, 14.9, 6.58), (1.8, 5.9, 6.69), (1.85, -0.1, 6.73), (1.9, -6.1, 6.69), (2.0, -12.1, 6.6), (2.0, -17.6, 6.53)], level=level)
    edges, soffit = (-6.1, 4.6), 0.88
    piers = (8.3, -4.5)
    stations = [0.0, *(way.station_at(b) for b in piers), way.length]
    beam_deck(structure, way, edges, (-5.9, 3.9), stations, soffit, 8)
    markings(structure, way, (-2.9, 0.0, 3.2), 0, way.length)
    abutments(structure, way, edges, soffit)
    for b in piers:
        column_pier(structure, way, edges, b, soffit, -1.8)
    paved_slope(structure, (-3.9, 6.2), (-7.9, 1.6), (-15.2, 6.0))
    paved_slope(structure, (-3.9, 6.2), (11.0, 1.8), (19.0, 6.0))

    # Cycle path on boards, between two fences with a wooden handrail.
    structure.add(BOARDWALK, strip(way, (-5.75, -3.35), (0.02, 0.13), 0, way.length), plain=True)
    for offset in (-5.75, -3.3):
        mesh_fence(structure, way, offset, 0, way.length, 0.13)
    bar_railing(structure, way, RUST, -6.0, 0, way.length, 0.15, 0.95)
    bar_railing(structure, way, BROWN, 4.4, 0, way.length, 0.15, 0.95)

    # Horizontal guards over the wires, on brackets.
    for edge, side in ((edges[0], -1), (edges[1], 1)):
        first, last = way.station_at(8.9, edge), way.station_at(-2.2, edge)
        inner, outer = sorted((edge + side * 0.15, edge + side * 1.95))
        structure.add("steel_mesh", strip(way, (inner, outer), (-0.42, -0.4), first, last), plain=True)
        for rail in (edge + side * 0.15, edge + side * 1.95) if level < 2 else ():
            structure.add(GALVANISED, strip(way, (rail - 0.04, rail + 0.04), (-0.48, -0.38), first, last), plain=True)
        for station in spread(first, last, 1.6) if level == 0 else ():
            structure.add(GALVANISED, round_bar(way.place(station, edge, -0.45), way.place(station, edge + side * 1.95, -0.45), 0.035, 4), plain=True)
            structure.add(GALVANISED, round_bar(way.place(station, edge, -0.8), way.place(station, edge + side * 1.2, -0.45), 0.03, 4), plain=True)
    lower_cycle_path(structure)
    return structure.assembly()


def mesh_fence(structure, way, offset, start, end, foot):
    structure.add(TIMBER, strip(way, (offset - 0.06, offset + 0.06), (foot + 1.16, foot + 1.21), start, end), plain=True)
    structure.add("steel_mesh", strip(way, (offset - 0.006, offset + 0.006), (foot + 0.06, foot + 1.0), start, end), plain=True)
    if structure.level < 2:
        structure.add(GALVANISED, strip(way, (offset - 0.02, offset + 0.02), (foot + 0.98, foot + 1.02), start, end), plain=True)
        for station in spread(start, end, (1.8, 4.0)[structure.level]):
            structure.add(GALVANISED, flat_post(way, station, offset, foot, foot + 1.16, 0.05, 0.05), plain=True)


def lower_cycle_path(structure):
    """Boardwalk that goes under the side span, between a rusty steel wall and the bank."""
    way = Way([(29.5, -44.5, -1.2), (21.6, -16.5, 1.4), (12.0, -7.3, 2.2), (-8.6, -7.3, 2.2), (-14.8, -13.6, 2.4), (-14.4, -47.0, 4.0), (-7.4, -51.2, 4.9)], level=structure.level)
    half = 1.7
    structure.add(BOARDWALK, strip(way, (-half, half), (-0.12, 0), 0, way.length), plain=True)
    structure.add(GALVANISED, strip(way, (-half + 0.1, half - 0.1), (-0.4, -0.12), 0, way.length), plain=True)
    # On the side of the track, the wall replaces the fence under the bridge.
    corners = way.stations[2], way.stations[3]
    wall_start, wall_end = corners[0] + 2.0, corners[1] - 3.0
    mesh_fence(structure, way, half - 0.05, 0, way.length, 0)
    mesh_fence(structure, way, -half + 0.05, 0, wall_start, 0)
    mesh_fence(structure, way, -half + 0.05, wall_end, way.length, 0)
    structure.add(RUST, strip(way, (-half - 0.02, -half + 0.03), (-0.1, 2.25), wall_start, wall_end), plain=True)
    if structure.level < 2:
        for rise in (0.0, 1.2, 2.2) if structure.level == 0 else (2.2,):
            structure.add(GALVANISED, strip(way, (-half - 0.05, -half + 0.05), (rise, rise + 0.08), wall_start, wall_end), plain=True)
        for station in spread(wall_start, wall_end, 1.5) if structure.level == 0 else ():
            structure.add(GALVANISED, flat_post(way, station, -half, 0, 2.28, 0.06, 0.1), plain=True)
    for station in spread(2.0, way.length - 5.0, 5.0 if structure.level == 0 else 10.0):
        height = way.place(station)[2]
        for offset in (-1.2, 1.2) if structure.level < 2 else (0,):
            structure.add(GALVANISED, flat_post(way, station, offset, -height - 2.4, -0.4, 0.14, 0.14), plain=True)


def d114e3(level):
    """Skewed bridge. No photo of it was found: the deck and the piers follow those of the D114."""
    structure = Structure("d114e3_road_bridge", level)
    way = Way([(-15.8, -20.6, 6.52), (-9.2, -12.2, 6.74), (-1.9, -2.8, 6.82), (3.6, 4.4, 6.83), (9.1, 11.5, 6.78), (14.6, 18.6, 6.71), (21.0, 26.8, 6.45)], level=level)
    edges, soffit = (-5.05, 5.15), 0.9
    piers = (-5.0, 8.7)
    stations = [0.0, *(way.station_at(b) for b in piers), way.length]
    beam_deck(structure, way, edges, (-3.6, 3.6), stations, soffit, 8, kerb=0.17)
    markings(structure, way, (-3.1, 0.0, 3.1), 0, way.length)
    abutments(structure, way, edges, soffit)
    for b in piers:
        column_pier(structure, way, edges, b, soffit, -1.8)
    for offset in (-4.85, 4.95):
        bar_railing(structure, way, BROWN, offset, 0, way.length, 0.17, 0.95)
        ends = sorted((way.station_at(-2.5, offset), way.station_at(6.2, offset)))
        screen(structure, way, BROWN, offset + (0.12 if offset > 0 else -0.12), *ends, 0.17, 2.0)
    return structure.assembly()


def d612(level):
    """Skewed bridge over the line and the former main road, with leaning mesh screens above the tracks."""
    structure = Structure("d612_road_bridge", level)
    way = Way([(25.9, -27.7, 7.25), (17.7, -19.0, 7.33), (9.5, -10.2, 7.38), (1.3, -1.4, 7.39), (-4.7, 5.3, 7.39), (-12.4, 14.5, 7.37), (-20.1, 23.7, 7.32), (-24.2, 28.7, 7.25)], -0.012, level=level)
    edges, soffit = (-5.95, 5.35), 1.0
    piers = (-6.8, 9.4)
    stations = [0.0, *(way.station_at(b) for b in piers), way.length]
    beam_deck(structure, way, edges, (-4.4, 4.0), stations, soffit, 8)
    markings(structure, way, (-3.4, -0.2, 0.2, 3.1), 0, way.length)
    abutments(structure, way, edges, soffit)
    for b in piers:
        column_pier(structure, way, edges, b, soffit, -1.8)
    for inner, outer, side in ((-4.75, -5.75, -1), (4.35, 5.15, 1)):
        rail_barrier(structure, way, BEIGE, inner, 0, way.length, 0.15, (0.3, 0.55, 0.82))
        ends = sorted((way.station_at(-6.0, outer), way.station_at(9.5, outer)))
        screen(structure, way, BROWN, outer, *ends, 0.1, 2.2, lean=side * 0.35)
        rail_barrier(structure, way, BROWN, outer, 0, way.length, 0.15, (0.95,), 3.0, 0.03, 0.03)
    return structure.assembly()


def d600(level):
    """Twin bridges: the older one with concrete barriers, the newer one with blue rails and blue screens."""
    structure = Structure("d600_road_bridge", level)
    # Up to 0.28 m higher than measured above the tracks: the real contact wire is lower there than in the game.
    old = Way([(-5.1, -26.8, 5.86), (-7.6, -21.1, 5.95), (-9.6, -15.5, 6.08), (-11.4, -9.7, 6.25), (-13.0, -4.0, 6.35), (-14.3, 2.0, 6.36), (-15.3, 7.9, 6.28), (-16.05, 13.8, 6.09), (-16.6, 19.6, 5.95)], 0.05, level=level)
    edges, soffit = (-3.95, 7.05), 0.5
    piers = (-13.0, -4.6, 8.4)
    slab_deck(structure, old, edges, (-2.95, 5.6), soffit)
    markings(structure, old, (-2.6, 0.9, 4.4), 0, old.length)
    abutments(structure, old, edges, soffit, depth=5.4)
    for b in piers:
        wall_pier(structure, old, edges, b, soffit, -1.8, 0.7)
    for inner, outer in ((-3.05, -3.75), (5.65, 6.85)):
        barrier = [(inner - 0.2, -0.02), (inner + 0.2, -0.02), (inner + 0.1, 0.3), (inner + 0.08, 0.8), (inner - 0.08, 0.8), (inner - 0.1, 0.3)]
        structure.add(CONCRETE, ribbon(old, barrier, 0, old.length))
        bar_railing(structure, old, BEIGE, outer, 0, old.length, 0.12, 1.0)

    new = Way([(22.0, -26.2, 7.05), (20.9, -21.8, 7.13), (19.2, -16.0, 7.2), (17.6, -10.3, 7.25), (15.9, -4.5, 7.26), (14.1, 1.2, 7.24), (12.4, 7.0, 7.21), (10.7, 12.7, 7.11), (8.9, 18.5, 7.02), (7.1, 24.4, 6.88)], 0.024, level=level)
    edges, soffit = (-6.6, 6.1), 0.95
    slab_deck(structure, new, edges, (-5.3, 4.8), soffit)
    markings(structure, new, (-4.5, -0.4, 3.7), 0, new.length)
    abutments(structure, new, edges, soffit, depth=2.2)
    for b in (-10.2, 9.0):
        wall_pier(structure, new, edges, b, soffit, -1.8, 0.8)
    for inner, outer in ((-5.7, -6.4), (5.2, 5.9)):
        rail_barrier(structure, new, BLUE, inner, 0, new.length, 0.12, (0.3, 0.55, 0.85))
        ends = sorted((new.station_at(-7.0, outer), new.station_at(9.5, outer)))
        structure.add(BLUE, strip(new, (outer - 0.03, outer + 0.03), (0.12, 0.95), *ends), plain=True)
        screen(structure, new, BLUE, outer, *ends, 0.95, 1.35)
    return structure.assembly()


def slab_deck(structure, way, edges, kerbs, soffit, kerb=0.12):
    """Concrete slab with thinner edges."""
    left, right = edges
    section = [(left, -0.08), (left, -0.4), (left + 1.4, -soffit), (right - 1.4, -soffit), (right, -0.4), (right, -0.08)]
    structure.add(CONCRETE, ribbon(way, section[::-1], 0, way.length))
    structure.add(ROAD, strip(way, (left + 0.02, right - 0.02), (-0.08, 0), 0, way.length), plain=True)
    for edge, inner in zip(edges, kerbs):
        structure.add(CONCRETE, strip(way, sorted((edge, inner)), (-0.07, kerb), 0, way.length))


def d2(level):
    """Curved viaduct at the end of the platforms of Sète: slab on tapered walls, then a ramp between masonry walls."""
    structure = Structure("d2_road_bridge", level)
    way = Way([(-8.3, -40.2, 6.31), (-6.0, -35.4, 6.41), (-4.5, -31.7, 6.46), (-3.1, -28.0, 6.49), (-1.8, -24.2, 6.53), (-0.7, -20.3, 6.56), (0.4, -16.5, 6.59), (1.2, -12.6, 6.62), (2.0, -8.6, 6.64),
               (2.5, -4.7, 6.65), (3.0, -0.7, 6.66), (3.4, 3.3, 6.67), (3.9, 7.2, 6.65), (4.15, 13.0, 6.61)], -0.038, level=level)  # fmt: skip
    edges, soffit = (-5.9, 7.6), 0.75
    left, right = edges
    section = [(left, 0), (left, -0.38), (left + 0.9, -0.5), (left + 2.2, -soffit), (right - 2.2, -soffit), (right - 0.9, -0.5), (right, -0.38), (right, 0)]
    structure.add(CONCRETE, ribbon(way, section[::-1], 0, way.length))
    structure.add(ROAD, strip(way, (left + 1.4, right - 1.4), (-0.05, 0.02), 0, way.length), plain=True)
    markings(structure, way, (-3.8, -0.4, 3.0, 5.3), 0, way.length)
    kerb_and_railing(structure, way, edges, 0, way.length)
    for b, thickness in ((-20.6, 1.1), (-4.7, 1.0)):
        wall_pier(structure, way, edges, b, soffit, -1.5, thickness, taper=1.1)
        if level < 2:
            low, high, road = crossing_range(way, edges, b)
            structure.add(CONCRETE, box((low + 0.4, high - 0.4), (b - 0.75, b + 0.75), (road - soffit - 0.35, road - soffit)))
    for start, end in ((0.0, 0.9), (way.length - 0.9, way.length)):
        structure.add(CONCRETE, strip(way, (left + 0.15, right - 0.15), (-8.4, -soffit), start, end))
    protective_screens(structure, way, edges)
    lamp_posts(structure, way, (12.0, 38.0))
    ramp(structure, (-6.8, 7.7))
    return structure.assembly()


def kerb_and_railing(structure, way, edges, start, end):
    left, right = edges
    for edge, side in ((left, 1), (right, -1)):
        if structure.level == 2:
            structure.add(CONCRETE, strip(way, sorted((edge, edge + side * 1.4)), (-0.02, 0.2), start, end))
            continue
        structure.add(CONCRETE, strip(way, sorted((edge, edge + side * 0.38)), (-0.02, 0.2), start, end))
        structure.add(CONCRETE, strip(way, sorted((edge + side * 1.05, edge + side * 1.4)), (-0.02, 0.32), start, end))
        structure.add(CONCRETE, strip(way, sorted((edge + side * 0.38, edge + side * 1.05)), (-0.02, 0.1), start, end))
        bar_railing(structure, way, BROWN, edge + side * 0.2, start, end, 0.2, 0.95, 2.4, 0.2)


def protective_screens(structure, way, edges):
    for edge, side in ((edges[0], 1), (edges[1], -1)):
        offset = edge + side * 0.32
        start, end = sorted((way.station_at(-4.5, offset), way.station_at(9.0, offset)))
        screen(structure, way, GALVANISED, offset, start, end, 0.25, 2.1, post_spacing=2.4)


def lamp_posts(structure, way, stations):
    if structure.level == 2:
        return
    for station in stations:
        foot, top = way.place(station, 6.85, 0.1), way.place(station, 6.85, 8.6)
        structure.add("furniture_grey", round_bar(foot, top, 0.08, (8, 4)[structure.level]))
        structure.add("furniture_grey", round_bar(top, way.place(station, 5.4, 8.8), 0.045, 4))
        structure.add("furniture_dark", box(*[sorted((value - reach, value + reach)) for value, reach in zip(way.place(station, 5.2, 8.8), (0.18, 0.4, 0.06))]))


def ramp(structure, edges):
    """South of the bridge, the road goes down between two walls with projecting stones."""
    way = Way([(4.15, 12.9, 6.61), (4.3, 23.2, 6.59), (4.4, 35.2, 6.51), (4.4, 47.2, 6.43), (4.4, 59.2, 6.31), (4.3, 68.0, 6.2)], -0.038, structure.level)
    left, right = edges
    for edge, side in ((left, 1), (right, -1)):
        structure.add("weathered_stone", strip(way, sorted((edge + side * 0.08, edge + side * 0.6)), (-9.0, -0.02), 0, way.length))
        structure.add(CONCRETE, strip(way, sorted((edge - side * 0.05, edge + side * 0.65)), (-0.3, 0), 0, way.length))
    kerb_and_railing(structure, way, edges, 0, way.length)
    if structure.level == 0:
        for station in spread(1.0, way.length - 1.0, 1.7):
            for row in range(5):
                shift = 0.85 * (row % 2)
                for offset in (left, right):
                    x, b, height = way.place(min(station + shift, way.length), offset, -1.1 - row * 1.15)
                    structure.add("weathered_stone", box((x - 0.12, x + 0.12), (b - 0.22, b + 0.22), (height - 0.14, height + 0.14)))


MODELS = {"d114_road_bridge": d114, "d114e3_road_bridge": d114e3, "d612_road_bridge": d612, "d600_road_bridge": d600, "d2_road_bridge": d2}
