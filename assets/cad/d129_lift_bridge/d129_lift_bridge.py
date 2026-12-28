"""Lift bridge of road D129 over the Canal du Rhône à Sète at Frontignan, lowered. Sources: REFERENCES.md.

`x` along the road, positive towards the town centre (north), `b` positive towards the railway (east), `h` above sea level.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "road_bridges"))
from deck_shapes import CONCRETE, DARK, ROAD, box, round_bar, swept  # noqa: E402

from structure_shapes import APPEARANCES, ARRISES, Structure, Sweep, prism  # noqa: E402

APPEARANCES.update({
    "tower_render": ("#D8BF9C", 0.0, 0.9),
    "tower_louvre": ("#8E9190", 0.3, 0.6),
    "lift_bridge_steel": ("#5F7480", 0.0, 0.6),
    "lift_bridge_machinery": ("#4A4F52", 0.2, 0.6),
    "barrier_grey": ("#C9CBC8", 0.1, 0.6),
    "barrier_white": ("#E8E7E1", 0.0, 0.5),
    "barrier_red": ("#B3201F", 0.0, 0.5),
    "glass": APPEARANCES["glass"],
})  # fmt: skip
ARRISES.update({"tower_render": 0.02, "lift_bridge_steel": 0.01})
SKEW = 0.6
ROAD_LEVEL = 2.75
HALF_ROAD = 4.0
GIRDER = 5.65
TOWERS = ((7.7, -8.8), (14.2, 6.6), (-5.3, 6.9), (-12.8, -9.2))
TOWER_TOP = 11.1


def skewed(near, far, b):
    return (near + SKEW * b, b), (far + SKEW * b, b)


def slab(structure, material, x_range, b_range, h_range, plain=False):
    (first, second), (third, fourth) = skewed(*x_range, b_range[0]), skewed(*x_range, b_range[1])
    outline = [(*point, h_range[0]) for point in (first, second, fourth, third)]
    structure.add(material, swept(outline, (0, 0, h_range[1] - h_range[0])), plain=plain)


def lift_bridge(level):
    structure = Structure("d129_lift_bridge", level)
    deck(structure)
    for x, b in TOWERS:
        tower(structure, x, b)
    banks(structure)
    if level < 2:
        barriers(structure)
        cabin(structure)
    return structure.assembly()


def deck(structure):
    span = (-9.2, 9.2)
    slab(structure, ROAD, span, (-HALF_ROAD, HALF_ROAD), (ROAD_LEVEL - 0.25, ROAD_LEVEL), plain=True)
    for side in (-1, 1):
        slab(structure, CONCRETE, span, sorted((side * HALF_ROAD, side * GIRDER)), (ROAD_LEVEL - 0.2, ROAD_LEVEL + 0.18))
        # Main girders, which stand above the road as parapets.
        b = side * GIRDER
        slab(structure, "lift_bridge_steel", span, (b - 0.05, b + 0.05), (1.5, ROAD_LEVEL + 1.05), plain=True)
        for low, high in ((1.45, 1.55), (ROAD_LEVEL + 1.0, ROAD_LEVEL + 1.12)):
            slab(structure, "lift_bridge_steel", span, (b - 0.22, b + 0.22), (low, high))
        if structure.level == 0:
            for index in range(16):
                x = span[0] + 0.5 + (span[1] - span[0] - 1.0) * index / 15
                slab(structure, "lift_bridge_steel", (x - 0.02, x + 0.02), (b - 0.2, b + 0.2), (1.55, ROAD_LEVEL + 1.0), plain=True)
            slab(structure, "lift_bridge_steel", span, (b - 0.24, b + 0.24), (ROAD_LEVEL + 0.42, ROAD_LEVEL + 0.5))
    if structure.level < 2:
        for index in range(8):
            x = span[0] + 0.4 + (span[1] - span[0] - 0.8) * index / 7
            slab(structure, DARK, (x - 0.1, x + 0.1), (-GIRDER, GIRDER), (1.6, ROAD_LEVEL - 0.2), plain=True)


def banks(structure):
    """Quay walls under the ends, and the road up to the ground."""
    for side in (-1, 1):
        near, far = sorted((side * 9.3, side * 10.2))
        slab(structure, CONCRETE, (near, far), (-7.2, 7.2), (-1.5, ROAD_LEVEL - 0.05))
        near, far = sorted((side * 9.25, side * 14.0))
        first, second = (ROAD_LEVEL, 2.3) if side > 0 else (2.3, ROAD_LEVEL)
        corners = [(near + SKEW * b, b, height) for b, height in ((-5.4, first), (5.4, first))]
        corners += [(far + SKEW * b, b, height) for b, height in ((5.4, second), (-5.4, second))]
        structure.add(ROAD, swept(corners, (0, 0, -0.5)), plain=True)


def tower(structure, x, b):
    """Eight-sided casing of the counterweight, louvred at the top, with the pulleys on the side of the road."""
    towards = -1 if b > 0 else 1
    half, reach = 1.45, 1.55
    plan = lambda grow: [(x - half - grow, b - towards * (reach - 0.75)), (x - half + 0.75, b - towards * (reach + grow)), (x + half - 0.75, b - towards * (reach + grow)),
                         (x + half + grow, b - towards * (reach - 0.75)), (x + half + grow, b + towards * reach), (x - half - grow, b + towards * reach)]  # fmt: skip
    solid = lambda grow, low, high: Sweep([(*point, low) for point in plan(grow)], (0, 0, high - low), crease=20)
    structure.add("tower_render", solid(0, -0.5, TOWER_TOP - 1.15))
    structure.add("tower_louvre", solid(-0.06, TOWER_TOP - 1.15, TOWER_TOP - 0.1))
    if structure.level == 0:
        for index in range(6):
            low = TOWER_TOP - 1.12 + index * 0.18
            structure.add("tower_louvre", solid(0.05, low, low + 0.09), plain=True)
    structure.add("tower_louvre", solid(0.06, TOWER_TOP - 0.1, TOWER_TOP))
    edge = b + towards * reach
    # Rounded hood over the pulleys, then the frame that guides the deck.
    steps = (8, 4, 2)[structure.level]
    arch = [(edge + towards * 1.15 * math.sin(math.pi / 2 * step / steps), TOWER_TOP - 1.35 + 1.15 * math.cos(math.pi / 2 * step / steps)) for step in range(steps + 1)]
    hood = [(edge, TOWER_TOP - 1.35), *reversed(arch)]
    structure.add("barrier_grey", prism("x", hood, (x - 0.75, x + 0.75)))
    if structure.level < 2:
        structure.add("lift_bridge_machinery", box((x - 0.6, x + 0.6), sorted((edge, edge + towards * 0.95)), (TOWER_TOP - 2.5, TOWER_TOP - 1.35)))
        for along in (-0.6, 0.6):
            structure.add("lift_bridge_machinery", box((x + along - 0.08, x + along + 0.08), sorted((edge + towards * 0.05, edge + towards * 0.3)), (1.5, TOWER_TOP - 2.4)))
        structure.add("lift_bridge_steel", round_bar((x + 1.1, edge + towards * 0.7, 1.5), (x + 1.1, edge + towards * 0.7, 7.6), 0.13, 8))
    if structure.level == 0:
        for along in (-0.25, -0.08, 0.08, 0.25):
            structure.add("lift_bridge_machinery", round_bar((x + along, edge + towards * 0.75, 2.6), (x + along, edge + towards * 0.75, TOWER_TOP - 1.6), 0.03, 5))


def barriers(structure):
    """Four raised arms."""
    for x, b in ((13.2, -5.6), (17.2, 5.0), (-12.6, 5.2), (-17.0, -5.9)):
        structure.add("barrier_grey", box((x - 0.3, x + 0.3), (b - 0.25, b + 0.25), (2.0, 3.3)))
        stripe = 0.45 if structure.level == 0 else 6.2
        height, index = 3.3, 0
        while height < 9.4:
            top = min(height + stripe, 9.5)
            structure.add(("barrier_white", "barrier_red")[index % 2], box((x - 0.05, x + 0.05), (b - 0.04, b + 0.04), (height, top)), plain=True)
            height, index = top, index + 1


def cabin(structure):
    """Of the bridge keeper, on the town side of the railway."""
    x, b = -7.6, 11.2
    structure.add("render_white", box((x - 1.3, x + 1.3), (b - 1.3, b + 1.3), (0.5, 4.2)))
    structure.add("glass", box((x - 1.25, x + 1.25), (b - 1.25, b + 1.25), (4.2, 5.3)))
    for dx in (-1.2, 1.2):
        for db in (-1.2, 1.2):
            structure.add("render_white", box((x + dx - 0.1, x + dx + 0.1), (b + db - 0.1, b + db + 0.1), (4.2, 5.3)))
    structure.add("render_white", box((x - 1.5, x + 1.5), (b - 1.5, b + 1.5), (5.3, 5.5)))


MODELS = {"d129_lift_bridge": lift_bridge}
