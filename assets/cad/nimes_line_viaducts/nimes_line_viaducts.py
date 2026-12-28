"""Viaducts between Saint-Brès and Nîmes, and the two crossings of the high-speed line. Sources: REFERENCES.md.

Same frame as assets/cad/montpellier_line_bridges: `x` along the track towards Sète, `b` across it, positive to the
right, `h` above the top of the rail, origin on track V2, the right-hand one. The engine lays the ballast, whose foot is at -0.75.

The parapets are what the driver sees: they have their coping and refuges. The faces below are plain masonry.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station")]
from structure_document import publish  # noqa: E402
from structure_shapes import APPEARANCES, ARRISES, Structure, arc, box, prism, round_bar  # noqa: E402

APPEARANCES.update({
    "viaduct_stone": ("#C9B78F", 0.0, 0.95),
    "viaduct_stone_nimes": ("#A8997E", 0.0, 0.95),
    "weathered_stone": ("#B9AB8C", 0.0, 0.95),
    "bridge_concrete": ("#B3AC9D", 0.0, 0.92),
    "bridge_concrete_dark": ("#8F897C", 0.0, 0.95),
    "bridge_steel_blue": ("#3F6E9E", 0.1, 0.5),
    "render_grey": ("#A79B86", 0.0, 0.95),
    "tower_louvre": ("#9FA3A3", 0.2, 0.6),
    "roller_shutter": ("#8F9A9E", 0.2, 0.6),
    "tunnel_shade": ("#1B1A18", 0.0, 1.0),
    "high_speed_ballast": ("#8A857B", 0.0, 0.95),
})  # fmt: skip
ARRISES.update({"viaduct_stone": 0.02, "viaduct_stone_nimes": 0.02, "bridge_concrete": 0.015})

DECK_TOP = -0.79
LEFT, RIGHT = -6.25, 2.55
STEEL, CONCRETE, STONE = "galvanised_steel", "bridge_concrete", "weathered_stone"


def arch_line(centre, half, crown, rise, steps):
    """Underside of an arch, from its right foot to its left one."""
    if rise >= half:
        return arc((centre, crown - half), half, 0, 180, steps)
    radius = (half**2 + rise**2) / (2 * rise)
    reach = math.degrees(math.asin(half / radius))
    return arc((centre, crown - radius), radius, 90 - reach, 90 + reach, steps)


def masonry(structure, x_range, centres, half, crown, rise, foot, stone, b_range=(LEFT, RIGHT), faces=(-1, 1), ring=0.55, impost=True):
    """Vaults between two faces. `faces` lists the sides that show, -1 for the left one."""
    level = structure.level
    steps = (14, 8, 4)[level]
    start, end = x_range
    bottom = []
    for centre in centres:
        line = arch_line(centre, half, crown, rise, steps)
        bottom += [(centre - half, foot), *reversed(line), (centre + half, foot)]
    outline = [(start, foot), *bottom, (end, foot), (end, DECK_TOP), (start, DECK_TOP)]
    structure.add(stone, prism("b", outline, b_range), plain=True)
    for side in faces:
        b = b_range[0] if side < 0 else b_range[1]
        out = lambda near, far: sorted((b + side * near, b + side * far))
        if level == 2:
            continue
        for centre in centres:
            inner, outer = arch_line(centre, half, crown, rise, steps), arch_line(centre, half + ring, crown + ring, rise + ring, steps)
            structure.add(STONE, prism("b", inner + outer[::-1], out(0, 0.07)), plain=True)
        if impost and level == 0:
            for left, right in zip([start - half, *centres], [*centres, end + half]):
                span = (max(start, left + half - 0.08), min(end, right - half + 0.08))
                if span[1] - span[0] > 0.3:
                    structure.add(STONE, box(span, out(0, 0.12), (crown - rise - 0.26, crown - rise)))


def parapet(structure, x_range, b, side, heights, refuges=(), rail=None, material=CONCRETE, thick=0.42, cornice=STONE):
    """Wall along the edge of the deck, over a cornice. At a refuge it steps out by 0.8 m on two corbels."""
    low, high = heights
    out = lambda near, far: sorted((b + side * near, b + side * far))
    half, depth = 1.1, 0.8
    edges = [x_range[0], *(edge for centre in refuges for edge in (centre - half, centre + half)), x_range[1]]
    for start, end in zip(edges[::2], edges[1::2]):
        structure.add(material, box((start, end), out(-thick + 0.1, 0.1), (low, high)))
        structure.add(cornice, box((start, end), out(-thick + 0.02, 0.18), (high, high + 0.1)))
        structure.add(cornice, box((start, end), out(-0.3, 0.28), (low - 0.28, low)))
    for centre in refuges:
        span = (centre - half, centre + half)
        structure.add(material, box(span, out(depth - thick + 0.1, depth + 0.1), (low, high)))
        structure.add(cornice, box((span[0] - 0.05, span[1] + 0.05), out(depth - thick + 0.02, depth + 0.18), (high, high + 0.1)))
        structure.add(cornice, box((span[0] - 0.05, span[1] + 0.05), out(-0.3, depth + 0.2), (low - 0.28, low)))
        for x in (span[0], span[1] - 0.3):
            structure.add(material, box((x, x + 0.3), out(-thick + 0.1, depth - thick + 0.1), (low, high + 0.05)))
            if structure.level == 0:
                corbel = [(b, low - 1.1), (b + side * 0.25, low - 1.0), (b + side * depth, low - 0.28), (b, low - 0.28)]
                structure.add(material, prism("x", corbel, (x, x + 0.3)))
    if rail:
        for height in rail:
            structure.add(STEEL, box(x_range, out(-0.12, -0.06), (height - 0.03, height + 0.03)), plain=True)
        count = round((x_range[1] - x_range[0]) / (2.0 if structure.level == 0 else 6.0)) if structure.level < 2 else 0
        for index in range(count + 1 if count else 0):
            x = x_range[0] + 0.04 + (x_range[1] - x_range[0] - 0.08) * index / count
            structure.add(STEEL, box((x - 0.03, x + 0.03), out(-0.13, -0.05), (high, rail[-1])), plain=True)


def deck_edges(structure, x_range, heights, refuges=(), rail=None, material=CONCRETE, b_range=(LEFT, RIGHT), cornice=STONE):
    for b, side in ((b_range[0], -1), (b_range[1], 1)):
        parapet(structure, x_range, b, side, heights, refuges, rail, material, cornice=cornice)


def cubelle_section(level):
    """Four of the 28 arches. The seven sections follow the curve of the line; each has a refuge on both sides."""
    structure = Structure("cubelle_viaduct_section", level)
    pitch = 8.07
    centres = [pitch * (index - 1.5) for index in range(4)]
    ends = (-2 * pitch, 2 * pitch)
    masonry(structure, ends, centres, 3.22, -1.75, 3.22, -9.6, "viaduct_stone")
    deck_edges(structure, (ends[0], ends[1]), (-0.55, 0.42), (0.0,), (1.0,))
    return structure


def cubelle_end(level):
    """Solid end of the viaduct, against the embankment."""
    structure = Structure("cubelle_viaduct_end", level)
    ends = (0.0, 18.0)
    for b, side in ((LEFT, -1), (RIGHT, 1)):
        outline = [(0, -9.6), (3.5, -9.6), (18.0, -2.6), (18.0, DECK_TOP), (0, DECK_TOP)]
        structure.add("viaduct_stone", prism("b", outline, sorted((b, b - side * 1.2))), plain=True)
        parapet(structure, ends, b, side, (-0.55, 0.42), (), (1.0,))
    structure.add("viaduct_stone", box((0, 1.5), (LEFT + 1.2, RIGHT - 1.2), (-9.6, DECK_TOP)), plain=True)
    return structure


def vidourle_viaduct(level):
    """Six wide arches over the river, walls with a rail, then solid ends."""
    structure = Structure("vidourle_viaduct", level)
    pitch, count = 15.4, 6
    centres = [18.0 + pitch * (index - (count - 1) / 2) for index in range(count)]
    opening = (centres[0] - pitch / 2, centres[-1] + pitch / 2)
    masonry(structure, opening, centres, 6.55, -1.7, 6.55, -12.2, "viaduct_stone", ring=0.7)
    deck_edges(structure, opening, (-0.55, 0.55), (18.0,), (0.85, 1.15), "viaduct_stone")
    for index in range(count - 1):
        # Pointed foot of the piers, against the current on both sides.
        middle = (centres[index] + centres[index + 1]) / 2
        for b, side in ((LEFT, -1), (RIGHT, 1)):
            points = [(middle - 1.1, b), (middle, b + side * 1.6), (middle + 1.1, b)]
            structure.add(STONE, prism("h", points, (-12.2, -7.6)))
    for x, direction in ((opening[0], -1), (opening[1], 1)):
        for b, side in ((LEFT - 1.4, -1), (RIGHT + 1.4, 1)):
            outline = [(x, -12.0), (x + direction * 5, -9.0), (x + direction * 18.0, -2.4), (x + direction * 18.0, -0.35), (x, -0.35)]
            structure.add("viaduct_stone", prism("b", outline, sorted((b, b - side * 0.8))), plain=True)
            structure.add(STONE, box(sorted((x, x + direction * 18.0)), sorted((b + side * 0.08, b - side * 0.88)), (-0.35, -0.2)))
            structure.add("viaduct_stone", box(sorted((x, x + direction * 0.9)), sorted((b, b - side * 1.9)), (-12.0, -0.35)))
    return structure


def saint_bres_viaduct(level):
    """Twelve low arches over the Bérange, with the road N 113 right against the right-hand side."""
    structure = Structure("saint_bres_viaduct", level)
    pitch, count = 9.3, 12
    centres = [pitch * (index - (count - 1) / 2) for index in range(count)]
    ends = (centres[0] - pitch / 2 - 3.0, centres[-1] + pitch / 2 + 3.0)
    masonry(structure, ends, centres, 3.9, -1.55, 2.3, -6.4, "viaduct_stone")
    deck_edges(structure, ends, (-0.55, 0.45), (), None, "viaduct_stone")
    return structure


# Nîmes ---------------------------------------------------------------------------------------------------------------

BAY, ARCHES = 8.1, 5
SECTION = (-BAY * ARCHES / 2, BAY * ARCHES / 2)
CENTRES = [BAY * (index - (ARCHES - 1) / 2) for index in range(ARCHES)]
STREET = -7.7
NIMES = {"half": 3.25, "crown": -1.75, "rise": 3.25, "foot": STREET, "stone": "viaduct_stone_nimes", "ring": 0.6}
NIMES_PARAPET = (-0.6, 0.95)


def closed_arch(structure, centre, b, side, kind):
    """What fills an arch on the street: plain render with a door, or a grey louvre over a gate."""
    level = structure.level
    out = lambda near, far: sorted((b + side * near, b + side * far))
    outline = [(centre - 3.25, STREET), (centre + 3.25, STREET), *arch_line(centre, 3.25, -1.75, 3.25, (14, 8, 4)[level])]
    if kind == "render":
        structure.add("render_grey", prism("b", outline, out(-0.6, -0.35)), plain=True)
        structure.add("roller_shutter", box((centre - 1.5, centre + 1.5), out(-0.36, -0.31), (STREET, -4.6)), plain=True)
        structure.add("window_dark", box((centre - 0.45, centre + 0.45), out(-0.36, -0.32), (-3.9, -2.7)), plain=True)
        return
    structure.add("tunnel_shade", prism("b", outline, out(-0.7, -0.62)), plain=True)
    count = {0: 11, 1: 5, 2: 0}[level]
    for index in range(count):
        height = -4.75 + (index + 0.5) * 2.85 / count
        lift = height + 5.0
        reach = math.sqrt(max(0.05, 3.2**2 - lift**2))
        structure.add("tower_louvre", box((centre - reach, centre + reach), out(-0.5, -0.36), (height - 0.7 / count, height + 0.7 / count)), plain=True)
    if level == 2:
        structure.add("tower_louvre", prism("b", arch_line(centre, 3.2, -1.8, 3.2, 4), out(-0.5, -0.4)), plain=True)
    structure.add("roller_shutter", box((centre - 3.2, centre + 3.2), out(-0.5, -0.4), (STREET, -4.9)), plain=True)


def nimes_viaduct(name, kinds):
    """Five arches of the open line, both faces. `kinds` tells what fills each arch, None when one sees through."""

    def build(level):
        structure = Structure(name, level)
        masonry(structure, SECTION, CENTRES, NIMES["half"], NIMES["crown"], NIMES["rise"], NIMES["foot"], NIMES["stone"], ring=NIMES["ring"])
        deck_edges(structure, SECTION, NIMES_PARAPET, (-BAY * 1.5, BAY), None, CONCRETE, cornice=CONCRETE)
        for centre, kind in zip(CENTRES, kinds):
            if kind:
                for b, side in ((LEFT, -1), (RIGHT, 1)):
                    closed_arch(structure, centre, b, side, kind)
        return structure

    return build


def nimes_station_side(name, kinds, has_wall, refuges):
    """One face of the wide deck of the station. `b` 0 is the outer face of the masonry, the tracks are at negative `b`."""

    def build(level):
        structure = Structure(name, level)
        masonry(structure, SECTION, CENTRES, NIMES["half"], NIMES["crown"], NIMES["rise"], NIMES["foot"], NIMES["stone"], (-4.0, 0.0), (1,), NIMES["ring"])
        for centre, kind in zip(CENTRES, kinds):
            if kind:
                closed_arch(structure, centre, 0.0, 1, kind)
        if has_wall:
            parapet(structure, SECTION, 0.0, 1, NIMES_PARAPET, refuges, None, CONCRETE, cornice=CONCRETE)
        else:
            # Towards the square: low kerb of stone with a plain rail.
            parapet(structure, SECTION, 0.0, 1, (-0.6, 0.2), (), (0.65, 1.1), "viaduct_stone_nimes")
        if level == 0:
            for left, right in zip(CENTRES, CENTRES[1:]):
                x = (left + right) / 2
                structure.add("bare_steel", round_bar((x + 0.5, 0.12, STREET), (x + 0.5, 0.12, -1.0), 0.06, 6))
        return structure

    return build


# High-speed line -----------------------------------------------------------------------------------------------------


def high_speed_covered_crossing(level):
    """KP 60.41: the line runs for 78 m under a concrete slab, between a wall with tall slits and a plain one."""
    structure = Structure("high_speed_covered_crossing", level)
    ends, left, right = (-39.2, 39.2), -10.6, 8.6
    soffit, top, foot = 6.25, 7.6, -1.4
    structure.add(CONCRETE, box(ends, (left, right), (soffit, top)))
    for b, side in ((left, -1), (right, 1)):
        structure.add(CONCRETE, box(ends, sorted((b, b - side * 0.35)), (top, top + 0.35)))
        wall = sorted((b, b - side * 0.9))
        # The slits are on the half that is not against the embankment of the high-speed line.
        slits = [(x - 0.65, x + 0.65) for x in [side * (5.0 + 3.3 * index) for index in range(10)]]
        outline = [(ends[0], foot), (ends[1], foot), (ends[1], soffit), (ends[0], soffit)]
        holes = [[(low, 0.9), (high, 0.9), (high, soffit - 0.45), (low, soffit - 0.45)] for low, high in slits] if level < 2 else []
        structure.add(CONCRETE, prism("b", outline, wall, holes), plain=True)
        for low, high in slits if level == 2 else ():
            structure.add("tunnel_shade", box((low, high), sorted((b + side * 0.02, b - side * 0.92)), (0.9, soffit - 0.45)))
        # Wing walls that follow the banks down.
        for x, direction, height, length in ((side * ends[1], side, 1.2, 9.0), (-side * ends[1], -side, soffit, 32.0)):
            outline = [(x, foot), (x + direction * length, foot), (x + direction * length, 0.6), (x + direction * 1.5, height), (x, height)]
            structure.add(CONCRETE, prism("b", outline, sorted((b, b - side * 0.5))))
            if level < 2:
                line = [(x + direction * 1.5, height), (x + direction * length, 0.6), (x + direction * length, 0.72), (x + direction * 1.5, height + 0.12)]
                structure.add(CONCRETE, prism("b", line, sorted((b + side * 0.08, b - side * 0.58))), plain=True)
    # Portals: a deeper beam over the tracks.
    for x, direction in ((ends[0], -1), (ends[1], 1)):
        structure.add(CONCRETE, box(sorted((x, x + direction * 0.25)), (left, right), (soffit - 0.12, top + 0.35)))
    # Bed of the high-speed line across the slab, between two low walls, with its four rails.
    slope, middle, half = -0.425, -1.1, 6.6
    stretch = math.sqrt(1 + slope**2)
    along = lambda offset: [(x, middle + slope * x + offset * stretch) for x in ends]

    def strip(material, offsets, heights):
        near, far = along(offsets[0]), along(offsets[1])
        points = clipped([near[0], near[1], far[1], far[0]], left + 0.02, right - 0.02)
        if len(points) > 2:
            structure.add(material, prism("h", points, heights), plain=True)

    strip("high_speed_ballast", (-half + 0.4, half - 0.4), (top, top + 0.62))
    for side in (-1, 1):
        strip(CONCRETE, sorted((side * half, side * (half - 0.4))), (top, top + 1.0))
        for rail in (1.55, 2.98) if level < 2 else ():
            strip("bare_steel", (side * rail - 0.036, side * rail + 0.036), (top + 0.62, top + 0.8))
    return structure


def clipped(points, low, high):
    """Part of a flat shape (x, b) between two values of b."""
    for limit, keep in ((low, 1), (high, -1)):
        result = []
        for first, second in zip(points, points[1:] + points[:1]):
            inside = [keep * (point[1] - limit) >= 0 for point in (first, second)]
            if inside[0]:
                result.append(first)
            if inside[0] != inside[1]:
                share = (limit - first[1]) / (second[1] - first[1])
                result.append((first[0] + share * (second[0] - first[0]), limit))
        points = result
    return points


def high_speed_steel_bridge(level):
    """KP 49.97: blue girders under a slab, 64° to the track, on two walls that stand beside the cutting."""
    structure = Structure("high_speed_steel_bridge", level)
    slope, middle, half = 0.49, 1.5, 6.9
    stretch = math.sqrt(1 + slope**2)
    ends = (-24.0, 24.0)
    at = lambda b, offset: middle + slope * b + offset * stretch

    def strip(material, offsets, heights, b_range=ends, plain=True):
        points = [(at(b_range[0], offsets[0]), b_range[0]), (at(b_range[0], offsets[1]), b_range[0]), (at(b_range[1], offsets[1]), b_range[1]), (at(b_range[1], offsets[0]), b_range[1])]
        structure.add(material, prism("h", points, heights), plain=plain)

    strip(CONCRETE, (-half, half), (6.95, 7.25))
    strip("high_speed_ballast", (-half + 0.6, half - 0.6), (7.25, 7.6))
    for side in (-1, 1):
        strip(CONCRETE, sorted((side * half, side * (half - 0.35))), (6.8, 7.95))
        strip("bridge_steel_blue", sorted((side * (half - 0.55), side * (half - 0.6))), (5.85, 6.95))
        strip("bridge_steel_blue", sorted((side * (half - 0.35), side * (half - 0.8))), (5.8, 5.85))
        if level < 2:
            strip(STEEL, sorted((side * (half - 0.1), side * (half - 0.16))), (8.45, 8.5))
            for index in range(25 if level == 0 else 9):
                b = ends[0] + 0.1 + (ends[1] - ends[0] - 0.2) * index / (24 if level == 0 else 8)
                x = at(b, side * (half - 0.13))
                structure.add(STEEL, box((x - 0.03, x + 0.03), (b - 0.03, b + 0.03), (7.95, 8.45)), plain=True)
            if level == 0:
                # Stiffeners of the outer girders.
                for index in range(20):
                    b = ends[0] + 1.2 + index * 2.4
                    x = at(b, side * (half - 0.5))
                    structure.add("bridge_steel_blue", box((x - 0.05, x + 0.05), (b - 0.02, b + 0.02), (5.85, 6.8)), plain=True)
    for offset in (-3.8, -1.3, 1.3, 3.8) if level < 2 else ():
        strip("bridge_steel_blue", (offset - 0.02, offset + 0.02), (5.85, 6.95))
        strip("bridge_steel_blue", (offset - 0.25, offset + 0.25), (5.8, 5.85))
    # Walls beside the tracks, over a paler and thicker base, and the abutments at both ends.
    for near, far in ((-9.2, -8.0), (4.4, 5.6)):
        strip(CONCRETE, (-half, half), (1.6, 5.8), (near, far), False)
        strip(CONCRETE, (-half - 0.8, half + 0.8), (-1.5, 1.6), (near - 0.35, far + 0.35), False)
    for near, far in ((-24.0, -22.5), (22.5, 24.0)):
        strip(CONCRETE, (-half, half), (0.5, 6.95), (near, far), False)
    return structure


MODELS = {
    "saint_bres_viaduct": saint_bres_viaduct,
    "vidourle_viaduct": vidourle_viaduct,
    "cubelle_viaduct_section": cubelle_section,
    "cubelle_viaduct_end": cubelle_end,
    "nimes_viaduct_open": nimes_viaduct("nimes_viaduct_open", (None,) * 5),
    "nimes_viaduct_closed": nimes_viaduct("nimes_viaduct_closed", ("render", "render", None, "render", "render")),
    "nimes_station_viaduct_town": nimes_station_side("nimes_station_viaduct_town", ("louvre", "louvre", "render", "louvre", "louvre"), True, (-BAY * 1.5, BAY)),
    "nimes_station_viaduct_square": nimes_station_side("nimes_station_viaduct_square", ("louvre",) * 5, False, ()),
    "high_speed_covered_crossing": high_speed_covered_crossing,
    "high_speed_steel_bridge": high_speed_steel_bridge,
}

if __name__ == "__main__":
    publish(MODELS)
