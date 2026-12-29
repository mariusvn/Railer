"""Bridges under the line between Nîmes and Avignon. Sources and measurements: REFERENCES.md.

Same axes as over_line.py. The engine makes the rails, the sleepers and the ballast, whose foot is at -0.75: decks stay
below it. Small bridges use the shape of assets/cad/rail_bridges.
"""

import math
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "road_bridges", "rail_bridges")]
from structure_document import publish  # noqa: E402
from deck_shapes import CONCRETE, DARK, box, round_bar  # noqa: E402
from rail_bridges import DECK_TOP, RailBridge, abutment, deck, edge, face, slab  # noqa: E402

from structure_shapes import APPEARANCES, ARRISES, Structure, beam, loft, prism  # noqa: E402

APPEARANCES.update({"viaduct_stone": ("#B3A78F", 0.0, 0.95), "high_speed_ballast": ("#8E877C", 0.0, 0.95), "deck_paving": ("#C2BAAB", 0.0, 0.9)})
ARRISES.update({"viaduct_stone": 0.03})
STONE, VIADUCT, STEEL, BALLAST = "weathered_stone", "viaduct_stone", "galvanised_steel", "high_speed_ballast"
# Half of the width that the ballast of one track covers.
TRACK_REACH = 2.75


@dataclass
class Opening:
    """Free opening between two lines x = a + slope * b, under a deck between two values of `b`."""

    left: float
    right: float
    start: tuple
    end: tuple
    ground: float
    depth: float = 0.6
    masonry: str = STONE
    # (x at b 0, slope, kind)
    piers: tuple = ()
    # Height from the springing to the crown, for a vault.
    vault: float = 0.0
    # Axes of the tracks, when the deck is wider than them: the rest is filled up to the ground of the yard.
    tracks: tuple = ()
    parapet: float = 0.1

    def bridge(self):
        line = lambda b: (self.start[0] + self.start[1] * b, self.end[0] + self.end[1] * b)
        return RailBridge(self.left, self.right, line(self.left), line(self.right), self.ground, self.depth, True, self.masonry, self.parapet)


BOTH = (-1.9, 1.9)
OPENINGS = {
    # Nîmes - Tarascon.
    "kp_25_98_rail_bridge": Opening(-9.5, 4.3, (-17.6, 0.90), (18.3, 0.60), -6.7, 1.1, piers=((-6.0, 0.8, "wall"), (6.3, 0.7, "wall")), tracks=(-6.0, -2.4, 1.2)),
    "kp_24_77_rail_bridge": Opening(-26.0, 23.5, (-2.6, 0.0), (2.2, 0.03), -4.0, 0.5, tracks=(-22.4, -17.9, -13.4, -8.9, -1.85, 1.85, 8.9, 13.4, 17.9)),
    "kp_24_46_rail_bridge": Opening(-4.6, 34.0, (-6.6, 0.0), (4.8, -0.06), -4.6, 0.8, piers=((-1.0, -0.03, "columns"),), tracks=(-1.85, 1.85, 9.0, 13.5, 18.0, 22.5, 27.0)),
    "kp_21_55_rail_bridge": Opening(-5.2, 5.6, (-2.5, 0.0), (2.5, 0.0), -3.9, 0.55),
    "kp_21_27_rail_bridge": Opening(-5.2, 5.2, (-5.6, 0.0), (6.4, 0.0), -4.6, 0.85),
    "kp_21_02_rail_bridge": Opening(-6.5, 5.6, (-1.9, 0.0), (1.9, 0.0), -4.4, 0.45),
    "kp_20_28_rail_bridge": Opening(-5.5, 5.6, (-3.6, 0.0), (4.9, 0.0), -3.5, 0.65),
    "kp_17_29_rail_bridge": Opening(-5.2, 4.9, (-3.0, 0.0), (4.3, 0.0), -3.1, 0.55),
    "kp_16_44_rail_bridge": Opening(-5.7, 4.9, (-2.2, 0.0), (1.5, 0.0), -4.45, 0.5),
    "kp_13_23_rail_bridge": Opening(-5.5, 5.6, (-3.6, 0.0), (3.6, 0.0), -4.4, 0.6),
    "kp_12_47_rail_bridge": Opening(-5.5, 5.6, (-3.6, 0.0), (2.2, 0.0), -4.5, 0.6),
    "kp_7_56_rail_bridge": Opening(-5.2, 6.2, (-1.0, 0.0), (2.3, 0.0), -3.85, 0.45),
    "kp_6_57_rail_bridge": Opening(-5.1, 5.8, (-2.6, 0.08), (2.3, -0.08), -5.55, 0.6),
    "kp_6_29_rail_bridge": Opening(-7.0, 5.3, (-0.8, 0.03), (2.2, 0.03), -4.75, 0.45),
    "kp_4_68_rail_bridge": Opening(-5.9, 5.3, (-2.0, 0.0), (2.2, 0.0), -6.75, 0.55, vault=1.9),
    "kp_4_42_rail_bridge": Opening(-5.7, 5.1, (-2.5, -0.05), (2.9, -0.05), -4.75, 0.6),
    "kp_2_89_rail_bridge": Opening(-6.2, 12.0, (-4.8, 0.19), (3.7, 0.18), -6.45, 0.75, tracks=(-2.35, 2.35, 7.4)),
    "kp_2_52_rail_bridge": Opening(-5.4, 5.7, (-7.3, -0.66), (7.4, -0.58), -7.4, 1.2, piers=()),
    "kp_1_80_rail_bridge": Opening(-3.6, 10.6, (-3.4, 0.0), (3.6, -0.06), -6.9, 0.7, tracks=(0.0, 7.78)),
    "canal_du_rhone_a_sete_rail_bridge": Opening(-7.0, 7.0, (-9.2, 0.37), (9.7, 0.36), -13.4, 1.6, masonry=CONCRETE),
    # Tarascon.
    "tarascon_station_rail_bridge": Opening(-11.0, 6.6, (-2.7, 0.0), (2.9, 0.0), -7.9, 0.5, vault=2.6, tracks=(-1.79, 1.79)),
    "kp_762_74_rail_bridge": Opening(-9.0, 19.0, (-3.4, 0.0), (4.0, 0.0), -5.45, 0.7, CONCRETE, tracks=(-1.84, 1.84, 7.5, 12.0, 16.0)),
    "kp_762_45_rail_bridge": Opening(-5.8, 9.8, (-2.4, -0.07), (3.2, -0.08), -4.6, 0.6, tracks=(-1.84, 1.84, 6.6)),
    "kp_762_38_rail_bridge": Opening(-5.4, 5.0, (-10.4, 0.0), (9.6, 0.0), -5.0, 0.75, piers=((-0.5, 0.0, "wall"),)),
    "kp_761_84_rail_bridge": Opening(-8.8, 6.8, (-3.4, 0.27), (3.4, 0.28), -5.1, 0.65, CONCRETE, tracks=(-5.05, 1.42, 3.64)),
    "tarascon_north_vault": Opening(-2.7, 2.7, (-3.6, 0.36), (3.7, 0.34), -9.2, 0.5, VIADUCT, vault=3.4),
    # Tarascon - Avignon.
    "kp_761_04_rail_bridge": Opening(-5.8, 5.2, (-6.7, 0.57), (7.9, 0.54), -5.35, 0.8, piers=((-0.4, 0.55, "wall"),)),
    "kp_759_89_rail_bridge": Opening(-5.7, 5.0, (-1.8, 0.0), (2.3, 0.0), -5.3, 0.5),
    "kp_759_41_rail_bridge": Opening(-5.4, 4.6, (-3.2, 0.0), (4.0, 0.0), -5.55, 0.65, CONCRETE),
    "kp_759_22_rail_bridge": Opening(-5.6, 5.0, (-2.3, 0.0), (2.1, 0.0), -4.65, 0.65),
    "kp_759_15_rail_bridge": Opening(-5.7, 5.2, (-2.3, -0.1), (2.0, -0.1), -4.15, 0.6),
    "kp_758_22_rail_bridge": Opening(-5.0, 5.2, (-2.1, 0.0), (1.6, 0.0), -4.95, 0.6),
    "kp_757_51_rail_bridge": Opening(-4.7, 5.2, (-1.8, 0.0), (2.0, 0.0), -3.9, 0.55),
    "kp_757_04_rail_bridge": Opening(-5.4, 5.2, (-1.7, 0.0), (2.2, 0.0), -5.35, 0.65),
    "kp_756_81_rail_bridge": Opening(-5.0, 5.4, (-1.8, 0.0), (1.9, 0.0), -4.2, 0.6),
    "kp_756_34_rail_bridge": Opening(-7.6, 5.8, (-1.8, 0.0), (2.3, 0.0), -2.6, 0.45),
    "kp_755_79_rail_bridge": Opening(-6.2, 5.6, (-2.0, 0.0), (2.3, 0.0), -6.3, 0.5, VIADUCT, vault=2.15),
    "kp_754_35_rail_bridge": Opening(-5.4, 5.2, (-3.3, 0.0), (3.8, 0.0), -2.35, 0.55, CONCRETE, piers=((0.3, 0.0, "wall"),)),
    "kp_753_63_rail_bridge": Opening(-20.2, 13.0, (-2.0, 0.0), (2.4, 0.0), -3.5, 0.55, CONCRETE, tracks=(-1.9, 1.9, 8.2)),
    "kp_753_24_rail_bridge": Opening(-9.5, 9.9, (-3.2, 0.0), (3.7, 0.0), -5.5, 0.55, vault=2.2, tracks=(-1.9, 1.9)),
    "kp_751_74_rail_bridge": Opening(-6.0, 4.7, (-1.3, 0.0), (1.6, 0.0), -2.75, 0.4),
    "kp_749_52_rail_bridge": Opening(-4.9, 4.4, (-1.7, 0.0), (2.3, 0.0), -3.55, 0.55),
    "kp_749_42_rail_bridge": Opening(-5.2, 4.5, (-2.6, 0.03), (3.6, 0.03), -4.95, 0.65),
    "kp_745_88_rail_bridge": Opening(-5.9, 5.0, (-5.2, 0.32), (5.7, 0.32), -5.65, 0.8, CONCRETE),
    "kp_745_37_rail_bridge": Opening(-5.4, 5.2, (-7.1, -1.22), (7.3, -1.2), -7.1, 0.9, CONCRETE),
    "rocade_rail_bridge": Opening(-5.8, 5.0, (-20.2, 0.25), (21.0, 0.25), -6.9, 1.4, "rubble_stone", piers=((0.8, 0.25, "wall"),)),
    # Avignon.
    "avignon_canal_rail_bridge_west": Opening(-2.8, 3.3, (-18.2, 0.0), (18.4, 0.0), -7.9, 1.05, CONCRETE, piers=((-2.4, 0.0, "wall"), (7.0, 0.0, "wall"))),
    "avignon_street_rail_bridge": Opening(-34.0, 13.6, (-9.2, -0.26), (9.0, -0.5), -5.5, 0.9, piers=((0.0, -0.38, "columns"),), tracks=(-28.5, -21.6, -14.4, -7.0, 0.0, 7.0)),
    "avignon_station_street_rail_bridge": Opening(-36.0, 25.6, (-4.5, 0.02), (4.6, 0.02), -5.45, 0.85, tracks=(-26.5, -14.0, -9.8, -2.57, 2.57, 10.7, 15.2)),
    "avignon_station_south_rail_bridge": Opening(-4.9, 24.0, (-5.0, 0.2), (4.3, 0.22), -5.3, 0.85, tracks=(-1.05, 1.05, 9.4)),
    "avignon_boulevard_rail_bridge_south": Opening(-15.4, 5.7, (-5.8, -0.62), (10.4, -0.64), -6.5, 0.9, piers=((2.4, -0.63, "columns"),), tracks=(-12.0, -8.4, -1.81, 1.81)),
    "avignon_boulevard_rail_bridge_north": Opening(-23.6, 8.8, (-10.4, -0.46), (3.4, -0.46), -5.65, 0.9, piers=((-3.4, -0.46, "columns"),), tracks=(-13.1, -2.1, 2.1)),
    "avignon_east_rail_bridge_1": Opening(-15.6, 15.0, (-5.6, 0.15), (5.0, 0.15), -5.45, 1.0, tracks=(-10.7, -7.1, -1.8, 2.2, 7.5)),
    "avignon_east_rail_bridge_2": Opening(-13.6, 7.9, (-4.7, 0.36), (6.2, 0.46), -5.65, 0.9, tracks=(-10.2, -6.55, -1.2, 4.2)),
    "avignon_east_rail_bridge_3": Opening(-20.6, 6.8, (-5.6, 0.0), (6.2, 0.0), -5.35, 0.9, tracks=(-16.2, -12.0, -7.8, -4.2, 0.0, 4.0)),
    "avignon_east_rail_bridge_4": Opening(-5.7, 4.9, (-6.0, 0.27), (6.0, 0.27), -5.25, 0.85),
    "avignon_east_rail_bridge_5": Opening(-5.3, 5.0, (-7.6, 0.08), (8.0, 0.08), -5.05, 0.85, piers=((0.2, 0.08, "wall"),)),
    "avignon_east_rail_bridge_6": Opening(-5.4, 5.0, (-15.4, -0.1), (15.6, -0.1), -4.95, 0.85, piers=((-8.2, -0.1, "wall"), (0.2, -0.1, "wall"), (8.6, -0.1, "wall"))),
    "avignon_east_rail_bridge_7": Opening(-3.1, 3.1, (-2.7, 0.0), (2.9, 0.0), -5.4, 0.65),
}  # fmt: skip


def vault(structure, opening):
    """Fills the space between the slab and a half-round vault, over the whole width."""
    steps = (12, 8, 4)[structure.level]
    soffit = DECK_TOP - opening.depth
    crown = soffit - 0.35
    line = lambda end, b: (opening.start, opening.end)[end][0] + (opening.start, opening.end)[end][1] * b

    def curve(b, step, grow=0.0):
        low, high = line(0, b) - grow, line(1, b) + grow
        angle = math.pi * step / steps
        return (low + high) / 2 - (high - low) / 2 * math.cos(angle), crown - opening.vault + (opening.vault + grow) * math.sin(angle)

    for step in range(steps):
        rings = []
        for b in (opening.left + 0.1, opening.right - 0.1):
            (x0, h0), (x1, h1) = curve(b, step), curve(b, step + 1)
            rings.append([(x0, b, h0), (x1, b, h1), (x1, b, soffit), (x0, b, soffit)])
        structure.add(opening.masonry, loft(rings, 40))
    for b, out in ((opening.left, -1), (opening.right, 1)):
        # Ring of dressed stones on the face.
        for step in range(steps):
            points = [curve(b, step), curve(b, step + 1), curve(b, step + 1, 0.45), curve(b, step, 0.45)]
            points = [(x, min(h, soffit)) for x, h in points]
            if len(set(points)) == 4:
                structure.add(STONE, prism("b", points[::-1], sorted((b + out * 0.1, b + out * 0.17))), plain=True)


def inner_support(structure, opening, pier):
    x, slope, kind = pier
    low, high, soffit = opening.left + 0.4, opening.right - 0.4, DECK_TOP - opening.depth
    line = lambda b, shift: (x + slope * b + shift, b)
    band = lambda half, foot, top: ([line(low, -half), line(low, half), line(high, half), line(high, -half)], foot, top)
    if kind == "wall":
        slab(structure, opening.masonry, *band(0.55, opening.ground - 1.0, soffit))
        slab(structure, CONCRETE, *band(0.68, soffit - 0.45, soffit - 0.02))
        return
    slab(structure, CONCRETE, *band(0.5, soffit - 0.75, soffit))
    count = max(2, round((high - low) / 5.0) + 1)
    for index in range(count):
        place = line(low + 0.6 + (high - low - 1.2) * index / (count - 1), 0.0)
        structure.add(CONCRETE, round_bar((*place, opening.ground - 1.0), (*place, soffit - 0.75), 0.42, (12, 7, 4)[structure.level]), smooth=structure.level == 0)


def yard_fill(structure, opening, bridge):
    """Ground of the yard between the tracks, on a deck that carries more than the two of the line."""
    low, spans = opening.left + 0.35, []
    for track in sorted(opening.tracks):
        spans.append((low, track - TRACK_REACH))
        low = max(low, track + TRACK_REACH)
    spans.append((low, opening.right - 0.35))
    for start, end in spans:
        if end - start > 0.4:
            slab(structure, BALLAST, [edge(bridge, 0, start, 0.55), edge(bridge, 1, start, 0.55), edge(bridge, 1, end, 0.55), edge(bridge, 0, end, 0.55)], DECK_TOP, -0.34, plain=True)


def opening_bridge(name, opening):
    def make(level):
        structure, bridge = Structure(name, level), opening.bridge()
        for side in (0, 1):
            face(structure, bridge, side)
        deck(structure, bridge)
        for end in (0, 1):
            abutment(structure, bridge, end)
        for pier in opening.piers:
            inner_support(structure, opening, pier)
        if opening.vault:
            vault(structure, opening)
        if opening.tracks:
            yard_fill(structure, opening, bridge)
        return structure

    return make


def parapet(structure, ends, b, out, refuges=()):
    """Coping and railing along one side of a viaduct."""
    level = structure.level
    structure.add(CONCRETE, box(ends, sorted((b - out * 0.5, b + out * 0.3)), (-0.02, 0.2)))
    for rise in (0.62, 1.15):
        structure.add(STEEL, box(ends, sorted((b + out * 0.12, b + out * 0.18)), (rise - 0.025, rise + 0.025)), plain=True)
    count = round((ends[1] - ends[0]) / (2.0 if level == 0 else 5.0))
    for index in range(count + 1) if level < 2 else ():
        x = ends[0] + 0.05 + (ends[1] - ends[0] - 0.1) * index / count
        structure.add(STEEL, box((x - 0.03, x + 0.03), sorted((b + out * 0.11, b + out * 0.19)), (0.2, 1.17)), plain=True)


def arched_viaduct(name, ends, sides, ground, arches, pilasters=(), blind=()):
    """Stone viaduct. Arches: (start, end, rise). `pilasters` are the places of the strong piers beside a street, and
    `blind` the small arches that are walled up below their springing."""

    def make(level):
        structure = Structure(name, level)
        left, right = sides
        steps = (14, 8, 4)[level]
        crown = DECK_TOP - 0.55

        def curve(start, end, rise, grow=0.0):
            middle, half = (start + end) / 2, (end - start) / 2 + grow
            return [(middle + half * math.cos(math.pi * step / steps), crown - rise + (rise + grow) * math.sin(math.pi * step / steps)) for step in range(steps + 1)]

        foot = ground - 1.2
        outline = lambda top: [(ends[0], top), (ends[0], foot), *(point for start, end, rise in arches for point in ((start, foot), *reversed(curve(start, end, rise)), (end, foot))), (ends[1], foot), (ends[1], top)]
        for b_range, top in (((left, left + 0.7), -0.02), ((right - 0.7, right), -0.02), ((left + 0.7, right - 0.7), DECK_TOP)):
            structure.add(VIADUCT, prism("b", outline(top), b_range))
        for b, out in ((left, -1), (right, 1)):
            parapet(structure, ends, b, out)
            structure.add(STONE, box(ends, sorted((b, b + out * 0.22)), (-0.42, -0.02)))
            for start, end, rise in arches:
                inner, outer = curve(start, end, rise), curve(start, end, rise, 0.5)
                structure.add(STONE, prism("b", outer + inner[::-1], sorted((b, b + out * 0.08))), plain=True)
                if level < 2:
                    for x, side in ((start, -1), (end, 1)):
                        # Impost where the arch starts.
                        structure.add(STONE, box(sorted((x + side * 0.55, x - side * 0.08)), sorted((b, b + out * 0.13)), (crown - rise - 0.28, crown - rise)), plain=True)
            for x in pilasters:
                structure.add(STONE, box((x - 0.85, x + 0.85), sorted((b, b + out * 0.4)), (foot, -0.42)))
        for index in blind:
            start, end, rise = arches[index]
            structure.add(VIADUCT, box((start, end), (left + 0.45, right - 0.45), (foot, crown - rise + 0.15)))
        return structure

    return make


def even_arches(start, end, count, pier, rise):
    """`count` equal arches that fill the space between two places."""
    width = (end - start - pier * (count - 1)) / count
    return [(start + index * (width + pier), start + index * (width + pier) + width, rise) for index in range(count)]


# Rue Émile Combes at x -87 and the avenue at x -12: a flat arch over each, small ones between and after.
TARASCON_ARCHES = [
    (-95.5, -78.5, 3.0),
    *even_arches(-74.5, -24.5, 7, 1.6, 2.7),
    (-20.5, -3.5, 3.0),
    *even_arches(0.5, 103.0, 14, 1.7, 2.85),
]  # fmt: skip


def buttressed_viaduct(level):
    """KP 8.230: three arches over a hollow, then a retaining wall with buttresses on the left side. Centred on the laid
    tracks, which are 1.8 m to the left of the real ones in this curve."""
    structure = arched_viaduct("kp_8_23_viaduct", (-24.5, 9.0), (-5.6, 5.2), -9.2, even_arches(-20.5, 4.6, 3, 1.7, 3.4))(level)
    line = lambda x: -5.6 - 0.0008 * x * x
    places = [9.0, 22.0, 35.0, 48.0, 60.0]
    for first, second in zip(places, places[1:]):
        # Leaning back, with a coping.
        ring = lambda x: [(x, line(x) - 1.0, -8.6), (x, line(x) + 0.6, -8.6), (x, line(x) + 0.6, -0.85), (x, line(x), -0.85)]
        structure.add(VIADUCT, loft([ring(first), ring(second)]))
    for x in (23.4, 29.0, 34.4, 39.8, 43.8, 47.8, 51.8, 55.8):
        b = line(x)
        structure.add(VIADUCT, prism("x", [(b + 0.4, -8.6), (b + 0.4, -1.5), (b - 1.4, -2.2), (b - 3.6, -8.6)], (x - 0.95, x + 0.95)))
    return structure


def vistre_rail_bridge(level):
    """The Vistre on the left, a farm track on the right, and the bank between them."""
    structure = Structure("vistre_rail_bridge", level)
    for opening in (Opening(-4.9, 5.1, (-20.6, 0.0), (-2.4, 0.0), -5.3, 1.1, piers=((-11.5, 0.0, "wall"),)), Opening(-4.9, 5.1, (11.4, 0.0), (20.8, 0.0), -5.0, 0.8)):
        bridge = opening.bridge()
        for side in (0, 1):
            face(structure, bridge, side)
        deck(structure, bridge)
        for end in (0, 1):
            abutment(structure, bridge, end)
        for pier in opening.piers:
            inner_support(structure, opening, pier)
    return structure


def tarascon_rail_flyover(level):
    """The track from Nîmes to Avignon crosses the two of the Marseille line on a long slanting slab. The origin is on
    the upper track."""
    structure = Structure("tarascon_rail_flyover", level)
    corners = [(-18.8, -0.2), (-16.6, 9.4), (17.0, 1.2), (19.4, -3.4), (17.2, -10.9), (-14.5, -3.2)]
    low, foot = -1.13, -7.4
    structure.add(CONCRETE, prism("h", corners, (low, DECK_TOP)))
    for triangle in ([(-18.0, 3.1), (-16.2, 8.9), (7.6, 3.1)], [(18.0, -3.1), (16.8, -10.3), (-13.0, -3.1)]):
        structure.add("deck_paving", prism("h", triangle, (DECK_TOP, -0.45)))
    for start, end, inwards in (((-16.6, 9.4), (17.0, 1.2), -1), ((-14.5, -3.2), (17.2, -10.9), 1)):
        run = math.dist(start, end)
        across = -(end[1] - start[1]) / run * inwards, (end[0] - start[0]) / run * inwards
        shifted = lambda point, reach: (point[0] + across[0] * reach, point[1] + across[1] * reach)
        structure.add(CONCRETE, prism("h", [start, end, shifted(end, 0.8), shifted(start, 0.8)], (foot, low)))
        # The walls go on beside the lower tracks, lower and lower.
        for tip, side in ((start, -1), (end, 1)):
            far = tip[0] + (end[0] - start[0]) / run * side * 9.0, tip[1] + (end[1] - start[1]) / run * side * 9.0
            ring = lambda point, top: [(*point, foot), (*shifted(point, 0.6), foot), (*shifted(point, 0.6), top), (*point, top)]
            structure.add(CONCRETE, loft([ring(tip, -0.8), ring(far, -4.6)]))
    # The railings leave room for the upper track.
    for mouth in (((-18.14, 2.7), (-16.6, 9.4)), ((19.4, -3.4), (17.2, -10.9))):
        for rise in (0.0, 0.5, 1.0):
            structure.add(STEEL, beam((*mouth[0], rise - 0.02), (*mouth[1], rise - 0.02), 0.05, 0.05), plain=True)
        count = 6 if level == 0 else 3
        for index in range(count + 1) if level < 2 else ():
            x, b = (first + (second - first) * index / count for first, second in zip(*mouth))
            structure.add(STEEL, box((x - 0.03, x + 0.03), (b - 0.03, b + 0.03), (DECK_TOP, 1.0)), plain=True)
    return structure


MODELS = {name: opening_bridge(name, opening) for name, opening in OPENINGS.items()} | {
    "vistre_rail_bridge": vistre_rail_bridge,
    "kp_8_23_viaduct": buttressed_viaduct,
    "kp_7_08_viaduct": arched_viaduct("kp_7_08_viaduct", (-48.5, 50.0), (-4.7, 5.4), -12.6, even_arches(-44.6, 46.2, 8, 2.1, 4.4)),
    "kp_4_89_viaduct": arched_viaduct("kp_4_89_viaduct", (-29.0, 29.5), (-5.1, 5.0), -7.6, even_arches(-25.3, 25.9, 5, 1.9, 3.3)),
    "tarascon_street_viaduct": arched_viaduct("tarascon_street_viaduct", (-104.0, 107.0), (-5.0, 5.2), -8.1, TARASCON_ARCHES, (-97.0, -77.0, -22.0, -2.0), (1, 7, 9)),
    "avignon_canal_rail_bridge_east": arched_viaduct("avignon_canal_rail_bridge_east", (-39.0, 39.0), (-5.6, 5.6), -7.9, [(-36.0, -24.5, 2.4), (-22.7, -11.0, 2.4), (-9.2, 1.4, 2.4), (3.2, 14.2, 2.4), (16.0, 25.6, 2.4), (27.4, 36.6, 2.4)]),
    "tarascon_rail_flyover": tarascon_rail_flyover,
}  # fmt: skip

if __name__ == "__main__":
    publish(MODELS)
