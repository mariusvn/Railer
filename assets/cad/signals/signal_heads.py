"""Lineside targets: A with 3 lamps, C with 5, F with 7, H with 9, and the low one of the sidings.

Origin: under the feet of the target, in the middle of its left column. The lamps and the outline follow the
dimensioned drawing listed in REFERENCES.md: 220 mm between lamps, the lowest 320 mm above the bottom edge, the
second column 600 mm to the right.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from signal_shapes import bolt, box, disc, prism, rounded_rectangle  # noqa: E402
from structure_shapes import Structure, arc, circle, loft, oriented, pipe  # noqa: E402

FEET = 0.1
LOWEST = FEET + 0.32
PITCH = 0.22
HALF_WIDTH = 0.3
FACE = 0.2
LENS_FRONT = FACE + 0.012
LENS_RADIUS = 0.08
EYELET = (-0.48, 0.2)
EYELET_RADIUS = 0.035
DWARF_AXIS = 0.19
DWARF_FACE = 0.12

ON_COLUMN = {"yellow_1": 0, "red_1": 1, "green": 2, "white": 3, "red_2": 4}
SLOW_HEIGHT = LOWEST + 5 * PITCH


def column(names):
    return {name: (0.0, LOWEST + PITCH * place) for name, place in names.items()}


SLOW = {"slow_1": (0.0, SLOW_HEIGHT), "slow_2": (0.6, SLOW_HEIGHT)}
REMINDER = {"reminder_1": (0.6, SLOW_HEIGHT + 0.3), "reminder_2": (0.6, SLOW_HEIGHT - 0.3)}
# Shape, lamps by name, places closed by a cover, and whether the eyelet stands beside it.
HEADS = {
    "head_a": ("A", column({"yellow_1": 0, "red_1": 1, "green": 2}), [], False),
    "head_violet": ("A", column({"violet": 0, "white": 2}), [(0.0, LOWEST + PITCH)], False),
    "head_c": ("C", column(ON_COLUMN), [], True),
    "head_f": ("F", {**column(ON_COLUMN), **SLOW}, [], True),
    "head_h": ("H", {**column(ON_COLUMN), **SLOW, **REMINDER}, [], True),
}


def target_outline(shape, inset, is_round_below, steps):
    """(x, h) points, counter-clockwise for the driver. The plate is flat below, its white line is round."""
    radius = HALF_WIDTH - inset
    top = LOWEST + PITCH * {"A": 2, "C": 4, "F": 5, "H": 5}[shape]
    points = arc((0, LOWEST), radius, 180, 360, 2 * steps) if is_round_below else [(-radius, FEET + inset), (radius, FEET + inset)]
    if shape in "AC":
        return points + arc((0, top), radius, 0, 180, 2 * steps)
    low, high = (top - 0.3, top + 0.3) if shape == "H" else (top, top)
    points += [(radius, low - radius), *arc((0.6, low), radius, -90, 0, steps)]
    if shape == "H":
        points += [*arc((0.6, high), radius, 0, 180, 2 * steps), (0.6 - radius, top + radius)]
    else:
        points += arc((0.6, high), radius, 0, 90, steps)
    return points + arc((0, top), radius, 90, 180, steps)


def standing(outline, start, end, holes=()):
    return prism("b", outline, (start, end), holes)


def round_hole(centre, radius, sides):
    return arc(centre, radius, 0, 360 * (1 - 1 / sides), sides - 1)


def skirt(outline, face, depth_at, thickness=0.004):
    """Folded sheet behind the edge of the target, open at the back."""
    faces, rings = [], []
    inner = inward(outline, thickness)
    for (x, h), (inner_x, inner_h) in zip(outline, inner):
        back = face - depth_at(h)
        rings.append([(x, face, h), (x, back, h), (inner_x, back, inner_h), (inner_x, face, inner_h)])
    for index, here in enumerate(rings):
        there = rings[(index + 1) % len(rings)]
        for step in range(4):
            after = (step + 1) % 4
            faces += [[[here[step], here[after], there[after]]], [[here[step], there[after], there[step]]]]
    return oriented(faces, 40)


def inward(outline, distance):
    result = []
    for index, point in enumerate(outline):
        before, after = outline[index - 1], outline[(index + 1) % len(outline)]
        normals = []
        for (x0, h0), (x1, h1) in ((before, point), (point, after)):
            length = math.hypot(x1 - x0, h1 - h0) or 1
            normals.append(((h0 - h1) / length, (x1 - x0) / length))
        share = distance / max(0.4, 1 + normals[0][0] * normals[1][0] + normals[0][1] * normals[1][1])
        result.append((point[0] + share * (normals[0][0] + normals[1][0]), point[1] + share * (normals[0][1] + normals[1][1])))
    return result


def visor(centre, face, level, scale=1.0):
    """Hood close to the lens above, flared on its sides, shorter and shorter towards the bottom."""
    steps = (14, 6)[level]
    ring = [(0.128, -0.105, 0.015), (0.112, -0.05, 0.05)]
    for step in range(steps + 1):
        angle = math.radians(180 * step / steps)
        ring.append((0.1 * math.cos(angle), 0.1 * math.sin(angle), 0.1 + 0.12 * math.sin(angle)))
    ring += [(-x, h, reach) for x, h, reach in ring[1::-1]]
    sections = []
    for x, h, reach in ring:
        around = []
        for shrink, along in ((1, 0), (0.98, reach), (0.98 - 0.045, reach), (1 - 0.045, 0)):
            around.append((centre[0] + x * shrink * scale, face + along * scale, centre[1] + (h * shrink - 0.12 * along) * scale))
        sections.append(around)
    faces = [[sections[0][::-1]], [sections[-1]]]
    for lower, upper in zip(sections, sections[1:]):
        for index in range(4):
            after = (index + 1) % 4
            faces += [[[lower[index], lower[after], upper[after]]], [[lower[index], upper[after], upper[index]]]]
    return oriented(faces, 50)


def lens(centre, front, radius, level):
    """Bulged glass with the steps of a Fresnel lens."""
    x, h = centre
    profile = {
        0: [(0.016, 1.06), (0.008, 1), (0.0045, 0.78), (0.0062, 0.76), (0.0025, 0.55), (0.0038, 0.53), (0.001, 0.32), (0.002, 0.3), (0, 0.08)],
        1: [(0.016, 1.05), (0.006, 0.9), (0, 0.4)],
        2: [(0.02, 1.05), (0, 0.9)],
    }[level]
    sides = (24, 12, 6)[level]
    return loft([circle((x, front - back, h), radius * share, (0, 1, 0), sides) for back, share in profile], 25)


def lamp_nodes(lamps, front, radius, level):
    nodes = []
    for name, centre in lamps.items():
        node = Structure(f"lamp_{name}", level)
        node.add(f"lamp_{name}", lens(centre, front, EYELET_RADIUS if name == "eyelet" else radius, level))
        nodes.append(node.assembly(origin=(centre[0], front, centre[1])))
    return nodes


def rear(structure, lamps, covers, face, level):
    """Lamp cases seen from behind, the rails that carry them and their cables."""
    columns = {}
    for x, h in [*lamps, *covers]:
        columns.setdefault(x, []).append(h)
    if level:
        for x, heights in columns.items():
            structure.add("signal_lamp_case", box((x - 0.08, x + 0.08), (face - 0.15, face - 0.02), (min(heights) - 0.08, max(heights) + 0.08)))
        return
    for x, heights in columns.items():
        low, high = min(heights) - 0.14, max(heights) + 0.14
        for side in (-0.125, 0.125):
            structure.add("galvanised_steel", box((x + side - 0.012, x + side + 0.012), (face - 0.055, face - 0.015), (low, high)))
        way = [(x + 0.16, face - 0.05, high), (x + 0.165, face - 0.07, (low + high) / 2), (x + 0.15, face - 0.06, low + 0.03)]
        if x:
            way = [*way[:2], (x - 0.05, face - 0.1, low + 0.04), (0.2, face - 0.09, low + 0.02)]
        structure.add("signal_cable", pipe([*way, (0.13, face - 0.13, FEET + 0.12), (0.03, face - 0.17, FEET + 0.03), (0.02, 0.0, 0.0)], 0.011, 8))
    for x, h in lamps:
        structure.add("signal_lamp_case", loft([circle((x, face - back, h), radius, (0, 1, 0), 24) for back, radius in ((0.03, 0.094), (0.06, 0.092), (0.066, 0.098), (0.078, 0.098), (0.084, 0.088), (0.15, 0.08), (0.162, 0.066), (0.165, 0.02))], 40))
        structure.add("signal_visor", disc((x, h), 0.096, face - 0.032, face - 0.006, 32))
        structure.add("signal_cable", pipe([(x, face - 0.16, h), (x + 0.03, face - 0.19, h - 0.02), (x + 0.1, face - 0.15, h - 0.05), (x + 0.16, face - 0.065, h - 0.06)], 0.007, 6))
        structure.add("galvanised_steel", box((x - 0.13, x + 0.13), (face - 0.075, face - 0.062), (h - 0.012, h + 0.012)))


def eyelet(structure, level):
    """Small lamp on its own square plate, on the left at the foot of the target."""
    x, h = EYELET
    steps = (5, 2, 1)[level]
    frame = [(x + across, h + up) for across, up in rounded_rectangle(0.15, -0.15, 0.15, 0.035, steps)]
    if level:
        structure.add("signal_black", standing(frame, FACE - 0.08, FACE))
        if level == 1:
            structure.add("signal_mast", box((x - 0.03, x + 0.03), (FACE - 0.07, FACE - 0.02), (0, h - 0.1)))
        return
    structure.add("signal_black", standing(frame, FACE - 0.004, FACE, [round_hole((x, h), 0.058, 24)]), skirt(frame, FACE - 0.004, lambda _: 0.045))
    structure.add("signal_lamp_case", loft([circle((x, FACE + along, h), radius, (0, 1, 0), 24) for along, radius in ((-0.12, 0.05), (-0.02, 0.055), (0.004, 0.064), (0.01, 0.064), (0.0101, 0.036))], 40))
    # Slanted tube around the lens, longer above.
    ring = lambda radius, share: [(x + radius * math.cos(a), FACE + 0.008 + share * (0.075 + 0.035 * math.sin(a)), h + radius * math.sin(a)) for a in (2 * math.pi * step / 24 for step in range(24))]
    rings = [ring(0.044, 0), ring(0.044, 1), ring(0.04, 1), ring(0.04, 0)]
    faces = [[[a[i], a[(i + 1) % 24], b[(i + 1) % 24], b[i]]] for a, b in zip(rings, rings[1:] + rings[:1]) for i in range(24)]
    structure.add("signal_visor", oriented(faces, 40))
    structure.add("galvanised_steel", *(bolt((x + side * 0.075, FACE, h + up * 0.045), radius=0.008) for side in (-1, 1) for up in (-1, 1)))
    structure.add("signal_mast", box((x - 0.035, x + 0.035), (FACE - 0.09, FACE - 0.05), (0, h)), box((x - 0.06, x + 0.06), (FACE - 0.13, FACE - 0.01), (0, 0.008)))
    structure.add("signal_cable", pipe([(x, FACE - 0.12, h), (x + 0.02, FACE - 0.17, h - 0.03), (x + 0.12, FACE - 0.16, 0.05), (-0.2, FACE - 0.18, 0.03)], 0.008, 6))


def target(name, level):
    shape, lamps, covers, has_eyelet = HEADS[name]
    structure = Structure(name, level)
    steps = (12, 6, 3)[level]
    outline = target_outline(shape, 0, False, steps)
    holes = [round_hole(centre, 0.09, 32) for centre in lamps.values()] if level == 0 else []
    structure.add("signal_black", standing(outline, FACE - 0.004, FACE, holes), plain=True)
    line_front = FACE + (0.0012, 0.002, 0.008)[level]
    structure.add("signal_white", standing(target_outline(shape, 0.03, True, steps), FACE, line_front, [target_outline(shape, 0.06, True, steps)]), plain=True)
    height = max(h for _, h in outline) - FEET
    depth_at = lambda h: 0.34 - 0.23 * (h - FEET) / height
    if level < 2:
        structure.add("signal_black", skirt(outline, FACE - 0.004, depth_at), plain=True)
    else:
        structure.add("signal_black", standing(outline, FACE - 0.15, FACE - 0.004), plain=True)
    if level < 2:
        structure.add("signal_visor", *(visor(centre, FACE, level) for centre in lamps.values()))
        rear(structure, list(lamps.values()), covers, FACE, level)
        for side in (-0.2, 0.2):
            structure.add("galvanised_steel", box((side - 0.045, side + 0.045), (FACE - 0.3, FACE - 0.02), (0, 0.01)), box((side - 0.006, side + 0.006), (FACE - 0.28, FACE - 0.03), (0, FEET + 0.06)))
    else:
        structure.add("signal_visor", *(box((x - 0.09, x + 0.09), (FACE, FACE + 0.14), (h + 0.08, h + 0.095)) for x, h in lamps.values()))
    for x, h in covers:
        structure.add("signal_visor", box((x - 0.1, x + 0.1), (FACE, FACE + 0.006), (h - 0.1, h + 0.1)))
    if level == 0:
        for x, h in [*lamps.values(), *covers]:
            places = [(-0.108, 0.075), (0.108, 0.075), (0.133, -0.075), (-0.133, -0.075)]
            structure.add("galvanised_steel", *(bolt((x + across, FACE, h + up), radius=0.005, length=0.004) for across, up in places))
        for side in (-0.2, 0.2):
            structure.add("galvanised_steel", *(bolt((side + across, FACE - along, 0.01), (0, 0, 1), 0.011, 0.012) for across in (-0.028, 0.028) for along in (0.07, 0.25)))
        # Bolts through the edge of the folded sheet.
        for h in (FEET + 0.05, FEET + height * 0.45, FEET + height * 0.6):
            structure.add("galvanised_steel", bolt((-HALF_WIDTH, FACE - 0.05, h), (-1, 0, 0), 0.008, 0.006))
    lamps = dict(lamps)
    if has_eyelet:
        eyelet(structure, level)
        lamps["eyelet"] = EYELET
    return structure.assembly(*lamp_nodes(lamps, LENS_FRONT, LENS_RADIUS, level))


DWARF_RADIUS = 0.075
DWARF_LAMPS = {"white": (-0.13, DWARF_AXIS), "violet": (0.13, DWARF_AXIS)}


def head_dwarf(level):
    """Oblong target near the ground, 0.76 x 0.37 m, with its case behind."""
    structure = Structure("head_dwarf", level)
    steps = (12, 6, 3)[level]
    oblong = lambda inset: arc((0.195, DWARF_AXIS), 0.185 - inset, -90, 90, 2 * steps) + arc((-0.195, DWARF_AXIS), 0.185 - inset, 90, 270, 2 * steps)
    holes = [round_hole(centre, 0.085, 32) for centre in DWARF_LAMPS.values()] if level == 0 else []
    structure.add("signal_black", standing(oblong(0), DWARF_FACE - 0.004, DWARF_FACE, holes), plain=True)
    structure.add("signal_white", standing(oblong(0.01), DWARF_FACE, DWARF_FACE + (0.0012, 0.002, 0.004)[level], [oblong(0.034)]), plain=True)
    if level < 2:
        structure.add("signal_black", skirt(oblong(0), DWARF_FACE - 0.004, lambda _: 0.05), plain=True)
        structure.add("signal_mast", box((-0.24, 0.24), (-0.13, DWARF_FACE - 0.03), (0.02, 0.33)))
        hood = arc((0.195, DWARF_AXIS), 0.142, 35, 90, steps) + arc((-0.195, DWARF_AXIS), 0.142, 90, 145, steps)
        thin = arc((-0.195, DWARF_AXIS), 0.138, 145, 90, steps) + arc((0.195, DWARF_AXIS), 0.138, 90, 35, steps)
        structure.add("signal_visor", standing(hood + thin, DWARF_FACE, DWARF_FACE + 0.07), plain=True)
    else:
        structure.add("signal_mast", box((-0.24, 0.24), (-0.13, DWARF_FACE - 0.004), (0, 0.33)))
    if level == 0:
        structure.add("signal_visor", *(disc(centre, 0.095, DWARF_FACE - 0.029, DWARF_FACE - 0.006, 28) for centre in DWARF_LAMPS.values()))
        structure.add("signal_mast", box((-0.25, 0.25), (-0.14, 0.09), (0.33, 0.342)), box((-0.1, 0.1), (-0.1, 0.06), (0, 0.02)))
        places = [(x + across, DWARF_AXIS + up) for x, _ in DWARF_LAMPS.values() for across in (-0.09, 0.09) for up in (-0.09, 0.09)]
        structure.add("galvanised_steel", *(bolt((x, DWARF_FACE, h), radius=0.006, length=0.004) for x, h in places))
        structure.add("galvanised_steel", *(bolt((side * 0.24, -0.02, h), (side, 0, 0), 0.01, 0.01) for side in (-1, 1) for h in (0.08, 0.27)))
    return structure.assembly(*lamp_nodes(DWARF_LAMPS, DWARF_FACE + 0.012, DWARF_RADIUS, level))


MODELS = {name: (lambda level, name=name: target(name, level)) for name in HEADS}
MODELS["head_dwarf"] = head_dwarf
