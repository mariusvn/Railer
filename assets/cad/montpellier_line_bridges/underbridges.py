"""Bridges under the line between Baillargues and Vic-Mireval. Sources: REFERENCES.md.

Same axes as overbridges.py, with the origin on track V2. Small bridges use the shape of assets/cad/rail_bridges.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("road_bridges", "rail_bridges")]
from rail_bridges import DECK_TOP, RailBridge, rail_bridge  # noqa: E402

from structure_shapes import APPEARANCES, ARRISES, Structure, box, prism  # noqa: E402

APPEARANCES.update({"viaduct_stone": ("#B3A78F", 0.0, 0.95), "bridge_steel_blue": ("#2F6FA6", 0.1, 0.5), "bridge_steel_pale": ("#A9B6C0", 0.1, 0.5)})
ARRISES.update({"viaduct_stone": 0.03})
STEEL, CONCRETE, DARK = "galvanised_steel", "bridge_concrete", "bridge_concrete_dark"
LEFT, RIGHT = -6.5, 3.7
STONE = "weathered_stone"

# Edges of the deck, opening along the left and the right edge, ground and thickness, measured on the LiDAR.
BRIDGES = {
    "mourade_rail_bridge": RailBridge(LEFT, RIGHT, (-4.8, 4.5), (-4.4, 5.5), -4.1, 0.7),
    "baillargues_road_rail_bridge": RailBridge(-9.4, 6.6, (-5.8, 5.8), (0.4, 11.4), -5.8, 0.9),
    "cadoule_rail_bridge": RailBridge(LEFT, RIGHT, (-17.4, 1.0), (-10.6, 6.4), -5.7, 1.0, masonry=STONE),
    "cadoule_ravine_rail_bridge": RailBridge(LEFT, RIGHT, (-14.0, 3.2), (-13.8, 3.0), -4.0, 1.0, masonry=STONE),
    "balaurie_rail_bridge": RailBridge(LEFT, RIGHT, (-5.0, 4.5), (-5.0, 4.5), -6.6, 0.8, masonry=STONE),
    "vieille_poste_rail_bridge": RailBridge(LEFT, RIGHT, (-3.0, 6.8), (-3.6, 6.5), -3.3, 0.6),
    "cycle_path_rail_bridge": RailBridge(LEFT, RIGHT, (-6.8, 5.1), (-7.0, 5.5), -3.7, 0.7),
    "pompignane_rail_bridge": RailBridge(LEFT, RIGHT, (-3.8, 2.4), (-4.0, 2.6), -5.6, 0.7, masonry=STONE),
    "saint_maur_rail_bridge": RailBridge(LEFT, RIGHT, (-5.6, 7.6), (-7.6, 6.2), -5.0, 0.9, masonry=STONE),
    "delmas_rail_bridge": RailBridge(LEFT, RIGHT, (-3.0, 3.4), (-1.9, 3.2), -5.4, 0.8, masonry=STONE),
    "vallois_rail_bridge": RailBridge(-9.4, 10.0, (-9.6, 15.0), (-17.0, 9.0), -5.9, 1.2),
    "boucheries_rail_bridge": RailBridge(-7.2, 9.0, (-5.6, 4.7), (-5.7, 4.8), -5.5, 0.9),
    "maurin_avenue_rail_bridge": RailBridge(LEFT, RIGHT, (-4.0, 4.7), (-3.2, 3.6), -7.2, 0.9, masonry=STONE),
    "madeleine_rail_bridge": RailBridge(LEFT, RIGHT, (-5.0, -2.0), (-5.2, -2.8), -2.1, 0.4),
    # The LiDAR shows no opening: size from the lists of SNCF and OpenStreetMap.
    "kp_79_rail_bridge": RailBridge(LEFT, RIGHT, (-4.0, 4.0), (-4.0, 4.0), -3.0, 0.7, is_open=False),
    "rieu_coulon_rail_bridge": RailBridge(LEFT, RIGHT, (-4.5, 4.5), (-4.5, 4.5), -2.6, 0.7, is_open=False),
    "bouffie_rail_bridge": RailBridge(LEFT, RIGHT, (-1.8, 1.8), (-1.8, 1.8), -1.9, 0.4, is_open=False),
}  # fmt: skip


def arch_line(start, end, crown, rise, steps):
    """Underside of an arch, from right to left."""
    middle, half = (start + end) / 2, (end - start) / 2
    return [(middle + half * math.cos(math.pi * step / steps), crown - rise + rise * math.sin(math.pi * step / steps)) for step in range(steps + 1)]


def viaduct(name, ends, arches, rise, ground):
    """Stone bridge. Arches: (start, end) along the track."""

    def build(level):
        structure = Structure(name, level)
        steps = (14, 8, 4)[level]
        crown, top = DECK_TOP - 0.55, -0.02
        outline = [(ends[0], top), (ends[0], ground - 1.2)]
        bottom = []
        for start, end in arches:
            bottom += [(start, ground - 1.2), *reversed(arch_line(start, end, crown, rise, steps)), (end, ground - 1.2)]
        outline += bottom + [(ends[1], ground - 1.2), (ends[1], top)]
        # Two outer walls up to the edge of the ballast, and the vaults lower between them.
        for b_range, height in (((LEFT, LEFT + 0.7), 0.0), ((RIGHT - 0.7, RIGHT), 0.0), ((LEFT + 0.7, RIGHT - 0.7), DECK_TOP - top)):
            structure.add("viaduct_stone", prism("b", [(x, h + height if h == top else h) for x, h in outline], b_range))
        for b, outwards in ((LEFT, -1), (RIGHT, 1)):
            structure.add(CONCRETE, box(ends, sorted((b - outwards * 0.5, b + outwards * 0.3)), (top, 0.22)))
            for height in (0.65, 1.2):
                structure.add(STEEL, box(ends, sorted((b + outwards * 0.12, b + outwards * 0.18)), (height - 0.03, height + 0.03)), plain=True)
            if level == 2:
                continue
            count = round((ends[1] - ends[0]) / (2.0 if level == 0 else 5.0))
            for index in range(count + 1):
                x = ends[0] + (ends[1] - ends[0]) * index / count
                structure.add(STEEL, box((x - 0.035, x + 0.035), sorted((b + outwards * 0.11, b + outwards * 0.19)), (0.22, 1.23)), plain=True)
            for start, end in arches:
                # Ring of dressed stones around each arch.
                inner = arch_line(start, end, crown, rise, steps)
                outer = arch_line(start - 0.55, end + 0.55, crown + 0.5, rise + 0.5, steps)
                structure.add(STONE, prism("b", inner + outer[::-1], sorted((b, b + outwards * 0.08))), plain=True)
            for (_, first), (second, _) in zip(arches, arches[1:]):
                # Rounded foot of the pier, against the water.
                middle, half = (first + second) / 2, (second - first) / 2
                points = [(middle - half, b), (middle - half * 0.7, b + outwards * half * 0.8), (middle, b + outwards * half * 1.1), (middle + half * 0.7, b + outwards * half * 0.8), (middle + half, b)]
                structure.add(STONE, prism("h", points, (ground - 1.2, crown - rise + 0.2)))
        return structure

    return build


def georges_freche_bridge(level):
    """Steel bridge over the avenue: a blue arched girder on each side, higher than the rails in the middle."""
    structure = Structure("georges_freche_rail_bridge", level)
    left, right, ground = LEFT - 0.6, RIGHT + 0.6, -5.9
    steps = (16, 8, 4)[level]
    spans = ((-27.5, 20.8, left, -1), (-23.0, 26.2, right, 1))
    for start, end, b, out in spans:
        curve = lambda low, high: [(start + (end - start) * step / steps, low + (high - low) * math.sin(math.pi * step / steps)) for step in range(steps + 1)]
        band = lambda lower, upper: curve(*lower) + curve(*upper)[::-1]
        near = sorted((b, b - out * 0.55))
        structure.add("bridge_steel_blue", prism("b", band((-2.7, -1.75), (-0.5, 0.75)), near))
        structure.add("bridge_steel_pale", prism("b", band((-0.5, 0.75), (-0.1, 1.2)), sorted((b + out * 0.06, b - out * 0.6))))
        structure.add(STEEL, prism("b", band((1.0, 2.2), (1.06, 2.26)), sorted((b, b + out * 0.06))), plain=True)
        for index in range(1, 12 if level == 0 else 0):
            share = index / 12
            x, lift = start + (end - start) * share, math.sin(math.pi * share)
            structure.add(STEEL, box((x - 0.04, x + 0.04), sorted((b, b + out * 0.06)), (-0.1 + 1.3 * lift, 1.03 + 1.2 * lift)), plain=True)
        # Paved slopes under both ends.
        for x, side in ((start, 1), (end, -1)):
            structure.add(CONCRETE, box(sorted((x - side * 1.5, x + side * 0.6)), sorted((b, (left + right) / 2)), (ground - 0.5, -2.0)))
    corners = [(spans[0][0], left + 0.5), (spans[0][1], left + 0.5), (spans[1][1], right - 0.5), (spans[1][0], right - 0.5)]
    structure.add(CONCRETE, prism("h", corners, (-1.35, DECK_TOP)))
    ribs = 24 if level == 0 else 0
    for index in range(ribs):
        share = (index + 0.5) / ribs
        ends = [spans[side][0] + (spans[side][1] - spans[side][0]) * share for side in (0, 1)]
        structure.add(DARK, prism("h", [(ends[0] - 0.5, left + 0.5), (ends[0] + 0.5, left + 0.5), (ends[1] + 0.5, right - 0.5), (ends[1] - 0.5, right - 0.5)], (-1.6, -1.35)), plain=True)
    return structure


MODELS = {name: rail_bridge(bridge, name) for name, bridge in BRIDGES.items()} | {
    "lez_viaduct": viaduct("lez_viaduct", (-37.0, 37.0), ((-33.0, -12.8), (-9.8, 10.4), (13.4, 33.6)), 8.6, -12.7),
    "mosson_viaduct": viaduct("mosson_viaduct", (-35.0, 34.5), ((-30.0, -17.1), (-14.7, -1.2), (1.2, 13.8), (16.2, 29.0)), 4.0, -7.2),
    "salaison_viaduct": viaduct("salaison_viaduct", (-21.5, 21.5), ((-17.0, -8.0), (-6.2, 6.2), (8.0, 17.0)), 4.2, -10.9),
    "georges_freche_rail_bridge": georges_freche_bridge,
}
