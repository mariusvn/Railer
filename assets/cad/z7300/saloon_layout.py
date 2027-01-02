"""Painted units of the saloons of both cars: sizes, places, dirt. Plain Python: outside_build.py and saloon.py read it.

Distances `s` are millimetres behind the buffers, as in dimensions.py. Every piece is drawn on the left side around its own
origin, at its real height: turned by half a turn, it goes to the right side. Method and sources: REFERENCES.md.
"""

import math

from .dimensions import BIG_WINDOWS, BLANK, DOORS, FLOOR, NARROW_WINDOWS, SERVICE_DOOR, SMALL_WINDOW, place

# Unit: (side of its texture in pixels, metres between the sculpted model and the one of the game).
UNITS = {"interior_z7300_cloth": (2048, 0.016), "interior_z7300_hard": (4096, 0.016), "interior_z7300_floor": (2048, 0.012)}

# Partitions across the cars: (place, kind). `crew` has a solid door, `glazed` has glass beside its doors.
PARTITIONS = {
    "m": ((2485, "crew"), (5490, "crew"), (6790, "glazed"), (12600, "glazed"), (22200, "end")),
    "r": ((2485, "crew"), (3190, "crew"), (5920, "glazed"), (7220, "glazed"), (11255, "glazed"), (22150, "end")),
}
# Those on both sides of the front vestibule.
VESTIBULES = {"m": (5490, 6790), "r": (5920, 7220)}
# Passage between the cupboards and the toilets, then the vestibule of the rear doors and the wall of the inner end.
PASSAGE_LENGTH = 1190
PASSAGES = {"m": 22200, "r": 22150}
END_WALLS = {"m": 24690, "r": 24640}
# Where the lining of the gangway starts: the same for both, they meet halfway between the cars.
TUNNEL = 24750
# Rooms with seats or benches: (first, last, class).
ROOMS = {"m": ((6790, 12600, "first"), (12600, 22200, "second")), "r": ((3190, 5920, "bicycles"), (7220, 11255, "second"), (11255, 22150, "second"))}
RACKS = {"m": ((6790, 22200),), "r": ((3190, 5920), (7220, 22150))}
# Cupboard of the electrical gear behind the blank panel of a window: (side, middle).
CUPBOARD_LENGTH = 1600
CUPBOARDS = {"m": (-1, 12620 + CUPBOARD_LENGTH / 2), "r": (1, 11275 + CUPBOARD_LENGTH / 2)}

# Distances from the middle: seats, then the arms of the aisle and between two seats.
SEATS, ARMS = (522, 996), (284, 759)
# Length of a piece of floor and rack, of ceiling, in millimetres of the model. The last one of a run goes under the others.
MODULE, CEILING_MODULE, UNDER = 874.5, 1749, 1.5
# Half lengths of the linings that carry a window, behind the buffers.
LININGS = {"window": 700, "window_narrow": 363, "window_crew_m": 400, "window_crew_r": 241}
PILLARS = (("pillar_small", 150), ("pillar_middle", 370), ("pillar_wide", 600))

# Rows of seats: (place of the foot of the backs, way where they look: 1 to the rear, sides).
BOTH, LEFT, RIGHT = (1, -1), (1,), (-1,)


def rows(first, pitch, count, way, sides, kind):
    return [(first + pitch * k, way, sides, kind) for k in range(count)]


ROWS = {
    "m": [*rows(7130, 900, 3, 1, BOTH, "first"), *rows(10490, 900, 3, -1, BOTH, "first"), *rows(12910, 824, 2, 1, LEFT, "second"), *rows(14558, 824, 1, 1, BOTH, "second"), *rows(16118, 824, 8, -1, BOTH, "second")],
    "r": [*rows(7530, 854, 5, -1, BOTH, "second"), *rows(11565, 850, 2, 1, RIGHT, "second"), *rows(13265, 850, 1, 1, BOTH, "second"), *rows(15040, 850, 9, -1, BOTH, "second")],
}  # fmt: skip
# Between two rows that face each other.
TABLES = {"m": (9710, 15338), "r": (14152,)}
BENCH, FOLDING_SEATS = 4000, (3560, 4070, 4580)


def linings(car):
    """(middle, piece, millimetres behind the others) of the lining of a side, without the vestibules, which have their own."""
    service = sum(SERVICE_DOOR[car][:2]) / 2 + (5 if car == "m" else 0)
    windows = sorted([(s, "window") for s in BIG_WINDOWS[car]] + [(s, "window_narrow") for s in NARROW_WINDOWS[car]] + [(service, f"window_crew_{car}")])
    result = [(s, piece, 0) for s, piece in windows]
    first, last = VESTIBULES[car]
    # (start, end, whether each one is a partition, which a pillar may not cross).
    edges = [(2485, 2485, True), *((s - LININGS[piece], s + LININGS[piece], False) for s, piece in windows), (first, last, True), (PASSAGES[car],) * 2 + (True,)]
    edges.sort()
    for (_, a, starts_hard), (b, _, ends_hard) in zip(edges, edges[1:]):
        length = b - a
        if length < 16:
            continue
        piece, size = next((row for row in PILLARS if length <= row[1]), PILLARS[-1])
        count = math.ceil(length / size)
        for k in range(count):
            middle = a + length * (k + 0.5) / count
            if count == 1 and starts_hard != ends_hard:
                # Its spare length slides under the window.
                middle = a + size / 2 if starts_hard else b - size / 2
            result.append((middle, piece, 3 + 1.5 * (k % 2)))
    return result


def modules(first, last, length):
    """Middles of the pieces that cover a stretch, and whether it is the last one, which goes under the others."""
    a, b = place(first), place(last)
    count = math.ceil((b - a) / length - 0.01)
    return [(a + length * (k + 0.5), False) for k in range(count - 1)] + [(b - length / 2, True)]


def rack_places(car, first, last):
    """A run ends inside the walls of the passage. In the room of the bicycles it stops before the glass."""
    a, b = place(first) + 16, place(last) - 16
    share = (b - a) / MODULE
    return [a + MODULE * (k + 0.5) for k in range(math.ceil(share) if last == PASSAGES[car] else math.floor(share))]


def lamps(car):
    """Middle of each lamp of the ceiling, in millimetres of the model. Those above the vestibule do not show."""
    (*pieces, before, (end, _)) = modules(2485, PASSAGES[car], CEILING_MODULE)
    places = [y for y, _ in (*pieces, before)]
    if end - before[0] > CEILING_MODULE / 2 + 130:
        places.append(end)
    first, last = (place(s) for s in VESTIBULES[car])
    return [y for y in places if not first - 120 < y < last + 120]


def curtains(car, side):
    """(place, piece): one over a narrow pillar, one at each edge of a wide one and at each end of a room."""
    result = []
    windows = sorted([(s, 665) for s in BIG_WINDOWS[car] if (side, s) != BLANK[car]] + [(s, 327) for s in NARROW_WINDOWS[car]])
    for first, last, _ in ROOMS[car]:
        inside = [(s, half) for s, half in windows if first < s < last]
        result.append((max(inside[0][0] - inside[0][1] + 10, first + 150), "curtain_single"))
        for (a, half), (b, other) in zip(inside, inside[1:]):
            if b - other - a - half > 400:
                result += [(a + half - 10, "curtain_single"), (b - other + 10, "curtain_single")]
            else:
                result.append(((a + half + b - other) / 2, "curtain"))
        result.append((min(inside[-1][0] + inside[-1][1] - 10, last - 150), "curtain_single"))
    return result


def parts(car):
    """Every painted piece of a car: (node, is turned by half a turn, (x, y, z) in metres)."""
    found = []

    def put(name, y, side=1, x=0, z=0):
        found.append((name, side < 0, (x / 1000, y / 1000, z / 1000)))

    way, middle = CUPBOARDS[car]
    hidden = (middle - CUPBOARD_LENGTH / 2, middle + CUPBOARD_LENGTH / 2)
    start, ceilings = place(PASSAGES[car]), modules(2485, PASSAGES[car], CEILING_MODULE)
    for side in BOTH:
        for s, piece, behind in linings(car):
            if side != way or not hidden[0] < s < hidden[1]:
                put(piece, place(s), side, side * behind)
        for s, piece in curtains(car, side):
            put(piece, place(s), side)
        for run in RACKS[car]:
            places = rack_places(car, *run)
            for y in places:
                if side != way or not place(hidden[0]) < y - MODULE / 2 < y + MODULE / 2 < place(hidden[1]):
                    put("rack", y, side)
            if run[1] != PASSAGES[car]:
                put("rack_end", places[0] - MODULE / 2, side)
                put("rack_end", places[-1] + MODULE / 2, side)
        for y, is_last in ceilings:
            put("ceiling", y, side, z=UNDER * is_last)
        for doors in DOORS[car]:
            for piece in ("vestibule", "vestibule_floor"):
                put(piece, place(sum(doors) / 2), side)
    for y, is_last in ceilings:
        put("ceiling_middle", y, z=UNDER * is_last)
    for s, kind in PARTITIONS[car]:
        # Nobody sees the wall of the cab from the front.
        for side in BOTH if s > 2485 else RIGHT:
            put(f"partition_{kind}", place(s), side)
    front, rear = VESTIBULES[car]
    end = PASSAGES[car] + PASSAGE_LENGTH
    runs = [(2485, front, "floor_second"), (rear, 12600, "floor_first"), (12600, end, "floor_second")] if car == "m" else [(2485, front, "floor_second"), (rear, end, "floor_second")]
    for first, last, piece in runs:
        for y, is_last in modules(first, last, MODULE):
            put(piece, y, z=-UNDER * is_last)
    put("cupboard_side", place(middle), way)
    put("cupboard_end_left" if way > 0 else "cupboard_end_right", place(hidden[1]))
    for piece in ("passage_cupboards", "passage_toilets"):
        put(piece, start)
    if car == "r":
        # The only window of the passage that is not white.
        for s, piece, behind in ((SMALL_WINDOW["r"][1], "window_narrow", 0), (22304, "pillar_middle", 6), (23256, "pillar_small", 6)):
            put(piece, place(s), x=behind)
    put("end_wall", place(END_WALLS[car]))
    put("tunnel", place(TUNNEL))
    for s, looks_to, sides, kind in ROWS[car]:
        for side in sides:
            for x in SEATS:
                for piece in (f"seat_{kind}", f"cushions_{kind}", *(["head_second"] if kind == "second" else [])):
                    put(piece, place(s), looks_to, side * x)
            for x in ARMS:
                for piece in ("arm_first", "arm_first_pad") if kind == "first" else ("arm_second",):
                    put(piece, place(s), looks_to, side * x)
            put("seat_stand", place(s) + looks_to * 190, side)
    for s in TABLES[car]:
        for side in BOTH:
            put("table", place(s), side)
    if car == "m":
        for side in BOTH:
            put("crew_cabinet", place(2990), side)
    else:
        put("bench", place(BENCH))
        for shift in (-430, 430):
            put("bench_cloth", place(BENCH) + shift)
        for s in FOLDING_SEATS:
            for piece in ("folding", "folding_cloth"):
                put(piece, place(s), -1)
    return found


PARTS = {car: parts(car) for car in ("m", "r")}


def seats_ron():
    """Rows of the passengers, as in build/saloons/seats_z7300.ron: hips 15 cm in front of the backs."""
    lines = []
    for body, car in enumerate(("m", "r")):
        # The trailer is turned in the game.
        turn = 1 if car == "m" else -1
        lines += [f"            // body {body}", "            seat_rows: ["]
        for s, way, sides, _ in ROWS[car]:
            along = -(place(s) + way * 150) * turn / 1000
            across = sorted((round(side * x * turn / 1000, 3) for side in sides for x in SEATS), reverse=True)
            lines.append(f"                (faces: {'Rear' if way * turn > 0 else 'Front'}, along: {round(along, 3)}, floor: {FLOOR / 1000}, across: {across}),")
        lines.append("            ],")
    return "\n".join(lines)


def looks(painting):
    """Masks and layers of each unit, see outside_build.py. In service and cleaned: dirt at the foot and in the corners, rubbed
    edges, nothing that shows at once on all the copies of a piece. The patterns of the cloths are masks too."""
    import numpy as np

    from painting_tools import noise, ramp

    # The nodes have the order of their names, as in bake_unit.py.
    names = sorted(("arm_first_pad", "bench_cloth", "curtain", "curtain_single", "cushions_first", "cushions_second", "folding_cloth"))
    is_one_of = lambda number, *wanted: np.isin(number, [names.index(name) for name in wanted])
    low = FLOOR / 1000

    def marks(a, b, pitch, shape):
        """Repeats a small drawing, one row out of two moved by half a step."""
        u = (a / pitch[0] + 0.5 * (np.floor(b / pitch[1]) % 2)) % 1 * pitch[0]
        return shape(u, b % pitch[1])

    def stroke(u, v, start, end, half):
        (u0, v0), du, dv = start, end[0] - start[0], end[1] - start[1]
        along = np.clip(((u - u0) * du + (v - v0) * dv) / (du * du + dv * dv), 0, 1)
        return ramp(np.hypot(u - u0 - along * du, v - v0 - along * dv), half + 0.0006, half - 0.0006)

    def cloth_masks(number, x, y, z, normals):
        places = np.stack([x, y, z], -1)
        is_second, is_first = is_one_of(number, "bench_cloth", "cushions_second", "folding_cloth"), is_one_of(number, "cushions_first", "arm_first_pad")
        is_curtain = is_one_of(number, "curtain", "curtain_single")
        # Across the cloth, and up the back or forwards on the cushion.
        is_side = (np.abs(normals[..., 0]) > 0.72) | (number == names.index("bench_cloth"))
        a, b = np.where(is_side, y, x), np.where(np.abs(normals[..., 2]) > 0.72, np.where(is_side, x, y), z)
        # The white cloth of the head rests hangs over them.
        is_bare = (z > low + 0.945) & (np.abs(x) < 0.09)
        return {
            "dashes": is_second * marks(a, b, (0.062, 0.052), lambda u, v: stroke(u, v, (0.012, 0.044), (0.032, 0.012), 0.0013)),
            "yellow": is_second * marks(a, b, (0.062, 0.052), lambda u, v: np.maximum(stroke(u, v, (0.037, 0.034), (0.039, 0.043), 0.0028), stroke(u, v, (0.046, 0.034), (0.048, 0.043), 0.0028))),
            "coral": is_first * ~is_bare * marks(a, b, (0.055, 0.045), lambda u, v: np.maximum(stroke(u, v, (0.012, 0.018), (0.021, 0.021), 0.002), stroke(u, v, (0.024, 0.022), (0.033, 0.025), 0.002))),
            "sun": is_curtain * ramp(noise(places, (0.3, 0.12, 0.5), 3), 0.3, 0.75),
            "rubbed": is_second * ramp(noise(places, 0.25, 3), 0.3, 0.7) * ramp(np.abs(x), 0.2, 0.06),
        }

    def cloth_dirt(masks, hollows, edges, number, x, y, z, normals):
        places = np.stack([x, y, z], -1)
        hands = is_one_of(number, "cushions_first") * ramp(z, low + 0.94, low + 1.0) * ramp(np.abs(x), 0.1, 0.18)
        hands = np.maximum(hands, 0.7 * is_one_of(number, "arm_first_pad")) * (0.4 + 0.6 * ramp(noise(places, 0.06, 3), 0.3, 0.7))
        return {"hollows": ramp(hollows, 0.1, 0.8) * np.where(is_one_of(number, "curtain", "curtain_single"), 1, 0.6), "hands": hands}

    def hard_masks(number, x, y, z, normals):
        places = np.stack([x + 3.7 * number, y, z], -1)
        return {
            "clouds": ramp(noise(places, 0.5, 4), 0.32, 0.75),
            "foot": ramp(z, low + 0.22, low) * (np.abs(normals[..., 2]) < 0.7) * (0.35 + 0.65 * ramp(noise(places, (0.1, 0.1, 0.05), 3), 0.3, 0.65)),
        }

    def hard_dirt(masks, hollows, edges, number, x, y, z, normals):
        places = np.stack([x + 3.7 * number, y, z], -1)
        return {
            "hollows": ramp(hollows, 0.12, 0.85) * (0.5 + 0.5 * ramp(noise(places, 0.12, 3), 0.3, 0.7)),
            "rubbed": ramp(edges, 0.56, 0.8) * ramp(noise(places, 0.02, 3), 0.45, 0.62),
            "scratches": ramp(noise(places, (0.006, 0.006, 0.12), 2), 0.8, 0.86) * ramp(noise(places, 0.3, 2), 0.5, 0.7) * (np.abs(normals[..., 2]) < 0.6),
        }

    def floor_masks(number, x, y, z, normals):
        places = np.stack([x + 3.7 * number, y, z], -1)
        aisle = ramp(np.abs(x), 0.42, 0.2)
        return {
            "clouds": ramp(noise(places, (0.35, 0.5, 0.35), 4), 0.35, 0.7),
            "stains": ramp(noise(places, (0.16, 0.2, 0.16), 4), 0.52, 0.72) * (0.35 + 0.65 * aisle),
            "walked": aisle * (0.45 + 0.55 * ramp(noise(places, 0.25, 3), 0.3, 0.7)),
            "sides": ramp(np.abs(x), 1.1, 1.32) * ramp(noise(places, 0.1, 3), 0.25, 0.6),
        }

    def floor_dirt(masks, hollows, edges, number, x, y, z, normals):
        places = np.stack([x + 3.7 * number, y, z], -1)
        return {"hollows": ramp(hollows, 0.1, 0.7) * (0.5 + 0.5 * ramp(noise(places, 0.1, 3), 0.3, 0.7)), "rubbed": ramp(edges, 0.55, 0.8) * 0.8}

    return {
        "interior_z7300_cloth": (cloth_masks, [
            ("Rubbed cloth", "#8886B8", 0.9, 0.0, 0.35, "rubbed"), ("White dashes", "#D6D7E6", 0.95, 0.0, 0.85, "dashes"), ("Yellow marks", "#D3BC66", 0.95, 0.0, 0.95, "yellow"),
            ("Coral marks", "#C9694A", 0.95, 0.0, 0.8, "coral"), ("Faded by the sun", "#B5392C", 0.95, 0.0, 0.3, "sun"), ("Hands and hair", "#7A5A2C", 0.9, 0.0, 0.35, "hands"),
            ("Shade of the folds", "#1B1418", 0.95, 0.0, 0.42, "hollows"),
        ], cloth_dirt),
        "interior_z7300_hard": (hard_masks, [
            ("Aged paint", "#B9AE98", 0.5, 0.0, 0.06, "clouds"), ("Dirt at the foot", "#4A4036", 0.8, 0.0, 0.4, "foot"), ("Dirt in the hollows", "#2A2521", 0.85, 0.0, 0.38, "hollows"),
            ("Rubbed edges", "#8E8678", 0.55, 0.0, 0.12, "rubbed"), ("Scratches", "#77706A", 0.6, 0.0, 0.25, "scratches"),
        ], hard_dirt),
        "interior_z7300_floor": (floor_masks, [
            ("Clouds", "#857A69", 0.6, 0.0, 0.16, "clouds"), ("Walked on", "#6A5F51", 0.5, 0.0, 0.2, "walked"), ("Brown stains", "#5A4530", 0.6, 0.0, 0.2, "stains"),
            ("Dust along the walls", "#4B4238", 0.9, 0.0, 0.35, "sides"), ("Dirt in the hollows", "#3A322A", 0.85, 0.0, 0.5, "hollows"), ("Bare edges", "#B4B0A6", 0.45, 0.4, 0.5, "rubbed"),
        ], floor_dirt),
    }  # fmt: skip
