"""Painted units of the saloons and the platforms of the Vtu: sizes, places, dirt. Plain Python, outside_build.py reads it.

A finish is lit at night when its name starts with `interior_`: so do the names of these units.
"""

CLOTH, HARD, FLOOR_UNIT = "interior_corail_saloon_cloth", "interior_corail_saloon_hard", "interior_corail_saloon_floor"
# Unit: (side of its texture in pixels, metres between the sculpted model and the one of the game).
UNITS = {CLOTH: (2048, 0.016), HARD: (4096, 0.016), FLOOR_UNIT: (2048, 0.012)}

# Places of the seats in metres: they face the middle of the coach, where two tables stand. A row is its first distance from
# the middle, the step to the next one, how many on each half, then the middle of its seats (or pairs) across.
SECOND_ROWS = [(0.77, 0.88, 11, (0.796, -0.796))]
# The single seats are one row short at each end, where the luggage stands: 2 x (20 + 9) = 58.
FIRST_ROWS = [(0.955, 0.955, 10, (1.035, 0.525)), (0.955, 0.955, 9, (-1.03,))]
# How far the hips of a passenger are in front of the origin of a seat, and from the middle of a pair.
HIPS, HALF_PAIR = 0.13, 0.248
WINDOW_STEP = 1.964
WINDOWS = [round(WINDOW_STEP * (k - 4.5), 3) for k in range(10)]
# Both end walls of the saloon, and the glass screen between its two rooms, behind the backs of the fourth row.
SALOON_END, SCREENS = 9.96, {"first": 4.14, "second": 3.725}
# Places of the strips that go on from the last bay to the end wall, and of the last curtains, which stop before it.
LAST_STRIP, LAST_CURTAIN = 9.89, 9.645


def seats(rows, *nodes):
    """Those of the rear half are turned. The single seats of the first class stay on their side."""
    return [(node, y > 0, (x, round(y, 4), 0)) for first, step, count, across in rows for sign in (-1, 1) for k in range(count) for y in (sign * (first + step * k),) for x in across for node in nodes]


def room(name):
    both, floor = (False, True), "rubber" if name == "second" else "carpet"
    parts = [(node, turned, (0, y, 0)) for y in WINDOWS for turned in both for node in ("saloon_bay", f"saloon_wall_{name}")]
    parts += [(f"saloon_floor_{floor}", False, (0, y, 0)) for y in WINDOWS]
    for sign in (-1, 1):
        parts += [(f"saloon_strip_{name}", turned, (0, sign * LAST_STRIP, 0)) for turned in both]
        parts.append((f"saloon_strip_floor_{floor}", False, (0, sign * LAST_STRIP, 0)))
    parts += [("saloon_curtain", turned, (0, y, 0)) for turned in both for y in [WINDOW_STEP * k for k in range(-4, 5)] + [-LAST_CURTAIN, LAST_CURTAIN]]
    for turned in both:
        parts += [(node, turned, (0, -SALOON_END if turned else SALOON_END, 0)) for node in ("saloon_end", f"saloon_class_{name}", "saloon_platform", "saloon_platform_floor")]
    parts += [("saloon_end_wall_toilets", False, (0, SALOON_END, 0)), ("saloon_end_wall_plain", True, (0, -SALOON_END, 0))]
    return parts + [("saloon_screen", False, (0, SCREENS[name], 0)), ("saloon_table_double", False, (0, 0, 0))]


PARTS = {
    "second": [*room("second"), ("saloon_table_double", True, (0, 0, 0)), *seats(SECOND_ROWS, "saloon_seats_second")],
    "first": [*room("first"), ("saloon_table_single", True, (0, 0, 0)), *seats(FIRST_ROWS, "saloon_seat_first", "saloon_seat_first_shell"), *(("saloon_luggage", y > 0, (-1.03, y, 0)) for y in (-9.42, 9.42))],
}  # fmt: skip

# Nodes of each unit in the order of their names: the number that the masks get.
NODES_OF = {
    CLOTH: ["saloon_curtain", "saloon_floor_carpet", "saloon_seat_first", "saloon_strip_floor_carpet"],
    HARD: [
        "saloon_bay", "saloon_class_first", "saloon_class_second", "saloon_end", "saloon_end_wall_plain", "saloon_end_wall_toilets", "saloon_luggage", "saloon_platform", "saloon_screen",
        "saloon_seat_first_shell", "saloon_seats_second", "saloon_strip_first", "saloon_strip_second", "saloon_table_double", "saloon_table_single", "saloon_wall_first", "saloon_wall_second",
    ],
    FLOOR_UNIT: ["saloon_floor_rubber", "saloon_platform_floor", "saloon_strip_floor_rubber"],
}  # fmt: skip


def places(name):
    """Rows for the passengers in the axes of vehicle.ron, where `along` goes to the front: {along: [across]}."""
    rows = {}
    for first, step, count, across in {"second": SECOND_ROWS, "first": FIRST_ROWS}[name]:
        for sign in (-1, 1):
            for k in range(count):
                along = round(-sign * (first + step * k - HIPS), 3)
                rows.setdefault(along, []).extend(round(x + shift, 3) for x in across for shift in ((HALF_PAIR, -HALF_PAIR) if name == "second" else (0,)))
    return dict(sorted(rows.items(), reverse=True))


def looks(painting):
    """Masks and layers of each unit, see outside_build.py. Soft: what stands twenty times must not show its pattern."""
    import numpy as np
    from painting_tools import noise, ramp

    def one_of(node, unit, *names):
        return np.isin(node, [NODES_OF[unit].index(name) for name in names])

    def at(x, y, z):
        return np.stack([x, y, z], -1)

    def sat_on(places_from, y, z):
        """Where people sit, then where they lean."""
        cushion = np.exp(-(((z - 1.69) / 0.06) ** 2)) * ramp(y, -0.02, 0.1)
        return np.exp(-((places_from / 0.15) ** 2)) * (y > -0.2) * np.maximum(cushion, 0.6 * np.exp(-(((z - 2.0) / 0.2) ** 2)))

    def cloth_masks(node, x, y, z, normals):
        carpet, curtain = one_of(node, CLOTH, "saloon_floor_carpet", "saloon_strip_floor_carpet"), one_of(node, CLOTH, "saloon_curtain")
        clouds = ramp(noise(at(x, y, z), 0.35, 3), 0.3, 0.7)
        return {
            "clouds": clouds,
            "path": carpet * np.exp(-(((x + 0.25) / 0.42) ** 2)) * (0.6 + 0.4 * ramp(noise(at(x, y, z), 0.5, 3), 0.3, 0.7)),
            "sat": one_of(node, CLOTH, "saloon_seat_first") * sat_on(x, y, z),
            # Its face towards the window.
            "sun": curtain * (0.8 * ramp(normals[..., 0], 0.1, 0.6) + 0.2 * clouds),
            "hem": curtain * ramp(z, 2.05, 1.93),
        }

    def cloth_dirt(masks, hollows, edges, node, x, y, z, normals):
        return {"hollows": ramp(hollows, 0.15, 0.85), "rubbed": ramp(edges, 0.5, 0.85) * one_of(node, CLOTH, "saloon_seat_first")}

    def hard_masks(node, x, y, z, normals):
        seats_ = one_of(node, HARD, "saloon_seats_second", "saloon_seat_first_shell", "saloon_table_double", "saloon_table_single")
        pair = np.minimum(np.abs(x - HALF_PAIR), np.abs(x + HALF_PAIR))
        return {
            "clouds": ramp(noise(at(x, y, z), (0.5, 0.5, 0.35), 3), 0.3, 0.7),
            # Shoes and brooms against the foot of the walls, smoke and dust on the ceiling.
            "scuffs": ~seats_ * ramp(z, 1.62, 1.26) * (0.35 + 0.65 * ramp(noise(at(x, y, z), (0.25, 0.25, 0.05), 3), 0.42, 0.66)),
            "smoke": ramp(normals[..., 2], -0.2, -0.8) * (z > 3.3) * (0.45 + 0.55 * ramp(noise(at(x, y, z), 0.7, 3), 0.3, 0.7)),
            "sat": one_of(node, HARD, "saloon_seats_second") * sat_on(pair, y, z),
        }

    def hard_dirt(masks, hollows, edges, node, x, y, z, normals):
        shells = one_of(node, HARD, "saloon_seats_second", "saloon_seat_first_shell") * (y < -0.1)
        fine = ramp(noise(at(x, y, z), 0.03, 3), 0.35, 0.65)
        return {
            "hollows": ramp(hollows, 0.1, 0.8) * (0.6 + 0.4 * fine),
            "rubbed": ramp(edges, 0.5, 0.85) * (0.4 + 0.6 * fine),
            "scratches": ramp(noise(at(x, y, z), (0.16, 0.16, 0.007), 2), 0.72, 0.8) * shells * ramp(z, 2.15, 1.7),
        }

    def floor_masks(node, x, y, z, normals):
        large = ramp(noise(at(x, y, z), 0.6, 3), 0.3, 0.7)
        platform = one_of(node, FLOOR_UNIT, "saloon_platform_floor")
        return {"path": np.where(platform, 0.8, np.exp(-((x / 0.3) ** 2))) * (0.55 + 0.45 * large), "clouds": large, "sides": ~platform * ramp(np.abs(x), 1.0, 1.28)}

    def floor_dirt(masks, hollows, edges, node, x, y, z, normals):
        return {"hollows": ramp(hollows, 0.1, 0.7), "rubbed": ramp(edges, 0.35, 0.8) * (0.25 + 0.75 * masks["path"])}

    return {
        CLOTH: (cloth_masks, [
            ("Uneven dye", "#6A5A50", 0.95, 0.0, 0.07, "clouds"), ("Trodden pile", "#5E3A2C", 0.95, 0.0, 0.34, "path"), ("Flattened velour", "#77757A", 0.8, 0.0, 0.16, "sat"),
            ("Faded by the sun", "#E3A05C", 0.95, 0.0, 0.3, "sun"), ("Hands on the hem", "#6B4526", 0.95, 0.0, 0.25, "hem"),
            ("Dust in the folds", "#2A211C", 0.95, 0.0, 0.5, "hollows"), ("Worn edges", "#8A8688", 0.85, 0.0, 0.22, "rubbed"),
        ], cloth_dirt),
        HARD: (hard_masks, [
            ("Yellowed paint", "#B9A982", 0.5, 0.0, 0.1, "clouds"), ("Smoke and dust", "#8C7A5E", 0.75, 0.0, 0.22, "smoke"), ("Scuffs", "#4A4139", 0.7, 0.0, 0.34, "scuffs"),
            ("Polished by the passengers", "#AE3318", 0.27, 0.0, 0.24, "sat"), ("Scratches", "#8F8A80", 0.6, 0.0, 0.3, "scratches"),
            ("Dirt in the corners", "#2B241E", 0.8, 0.0, 0.55, "hollows"), ("Rubbed edges", "#C9B9A6", 0.5, 0.0, 0.07, "rubbed"),
        ], hard_dirt),
        FLOOR_UNIT: (floor_masks, [
            ("Grey dust", "#6B6256", 0.9, 0.0, 0.16, "clouds"), ("Grey path of the feet", "#77706A", 0.55, 0.0, 0.2, "path"), ("Dust along the walls", "#7A6E5E", 0.95, 0.0, 0.3, "sides"),
            ("Dirt between the studs", "#14110F", 0.9, 0.0, 0.5, "hollows"), ("Polished studs", "#6C6965", 0.42, 0.0, 0.3, "rubbed"),
        ], floor_dirt),
    }  # fmt: skip


if __name__ == "__main__":
    # Writes the rows of the passengers for vehicle.ron.
    for class_name, expected in (("second", 88), ("first", 58)):
        rows = places(class_name)
        assert sum(map(len, rows.values())) == expected, class_name
        print(class_name, *(f"(faces: {'Rear' if along > 0 else 'Front'}, along: {along}, floor: 1.235, across: {sorted(across, reverse=True)})," for along, across in rows.items()), sep="\n")
