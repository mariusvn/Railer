"""Bridges over the line between Nîmes and Avignon. Sources and measurements: REFERENCES.md.

`x` along the track towards Sète, `b` across it, positive to the right, `h` above the top of the rail. `b` 0 is midway
between the two tracks, or on the track where there is only one.

A deck is a list of stations (t, left point, right point, height). Offsets across it are in metres from the left edge,
or from the right one when negative.
"""

import math
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "road_bridges")]
from structure_document import publish  # noqa: E402
from deck_shapes import CONCRETE, DARK, MARKING, ROAD  # noqa: E402

from structure_shapes import APPEARANCES, Solid, Structure, beam, box, loft, prism, round_bar  # noqa: E402

APPEARANCES.update({
    "bridge_railing_grey": ("#A3A8A6", 0.2, 0.55),
    "bridge_railing_green": ("#7FA596", 0.05, 0.6),
    "bridge_truss_paint": ("#B9B7A8", 0.05, 0.6),
    "bridge_pavement": ("#A89F92", 0.0, 0.92),
    "deck_paving": ("#C2BAAB", 0.0, 0.9),
    "high_speed_ballast": ("#8E877C", 0.0, 0.95),
    "bare_steel": ("#77787A", 0.6, 0.45),
    "weathered_stone": ("#9A8F7C", 0.0, 0.95),
})  # fmt: skip
GREY, GREEN, TRUSS, STEEL = "bridge_railing_grey", "bridge_railing_green", "bridge_truss_paint", "galvanised_steel"
PAVEMENT, BALLAST, RAIL, STONE = "bridge_pavement", "high_speed_ballast", "bare_steel", "weathered_stone"
# The contact wire of the game is 5.5 m above the rail.
ROAD_CLEARANCE, RAIL_CLEARANCE = 5.72, 5.6


@dataclass
class Deck:
    stations: list
    depth: float = 0.9
    # (t, kind): rows parallel to the track.
    piers: tuple = ()
    # From each edge to the carriageway, and offsets of the painted lines.
    pavements: tuple = (1.2, 1.2)
    lines: tuple = ()
    railing: str = "rails"
    colour: str = GREY
    # Between which `t` mesh screens stand above the tracks.
    screens: tuple = ()
    screen_height: float = 2.3
    surface: str = ROAD
    # Offsets of the axis of each track, for a railway deck.
    rails: tuple = ()
    abutment: str = CONCRETE
    has_abutments: bool = True

    @property
    def ends(self):
        return self.stations[0][0], self.stations[-1][0]

    def section(self, t):
        for first, second in zip(self.stations, self.stations[1:]):
            if t <= second[0] + 1e-9:
                break
        share = (t - first[0]) / (second[0] - first[0])
        mix = lambda a, b: a + (b - a) * share
        left, right = (tuple(mix(a, b) for a, b in zip(first[side], second[side])) for side in (1, 2))
        return left, right, mix(first[3], second[3])

    def at(self, t, offset, rise=0.0):
        left, right, top = self.section(t)
        # Square width of the deck: the edges run at an angle to the row of the station.
        width = self.width(t)
        share = offset / width if math.copysign(1, offset) > 0 else 1 + offset / width
        return left[0] + (right[0] - left[0]) * share, left[1] + (right[1] - left[1]) * share, top + rise

    def width(self, t):
        left, right, _ = self.section(t)
        low, high = max(t - 0.5, self.ends[0]), min(t + 0.5, self.ends[1])
        a, b = self.section(low)[0], self.section(high)[0]
        run = math.dist(a, b)
        along = (b[0] - a[0]) / run, (b[1] - a[1]) / run
        return abs((right[0] - left[0]) * along[1] - (right[1] - left[1]) * along[0])

    def places(self, start, end):
        return [start, *(station[0] for station in self.stations if start + 0.2 < station[0] < end - 0.2), end]

    def length(self, start, end):
        points = [self.at(t, 0.0) for t in self.places(start, end)]
        return sum(math.dist(a, b) for a, b in zip(points, points[1:]))


def straight(left, right, ends, top):
    """Deck with straight edges x = a + slope * b. `top` is (height, slope) or a list of (b, height)."""
    heights = top if isinstance(top, list) else [(b, top[0] + top[1] * b) for b in ends]
    return [(b, (left[0] + left[1] * b, b), (right[0] + right[1] * b, b), height) for b, height in heights]


def strip(deck, offsets, rises, start=None, end=None):
    start, end = deck.ends[0] if start is None else start, deck.ends[1] if end is None else end
    first, last = offsets
    ring = lambda t: [deck.at(t, first, rises[0]), deck.at(t, last, rises[0]), deck.at(t, last, rises[1]), deck.at(t, first, rises[1])]
    rings = [ring(t) for t in deck.places(start, end)]
    return loft(rings) if len(rings) == 2 else skin(rings)


def skin(rings):
    """Loft whose sides are cut in triangles: on a curved deck they are slightly twisted, and the kernel refuses them."""
    solid = loft(rings)
    first, last, *sides = solid.faces
    cut = [[[a, *pair]] for (loop,) in sides for a, pair in ((loop[0], loop[1:3]), (loop[0], loop[2:4]))]
    return Solid([first, last, *cut], solid.crease)


def spread(start, end, spacing):
    count = max(1, round((end - start) / spacing))
    return [start + (end - start) * index / count for index in range(count + 1)]


def along(deck, start, end, spacing):
    """Places every `spacing` metres measured along the edge."""
    stretch = deck.length(start, end) / (end - start)
    return spread(start, end, spacing / stretch)


def post(deck, t, offset, low, high, half):
    x, b, top = deck.at(t, offset)
    return box((x - half, x + half), (b - half, b + half), (top + low, top + high))


def guard(structure, deck, side):
    """Railing or parapet along one edge, and the screens above the tracks."""
    level, sign, (start, end) = structure.level, 1 if side == 0 else -1, deck.ends
    band = lambda offset, reach: sorted((sign * (offset - reach), sign * (offset + reach)))
    line = lambda offset, reach, rises, *span: strip(deck, band(offset, reach), rises, *span)
    kind, colour = deck.railing, deck.colour
    if kind in ("wall", "barrier"):
        reach, height = (0.13, 1.0) if kind == "wall" else (0.2, 0.9)
        structure.add(CONCRETE, line(reach + 0.02, reach, (0.02, height)))
        if kind == "barrier" and level < 2:
            structure.add(STEEL, line(0.2, 0.04, (1.15, 1.23)), plain=True)
    elif kind == "rails":
        for rise in (0.42, 0.72, 1.02) if level < 2 else (0.9,):
            structure.add(colour, line(0.25, 0.05, (rise, rise + 0.12)), plain=True)
    else:
        heavy = kind == "balusters"
        structure.add(colour, line(0.2, 0.07 if heavy else 0.03, (1.02, 1.12)), plain=True)
        structure.add(colour, line(0.2, 0.07 if heavy else 0.03, (0.2, 0.28)) if level < 2 else line(0.2, 0.01, (0.14, 1.02)), plain=True)
    if level < 2 and kind != "wall":
        for t in along(deck, start + 0.1, end - 0.1, 2.0 if level == 0 else 5.0):
            structure.add(STEEL if kind == "barrier" else colour, post(deck, t, sign * 0.2, 0.1, 1.12, 0.05), plain=True)
        for t in along(deck, start + 0.1, end - 0.1, 0.26 if kind == "balusters" else 0.3) if level == 0 and kind in ("bars", "balusters") else ():
            x, b, top = deck.at(t, sign * 0.2)
            structure.add(colour, round_bar((x, b, top + 0.26), (x, b, top + 1.04), 0.04 if kind == "balusters" else 0.012, 4 if kind == "balusters" else 3), plain=True)
    if deck.screens:
        low, high = max(deck.screens[0], start), min(deck.screens[1], end)
        structure.add("steel_mesh", line(0.06, 0.01, (0.15, deck.screen_height), low, high), plain=True)
        for t in along(deck, low, high, 2.0 if level == 0 else 5.0) if level < 2 else ():
            structure.add(STEEL if colour == CONCRETE else colour, post(deck, t, sign * 0.06, 0.0, deck.screen_height + 0.05, 0.035), plain=True)


def pier_row(structure, deck, t, kind, soffit):
    level = structure.level
    left, right, top = deck.section(t)
    top += soffit
    low, high = left[0] + 0.7, right[0] - 0.7
    b = left[1]
    if kind == "wall":
        structure.add(deck.abutment, box((low, high), (b - 0.45, b + 0.45), (-1.8, top)))
        return
    structure.add(CONCRETE, box((low, high), (b - 0.5, b + 0.5), (top - 0.75, top)))
    count = max(2, round((high - low) / 4.8))
    for index in range(count):
        x = low + 0.6 + (high - low - 1.2) * index / (count - 1)
        structure.add(CONCRETE, round_bar((x, b, -2.2), (x, b, top - 0.75), 0.42, (14, 8, 4)[level]), smooth=level == 0)


def lay_deck(structure, deck):
    level, (start, end) = structure.level, deck.ends
    base = -0.6 if deck.rails else 0.0
    crossed = [t for t in spread(start, end, 1.0) if abs(deck.section(t)[0][1]) < 4 or abs(deck.section(t)[1][1]) < 4]
    lowest = min((deck.section(t)[2] for t in crossed), default=9.0)
    depth = max(0.2, min(deck.depth, lowest + base - (RAIL_CLEARANCE if deck.rails else ROAD_CLEARANCE)))
    width = min(deck.width(t) for t in deck.places(start, end))
    slab = min(0.35, depth)
    structure.add(CONCRETE, strip(deck, (0.0, -0.0), (base - slab, base - 0.05)))
    if depth > 0.45:
        beams = max(2, round(width / 2.0)) if level == 0 else 1
        for index in range(beams):
            share, inset = width / beams, 0.45 if beams > 1 else 0.6
            structure.add(DARK, strip(deck, (index * share + inset, (index + 1) * share - inset), (base - depth, base - slab)), plain=True)
    if deck.rails:
        structure.add(BALLAST, strip(deck, (0.75, -0.75), (base - 0.05, -0.17)), plain=True)
        for side in ((0.0, 0.3), (-0.3, -0.0)):
            structure.add(CONCRETE, strip(deck, side, (base - 0.05, 0.05)))
        for axis in deck.rails if level < 2 else ():
            for rail in (axis - 0.75, axis + 0.75):
                structure.add(RAIL, strip(deck, (rail - 0.035, rail + 0.035), (-0.17, 0.0)), plain=True)
    else:
        left, right = deck.pavements
        structure.add(deck.surface, strip(deck, (left, -right), (-0.05, 0.0)), plain=True)
        for offsets in ((0.0, left), (-right, -0.0)):
            structure.add(PAVEMENT, strip(deck, offsets, (-0.05, 0.12)))
        for offset in deck.lines if level == 0 else ():
            structure.add(MARKING, strip(deck, (offset - 0.07, offset + 0.07), (0.0, 0.012)), plain=True)
    for side in (0, 1):
        guard(structure, deck, side)
    for t, kind in deck.piers:
        pier_row(structure, deck, t, kind, base - depth)
    for t, inwards in zip(deck.ends, (1, -1)) if deck.has_abutments else ():
        rings = []
        for place in sorted((t, t + inwards * 0.8)):
            first, last = deck.at(place, 0.1, base - depth), deck.at(place, -0.1, base - depth)
            rings.append([(*first[:2], -1.5), (*last[:2], -1.5), last, first])
        structure.add(deck.abutment, skin(rings))
    return depth


def plain_bridge(deck):
    def build(name):
        def make(level):
            structure = Structure(name, level)
            lay_deck(structure, deck)
            return structure

        return make

    return build


def curved(points):
    """Stations of a railway deck from (b, left, right, height)."""
    return [(b, (left, b), (right, b), height) for b, left, right, height in points]


COLUMNS = "columns"
DECKS = {
    "mas_du_sorbier_road_bridge": Deck(straight((-4.9, -0.043), (1.5, -0.043), (-97, 16.8), [(-97, 4.95), (-80, 5.5), (-60, 5.99), (-40, 6.22), (-20, 6.32), (-6, 6.33), (4, 6.22), (16.8, 5.7)]), 0.5, ((-78, COLUMNS), (-60, COLUMNS), (-42, COLUMNS), (-24, COLUMNS), (-8.5, "wall")), (0.35, 0.35), (), "bars", GREY, (-52, 8), 2.0, abutment=STONE),
    "kp_20_82_road_bridge": Deck(straight((-6.4, -0.033), (5.9, -0.028), (-15.8, 15.5), (6.76, 0.002)), 0.95, ((-6.8, COLUMNS), (6.8, COLUMNS)), (1.9, 1.9), (2.1, 6.1, 10.2), "rails", GREY, (-4, 4)),
    "kp_17_68_road_bridge": Deck(straight((-10.2, -1.42), (9.9, -1.40), (-14.2, 13.5), (6.79, 0.002)), 0.95, ((-6.4, COLUMNS), (6.4, COLUMNS)), (1.3, 1.3), (1.6, 4.9, 8.3), "rails", GREY, (-4, 4)),
    "kp_17_64_road_bridge": Deck(straight((-8.7, -0.93), (8.8, -0.95), (-10.8, 10.4), [(-10.8, 6.58), (-2, 6.85), (2, 6.85), (10.4, 6.6)]), 0.95, ((-6.4, COLUMNS), (6.4, COLUMNS)), (1.5, 1.5), (1.8, 5.6, 9.4), "rails", GREY, (-4, 4)),
    "bellegarde_road_bridge": Deck(straight((-5.75, -0.039), (4.95, -0.029), (-20.0, 17.8), (6.43, 0.001)), 0.7, ((-9.5, COLUMNS), (7.6, COLUMNS)), (1.5, 1.5), (1.75, 5.35, 8.95), "rails", CONCRETE, (-8.5, 5.5)),
    "pont_du_gard_access_road_bridge": Deck(straight((-7.95, 0.0), (6.75, 0.0), (-18.5, 19.2), [(-18.5, 7.55), (-8, 7.93), (4, 8.0), (19.2, 7.52)]), 1.2, ((-7.5, COLUMNS), (7.5, COLUMNS)), (3.9, 3.9), (4.1, 7.35, 10.6), "bars", GREY, (-5, 5)),
    "kp_9_99_road_bridge": Deck(straight((-1.3, 0.05), (2.75, 0.05), (-6.4, 7.0), (5.95, 0.001)), 0.5, (), (0.3, 0.3), (), "bars", GREY, (-4.2, 4.4), 2.0, abutment=STONE),
    "kp_5_62_road_bridge": Deck(straight((-2.15, 0.022), (1.49, 0.056), (-5.0, 5.0), (6.43, 0.041)), 0.55, (), (0.3, 0.3), (), "wall", CONCRETE),
    "kp_4_23_road_bridge": Deck(straight((-5.96, -0.024), (6.62, 0.031), (-5.3, 5.2), (8.24, 0.038)), 0.9, (), (0.35, 0.35), (), "wall", CONCRETE, surface="bridge_paved_slope"),
    "kp_758_55_road_bridge": Deck(straight((-2.7, 0.0), (2.6, 0.0), (-5.6, 6.2), (6.01, 0.0)), 0.5, (), (0.35, 0.35), (), "bars", GREY, (-4.4, 4.6), 2.0, abutment=STONE),
    "frigolet_road_bridge": Deck(straight((-5.6, 0.21), (4.2, 0.21), (-32.0, 10.5), [(-32, 6.9), (-20, 7.22), (-10, 7.43), (0, 7.55), (10.5, 7.62)]), 0.95, ((-26.0, COLUMNS), (-14.2, COLUMNS), (-5.6, COLUMNS), (6.2, COLUMNS)), (1.0, 1.0), (1.3, 4.75, 8.2), "bars", GREEN, (-4.5, 4.5)),
    "barbentane_road_bridge": Deck(straight((-6.8, 0.17), (6.9, 0.17), (-40.2, 51.2), [(-40.2, 6.5), (-30, 6.85), (-20, 7.1), (-8, 7.28), (4, 7.32), (14, 7.22), (24, 7.02), (34, 6.72), (44, 6.32), (51.2, 5.96)]), 0.95, ((-31.0, COLUMNS), (-20.5, COLUMNS), (-7.0, COLUMNS), (7.2, COLUMNS), (20.5, COLUMNS), (33.0, COLUMNS), (43.0, COLUMNS)), (1.7, 1.7), (2.0, 6.75, 11.5), "rails", GREY, (-14, 11)),
    "villeneuve_rail_bridge_west": Deck(curved([(-116.0, -73.6, -58.2, 6.4), (-102, -61.8, -48.0, 6.5), (-84, -49.5, -35.4, 6.48), (-66, -38.2, -24.6, 6.47), (-48, -27.6, -14.6, 6.4), (-30, -17.8, -5.6, 6.42), (-12, -10.8, 1.0, 6.45), (0, -6.2, 5.7, 6.48), (11.0, -1.8, 10.2, 6.4)]), 1.3, ((-100, "wall"), (-82, "wall"), (-64, "wall"), (-46, "wall"), (-28, "wall"), (-10, "wall")), railing="bars", rails=(3.5, 7.4), abutment=STONE),
    "villeneuve_rail_bridge_east": Deck(curved([(-3.0, -8.9, 5.2, 6.66), (6, -1.4, 13.0, 6.65), (18, 8.6, 22.8, 6.66), (30, 17.4, 31.6, 6.67), (42, 26.0, 40.0, 6.68), (54, 34.4, 47.0, 6.63), (72, 45.6, 57.0, 6.61), (90, 54.8, 66.0, 6.68), (112, 64.4, 75.8, 6.66)]), 1.3, ((12, "wall"), (28, "wall"), (44, "wall"), (60, "wall"), (76, "wall"), (94, "wall")), railing="bars", rails=(3.0, 6.9), abutment=STONE),
}  # fmt: skip


def justice_road_bridge(level):
    """Pont de la Justice: two roads side by side over the line and the yard, with concrete balustrades."""
    structure = Structure("justice_road_bridge", level)
    deck = Deck(straight((-15.79, -0.863), (15.38, -0.8), (-8.5, 55.0), [(-8.5, 6.5), (10, 6.68), (25, 6.78), (40, 6.62), (55, 6.45)]), 0.95, tuple((b, COLUMNS) for b in (-6.4, 7.0, 18.5, 30.0, 41.5)), (1.6, 1.6), (1.9, 5.4, 9.2, 15.9, 19.2, 22.2), "balusters", CONCRETE)
    lay_deck(structure, deck)
    middle = 12.4
    structure.add(PAVEMENT, strip(deck, (middle - 1.6, middle + 1.6), (0.0, 0.14)))
    for reach, rises in ((0.07, (1.02, 1.12)), (0.07, (0.22, 0.3))):
        structure.add(CONCRETE, strip(deck, (middle - reach, middle + reach), rises), plain=True)
    for t in along(deck, -8.3, 54.8, 0.26 if level == 0 else 2.5) if level < 2 else ():
        structure.add(CONCRETE, post(deck, t, middle, 0.12, 1.05, 0.04 if level == 0 else 0.07), plain=True)
    return structure


def a9_nimes_motorway_bridge(level):
    """Motorway A9: two decks, each between two steel trusses in V, with the road at half their height."""
    structure = Structure("a9_nimes_motorway_bridge", level)
    ends = (-123.0, 57.0)
    heights = [(-123, 8.9), (-109, 9.1), (-80, 9.32), (-37, 9.62), (0, 9.67), (35, 9.6), (57, 9.5)]
    slope = -0.164
    # Left and right edges of the two decks at b 0.
    decks = [Deck(straight((left, slope), (right, slope), ends, heights), 1.0, (), (0.9, 0.9), (1.4, 4.9, 8.4, 11.9), "barrier", CONCRETE) for left, right in ((-14.1, -0.2), (1.6, 15.1))]
    rows = (-109.0, -37.0, 35.0)
    for deck in decks:
        lay_deck(structure, deck)
        for t in rows:
            left, right, top = deck.section(t)
            shape = lambda half, low, high: box((left[0] - 0.8 - half, right[0] + 0.8 + half), (t - 0.7, t + 0.7), (low, high))
            structure.add(CONCRETE, shape(0.0, top - 2.6, top - 1.45))
            for x in (left[0] + 1.6, right[0] - 1.6):
                structure.add(CONCRETE, box((x - 0.75, x + 0.75), (t - 0.55, t + 0.55), (-2.0, top - 2.6)))
        for offset in (-0.45, deck.width(0.0) + 0.45):
            truss(structure, deck, offset, rows[0], rows[-1])
        # Cross beams under the road, seen from the train.
        for t in spread(rows[0], rows[-1], 5.8 if level == 0 else 14.4) if level < 2 else ():
            first, last = deck.at(t, 0.0), deck.at(t, -0.0)
            structure.add(TRUSS, box((first[0] - 0.2, last[0] + 0.2), (t - 0.16, t + 0.16), (first[2] - 1.42, first[2] - 1.0)), plain=True)
    return structure


def truss(structure, deck, offset, start, end):
    """Box chords and diagonals in V. The top one is 4.2 m above the road."""
    level, width = structure.level, deck.width(0.0)
    place = lambda t, rise: (deck.at(t, 0.0)[0] + offset * abs((deck.at(t, -0.0)[0] - deck.at(t, 0.0)[0]) / width), t, deck.at(t, 0.0)[2] + rise)
    chord = lambda low, high, half: loft([[(place(t, low)[0] - half, t, place(t, low)[2]), (place(t, low)[0] + half, t, place(t, low)[2]), (place(t, high)[0] + half, t, place(t, high)[2]), (place(t, high)[0] - half, t, place(t, high)[2])] for t in deck.places(start, end)])
    structure.add(TRUSS, chord(3.45, 4.2, 0.27), chord(-1.45, -0.75, 0.27))
    panels = 30
    if level == 2:
        structure.add("steel_mesh", chord(-0.75, 3.45, 0.02), plain=True)
        return
    for index in range(panels):
        low, high = start + (end - start) * index / panels, start + (end - start) * (index + 1) / panels
        rises = (-0.9, 3.6) if index % 2 == 0 else (3.6, -0.9)
        structure.add(TRUSS, beam(place(low, rises[0]), place(high, rises[1]), 0.42, 0.4, (1, 0, 0)), plain=True)
        if index % 2 == 1 and level == 0:
            # Gusset under the top chord, where two diagonals meet.
            x, b, top = place(low, 3.45)
            structure.add(TRUSS, prism("x", [(b - 1.3, top), (b - 0.55, top - 0.85), (b + 0.55, top - 0.85), (b + 1.3, top)], (x - 0.14, x + 0.14)), plain=True)


def gigognan_road_bridge(level):
    """Pont de Gigognan: the ring road over every track of the south of Avignon, with a leaning glazed screen."""
    structure = Structure("gigognan_road_bridge", level)
    edges = [(-51.0, -6.1, 17.4, 9.38), (-36, -7.8, 15.2, 9.2), (-18, -10.4, 12.3, 8.86), (0, -12.8, 10.2, 8.53), (12.0, -14.8, 8.1, 8.22)]
    deck = Deck([(b, (left, b), (right, b), top) for b, left, right, top in edges], 1.2, tuple((b, COLUMNS) for b in (-44.5, -30.0, -17.5, -6.0)), (0.9, 2.6), (1.2, 4.6, 8.0, 12.6, 16.0, 19.4), "barrier", CONCRETE)
    lay_deck(structure, deck)
    middle = 10.3
    structure.add(CONCRETE, strip(deck, (middle - 0.25, middle + 0.25), (0.0, 0.85)))
    # Precast panels on the left side.
    structure.add(CONCRETE, strip(deck, (0.02, 0.18), (0.9, 2.3)), plain=True)
    lean = lambda t, height: deck.at(t, -0.2, height)
    for height in (1.25, 2.1, 2.95) if level == 0 else (1.25, 2.95):
        out = (height - 1.25) * 0.75
        rings = [[(lean(t, height)[0] + out + dx, t, lean(t, height)[2] + dh) for dx, dh in ((-0.04, -0.04), (0.04, -0.04), (0.04, 0.04), (-0.04, 0.04))] for t in deck.places(*deck.ends)]
        structure.add(STEEL, loft(rings), plain=True)
    glass = [[(lean(t, 1.25)[0], t, lean(t, 1.25)[2]), (lean(t, 1.25)[0] + 0.02, t, lean(t, 1.25)[2]), (lean(t, 2.95)[0] + 1.295, t, lean(t, 2.95)[2]), (lean(t, 2.95)[0] + 1.275, t, lean(t, 2.95)[2])] for t in deck.places(*deck.ends)]
    structure.add("steel_mesh", loft(glass), plain=True)
    for t in along(deck, -50.8, 11.8, 2.0 if level == 0 else 5.0) if level < 2 else ():
        x, b, height = lean(t, 0.0)
        structure.add(STEEL, beam((x, b, height + 0.9), (x + 1.55, b, height + 2.95), 0.07, 0.07), plain=True)
    return structure


# Middle of the deck and height of its ballast, every 16 m or so.
YARD_RAMP = [(-172.0, 108.1, 9.1), (-162.3, 95.4, 9.08), (-151.6, 83.5, 9.06), (-140.3, 72.1, 9.06), (-128.4, 61.5, 9.07), (-116.1, 51.2, 9.06), (-103.0, 41.8, 9.04), (-89.5, 33.2, 9.02), (-75.5, 25.5, 9.03), (-61.2, 18.4, 9.0), (-46.4, 12.1, 8.89), (-31.3, 6.6, 8.79), (-16.0, 1.9, 8.65), (-0.4, -1.7, 8.5), (15.3, -4.7, 8.37), (31.1, -7.0, 8.13), (47.1, -8.7, 7.74), (63.0, -10.2, 7.3), (78.9, -11.8, 6.86), (94.8, -13.3, 6.44), (110.8, -15.0, 6.02), (126.7, -16.7, 5.58), (142.5, -19.2, 5.16), (158.3, -22.0, 4.72)]  # fmt: skip


def nimes_yard_flyover(level):
    """Single track on a long curved deck, that leaves for Alès above the yard of Nîmes."""
    structure = Structure("nimes_yard_flyover", level)
    stations, t = [], 0.0
    for index, (x, b, top) in enumerate(YARD_RAMP):
        before, after = YARD_RAMP[max(index - 1, 0)], YARD_RAMP[min(index + 1, len(YARD_RAMP) - 1)]
        run = math.dist(before[:2], after[:2])
        across = (after[1] - before[1]) / run, -(after[0] - before[0]) / run
        t += math.dist(YARD_RAMP[index - 1][:2], (x, b)) if index else 0.0
        stations.append((t, (x - across[0] * 2.95, b - across[1] * 2.95), (x + across[0] * 2.95, b + across[1] * 2.95), top))
    deck = Deck(stations, 1.35, (), railing="wall", rails=(2.95,))
    lay_deck(structure, deck)
    # The place above the main line stands on a portal, the others on single piers.
    crossing = next(station[0] for station, point in zip(stations, YARD_RAMP) if point[0] == -0.4)
    for step in (*range(-7, 0), *range(1, 5)):
        t = crossing + step * 29.0
        if deck.ends[0] + 6 < t < deck.ends[1] - 6:
            winged_pier(structure, deck, t)
    x, _, top = YARD_RAMP[13]
    top -= 1.96
    structure.add(CONCRETE, box((x - 3.0, x - 0.8), (-7.0, 10.2), (top - 1.1, top)))
    for b in (-6.2, 9.4):
        structure.add(CONCRETE, box((x - 2.6, x - 1.2), (b - 0.7, b + 0.7), (-1.5, top - 1.1)))
    return structure


def winged_pier(structure, deck, t):
    """Fluted middle post with a capital, between two curved wings. The wings are along the tracks."""
    left, right, top = deck.section(t)
    x, b = (left[0] + right[0]) / 2, (left[1] + right[1]) / 2
    top -= 1.96
    structure.add(CONCRETE, loft([[(x - half, b - reach, h), (x + half, b - reach, h), (x + half, b + reach, h), (x - half, b + reach, h)] for h, half, reach in ((-1.5, 0.62, 0.7), (top - 1.5, 0.62, 0.7), (top - 0.85, 1.25, 1.1), (top, 1.25, 1.1))]))
    steps = (8, 4, 2)[structure.level]
    for side in (-1, 1):
        curve = [(x + side * (1.9 + 2.9 * math.sin(math.pi / 2 * index / steps)), top - 1.7 - (top - 1.2) * (1 - math.cos(math.pi / 2 * index / steps))) for index in range(steps + 1)]
        outline = [(x + side * 0.6, -1.5), (x + side * 0.6, top - 1.5), *curve, (curve[-1][0], -1.5)]
        structure.add(CONCRETE, prism("b", outline if side < 0 else outline[::-1], (b - 0.5, b + 0.5)))


def saint_gervasy_rail_flyover(level):
    """Connection of the high-speed line: a covered box over both tracks, which the other line crosses at an angle."""
    structure = Structure("saint_gervasy_rail_flyover", level)
    left, right, soffit, top = -8.6, 7.6, 5.95, 7.0
    west, east = lambda b: -27.1 - 0.99 * b, lambda b: 27.1 - 0.94 * b
    corners = [(west(left), left), (east(left), left), (east(right), right), (west(right), right)]
    structure.add(CONCRETE, prism("h", corners, (soffit, top)))
    structure.add("deck_paving", prism("h", [(x + (0.4 if x < 0 else -0.4), b * 0.95) for x, b in corners], (top, top + 0.04)))
    for b, side, ends in ((left, 1, (-44.0, east(left))), (right, -1, (west(right), 44.0))):
        wall = sorted((b, b + side * 0.8))
        structure.add(CONCRETE, box((west(b), east(b)), wall, (-0.9, soffit)))
        # The wall goes on in the open, lower and lower.
        x, tip = (west(b), ends[0]) if b == left else (east(b), ends[1])
        structure.add(CONCRETE, prism("b", [(x, -0.9), (tip, -0.9), (tip, 1.0), (x, top)][:: 1 if tip > x else -1], wall))
        for index in range(1, 14) if level == 0 else ():
            joint = west(b) + (east(b) - west(b)) * index / 14
            face = b + side * 0.8
            structure.add(DARK, box((joint - 0.03, joint + 0.03), sorted((face, face + side * 0.012)), (-0.9, soffit)), plain=True)
    for index in range(round((east(0) - west(0)) / 2.4)) if level == 0 else ():
        x = 1.2 + index * 2.4
        ring = [(west(b) + x + shift, b) for b, shift in ((left + 0.8, 0.0), (left + 0.8, 1.3), (right - 0.8, 1.3), (right - 0.8, 0.0))]
        structure.add(DARK, prism("h", ring, (soffit - 0.2, soffit)), plain=True)
    for edge in (west, east):
        # Kerb and railing above both mouths.
        inwards = 0.4 if edge is west else -0.4
        structure.add(CONCRETE, prism("h", [(edge(left), left), (edge(left) + inwards, left), (edge(right) + inwards, right), (edge(right), right)], (top + 0.04, top + 0.4)))
        for rise in (0.95, 1.4):
            structure.add(STEEL, beam((edge(left) + inwards / 2, left, top + rise), (edge(right) + inwards / 2, right, top + rise), 0.05, 0.05), plain=True)
        for b in spread(left + 0.1, right - 0.1, 1.6 if level == 0 else 4.0) if level < 2 else ():
            x = edge(b) + inwards / 2
            structure.add(STEEL, box((x - 0.03, x + 0.03), (b - 0.03, b + 0.03), (top + 0.4, top + 1.42)), plain=True)
    # Track of the other line.
    cross = lambda x, half, low, high: [(x, -0.357 * x - half, low), (x, -0.357 * x + half, low), (x, -0.357 * x + half * 0.8, high), (x, -0.357 * x - half * 0.8, high)]
    structure.add(BALLAST, loft([cross(-22.0, 2.7, top + 0.04, top + 0.65), cross(22.0, 2.7, top + 0.04, top + 0.65)]))
    for offset in (-0.8, 0.8) if level < 2 else ():
        structure.add(RAIL, loft([[(x, -0.357 * x + offset + side, h) for side, h in ((-0.04, top + 0.65), (0.04, top + 0.65), (0.04, top + 0.82), (-0.04, top + 0.82))] for x in (-22.0, 22.0)]), plain=True)
    return structure


def prefex_footbridge(level):
    """Light steel gantry of the washing plant: a narrow walkway carried by portals."""
    structure = Structure("prefex_footbridge", level)
    x0, x1, floor, ends = -5.4, 1.0, 7.0, (-17.6, 17.4)
    walk = (-3.2, -1.4)
    for x in (x0, x1):
        structure.add(GREY, box((x - 0.12, x + 0.12), ends, (floor - 0.45, floor - 0.1)))
    structure.add("deck_paving", box(walk, ends, (floor - 0.1, floor)))
    for b in spread(*ends, 2.5 if level == 0 else 7.0):
        structure.add(GREY, box((x0, x1), (b - 0.06, b + 0.06), (floor - 0.4, floor - 0.12)), plain=True)
    for x in walk:
        for rise in (0.55, 1.1):
            structure.add(GREY, box((x - 0.025, x + 0.025), ends, (floor + rise - 0.025, floor + rise + 0.025)), plain=True)
        for b in spread(ends[0] + 0.1, ends[1] - 0.1, 1.5 if level == 0 else 5.0) if level < 2 else ():
            structure.add(GREY, box((x - 0.025, x + 0.025), (b - 0.025, b + 0.025), (floor, floor + 1.1)), plain=True)
    for b in (-16.6, -5.4, 5.4, 16.4):
        for x in (x0, x1):
            structure.add(GREY, box((x - 0.14, x + 0.14), (b - 0.14, b + 0.14), (-0.9, floor - 0.45)))
        if level < 2:
            structure.add(GREY, beam((x0, b, floor - 1.9), (x0 + 1.5, b, floor - 0.5), 0.1, 0.1), beam((x1, b, floor - 1.9), (x1 - 1.5, b, floor - 0.5), 0.1, 0.1), plain=True)
    return structure


MODELS = {name: plain_bridge(deck)(name) for name, deck in DECKS.items()} | {
    make.__name__: make
    for make in (justice_road_bridge, a9_nimes_motorway_bridge, gigognan_road_bridge, nimes_yard_flyover, saint_gervasy_rail_flyover, prefex_footbridge)
}  # fmt: skip

if __name__ == "__main__":
    publish(MODELS)
