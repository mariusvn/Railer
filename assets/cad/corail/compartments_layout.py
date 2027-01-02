"""Painted units of the inside of the couchette coach: sizes, places, dirt. Plain Python, outside_build.py reads it.

A finish is lit at night when its name starts with `interior_`: so do the names of these units.
"""

BAY, FLOOR = 1.89, 1.235
CENTRES = [BAY * (k - 5) for k in range(11)]
# Tops of the three berths above the floor, their middle along the berth and across the compartment.
BERTHS = (0.43, 1.18, 1.91)
BERTH_ALONG, BED_MIDDLE = 0.4, 0.62
# Ends of the corridor: its doors, the passages beside the toilets.
CORRIDOR_DOOR, PASSAGE = 10.4325, 11.08
# The door leaf slides towards the front.
DOOR_OPEN = -0.655

# Compartment 0 is the attendant's. Each other one: by night or by day, its door, its curtain, its blind, then what lies on its
# berths: lower, middle and upper one of the front side, then of the rear side. m made, u used, f folded, - bare.
ATTENDANT = 0
COMPARTMENTS = {
    1: ("night", "open", "gathered", "half", "mfu fmf"),
    2: ("day", "open", "gathered", "", "--f ---"),
    3: ("day", "closed", "gathered", "half", "--- ---"),
    4: ("night", "closed", "drawn", "full", "umm muf"),
    5: ("day", "open", "gathered", "", "--- ---"),
    6: ("night", "open", "gathered", "", "f-f f-f"),
    7: ("day", "closed", "gathered", "", "--- --f"),
    8: ("day", "open", "gathered", "half", "--- --f"),
    9: ("night", "closed", "drawn", "half", "muf mfm"),
    10: ("night", "open", "gathered", "", "fmf f-f"),
}
BEDDING = {"m": "couchette_bed_made", "u": "couchette_bed_used", "f": "couchette_bed_folded"}


def is_door_open(k):
    return k != ATTENDANT and COMPARTMENTS[k][1] == "open"


def parts():
    placed = []

    def add(node, x=0.0, y=0.0, z=0.0, turned=False):
        placed.append((node, turned, (round(x, 4), round(y, 4), round(z, 4))))

    for k, y in enumerate(CENTRES):
        add("couchette_room", y=y)
        add("couchette_corridor", y=y)
        add("couchette_leaf", y=y + DOOR_OPEN * is_door_open(k))
        if k:
            add("couchette_map" if k % 2 else "couchette_folding_seat", y=y - BAY / 2)
        if k == ATTENDANT:
            add("couchette_attendant", y=y)
            add("couchette_berth_lower", BERTH_ALONG, y, turned=True)
            add("couchette_berth", BERTH_ALONG, y, FLOOR + BERTHS[2], True)
            add("couchette_bed_folded", 0, y - BED_MIDDLE, FLOOR + BERTHS[2])
            add("couchette_curtain_drawn", y=y)
            continue
        mode, _, curtain, blind, bedding = COMPARTMENTS[k]
        add("couchette_ladder", y=y)
        add(f"couchette_straps_{mode}", y=y)
        add(f"couchette_curtain_{curtain}", y=y)
        if blind:
            add(f"couchette_blind_{blind}", y=y)
        for side, beds in zip((-1, 1), bedding.split()):
            add("couchette_berth_lower", BERTH_ALONG, y, turned=side < 0)
            add("couchette_berth", BERTH_ALONG, y, FLOOR + BERTHS[2], side < 0)
            if mode == "day":
                add("couchette_berth_back", BERTH_ALONG, y, turned=side < 0)
            else:
                add("couchette_berth", BERTH_ALONG, y, FLOOR + BERTHS[1], side < 0)
            for height, bed in zip(BERTHS, beds):
                if bed != "-":
                    add(BEDDING[bed], 0, y + side * BED_MIDDLE, FLOOR + height)
    for end, name in ((-1, "front"), (1, "rear")):
        add("couchette_corridor_door", y=end * CORRIDOR_DOOR)
        add("couchette_passage", y=end * PASSAGE)
        add(f"couchette_platform_wall_{name}")
        add("couchette_platform", turned=end < 0)
    return placed


# Unit: (side of its texture in pixels, metres between the sculpted model and the one of the game).
CLOTH, HARD = "interior_corail_couchette_cloth", "interior_corail_couchette_hard"
UNITS = {CLOTH: (2048, 0.02), HARD: (4096, 0.02)}
# What a coach has besides its plain `inside_...`: (node, is turned by half a turn, place in metres).
PARTS = parts()
# The masks tell the nodes of a unit by their rank in this order.
NODE_NAMES = {
    CLOTH: sorted(f"couchette_{name}" for name in ("bed_folded", "bed_made", "bed_used", "berth", "berth_back", "berth_lower", "blind_full", "blind_half", "curtain_drawn", "curtain_gathered", "straps_day", "straps_night")),
    HARD: sorted(f"couchette_{name}" for name in ("attendant", "corridor", "corridor_door", "folding_seat", "ladder", "leaf", "map", "passage", "platform", "platform_wall_front", "platform_wall_rear", "room")),
}


def looks(painting):
    """Masks and layers of each unit, see outside_build.py. Soft wear: each piece is there up to eleven times."""
    import numpy as np
    from painting_tools import noise, ramp
    from weathering import box

    def clouds(node, x, y, z, normals):
        return {"clouds": ramp(noise(np.stack([x + 3 * node, y, z], -1), 0.6, 4), 0.35, 0.72)}

    def is_node(unit, node, *wanted):
        return np.isin(node, [NODE_NAMES[unit].index(f"couchette_{name}") for name in wanted])

    def cloth_dirt(masks, hollows, edges, node, x, y, z, normals):
        places = np.stack([x + 3 * node, y, z], -1)
        is_berth = is_node(CLOTH, node, "berth", "berth_back", "berth_lower")
        fine, middle = noise(places, 0.05, 3), noise(places, 0.25, 3)
        # Trousers and hands polish the front edge.
        front = ramp(y, 0.42, 0.33) * (0.35 + 0.65 * ramp(middle, 0.3, 0.65))
        return {
            "film": 0.6 * ramp(middle, 0.35, 0.75) + 0.4 * ramp(fine, 0.4, 0.7),
            "hollows": ramp(hollows, 0.06, 0.7),
            "rubbed": is_berth * np.maximum(front, ramp(edges, 0.5, 0.8) * ramp(fine, 0.35, 0.6)),
        }

    def hard_dirt(masks, hollows, edges, node, x, y, z, normals):
        places = np.stack([x + 3 * node, y, z], -1)
        fine, middle, large = noise(places, 0.04, 3), noise(places, 0.2, 3), noise(places, 0.8, 3)
        upright, height = 1 - np.abs(normals[..., 2]) ** 2, z - FLOOR
        in_room, in_corridor = is_node(HARD, node, "room"), is_node(HARD, node, "corridor", "passage")
        # Dust along the walls, and a path polished in the middle of the floor.
        floor = (normals[..., 2] > 0.8) * (height < 0.05)
        from_path = np.where(in_corridor, np.abs(x + 0.93) / 0.3, np.where(in_room, np.abs(y) / 0.38, np.abs(x) / 1.1))
        # What the berths keep from the light, on the partitions.
        shade = np.zeros_like(z)
        for top in (BERTHS[0], BERTHS[2]):
            below = np.exp(-np.maximum(top - 0.12 - height, 0) / 0.1)
            shade = np.maximum(shade, np.where(height < top, below, 0.7 * np.exp(-np.maximum(height - top, 0) / 0.06)))
        on_partition = in_room * (np.abs(y) > 0.9) * (x > -0.53)
        in_corner = in_room * np.exp(-np.abs(0.93 - np.abs(y)) / 0.05) * (np.abs(y) < 0.925)
        return {
            "film": (0.35 + 0.65 * ramp(large, 0.3, 0.7)) * (0.3 + 0.7 * ramp(middle, 0.3, 0.7)) * (0.35 + 0.65 * ramp(height, 1.4, 0.0)),
            "hollows": ramp(hollows, 0.07, 0.7) * (0.6 + 0.6 * ramp(middle, 0.25, 0.75)),
            "kicks": upright * ramp(height, 0.32, 0.02) * (0.3 + 0.7 * ramp(noise(places, (0.12, 0.12, 0.03), 3), 0.42, 0.68)),
            "floor": floor * (0.25 + 0.75 * ramp(from_path + 0.5 * (middle - 0.5), 0.55, 1.05)),
            "polish": floor * ramp(from_path + 0.6 * (middle - 0.5), 0.75, 0.2) * (0.5 + 0.5 * fine),
            "hands": upright * box(height, 0.85, 1.35, 0.15) * ramp(middle, 0.52, 0.72) * (in_corridor | is_node(HARD, node, "leaf", "corridor_door")),
            "shade": np.maximum(on_partition * shade, 0.5 * in_corner),
            "rubbed": ramp(edges, 0.55, 0.8) * ramp(fine, 0.42, 0.6),
        }

    return {
        CLOTH: (clouds, [
            ("Faded cloth", "#A08D78", 0.8, 0.0, 0.05, "clouds"), ("Film of dust", "#6B5F50", 0.85, 0.0, 0.08, "film"),
            ("Dirt in the folds", "#1E1712", 0.9, 0.0, 0.5, "hollows"), ("Rubbed edges", "#8A6752", 0.5, 0.0, 0.22, "rubbed"),
        ], cloth_dirt),
        HARD: (clouds, [
            ("Yellowed paint", "#B9A67C", 0.6, 0.0, 0.08, "clouds"), ("Shade of the berths", "#2A221B", 0.8, 0.0, 0.42, "shade"), ("Film of dirt", "#6A5C4A", 0.7, 0.0, 0.14, "film"),
            ("Dust of the floor", "#6F6250", 0.95, 0.0, 0.34, "floor"), ("Polished path", "#54483E", 0.42, 0.0, 0.3, "polish"), ("Kicks", "#39302A", 0.8, 0.0, 0.4, "kicks"),
            ("Greasy hands", "#5B4C3C", 0.38, 0.0, 0.14, "hands"), ("Dirt in the hollows", "#1D1712", 0.9, 0.0, 0.62, "hollows"), ("Rubbed edges", "#A29C90", 0.45, 0.2, 0.3, "rubbed"),
        ], hard_dirt),
    }  # fmt: skip
