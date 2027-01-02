"""Where everything stands in the saloons, once as data: the sides, the seats, the units and their wear. Plain Python:
outside_build.py places the parts with it, saloon_*.py draw them.

python assets/cad/z56300/saloon_layout.py writes the places of the passengers, for vehicle.ron.

Lengths in millimetres, `s` towards the rear as in dimensions.py. The engine lights at night the finishes whose name starts
with `interior_`.
"""

import math

# Unit: (side of its texture in pixels, metres between the sculpted model and the one of the game).
UNITS = {"interior_z56300_cloth": (2048, 0.014), "interior_z56300_hard": (4096, 0.016), "interior_z56300_floor": (2048, 0.01)}
LINING = 95
# Half of the aisle, middles of the two seats of a side.
AISLE, SEATS_X = 318, (570, 1075)
LOW, HIGH, MIDDLE, DOOR = 375, 2325, 985, 622
# From a joint: end of the gangway, faces of the screen of the doors, edge of its step and its height.
GANGWAY, SCREEN, STEP = 362, (2150, 2250), (2470, 803)
CABINET, UPPER_END, STAIRS_CLOSE = 2515, 2487, 3560
WINDOW_MARGIN = 45
# Half widths of windows, and the heights of each row.
WIDE, SMALL = 640, 205
LOW_Z, HIGH_Z, MIDDLE_Z, DOOR_Z, SQUARE_Z = (1080, 1925), (3010, 3770), (1790, 2620), (1340, 2190), (2290, 2765)
DOOR_STAIRS_WINDOW = (9133, 10413, *HIGH_Z)

# Length of side: (room, half of its length, window or nothing).
BAYS = {
    "bay_low": ("low", 872, (-WIDE, WIDE, *LOW_Z)),
    "bay_low_small": ("low", 418, (-SMALL, SMALL, *LOW_Z)),
    "bay_low_plain": ("low", 264, None),
    "bay_high": ("high", 872, (-WIDE, WIDE, *HIGH_Z)),
    "bay_high_small": ("high", 432, (-SMALL, SMALL, *HIGH_Z)),
    "bay_high_plain": ("high", 300, None),
    "bay_platform": ("middle", 895, (-655, 655, *MIDDLE_Z)),
    "bay_platform_plain": ("middle", 80, None),
    "bay_door_window": ("door", 860, (-475, 475, *DOOR_Z)),
    "bay_door_wide": ("door", 875, (-WIDE, WIDE, *DOOR_Z)),
    "bay_door_plain": ("door", 200, None),
}


def frame(low, high, heights, opens=False, outer=None):
    """(pane, hole of the wall around it, whether its top opens)."""
    first, last = outer or (low, high)
    return (low, high, *heights), (first - WINDOW_MARGIN, last + WINDOW_MARGIN, heights[0] - WINDOW_MARGIN, heights[1] + WINDOW_MARGIN), opens


PLATFORM = (-655, 655)
FRAMES = {
    "frame_low": frame(-WIDE, WIDE, LOW_Z),
    "frame_low_open": frame(-WIDE, WIDE, LOW_Z, True),
    "frame_low_small": frame(-SMALL, SMALL, LOW_Z),
    "frame_high": frame(-WIDE, WIDE, HIGH_Z),
    "frame_high_open": frame(-WIDE, WIDE, HIGH_Z, True),
    "frame_high_small": frame(-SMALL, SMALL, HIGH_Z),
    "frame_platform": frame(-615, 615, MIDDLE_Z, False, PLATFORM),
    "frame_platform_open": frame(-615, 615, MIDDLE_Z, True, PLATFORM),
    "frame_platform_rear": frame(-615, 655, MIDDLE_Z, True, PLATFORM),
    "frame_platform_front": frame(-655, 615, MIDDLE_Z, True, PLATFORM),
    "frame_door": frame(-475, 475, DOOR_Z),
    "frame_door_wide": frame(-WIDE, WIDE, DOOR_Z),
    "frame_door_wide_open": frame(-WIDE, WIDE, DOOR_Z, True),
    "frame_square": frame(-392.5, 392.5, SQUARE_Z),
}
# Two lengths that overlap a little are this far apart, so that they do not flicker.
APART = 0.8
LEFT, RIGHT = 1, -1


class Car:
    """Parts of a car, placed in the axes of its `Side` in cars.py. `middle` is that of its body."""

    def __init__(self, middle):
        self.middle, self.parts, self.rows = middle, [], []

    def put(self, node, s, x=0, z=0, turned=False):
        self.parts.append((node, bool(turned), (x, s - self.middle, z)))

    def side(self, node, s, side=LEFT, z=0, lift=0):
        """A part drawn on the left. `lift` is how far it stands off the wall, or over the floor."""
        self.put(node, s, -side * lift, z - lift, side == RIGHT)

    def bay(self, name, s, side=LEFT, frame=None, lift=0):
        self.side(name, s, side, lift=lift)
        self.side(f"{name}_light", s, side, lift=lift)
        if frame:
            self.side(frame, s, side)

    def span(self, node, length, s0, s1, side=LEFT, z=0, is_bay=False):
        """As many copies as needed from s0 to s1. They overlap."""
        reach = 40 if is_bay else 10
        s0, s1 = s0 - reach, s1 + reach
        count = max(1, math.ceil((s1 - s0) / length - 0.002))
        for k in range(count):
            s = s0 + length / 2 + (k * (s1 - s0 - length) / (count - 1) if count > 1 else 0)
            lift = APART * (k % 2 + 1.5) if is_bay else APART * (k % 2 + 1)
            self.bay(node, s, side, lift=lift) if is_bay else self.side(node, s, side, z, lift)

    def pair(self, side, s, floor, direction):
        """Two seats with their backs at `s`. They look to the rear when `direction` is 1."""
        for x in SEATS_X:
            for node in ("seat_cloth", "seat_shell"):
                self.put(node, s, side * x, floor, direction < 0)
        drawn = "pair_to_rear" if direction * side > 0 else "pair_to_front"
        self.put(drawn, s, 0, floor, side == RIGHT)
        self.rows.append((side, s + 150 * direction - self.middle, floor, direction))

    def folding(self, s, xs, direction):
        for x in xs:
            for node in ("folding_cloth", "folding_hard"):
                self.put(node, s, x, DOOR, direction < 0)

    def folding_side(self, places, side, x=1374):
        for s in places:
            for node in ("folding_side_cloth", "folding_side_hard"):
                self.put(node, s, side * x, DOOR - 110, side == RIGHT)

    def joint(self, s, is_rear, has_stairs, shift=0):
        """What is at a joint. The stairs are on the left at the front joint, on the right at the rear one."""
        at = lambda distance: s - distance if is_rear else s + distance
        for node in ("gangway", "gangway_floor"):
            self.put(node, s, turned=is_rear)
        names = ("stairs_joint", "stairs_joint_light", "steps_joint", "landing_light") if has_stairs else ("screen", "screen_glass", "screen_step")
        for node in names:
            self.put(node, at(0 if has_stairs else shift), turned=is_rear)
        for side in (LEFT, RIGHT):
            low, high = sorted((at(GANGWAY), at(2106 if has_stairs else SCREEN[0] + shift)))
            self.span("floor_high", 1744, low, high, side, MIDDLE)

    def doors(self, s):
        for side in (LEFT, RIGHT):
            self.bay("door_bay", s, side)
        for x in (-560, 560):
            self.put("pole", s, x)

    def both_ways(self):
        """A car between two joints: the other half is this one, turned."""
        self.parts += [(node, not turned, (-x, -y, z)) for node, turned, (x, y, z) in self.parts]
        self.rows += [(-side, -y, floor, -direction) for side, y, floor, direction in self.rows]
        return self

    def turned(self):
        """The rear car, drawn with its cab in front."""
        self.parts = [(node, not turned, (-x, -y, z)) for node, turned, (x, y, z) in self.parts]
        self.rows = [(-side, -y, floor, -direction) for side, y, floor, direction in self.rows]
        return self

    def placed(self):
        return [(node, turned, tuple(round(value / 1000, 5) for value in place)) for node, turned, place in self.parts]


def rows_between(s0, s1, pitch=872):
    """Backs of the rows of a room: they look at its middle."""
    count = int((s1 - s0) // pitch)
    step = (s1 - s0) / count
    return [(s0 + k * step + 120, 1) if k < count / 2 else (s0 + (k + 1) * step - 120, -1) for k in range(count)]


def face_to_face(car, rows, floor, side):
    """Table where two rows look at each other."""
    for (a, first), (b, second) in zip(rows, rows[1:]):
        if first > 0 > second:
            car.put("table", (a + b) / 2, 0, floor, side == RIGHT)


def double(length):
    car = Car(length / 2)
    count = 4 if length < 14500 else 5
    last = 4290 + (count - 1) * 1744
    for k in range(count):
        car.bay("bay_low", 4290 + k * 1744, frame="frame_low_open" if k == 1 else "frame_low")
    car.bay("bay_low_small", last + 1290, frame="frame_low_small")
    car.span("bay_high_plain", 600, STAIRS_CLOSE, 4298, is_bay=True)
    car.bay("bay_high_small", 4730, frame="frame_high_small")
    for k in range(count - 1):
        car.bay("bay_high", 6034 + k * 1744, frame="frame_high_open" if k == count - 2 else "frame_high")
    car.bay("bay_high_small", last + 1260, frame="frame_high_small", lift=APART)
    car.bay("bay_platform", length - 1255, frame="frame_platform_rear")
    car.span("floor_low", 1744, 3115, length - CABINET, z=LOW)
    car.span("floor_high", 1744, STAIRS_CLOSE, length - UPPER_END, z=HIGH)
    car.joint(0, False, True)
    for room, floor in (((3600, length - 2640), LOW), ((4450, length - 2640), HIGH)):
        rows = rows_between(*room)
        for s, direction in rows:
            car.pair(LEFT, s, floor, direction)
        face_to_face(car, rows, floor, LEFT)
    car.put("luggage_rack", 4200, 0, HIGH)
    car.pair(LEFT, length - 1990, MIDDLE, 1)
    car.pair(LEFT, length - 465, MIDDLE, -1)
    return car.both_ways()


def single():
    car, length = Car(5010), 10020
    for s, is_rear in ((0, False), (length, True)):
        car.joint(s, is_rear, False)
        inwards = -1 if is_rear else 1
        for side in (LEFT, RIGHT):
            # On the right the front of the car is the rear of the left side, turned.
            car.bay("bay_platform", s + inwards * 1255, side, "frame_platform" if (side == LEFT) != is_rear else "frame_platform_open")
            car.pair(side, s + inwards * 480, MIDDLE, inwards)
            car.pair(side, s + inwards * 1950, MIDDLE, -inwards)
        car.folding(s + inwards * SCREEN[1], (-1050, -600, 600, 1050), inwards)
        car.doors(s + inwards * 3200)
    for side in (LEFT, RIGHT):
        car.bay("bay_door_window", 5010, side, "frame_door")
        car.span("floor_door", 1900, SCREEN[1], length - SCREEN[1], side, DOOR)
    car.folding_side((4560, 5010, 5460), LEFT)
    car.put("bicycles", 5010, 0, 0, True)
    return car


def end_front(car):
    """Room behind the cab, its screen, as far as the vestibule."""
    for node in ("front_room", "front_room_light"):
        car.put(node, 0)
    for node in ("screen", "screen_glass", "screen_step"):
        car.put(node, 6175 - SCREEN[0])
    for side in (LEFT, RIGHT):
        car.side("frame_square", 5272.5, side)
        car.side("floor_high", 6175 - 872, side, MIDDLE)
        car.pair(side, 5800, MIDDLE, -1)
    car.folding(6275, (-1050, -600, 600, 1050), 1)


def end_single():
    car, joint = Car(9300), 14300
    end_front(car)
    car.joint(joint, True, False, 150)
    for side in (LEFT, RIGHT):
        car.bay("bay_platform", joint - 1255, side, "frame_platform_front" if side == LEFT else "frame_platform_rear")
        car.bay("bay_platform_plain", joint - 2228, side, lift=APART)
        car.pair(side, joint - 465, MIDDLE, -1)
        car.pair(side, joint - 1950, MIDDLE, 1)
        car.span("floor_door", 1900, 6275, joint - SCREEN[1] - 150, side, DOOR)
    car.folding(joint - SCREEN[1] - 150, (-1050, -600, 600, 1050), -1)
    car.bay("bay_door_wide", 7040, LEFT, "frame_door_wide")
    car.span("bay_door_plain", 400, 7915, 9999, is_bay=True)
    car.bay("bay_door_wide", 7140, RIGHT, "frame_door_wide")
    car.bay("bay_door_wide", 8890, RIGHT, "frame_door_wide_open")
    car.bay("bay_door_plain", 9800, RIGHT, lift=APART)
    car.put("toilets", 0)
    car.folding_side((6800, 7240, 7680), RIGHT)
    car.doors(10950)
    return car


def end_double():
    car, joint = Car(11757.5), 19215
    end_front(car)
    car.joint(joint, True, True)
    car.doors(7225)
    for node in ("stairs_door", "stairs_door_light", "steps_door", "blind"):
        car.put(node, 0)
    for side in (LEFT, RIGHT):
        car.span("floor_door", 1900, 6275, 8176, side, DOOR)
    window = lambda k: joint - 4216 - k * 1742
    for side, count in ((LEFT, 3), (RIGHT, 4)):
        for k in range(count):
            car.bay("bay_low", window(k), side, "frame_low_open" if k == 1 else "frame_low", APART * (k % 2))
            if k:
                car.bay("bay_high", window(k), side, "frame_high_open" if k == 3 else "frame_high", APART * (k % 2))
        car.bay("bay_high_small", joint - 4690, side, "frame_high_small", 2 * APART)
    car.side("frame_high_open", window(3), LEFT)
    car.span("bay_low_plain", 528, 10116, 10645, LEFT, is_bay=True)
    car.span("bay_low_plain", 528, 15870, joint - CABINET, LEFT, is_bay=True)
    car.span("bay_low_plain", 528, 8374, 8902, RIGHT, is_bay=True)
    car.span("bay_high_plain", 600, 14956, joint - UPPER_END, LEFT, is_bay=True)
    car.span("bay_high_plain", 600, 14956, joint - STAIRS_CLOSE, RIGHT, is_bay=True)
    car.span("bay_high_plain", 600, 8347, 8903, RIGHT, is_bay=True)
    car.span("floor_low", 1744, 8575, joint - CABINET, LEFT, LOW)
    car.span("floor_low", 1744, 8375, joint - 3115, RIGHT, LOW)
    car.span("floor_high", 1744, 10644, joint - UPPER_END, LEFT, HIGH)
    car.span("floor_high", 1744, 8347, joint - STAIRS_CLOSE, RIGHT, HIGH)
    car.bay("bay_platform", joint - 1255, LEFT, "frame_platform_rear")
    rows = rows_between(8525, joint - 2540)
    for floor in (LOW, HIGH):
        # The stairs of the doors take the first rows of the left side, those of the joint the last ones of the right side.
        left = rows[2:] if floor == LOW else rows[3:]
        right = [*rows[:-2], (rows[-2][0] - 95, -1)] if floor == LOW else rows[:-2]
        for side, kept in ((LEFT, left), (RIGHT, right)):
            for s, direction in kept:
                car.pair(side, s, floor, direction)
            face_to_face(car, kept, floor, side)
    car.put("luggage_rack", 10930, 0, HIGH)
    car.put("luggage_rack", joint - 4050, 0, HIGH, True)
    car.pair(LEFT, joint - 1990, MIDDLE, 1)
    car.pair(LEFT, joint - 465, MIDDLE, -1)
    return car.turned()


CARS = {1: end_single(), 2: double(15445), 3: single(), 4: double(13695), 5: single(), 6: end_double()}
# Parts of each `saloon_<car>` node: (node, is turned by half a turn, place in metres).
PARTS = {number: car.placed() for number, car in CARS.items()}


def seats_ron():
    """Hips of the passengers, as vehicle.ron wants them: `along` towards the front."""
    lines = []
    for number, car in CARS.items():
        lines.append(f"        // body: {number - 1}")
        grouped = {}
        for side, y, floor, direction in car.rows:
            grouped.setdefault((-round(y / 1000, 3), floor, direction), []).extend(side * x / 1000 for x in SEATS_X)
        for (place, floor, direction), across in sorted(grouped.items(), key=lambda row: (row[0][1], -row[0][0])):
            lines.append(f"                (faces: {'Rear' if direction > 0 else 'Front'}, along: {place:g}, floor: {floor / 1000:g}, across: {sorted(across, reverse=True)}),")
    return "\n".join(lines)


# Leaves of the cloth, on the back of a seat: (x, z, angle in degrees, length), in metres from the middle of the seat and its floor.
LEAVES = [
    (0.11, 0.885, 60, 0.05), (0.145, 0.85, 15, 0.055), (0.09, 0.84, 120, 0.05), (0.12, 0.8, 35, 0.06), (0.06, 0.795, 150, 0.052), (0.075, 0.75, 80, 0.055),
    (0.02, 0.745, 165, 0.05), (0.045, 0.705, 20, 0.06), (-0.02, 0.69, 130, 0.055), (0.01, 0.655, 65, 0.05), (-0.045, 0.64, 170, 0.055), (-0.01, 0.605, 30, 0.055),
    (-0.075, 0.6, 115, 0.052), (-0.05, 0.56, 50, 0.055), (-0.11, 0.55, 155, 0.05), (-0.085, 0.515, 15, 0.055), (-0.13, 0.5, 100, 0.045), (0.165, 0.9, 95, 0.04),
]  # fmt: skip
STEM = [(0.15, 0.93), (0.1, 0.82), (0.04, 0.73), (-0.01, 0.65), (-0.06, 0.57), (-0.12, 0.49)]


FLOOR_NODES = ("floor_door", "floor_high", "floor_low", "gangway_floor", "screen_step", "steps_door", "steps_joint")


def looks(painting):
    """Masks and layers of each unit: a maintained train in service, soft, since the same pieces stand side by side."""
    import numpy as np
    from painting_tools import noise, ramp


    def branches(x, z):
        """Leaves on a bent stem."""
        result = np.zeros_like(x)
        for a, b, angle, length in LEAVES:
            turn = math.radians(angle)
            along, across = (x - a) * math.cos(turn) + (z - b) * math.sin(turn), (z - b) * math.cos(turn) - (x - a) * math.sin(turn)
            half = length / 2
            shape = across**2 / (0.3 * half) ** 2 - (1 - (along / half) ** 2) * np.clip(1 - 0.35 * along / half, 0.3, None)
            result = np.maximum(result, ramp(shape, 0.12, -0.12))
        for (a, b), (c, d) in zip(STEM, STEM[1:]):
            share = np.clip(((x - a) * (c - a) + (z - b) * (d - b)) / ((c - a) ** 2 + (d - b) ** 2), 0, 1)
            result = np.maximum(result, ramp(np.hypot(x - a - share * (c - a), z - b - share * (d - b)), 0.0035, 0.0018))
        return result

    def places_of(node, x, y, z):
        return np.stack([x + 3.1 * node, y, z], -1)

    def cloth_masks(node, x, y, z, normals):
        places, is_seat = places_of(node, x, y, z), node == 2
        on_back = is_seat & (normals[..., 1] > 0.5) & (z > 0.47)
        return {
            "branches": branches(x, z) * on_back,
            "rubbed": ramp(noise(places, 0.11, 4), 0.35, 0.75) * 0.5 + 0.5 * np.exp(-((x / 0.13) ** 2)) * is_seat,
            "weave": ramp(noise(places, 0.004, 2), 0.35, 0.65),
        }

    def cloth_dirt(masks, hollows, edges, node, x, y, z, normals):
        places = places_of(node, x, y, z)
        return {"hollows": ramp(hollows, 0.15, 0.85), "worn": ramp(edges, 0.5, 0.85) * ramp(noise(places, 0.05, 3), 0.3, 0.7), "grime": ramp(normals[..., 2], 0.5, 0.95) * ramp(y, 0.28, 0.44) * ramp(noise(places, 0.07, 3), 0.3, 0.65)}

    # Floor of each part of the hard unit, in the order of their names. What stands on any floor is drawn from zero.
    rooms = {"low": LOW, "high": HIGH, "middle": MIDDLE, "door": DOOR}
    names = sorted({node for parts in PARTS.values() for node, *_ in parts if not node.endswith(("_light", "_glass", "_cloth")) and node not in FLOOR_NODES})
    floor_of = lambda name: rooms[BAYS[name][0]] if name in BAYS else {"stairs_joint": MIDDLE, "gangway": MIDDLE, "front_room": MIDDLE}.get(name, DOOR if name in ("door_bay", "stairs_door", "screen", "toilets", "pole") else 0)
    floors = np.array([floor_of(name) for name in names]) / 1000

    def hard_masks(node, x, y, z, normals):
        places = places_of(node, x, y, z)
        return {"clouds": ramp(noise(places, 0.8, 4), 0.35, 0.75), "fine": ramp(noise(places, 0.012, 2), 0.72, 0.84)}

    def hard_dirt(masks, hollows, edges, node, x, y, z, normals):
        places, upright = places_of(node, x, y, z), 1 - np.abs(normals[..., 2]) ** 2
        height = z - floors[node]
        height = np.where(height < -0.02, 9, height)
        streaks = ramp(noise(places, (0.25, 0.25, 0.012), 3), 0.55, 0.72)
        return {
            "foot": ramp(height, 0.22, 0.0) * upright * (0.35 + 0.65 * ramp(noise(places, 0.12, 4), 0.3, 0.7)),
            "scuffs": ramp(height, 0.5, 0.1) * upright * streaks * ramp(noise(places, 0.3, 2), 0.4, 0.6),
            "hollows": ramp(hollows, 0.12, 0.85) * (0.6 + 0.4 * ramp(noise(places, 0.15, 3), 0.3, 0.7)),
            "worn": ramp(edges, 0.5, 0.85) * ramp(noise(places, 0.04, 3), 0.35, 0.65),
            "ledges": ramp(normals[..., 2], 0.7, 0.98) * ramp(noise(places, 0.2, 4), 0.3, 0.7),
        }

    def floor_masks(node, x, y, z, normals):
        places, flat = places_of(node, x, y, z), ramp(normals[..., 2], 0.6, 0.95)
        return {
            "light_specks": ramp(noise(places, 0.0045, 1), 0.78, 0.86) * flat,
            "dark_specks": ramp(noise(places + 9, 0.0055, 1), 0.78, 0.86) * flat,
            # The aisle is walked on: dull in its middle, dirt along its edges.
            "aisle": np.exp(-((x / 0.26) ** 2)) * flat * (0.5 + 0.5 * ramp(noise(places, (0.1, 0.5, 0.1), 3), 0.3, 0.7)),
            "film": ramp(noise(places, 0.45, 4), 0.35, 0.7) * flat,
        }

    def floor_dirt(masks, hollows, edges, node, x, y, z, normals):
        places = places_of(node, x, y, z)
        return {"hollows": ramp(hollows, 0.12, 0.8), "scuffs": ramp(noise(places, (0.006, 0.22, 0.05), 3), 0.66, 0.78) * ramp(noise(places, 0.4, 2), 0.45, 0.65), "foot": ramp(np.abs(normals[..., 1]), 0.6, 0.9) * ramp(noise(places, 0.08, 3), 0.3, 0.7)}

    return {
        "interior_z56300_cloth": (cloth_masks, [
            ("Branches of the cloth", "#7488A3", 0.9, 0.0, 0.85, "branches"), ("Weave", "#241A33", 0.95, 0.0, 0.22, "weave"), ("Flattened pile", "#7A6880", 0.85, 0.0, 0.16, "rubbed"),
            ("Dirt of the front edge", "#2B2226", 0.95, 0.0, 0.3, "grime"), ("Dirt in the seams", "#150F18", 0.95, 0.0, 0.5, "hollows"), ("Worn edges", "#8A7A8E", 0.85, 0.0, 0.25, "worn"),
        ], cloth_dirt),
        "interior_z56300_hard": (hard_masks, [
            ("Aged plastic", "#CFC7B2", 0.5, 0.0, 0.1, "clouds"), ("Dust on the ledges", "#8F887A", 0.85, 0.0, 0.16, "ledges"), ("Dirt at the foot", "#5D5549", 0.75, 0.0, 0.34, "foot"),
            ("Marks of shoes", "#3A3733", 0.7, 0.0, 0.4, "scuffs"), ("Dirt in the hollows", "#2E2A25", 0.85, 0.0, 0.42, "hollows"), ("Rubbed edges", "#8E8C88", 0.5, 0.0, 0.18, "worn"),
        ], hard_dirt),
        "interior_z56300_floor": (floor_masks, [
            ("Light specks", "#9A9C9C", 0.7, 0.0, 0.5, "light_specks"), ("Dark specks", "#1E1F21", 0.75, 0.0, 0.55, "dark_specks"), ("Film of dirt", "#47413A", 0.8, 0.0, 0.22, "film"),
            ("Walked on", "#77736C", 0.6, 0.0, 0.2, "aisle"), ("Marks of shoes", "#222120", 0.7, 0.0, 0.3, "scuffs"), ("Dirt of the risers", "#2A2622", 0.85, 0.0, 0.35, "foot"), ("Dirt in the hollows", "#171512", 0.9, 0.0, 0.6, "hollows"),
        ], floor_dirt),
    }  # fmt: skip


if __name__ == "__main__":
    print(seats_ron())
    print(f"        // {sum(2 * len(car.rows) for car in CARS.values())} seats, without the folding ones")
