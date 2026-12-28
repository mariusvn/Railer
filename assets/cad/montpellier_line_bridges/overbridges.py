"""Bridges over the line between Baillargues and Vic-Mireval, all from the table BRIDGES. Sources: REFERENCES.md.

Same axes as assets/cad/road_bridges: `x` along the track towards Sète, `b` across it, positive to the right, `h`
above the top of the rail. The origin is on track V2, which is the right-hand one.

The train passes under them in a second: right outline, thickness and colours, plain railings, nothing smaller.
"""

import math
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "road_bridges"))
from deck_shapes import CONCRETE, DARK, MARKING, ROAD  # noqa: E402

from structure_shapes import APPEARANCES, Structure, beam, box, loft, round_bar  # noqa: E402

APPEARANCES.update({
    "bridge_railing_red": ("#B5402F", 0.0, 0.55),
    "bridge_railing_grey": ("#A3A8A6", 0.2, 0.55),
    "bridge_pavement": ("#A89F92", 0.0, 0.92),
    "deck_paving": ("#C2BAAB", 0.0, 0.9),
})  # fmt: skip
GREY, RED, BROWN, STEEL, WHITE = "bridge_railing_grey", "bridge_railing_red", "bridge_railing_brown", "galvanised_steel", "painted_steel_white"
# The contact wire of the game is 5.5 m above the rail.
CLEARANCE = 5.72
TRACKS = (-6.5, 2.5)


@dataclass
class Bridge:
    # Edges of the deck: place on the axis of the track, and how much it moves for each metre across.
    left: tuple
    right: tuple
    # Height of the road on the axis, and its slope.
    top: tuple
    ends: tuple
    piers: tuple = ()
    depth: float = 0.9
    # From each edge to the carriageway, and offsets of the lines from the left edge.
    pavements: tuple = (1.2, 1.2)
    lines: tuple = ()
    railing: str = "bars"
    colour: str = GREY
    has_screens: bool = True
    surface: str = ROAD


BRIDGES = {
    "d112_road_bridge": Bridge((-5.66, -0.045), (6.02, -0.042), (7.41, 0.005), (-23.5, 22.5), (-8.2, 6.5), 0.95, (2.4, 1.6), (2.7, 6.0, 9.8)),
    "d24e2_road_bridge": Bridge((-1.2, 0), (3.5, 0), (6.84, 0.006), (-13.0, 9.5), (), 0.75, (0.5, 0.5), (), "wall", CONCRETE, False),
    "pont_de_serane_road_bridge": Bridge((-2.75, 0), (2.16, -0.045), (6.35, 0), (-12.0, 13.0), (), 0.6, (0.4, 0.4), (), "wall", CONCRETE, False),
    "m65e1_road_bridge": Bridge((-17.53, -0.07), (17.19, -0.077), (7.48, -0.039), (-18.0, 17.5), (-8.4, 5.6), 1.1, (3.0, 1.0), (3.4, 7.0, 10.6, 21.0, 24.6, 28.2), "barrier", CONCRETE),
    "auguste_comte_footbridge": Bridge((-3.88, -0.029), (1.47, -0.053), (10.51, 0.032), (-13.0, 15.0), (), 1.0, (0.7, 0.7), (), "bars", BROWN, False, "deck_paving"),
    "antigone_road_bridge": Bridge((-8.81, -0.312), (7.88, -0.25), (7.83, 0.015), (-40.0, 4.0), (-9.5, -24.0), 1.0, (2.0, 4.5), (2.4, 6.0, 9.4), "bars", GREY),
    "vieussens_road_bridge": Bridge((-7.48, 0.35), (7.5, 0.34), (6.4, 0.011), (-12.5, 29.5), (4.6, 17.0), 0.62, (2.0, 2.0), (2.4, 5.4, 8.6), "bars", GREY, False),
    "perronet_road_bridge": Bridge((-9.75, -0.167), (8.5, -0.167), (9.15, 0.027), (-17.5, 19.0), (-7.8, 5.2), 1.2, (2.0, 2.0), (2.4, 5.8, 9.2, 12.6, 15.6), "bars", GREY),
    "payroliers_road_bridge": Bridge((-26.8, -0.72), (3.5, -0.75), (6.9, 0), (-14.0, 13.5), (-7.6, 6.2), 0.9, (2.0, 8.5), (2.4, 6.2, 10.0, 13.6), "bars", GREY),
    "liberte_road_bridge": Bridge((5.3, -0.75), (23.25, -0.83), (7.36, -0.009), (-14.0, 13.5), (-7.6, 6.2), 1.0, (1.6, 2.0), (2.0, 5.6, 9.2, 12.8), "bars", GREY),
    "montels_saint_pierre_road_bridge": Bridge((-2.25, 0), (1.32, -0.036), (7.03, 0.023), (-15.5, 8.0), (), 0.7, (0.35, 0.35), (), "wall", CONCRETE, False),
    "el_alamein_road_bridge": Bridge((-16.61, -0.222), (13.58, -0.428), (7.38, 0.033), (-25.0, 14.0), (-9.0, 6.0), 1.0, (1.8, 1.8), (2.2, 5.6, 9.0, 21.5, 25.0), "rails", RED),
    "gossec_road_bridge": Bridge((-6.35, 0.958), (9.72, 0.97), (7.66, 0.002), (-21.0, 16.5), (-8.4, 5.4), 0.95, (1.3, 1.3), (1.6, 5.2, 5.4, 9.2), "rails", GREY),
    "pont_de_guerre_road_bridge": Bridge((-3.8, -0.031), (2.25, 0), (7.01, 0.025), (-17.5, 12.0), (-7.0, 4.6), 0.75, (0.9, 0.9), ()),
    "castelle_road_bridge": Bridge((-2.9, 0), (2.4, 0), (6.98, 0.036), (-17.0, 12.0), (-7.4, 4.4), 0.75, (0.7, 0.7), ()),
    "maurin_road_bridge": Bridge((-1.75, 0), (1.88, -0.031), (6.35, 0), (-10.5, 7.5), (), 0.6, (0.3, 0.3), (), "wall", CONCRETE, False),
    "m116e1_road_bridge": Bridge((-6.5, 0), (5.75, 0), (8.14, 0.019), (-14.0, 22.5), (6.8,), 1.2, (2.6, 2.6), (2.9, 6.1, 9.4), "bars", GREY),
    "m185_road_bridge": Bridge((-11.58, -0.237), (10.54, -0.214), (7.13, 0), (-17.0, 11.0), (-7.8, 5.2), 0.95, (2.0, 6.5), (2.4, 5.8, 9.3, 14.6), "rails", GREY),
    "d116e3_road_bridge": Bridge((-4.0, 0), (4.5, 0), (6.7, 0.004), (-17.0, 12.5), (-7.2, 4.8), 0.95, (1.3, 1.3), (1.6, 4.25, 6.9)),
    "a9_north_motorway_bridge": Bridge((-43.6, -0.8), (-0.6, -0.8), (7.55, 0.006), (-24.0, 14.5), (-9.5, 6.0), 1.1, (1.0, 1.0), (4.0, 7.6, 11.2, 14.8, 24.0, 27.6, 31.2, 34.8), "barrier", CONCRETE),
    "a709_north_motorway_bridge": Bridge((-0.4, -0.8), (42.3, -0.78), (6.72, 0.01), (-19.0, 13.0), (-9.5, 6.0), 0.95, (1.0, 1.0), (4.0, 7.6, 11.2, 21.0, 24.6, 28.2, 31.8), "barrier", CONCRETE),
    "a709_south_motorway_bridge": Bridge((-18.5, 0.833), (21.62, 0.79), (6.9, -0.002), (-18.5, 4.0), (-8.6,), 1.0, (1.0, 1.0), (3.6, 7.2, 10.8, 14.4, 19.6, 23.2, 26.8), "barrier", CONCRETE),
    "a9_south_motorway_bridge": Bridge((-19.15, 0.603), (20.05, 0.587), (11.08, 0.004), (-46.0, 23.5), (-29.0, -10.5, 7.5), 1.6, (0.8, 0.8), (3.4, 7.0, 10.6, 14.2, 19.6, 23.2, 26.8), "barrier", CONCRETE),
}  # fmt: skip


def edge(line, b):
    return line[0] + line[1] * b


def width_factor(bridge):
    """Length along the track of one metre measured square to the road."""
    return math.sqrt(1 + ((bridge.left[1] + bridge.right[1]) / 2) ** 2)


def at(bridge, offset, b, rise=0.0):
    """Offset in metres from the left edge, or from the right one when negative."""
    along = edge(bridge.left, b) + offset * width_factor(bridge) if offset >= 0 else edge(bridge.right, b) + offset * width_factor(bridge)
    return along, b, bridge.top[0] + bridge.top[1] * b + rise


def strip(bridge, offsets, rises, start, end):
    """Part of the deck of a constant section. `-0.0` is the right edge."""
    first, last = (offset if math.copysign(1, offset) > 0 else offset - 1e-9 for offset in offsets)
    ring = lambda b: [at(bridge, first, b, rises[0]), at(bridge, last, b, rises[0]), at(bridge, last, b, rises[1]), at(bridge, first, b, rises[1])]
    return loft([ring(start), ring(end)])


def spread(start, end, spacing):
    count = max(1, round((end - start) / spacing))
    return [start + (end - start) * index / count for index in range(count + 1)]


def road_bridge(name, bridge):
    def build(level):
        structure = Structure(name, level)
        start, end = bridge.ends
        lowest = min(bridge.top[0] + bridge.top[1] * b for b in TRACKS)
        depth = min(bridge.depth, lowest - CLEARANCE)
        structure.add(CONCRETE, strip(bridge, (0.0, -0.0), (-min(0.35, depth), -0.05), start, end))
        structure.add(bridge.surface, strip(bridge, (0.02, -0.02), (-0.05, 0), start, end), plain=True)
        width = (edge(bridge.right, 0) - edge(bridge.left, 0)) / width_factor(bridge)
        if depth > 0.4:
            beams = max(2, round(width / 2.2)) if level == 0 else 1
            for index in range(beams):
                share = width / beams
                inset = 0.35 if beams > 1 else 0.6
                structure.add(DARK, strip(bridge, (index * share + inset, (index + 1) * share - inset), (-depth, -0.35), start, end), plain=True)
        left, right = bridge.pavements
        for offsets in ((0.0, left), (-right, -0.0)):
            structure.add("bridge_pavement", strip(bridge, offsets, (-0.04, 0.14), start, end))
        for line in bridge.lines if level == 0 else ():
            structure.add(MARKING, strip(bridge, (line - 0.07, line + 0.07), (0.0, 0.012), start, end), plain=True)
        for side in (0, 1):
            guard(structure, bridge, side, start, end)
        supports(structure, bridge, depth)
        return structure

    return build


def guard(structure, bridge, side, start, end):
    """Railing or parapet along one edge, and the screens over the tracks."""
    level, sign = structure.level, 1 if side == 0 else -1
    line = lambda offset: sorted((sign * (offset - 0.03), sign * (offset + 0.03)))
    around = lambda offset, reach: sorted((sign * (offset - reach), sign * (offset + reach)))
    material = bridge.colour
    if bridge.railing in ("wall", "barrier"):
        inner = 0.32 if bridge.railing == "wall" else 0.45
        structure.add(material, strip(bridge, (0.0, inner) if side == 0 else (-inner, -0.0), (0.1, 1.05 if bridge.railing == "wall" else 0.95), start, end))
        if bridge.railing == "barrier" and level < 2:
            structure.add(STEEL, strip(bridge, line(0.2), (1.2, 1.28), start, end), plain=True)
    elif bridge.railing == "rails":
        for rise in (0.45, 0.75, 1.08) if level < 2 else (0.9,):
            structure.add(material, strip(bridge, around(0.25, 0.05), (rise, rise + 0.12), start, end), plain=True)
    else:
        structure.add(material, strip(bridge, line(0.2), (1.12, 1.18), start, end), plain=True)
        structure.add(material, strip(bridge, line(0.2), (0.24, 0.29), start, end), plain=True) if level < 2 else structure.add("steel_mesh", strip(bridge, around(0.2, 0.01), (0.14, 1.12), start, end), plain=True)
    if level < 2 and bridge.railing != "wall":
        stretch = width_factor(bridge)
        for b in spread(start + 0.1, end - 0.1, (2.4 if level == 0 else 5.0) / stretch):
            foot, head = at(bridge, sign * 0.2, b, 0.14), at(bridge, sign * 0.2, b, 1.15)
            structure.add(STEEL if bridge.railing == "barrier" else material, box((foot[0] - 0.04, foot[0] + 0.04), (b - 0.04, b + 0.04), (foot[2], head[2])), plain=True)
        for b in spread(start + 0.1, end - 0.1, 0.3 / stretch) if level == 0 and bridge.railing == "bars" else ():
            foot = at(bridge, sign * 0.2, b, 0.28)
            structure.add(material, round_bar(foot, (foot[0], b, foot[2] + 0.86), 0.011, 3), plain=True)
    if bridge.has_screens:
        low, high = TRACKS[0] - 1.5, TRACKS[1] + 1.5
        structure.add("steel_mesh", strip(bridge, around(0.08, 0.01), (0.9, 2.3), low, high), plain=True)
        for b in spread(low, high, 2.2 if level == 0 else 5.0) if level < 2 else ():
            foot = at(bridge, sign * 0.08, b, 0.0)
            structure.add(material if bridge.railing != "barrier" else STEEL, box((foot[0] - 0.035, foot[0] + 0.035), (b - 0.035, b + 0.035), (foot[2], foot[2] + 2.35)), plain=True)


def supports(structure, bridge, depth):
    """Rows of columns beside the tracks, and walls under both ends."""
    level = structure.level
    for b in bridge.piers:
        low, high, top = edge(bridge.left, b) + 0.7, edge(bridge.right, b) - 0.7, bridge.top[0] + bridge.top[1] * b - depth
        structure.add(CONCRETE, box((low, high), (b - 0.45, b + 0.45), (top - 0.7, top)))
        count = max(2, round((high - low) / 4.5))
        for index in range(count):
            x = low + 0.6 + (high - low - 1.2) * index / (count - 1)
            structure.add(CONCRETE, round_bar((x, b, -1.8), (x, b, top - 0.7), 0.4, (12, 6, 4)[level]))
    for b, inwards in zip(bridge.ends, (1, -1)):
        near = sorted((b, b + inwards * 0.8))
        top = bridge.top[0] + bridge.top[1] * b - depth
        foot = min(top - 2.4, 2.5 if bridge.piers else -1.0)
        structure.add(CONCRETE, loft([[(edge(bridge.left, place) + 0.1, place, foot), (edge(bridge.right, place) - 0.1, place, foot), (edge(bridge.right, place) - 0.1, place, top + 0.02), (edge(bridge.left, place) + 0.1, place, top + 0.02)] for place in near]))


def sablassou_footbridge(level):
    """Footbridge of the tram interchange: white truss box, open above."""
    structure = Structure("sablassou_footbridge", level)
    truss_footbridge(structure, (-2.25, 2.5), (-15.5, 10.5), 7.3, 1.35, WHITE, True)
    return structure


def saint_aunes_footbridge(level):
    """Metal footbridge beside the road D24E2."""
    structure = Structure("saint_aunes_footbridge", level)
    truss_footbridge(structure, (-3.65, -1.45), (-13.5, 9.0), 6.75, 1.25, STEEL, False)
    return structure


def truss_footbridge(structure, x_range, b_range, floor, height, material, has_top):
    (x0, x1), (b0, b1) = x_range, b_range
    level = structure.level
    structure.add("deck_paving", box((x0 + 0.1, x1 - 0.1), b_range, (floor - 0.12, floor)))
    panels = max(4, round((b1 - b0) / 2.6))
    for x in (x0, x1):
        for rise in (-0.25, height):
            structure.add(material, box((x - 0.09, x + 0.09), b_range, (floor + rise - 0.1, floor + rise + 0.1)))
        if level == 2:
            structure.add("steel_mesh", box((x - 0.01, x + 0.01), b_range, (floor - 0.2, floor + height)))
            continue
        structure.add("steel_mesh", box((x - 0.12, x - 0.11) if x == x0 else (x + 0.11, x + 0.12), b_range, (floor, floor + 2.0)), plain=True)
        for index in range(panels + 1):
            b = b0 + (b1 - b0) * index / panels
            structure.add(material, box((x - 0.06, x + 0.06), (b - 0.06, b + 0.06), (floor - 0.2, floor + (2.1 if level == 0 else height))))
            if index < panels:
                after = b0 + (b1 - b0) * (index + 1) / panels
                heights = (floor - 0.2, floor + height) if index % 2 else (floor + height, floor - 0.2)
                structure.add(material, beam((x, b, heights[0]), (x, after, heights[1]), 0.08, 0.08, (1, 0, 0)))
    for index in range(panels + 1 if level < 2 else 0):
        b = b0 + (b1 - b0) * index / panels
        structure.add(material, box((x0, x1), (b - 0.07, b + 0.07), (floor - 0.34, floor - 0.12)))
        if has_top and level == 0 and index < panels:
            # Bracing in a zigzag above the walkway.
            after = b0 + (b1 - b0) * (index + 1) / panels
            sides = (x0, x1) if index % 2 else (x1, x0)
            structure.add(material, beam((sides[0], b, floor + 2.6), (sides[1], after, floor + 2.6), 0.09, 0.09), box((x0, x1), (b - 0.05, b + 0.05), (floor + 2.55, floor + 2.65)))
    if has_top:
        for x in (x0, x1):
            structure.add(material, box((x - 0.07, x + 0.07), b_range, (floor + 2.53, floor + 2.67)))
            for index in range(panels + 1 if level < 2 else 0):
                b = b0 + (b1 - b0) * index / panels
                structure.add(material, box((x - 0.05, x + 0.05), (b - 0.05, b + 0.05), (floor + 2.0, floor + 2.6)))
    for b in b_range:
        structure.add(CONCRETE, box((x0 - 0.2, x1 + 0.2), (b - 0.5, b + 0.5), (0.5, floor - 0.35)))


def citadelle_footbridge(level):
    """Long and slender, high above the line and the avenue beside it."""
    structure = Structure("citadelle_footbridge", level)
    line = lambda b: -0.12 - 0.178 * b
    start, end, top = -19.0, 23.5, 11.83
    ring = lambda b, half, low, high: [(line(b) - half, b, low), (line(b) + half, b, low), (line(b) + half, b, high), (line(b) - half, b, high)]
    structure.add(CONCRETE, loft([ring(start, 1.2, top - 0.5, top), ring(end, 1.2, top - 0.5, top)]))
    for side in (-1, 1):
        shifted = lambda b, half, low, high: [(x + side * 1.12, away, height) for x, away, height in ring(b, half, low, high)]
        structure.add(GREY, loft([shifted(start, 0.03, top + 1.05, top + 1.12), shifted(end, 0.03, top + 1.05, top + 1.12)]))
        structure.add("steel_mesh", loft([shifted(start, 0.01, top + 0.05, top + 1.05), shifted(end, 0.01, top + 0.05, top + 1.05)]), plain=True)
        for b in spread(start, end, 2.0 if level == 0 else 5.0) if level < 2 else ():
            x = line(b) + side * 1.12
            structure.add(GREY, box((x - 0.03, x + 0.03), (b - 0.03, b + 0.03), (top, top + 1.08)))
    for b in (start, 4.6, 12.5, end):
        structure.add(CONCRETE, box((line(b) - 0.8, line(b) + 0.8), (b - 0.35, b + 0.35), (-1.5 if b != start else 6.0, top - 0.5)))
    return structure


def high_speed_flyover(level):
    """Long concrete box over both tracks. The other line crosses its roof at a narrow angle."""
    structure = Structure("high_speed_flyover", level)
    x0, x1, left, right, top = -59.5, 58.5, -10.6, 7.4, 7.2
    structure.add(CONCRETE, box((x0, x1), (left, right), (CLEARANCE + 0.25, top)))
    structure.add("bridge_pavement", box((x0 + 0.3, x1 - 0.3), (left + 0.3, right - 0.3), (top, top + 0.03)))
    if level < 2:
        pitch = 2.0 if level == 0 else 6.0
        for index in range(round((x1 - x0) / pitch)):
            x = x0 + (index + 0.5) * pitch
            structure.add(DARK, box((x - 0.6, x + 0.6), (left + 0.7, right - 0.7), (CLEARANCE, CLEARANCE + 0.25)), plain=True)
    for b in (left, right):
        inner = sorted((b, b + (0.7 if b == left else -0.7)))
        structure.add(CONCRETE, box((x0, x1), inner, (-0.9, CLEARANCE + 0.25)), box((x0, x1), sorted((b, b + (0.3 if b == left else -0.3))), (top, top + 0.45)))
        structure.add(STEEL, box((x0, x1), (b - 0.03, b + 0.03), (top + 1.05, top + 1.1)))
        for index in range(round((x1 - x0) / (3.0 if level == 0 else 9.0)) if level < 2 else 0):
            x = x0 + 0.5 + index * (3.0 if level == 0 else 9.0)
            structure.add(STEEL, box((x - 0.03, x + 0.03), (b - 0.03, b + 0.03), (top + 0.4, top + 1.08)))
        for index in range(10 if level == 0 else 0):
            # Joints of the walls, seen from the train.
            x = x0 + (index + 1) * (x1 - x0) / 11
            face = b + (0.7 if b == left else -0.7)
            structure.add(DARK, box((x - 0.04, x + 0.04), (face - 0.01, face + 0.01), (-0.9, CLEARANCE)), plain=True)
    return structure


def montels_covered_cut(level):
    """Short covered cut under a roundabout and the tram: two walls, a slab, and paving at street level."""
    structure = Structure("montels_covered_cut", level)
    x0, x1, left, right, top = -34.2, 33.2, -7.6, 4.2, 6.98
    structure.add(CONCRETE, box((x0, x1), (left - 0.8, right + 0.8), (CLEARANCE + 0.1, top - 0.1)))
    structure.add(ROAD, box((x0 + 0.3, x1 - 0.3), (-17.5, 11.5), (top - 0.1, top)))
    structure.add(DARK, box((x0 + 0.5, x1 - 0.5), (-17.4, 11.4), (top - 0.5, top - 0.1)))
    for b, out in ((left, -1), (right, 1)):
        structure.add(CONCRETE, box((x0, x1), sorted((b, b + out * 0.8)), (-0.9, CLEARANCE + 0.1)))
    for x, out in ((x0, -1), (x1, 1)):
        face = sorted((x, x + out * 0.35))
        # Portal: wings on both banks, a beam, and a railing above.
        structure.add(CONCRETE, box(face, (-17.5, left), (-0.9, top + 0.25)), box(face, (right, 11.5), (-0.9, top + 0.25)), box(face, (left, right), (CLEARANCE, top + 0.25)))
        structure.add(GREY, box((x - 0.03, x + 0.03), (-17.5, 11.5), (top + 1.2, top + 1.26)))
        if level == 2:
            continue
        structure.add("steel_mesh", box((x - 0.01, x + 0.01), (left - 1, right + 1), (top + 0.25, top + 2.2)))
        for b in spread(-17.4, 11.4, 1.8 if level == 0 else 4.0):
            structure.add(GREY, box((x - 0.035, x + 0.035), (b - 0.035, b + 0.035), (top + 0.2, top + (2.2 if left - 1.2 < b < right + 1.2 else 1.25))))
    if level == 0:
        for index in range(30):
            x = x0 + (index + 0.5) * (x1 - x0) / 30
            structure.add(DARK, box((x - 0.5, x + 0.5), (left, right), (CLEARANCE, CLEARANCE + 0.1)), plain=True)
    return structure


MODELS = {name: road_bridge(name, bridge) for name, bridge in BRIDGES.items()} | {
    "sablassou_footbridge": sablassou_footbridge,
    "saint_aunes_footbridge": saint_aunes_footbridge,
    "citadelle_footbridge": citadelle_footbridge,
    "high_speed_flyover": high_speed_flyover,
    "montels_covered_cut": montels_covered_cut,
}
