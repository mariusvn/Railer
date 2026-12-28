"""Concourse on the deck of Montpellier Saint-Roch: glazed vault and rows of shops. Sources: REFERENCES.md.

The 2014 work belongs to a living architect: only its volumes, places and heights are kept. The even grid of the
vault, the plain gables and the shop fronts are ours on purpose.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from montpellier_site import CONCOURSE, DECK, FAR_WELLS, NEAR_WELLS, ROOF, VAULT_AXIS  # noqa: E402
from structure_shapes import Structure, box, loft, prism  # noqa: E402

# Half width of the vault at each height, from the LiDAR above the shops and from photos below.
VAULT_PROFILE = [(7.75, 6.95), (7.45, 8.3), (7.0, 9.7), (6.55, 11.0), (5.9, 12.75), (5.0, 14.85), (4.0, 16.55), (3.0, 17.55), (2.0, 18.25), (1.0, 18.85), (0.0, 19.5)]
VAULT_PITCH = 3.25
# How far a cushion swells between two ribs.
SWELLING = 0.22
# Rows of shops: b range, openings of the deck, and open yards (x ranges) without a roof.
FAR_ROW = ((-59.6, -45.6), FAR_WELLS, [(7, 11), (14, 27), (36.5, 45.8), (85, 92)])
NEAR_ROW = ((-30.2, -20.4), NEAR_WELLS, [(18, 27), (85, 92)])
TERRACE_ROOF = ((20, 124), (-20.4, -14.2))
SEGMENTS = [(-71, -6), (-6, 59), (59, 124)]


def vault_points(level):
    half = VAULT_PROFILE if level < 2 else VAULT_PROFILE[::5]
    return [(VAULT_AXIS - reach, height) for reach, height in half] + [(VAULT_AXIS + reach, height) for reach, height in reversed(half[:-1])]


def shifted(points, inwards):
    return [(b - inwards * (1 if b > VAULT_AXIS else -1 if b < VAULT_AXIS else 0), height - (inwards if b == VAULT_AXIS else inwards * 0.5)) for b, height in points]


def shell(points, thickness):
    return points + shifted(points, thickness)[::-1]


def swollen(points, reach):
    """The section of the vault pushed outwards, except at its foot and its ridge."""
    result = []
    for index, (b, height) in enumerate(points):
        share = 1 if 0 < index < len(points) - 1 and b != VAULT_AXIS else 0
        side = 1 if b > VAULT_AXIS else -1
        result.append((b + side * reach * share, height + reach * 0.6 * share))
    return result


def vault(structure, start, end, level):
    points = vault_points(level)
    if level == 2:
        structure.add("rooflight", prism("x", shell(points, 0.05), (start, end)), plain=True)
        return
    count = round((end - start) / VAULT_PITCH)
    pitch = (end - start) / count
    if level:
        structure.add("rooflight", prism("x", shell(points, 0.05), (start, end)), plain=True)
    else:
        for index in range(count):
            left = start + index * pitch
            rings = [[(x, b, height) for b, height in shell(swollen(points, reach), 0.04)] for x, reach in ((left + 0.05, 0.0), (left + pitch / 2, SWELLING), (left + pitch - 0.05, 0.0))]
            structure.add("rooflight", loft(rings, 80), plain=True)
    for index in range(0, count + 1, 1 if level == 0 else 2):
        x = start + index * pitch
        structure.add("vault_white", prism("x", shell(shifted(points, 0.02), 0.3), (x - 0.05, x + 0.05)), plain=True)
    for b0, h0 in points[:: 2 if level == 0 else 4]:
        inwards = 0 if b0 == VAULT_AXIS else 0.25 if b0 < VAULT_AXIS else -0.25
        structure.add("vault_white", box((start, end), (b0 + inwards - 0.03, b0 + inwards + 0.03), (h0 - 0.15, h0 - 0.09)), plain=True)
    structure.add("vault_white", box((start, end), (VAULT_AXIS - 0.3, VAULT_AXIS + 0.3), (19.35, 19.6)))


def gable(structure, x, level):
    points = vault_points(level)
    structure.add("glass", prism("x", points, (x - 0.03, x + 0.03)), plain=True)
    structure.add("vault_white", prism("x", shell([(b + (0.18 if b > VAULT_AXIS else -0.18 if b < VAULT_AXIS else 0), height + (0.2 if height > 7 else 0)) for b, height in points], 0.45), (x - 0.35, x + 0.35)))
    if level == 2:
        return
    top_at = lambda b: next(h0 + (h1 - h0) * (abs(b) - r0) / (r1 - r0) for (r0, h0), (r1, h1) in zip(VAULT_PROFILE, VAULT_PROFILE[1:]) if r1 <= abs(b) <= r0)
    for index in range(-4, 5):
        b = index * 1.35
        structure.add("vault_white", box((x - 0.07, x + 0.07), (VAULT_AXIS + b - 0.04, VAULT_AXIS + b + 0.04), (DECK, top_at(b) - 0.1)))
    for height, reach in ((10.4, 6.7), (13.3, 5.65), (16.2, 4.2)):
        structure.add("vault_white", box((x - 0.06, x + 0.06), (VAULT_AXIS - reach, VAULT_AXIS + reach), (height - 0.05, height + 0.05)))
    outside = 1 if x > 0 else -1
    # Doors under a plain canopy.
    for side in (-1, 1):
        structure.add("window_dark", box(sorted((x + outside * 0.05, x + outside * 0.12)), sorted((VAULT_AXIS + side * 0.6, VAULT_AXIS + side * 3.4)), (DECK, DECK + 2.5)))
    structure.add("cladding_grey", box(sorted((x, x + outside * 1.4)), (VAULT_AXIS - 4.2, VAULT_AXIS + 4.2), (DECK + 2.55, DECK + 2.75)))


def cut(ranges, holes):
    for low, high in holes:
        ranges = [part for start, end in ranges for part in ((start, min(end, low)), (max(start, high), end)) if part[1] - part[0] > 1.5]
    return ranges


def shops(structure, start, end, row, level):
    (low, high), wells, yards = row
    hidden = lambda ranges: [(max(start, x0), min(end, x1)) for x0, x1 in ranges if min(end, x1) - max(start, x0) > 0.05]
    voids = [(x0 - 0.3, x1 + 0.3) for (x0, x1), _ in wells]
    for x0, x1 in cut([(start, end)], yards + voids):
        structure.add("station_concrete", box((x0, x1), (low, high), (ROOF - 0.55, ROOF - 0.05)))
        structure.add("planted_roof", box((x0 + 0.35, x1 - 0.35), (low + 0.35, high - 0.35), (ROOF - 0.05, ROOF)))
        structure.add("wood_slats", box((x0 + 0.3, x1 - 0.3), (low + 0.35, high - 0.35), (DECK, ROOF - 0.55)))
        if level == 2:
            continue
        # Glazed fronts on the yards and on the outside.
        for x, side in ((x0 + 0.3, -1), (x1 - 0.3, 1)):
            if x0 == CONCOURSE[0] and side < 0:
                # Slats on the end towards Nîmes.
                continue
            structure.add("window_dark", box(sorted((x, x + side * 0.03)), (low + 1.2, high - 1.2), (DECK + 0.1, DECK + 2.9)))
        for b, side in ((low + 0.35, -1), (high - 0.35, 1)):
            count = max(1, round((x1 - x0) / 4))
            for index in range(count):
                left = x0 + 0.6 + index * (x1 - x0 - 1.2) / count
                structure.add("window_dark", box((left + 0.15, left + (x1 - x0 - 1.2) / count - 0.15), sorted((b, b + side * 0.03)), (DECK + 0.1, DECK + 2.9)))
                if level == 0:
                    structure.add("station_joinery", box((left + 0.1, left + 0.16), sorted((b, b + side * 0.07)), (DECK, DECK + 3.0)))
        if level == 0:
            for side_x in (x0 + 0.1, x1 - 0.1):
                structure.add("zinc", box((side_x - 0.1, side_x + 0.1), (low, high), (ROOF - 0.05, ROOF + 0.05)))
    for (x0, x1), (b0, b1) in wells:
        # Roof between the vault or the outside and the shaft of light.
        for b_range in ((low, b0 - 0.25), (b1 + 0.25, high)):
            for a0, a1 in hidden([(x0 - 0.3, x1 + 0.3)]):
                if b_range[1] - b_range[0] > 0.1:
                    structure.add("station_concrete", box((a0, a1), b_range, (ROOF - 0.55, ROOF)))
    for x0, x1 in hidden(yards):
        pergola(structure, (x0, x1), (low, high), level)


def pergola(structure, x_range, b_range, level):
    """White bars across an open yard or the terrace."""
    (x0, x1), (b0, b1) = x_range, b_range
    if level == 2:
        structure.add("steel_mesh", box(x_range, b_range, (ROOF - 0.3, ROOF - 0.28)))
        return
    count = max(2, round((x1 - x0) / (3.25 if level == 0 else 6.5)))
    for index in range(count + 1):
        x = x0 + 0.1 + index * (x1 - x0 - 0.2) / count
        structure.add("vault_white", box((x - 0.07, x + 0.07), b_range, (ROOF - 0.35, ROOF - 0.1)))
    for index in range(4):
        b = b0 + 0.1 + index * (b1 - b0 - 0.2) / 3
        structure.add("vault_white", box(x_range, (b - 0.05, b + 0.05), (ROOF - 0.45, ROOF - 0.35)))


def terrace_roof(structure, start, end, level):
    (x0, x1), (b0, b1) = TERRACE_ROOF
    x0, x1 = max(x0, start), min(x1, end)
    if x1 - x0 < 1:
        return
    pergola(structure, (x0, x1), (b0, b1), level)
    if level < 2:
        count = round((x1 - x0) / 5)
        for index in range(count + 1):
            x = x0 + 0.2 + index * (x1 - x0 - 0.4) / count
            structure.add("vault_white", box((x - 0.08, x + 0.08), (b1 - 0.28, b1 - 0.12), (DECK, ROOF - 0.45)))


def segment(index, level):
    start, end = SEGMENTS[index]
    structure = Structure(f"concourse_{index + 1}", level)
    vault(structure, start, end, level)
    for row in (FAR_ROW, NEAR_ROW):
        shops(structure, start, end, row, level)
    terrace_roof(structure, start, end, level)
    if index == 2:
        # Lift between the street and the terrace.
        structure.add("glass", box((86.2, 89.8), (-13.0, -10.2), (0.3, ROOF)), plain=True)
        structure.add("cladding_grey", box((86.0, 90.0), (-13.2, -10.0), (ROOF, ROOF + 0.3)), *(box((x - 0.12, x + 0.12), (b - 0.12, b + 0.12), (0.0, ROOF)) for x in (86.1, 89.9) for b in (-13.1, -10.1)))
    if index == 0:
        gable(structure, CONCOURSE[0], level)
    if index == 2:
        gable(structure, CONCOURSE[1], level)
    return structure


def concourse(level):
    first, *others = (segment(index, level) for index in range(3))
    return first.assembly(*others)


MODELS = {"montpellier_concourse": concourse}
