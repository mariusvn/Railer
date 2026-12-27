"""Pont Maréchal Foch, Sète: Scherzer rolling bascule rail bridge of 1932, closed. Sources: REFERENCES.md.

`x` is measured along the bridge from the middle of the leaf, positive towards Sète station, `b` across it,
positive towards the town, `h` from the top of the rail.

The leaf is the moving node `bascule_span`. Its origin is the centre of the rolling circle. To open by an angle,
turn it around +Z and move it by -ROLLING_RADIUS * angle along X.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import (  # noqa: E402
    Structure, arc, beam, box, lattice_post, prism, railing, rivets, round_bar,
)  # fmt: skip

STEEL, DARK = "painted_steel_light_grey", "bare_steel"

PANEL = 5.66
FIRST_NODE = 23.3
NODES = [FIRST_NODE - PANEL * index for index in range(9)]
TIP, HEEL = 29.4, -29.4
TRUSS = 5.5
CHORD_BOTTOM, CHORD_TOP = -1.1, -0.35
TOP_HEIGHT = 17.4
PIVOT = (-29.1, 11.3)
ROLLING_RADIUS = 10.95
TRACK_GIRDER_TOP = PIVOT[1] - ROLLING_RADIUS
RACK_LEVEL = 10.5
TRACK_CENTRES = (-2.35, 2.35)


def top_chord(x):
    """Top of the upper chord, which rises from the tip to the heel."""
    return 6.1 + (FIRST_NODE - x) * 5.0 / (8 * PANEL)


def side_truss(structure, side, level):
    b = side * TRUSS
    add = lambda start, end, width, depth: structure.add(
        STEEL, beam((start[0], b, start[1]), (end[0], b, end[1]), width, depth)
    )
    bottom = (CHORD_BOTTOM + CHORD_TOP) / 2
    tail = (NODES[-1] - 0.6, top_chord(NODES[-1]) - 0.2)
    peak = (-34.5, TOP_HEIGHT - 0.35)
    structure.add(STEEL, box((HEEL, TIP), (b - 0.27, b + 0.27), (CHORD_BOTTOM, CHORD_TOP)))
    add((NODES[0] + 0.3, top_chord(NODES[0]) - 0.3), (tail[0], top_chord(tail[0]) - 0.3), 0.56, 0.6)
    add((tail[0] + 0.2, tail[1] - 0.15), peak, 0.56, 0.6)
    add(peak, (-39.3, TOP_HEIGHT - 0.3), 0.56, 0.6)
    # End post, then the W of the diagonals.
    zigzag = [(TIP - 0.4, bottom), *[(x, bottom if index % 2 else top_chord(x) - 0.4) for index, x in enumerate(NODES)]]
    for index, (start, end) in enumerate(zip(zigzag, zigzag[1:])):
        if level == 0:
            structure.add(STEEL, *lattice_post((start[0], b, start[1]), (end[0], b, end[1]), 0.38, 0.42, 9, 0.12), plain=True)
        else:
            add(start, end, 0.42, 0.42)
    if level < 2:
        for x in NODES:
            add((x, bottom), (x, top_chord(x) - 0.4), 0.4, 0.34)
    # Members of the heel, up to the counterweight.
    add((NODES[-1], top_chord(NODES[-1]) - 0.5), (HEEL + 0.6, 3.6), 0.42, 0.45)
    add((NODES[-1], -0.6), (HEEL + 0.6, 0.9), 0.42, 0.45)
    if level < 2:
        add((-28.4, 14.2), (-28.4, 10.0), 0.5, 0.75)
        add((-28.6, 13.6), (-36.4, 10.2), 0.42, 0.5)
    if level == 0:
        for index, x in enumerate(NODES):
            gusset_heights = (CHORD_TOP - 0.1, 0.75) if index % 2 else (top_chord(x) - 1.35, top_chord(x) - 0.4)
            half = (0.95, 0.5) if index % 2 else (0.5, 0.95)
            outline = [(x - half[0], gusset_heights[0]), (x + half[0], gusset_heights[0]),
                       (x + half[1], gusset_heights[1]), (x - half[1], gusset_heights[1])]  # fmt: skip
            structure.add(STEEL, prism("b", outline, (b - 0.24, b + 0.24)))
            for face in (-1, 1):
                for share in (0.2, 0.5, 0.8):
                    height = gusset_heights[0] + share * (gusset_heights[1] - gusset_heights[0])
                    reach = half[0] + share * (half[1] - half[0]) - 0.07
                    row = ((x - reach, b + face * 0.24, height), (x + reach, b + face * 0.24, height))
                    structure.add(STEEL, *rivets(*row, (0, face, 0), 0.16, 0.022))
        # Rivets along both flanges of the lower chord.
        for face in (-1, 1):
            for height in (CHORD_BOTTOM + 0.08, CHORD_TOP - 0.08):
                structure.add(STEEL, *rivets((HEEL, b + face * 0.27, height), (TIP, b + face * 0.27, height), (0, face, 0), 0.24, 0.02))
        walkway = b + side * 0.75
        structure.add("concrete", box((HEEL + 1, TIP - 0.5), (walkway - 0.45, walkway + 0.45), (-0.42, -0.35)))
        edge = b + side * 1.15
        structure.add(STEEL, *railing([(TIP - 0.5, edge, -0.35), (HEEL + 1.5, edge, -0.35)], spacing=2.83))


def rolling_segment(structure, side, level):
    """Curved girder on which the leaf rolls."""
    b = side * TRUSS
    steps = (48, 12, 4)[level]
    rim = arc(PIVOT, ROLLING_RADIUS, 186, 279, steps)
    web = arc(PIVOT, ROLLING_RADIUS - 0.1, 187, 278, steps)
    inner = arc(PIVOT, ROLLING_RADIUS - 2.9, 278, 192, steps)
    structure.add(STEEL, prism("b", web + inner, (b - 0.12, b + 0.12)))
    tread = rim + arc(PIVOT, ROLLING_RADIUS - 0.22, 279, 186, steps)
    structure.add(DARK, prism("b", tread, (b - 0.5, b + 0.5)), smooth=True)
    structure.add(STEEL, prism("b", [(-27.4, -0.2), (-27.4, 1.6), (-28.4, 4.4), (-30.6, 4.4), (-30.6, 0.5), (-29.0, -0.2)],
                               (b - 0.2, b + 0.2)))  # fmt: skip
    if level == 2:
        return
    for angle in (200, 235, 268):
        inside, outside = (arc(PIVOT, radius, angle, angle, 1)[0] for radius in (0.6, ROLLING_RADIUS - 2.6))
        structure.add(STEEL, beam((inside[0], b, inside[1]), (outside[0], b, outside[1]), 0.4, 0.5))
    if level == 0:
        flange = arc(PIVOT, ROLLING_RADIUS - 2.8, 192, 279, steps) + arc(PIVOT, ROLLING_RADIUS - 2.95, 279, 192, steps)
        structure.add(STEEL, prism("b", flange, (b - 0.3, b + 0.3)), smooth=True)
        for index in range(12):
            angle = 190 + 7.6 * index
            near, far = (arc(PIVOT, radius, angle, angle, 1)[0] for radius in (ROLLING_RADIUS - 2.85, ROLLING_RADIUS - 0.2))
            structure.add(STEEL, beam((near[0], b, near[1]), (far[0], b, far[1]), 0.7, 0.05))
    gear = pinion() if level == 0 else arc(PIVOT, 0.95, 0, 340, 7)
    structure.add("painted_steel_dark", prism("b", gear, sorted((b + side * 0.75, b + side * 1.0))))
    structure.add("painted_steel_dark", round_bar((*PIVOT[:1], 0, PIVOT[1]), (PIVOT[0], b + side * 1.4, PIVOT[1]), 0.16, 20 if level == 0 else 6))


def pinion():
    """Outline of the gear wheel that climbs the rack."""
    teeth = 18
    return [point for tooth in range(teeth) for share, radius in ((0.0, 0.86), (0.42, 0.86), (0.55, 0.99), (0.82, 0.99))
            for point in arc(PIVOT, radius, 360 * (tooth + share) / teeth, 360 * (tooth + share) / teeth, 1)[:1]]  # fmt: skip


def counterweight(structure, level):
    outline = [(-34.3, 17.15), (-39.5, 17.15), (-39.2, 10.7), (-36.2, 10.7)]
    structure.add(STEEL, prism("b", outline, (-6.2, 6.2)))
    if level == 2:
        return
    structure.add("roof_sheet", prism("b", [(-34.4, 17.15), (-34.9, 17.5), (-39.3, 17.55), (-39.55, 17.15)], (-5.9, 5.9)))
    if level:
        return
    # Ribs on the four faces.
    east = lambda h: -34.3 - (17.15 - h) * 1.9 / 6.45
    for b in (-4.6, -3.9, -1.2, -0.5, 0.5, 1.2, 3.9, 4.6):
        structure.add(STEEL, beam((east(11.6), b, 11.6), (east(15.8), b, 15.8), 0.09, 0.14))
        structure.add(STEEL, beam((-39.27, b, 11.6), (-39.45, b, 15.8), 0.09, 0.14))
    for side in (-1, 1):
        for h in (11.6, 13.0, 14.4, 15.8):
            structure.add(STEEL, box((east(h) - 0.1, -39.25)[::-1], sorted((side * 6.18, side * 6.25)), (h - 0.09, h + 0.09)))


def cross_members(structure, level):
    """Portal, lateral bracing, floor and machinery between the two trusses."""
    across = (-TRUSS, TRUSS)
    x, top = NODES[0], top_chord(NODES[0])
    structure.add(STEEL, box((x - 0.15, x + 0.15), across, (top - 1.25, top - 0.05)))
    for side in (-1, 1):
        structure.add(STEEL, beam((x, side * TRUSS, top - 2.4), (x, side * (TRUSS - 1.3), top - 1.1), 0.25, 0.25, (1, 0, 0)))
    if level < 2:
        for index, node in enumerate(NODES[1:], 1):
            height = top_chord(node) - 0.35
            if level == 0 or index % 2 == 0:
                structure.add(STEEL, box((node - 0.14, node + 0.14), across, (height - 0.25, height + 0.15)))
        for index, (start, end) in enumerate(zip(NODES, NODES[1:])):
            low, high = top_chord(start) - 0.3, top_chord(end) - 0.3
            for side in (-1, 1):
                ends = (0, side * TRUSS) if index % 2 else (side * TRUSS, 0)
                structure.add(STEEL, beam((start, ends[0], low), (end, ends[1], high), 0.16, 0.12))
            if level == 0:
                structure.add(STEEL, beam((start, 0, low), (end, 0, high), 0.14, 0.12))
    if level == 0:
        for node in NODES[1:]:
            height = top_chord(node) - 0.6
            for side in (-1, 1):
                structure.add(STEEL, beam((node, side * TRUSS, height - 1.5), (node, side * (TRUSS - 1.5), height), 0.14, 0.14, (1, 0, 0)))
        for height in (5.6, 8.2, 10.4):
            structure.add(STEEL, box((-36.5, -36.1), across, (height - 0.2, height + 0.2)))
    for end in ((-28.9, -28.4), (-37.0, -36.6)):
        structure.add(STEEL, box(end, across, (9.7, 10.4)))
    # Floor: beams at each node, stringers under each rail.
    beams = [TIP - 0.4, *NODES, HEEL + 0.4]
    for node in beams if level < 2 else beams[::3]:
        structure.add(STEEL, box((node - 0.15, node + 0.15), across, (CHORD_BOTTOM + 0.02, CHORD_TOP - 0.1)))
    for centre in TRACK_CENTRES:
        if level == 2:
            structure.add(DARK, box((HEEL, TIP), (centre - 1.0, centre + 1.0), (-0.6, -0.36)))
            continue
        for rail in (-0.75, 0.75):
            structure.add(DARK, box((HEEL, TIP), (centre + rail - 0.16, centre + rail + 0.16), (-0.8, -0.35)))
    if level < 2:
        structure.add("concrete", box((HEEL, TIP), (-0.75, 0.75), (-0.42, -0.36)))
        # Machinery platform and its housing.
        structure.add(STEEL, box((-28.6, -24.6), (-4.9, 4.9), (9.75, 9.95)))
        structure.add(STEEL, box((-28.2, -26.0), (-3.6, 3.6), (9.95, 11.7)))
    if level == 0:
        corners = [(-28.5, -4.9, 9.95), (-24.6, -4.9, 9.95), (-24.6, 4.9, 9.95), (-28.5, 4.9, 9.95)]
        structure.add(STEEL, *railing(corners, spacing=1.3))


def bascule_span(level):
    span = Structure("bascule_span", level)
    for side in (-1, 1):
        side_truss(span, side, level)
        rolling_segment(span, side, level)
    counterweight(span, level)
    cross_members(span, level)
    return span.assembly(origin=(PIVOT[0], 0, PIVOT[1]))


def rack_platforms(structure, level):
    """Fixed girders on both sides of the leaf, which carry the racks."""
    x_range = (-43.6, -26.1)
    for side in (-1, 1):
        b = side * 7.4
        structure.add(STEEL, box(x_range, (b - 0.65, b + 0.65), (RACK_LEVEL - 0.1, RACK_LEVEL)))
        structure.add(STEEL, box(x_range, (b - 0.2, b + 0.2), (RACK_LEVEL - 0.65, RACK_LEVEL - 0.1)))
        for x in (-29.4, -43.2):
            if level == 0:
                structure.add(STEEL, *lattice_post((x, b, 0.3), (x, b, RACK_LEVEL - 0.6), 0.9, 0.35, 9), plain=True)
            else:
                structure.add(STEEL, box((x - 0.18, x + 0.18), (b - 0.45, b + 0.45), (0.3, RACK_LEVEL - 0.6)))
        # Free-standing lattice mast of the overhead line.
        mast = ((-31.7, side * 8.6, 0.2), (-31.7, side * 8.6, 13.6))
        structure.add(STEEL, *lattice_post(*mast, 0.55, 0.45, 18, 0.07) if level == 0 else [beam(*mast, 0.4, 0.4)])
        if level < 2:
            structure.add(STEEL, beam((-32.0, b, 0.3), (-37.0, b, RACK_LEVEL - 0.6), 0.35, 0.35))
            outer = b + side * 0.6
            line = [(x_range[0], outer, RACK_LEVEL), (x_range[1], outer, RACK_LEVEL)]
            structure.add(STEEL, *railing(line, spacing=1.6 if level == 0 else 0))


def control_cabin(structure, level):
    """Two-storey cabin on the lagoon side, with its outside stairs."""
    x_range, b_range = (-39.2, -33.0), (-12.4, -8.9)
    (x0, x1), (b0, b1) = x_range, b_range
    structure.add("brick", box((x0 + 0.05, x1 - 0.05), (b0 + 0.05, b1 - 0.05), (0, 7.9)))
    structure.add("concrete", box((x0 - 0.35, x1 + 0.35), (b0 - 0.35, b1 + 0.35), (7.9, 8.1)))
    if level == 2:
        return
    for x in (x0, x1 - 0.35):
        for b in (b0, b1 - 0.35):
            structure.add("concrete", box((x, x + 0.35), (b, b + 0.35), (0, 7.9)))
    structure.add("concrete", box((x0 - 0.05, x1 + 0.05), (b0 - 0.05, b1 + 0.05), (4.7, 5.0)))
    for start, end in ((x0 + 0.6, x0 + 2.4), (x0 + 2.8, x0 + 3.8), (x0 + 4.2, x1 - 0.6)):
        structure.add("window_dark", box((start, end), (b0 - 0.02, b0 + 0.2), (6.0, 7.4)))
    structure.add("window_dark", box((x1 - 0.2, x1 + 0.02), (b0 + 0.6, b1 - 0.6), (6.0, 7.4)))
    # Stairs along the canal face.
    outside = b0 - 0.55
    structure.add("concrete", box((x1 - 2.6, x1), (b0 - 1.1, b0), (4.75, 5.0)))
    foot, head = (x0 - 3.2, outside, 0.4), (x1 - 2.6, outside, 4.9)
    structure.add("concrete", beam(foot, head, 1.1, 0.3))
    if level == 0:
        edge = b0 - 1.05
        line = [(foot[0], edge, 0.5), (head[0], edge, 5.0), (x1, edge, 5.0), (x1, b0, 5.0)]
        structure.add(STEEL, *railing(line, spacing=0.4))
        structure.add(STEEL, *railing([(x0 - 0.3, b0 - 0.3, 8.1), (x1 + 0.3, b0 - 0.3, 8.1), (x1 + 0.3, b1 + 0.3, 8.1)], spacing=0.5))


def catenary_towers(structure, level):
    """Portal on the station bank that anchors the overhead line, with its raking legs."""
    x, half_depth = 31.4, 0.65
    for side in (-1, 1):
        inner, outer = side * 6.9, side * 8.3
        middle = (inner + outer) / 2
        across = sorted((inner, outer))
        structure.add(STEEL, box((x - half_depth, x + half_depth), across, (2.3, 4.7)))
        if level < 2:
            for offset in (-half_depth, half_depth):
                structure.add(STEEL, *lattice_post((x + offset, middle, 4.7), (x + offset, middle, 8.9), 1.4, 0.18, 5, 0.18), plain=True)
                structure.add(STEEL, *lattice_post((x + offset, middle, 0.1), (x + offset, middle, 2.3), 1.4, 0.18, 2, 0.18), plain=True)
            for height in (5.55, 6.4, 7.2, 8.05, 8.85):
                for offset in (-half_depth, half_depth):
                    structure.add(STEEL, box((x + offset - 0.1, x + offset + 0.1), across, (height - 0.09, height + 0.09)))
                for b in (inner, outer):
                    structure.add(STEEL, box((x - half_depth, x + half_depth), (b - 0.06, b + 0.06), (height - 0.08, height + 0.08)))
        else:
            for offset in (-half_depth, half_depth):
                for b in (inner, outer):
                    structure.add(STEEL, box((x + offset - 0.08, x + offset + 0.08), (b - 0.08, b + 0.08), (0.1, 8.9)))
            for height in (6.8, 8.8):
                structure.add(STEEL, box((x - half_depth, x + half_depth), across, (height - 0.1, height + 0.1)))
        for b in (inner, outer):
            structure.add(STEEL, beam((x + half_depth, b, 8.0), (x + 6.2, b, 0.1), 0.24, 0.32))
            if level < 2:
                structure.add(STEEL, beam((x + half_depth, b, 3.4), (x + 4.2, b, 0.1), 0.24, 0.5))
                gusset = [(x + half_depth, 2.1), (x + half_depth + 1.7, 2.1), (x + half_depth, 4.7)]
                structure.add(STEEL, prism("b", gusset, (b - 0.06, b + 0.06)))
                for run in (1.4, 2.5, 3.6):
                    high, low = (8.0 - 7.9 * run / 5.55, max(0.1, 3.4 - 3.3 * run / 3.55))
                    structure.add(STEEL, box((x + half_depth + run - 0.06, x + half_depth + run + 0.06), (b - 0.06, b + 0.06), (low, high)))
        if level < 2:
            for step in range(1, 6):
                share = step / 6
                point = (x + half_depth + 5.55 * share, 8.0 - 7.9 * share)
                structure.add(STEEL, box((point[0] - 0.06, point[0] + 0.06), across, (point[1] - 0.06, point[1] + 0.06)))
        structure.add(STEEL, beam((x, side * 6.9, 4.0), (x, side * 5.5, 5.4), 0.6, 0.3, (1, 0, 0)))
    for low, high in ((5.2, 5.5), (6.15, 6.45)):
        structure.add(STEEL, box((x - 0.4, x + 0.4), (-6.9, 6.9), (low, high)))
    count = 10 if level < 2 else 0
    for index in range(1, count):
        b = -6.9 + 13.8 * index / count
        structure.add(STEEL, box((x - 0.3, x + 0.3), (b - 0.12, b + 0.12), (5.5, 6.15)))


def west_portal(structure, level):
    """Lattice portal that carries the overhead line behind the bridge."""
    x, legs, top = -52.4, (-9.4, 7.0), 8.4
    if level:
        for b in legs:
            structure.add(STEEL, box((x - 0.2, x + 0.2), (b - 0.3, b + 0.3), (0, top)))
        structure.add(STEEL, box((x - 0.2, x + 0.2), legs, (top - 1.0, top)))
        return
    for b in legs:
        structure.add(STEEL, *lattice_post((x, b, 0), (x, b, top), 0.7, 0.5, 9), plain=True)
    for height in (top - 0.9, top):
        structure.add(STEEL, box((x - 0.25, x + 0.25), legs, (height - 0.06, height + 0.06)))
    panels = 14
    for index in range(panels):
        start, end = (legs[0] + (legs[1] - legs[0]) * (index + step) / panels for step in (0, 1))
        heights = (top - 0.9, top) if index % 2 else (top, top - 0.9)
        structure.add(STEEL, beam((x, start, heights[0]), (x, end, heights[1]), 0.07, 0.07, (1, 0, 0)))


def abutments(structure, level):
    """Masonry of both banks. The middle stays low, for the ballast that the engine generates."""
    bed, track_bed = -5.0, -0.85
    west, east = (-48.0, -29.6), (29.6, 34.0)
    structure.add("quay_stone", box(west, (-4.6, 4.6), (bed, track_bed)))
    structure.add("quay_stone", box(west, (-12.9, -4.6), (bed, 0.2)), box(west, (4.6, 9.0), (bed, 0.2)))
    structure.add("quay_stone", box((-29.6, -22.0), (0.5, 9.0), (bed, -1.6)), box((-29.6, -23.5), (6.9, 9.0), (-1.6, 0.2)))
    structure.add("quay_stone", box(east, (-4.6, 4.6), (bed, track_bed)))
    structure.add("quay_stone", box(east, (-10.0, -4.6), (bed, 0.2)), box(east, (4.6, 9.0), (bed, 0.2)))
    structure.add("quay_stone", box((25.5, 29.6), (-7.5, 7.5), (bed, -1.55)))
    for x in (28.6,):
        for b in (-TRUSS, TRUSS):
            structure.add(DARK, box((x - 0.4, x + 0.4), (b - 0.35, b + 0.35), (-1.55, CHORD_BOTTOM)))
    if level < 2:
        # Coping, and the girders on which the segments roll.
        structure.add("concrete", box(west, (-13.0, -12.4), (0.2, 0.32)))
    for side in (-1, 1):
        structure.add(DARK, box((-44.0, -28.2), (side * TRUSS - 0.55, side * TRUSS + 0.55), (0.0, TRACK_GIRDER_TOP)))


def bridge(level):
    structure = Structure("foch_bridge", level)
    rack_platforms(structure, level)
    control_cabin(structure, level)
    catenary_towers(structure, level)
    west_portal(structure, level)
    abutments(structure, level)
    return structure.assembly(bascule_span(level))


MODELS = {"foch_bridge": bridge}
