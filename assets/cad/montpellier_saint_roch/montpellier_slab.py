"""Deck over the tracks of Montpellier Saint-Roch, seen from below by the trains. Sources: REFERENCES.md."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from montpellier_site import (  # noqa: E402
    CONCOURSE, DECK, DECK_NORTH, DECK_SOUTH, FAR_EDGE, ISLANDS, NEAR_EDGE, PLATFORM, ROOF, SOFFIT, WELLS,
)  # fmt: skip
from structure_shapes import Structure, box, pipe, prism, round_bar  # noqa: E402

# Terrace beside the old building, over the street: x range, b range.
TERRACE = ((18, 64), (NEAR_EDGE, -6.5))
# Each part is drawn on its own, so that those far from the train lose their details. The last value is the old
# half, whose beams are apart: in the other one they touch.
PARTS = (
    ("north_square", -89.5, CONCOURSE[0], DECK_NORTH, True),
    ("old_deck_1", CONCOURSE[0], -33, DECK, True),
    ("old_deck_2", -33, 0, DECK, True),
    ("old_deck_3", 0, 28, DECK, True),
    ("new_deck_1", 28, 64, DECK, False),
    ("new_deck_2", 64, 90, DECK, False),
    ("new_deck_3", 90, CONCOURSE[1], DECK, False),
    ("south_square", CONCOURSE[1], 139, DECK_SOUTH, False),
)
BEAM_PITCH = 1.5
BEAM_DEPTH = 0.55
GIRDER_BOTTOM = 5.2
COLUMN_PITCH = 6.0
COLUMN = (0.6, 0.5)
# There, the old iron columns of the platform equipment stand under the girder.
IRON_CANOPY = (-33, -12)
# Rows of columns: the two islands and the town side.
ROWS = (*ISLANDS, -17.6)


def far_edge(x):
    return FAR_EDGE if x > -79 else -46.5


def near_edge(x):
    return -17.0 if x < CONCOURSE[0] else -15.4 if x < 18 else NEAR_EDGE


def clear_ranges(x, low, high):
    """What is left of a line across the tracks once the openings are taken away."""
    ranges = [(low, high)]
    for (x0, x1), (b0, b1) in WELLS:
        if x0 - 0.25 < x < x1 + 0.25:
            ranges = [part for start, end in ranges for part in ((start, min(end, b0 - 0.3)), (max(start, b1 + 0.3), end)) if part[1] - part[0] > 0.4]
    return ranges


def ceiling(structure, start, end, top, is_old, level):
    wells = [well for well in WELLS if start <= well[0][0] and well[0][1] <= end]
    corner = -79 if start < -79 else start
    outline = [(start, far_edge(start)), (corner, far_edge(start)), (corner, far_edge(corner + 1)), (end, far_edge(end)), (end, near_edge(end - 1)), (start, near_edge(end - 1))]
    if corner == start:
        outline = outline[2:]
    holes = [[(x0, b0), (x1, b0), (x1, b1), (x0, b1)] for (x0, x1), (b0, b1) in wells]
    structure.add("soffit_concrete", prism("h", outline, (SOFFIT, top - 0.12), holes))
    structure.add("deck_paving", prism("h", outline, (top - 0.12, top), holes))
    for (x0, x1), (b0, b1) in wells:
        # White shaft up to the roof of the shops.
        foot, head, wall = SOFFIT - 0.5, ROOF + 0.25, 0.25
        structure.add("vault_white", prism("h", [(x0 - wall, b0 - wall), (x1 + wall, b0 - wall), (x1 + wall, b1 + wall), (x0 - wall, b1 + wall)], (foot, head), [[(x0, b0), (x1, b0), (x1, b1), (x0, b1)]]))
    if level == 2:
        return
    pitch = BEAM_PITCH * (1 if level == 0 else 2)
    count = round((end - start) / pitch)
    for index in range(count):
        x = start + (index + 0.5) * (end - start) / count
        low = far_edge(x) + (0.0 if x > -79 else 0.3)
        for b0, b1 in clear_ranges(x, low, near_edge(x)):
            if is_old:
                structure.add("soffit_concrete", prism("b", [(x - 0.13, SOFFIT - BEAM_DEPTH), (x + 0.13, SOFFIT - BEAM_DEPTH), (x + 0.2, SOFFIT), (x - 0.2, SOFFIT)], (b0, b1)), plain=True)
            else:
                structure.add("soffit_concrete", box((x - 0.68, x + 0.68), (b0, b1), (SOFFIT - 0.12, SOFFIT)), plain=True)


def columns(structure, start, end, level):
    for row in ROWS:
        if row == ROWS[2] and CONCOURSE[0] <= start < 28:
            # Beside the old building, its wall carries the deck.
            continue
        half = 0.42
        structure.add("station_concrete", box((start, end), (row - half, row + half), (GIRDER_BOTTOM, SOFFIT)))
        count = max(1, round((end - start) / COLUMN_PITCH))
        for index in range(count):
            x = start + (index + 0.5) * (end - start) / count
            if row == ISLANDS[0] and IRON_CANOPY[0] < x < IRON_CANOPY[1]:
                continue
            structure.add("station_concrete", box((x - COLUMN[0], x + COLUMN[0]), (row - COLUMN[1], row + COLUMN[1]), (PLATFORM - 0.6, GIRDER_BOTTOM)))
            if level == 0:
                # Corbel under the girder, and the painted foot that shows the column in the dark.
                structure.add("station_concrete", box((x - 1.0, x + 1.0), (row - 0.46, row + 0.46), (GIRDER_BOTTOM - 0.35, GIRDER_BOTTOM)))
                structure.add("tactile_yellow", box((x - COLUMN[0] - 0.006, x + COLUMN[0] + 0.006), (row - COLUMN[1] - 0.006, row + COLUMN[1] + 0.006), (PLATFORM + 1.35, PLATFORM + 1.5)), plain=True)


def services(structure, start, end, level):
    """Pipes and cable trays under the ceiling, mostly on the town side."""
    if level:
        return
    for b, height, radius in ((-19.0, 5.45, 0.09), (-19.35, 5.45, 0.06), (-19.0, 5.05, 0.05), (-30.7, 5.5, 0.05), (-44.2, 5.5, 0.05)):
        structure.add("galvanised_steel", round_bar((start, b, height), (end, b, height), radius, 8))
    for b in (-32.75, -46.1, -20.1):
        structure.add("galvanised_steel", box((start, end), (b - 0.2, b + 0.2), (5.42, 5.45)), box((start, end), (b - 0.2, b - 0.185), (5.45, 5.52)), box((start, end), (b + 0.185, b + 0.2), (5.45, 5.52)))
    count = round((end - start) / 6)
    for index in range(count):
        x = start + (index + 0.25) * (end - start) / count
        for b in (-32.75, -46.1, -20.1):
            for side in (-1, 1):
                structure.add("galvanised_steel", round_bar((x, b + side * 0.21, 5.42), (x, b + side * 0.21, SOFFIT), 0.008, 4))
        if start >= 18:
            # Down pipes on the wall of the town side platform.
            structure.add("galvanised_steel", pipe([(x + 1.4, -19.0, 5.45), (x + 1.4, -18.75, 5.2), (x + 1.4, -18.35, 5.0), (x + 1.4, -18.35, PLATFORM)], 0.06, 8))


def walls(structure, start, end, top, level):
    """Retaining wall of the street behind, and wall of the town side where the old building stops."""
    if end > -79 and start > -89:
        structure.add("station_concrete", box((start, end), (FAR_EDGE - 0.35, FAR_EDGE), (-0.4, top)))
    if start >= 0:
        first = max(start, 18)
        structure.add("station_concrete", box((first, end), (NEAR_EDGE - 0.35, NEAR_EDGE), (-0.2, top)))
        if level < 2:
            count = max(1, round((end - first) / 4))
            for index in range(count):
                x = first + (index + 0.5) * (end - first) / count
                structure.add("station_concrete", box((x - 0.2, x + 0.2), (-14.15, NEAR_EDGE - 0.35), (PLATFORM - 0.3, SOFFIT)), box((x - 1.75, x - 1.45), (NEAR_EDGE, NEAR_EDGE + 0.15), (0, top - 0.6)))
                structure.add("window_dark", box((x - 1.2, x + 1.7), (NEAR_EDGE, NEAR_EDGE + 0.03), (0.4, 3.2)))
        structure.add("station_concrete", box((first, end), (NEAR_EDGE, NEAR_EDGE + 0.25), (top - 0.6, top)))
        last = min(end, TERRACE[0][1])
        if last > first:
            (_, edge) = TERRACE[1]
            structure.add("deck_paving", box((first, last), (NEAR_EDGE, edge), (top - 0.4, top)))
            structure.add("station_concrete", box((first, last), (edge - 0.3, edge), (0, top - 0.4)))
            parapet(structure, ((first, edge - 0.2), (last, edge - 0.2)), top, level)


def parapet(structure, line, top, level):
    """Upright bars between posts, on a concrete kerb. `line`: two (x, b) points."""
    (x0, b0), (x1, b1) = line
    along_x = abs(x1 - x0) > abs(b1 - b0)
    length = max(abs(x1 - x0), abs(b1 - b0))
    place = lambda share: (x0 + (x1 - x0) * share, b0 + (b1 - b0) * share)
    ends = lambda half: (sorted((x0, x1)), (b0 - half, b0 + half)) if along_x else ((x0 - half, x0 + half), sorted((b0, b1)))
    structure.add("station_concrete", box(*ends(0.15), (top, top + 0.15)))
    structure.add("galvanised_steel", box(*ends(0.03), (top + 1.12, top + 1.17)))
    if level == 2:
        return
    if level == 1:
        structure.add("steel_mesh", box(*ends(0.005), (top + 0.15, top + 1.12)))
        return
    structure.add("galvanised_steel", box(*ends(0.02), (top + 0.24, top + 0.28)))
    posts = max(1, round(length / 2))
    for index in range(posts + 1):
        x, b = place(index / posts)
        structure.add("galvanised_steel", box((x - 0.03, x + 0.03), (b - 0.03, b + 0.03), (top + 0.15, top + 1.12)))
    bars = round(length / 0.16)
    for index in range(1, bars):
        x, b = place(index / bars)
        structure.add("galvanised_steel", round_bar((x, b, top + 0.28), (x, b, top + 1.12), 0.009, 3), plain=True)


def portal_north(structure, level):
    """Edge of the square over the tracks, on the side of Nîmes."""
    structure.add("station_concrete", box((-89.9, -89.5), (-46.5, -17), (5.55, DECK_NORTH + 0.1)), box((-79.4, -79), (-60, -46.5), (5.55, DECK_NORTH + 0.1)))
    for b in (ISLANDS[0], ISLANDS[1], -17.6):
        structure.add("station_concrete", box((-89.9, -88.3), (b - 0.8, b + 0.8), (PLATFORM - 0.6, 5.55)))
    parapet(structure, ((-89.65, -46.4), (-89.65, -17.1)), DECK_NORTH, level)
    parapet(structure, ((-79.15, -59.9), (-79.15, -46.6)), DECK_NORTH, level)
    parapet(structure, ((-89.5, -46.4), (-79.2, -46.4)), DECK_NORTH, level)
    parapet(structure, ((-79, -59.9), (-71, -59.9)), DECK_NORTH, level)
    if level == 0:
        # Screen above the overhead line, tilted outwards.
        for index in range(15):
            b = -45.5 + 2 * index
            structure.add("galvanised_steel", prism("b", [(-89.9, 6.5), (-91.0, 7.05), (-91.0, 7.0), (-89.9, 6.4)], (b - 0.03, b + 0.03)))
        structure.add("steel_mesh", prism("b", [(-89.92, 6.52), (-91.0, 7.07), (-91.0, 7.06), (-89.92, 6.51)], (-46.4, -17.1)))


def part(name, start, end, top, is_old, level):
    structure = Structure(f"slab_{name}", level)
    ceiling(structure, start, end, top, is_old, level)
    columns(structure, start, end, level)
    services(structure, start, end, level)
    walls(structure, start, end, top, level)
    if name == "north_square":
        portal_north(structure, level)
    if name == "south_square":
        parapet(structure, ((CONCOURSE[1], -59.9), (139, -59.9)), top, level)
        parapet(structure, ((CONCOURSE[1], -6.3), (139, -6.3)), top, level)
        structure.add("deck_paving", box((CONCOURSE[1], 139), (NEAR_EDGE, -6.1), (top - 0.45, top)))
        for x in (126, 132, 138):
            structure.add("station_concrete", box((x - 0.3, x + 0.3), (-7.4, -6.8), (-0.2, top - 0.45)))
    return structure


def slab(level):
    first, *others = (part(*description, level) for description in PARTS)
    return first.assembly(*others)


MODELS = {"montpellier_slab": slab}
