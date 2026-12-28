"""Deck over the tracks of Montpellier Saint-Roch, seen from below by the trains. Sources: REFERENCES.md."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from montpellier_site import (  # noqa: E402
    CONCOURSE, DECK, DECK_NORTH, DECK_SOUTH, FAR_EDGE, ISLANDS, NEAR_EDGE, PLATFORM, ROOF, SOFFIT, STAIRS,
    WELLS, deck_openings,
)  # fmt: skip
from structure_shapes import Structure, box, pipe, prism, round_bar  # noqa: E402

# Terrace beside the old building, over the street: x range, b range.
TERRACE = ((18, 64), (NEAR_EDGE, -6.5))
# Each part is drawn on its own, so that those far from the train lose their details. The last value is the old
# half, with deep beams beyond the first island. Elsewhere the ceiling is made of rough round ribs that touch.
PARTS = (
    ("north_square", -89.5, CONCOURSE[0], DECK_NORTH, True),
    ("old_deck_1", CONCOURSE[0], -33, DECK, True),
    ("old_deck_2", -33, 0, DECK, True),
    ("new_deck_0", 0, 28, DECK, False),
    ("new_deck_1", 28, 64, DECK, False),
    ("new_deck_2", 64, 90, DECK, False),
    ("new_deck_3", 90, CONCOURSE[1], DECK, False),
    ("south_square", CONCOURSE[1], 139, DECK_SOUTH, False),
)
BEAM_PITCH, RIB_PITCH = 1.5, 0.52
ROUND_RIBS_FROM = -33.3
# Smooth ceiling around the openings.
BORDER = 1.4
# The contact wire of the game is 5.5 m above the rail.
BEAM_DEPTH = 0.45
GIRDER_BOTTOM = 4.95
COLUMN_PITCH = 6.0
COLUMN = (0.62, 0.6)
# There, the old iron columns of the platform equipment stand under the girder of the second island.
IRON_CANOPY = (-36, -16)
# Rows of columns: the two islands and the town side.
ROWS = (*ISLANDS, -17.6)


def far_edge(x):
    return FAR_EDGE if x > -79 else -46.5


def near_edge(x):
    return -17.0 if x < CONCOURSE[0] else -15.4 if x < 18 else NEAR_EDGE


def clear_ranges(x, low, high):
    """What is left of a line across the tracks once the openings and their borders are taken away."""
    ranges = [(low, high)]
    for (x0, x1), (b0, b1) in deck_openings():
        if x0 - BORDER < x < x1 + BORDER:
            ranges = [part for start, end in ranges for part in ((start, min(end, b0 - BORDER)), (max(start, b1 + BORDER), end)) if part[1] - part[0] > 0.4]
    return ranges


def ceiling(structure, start, end, top, is_old, level):
    corner = -79 if start < -79 else start
    outline = [(start, far_edge(start)), (corner, far_edge(start)), (corner, far_edge(corner + 1)), (end, far_edge(end)), (end, near_edge(end - 1)), (start, near_edge(end - 1))]
    if corner == start:
        outline = outline[2:]
    inside = [opening for opening in deck_openings() if start <= opening[0][0] and opening[0][1] <= end]
    rectangle = lambda x_range, b_range, wall=0.0: [(x_range[0] - wall, b_range[0] - wall), (x_range[1] + wall, b_range[0] - wall), (x_range[1] + wall, b_range[1] + wall), (x_range[0] - wall, b_range[1] + wall)]
    holes = [rectangle(*opening) for opening in inside]
    structure.add("smooth_ceiling", prism("h", outline, (SOFFIT, top - 0.12), holes))
    structure.add("deck_paving", prism("h", outline, (top - 0.12, top), holes))
    for opening in inside:
        structure.add("smooth_ceiling", prism("h", rectangle(*opening, BORDER), (SOFFIT - 0.2, SOFFIT), [rectangle(*opening)]))
        structure.add("vault_white", prism("h", rectangle(*opening, 0.02), (SOFFIT - 0.22, top + 0.25), [rectangle(*opening, -0.08)]))
    for x_range, b_range in WELLS:
        if start <= x_range[0] and x_range[1] <= end:
            shaft(structure, x_range, b_range, top + 0.25, level)
    if level == 2:
        return
    if is_old:
        across_beams(structure, start, end, BEAM_PITCH * (1 if level == 0 else 2), far_edge, lambda x: ROUND_RIBS_FROM, deep_beam)
    pitch = RIB_PITCH * (1 if level == 0 else 5)
    across_beams(structure, start, end, pitch, (lambda x: ROUND_RIBS_FROM) if is_old else far_edge, near_edge, round_rib)


def across_beams(structure, start, end, pitch, low, high, section):
    count = round((end - start) / pitch)
    half = (end - start) / count / 2
    for index in range(count):
        x = start + (2 * index + 1) * half
        for b_range in clear_ranges(x, low(x), high(x)):
            structure.add("soffit_concrete", prism("b", section(x, half, index), b_range), smooth=section is round_rib, plain=True)


def deep_beam(x, _half, _index):
    return [(x - 0.13, SOFFIT - BEAM_DEPTH), (x + 0.13, SOFFIT - BEAM_DEPTH), (x + 0.2, SOFFIT), (x - 0.2, SOFFIT)]


def round_rib(x, half, index):
    depth = 0.19 + 0.02 * (index * 7 % 3)
    return [(x - half, SOFFIT), (x - half * 0.72, SOFFIT - depth * 0.75), (x, SOFFIT - depth), (x + half * 0.72, SOFFIT - depth * 0.75), (x + half, SOFFIT)]


def shaft(structure, x_range, b_range, foot, level):
    """Sides of a well above the deck, up to the roofs: slats across the tracks, glass along them."""
    (x0, x1), (b0, b1) = x_range, b_range
    head = ROOF + 0.1
    for side in ((x0 - 0.12, x0), (x1, x1 + 0.12)):
        structure.add("wood_slats", box(side, (b0, b1), (foot, head)))
    for b, outwards in ((b0, -1), (b1, 1)):
        structure.add("glass", box((x0, x1), sorted((b + outwards * 0.05, b + outwards * 0.07)), (foot, head)), plain=True)
    if level:
        return
    for index in range(int((head - foot) / 0.17)):
        # Slats in front of the panels.
        height = foot + 0.1 + index * 0.17
        structure.add("wood_slats", box((x0, x0 + 0.04), (b0, b1), (height - 0.035, height + 0.035)), box((x1 - 0.04, x1), (b0, b1), (height - 0.035, height + 0.035)), plain=True)
    for b, outwards in ((b0, -1), (b1, 1)):
        across = sorted((b + outwards * 0.01, b + outwards * 0.12))
        for index in range(7):
            x = x0 + index * (x1 - x0) / 6
            structure.add("vault_white", box((x - 0.05, x + 0.05), across, (foot, head)))
        for height in (foot + 0.95, foot + 1.15, head - 0.06):
            structure.add("vault_white", box((x0, x1), across, (height - 0.03, height + 0.03)))


def is_beside_stairs(x, row):
    return any(min(top, foot) - 1.5 < x < max(top, foot) + 1.5 and abs(b - row) < 3 for top, foot, b in STAIRS)


def column_places(row, start, end):
    """Middle of the columns of a row in one part, along x."""
    if row == ROWS[2] and CONCOURSE[0] <= start < 28:
        # Beside the old building, its wall carries the deck.
        return []
    count = max(1, round((end - start) / COLUMN_PITCH))
    places = [start + (index + 0.5) * (end - start) / count for index in range(count)]
    if row == ISLANDS[1]:
        # The stairs of this island stand in the row itself.
        places = [x for x in places if not is_beside_stairs(x, row) and not IRON_CANOPY[0] < x < IRON_CANOPY[1]]
    return places


def columns(structure, start, end, level):
    half_x, half_b = COLUMN
    for row in ROWS:
        places = column_places(row, start, end)
        if row == ROWS[2] and not places:
            continue
        # The girder stops at the stairs that come through it.
        pieces = [(start, end)]
        for (x0, x1), (b0, b1) in deck_openings():
            if b0 < row < b1:
                pieces = [piece for low, high in pieces for piece in ((low, min(high, x0 - 0.1)), (max(low, x1 + 0.1), high)) if piece[1] - piece[0] > 0.5]
        for piece in pieces:
            structure.add("station_concrete", box(piece, (row - 0.55, row + 0.55), (GIRDER_BOTTOM, SOFFIT)))
        for index, x in enumerate(places):
            structure.add("station_concrete", box((x - half_x, x + half_x), (row - half_b, row + half_b), (PLATFORM - 0.6, GIRDER_BOTTOM)))
            if level == 2 or is_beside_stairs(x, row):
                continue
            band = lambda material, low, high, proud: structure.add(material, box((x - half_x - proud, x + half_x + proud), (row - half_b - proud, row + half_b + proud), (PLATFORM + low, PLATFORM + high)), plain=True)
            if row == ROWS[2]:
                band("pillar_blue_grey", -0.05, 0.95, 0.012)
                band("pillar_white", 0.95, 2.1, 0.01)
                continue
            band("pillar_green", -0.05, 1.0, 0.012)
            for side in (-1, 1):
                structure.add("pillar_yellow", box((x - half_x, x + half_x), sorted((row + side * half_b, row + side * (half_b + 0.01))), (PLATFORM + 1.0, GIRDER_BOTTOM - 0.6)), plain=True)
            if level == 0:
                fittings(structure, x, row, index)


def fittings(structure, x, row, index):
    """Electric cabinets and cable trays on one face of a pillar."""
    face = x - COLUMN[0]
    base = PLATFORM + 1.02
    if index % 2 == 0:
        structure.add("cabinet_white", box((face - 0.34, face), (row - 0.52, row + 0.42), (base, base + 1.7)), box((face - 0.28, face), (row - 0.42, row + 0.3), (base + 2.05, base + 2.5)))
        structure.add("station_joinery", box((face - 0.345, face - 0.34), (row - 0.055, row - 0.045), (base + 0.03, base + 1.67)), box((face - 0.36, face - 0.34), (row - 0.13, row - 0.1), (base + 0.8, base + 1.0)), plain=True)
        structure.add("galvanised_steel", box((face - 0.05, face), (row - 0.13, row + 0.07), (PLATFORM, base)), box((face - 0.06, face), (row - 0.4, row + 0.3), (base + 1.7, base + 2.05)))
    structure.add("station_joinery", box((face - 0.06, face), (row + 0.34, row + 0.5), (base + 0.9 if index % 2 else base + 2.5, GIRDER_BOTTOM)))


def arcade(structure, start, end, top, level):
    """Town side of platform A: pillars, a beam, and grilles towards the street."""
    structure.add("station_concrete", box((start, end), (NEAR_EDGE - 0.6, NEAR_EDGE + 0.1), (3.95, top)))
    count = max(1, round((end - start) / 4.2))
    pitch = (end - start - 1.0) / count
    for index in range(count + 1):
        x = start + 0.5 + index * pitch
        structure.add("station_concrete", box((x - 0.5, x + 0.5), (NEAR_EDGE - 0.6, NEAR_EDGE + 0.1), (-0.4, 3.95)))
        if index == count or level == 2:
            continue
        gap = (x + 0.5, x + pitch - 0.5)
        if index % 5 == 3:
            structure.add("station_concrete", box(gap, (NEAR_EDGE - 0.4, NEAR_EDGE - 0.1), (-0.4, 3.95)))
        elif level:
            structure.add("steel_mesh", box(gap, (NEAR_EDGE - 0.1, NEAR_EDGE - 0.08), (PLATFORM, 3.5)))
        else:
            for height in (PLATFORM + 0.08, 3.43):
                structure.add("vault_white", box(gap, (NEAR_EDGE - 0.12, NEAR_EDGE - 0.06), (height - 0.03, height + 0.03)))
            bars = round((gap[1] - gap[0]) / 0.19)
            for bar in range(1, bars):
                place = gap[0] + bar * (gap[1] - gap[0]) / bars
                structure.add("vault_white", round_bar((place, NEAR_EDGE - 0.09, PLATFORM + 0.1), (place, NEAR_EDGE - 0.09, 3.4), 0.012, 3), plain=True)


def street_stairs(structure, x_top, x_foot, level):
    """Concrete stairs from the terrace down to the street, seen through the arcade."""
    near, ground = (NEAR_EDGE + 0.35, NEAR_EDGE + 2.35), 0.3
    outline = [(x_foot + 0.9, ground), (x_top, DECK - 0.65), (x_top, DECK)]
    steps = 38 if level == 0 else 1
    going, rise = (x_foot - x_top) / 38, (DECK - ground) / 38
    for index in range(1, 38 if steps > 1 else 1):
        outline += [(x_top + index * going, DECK - (index - 1) * rise), (x_top + index * going, DECK - index * rise)]
    outline.append((x_foot, ground))
    structure.add("station_concrete", prism("b", outline, near), plain=True)
    for b in near if level == 0 else ():
        structure.add("galvanised_steel", pipe([(x_top, b, DECK + 0.95), (x_foot, b, ground + 0.95)], 0.025, 6))
        for index in range(12):
            share = index / 11
            foot = (x_top + (x_foot - x_top) * share, b, DECK - (DECK - ground) * share)
            structure.add("galvanised_steel", round_bar(foot, (foot[0], b, foot[2] + 0.95), 0.016, 5))


def services(structure, start, end, level):
    """Pipes and cable trays under the ceiling, mostly on the town side."""
    if level:
        return
    for b, height, radius in ((-19.0, 5.45, 0.09), (-19.35, 5.45, 0.06), (-19.0, 5.05, 0.05), (-31.6, 5.5, 0.05), (-43.9, 5.5, 0.05)):
        structure.add("galvanised_steel", round_bar((start, b, height), (end, b, height), radius, 8))
    for b in (-33.7, -46.1, -20.1):
        structure.add("galvanised_steel", box((start, end), (b - 0.2, b + 0.2), (5.42, 5.45)), box((start, end), (b - 0.2, b - 0.185), (5.45, 5.52)), box((start, end), (b + 0.185, b + 0.2), (5.45, 5.52)))
    count = round((end - start) / 6)
    for index in range(count):
        x = start + (index + 0.25) * (end - start) / count
        for b in (-33.7, -46.1, -20.1):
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
        arcade(structure, first, end, top, level)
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
    structure.add("station_concrete", box((-89.9, -89.5), (-46.5, -17), (5.72, DECK_NORTH + 0.1)), box((-79.4, -79), (-60, -46.5), (5.72, DECK_NORTH + 0.1)))
    for b in (ISLANDS[0], ISLANDS[1], -17.6):
        structure.add("station_concrete", box((-89.9, -88.3), (b - 0.8, b + 0.8), (PLATFORM - 0.6, 5.72)))
        structure.add("pillar_white", box((-89.92, -88.28), (b - 0.82, b + 0.82), (PLATFORM + 1.0, 4.2)), plain=True)
        structure.add("pillar_green", box((-89.93, -88.27), (b - 0.83, b + 0.83), (PLATFORM - 0.05, PLATFORM + 1.0)), plain=True)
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
    if name == "new_deck_2":
        street_stairs(structure, 84, 69.5, level)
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
