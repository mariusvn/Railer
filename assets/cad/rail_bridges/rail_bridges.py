"""Small bridges under the line between Vic-Mireval and Sète. One shape, whose sizes are in BRIDGES.

Same frame as the road bridges, see deck_shapes.py. The engine makes the rails, the sleepers and the ballast, whose
foot is at -0.75: decks stay below it. Sources and measurements: REFERENCES.md.
"""

import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "road_bridges"))
from deck_shapes import CONCRETE, DARK, Way, box, rail_barrier, swept  # noqa: E402

from structure_shapes import APPEARANCES, ARRISES, Structure  # noqa: E402

APPEARANCES.update({"rubble_stone": ("#857C70", 0.0, 0.95), "tunnel_shade": ("#1B1A18", 0.0, 1.0)})
ARRISES.update({"rubble_stone": 0.02})
DECK_TOP = -0.79


@dataclass
class RailBridge:
    # Edges of the deck across the track, and the free opening along each of them.
    left: float
    right: float
    left_opening: tuple
    right_opening: tuple
    ground: float
    depth: float
    # In the open terrain. Otherwise the ground goes on under the track, and only the two faces show.
    is_open: bool = True
    masonry: str = CONCRETE
    parapet: float = 0.1
    rail_reach: float = 3.0


BRIDGES = {
    "ditch_90_52_rail_bridge": RailBridge(-4.3, 7.4, (-2.2, 2.8), (-2.2, 2.8), -1.6, 0.35, is_open=False),
    "robine_rail_bridge": RailBridge(-4.4, 7.4, (-1.6, 3.4), (-1.0, 4.0), -2.1, 0.4),
    "robine_flood_rail_bridge": RailBridge(-4.4, 7.4, (-3.4, 3.4), (-3.4, 4.2), -2.1, 0.4),
    "ditch_93_09_rail_bridge": RailBridge(-4.6, 7.9, (-2.0, 2.0), (-1.4, 2.6), -1.8, 0.35, is_open=False),
    "ditch_96_16_rail_bridge": RailBridge(-4.4, 7.4, (-1.5, 1.5), (-1.5, 1.5), -1.8, 0.35, is_open=False),
    "frontignan_street_rail_bridge": RailBridge(-6.0, 10.2, (-2.4, 3.0), (-1.4, 3.6), -4.6, 0.6, False, "rubble_stone", 0.55, 6.0),
    "d129_rail_bridge": RailBridge(-4.6, 9.1, (-2.6, 5.4), (-9.6, -1.4), -5.4, 0.75, masonry="weathered_stone", rail_reach=5.0),
    "peyrade_canal_rail_bridge": RailBridge(-9.6, 8.2, (-2.8, 9.9), (-9.6, 1.9), -3.6, 0.65, rail_reach=5.0),
}  # fmt: skip


def rail_bridge(bridge, name):
    def build(level):
        structure = Structure(name, level)
        for side in (0, 1):
            face(structure, bridge, side)
        if bridge.is_open:
            deck(structure, bridge)
            for end in (0, 1):
                abutment(structure, bridge, end)
        return structure.assembly()

    return build


def edge(bridge, end, b, shift=0.0):
    """Face of an abutment, seen from above."""
    share = (b - bridge.left) / (bridge.right - bridge.left)
    x = bridge.left_opening[end] + (bridge.right_opening[end] - bridge.left_opening[end]) * share
    return x + shift * (1 if end else -1), b


def slab(structure, material, corners, low, high, plain=False):
    structure.add(material, swept([(x, b, low) for x, b in corners], (0, 0, high - low)), plain=plain)


def deck(structure, bridge):
    left, right = bridge.left + 0.05, bridge.right - 0.05
    corners = [edge(bridge, 0, left, 0.6), edge(bridge, 1, left, 0.6), edge(bridge, 1, right, 0.6), edge(bridge, 0, right, 0.6)]
    slab(structure, DARK if structure.level == 2 else CONCRETE, corners, DECK_TOP - bridge.depth, DECK_TOP)
    if structure.level == 0:
        count = round((right - left) / 1.1)
        for index in range(count):
            b = left + 0.7 + (right - left - 1.4) * index / (count - 1)
            ribs = [edge(bridge, 0, b - 0.25, -0.01), edge(bridge, 1, b - 0.25, -0.01), edge(bridge, 1, b + 0.25, -0.01), edge(bridge, 0, b + 0.25, -0.01)]
            slab(structure, DARK, ribs, DECK_TOP - bridge.depth - 0.18, DECK_TOP - bridge.depth, plain=True)


def abutment(structure, bridge, end):
    left, right = bridge.left + 0.1, bridge.right - 0.1
    corners = [edge(bridge, end, left), edge(bridge, end, right), edge(bridge, end, right, 1.0), edge(bridge, end, left, 1.0)]
    slab(structure, bridge.masonry, corners, bridge.ground - 1.0, DECK_TOP - bridge.depth)


def face(structure, bridge, side):
    """What shows from the side: edge of the deck, railing, and the walls that hold the bank."""
    b, outward = ((bridge.left, -1), (bridge.right, 1))[side]
    opening = (bridge.left_opening, bridge.right_opening)[side]
    first, last = opening[0] - 0.9, opening[1] + 0.9
    foot, soffit = bridge.ground - 1.0, DECK_TOP - bridge.depth
    structure.add(CONCRETE, box((first, last), (b - outward * 0.3, b + outward * 0.15), (soffit, bridge.parapet)))
    for x, direction in ((opening[0], -1), (opening[1], 1)):
        # The wall follows the bank down, at 2 for 3.
        run = max(0.8, (-0.2 - bridge.ground) * 1.5)
        outline = [(x, foot), (x + direction * run, foot), (x + direction * run, bridge.ground + 0.35), (x + direction * 0.95, bridge.parapet - 0.25), (x, bridge.parapet - 0.25)]
        outline = [(px, b - outward * 0.25, height) for px, height in outline]
        structure.add(bridge.masonry, swept(outline, (0, outward * 0.35, 0)))
    if not bridge.is_open:
        structure.add("tunnel_shade", box((opening[0] - 0.1, opening[1] + 0.1), (b - outward * 0.24, b - outward * 0.12), (foot, soffit + 0.1)), plain=True)
    way = Way([(first - bridge.rail_reach * 0.5, b - outward * 0.05, bridge.parapet), (last + bridge.rail_reach * 0.5, b - outward * 0.05, bridge.parapet)])
    top = 1.05 - min(bridge.parapet, 0.3)
    rail_barrier(structure, way, "galvanised_steel", 0, 0, way.length, 0, (0.15, top / 2 + 0.1, top), 1.5, 0.025, 0.025)


MODELS = {name: rail_bridge(bridge, name) for name, bridge in BRIDGES.items()}
