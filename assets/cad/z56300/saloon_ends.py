"""Ends of the saloons: gangway, stairs and the cabinet beside them, screens of the vestibules, toilets, room behind the cab.

They are drawn from the joint in front of them: `s` grows into the car, the stairs are on the left. Half a turn makes the end
at the other joint.
"""

from dataclasses import dataclass

from .dimensions import *
from .saloon_layout import GANGWAY, SCREEN, STEP
from .saloon_rooms import DOOR_CEILING, LOW_CEILING, MIDDLE_CEILING, ROOMS, high_casing, lining, low_section, outline_above, wall_details
from .saloon_tools import *
from .skin import SKIN, facing

SILL = STRINGER = 420
ALU = "regio_steel"


@dataclass(frozen=True)
class Stairs:
    """Places along the car. `front` and `rear` are the faces of the cabinet on the right, `close` the wall below the stairs,
    `reach` where the lengths of the upper room begin on the left."""

    base: float
    ceiling: float
    left_from: float
    bulkhead: float
    front: float
    rear: float
    start: float
    count: int
    run: float
    close: float
    reach: float

    @property
    def sign(self):
        return self.rear - 48

    @property
    def upper(self):
        return self.rear - 28

    @property
    def top(self):
        return self.start + (self.count - 1) * self.run

    @property
    def rise(self):
        return (HIGH_FLOOR - self.base) / self.count


JOINT = Stairs(MIDDLE_FLOOR, MIDDLE_CEILING, GANGWAY, 1775, 2150, 2515, 1750, 8, 226, 3560, 3560)
DOOR_STAIRS = Stairs(DOOR_FLOOR, DOOR_CEILING, 8175, 8178, 8175, 8375, 8225, 10, 211, 10330, 10644)
ROOM_OF = {JOINT: "front", DOOR_STAIRS: "door"}


def post(mesh, level, x, s, z0, z1, radius=17):
    """Upright pole with its cups."""
    if level == 0:
        rail(mesh, 0, [(x, s, z0), (x, s, z1)], radius)
        sides = 20 if is_sculpted() else 8
        mesh.turned(ALU, "z", (x, s, z0), [(0, 0), (0, 44), (7, 40), (16, 20), (16, 0)], sides)
        mesh.turned(ALU, "z", (x, s, z1), [(0, 0), (-16, 0), (-16, 20), (-7, 40), (0, 44)], sides)


def screen_of_trains(mesh, x0, x1, s, z0, z1, to_rear, lines, text_height=34):
    """Dark display with amber letters. They are baked: nothing shines by day but the lamps."""
    direction = 1 if to_rear else -1
    pillow_box(mesh, 0, "regio_shell", (x0, x1), (s, s + direction * 62), (z0, z1), 24, "y")
    if is_sculpted():
        place = lambda a, b, depth: (a if not to_rear else -a, s + direction * (62 - depth), b)
        # Read from the side that it looks at: to the right is towards -x for who looks at the front.
        reading = (lambda a, b, depth: (-a, s + 62 - depth, b)) if to_rear else (lambda a, b, depth: (a, s - 62 + depth, b))
        first, last = sorted((-x0, -x1)) if to_rear else (x0, x1)
        board = Board(mesh, reading, "regio_amber")
        board.area(Polygon(rounded_outline(first + 22, last - 22, z0 + 22, z1 - 22, 12, 5)), "regio_display", 1)
        for k, words in enumerate(lines):
            board.text(first + 50, z1 - 40 - (k + 1) * text_height * 1.5, text_height, words, lift=1.6)


def cabinet(mesh, level, p):
    """Technical cabinet on the right, from the gangway side to the lower room, with soft corners on the aisle."""
    count, outer = steps(level, 4, 10), 1394
    path = lambda *points: rounded(points, 60, count)
    low = path((-outer, p.front), (-AISLE, p.front), (-AISLE, p.rear), (-outer, p.rear))
    high = path((-outer, p.front), (-AISLE, p.front), (-AISLE, p.sign))
    top = p.ceiling + 3
    for line, z0, z1 in ((low, p.base if p is DOOR_STAIRS else 640, LOW_CEILING), (high, LOW_CEILING, top)):
        # Seen from outside the cabinet: turned around its own middle.
        solid = [[(x, s, z) for x, s in line] for z in (z0, z1)]
        surface(mesh, "regio_wall", solid, (20000, (p.front + p.rear) / 2, (z0 + z1) / 2))
    section_low = low_section(AISLE).intersection(box(0, LOW_FLOOR, 1500, p.base if p is DOOR_STAIRS else 640))
    upright(mesh, "regio_skirting", mirrored_shape(section_low), p.rear, True)
    if is_sculpted():
        front = lambda a, b, depth: (a, p.front + depth, b)
        rear = lambda a, b, depth: (-a, p.rear - depth, b)
        for place, x0, foot in ((front, -1290, p.base + 120), (rear, 400, LOW_FLOOR + 260)):
            for z0, z1 in ((foot, foot + 800), (foot + 815, foot + 1500)):
                panel_line(mesh, place, box(x0, z0, x0 + 880, z1))
                screws(mesh, place, [(x0 + 30, z0 + 30), (x0 + 850, z0 + 30), (x0 + 30, z1 - 30), (x0 + 850, z1 - 30)])
        sign(mesh, front, -480, p.base + 1560, 100, 100, "regio_sign_red", "SOS")
        sign(mesh, front, -620, p.base + 1560, 110, 60, "regio_slot", "WC")
        sign(mesh, rear, 360, LOW_FLOOR + 1330, 110, 60, "regio_slot", "WC")
    if level == 0:
        screen_of_trains(mesh, -1150, -560, p.rear - 2, LOW_FLOOR + 1420, LOW_FLOOR + 1640, True, ("Prochain arrêt", "Narbonne"))
        rail(mesh, 0, [(-AISLE + 2, p.rear - 60, LOW_FLOOR + 820), (-AISLE + 44, p.rear - 60, LOW_FLOOR + 860), (-AISLE + 44, p.rear - 60, LOW_FLOOR + 1500), (-AISLE + 2, p.rear - 60, LOW_FLOOR + 1540)], 13, bend=40)


def mirrored_shape(shape):
    from shapely.affinity import scale

    return scale(shape, -1, 1, origin=(0, 0))


def stairs(level, p):
    """Stairs to the upper room, and everything around them, without the steps."""
    mesh, room = FacetMesh(), ROOM_OF[p]
    if level == 2:
        mesh.polygon("regio_wall", [(1300, p.left_from, 1500), (1300, p.close, 1500), (1300, p.close, 2200), (1300, p.left_from, 2200)])
        return mesh
    upper = outline_above(level, "high", p.base)
    sheltered = lambda x0, x1, z0, z1: box(x0, z0, x1, z1)
    both = upper.union(mirrored_shape(upper))
    # Wall and ceiling before the stairs.
    if p is JOINT:
        half = p.bulkhead - p.left_from
        lining(mesh, level, room, p.left_from, p.bulkhead)
        wall_details(mesh, p.left_from, p.bulkhead, MIDDLE_FLOOR, 2830)
        for finish, points in ROOMS[room][2](level):
            along_car(mesh, coarse_finish(finish) if finish == "regio_ceiling" else finish, points, p.left_from, p.bulkhead, (0, p.left_from + half / 2, 2000))
        level_plate(mesh, coarse_finish("regio_ceiling"), box(-8, p.bulkhead - 12, STRINGER + 22, p.sign + 3), p.ceiling + 2, False)
        level_plate(mesh, coarse_finish("regio_ceiling"), box(-AISLE - 62, p.front - 12, -8, p.sign + 3), p.ceiling + 2, False)
    else:
        level_plate(mesh, coarse_finish("regio_ceiling"), box(-AISLE - 62, p.front - 12, STRINGER + 22, p.sign + 3), p.ceiling + 2, False)
    level_plate(mesh, coarse_finish("regio_ceiling"), box(-AISLE - 62, p.sign - 3, 0, p.upper + 20), LOW_CEILING + 2, False)
    level_plate(mesh, coarse_finish("regio_ceiling"), box(0, p.sign - 3, STRINGER + 3, 3430 if p is JOINT else p.close + 12), LOW_CEILING + 2, False)
    # Over the head of the first steps, then the end of the upper room.
    upright(mesh, "regio_wall", both.intersection(sheltered(STRINGER + 20, 1500, p.ceiling, 4300)), p.bulkhead, True)
    upright(mesh, "regio_wall", both.intersection(sheltered(-1500, STRINGER + 20, HIGH_FLOOR, 4300)), p.upper, True, [("regio_skirting", box(-1500, HIGH_FLOOR, 500, HIGH_FLOOR + 95))])
    height = max(z for x, z in both.intersection(box(STRINGER + 19, 3900, STRINGER + 21, 4300)).exterior.coords)
    side_wall(mesh, "regio_wall", box(p.bulkhead, p.ceiling, p.upper, height), STRINGER + 20, True)
    upright(mesh, "regio_wall", Polygon([(-AISLE, LOW_CEILING), (STRINGER, LOW_CEILING), (STRINGER, p.base), (STRINGER + 20, p.base), (STRINGER + 20, p.ceiling + 3), (-AISLE, p.ceiling + 3)]), p.sign, False)
    # Side of the stairs towards the aisle.
    line = lambda s: p.base + 205 + (s - p.start) * p.rise / p.run
    stringer = Polygon([(p.start - 30, p.base), (p.sign, p.base), (p.sign, line(p.sign)), (p.start - 30, line(p.start - 30))])
    for x, to_left in ((STRINGER, False), (STRINGER + 20, True)):
        side_wall(mesh, "regio_wall", stringer, x, to_left)
    surface(mesh, "regio_skirting", [[(x, s, z) for x in (STRINGER, STRINGER + 20)] for s, z in ((p.start - 30, p.base), (p.start - 30, line(p.start - 30)), (p.sign, line(p.sign)))], (STRINGER + 10, p.start - 500, 4000))
    low = Polygon([(p.sign, p.base if p is DOOR_STAIRS else 640), (p.rear, p.base if p is DOOR_STAIRS else 640), (p.rear, LOW_FLOOR), (p.close, LOW_FLOOR), (p.close, LOW_CEILING), (p.sign, LOW_CEILING)])
    side_wall(mesh, "regio_wall", low, STRINGER, False, [("regio_skirting", box(p.rear, LOW_FLOOR, p.close, LOW_FLOOR + 95))])
    section_low = low_section(STRINGER)
    upright(mesh, "regio_wall", section_low, p.close, True)
    # Parapet around the well.
    parapet = HIGH_FLOOR + 640
    side_wall(mesh, "regio_wall", box(p.sign, p.base, p.top, parapet), STRINGER + 20, True)
    side_wall(mesh, "regio_wall", box(p.upper, HIGH_FLOOR, p.top, parapet), STRINGER, False)
    for s0, s1 in ((p.upper, p.top),):
        bend = [(STRINGER, parapet), (STRINGER + 3, parapet + 12), (STRINGER + 17, parapet + 12), (STRINGER + 20, parapet)]
        along_car(mesh, "regio_wall", bend, s0, s1, (STRINGER + 10, s0, 5000))
    facing(mesh, "regio_wall", [(STRINGER, p.top, HIGH_FLOOR), (STRINGER + 20, p.top, HIGH_FLOOR), (STRINGER + 20, p.top, parapet), (STRINGER, p.top, parapet)], (0, 1, 0))
    # Wall beside the steps, from the lower floor to the casing of the upper room.
    holes = []
    if p is DOOR_STAIRS:
        from .saloon_layout import DOOR_STAIRS_WINDOW, WINDOW_MARGIN as margin

        s0, s1, z0, z1 = DOOR_STAIRS_WINDOW
        holes = [area(s0 - margin, s1 + margin, z0 - margin, z1 + margin, 110 if level == 0 else 0, steps(level))]
    sheet(mesh, INNER, "regio_wall", area(p.bulkhead - (4 if p is DOOR_STAIRS else 0), p.close, p.base, 3800), holes)
    if p.reach > p.close:
        sheet(mesh, INNER, "regio_wall", area(p.close, p.reach, HIGH_FLOOR, 3800), holes)
    for finish, points in high_casing(level):
        if finish == "light":
            continue
        if finish != "regio_ceiling":
            along_car(mesh, finish, points, p.bulkhead, p.reach, (0, p.close, 3000))
            continue
        cut = next(k for k, (x, _) in enumerate(points) if x < STRINGER + 20)
        (xa, za), (xb, zb) = points[cut - 1], points[cut]
        edge = (STRINGER + 20, za + (zb - za) * (xa - STRINGER - 20) / (xa - xb))
        along_car(mesh, coarse_finish(finish), [*points[:cut], edge], p.bulkhead, p.reach, (0, p.close, 3000))
        along_car(mesh, coarse_finish(finish), [edge, *points[cut:]], p.upper, p.reach, (0, p.close, 3000))
    cabinet(mesh, level, p)
    if level == 0:
        rise = p.rise / p.run
        at = lambda s, up: p.base + p.rise + (s - p.start) * rise + up
        for up in (620, 900):
            rail(mesh, 0, [(STRINGER + 60, p.start + 20, at(p.start, up - 260)), (STRINGER + 60, p.start + 30, at(p.start, up)), (STRINGER + 60, p.sign - 20, at(p.sign - 20, up))], 14, bend=90)
            rail(mesh, 0, [(1330, p.start + 60, at(p.start + 60, up - 40)), (1285, p.start + 90, at(p.start + 90, up)), (1265, p.top - 60, at(p.top - 60, up)), (1262, p.top + 120, at(p.top, up - 10))], 14, bend=60)
        post(mesh, 0, STRINGER + 10, p.start - 55, p.base, p.ceiling)
        # Rail and pole at the top, on the edge of the well.
        rail(mesh, 0, [(STRINGER + 10, p.upper + 14, parapet + 260), (STRINGER + 10, p.top - 10, parapet + 260), (STRINGER + 10, p.top - 10, parapet)], 15, bend=90)
        screen_of_trains(mesh, -430, 190, p.upper - 2, HIGH_FLOOR + 1420, HIGH_FLOOR + 1620, True, ("liO  Narbonne 14:26",), 46)
        # Television on the landing of the aisle.
        if is_sculpted():
            place = lambda a, b, depth: (a, p.sign + depth, b)
            sign(mesh, place, -200, LOW_CEILING + 120, 120, 120, "regio_slot", "2", "regio_sign_white")
            sign(mesh, place, -60, LOW_CEILING + 120, 220, 120, "regio_slot", "Salle")
            wall = lambda a, b, depth: (-a, p.upper - depth, b)
            panel_line(mesh, wall, box(-250, HIGH_FLOOR + 120, 1000, HIGH_FLOOR + 1000))
            panel_line(mesh, wall, box(560, HIGH_FLOOR + 1040, 1000, HIGH_FLOOR + 1380))
            sign(mesh, wall, 600, HIGH_FLOOR + 1220, 100, 120, "regio_sign_red", "SOS")
            side = lambda a, b, depth: (STRINGER + depth, -a, b)
            panel_line(mesh, side, box(-p.close + 60, LOW_FLOOR + 200, -p.rear - 200, LOW_FLOOR + 1400))
            grille = lambda a, b, depth: (-a, p.bulkhead - depth, b)
            Board(mesh, grille, "regio_slot").area(box(-1000, p.ceiling + 300, -620, p.ceiling + 306), lift=1)
            for k in range(14):
                Board(mesh, grille, "regio_slot").area(box(-1000, p.ceiling + 300 + 24 * k, -620, p.ceiling + 312 + 24 * k), lift=1)
    return mesh


def steps_of(level, p):
    """Treads, risers, landings: the floor of the same place."""
    mesh, tread = FacetMesh(), "regio_floor"
    if level == 2:
        return nothing()
    x0, x1 = STRINGER + 20, 1394
    for k in range(p.count):
        s, low, high = p.start + k * p.run, p.base + k * p.rise, p.base + (k + 1) * p.rise
        facing(mesh, tread, [(x0, s + 12, low), (x1, s + 12, low), (x1, s, high - 26), (x0, s, high - 26)], (0, -1, 0))
        nose = [(s, high - 26), (s, high - 7), (s + 7, high), (s + 46, high)]
        for (a, za), (b, zb) in zip(nose, nose[1:]):
            facing(mesh, ALU, [(x0, a, za), (x1, a, za), (x1, b, zb), (x0, b, zb)], (0, -1, 1))
        if k < p.count - 1:
            facing(mesh, tread, [(x0, s + 46, high), (x1, s + 46, high), (x1, s + p.run + 12, high), (x0, s + p.run + 12, high)], (0, 0, 1))
        if is_sculpted():
            for j in range(3):
                level_plate(mesh, "regio_slot", box(x0, s + 12 + 10 * j, x1, s + 16 + 10 * j), high + 0.5, True)
    landing = Polygon([(0, p.upper), (STRINGER, p.upper), (STRINGER, p.top + 46), (1385, p.top + 46), (1385, p.reach), (0, p.reach)])
    level_plate(mesh, tread, landing, HIGH_FLOOR, True)
    # Floor of the passage, then the steps down to the lower room.
    passage = box(-AISLE, p.front, STRINGER, p.rear)
    if p is JOINT:
        passage = passage.union(box(-1385, 2106, STRINGER, p.front + 1))
    level_plate(mesh, tread, passage, p.base, True)
    count = 4 if p is JOINT else 2
    drop = (p.base - LOW_FLOOR) / count
    for k in range(count):
        s, high = p.rear + k * 200, p.base - k * drop
        facing(mesh, tread, [(-AISLE, s, high - drop), (STRINGER, s, high - drop), (STRINGER, s, high - 24), (-AISLE, s, high - 24)], (0, 1, 0))
        facing(mesh, ALU, [(-AISLE, s, high - 24), (STRINGER, s, high - 24), (STRINGER, s - 3, high + 0.6), (-AISLE, s - 3, high + 0.6)], (0, 1, 0))
        facing(mesh, ALU, [(-AISLE, s - 3, high + 0.6), (STRINGER, s - 3, high + 0.6), (STRINGER, s - 44, high + 0.6), (-AISLE, s - 44, high + 0.6)], (0, 0, 1))
        if k < count - 1:
            level_plate(mesh, tread, box(-AISLE, s, STRINGER, s + 200), high - drop, True)
            facing(mesh, "regio_skirting", [(-AISLE, s, LOW_FLOOR), (-AISLE, s + 200, LOW_FLOOR), (-AISLE, s + 200, high - drop), (-AISLE, s, high - drop)], (-1, 0, 0))
    return mesh


def gangway(level):
    """From the middle of the joint to the end wall of the car: folds of the bellows, rounded white surround, its rails."""
    mesh, count = FacetMesh(), steps(level, 4, 14)

    def section_at(grow):
        half = [(560, 985), (640, 1010), (930 + grow, 1380), (965 + grow, 1560), (965 + grow, 2885 + grow), (0, 2885 + grow)]
        return [half[0], *rounded(half[1:], 330, count)[0:]]

    def ring(s, grow):
        half = section_at(grow)
        return [(x, s, z) for x, z in half] + [(-x, s, z) for x, z in half[-2::-1]]

    eye = (0, 150, 1900)
    if level == 2:
        return nothing()
    folds = [(0, 25)] + [(190 * (k + 0.5) / 2, 0) if not k % 2 else (190 * (k + 0.5) / 2, 25) for k in range(2)] + [(190, 25)]
    if is_sculpted():
        folds = [(190 * k / 96, 25 * abs(math.cos(math.pi * k / 16)) ** 0.7) for k in range(97)]
    if level:
        folds = [(0, 10), (190, 10)]
    surface(mesh, "regio_bellows", [ring(s, grow) for s, grow in folds], eye)
    surround = [(190, 25), (192, -16), (206, -30), (300, -30), (340, -20), (GANGWAY, 22)] if level == 0 else [(190, 10), (GANGWAY, 10)]
    surface(mesh, "regio_shell", [ring(s, grow) for s, grow in surround], eye)
    opening = Polygon([(x, z) for x, _, z in ring(0, surround[-1][1])])
    room = outline_above(level, "front", MIDDLE_FLOOR)
    upright(mesh, "regio_wall", room.union(mirrored_shape(room)).buffer(3, join_style="mitre").intersection(box(-1500, MIDDLE_FLOOR, 1500, MIDDLE_CEILING + 3)).difference(opening), GANGWAY, True)
    if level == 0:
        for side in (-1, 1):
            rail(mesh, 0, [(side * 900, 262, 1365), (side * 830, 262, 1420), (side * 660, 300, 1420), (side * 600, 330, 1260), (side * 640, 262, 1020)], 15, "regio_handle", 8, 110)
        # Case of the fire extinguisher.
        pillow_box(mesh, 0, "regio_shell", (985, 1225), (GANGWAY - 2, GANGWAY + 130), (2215, 2640), 45, "y")
        if is_sculpted():
            place = lambda a, b, depth: (-a, GANGWAY + 130 - depth, b)
            panel_line(mesh, place, box(-1205, 2240, -1005, 2615))
            Board(mesh, place, "regio_sign_red").area(Polygon(rounded_outline(-1160, -1050, 2262, 2480, 40, 8)), lift=1)
            sign(mesh, place, -1160, 2510, 110, 80, "regio_sign_red", "EXT")
    return mesh


def gangway_floor(level):
    mesh = FacetMesh()
    if level == 2:
        return nothing()
    plates = [("regio_steel", box(-566, 190, 566, 262)), ("regio_steel", box(-566, 0, 566, 34))]
    level_plate(mesh, "regio_floor_dark", box(-566, 0, 566, GANGWAY), MIDDLE_FLOOR + 1, True, plates)
    if is_sculpted():
        for x in range(-500, 501, 125):
            for s in (210, 242):
                level_plate(mesh, "regio_slot", Point(x, s).buffer(6), MIDDLE_FLOOR + 2, True)
    return mesh


def screen(level):
    """Between the seats on the high floor and the doors: low panels with round corners, posts, and the beam of the ceiling."""
    mesh, (s0, s1) = FacetMesh(), SCREEN
    if level == 2:
        return nothing()
    middle = (s0 + s1) / 2
    for side in (-1, 1):
        part = FacetMesh()
        top, count = 1760, steps(level, 4, 12)
        outline = [(AISLE + 12, DOOR_FLOOR - 4), (1300, DOOR_FLOOR - 4), (1300, top), *rounded([(1300, top), (AISLE + 12, top), (AISLE + 12, DOOR_FLOOR - 4)], 170, count)[1:-1]]
       
        if level == 0:
            loft(part, "regio_wall", [[(x, s, z) for x, z in aligned(outline, inset)] for s, inset in ((s0 + 18, 10), (s0 + 24, 2), (s0 + 34, 0), (s1 - 16, 0), (s1 - 6, 2), (s1, 10))])
        else:
            part.prism("regio_wall", "y", outline, (s0 + 20, s1))
        # Post against the side, which covers the end of both linings.
        part.box("regio_wall", (1268, 1392), (s0 - 4, s1 + 4), (DOOR_FLOOR - 4, MIDDLE_CEILING - 90), without=("top", "bottom"))
        mesh.add(part if side > 0 else part.mirrored())
    # Hollow end of the casings above the seats.
    gap = outline_above(level, "front", 2600, 500).difference(outline_above(level, "middle", 2600, 0).buffer(0.05))
    for part in getattr(gap, "geoms", [gap]):
        for shape in (part, mirrored_shape(part)):
            upright(mesh, "regio_wall", shape, s0 - 6, True)
    mesh.box("regio_wall", (-1392, 1392), (s0 - 2, s1 + 2), (DOOR_CEILING - 4, MIDDLE_CEILING + 6), without=("top",))
    if level == 0:
        for side in (-1, 1):
            rail(mesh, 0, [(side * 352, s1 + 30, 1000), (side * 352, s1 + 30, 1660), (side * 430, s1 + 30, 2200), (side * 430, s1 + 30, DOOR_CEILING)], 16, bend=160)
            for z in (1080, 1600):
                mesh.turned("regio_rail", "y", (side * 352, s1, z), [(0, 0), (0, 20), (30, 12), (30, 0)], 12 if is_sculpted() else 6)
            if is_sculpted():
                place = lambda a, b, depth: (-a, s1 - depth, b)
                panel_line(mesh, place, box(min(-side * 420, -side * 1230), 720, max(-side * 420, -side * 1230), 930))
                screws(mesh, place, [(-side * 450, 750), (-side * 1200, 750), (-side * 450, 900), (-side * 1200, 900)])
        screen_of_trains(mesh, 560, 1160, s0 - 1, 2420, 2640, False, ("Prochain arrêt", "Narbonne"))
        if is_sculpted():
            place = lambda a, b, depth: (-a, s1 + 2 - depth, b)
            sign(mesh, place, -520, 2830, 300, 84, "regio_slot", "Sortie")
    return mesh


def aligned(outline, inset):
    """The outline drawn in by `inset`, with as many points: each one goes towards the inside of its corner."""
    result, count = [], len(outline)
    for k, (x, z) in enumerate(outline):
        (xa, za), (xb, zb) = outline[k - 1], outline[(k + 1) % count]
        a, b = math.hypot(x - xa, z - za) or 1, math.hypot(xb - x, zb - z) or 1
        normal = (-(z - za) / a - (zb - z) / b, (x - xa) / a + (xb - x) / b)
        size = math.hypot(*normal) or 1
        result.append((x + inset * normal[0] / size, z + inset * normal[1] / size))
    return result


def screen_step(level):
    """Two steps of the aisle between the doors and the high floor."""
    mesh, (s0, s1) = FacetMesh(), SCREEN
    if level == 2:
        return nothing()
    low, mid, high, end = DOOR_FLOOR, STEP[1], MIDDLE_FLOOR, STEP[0]
    half = AISLE + 14
    level_plate(mesh, "regio_floor", box(-half, s0 - 2, half, s1 - 40), high + 0.8, True)
    for s, bottom, top in ((s1, mid, high), (end, low, mid)):
        facing(mesh, "regio_floor", [(-half, s, bottom), (half, s, bottom), (half, s, top - 24), (-half, s, top - 24)], (0, 1, 0))
        facing(mesh, ALU, [(-half, s, top - 24), (half, s, top - 24), (half, s - 4, top), (-half, s - 4, top)], (0, 1, 0))
        facing(mesh, ALU, [(-half, s - 4, top), (half, s - 4, top), (half, s - 40, top), (-half, s - 40, top)], (0, 0, 1))
    level_plate(mesh, "regio_floor", box(-half, s1, half, end - 40), mid, True)
    for side in (-1, 1):
        facing(mesh, "regio_skirting", [(side * half, s1, low), (side * half, end, low), (side * half, end - 4, mid), (side * half, s1, mid)], (side, 0, 0))
    return mesh


def floor_tile(width, length, z_finish):
    def build(level):
        mesh = FacetMesh()
        if level == 2:
            return nothing()
        shape = box(0, -length / 2, width, length / 2)
        paints = [("regio_joint", box(width - 60, -length / 2, width - 56, length / 2))]
        if width > 1400:
            # Plates along the sill of the door.
            paints += [("regio_steel", box(width - 70, -850, width, 850)), *(("regio_slot", box(width - 64 + 12 * k, -850, width - 60 + 12 * k, 850)) for k in range(5))]
        level_plate(mesh, z_finish, shape, 0, True, paints)
        return mesh

    return build


def toilets(level):
    """Toilets for wheelchairs on the left of car 1, with a large round corner."""
    mesh, (s0, s1), x0 = FacetMesh(), (8300, 9996), 330
    if level == 2:
        return nothing()
    path = rounded([(1386, s0), (x0, s0), (x0, s1), (1386, s1)], 260, steps(level, 5, 16))
    surface(mesh, "regio_wall", [[(x, s, z) for x, s in path] for z in (DOOR_FLOOR, DOOR_CEILING)], (-3000, 9100, 1700))
    if is_sculpted():
        place = lambda a, b, depth: (x0 + depth, -a, b)
        panel_line(mesh, place, box(-9620, DOOR_FLOOR + 20, -8640, DOOR_FLOOR + 2010), 7, "regio_slot")
        sign(mesh, place, -9560, 1950, 150, 150, "regio_sign_blue", "WC")
        sign(mesh, place, -8600, 1750, 60, 220, "regio_slot")
    if level == 0:
        rail(mesh, 0, [(x0 - 2, 9540, 1350), (x0 - 46, 9540, 1390), (x0 - 46, 9540, 2050), (x0 - 2, 9540, 2090)], 14, bend=40)
        # Litter bin and the button of the door.
        pillow_box(mesh, 0, "regio_shell", (760, 1120), (s0 - 170, s0 + 4), (DOOR_FLOOR, 1330), 50, "z")
        if is_sculpted():
            front = lambda a, b, depth: (a, s0 - 170 + depth, b)
            Board(mesh, front, "regio_slot").area(Polygon(rounded_outline(810, 1070, 1180, 1270, 20, 6)), lift=1)
            sign(mesh, front, 870, 1050, 140, 90, "regio_yellow", "TRI", "regio_slot")
    return mesh


def front_room(level):
    """Behind the cab of each end car: a high window on each side, four seats, the door of the driver."""
    mesh, (s0, s1) = FacetMesh(), (4594, 6175)
    if level == 2:
        return nothing()
    for side in (1, -1):
        part = FacetMesh()
        from .saloon_layout import FRAMES

        (a0, a1, _, _), (o0, o1, p0, p1), _ = FRAMES["frame_square"]
        hole = area(5272.5 + o0, 5272.5 + o1, p0, p1, 110 if level == 0 else 0, steps(level))
        lining(part, level, "front", s0, s1, [hole])
        wall_details(part, s0, s1, MIDDLE_FLOOR, 2830)
        for finish, points in ROOMS["front"][2](level):
            along_car(part, coarse_finish(finish) if finish == "regio_ceiling" else finish, points, s0, s1, (0, 5300, 2000))
        mesh.add(part if side > 0 else part.mirrored())
    half = outline_above(level, "front", MIDDLE_FLOOR)
    upright(mesh, "regio_wall", half.union(mirrored_shape(half)), s0, True, [("regio_shell", box(-340, MIDDLE_FLOOR, 340, MIDDLE_FLOOR + 1930))])
    if level == 0:
        for side in (-1, 1):
            pillow_box(mesh, 0, "regio_shell", sorted((side * 480, side * 1300)), (s0 - 30, s0 + 330), (MIDDLE_FLOOR - 20, 2230), 40, "z")
        mesh.turned(ALU, "y", (270, s0, 1990), [(0, 0), (0, 26), (10, 24), (16, 12), (50, 12), (50, 0)], 16 if is_sculpted() else 8)
    if is_sculpted():
        wall = lambda a, b, depth: (-a, s0 - depth, b)
        panel_line(mesh, wall, box(-340, MIDDLE_FLOOR, 340, MIDDLE_FLOOR + 1930), 8, "regio_slot")
        sign(mesh, wall, -150, 2420, 300, 70, "regio_sign_red", "Cabine")
        for side in (-1, 1):
            place = lambda a, b, depth: (-a, s0 + 330 - depth, b)
            x0, x1 = sorted((-side * 510, -side * 1270))
            panel_line(mesh, place, box(x0, 1060, x1, 2180))
            screws(mesh, place, [(x0 + 40, 1100), (x1 - 40, 1100), (x0 + 40, 2140), (x1 - 40, 2140)], 9)
    return mesh


def pole(level):
    """In the middle of the doors."""
    mesh = FacetMesh()
    if level:
        return nothing()
    post(mesh, 0, 0, 0, DOOR_FLOOR, DOOR_CEILING, 18)
    return mesh


def bicycles(level):
    """Hooks and straps of the places for bicycles, on the left wall."""
    mesh = FacetMesh()
    if level:
        return nothing()
    for s in (-420, 420):
        rail(mesh, 0, [(1352, s, 1180), (1180, s, 1180), (1180, s, 1080), (1352, s, 1080)], 12, bend=45)
    return mesh


def panes(level):
    """Glass over the low panels of the screens, seen from both sides."""
    mesh, (_, s1) = FacetMesh(), SCREEN
    if level:
        return nothing()
    for side in (-1, 1):
        points = rounded([(side * 440, 1760), (side * 440, 2240), (side * 1268, 2240), (side * 1268, 1760)], 90, 3)
        for s, direction in ((s1 - 32, 1), (s1 - 44, -1)):
            facing(mesh, "saloon_glass", [(x, s, z) for x, z in points], (0, direction, 0))
    return mesh


def blind(level):
    """Panel behind the lower window that the stairs of car 6 fill."""
    from .saloon_layout import DOOR_STAIRS_WINDOW

    mesh, (s0, s1, _, _) = FacetMesh(), DOOR_STAIRS_WINDOW
    sheet(mesh, SKIN, "regio_wall", area(s0 - 60, s1 + 60, LOW_GLASS[0] - 60, LOW_GLASS[1] + 60), depth=62, rows=())
    return mesh


def well_light(p):
    def build(level):
        mesh = FacetMesh()
        line = next(points for finish, points in high_casing(1) if finish == "light")
        along_car(mesh, "saloon_light", line, p.bulkhead, p.reach, (0, p.close, 3000))
        return mesh

    return build


def spots_of(places, ceiling):
    def build(level):
        mesh = FacetMesh()
        for x, s in places if level < 2 else ():
            mesh.polygon("saloon_light", [(x + 48 * math.cos(math.pi * k / 5), s + 48 * math.sin(math.pi * k / 5), ceiling - 6) for k in range(0, 10, 1 if level == 0 else 3)][::-1])
        return mesh if mesh.polygons else nothing_lit()

    return build


def nothing_lit():
    mesh = FacetMesh()
    mesh.polygon("saloon_light", [(0, 0, 1500), (2, 0, 1500), (0, 2, 1500)])
    return mesh


HARD = {
    "gangway": gangway,
    "stairs_joint": lambda level: stairs(level, JOINT),
    "stairs_door": lambda level: stairs(level, DOOR_STAIRS),
    "screen": screen,
    "toilets": toilets,
    "front_room": front_room,
    "pole": pole,
    "bicycles": bicycles,
    "blind": blind,
}
FLOOR = {
    "gangway_floor": gangway_floor,
    "steps_joint": lambda level: steps_of(level, JOINT),
    "steps_door": lambda level: steps_of(level, DOOR_STAIRS),
    "screen_step": screen_step,
    "floor_low": floor_tile(1095, 1744, "regio_floor"),
    "floor_high": floor_tile(1385, 1744, "regio_floor"),
    "floor_door": floor_tile(1437, 1900, "regio_floor_dark"),
}
FITTINGS = {
    "screen_glass": panes,
    "stairs_joint_light": well_light(JOINT),
    "stairs_door_light": well_light(DOOR_STAIRS),
    "landing_light": spots_of([(0, 900), (760, 900), (0, 1650), (760, 1650), (60, 2300)], MIDDLE_CEILING),
    "front_room_light": spots_of([(x, s) for x in (-800, 0, 800) for s in (4950, 5600)], MIDDLE_CEILING),
}
