"""Rail bridge over the Canal du Rhône à Sète at Frontignan: the two decks of November 2021. Sources: REFERENCES.md.

`x` is measured along the bridge from the middle of the canal span, positive towards Sète, `b` across it, positive
towards the town, `h` from the top of the rail. The tracks are at `b` -2.7 and 2.7.
Piers and abutments are skewed: their `x` grows with `b`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, ARRISES, Structure, arc, rivets, round_bar, swept  # noqa: E402

APPEARANCES.update({"rubble_stone": ("#857C70", 0.0, 0.95)})
ARRISES.update({"rubble_stone": 0.02})
STEEL, CONCRETE, ASHLAR, RUBBLE, RAIL = "painted_steel_white", "concrete", "quay_stone", "rubble_stone", "galvanised_steel"

SKEW = 0.6
HALF_SPAN, END_SPAN = 13.0, 7.8
OUTER_END = HALF_SPAN + END_SPAN
GIRDERS = (-4.95, -0.75, 0.75, 4.95)
EDGE = 6.2
GIRDER_TOP, GIRDER_BOTTOM = 0.3, -1.1
WALKWAY, TROUGH = -0.25, -0.65
PIER_TOP, FOOT = -1.9, -5.6


def skewed(structure, material, x_range, b_range, heights):
    """Block whose ends follow the skew of the canal."""
    (x0, x1), (b0, b1), (low, high) = x_range, b_range, heights
    outline = [(x0 + SKEW * b0, b0), (x1 + SKEW * b0, b0), (x1 + SKEW * b1, b1), (x0 + SKEW * b1, b1)]
    structure.add(material, swept([(x, b, low) for x, b in outline], (0, 0, high - low)))


def canal_span(structure, level):
    span = (-HALF_SPAN + 0.05, HALF_SPAN - 0.05)
    for b in GIRDERS:
        if level == 2:
            skewed(structure, STEEL, span, (b - 0.25, b + 0.25), (GIRDER_BOTTOM, GIRDER_TOP))
            continue
        skewed(structure, STEEL, span, (b - 0.28, b + 0.28), (GIRDER_TOP - 0.05, GIRDER_TOP))
        skewed(structure, STEEL, span, (b - 0.02, b + 0.02), (GIRDER_BOTTOM, GIRDER_TOP))
        skewed(structure, STEEL, span, (b - 0.3, b + 0.3), (GIRDER_BOTTOM - 0.05, GIRDER_BOTTOM))
        if level == 0:
            girder_details(structure, b, span)
    for first, last in (GIRDERS[:2], GIRDERS[2:]):
        skewed(structure, STEEL, span, (first, last), (TROUGH - 0.04, TROUGH))
        if level < 2:
            count = (13, 7)[level]
            for index in range(count):
                x = -HALF_SPAN + 0.6 + index * (2 * HALF_SPAN - 1.2) / (count - 1)
                skewed(structure, STEEL, (x - 0.02, x + 0.02), (first, last), (GIRDER_BOTTOM + 0.2, TROUGH))
                if level == 0:
                    skewed(structure, STEEL, (x - 0.11, x + 0.11), (first, last), (GIRDER_BOTTOM + 0.17, GIRDER_BOTTOM + 0.2))
    for side in (-1, 1):
        walkway = sorted((side * 5.22, side * (EDGE - 0.03)))
        skewed(structure, "zinc", (span[0] + 0.01, span[1] - 0.01), walkway, (WALKWAY - 0.04, WALKWAY))
        if level == 2:
            continue
        skewed(structure, STEEL, span, sorted((side * (EDGE - 0.04), side * EDGE)), (WALKWAY - 0.14, WALKWAY + 0.02))
        if level == 0:
            for x in canal_posts():
                foot = (x, side * 4.96)
                for low, high, reach in ((WALKWAY - 0.12, WALKWAY - 0.04, 1.18), (GIRDER_BOTTOM, WALKWAY - 0.04, 0.24)):
                    at = foot[0] + SKEW * side * 5.5
                    outline = [(at - 0.03, foot[1], low), (at + 0.03, foot[1], low), (at + 0.03, foot[1], high), (at - 0.03, foot[1], high)]
                    structure.add(STEEL, swept(outline, (0, side * reach, 0)))


def girder_details(structure, b, span):
    """Web stiffeners, bolted joints at the thirds of the span, and bearings at both ends."""
    count = 14
    for index in range(count + 1):
        x = span[0] + 0.3 + (span[1] - span[0] - 0.6) * index / count
        for side in (-1, 1):
            skewed(structure, STEEL, (x - 0.008, x + 0.008), sorted((b + side * 0.02, b + side * 0.2)), (GIRDER_BOTTOM, GIRDER_TOP - 0.05))
    for x in (-4.4, 4.4):
        for side in (-1, 1):
            skewed(structure, STEEL, (x - 0.35, x + 0.35), sorted((b + side * 0.02, b + side * 0.034)), (GIRDER_BOTTOM + 0.12, GIRDER_TOP - 0.16))
            for column in (-0.28, -0.18, -0.08, 0.08, 0.18, 0.28):
                foot = (x + column + SKEW * b, b + side * 0.034)
                structure.add(STEEL, *rivets((*foot, GIRDER_BOTTOM + 0.16), (*foot, GIRDER_TOP - 0.2), (0, side, 0), 0.11, 0.018))
    for end in (-1, 1):
        x = end * (HALF_SPAN - 0.45)
        skewed(structure, "painted_steel_dark", (x - 0.22, x + 0.22), (b - 0.22, b + 0.22), (GIRDER_BOTTOM - 0.09, GIRDER_BOTTOM - 0.05))


def canal_posts():
    return [-HALF_SPAN + 0.5 + index * (2 * HALF_SPAN - 1.0) / 17 for index in range(18)]


def end_spans(structure, level):
    for direction in (-1, 1):
        span = sorted((direction * (HALF_SPAN + 0.05), direction * (OUTER_END + 0.6)))
        for side in (-1, 1):
            across = lambda near, far, side=side: sorted((side * near, side * far))
            skewed(structure, CONCRETE, span, across(0.75, 5.7), (TROUGH - 0.35, TROUGH))
            skewed(structure, CONCRETE, span, across(5.7, EDGE), (WALKWAY - 0.5, WALKWAY))
            skewed(structure, CONCRETE, span, across(4.75, 5.7), (TROUGH, WALKWAY - 0.02))
            if level < 2:
                skewed(structure, CONCRETE, span, across(4.75, 5.0), (WALKWAY - 0.02, 0.12))
                skewed(structure, CONCRETE, span, across(0.75, 1.0), (TROUGH, 0.12))
        # Dark plate over the gap between the two slabs.
        skewed(structure, "painted_steel_dark", (span[0] + 0.02, span[1] - 0.02), (-0.76, 0.76), (-0.32, -0.28))
        if level < 2:
            skewed(structure, CONCRETE, sorted((direction * OUTER_END, direction * (OUTER_END + 0.6))), (-0.8, 0.8), (-0.9, 0.1))


def guard_rails(structure, level):
    if level == 2:
        return
    rails = (0.95, 0.55, 0.15) if level == 0 else (0.95, 0.35)
    ends = OUTER_END + 0.5
    posts = canal_posts() + [side * (HALF_SPAN + 0.45 + index * 1.13) for side in (-1, 1) for index in range(8)]
    for side in (-1, 1):
        b = side * (EDGE - 0.02)
        shift = SKEW * b
        for height in rails:
            structure.add(RAIL, round_bar((-ends + shift, b, height), (ends + shift, b, height), 0.024, 10 if level == 0 else 4))
        for x in posts if level == 0 else posts[::3]:
            structure.add(RAIL, round_bar((x + shift, b, WALKWAY - 0.14), (x + shift, b, 0.95), 0.026, 10 if level == 0 else 4))
            if level == 0:
                structure.add(RAIL, round_bar((x + shift, b, WALKWAY - 0.02), (x + shift, b, WALKWAY + 0.02), 0.06, 10))


def pier(structure, direction, level):
    """Old ashlar pier with round noses on the canal side, and the square pier that carries the end span."""
    centre, half = direction * HALF_SPAN, 0.85
    steps = (24, 8, 2)[level]
    slope = (1 + SKEW**2) ** 0.5
    along, normal = (SKEW / slope, 1 / slope), (1 / slope, -SKEW / slope)

    def plan(offset, grow, height):
        reach = 5.75 * slope
        ends = arc((0, reach), half + grow, 0, 180, steps) + arc((0, -reach), half + grow, 180, 360, steps)
        shift = centre - direction * offset
        return [(shift + normal[0] * n + along[0] * s, normal[1] * n + along[1] * s, height) for n, s in ends]

    structure.add(ASHLAR, swept(plan(0.75, 0, FOOT), (0, 0, PIER_TOP - 0.3 - FOOT)))
    structure.add(ASHLAR, swept(plan(0.75, 0.1, PIER_TOP - 0.3), (0, 0, 0.3)))
    back = lambda near, far: sorted((centre + direction * near, centre + direction * far))
    skewed(structure, ASHLAR, back(-0.2, 1.5), (-6.1, 6.1), (FOOT, PIER_TOP + 0.05))
    skewed(structure, CONCRETE, back(-1.75, 0.35), (-6.05, 6.05), (PIER_TOP, PIER_TOP + 0.55))
    skewed(structure, CONCRETE, back(0.35, 1.6), (-6.15, 6.15), (PIER_TOP, TROUGH - 0.35))
    if level < 2:
        for b in GIRDERS:
            skewed(structure, CONCRETE, back(-1.0, -0.2), (b - 0.45, b + 0.45), (PIER_TOP + 0.55, GIRDER_BOTTOM - (0.085 if level == 0 else 0.05)))


def abutment(structure, direction, level):
    back = lambda near, far: sorted((direction * (OUTER_END + near), direction * (OUTER_END + far)))
    skewed(structure, RUBBLE, back(-0.7, 1.0), (-6.1, 6.1), (FOOT, PIER_TOP + 0.05))
    skewed(structure, CONCRETE, back(-0.7, 0.7), (-6.12, 6.12), (PIER_TOP + 0.05, TROUGH - 0.35))
    skewed(structure, CONCRETE, back(0.65, 1.2), (-6.2, 6.2), (PIER_TOP, TROUGH))
    for side in (-1, 1):
        start = direction * (OUTER_END + 0.7) + SKEW * side * 5.9
        wall = lambda x, height: (start + direction * x, side * 6.15, height)
        thickness = (0, -side * 0.6, 0)
        if direction < 0:
            # Towards the station: upright walls up to the platforms.
            structure.add(ASHLAR, swept([wall(0, FOOT), wall(5, FOOT), wall(5, -0.55), wall(0, -0.55)], thickness))
            structure.add(CONCRETE, swept([wall(-0.05, -0.55), wall(5, -0.55), wall(5, 0.1), wall(-0.05, 0.1)], (0, -side * 0.45, 0)))
        else:
            structure.add(RUBBLE, swept([wall(0, FOOT), wall(8, FOOT), wall(8, -4.6), wall(1, -0.75), wall(0, -0.75)], thickness))
            coping = [wall(1.0, -0.75), wall(8.05, -4.63), wall(8.05, -4.2), wall(1.1, -0.35), wall(-0.05, -0.35), wall(-0.05, -0.75)]
            structure.add(CONCRETE, swept([(x, b + side * 0.05, height) for x, b, height in coping], (0, -side * 0.7, 0)))


def bridge(level):
    structure = Structure("frontignan_canal_bridge", level)
    canal_span(structure, level)
    end_spans(structure, level)
    guard_rails(structure, level)
    for direction in (-1, 1):
        pier(structure, direction, level)
        abutment(structure, direction, level)
    return structure.assembly()


MODELS = {"frontignan_canal_bridge": bridge}
