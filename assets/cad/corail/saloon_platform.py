"""End wall of the saloon and the platform beyond it, made for the rear. y counts from the saloon face of the end wall.

On the left of the passage stand shelves for the luggage, on the right a cupboard. Beyond the side doors a short corridor
leads to the gangway, between the toilets at one end of the coach and equipment at the other.
"""

from ..bb26000.sheets import Sheet, rectangle, rounded
from ..freight_wagons.inscriptions import Board
from ..shared.facets import FacetMesh
from ..z27500.detail_shapes import chamfered_box, rounded_outline, tube
from .dimensions import *
from .saloon_layout import SALOON_END
from .saloon_seats import is_sculpted, walls

WALL_X, WALL_TOP = 1330, 3120
# Ceiling from the middle to the side: one curve down to the wall.
CEILING_LINE = [(0, 3590), (700, 3568), (980, 3530), (1150, 3468), (1262, 3370), (1318, 3240), (WALL_X, WALL_TOP)]
START = SALOON_END * 1000
# Doorway of the saloon: half width and top. Depth of the cupboards, and the end wall with the corridor behind it.
GATE, GATE_TOP, THICK = 410, 3165, 30
CUPBOARD, END_WALL, CORRIDOR_END = 520, 1580, 2690
SIDE_X, SIDE_TOP, FLAT, FLAT_TOP = HALF_WIDTH - DOOR_DEPTH - 75, 3085, 1000, 3400
PASSAGE, LANE, LANE_TOP = 450, 420, 3200
DOORWAY = tuple(y - START for y in (VTU.hinge - 6, VTU.lock + 6))
ALCOVE_TOP = 3000
WALL, DARK, METAL, SLOT = "corail_platform_wall", "corail_smoked", "corail_alu", "corail_slot"


def facing_front(y):
    """A sheet in (x, z) seen by somebody who looks to the rear."""
    return lambda x, z, depth=0: (x, y + depth, z)


def board(mesh, y, looks_rear, ink="interior_sign"):
    """Writes on a wall across the coach: `a` goes to the right of the reader."""
    return Board(mesh, (lambda a, b, depth: (a, y + depth, b)) if looks_rear else (lambda a, b, depth: (-a, y - depth, b)), ink)


def picture(signs, a, b, kind, size=46):
    """Small square signs: what stands for it, from its lower left corner."""
    signs.area(rectangle(a, a + size, b, b + size), "interior_sign", 1.2)
    k = size / 46
    shapes = {
        "luggage": [(8, 38, 10, 30), (17, 20, 30, 37), (26, 29, 30, 37), (17, 29, 34, 37)],
        "toilets": [(9, 19, 8, 32), (12, 16, 33, 39), (27, 37, 8, 32), (30, 34, 33, 39)],
        "arrow": [(20, 26, 8, 30), (13, 33, 26, 31), (17, 29, 31, 35), (20, 26, 35, 39)],
        "smoking": [(8, 32, 20, 26), (34, 38, 20, 26), (34, 37, 28, 36)],
    }[kind]
    for x0, x1, z0, z1 in shapes:
        signs.area(rectangle(a + x0 * k, a + x1 * k, b + z0 * k, b + z1 * k), "interior_sign_black", 2.2)


def end(level):
    """Smoked glass on both sides of the doorway, whose two glass leaves stand open along the passage."""
    mesh, fine = FacetMesh(), is_sculpted(level)
    half = CEILING_LINE if level < 2 else [CEILING_LINE[k] for k in (0, 2, 6)]
    outline = [(-WALL_X, FLOOR), (WALL_X, FLOOR), *half[::-1], *[(-x, z) for x, z in half[1:]]]
    gate = rectangle(-GATE, GATE, FLOOR - 10, GATE_TOP)
    sheet = Sheet(DARK if fine else "tarpaulin_inside", outline)
    if level < 2:
        sheet.paint("corail_header", rectangle(-GATE - 30, GATE + 30, GATE_TOP - 10, 3600))
    if fine:
        sheet.paint(METAL, rectangle(-GATE - 30, GATE + 30, FLOOR, GATE_TOP + 30)).paint(SLOT, rectangle(-GATE - 33, -GATE - 30, FLOOR, 3600)).paint(SLOT, rectangle(GATE + 30, GATE + 33, FLOOR, 3600))
        sheet.paint("corail_wall_dark", rectangle(-WALL_X, WALL_X, FLOOR, FLOOR + 130).difference(rectangle(-GATE - 30, GATE + 30, FLOOR, 3600)))
    sheet.cut(gate).build(mesh, facing_front(0))
    # Its other face, where the cupboards leave it bare: over the doorway, and behind the luggage.
    other = Sheet(WALL, [(-PASSAGE, FLOOR), (SIDE_X, FLOOR), (SIDE_X, SIDE_TOP), (FLAT, FLAT_TOP), (-PASSAGE, FLAT_TOP)]).cut(gate)
    other.build(mesh, lambda x, z: (x, THICK, z), reverse=True)
    for s in SIDES:
        side = [(s * GATE, 0, FLOOR), (s * GATE, THICK, FLOOR), (s * GATE, THICK, GATE_TOP), (s * GATE, 0, GATE_TOP)]
        mesh.polygon(METAL, side[::-s])
    mesh.polygon(METAL, [(-GATE, 0, GATE_TOP), (-GATE, THICK, GATE_TOP), (GATE, THICK, GATE_TOP), (GATE, 0, GATE_TOP)])
    if level < 2:
        # Bar with the signs across the glass.
        for s in SIDES:
            a, b = sorted((s * (GATE + 36), s * 1180))
            chamfered_box(mesh, "corail_header", (a, b), (-14, -0.5), (2940, 3012), 5)
        # Alarm handle in its box, and the leaves.
        chamfered_box(mesh, "interior_sign_green", (GATE + 60, GATE + 150), (-34, -0.5), (2690, 2900), 10)
        for s in SIDES:
            leaf(mesh, s, level)
    if fine:
        signs = board(mesh, -14, True)
        for a, kind in ((-1010, "smoking"), (-940, "luggage"), (-560, "arrow"), (880, "luggage"), (950, "smoking"), (560, "toilets")):
            picture(signs, a, 2953, kind)
        for a in (-250, 250):
            # Lamp and push button in their frames, on the header.
            board(mesh, 0, True).area(rounded(rectangle(a - 95, a + 95, 3262, 3328), 32, 8), SLOT, 2)
            mesh.turned("danger_red" if a < 0 else "corail_slip", "y", (a - 30, 0, 3295), [(-3, 0), (-14, 0), (-14, 15), (-11, 19), (-3, 20)], 24)
        for a in range(-60, 61, 12):
            board(mesh, 0, True).area(rectangle(a - 3, a + 3, 3270, 3320), SLOT, 1.5)
        mesh.box("danger_red", (GATE + 85, GATE + 125), (-42, -34), (2735, 2800), without=("rear",))
        board(mesh, -34, True).text(GATE + 68, 2850, 20, "ALARME")
    return mesh


def leaf(mesh, s, level):
    """Glass leaf in its thin frame, opened against the cupboards. The pane is in `leaf_panes`."""
    x0, x1, y0, y1, low, high, bar = GATE - 2, GATE + 20, THICK + 8, THICK + 400, FLOOR + 12, GATE_TOP - 8, 34
    outer, inner = rounded(rectangle(y0, y1, low, high), 8, 2), rounded(rectangle(y0 + bar, y1 - bar, low + bar, high - bar), 20, 8 if is_sculpted(level) else 2)
    if level:
        return
    part = FacetMesh()
    for x, is_back in ((x1, False), (x0, True)):
        Sheet(METAL, outer).cut(inner).build(part, lambda y, z: (x, y, z), reverse=is_back)
    for shape, is_hole in ((outer, False), (inner, True)):
        ring = list(shape.exterior.coords)[:-1]
        if not shape.exterior.is_ccw:
            ring.reverse()
        for a, b in zip(ring, ring[1:] + ring[:1]):
            quad = [(x0, *a), (x0, *b), (x1, *b), (x1, *a)]
            part.patch(METAL, quad[::-1] if is_hole else quad)
    # Round plate to push, on both faces.
    for x, out in ((x0, -1), (x1, 1)):
        part.turned(METAL, "x", (x, y1 - 60, FLOOR + 1050), [(0, 0), (0, 72), (out * 6, 70), (out * 6, 0)], 40 if is_sculpted(level) else 14)
    mesh.add(part if s > 0 else part.mirrored())


def leaf_panes(mesh):
    """Panes of the leaves, in the axes of the end wall."""
    x = GATE + 9
    for s in SIDES:
        corners = [(s * x, THICK + 30, FLOOR + 30), (s * x, THICK + 380, FLOOR + 30), (s * x, THICK + 380, GATE_TOP - 30), (s * x, THICK + 30, GATE_TOP - 30)]
        mesh.polygon("saloon_glass", corners)
        mesh.polygon("saloon_glass", [(px + 2, *rest) for px, *rest in corners[::-1]] if s < 0 else [(px - 2, *rest) for px, *rest in corners[::-1]])


def class_plate(number):
    """Of the room, on the bar with the signs."""

    def build(level):
        mesh = FacetMesh()
        for a in (-700, 700):
            signs = board(mesh, -14.8, True, "interior_sign_black")
            signs.area(rectangle(a - 31, a + 31, 2947, 3005), "interior_sign", 0)
            if is_sculpted(level):
                signs.text(a, 2957, 42, number, lift=1, is_centred=True, weight=0.03)
        return mesh

    return build


def side_wall(mesh, s, first, level):
    """Lining with the opening of the side door, the riser at its sill and the slope over it."""
    left = FacetMesh()
    door = rectangle(*DOORWAY, FLOOR - 40, DOOR_TOP + 6)
    Sheet(WALL, rectangle(first, END_WALL, FLOOR, SIDE_TOP)).cut(door).build(left, lambda y, z: (SIDE_X, y, z), reverse=True)
    left.polygon("corail_step_edge", [(SIDE_X, DOORWAY[0], FLOOR - 15), (SIDE_X, DOORWAY[1], FLOOR - 15), (SIDE_X, DOORWAY[1], FLOOR), (SIDE_X, DOORWAY[0], FLOOR)])
    # Header over the door.
    left.polygon(WALL, [(FLAT, CUPBOARD, FLAT_TOP), (FLAT, END_WALL, FLAT_TOP), (SIDE_X, END_WALL, SIDE_TOP), (SIDE_X, CUPBOARD, SIDE_TOP)])
    if is_sculpted(level):
        way = lambda k: (FLAT + (SIDE_X - FLAT) * k, FLAT_TOP + (SIDE_TOP - FLAT_TOP) * k)
        for a, b, low, high, paint in ((640, 1560, 0.1, 0.103, SLOT), (900, 1060, 0.3, 0.75, "interior_sign_yellow"), (1100, 1230, 0.3, 0.75, "interior_sign"), (1380, 1440, 0.4, 0.62, "danger_red")):
            (xa, za), (xb, zb) = way(low), way(high)
            left.polygon(paint, [(xa - 1, a, za - 1), (xa - 1, b, za - 1), (xb - 1, b, zb - 1), (xb - 1, a, zb - 1)])
        for y in (600, 1560):
            left.turned(METAL, "x", (SIDE_X, y, 1500), [(-2, 0), (-2, 7), (0, 8), (0, 0)], 12)
    mesh.add(left if s > 0 else left.mirrored())


def corner_post(mesh, s, y, low, high, level):
    """Round edge of a cupboard, between its front and the passage."""
    steps, radius = 10 if is_sculpted(level) else 3, 40
    centre = PASSAGE + radius, y - radius
    points = [(centre[0] - radius * math.sin(t), centre[1] + radius * math.cos(t)) for t in (math.pi / 2 * k / steps for k in range(steps + 1))] if level == 0 else [(PASSAGE + radius, y), (PASSAGE, y - radius)]
    for (xa, ya), (xb, yb) in zip(points, points[1:]):
        quad = [(s * xa, ya, low), (s * xb, yb, low), (s * xb, yb, high), (s * xa, ya, high)]
        mesh.patch(WALL, quad[::s])


def platform(level):
    mesh, fine, inner = FacetMesh(), is_sculpted(level), PASSAGE + 40
    side_wall(mesh, 1, THICK, level)
    side_wall(mesh, -1, CUPBOARD, level)
    mesh.polygon("corail_ceiling", [(-FLAT, CUPBOARD, FLAT_TOP), (-FLAT, END_WALL, FLAT_TOP), (FLAT, END_WALL, FLAT_TOP), (FLAT, CUPBOARD, FLAT_TOP)])
    mesh.polygon("corail_ceiling", [(-PASSAGE, THICK, FLAT_TOP), (-PASSAGE, CUPBOARD, FLAT_TOP), (PASSAGE, CUPBOARD, FLAT_TOP), (PASSAGE, THICK, FLAT_TOP)])
    # Cupboard on the right: its front and its side along the passage.
    front = Sheet(WALL, [(-SIDE_X, FLOOR), (-inner, FLOOR), (-inner, FLAT_TOP), (-FLAT, FLAT_TOP), (-SIDE_X, SIDE_TOP)])
    if fine:
        front.paint(SLOT, rectangle(-1140, -520, FLOOR + 90, 3000).difference(rectangle(-1136, -524, FLOOR + 94, 2996)))
        front.paint("corail_wall_dark", rectangle(-SIDE_X, -inner, FLOOR, FLOOR + 80))
    front.build(mesh, lambda x, z: (x, CUPBOARD, z), reverse=True)
    # Bulkhead over the luggage, and both faces of the panel along it.
    Sheet(WALL, [(inner, ALCOVE_TOP), (SIDE_X, ALCOVE_TOP), (SIDE_X, SIDE_TOP), (FLAT, FLAT_TOP), (inner, FLAT_TOP)]).build(mesh, lambda x, z: (x, CUPBOARD, z), reverse=True)
    mesh.polygon(WALL, [(PASSAGE, THICK, ALCOVE_TOP), (PASSAGE, CUPBOARD, ALCOVE_TOP), (SIDE_X, CUPBOARD, ALCOVE_TOP), (SIDE_X, THICK, ALCOVE_TOP)])
    mesh.polygon(WALL, [(inner, THICK, FLOOR), (inner, CUPBOARD, FLOOR), (inner, CUPBOARD, ALCOVE_TOP), (inner, THICK, ALCOVE_TOP)])
    for s in SIDES:
        face = [(s * PASSAGE, THICK, FLOOR), (s * PASSAGE, CUPBOARD - 40, FLOOR), (s * PASSAGE, CUPBOARD - 40, FLAT_TOP), (s * PASSAGE, THICK, FLAT_TOP)]
        mesh.polygon(WALL, face[::-s])
        corner_post(mesh, s, CUPBOARD, FLOOR, FLAT_TOP, level)
    for z in (FLOOR + 60, FLOOR + 720, FLOOR + 1320):
        if level < 2:
            mesh.box("corail_shelf", (inner, SIDE_X), (THICK, CUPBOARD - 32), (z - 26, z), without=("left", "right", "front", "rear"))
            # Its edge, a tube that is flat behind.
            count = 12 if fine else 4 if level == 0 else 1
            edge = [(CUPBOARD - 32 + 24 * math.sin(t), z - 12 - 24 * math.cos(t)) for t in (math.pi * k / count for k in range(count + 1))] if level == 0 else [(CUPBOARD - 32, z - 26), (CUPBOARD - 32, z)]
            for (ya, za), (yb, zb) in zip(edge, edge[1:]):
                mesh.polygon(METAL, [(SIDE_X, ya, za), (inner, ya, za), (inner, yb, zb), (SIDE_X, yb, zb)])
    if level:
        return mesh
    # Handrails on both corners, the notices in their frame, the litter bin and the intercom.
    for s in SIDES:
        x = s * (PASSAGE + 62)
        tube(mesh, METAL, [(x, CUPBOARD, 2050), (x, CUPBOARD + 42, 2085), (x, CUPBOARD + 42, 2865), (x, CUPBOARD, 2900)], 13, 14, 2)
    case(mesh, (-1130, -590), (2130, 2860), 26, WALL, "corail_notice", fine)
    case(mesh, (-930, -550), (1420, 1950), 45, WALL, WALL, fine)
    if fine:
        signs = board(mesh, CUPBOARD + 26, False, "interior_sign_black")
        signs.area(rectangle(640, 1080, 2180, 2810), "interior_sign", 1)
        signs.text(660, 2750, 34, "VOYAGEURS", lift=2)
        for row in range(14):
            signs.area(rectangle(660, 1060 - (row * 53) % 130, 2700 - row * 36, 2712 - row * 36), "corail_header", 2)
        signs.area(rectangle(900, 1060, 2200, 2330), "interior_sign_blue", 3)
        bin_ = board(mesh, CUPBOARD + 45, False)
        bin_.area(rounded(rectangle(630, 850, 1850, 1890), 10, 4), SLOT, 1)
        bin_.area(rectangle(710, 770, 1760, 1810), "interior_sign_black", 1)
    return mesh


def case(mesh, xs, zs, depth, paint, inside, fine):
    """Shallow frame on the front of the cupboard, its edges round."""
    outline = lambda inset: rounded_outline(xs[0] + inset, xs[1] - inset, zs[0] + inset, zs[1] - inset, 45 - inset, 8 if fine else 3)[::-1]
    steps = [(0, 0), (0, depth - 10), (3, depth - 3), (10, depth)] if fine else [(0, 0), (1, depth - 9), (9, depth)]
    rings = [[(x, CUPBOARD + out, z) for x, z in outline(inset)] for inset, out in steps]
    walls(mesh, paint, rings)
    mesh.polygon(inside if inside != paint and not fine else paint, rings[-1])


def platform_floor(level):
    """Studded rubber, as far as the gangway."""
    mesh = FacetMesh()
    outline = [(-SIDE_X, END_WALL), (-SIDE_X, THICK), (-GATE, THICK), (-GATE, 0), (GATE, 0), (GATE, THICK), (SIDE_X, THICK), (SIDE_X, END_WALL), (LANE + 36, END_WALL), (LANE + 36, CORRIDOR_END), (-LANE - 36, CORRIDOR_END), (-LANE - 36, END_WALL)]
    Sheet("corail_rubber", outline).build(mesh, lambda x, y: (x, y, FLOOR))
    if is_sculpted(level):
        studs(mesh, -SIDE_X, SIDE_X, THICK, END_WALL)
        studs(mesh, -LANE, LANE, END_WALL, CORRIDOR_END)
        mesh.box(METAL, (-GATE, GATE), (0, THICK), (FLOOR, FLOOR + 3), without=("bottom",))
    return mesh


def studs(mesh, x0, x1, y0, y1, pitch=(33, 32.733)):
    """Raised squares with soft sides, in an even number of steps."""
    columns, rows = round((x1 - x0) / pitch[0]), round((y1 - y0) / pitch[1])
    dx, dy = (x1 - x0) / columns, (y1 - y0) / rows
    for i in range(columns):
        for j in range(rows):
            x, y = x0 + dx * (i + 0.5), y0 + dy * (j + 0.5)
            low, high = ([(x + a * r, y + b * r, z) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))] for r, z in ((13.5, FLOOR), (10.5, FLOOR + 2.4)))
            walls(mesh, "corail_rubber", [low, high])
            mesh.polygon("corail_rubber", high)


def end_wall(has_toilets):
    """Wall beyond the side doors, the corridor behind it and the doors of the gangway."""

    def build(level):
        mesh, fine = FacetMesh(), is_sculpted(level)
        sheet = Sheet(WALL, [(-SIDE_X, FLOOR), (SIDE_X, FLOOR), (SIDE_X, SIDE_TOP), (FLAT, FLAT_TOP), (-FLAT, FLAT_TOP), (-SIDE_X, SIDE_TOP)])
        if fine and has_toilets:
            for low, high in ((520, 1130), (-1130, -520)):
                door = rounded(rectangle(low, high, FLOOR + 14, 3050), 24, 8)
                sheet.paint(SLOT, door.buffer(4)).paint("coach_orange", door)
        elif fine:
            # Louvres of the air conditioning, and a cupboard door.
            sheet.paint("corail_header", rectangle(500, 1170, FLOOR + 80, 3040))
            for k in range(40):
                sheet.paint(SLOT, rectangle(500, 1170, FLOOR + 110 + 44 * k, FLOOR + 114 + 44 * k))
            for row in range(7):
                for k in range(8):
                    sheet.paint(SLOT, rounded(rectangle(540 + 76 * k + 20 * (row % 2), 590 + 76 * k + 20 * (row % 2), 2660 + 44 * row, 2680 + 44 * row), 9, 6))
            sheet.paint(SLOT, rectangle(-1150, -500, FLOOR + 90, 3040).difference(rectangle(-1146, -504, FLOOR + 94, 3036)))
        # Its edges on the corridor are round.
        reach, steps = 34, 10 if fine else 3 if level == 0 else 1
        sheet.cut(rectangle(-LANE - reach, LANE + reach, FLOOR - 10, LANE_TOP)).build(mesh, facing_front(END_WALL))
        for s in SIDES:
            turn = [(LANE + reach * (1 - math.sin(t)), END_WALL + reach * (1 - math.cos(t))) for t in (math.pi / 2 * k / steps for k in range(steps + 1))]
            for (xa, ya), (xb, yb) in zip([*turn, (LANE, CORRIDOR_END)], [*turn[1:], (LANE, CORRIDOR_END), None][: len(turn)]):
                quad = [(s * xa, ya, FLOOR), (s * xa, ya, LANE_TOP), (s * xb, yb, LANE_TOP), (s * xb, yb, FLOOR)]
                mesh.patch(WALL, quad[::s])
        mesh.polygon("corail_ceiling", [(-LANE - reach, END_WALL, LANE_TOP), (-LANE, CORRIDOR_END, LANE_TOP), (LANE, CORRIDOR_END, LANE_TOP), (LANE + reach, END_WALL, LANE_TOP)])
        gangway = Sheet("corail_header", rectangle(-LANE, LANE, FLOOR, LANE_TOP)).paint("coach_orange", rectangle(-LANE + 12, LANE - 12, FLOOR + 60, LANE_TOP - 110))
        if fine:
            gangway.paint(SLOT, rectangle(-7, 7, FLOOR + 60, LANE_TOP - 110)).paint(METAL, rectangle(-LANE, LANE, FLOOR, FLOOR + 60))
            for s in SIDES:
                oval = rounded(rectangle(s * 105, s * 325, 1830, 2890), 109, 12)
                gangway.paint(SLOT, oval.buffer(24)).paint(DARK, oval)
        gangway.build(mesh, facing_front(CORRIDOR_END))
        if fine:
            for s in SIDES:
                oval = rounded(rectangle(s * 105, s * 325, 1830, 2890), 109, 12)
                for outer, inner_, out in ((24, 14, 6), (14, 2, 10)):
                    Sheet(SLOT, oval.buffer(outer)).cut(oval.buffer(inner_)).build(mesh, facing_front(CORRIDOR_END - out))
        if level:
            return mesh
        for s in SIDES:
            tube(mesh, METAL, [(s * 48, CORRIDOR_END, 2250), (s * 48, CORRIDOR_END - 36, 2270), (s * 48, CORRIDOR_END - 36, 2420), (s * 48, CORRIDOR_END, 2440)], 10, 12, 1)
        if has_toilets:
            for s in SIDES:
                chamfered_box(mesh, METAL, (s * 560, s * 592), (END_WALL - 8, END_WALL - 0.5), (2120, 2300), 4)
                tube(mesh, METAL, [(s * 576, END_WALL - 8, 2180), (s * 576, END_WALL - 50, 2180), (s * 690, END_WALL - 50, 2176)], 9, 10, 1)
                if fine:
                    signs = board(mesh, END_WALL, True)
                    picture(signs, s * 825 - 60, 2720, "toilets", 120)
                    signs.area(rounded(rectangle(s * 576 - 11, s * 576 + 11, 2250, 2272), 10, 6), "interior_sign_green", 10)
                    for k in range(9):
                        signs.area(rectangle(s * 825 - 170, s * 825 + 170, FLOOR + 90 + 24 * k, FLOOR + 102 + 24 * k), SLOT, 1)
        else:
            # Wheel of the hand brake.
            x, z, y = -825, 1960, END_WALL - 70
            count = 40 if fine else 14
            ring = [(x + 165 * math.cos(math.tau * k / count), y, z + 165 * math.sin(math.tau * k / count)) for k in range(count + 1)]
            tube(mesh, "corail_wheel_yellow", ring, 13, 12 if fine else 8, 1)
            for k in range(3):
                t = math.tau * (k / 3 + 0.08)
                tube(mesh, "corail_wheel_yellow", [(x, y + 8, z), (x + 160 * math.cos(t), y, z + 160 * math.sin(t))], 10, 10, 1)
            mesh.turned("corail_wheel_yellow", "y", (x, y, z), [(-10, 0), (-10, 26), (6, 34), (70, 34), (70, 0)], 24 if fine else 10)
            if fine:
                signs = board(mesh, END_WALL, True, "interior_sign_black")
                signs.area(rectangle(-920, -730, 2250, 2330), "interior_sign", 1)
                signs.text(-910, 2275, 32, "FREIN", lift=2)
                signs.text(700, 2560, 40, "AIR", lift=2)
        return mesh

    return build


def screen(level):
    """Posts of the glass screen between both rooms. The pane is in `screen_panes`."""
    mesh = FacetMesh()
    if level == 2:
        mesh.polygon(METAL, [(430, 0, FLOOR), (454, 0, FLOOR), (454, 0, 3560), (430, 0, 3560)])
        return mesh
    outline = rounded_outline(430, 454, -12, 12, 7, 6 if is_sculpted(level) else 2) if level == 0 else [(454, -12), (454, 12), (430, 12), (430, -12)]
    for s in SIDES:
        ring = outline if s > 0 else [(-x, y) for x, y in outline[::-1]]
        walls(mesh, METAL, [[(*point, z) for point in ring] for z in (FLOOR, 3574)])
    return mesh


def screen_panes(mesh, y, rack):
    """Smoked a little, cut around the racks."""
    line = [point for point in CEILING_LINE if point[0] > 454]
    shape = Sheet("saloon_glass", [(454, 1690), (1240, 1690), (1240, 3390), *[(x, z - 4) for x, z in line[::-1] if x < 1240], (454, 3572)]).cut(rack)
    for s in SIDES:
        for shift, is_back in ((-2, False), (2, True)):
            shape.build(mesh, lambda x, z: (s * x, y + shift, z), reverse=is_back != (s < 0))


def luggage(level):
    """Shelves beside the last seats of the first class, where a single seat is missing. Around its own middle."""
    mesh, half, depth = FacetMesh(), 215, 430
    shelves = (FLOOR + 130, FLOOR + 700, FLOOR + 1230)
    for z in shelves[: 3 if level < 2 else 1]:
        chamfered_box(mesh, "corail_shelf", (-half, half), (-depth, depth), (z - 24, z), 7)
    if level:
        return mesh
    for x in (-half, half):
        for y in (-depth, depth):
            tube(mesh, METAL, [(x, y, FLOOR), (x, y, FLOOR + 1420)], 15, 12, 1)
        for z in (*shelves[1:], FLOOR + 1420):
            tube(mesh, METAL, [(x, -depth, z + 90 if z < FLOOR + 1400 else z), (x, depth, z + 90 if z < FLOOR + 1400 else z)], 11, 10, 1)
    for y in (-depth, depth):
        tube(mesh, METAL, [(-half, y, FLOOR + 1420), (half, y, FLOOR + 1420)], 15, 12, 1)
    return mesh
