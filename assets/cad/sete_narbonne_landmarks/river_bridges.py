"""Rail bridges over the Hérault at Agde, the Orb at Béziers and the Aude at Coursan. Sources and confidence: REFERENCES.md.

`x` along the line towards Sète, `b` to its right, 0 midway between the two tracks. `h` 0 is the top of the rail.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station", "road_bridges", "rail_bridges")]
from rail_bridges import DECK_TOP  # noqa: E402
from structure_document import publish  # noqa: E402
from structure_shapes import APPEARANCES, ARRISES, Structure, arc, beam, box, polyhedron, prism  # noqa: E402

APPEARANCES.update({
    "viaduct_stone": ("#B3A78F", 0.0, 0.95),
    "arch_stone": ("#C2B79E", 0.0, 0.93),
    "bridge_steel_green": ("#7C9A80", 0.0, 0.6),
    "bridge_steel_rust": ("#8C6A55", 0.0, 0.8),
    "bridge_decking": ("#A7ACA4", 0.3, 0.6),
})  # fmt: skip
ARRISES.update({"viaduct_stone": 0.03, "arch_stone": 0.02})
STONE, DRESSED = "viaduct_stone", "arch_stone"


def rounded_pier(x, half_x, half_b, nose, steps):
    """Plan of a pier with a half-round nose at both ends."""
    right = [(x + half_x * math.cos(angle), half_b + nose * math.sin(angle)) for angle in (math.pi * step / steps for step in range(steps + 1))]
    return right + [(2 * x - px, -b) for px, b in right]


def rivet_line(x_range, b, height, side, spacing, radius):
    """Low five-sided heads on a web."""
    count = round((x_range[1] - x_range[0]) / spacing)
    solids = []
    for index in range(count):
        x = x_range[0] + (x_range[1] - x_range[0]) * (index + 0.5) / count
        foot = [(across, b, up) for across, up in arc((x, height), radius, 0, 288, 4)]
        top = (x, b + side * radius * 0.75, height)
        solids.append(polyhedron([foot, *([foot[corner - 1], foot[corner], top] for corner in range(5))], 180))
    return solids


def railing(structure, material, x_range, b, foot, height, spacing, crossed=False):
    level = structure.level
    for share in (1.0, 0.52) if not crossed else (1.0, 0.08):
        structure.add(material, box(x_range, (b - 0.03, b + 0.03), (foot + height * share - 0.03, foot + height * share + 0.03)), plain=True)
    if level == 2:
        return
    count = round((x_range[1] - x_range[0]) / (spacing if level == 0 else spacing * 3))
    step = (x_range[1] - x_range[0]) / count
    for index in range(count + 1):
        x = x_range[0] + step * index
        structure.add(material, box((x - 0.03, x + 0.03), (b - 0.03, b + 0.03), (foot, foot + height)), plain=True)
        if crossed and level == 0 and index < count:
            low, high, middle = foot + height * 0.08, foot + height, foot + height * 0.54
            for start, end in (((x, middle), (x + step / 3, low)), ((x, middle), (x + step / 3, high)), ((x + step, middle), (x + step * 2 / 3, low)), ((x + step, middle), (x + step * 2 / 3, high))):
                structure.add(material, beam((start[0], b, start[1]), (end[0], b, end[1]), 0.035, 0.02, (0, 1, 0)), plain=True)


def herault_rail_bridge(level):
    """Seven spans of green plate girders with a corrugated deck and outer footways, on old round-nosed stone piers."""
    structure = Structure("herault_rail_bridge", level)
    span, first, last, half, bed = 18.6, -74.4, 55.8, 5.9, -8.6
    green, rust = "bridge_steel_green", "bridge_steel_rust"
    girder, bottom = 3.75, -1.75
    joint = 0.06
    # Deck: plates under the ballast, held between the girders.
    structure.add("bridge_decking", box((first, last), (-girder, girder), (DECK_TOP - 0.12, DECK_TOP)), plain=True)
    count = round((last - first) / 0.62) if level == 0 else 0
    for index in range(count):
        x = first + (last - first) * (index + 0.5) / count
        structure.add("bridge_decking", prism("b", [(x - 0.22, DECK_TOP - 0.12), (x + 0.22, DECK_TOP - 0.12), (x + 0.12, DECK_TOP - 0.42), (x - 0.12, DECK_TOP - 0.42)], (-girder, girder)), plain=True)
    for number in range(7):
        x0, x1 = first + span * number + joint, first + span * (number + 1) - joint
        for side in (-1, 1):
            b = side * girder
            structure.add(green, box((x0, x1), (b - 0.02, b + 0.02), (bottom, -0.25)), plain=True)
            for height in (bottom, -0.25):
                structure.add(green, box((x0, x1), (b - 0.22, b + 0.22), (height - 0.03, height + 0.03)))
            # Edge beam of the footway, whose top is rusty.
            edge = side * half
            structure.add(green, box((x0, x1), sorted((edge, edge - side * 0.1)), (-0.78, -0.36)))
            structure.add(rust, box((x0, x1), sorted((edge + side * 0.04, edge - side * 0.18)), (-0.36, -0.32)), plain=True)
            structure.add("steel_mesh" if level == 0 else "bridge_decking", box((x0, x1), sorted((b + side * 0.05, edge - side * 0.1)), (-0.38, -0.34)), plain=True)
            stiffeners = {0: 12, 1: 4, 2: 0}[level]
            for index in range(stiffeners + 1 if stiffeners else 0):
                x = x0 + 0.1 + (x1 - x0 - 0.2) * index / stiffeners
                structure.add(green, box((x - 0.015, x + 0.015), (b - 0.17, b + 0.17), (bottom, -0.25)), plain=True)
                if index % 2 == 0:
                    structure.add(green, prism("x", [(b, -1.25), (edge, -0.72), (edge, -0.4), (b, -0.4)], (x - 0.035, x + 0.035)), plain=True)
            if level == 0:
                for height in (bottom + 0.1, -0.35):
                    structure.add(green, *rivet_line((x0, x1), b + side * 0.02, height, side, 0.4, 0.024), plain=True)
        if level == 0:
            for index in range(5):
                x = x0 + (x1 - x0) * index / 4
                structure.add(green, box((x - 0.06, x + 0.06), (-girder, girder), (-1.5, DECK_TOP - 0.42)), plain=True)
    for side in (-1, 1):
        railing(structure, rust, (first, last), side * (half - 0.05), -0.32, 1.25, 1.55, crossed=True)
    steps = (10, 6, 3)[level]
    for number in range(1, 7):
        x = first + span * number
        structure.add(STONE, prism("h", rounded_pier(x, 1.25, 4.7, 1.25, steps), (bed, -2.35)))
        structure.add(DRESSED, prism("h", rounded_pier(x, 1.42, 4.75, 1.42, steps), (-2.35, -2.0)))
        structure.add(DRESSED, prism("h", rounded_pier(x, 1.65, 4.9, 1.6, steps), (bed, -4.35)))
        if level == 0:
            # Dressed blocks where the straight faces meet the noses.
            for row in range(5):
                low = -4.35 + row * 0.4
                reach = 0.85 if row % 2 else 0.5
                for end in (-1, 1):
                    for side in (-1, 1):
                        structure.add(DRESSED, box(sorted((x + end * 1.2, x + end * 1.3)), sorted((side * 4.7, side * (4.7 - reach))), (low + 0.01, low + 0.39)))
        for side in (-1, 1):
            structure.add("bridge_steel_rust", box((x - 0.7, x + 0.7), (side * girder - 0.3, side * girder + 0.3), (-2.0, bottom - 0.03)))
    for x, out in ((first, -1), (last, 1)):
        structure.add(STONE, box(sorted((x - out * 1.2, x + out * 4.0)), (-half + 0.3, half - 0.3), (bed, -1.98)))
        structure.add(STONE, box(sorted((x + out * 0.05, x + out * 4.0)), (-half + 0.3, half - 0.3), (-1.98, DECK_TOP)))
        for side in (-1, 1):
            structure.add(STONE, box(sorted((x + out * 0.05, x + out * 4.0)), sorted((side * (half - 0.3), side * (half - 0.9))), (DECK_TOP, 0.05)))
            structure.add(DRESSED, box(sorted((x - out * 0.02, x + out * 4.1)), sorted((side * (half - 0.2), side * (half - 1.0))), (0.05, 0.25)))
    return structure


def under_arch(start, end, crown, rise, steps):
    """Underside of a segmental arch, from left to right. A half circle when the rise is half the span."""
    half = (end - start) / 2
    size = (half**2 + rise**2) / (2 * rise)
    reach = math.degrees(math.asin(min(1, half / size)))
    return arc(((start + end) / 2, crown - size), size, 90 + reach, 90 - reach, steps)


def masonry_bridge(structure, x_range, half, arches, bed, ring, cornice):
    """Two faces with their arches and a lower fill between them. Arches: (start, end, crown, rise, foot of its openings)."""
    level = structure.level
    steps = (18, 9, 4)[level]
    top = -0.3
    lower = []
    for start, end, crown, rise, _ in arches:
        curve = under_arch(start, end, crown, rise, steps)
        lower += [(start, bed), *([] if abs(curve[0][1] - bed) < 0.01 else curve), (end, bed)]
    faces = [(x_range[0], bed), *lower, (x_range[1], bed)]
    for b_range, height in (((-half, -half + 0.75), top), ((half - 0.75, half), top), ((-half + 0.75, half - 0.75), DECK_TOP)):
        structure.add(STONE, prism("b", [*faces, (x_range[1], height), (x_range[0], height)], b_range), plain=True)
    for side in (-1, 1):
        face = side * half
        for start, end, crown, rise, _ in arches:
            inner = under_arch(start, end, crown, rise, steps)
            outer = under_arch(start - ring * 0.75, end + ring * 0.75, crown + ring, rise + ring * 0.55, steps)
            if level < 2:
                structure.add(DRESSED, prism("b", inner + outer[::-1], sorted((face - side * 0.02, face + side * 0.08))), plain=True)
            if level == 0:
                # Joints of the arch stones.
                for index in range(1, 2 * steps):
                    share = index / (2 * steps)
                    place = share * steps
                    near, far = int(place), min(int(place) + 1, steps)
                    mix = lambda line: tuple(line[near][k] + (line[far][k] - line[near][k]) * (place - near) for k in (0, 1))
                    (x0, h0), (x1, h1) = mix(inner), mix(outer)
                    structure.add("grey_stone", beam((x0, face + side * 0.078, h0), (x1, face + side * 0.078, h1), 0.03, 0.012, (1, 0, 0)), plain=True)
        structure.add(DRESSED, box(x_range, sorted((face - side * 0.75, face + side * cornice)), (top, top + 0.28)))
        if level == 0:
            count = round((x_range[1] - x_range[0]) / 1.05)
            for index in range(count):
                x = x_range[0] + (x_range[1] - x_range[0]) * (index + 0.5) / count
                structure.add(DRESSED, box((x - 0.14, x + 0.14), sorted((face, face + side * (cornice - 0.06))), (top - 0.26, top)), plain=True)


def cutwater(structure, x, half_x, half, springing, bed, reach, steps):
    """Pier foot with half-round noses and stone caps, under the springing."""
    structure.add(STONE, prism("h", rounded_pier(x, half_x + 0.12, half, reach, steps), (bed, springing)))
    structure.add(DRESSED, prism("h", rounded_pier(x, half_x + 0.3, half, reach + 0.18, steps), (springing, springing + 0.32)))
    if structure.level < 2:
        structure.add(DRESSED, prism("h", rounded_pier(x, half_x * 0.75, half, reach * 0.7, steps), (springing + 0.32, springing + 0.72)))


def orb_rail_bridge(level):
    """Five wide flat arches on stone piers, then two round arches over the quay road on the town side."""
    structure = Structure("orb_rail_bridge", level)
    pitch, pier, bed, half = 23.5, 1.7, -11.2, 4.5
    piers = [pitch * index for index in (-2, -1, 0, 1)]
    edges = [-70.5 + 0.2, *piers, 47.0]
    arches = [(start + pier, end - pier, -1.75, 3.0, bed) for start, end in zip(edges, edges[1:])]
    arches += [(49.6, 54.8, -2.15, 2.6, bed), (56.4, 61.6, -2.15, 2.6, bed)]
    masonry_bridge(structure, (-75.5, 66.5), half, arches, bed, 0.75, 0.38)
    steps = (10, 6, 3)[level]
    for x in piers:
        cutwater(structure, x, pier, half, -4.75, bed, 1.75, steps)
    for x, out in ((edges[0], -1), (edges[-1], 1)):
        for side in (-1, 1):
            structure.add(DRESSED, box((x - pier, x + pier), sorted((side * half, side * (half + 0.35))), (bed, -0.3)))
    for side in (-1, 1):
        railing(structure, "bridge_steel_rust", (-75.5, 66.5), side * (half + 0.2), -0.02, 1.05, 2.0)
        for x in (-75.0, *edges, 55.6, 66.0) if level < 2 else ():
            structure.add(DRESSED, box((x - 0.35, x + 0.35), sorted((side * (half - 0.05), side * (half + 0.4))), (-0.02, 1.15)))
    return structure


def aude_rail_bridge(level):
    """Five segmental arches with a solid parapet and small refuges."""
    structure = Structure("aude_rail_bridge", level)
    pitch, pier, bed, half = 18.1, 1.45, -11.6, 4.45
    piers = [pitch * index for index in (-2, -1, 0, 1)]
    edges = [-54.3, *piers, 36.2]
    arches = [(start + pier, end - pier, -1.6, 4.1, bed) for start, end in zip(edges, edges[1:])]
    masonry_bridge(structure, (-60.0, 46.0), half, arches, bed, 0.7, 0.3)
    steps = (10, 6, 3)[level]
    for x in piers:
        cutwater(structure, x, pier, half, -5.7, bed, 1.6, steps)
    for side in (-1, 1):
        structure.add(STONE, box((-60.0, 46.0), sorted((side * (half - 0.28), side * (half + 0.12))), (-0.02, 0.85)))
        structure.add(DRESSED, box((-60.1, 46.1), sorted((side * (half - 0.36), side * (half + 0.2))), (0.85, 1.02)))
        for x in (-35.1, -8.5, 18.7):
            structure.add(STONE, box((x - 1.15, x + 1.15), sorted((side * (half - 0.1), side * (half + 0.75))), (-0.35, 0.95)))
            structure.add(DRESSED, box((x - 1.25, x + 1.25), sorted((side * (half - 0.2), side * (half + 0.85))), (0.95, 1.12)))
            if level < 2:
                structure.add(DRESSED, prism("x", [(side * half, -1.25), (side * (half + 0.2), -1.0), (side * (half + 0.75), -0.35), (side * half, -0.35)], (x - 0.9, x - 0.5)), prism("x", [(side * half, -1.25), (side * (half + 0.2), -1.0), (side * (half + 0.75), -0.35), (side * half, -0.35)], (x + 0.5, x + 0.9)))
        for x in edges[::5] if level < 2 else ():
            structure.add(DRESSED, box((x - 1.0, x + 1.0), sorted((side * half, side * (half + 0.3))), (bed, -0.3)))
    return structure


MODELS = {"herault_rail_bridge": herault_rail_bridge, "orb_rail_bridge": orb_rail_bridge, "aude_rail_bridge": aude_rail_bridge}

if __name__ == "__main__":
    publish(MODELS)
