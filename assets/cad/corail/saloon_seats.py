"""Seats of the Vtu, their tables and their curtains, each one around its own origin.

A seat faces +Y: `u` goes forwards for the passenger, z is above the floor. What is soft or moulded is a skin that follows a
profile line, with round edges: few facets in the game, and finely sculpted for the bakes, with its seams and its panels.
"""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import chamfered_box, rounded_outline, smooth_path
from .dimensions import *

# Between two points of a sculpted skin.
FINE = 7


def is_sculpted(level):
    return level == 0 and not detail_shapes.is_lean


def box_distance(a, b, centre, half, radius):
    """To the outline of a rectangle with round corners, negative inside."""
    x, y = abs(a - centre[0]) - half[0] + radius, abs(b - centre[1]) - half[1] + radius
    return math.hypot(max(x, 0), max(y, 0)) + min(max(x, y), 0) - radius


def groove(distance, width, depth):
    return -depth * math.exp(-((distance / width) ** 2)) if abs(distance) < 4 * width else 0


def smooth_step(value, low, high):
    t = min(max((value - low) / (high - low), 0), 1)
    return t * t * (3 - 2 * t)


def spaced(points, step):
    """The same line with points every `step`."""
    result = [points[0]]
    for a, b in zip(points, points[1:]):
        count = max(1, round(math.dist(a, b) / step))
        result += [tuple(p + (q - p) * k / count for p, q in zip(a, b)) for k in range(1, count + 1)]
    return result


def section(level, half, radius, steps):
    """Across a skin, from side to side: (x, how far behind its front)."""
    flat = half - radius
    if is_sculpted(level):
        count, turns = max(2, round(2 * flat / FINE)), [math.pi / 2 * k / 10 for k in range(1, 11)]
    else:
        count, turns = 1, [] if level else [math.pi / 2 * k / steps for k in range(1, steps)]
    side = [(flat + radius * math.sin(t), radius * (1 - math.cos(t))) for t in turns]
    return [(-x, drop) for x, drop in side[::-1]] + [(flat * (2 * k / count - 1), 0) for k in range(count + 1)] + side


def skin(mesh, paint, line, half, radius, level, steps=3, relief=None, is_tub=False):
    """A cushion or a moulding along `line`, a list of (u, z, u of its rim, z of its rim): its front is on the right of its way,
    and its sides go back from the round edges to the rim. `paint` and `relief` may be functions of (x, u, z), for the
    sculpted model. A tub also has a bottom between its rims, seen from its other side."""
    fine = is_sculpted(level)
    if fine:
        line = spaced(smooth_path(line, 8), FINE)
    rows, across = [], section(level, half, radius, steps)
    for index, (u, z, *rim) in enumerate(line):
        before, after = line[max(index - 1, 0)], line[min(index + 1, len(line) - 1)]
        length = math.dist(before[:2], after[:2])
        nu, nz = (after[1] - before[1]) / length, (before[0] - after[0]) / length
        row = []
        for x, drop in across:
            if relief and fine:
                drop -= relief(x, u, z)
            row.append((x, u - nu * drop, FLOOR + z - nz * drop))
        left, right = [(s * half, rim[0], FLOOR + rim[1]) for s in SIDES]
        if fine:
            blend = lambda a, b, k: tuple(p + (q - p) * k / 3 for p, q in zip(a, b))
            rows.append([*(blend(left, row[0], k) for k in range(3)), *row, *(blend(row[-1], right, k) for k in range(1, 4))])
        else:
            rows.append([left, *row, right])
    for index, (first, second) in enumerate(zip(rows, rows[1:])):
        (u0, z0, *_), (u1, z1, *_) = line[index], line[index + 1]
        for k in range(len(first) - 1):
            name = paint((first[k][0] + first[k + 1][0]) / 2, (u0 + u1) / 2, (z0 + z1) / 2) if callable(paint) else paint
            mesh.patch(name, [first[k], second[k], second[k + 1], first[k + 1]])
        if is_tub:
            mesh.patch(paint(half, 0, 0) if callable(paint) else paint, [first[-1], second[-1], second[0], first[0]])
    for ring in (rows[0], rows[-1][::-1]) if is_tub else ():
        mesh.patch(paint(half, 0, 0) if callable(paint) else paint, ring)


def arm(mesh, paint, x, start, end, rise, half_width, half_height, level):
    """Padded arm from `start` (u, z) to `end`, its top edges and its tip round. `paint` may be a function of the way along."""
    fine, radius = is_sculpted(level), min(half_width, half_height) * 0.72
    if fine:
        corner = [(half_width - radius + radius * math.cos(t), half_height - radius + radius * math.sin(t)) for t in (math.pi / 2 * k / 8 for k in range(9))]
        tip = [(radius * (1 - math.sin(t)), 1 - (1 - math.cos(t)) * 0.55) for t in (math.pi / 2 * k / 8 for k in range(9))]
    else:
        # Two facets for each corner.
        corner = [(half_width, half_height - radius), (half_width - radius * 0.22, half_height - radius * 0.22), (half_width - radius, half_height)]
        tip = [(radius, 1), (radius * 0.3, 0.84), (0, 0.5)]
    outline = [(half_width, -half_height), *corner, *[(-a, b) for a, b in corner[::-1]], (-half_width, -half_height)]
    length = end - start[0]
    stops = [(0, 1), *(((length - radius) * k / 60, 1) for k in range(1, 60) if fine), *[(length - inset, scale) for inset, scale in tip]]
    rings = [[(x + a * scale, start[0] + along, FLOOR + start[1] + rise * along / length + b * scale) for a, b in outline] for along, scale in stops]
    for first, second, (along, _) in zip(rings, rings[1:], stops):
        for k in range(len(outline)):
            j = (k + 1) % len(outline)
            mesh.patch(paint(along) if callable(paint) else paint, [first[k], second[k], second[j], first[j]])
    for ring in (rings[0], rings[-1][::-1]):
        mesh.patch(paint(0) if callable(paint) else paint, ring)


def walls(mesh, paint, rings):
    """Sides between outlines that turn counter-clockwise, seen from above, from the lowest one."""
    for first, second in zip(rings, rings[1:]):
        for k in range(len(first)):
            j = (k + 1) % len(first)
            mesh.patch(paint, [first[k], first[j], second[j], second[k]])


def foot(mesh, paint, level):
    """Pedestal and its plate, screwed to the floor."""
    fine, low, high = is_sculpted(level), FLOOR, FLOOR + 22
    plate = rounded_outline(-95, 95, -75, 265, 60, 8 if fine else 2)
    walls(mesh, paint, [[(*point, z) for point in plate] for z in (low, high)])
    mesh.polygon(paint, [(*point, high) for point in plate])
    column = rounded_outline(-60, 60, 15, 165, 14, 5) if fine else [(60, 15), (60, 165), (-60, 165), (-60, 15)]
    walls(mesh, paint, [[(*point, z) for point in column] for z in (high, FLOOR + 305)])
    if fine:
        for u in (-35, 225):
            mesh.turned("corail_alu", "z", (0, u, 0), [(high, 0), (high + 5, 0), (high + 5, 9), (high, 11)], 12)


# Profiles: (u, z) of the front, then of the rim behind it.
SHELL_LINE = [
    (-190, 1050, -165, 985), (-228, 1046, -163, 980), (-258, 1026, -160, 970), (-275, 990, -157, 950), (-281, 760, -150, 750),
    (-256, 540, -125, 560), (-196, 385, -85, 462), (-130, 318, -50, 436), (-30, 292, 0, 424), (350, 320, 352, 424),
]  # fmt: skip
BACK_LINE = [(-34, 438, -100, 470), (-12, 460, -100, 480), (-11, 500, -105, 510), (-46, 660, -144, 665), (-80, 812, -160, 815), (-94, 856, -164, 850), (-116, 880, -164, 870)]
# The sides of the head rest close on one point.
HEAD_LINE = [(u, z, -172, 975) for u, z in ((-108, 872), (-78, 905), (-74, 960), (-92, 1040), (-128, 1100), (-166, 1125), (-210, 1126), (-250, 1102), (-272, 1055), (-262, 1016))]
CUSHION_LINE = [(364, 326, 330, 335), (386, 364, 330, 365), (386, 394, 330, 385), (370, 421, 325, 390), (336, 439, 310, 390), (270, 447, 262, 380), (-60, 428, -60, 380)]
# First reduced level: shell, back with its head rest, cushion.
COARSE_SHELL = [SHELL_LINE[k] for k in (0, 3, 5, 9)]
COARSE_CUSHIONS = [BACK_LINE[1], BACK_LINE[5], HEAD_LINE[2], HEAD_LINE[5], HEAD_LINE[9]], [CUSHION_LINE[k] for k in (1, 4, 6)]
# Half widths, and the middle of each place of a pair.
PAIR, HALF_PAIR, SINGLE = 468, 248, 240


def shell_details(base, panel, places, half_panel):
    """Of the back: folding tables with their latches and hinges, and the nets under them."""

    def parts(x, z):
        across = min((x - c for c in places), key=abs)
        table, net = box_distance(across, z, (0, 812), (half_panel, 168), 26), box_distance(across, z, (0, 532), (half_panel + 4, 84), 20)
        a, b = (x + 0.8 * z) % 46, (x - 0.8 * z) % 46
        is_latch = abs(across) < 27 and 958 < z < 996 or abs(abs(across) - half_panel + 60) < 18 and 622 < z < 640
        return table, net, is_latch, min(a, 46 - a, b, 46 - b) < 4.5

    def paint(x, u, z):
        if u > -150:
            return base
        table, net, is_latch, is_cord = parts(x, z)
        if is_latch:
            return "corail_latch"
        if abs(table) < 3.5:
            return "corail_slot"
        if table < 0:
            return panel
        if net < -3:
            return "corail_cord" if is_cord else "corail_pocket"
        return "corail_alu" if net < 2 else base

    def relief(x, u, z):
        if u > -150:
            return 0
        table, net, is_latch, is_cord = parts(x, z)
        if net < 0:
            return -7 * smooth_step(-net, 0, 10) + 5 * is_cord
        return groove(table, 3.5, 5) + 1.5 * (table < 0) + 4 * is_latch

    return paint, relief


def far_front(mesh, paint, half, places):
    """Farthest level of the cushions: backs, then the front and the top of the head rest. `places` are (middle, half width)."""
    quad = lambda x0, x1, a, b: mesh.polygon(paint, [(x1, a[0], FLOOR + a[1]), (x0, a[0], FLOOR + a[1]), (x0, b[0], FLOOR + b[1]), (x1, b[0], FLOOR + b[1])])
    for middle, reach in places:
        quad(middle - reach, middle + reach, BACK_LINE[2], HEAD_LINE[1])
    quad(-half, half, HEAD_LINE[1], HEAD_LINE[4])
    quad(-half, half, HEAD_LINE[4], HEAD_LINE[7])


def far_back(mesh, paint, half):
    low, top = FLOOR + 420, FLOOR + 1100
    mesh.polygon(paint, [(-half, -278, low), (half, -278, low), (half, -256, top), (-half, -256, top)])
    for s in SIDES:
        mesh.polygon(paint, [(s * half, -278, low), (s * half, -30, low), (s * half, -126, top), (s * half, -256, top)][::s])


RED, WHITE, SEAM = "corail_leathercloth", "corail_shell_white", "corail_seam"


def wrinkle(a, b):
    return math.sin(a / 31 + b / 47) * math.sin(b / 23 - a / 90)


def seats_second(level):
    """Two places: white shell, red leathercloth, the arm between them folded up."""
    mesh, fine = FacetMesh(), is_sculpted(level)
    if level == 2:
        far_front(mesh, RED, PAIR, ((-PAIR / 2, PAIR / 2), (PAIR / 2, PAIR / 2)))
        far_back(mesh, WHITE, PAIR)
        return mesh
    if level:
        skin(mesh, WHITE, COARSE_SHELL, PAIR, 30, level, is_tub=True)
        for line in COARSE_CUSHIONS:
            skin(mesh, RED, line, PAIR - 14, 40, level)
        return mesh
    paint, relief = shell_details(WHITE, "corail_table_panel", (-228, 228), 192)
    skin(mesh, paint if fine else WHITE, SHELL_LINE, PAIR, 62, level, relief=relief, is_tub=True)
    near = lambda x: min(abs(x - HALF_PAIR), abs(x + HALF_PAIR))
    # Quilted across: every 76 mm on the backs, 27 on the cushion.
    rib = lambda z: (z - 448) % 76 - 38
    line = lambda u, z: abs((u - 70) % 27 - 13.5) if 56 < u < 312 and z > 400 else 99
    pillow = lambda x, z: box_distance(near(x), z, (0, 985), (172, 66), 64)

    def on_back(x, u, z):
        return 3.5 * math.cos(rib(z) / 76 * math.pi) + groove(38 - abs(rib(z)), 3.2, 5) + 0.9 * wrinkle(x, z)

    def on_cushion(x, u, z):
        sat = math.exp(-((near(x) / 130) ** 2)) * smooth_step(u, -20, 90) * smooth_step(-u, -330, -240)
        return groove(line(u, z), 3, 3.5) - 7 * sat + groove(abs(x) - 430, 3, 3) + 1.6 * wrinkle(x, u)

    def on_head(x, u, z):
        front = smooth_step(u, -190, -150)
        return (groove(pillow(x, z), 4, 4.5) + 7 * smooth_step(-pillow(x, z), 0, 45)) * front + groove(abs(x) - 410, 3, 3) + 0.8 * wrinkle(x, z)

    def sewn(is_seam):
        return (lambda x, u, z: SEAM if is_seam(x, u, z) else RED) if fine else RED

    back = FacetMesh()
    skin(back, sewn(lambda x, u, z: 38 - abs(rib(z)) < 2.5), BACK_LINE, 210, 46, level, steps=2, relief=on_back)
    for x in (-HALF_PAIR + 5, HALF_PAIR - 5):
        mesh.add(back.moved(x=x))
    skin(mesh, sewn(lambda x, u, z: line(u, z) < 2.4), CUSHION_LINE, PAIR - 16, 44, level, steps=2, relief=on_cushion)
    skin(mesh, sewn(lambda x, u, z: u > -170 and abs(pillow(x, z)) < 2.4), HEAD_LINE, PAIR - 8, 78, level, relief=on_head)
    # The arm of the middle, in the gap between the backs.
    skin(mesh, RED, [(-36, 560, -130, 575), (-46, 610, -135, 615), (-84, 810, -160, 815), (-104, 858, -164, 850), (-128, 872, -164, 860)], 24, 9, level, steps=2)
    for s in SIDES:
        arm(mesh, RED, s * 466, (-84, 612), 292, 30, 26, 33, level)
        # Hub of the arm, on the side of the shell.
        plate = lambda k: rounded_outline(-44 * k, 44 * k, -72 * k, 72 * k, 18, 8) if fine else [(-44 * k, -72 * k), (44 * k, -72 * k), (44 * k, 72 * k), (-44 * k, 72 * k)]
        rings = [[(s * (PAIR - 4 + out), u - 92, FLOOR + z + 590) for u, z in plate(k)][::s] for out, k in (((0, 1), (13, 0.97), (21, 0.91), (26, 0.82)) if fine else ((0, 1), (26, 0.84)))]
        walls(mesh, WHITE, rings)
        mesh.patch(WHITE, rings[-1])
        # Holders of the reservation slips.
        chamfered_box(mesh, "corail_slip", (s * HALF_PAIR - 52, s * HALF_PAIR + 52), (-206, -176), (FLOOR + 1118, FLOOR + 1138), 5)
    foot(mesh, WHITE, level)
    return mesh


VELOUR, STRIPE, HEADCLOTH, DARK_SHELL = "corail_velour_dark", "corail_velour_light", "corail_headcloth", "corail_shell_dark"


def stripes(along):
    """Fine light lines on the dark velour, 15 mm apart."""
    return STRIPE if along % 15 < 5.5 else VELOUR


def seat_first(level):
    """Cushions, head rest and arms in striped velour."""
    mesh, half, fine = FacetMesh(), SINGLE - 12, is_sculpted(level)
    if level == 2:
        far_front(mesh, VELOUR, SINGLE, ((0, SINGLE),))
        return mesh
    if level:
        for line in COARSE_CUSHIONS:
            skin(mesh, VELOUR, line, half, 40, level)
        return mesh

    def bolsters(x, u, z):
        """The middle panel lies between two raised sides, with a piping."""
        edge = abs(x) - 168
        return 11 * smooth_step(edge, 0, 26) + groove(edge, 4, 6) - 5 * math.exp(-((x / 110) ** 2)) + wrinkle(x, z - u)

    def wings(x, u, z):
        front = smooth_step(u, -190, -150)
        return 14 * smooth_step(abs(x), 115, 175) * front + 2.5 * (abs(x) < 112 and z > 890) + groove(abs(x) - 205, 3, 3)

    def striped(x, u, z):
        return VELOUR if abs(abs(x) - 168) < 3 else stripes(z if u < 0 else z - u)

    def head(x, u, z):
        """A cloth is held over its top."""
        return HEADCLOTH if abs(x) < 112 and z > 890 and u > -262 else stripes(z if z < 1095 else z - u)

    skin(mesh, striped if fine else VELOUR, BACK_LINE[1:], half, 48, level, steps=2, relief=bolsters)
    skin(mesh, striped if fine else VELOUR, CUSHION_LINE, half - 2, 46, level, steps=2, relief=bolsters)
    skin(mesh, head if fine else VELOUR, HEAD_LINE, half, 84, level, relief=wings)
    for s in SIDES:
        arm(mesh, stripes if fine else VELOUR, s * 224, (-135, 598), 268, 14, 30, 40, level)
    return mesh


def seat_first_shell(level):
    mesh = FacetMesh()
    if level == 2:
        far_back(mesh, DARK_SHELL, SINGLE)
    elif level:
        skin(mesh, DARK_SHELL, COARSE_SHELL, SINGLE, 30, level, is_tub=True)
    else:
        paint, relief = shell_details(DARK_SHELL, "corail_shell_dark_panel", (0,), 172)
        skin(mesh, paint if is_sculpted(level) else DARK_SHELL, SHELL_LINE, SINGLE, 60, level, relief=relief, is_tub=True)
        foot(mesh, DARK_SHELL, level)
    return mesh


def curtain(level):
    """In soft folds over the post between two windows, from under the lamps to below the sill. Left side: +X is the window."""
    mesh, half, low, high, fine = FacetMesh(), 315, 1925, 3046, is_sculpted(level)
    columns, rows = (260, 24) if fine else ((20, 2), (6, 1), (1, 1))[level]

    def place(across, share, face):
        """Gathered at the rail, looser at the hem."""
        turn = across * 5 * math.tau + 0.5 * math.sin(3 * across * math.tau) * (1 - share)
        depth = 13 * (0.55 + 0.45 * share) * math.sin(turn)
        if fine:
            depth += 2.2 * math.sin(across * 27 * math.tau + 1.5 * math.sin(7 * across)) + 1.2 * math.sin(across * 61 * math.tau + 3 * share)
        return 1311 - 8 * share + face * 1.5 + depth, half * (2 * across - 1) * (1 - 0.07 * math.sin(math.pi * share)), low + (high - low) * share

    for face in SIDES:
        grid = [[place(i / columns, j / rows, face) for i in range(columns + 1)] for j in range(rows + 1)]
        for j in range(rows):
            for i in range(columns):
                quad = [grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]]
                mesh.patch("corail_curtain_hem" if fine and j in (0, rows - 1) else "corail_curtain", quad[::face])
    # Its thin edges.
    for j in range(rows):
        for across, turn in ((0, 1), (1, -1)):
            quad = [place(across, k / rows, face) for k, face in ((j, -1), (j, 1), (j + 1, 1), (j + 1, -1))]
            mesh.patch("corail_curtain", quad[::turn])
    return mesh


def table(x0, x1):
    """Between the seats of the middle, fixed to the wall: leaves that fold, round corners and a post on the aisle."""

    def build(level):
        mesh, top, half, fine = FacetMesh(), FLOOR + 720, 245, is_sculpted(level)
        if level == 2:
            mesh.polygon("corail_table", [(x0, -half, top), (x1, -half, top), (x1, half, top), (x0, half, top)])
            return mesh
        if level:
            mesh.box("corail_table", (x0, x1), (-half, half), (top - 30, top), without=("left",))
            return mesh
        steps = 10 if fine else 3

        def ring(inset, z):
            corner = [(x0 + inset + 60 * (1 - math.sin(t)), -half + inset + 60 * (1 - math.cos(t))) for t in (math.pi / 2 * k / steps for k in range(steps, -1, -1))]
            return [(x, y, z) for x, y in [(x1, -half + inset), (x1, half - inset), *[(x, -y) for x, y in corner[::-1]], *corner]]

        edge = ((6, 32), (2, 29), (0, 24), (0, 9), (1, 5), (3, 2), (6, 0)) if fine else ((5, 32), (0, 24), (0, 9), (6, 0))
        rings = [ring(inset, top - drop) for inset, drop in edge]
        walls(mesh, "corail_alu", rings)
        mesh.polygon("corail_table", rings[-1])
        mesh.polygon(DARK_SHELL, rings[0][::-1])
        if fine:
            count, middle = 2 if x1 - x0 > 700 else 1, (x0 + x1) / 2
            for a, b, c, d in [(x0 + 6, x1, -3, 3)] + [(middle - 3, middle + 3, -half + 6, half - 6)] * (count - 1):
                mesh.polygon("corail_slot", [(a, c, top + 0.6), (b, c, top + 0.6), (b, d, top + 0.6), (a, d, top + 0.6)])
            for k in range(count):
                x = x0 + (x1 - x0) * (k + 0.5) / count
                mesh.box("corail_slot", (x - 34, x + 34), (-9, 9), (top, top + 1.5), without=("bottom",))
        count = 40 if fine else 11
        post = [[(x0 + 95 + r * math.cos(math.tau * k / count), r * math.sin(math.tau * k / count), z) for k in range(count)] for z, r in ((FLOOR, 88), (FLOOR + 12, 84), (FLOOR + 30, 26), (top - 32, 24))]
        walls(mesh, DARK_SHELL, post)
        return mesh

    return build
