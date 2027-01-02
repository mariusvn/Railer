"""Seats of the saloons: cushions, moulded shells, arms, handles, folding seats, tables.

A seat is drawn around its middle, on its floor, looking towards +Y, with the foot of its back at y = 0.
"""

from .saloon_layout import SEATS_X
from .saloon_tools import *

HALF = 226
BACK = curve([(18, 418), (2, 520), (-6, 650), (-22, 790), (-44, 930)])
CUSHION = [(4, 440), (150, 436), (300, 446), (392, 450)]
HEAD_FOOT, HEAD_TOP = 918, 1188
PAD_X = (SEATS_X[0] + SEATS_X[1]) / 2
ARM_X = SEATS_X[0] - HALF - 26


def folds(x, along):
    """Soft waves of a stuffed cushion, only sculpted."""
    return 1.1 * math.sin(x / 31 + 2.1 * math.sin(along / 47)) * math.sin(along / 38 + 1.3 * math.sin(x / 53)) if is_sculpted() else 0


def seam(x, place, width=3.2, depth=3.5):
    return depth * dent(x, place, width) if is_sculpted() else 0


def back(mesh):
    shape = section(HALF, 34, 50, lambda share: 15 * dent(abs(share), 0.72, 0.24) - 5)
    rings = []
    for q in shares((0, 0.3, 0.64, 1), 90):
        (u, z), (nu, nz) = BACK(q)
        half = 1 - 0.035 * (1 - math.sin(math.pi * min(1, q * 1.15)))
        ring = []
        for x, out in shape:
            out += 5 * math.sin(math.pi * q) + folds(x, q * 500) - seam(abs(x), 150) - seam(q * 500, 318) - 2.2 * dent(abs(x), 150, 14) * is_sculpted()
            out += 2.4 * dent(abs(x), HALF - 9, 4) * is_sculpted()
            ring.append((x * half, u + nu * out, z + nz * out))
        rings.append(ring)
    surface(mesh, "regio_cloth", rings, (0, 3000, 900))


def cushion(mesh):
    top = curve(CUSHION)
    shape = section(HALF, 30, 96, lambda share: 11 * dent(abs(share), 0.74, 0.22) - 4)
    rows = [(top(q), 1.0, q * 390) for q in shares((0, 0.55, 1), 60)]
    # The front edge rolls down.
    (u, z), _ = top(1)
    turns = [9 * k for k in range(1, 11)] if is_sculpted() else [] if detail_shapes.is_coarse else [36, 72]
    rows += [(((u + 46 * math.sin(math.radians(turn)), z - 46 * (1 - math.cos(math.radians(turn)))), (math.sin(math.radians(turn)), math.cos(math.radians(turn)))), 1 - 0.05 * turn / 90, 400 + turn) for turn in turns]
    rows.append((((u + 46, z - 92), (1, 0)), 0.95, 560))
    rings = []
    for (place, normal), half, along in rows:
        normal = (abs(normal[0]), abs(normal[1])) if along >= 400 else (0, 1)
        ring = []
        for x, out in shape:
            out += folds(x + 90, along) - seam(abs(x), 156) - seam(along, 345) + 2.4 * dent(abs(x), HALF - 8, 4) * is_sculpted()
            # The sides go straight down, whatever the slope.
            down = min(out, 0) if abs(x) > HALF - 31 else 0
            ring.append((x * half, place[0] + normal[0] * (out - down), max(place[1] + normal[1] * (out - down) + down, 338)))
        rings.append(ring)
    surface(mesh, "regio_cloth", rings, (0, 400, 3000))


def head(mesh, material="regio_leather"):
    """Leather head rest: closed, hollow in its middle, its wings towards the passenger, round top corners."""
    corner, height = 58, HEAD_TOP - HEAD_FOOT
    rows = [(0, 1.0, 1), (0.38, 1.01, 1), ((height - corner) / height, 1.012, 0.96)]
    if is_sculpted():
        rows = [(k / 24 * (height - corner) / height, 1.0 + 0.012 * math.sin(math.pi / 2 * k / 24), 1 - 0.04 * k / 24) for k in range(25)]
    for turn in [9 * k for k in range(1, 10)] if is_sculpted() else [36, 72]:
        angle = math.radians(turn)
        rows.append(((height - corner + corner * math.sin(angle)) / height, 1.012 - corner * (1 - math.cos(angle)) / HALF, 0.96 - 0.5 * (1 - math.cos(angle))))
    front = section(HALF, 26, 40, lambda share: 32 * abs(share) ** 2.4 - 12)
    rear = [(x, -70 - 9 * (1 - (x / HALF) ** 2)) for x in ([HALF * (1 - k / 12) for k in range(25)] if is_sculpted() else [HALF * 0.93, HALF * 0.35, -HALF * 0.35, -HALF * 0.93])]
    line = curve([(-34, HEAD_FOOT), (-26, HEAD_FOOT + 90), (-38, HEAD_FOOT + 200), (-58, HEAD_TOP)])
    rings = []
    for share, half, thick in rows:
        (u, _), _ = line(share)
        z, fade = HEAD_FOOT + share * height, thick
        ring = []
        for x, out in front + rear:
            out = -20 + (out + 20) * fade
            if is_sculpted():
                out += (0.8 * folds(x, z) - seam(abs(x), 178, 3, 2.5)) * (1 if out > -50 else 0.3)
            ring.append((x * half, u + out, z))
        rings.append(ring)
    loft(mesh, material, rings)


def moulding(mesh):
    """White shell behind the back and under the cushion, its table folded against it."""
    line = curve([(-104, 920), (-103, 760), (-92, 600), (-72, 450), (-34, 345), (60, 310), (250, 314), (428, 354)])
    shape = section(HALF + 2, 26, 52, lambda share: 9 * (1 - share**2))
    # A lip that goes into the cushions: its edge is closed from every side.
    shape = [(-HALF + 30, shape[0][1]), *shape, (HALF - 30, shape[-1][1])]
    rings = []
    for q in shares((0, 0.33, 0.58, 0.72, 1), 110):
        (u, z), normal = line(q)
        normal = (-abs(normal[0]), -abs(normal[1]))
        ring = []
        for x, out in shape:
            if is_sculpted():
                # Folded table: a plate that stands out, a gap around it, then a pressed field below.
                near = lambda value, low, high, soft=3: 1 / (1 + math.exp(-(value - low) / soft)) / (1 + math.exp((value - high) / soft))
                out += 7 * near(z, 575, 905) * near(abs(x), -999, 192) * (q < 0.5) - 5 * near(z, 395, 535) * near(abs(x), -999, 160) * (q < 0.6)
                out -= 3 * dent(z, 566, 4) * (q < 0.5)
            ring.append((x * (1 - 0.03 * max(0, 1 - q / 0.1)), u + normal[0] * out, z + normal[1] * out))
        rings.append(ring)
    surface(mesh, "regio_shell", rings, (0, -900, -900))
    if is_sculpted():
        for x in (-150, 150):
            mesh.turned("regio_shell", "x", (x, -100, 566), [(-34, 0), (-34, 8), (34, 8), (34, 0)], 12)
        mesh.box("regio_steel", (-22, 22), (-122, -108), (888, 902))


def seat_cloth(level):
    mesh = FacetMesh()
    if level == 2:
        mesh.polygon("regio_cloth", [(-HALF, 30, 300), (HALF, 30, 300), (HALF, -50, 930), (-HALF, -50, 930)][::-1])
        return mesh
    back(mesh)
    cushion(mesh)
    return mesh


def seat_shell(level):
    mesh = FacetMesh()
    if level == 2:
        mesh.polygon("regio_leather", [(-HALF, -60, 930), (HALF, -60, 930), (HALF, -60, HEAD_TOP), (-HALF, -60, HEAD_TOP)][::-1])
        return mesh
    if level == 1:
        mesh.box("regio_leather", (-HALF, HALF), (-110, -24), (920, HEAD_TOP), without=("bottom",))
        mesh.polygon("regio_shell", [(-HALF, -80, 330), (HALF, -80, 330), (HALF, -80, 920), (-HALF, -80, 920)])
        return mesh
    head(mesh)
    moulding(mesh)
    # Foot, hidden behind the legs.
    chamfered_box(mesh, "regio_pedestal", (-34, 34), (90, 240), (0, 322), 10)
    return mesh


def arm(mesh, x, level):
    """Arm with a round hub and a padded top."""
    count = 20 if is_sculpted() else 8

    def ring(u, z, high, wide):
        return [(x + wide * math.cos(turn), u, z + high * math.sin(turn)) for turn in (2 * math.pi * (k + 0.5) / count for k in range(count))]

    if level:
        mesh.box("regio_arm", (x - 22, x + 22), (-40, 330), (640, 676), without=("front",))
        return
    rings = [ring(-46, 646, 14, 15), ring(-20, 650, 30, 25), ring(120, 655, 25, 25), ring(300, 660, 18, 24), ring(334, 658, 8, 12)]
    loft(mesh, "regio_arm", rings)
    if is_sculpted():
        for side in (-1, 1):
            mesh.turned("regio_shell", "x", (x + side * 24, -8, 648), [(-4, 0), (-4, 27), (4, 24), (4, 0)], 24)


def pair_fittings(level, direction):
    """Arms, handle and socket of two seats of the left side, in the axes of the car. `direction` is 1 when they look to the rear."""
    mesh = FacetMesh()
    if level == 2:
        return nothing()
    arm(mesh, ARM_X, level)
    arm(mesh, PAD_X, level)
    if level == 0:
        x = SEATS_X[0] - HALF + 2
        # Handle around the corner of the head rest, on the aisle.
        rail(mesh, level, [(x + 62, -112, 1150), (x + 4, -128, 1158), (x - 12, -116, 1140), (x - 12, -96, 905)], 13, "regio_handle", 6, 34)
        chamfered_box(mesh, "regio_shell", (PAD_X - 24, PAD_X + 24), (-20, 70), (420, 560), 12)
        # Beam from the foot of the aisle to the wall.
        mesh.box("regio_pedestal", (SEATS_X[0] + 30, SEATS_X[1] + 200), (120, 200), (286, 318), without=("left", "right", "top"))
        if is_sculpted():
            mesh.turned("regio_slot", "y", (PAD_X, 70.5, 505), [(0, 0), (0, 17), (1, 17), (1, 0)], 20)
            mesh.turned("regio_sign_white", "y", (PAD_X, 70.5, 505), [(0, 17), (0, 21), (2, 21), (2, 17)], 20)
            mesh.turned("regio_yellow", "y", (PAD_X, 70.5, 455), [(0, 0), (0, 14), (1, 14), (1, 0)], 16)
    return mesh if direction > 0 else mesh.mapped(lambda p: (p[0], -p[1], p[2]), reverse=True)


def folding_cloth(level):
    """Padded back and edge of a folding seat, against a wall at y = 0."""
    mesh = FacetMesh()
    if level == 2:
        return nothing()
    if level == 1:
        mesh.box("regio_cloth", (-205, 205), (0, 62), (480, 860), without=("front", "bottom"))
        return mesh
    for low, high, out in ((640, 872, 46), (560, 690, 98)):
        rings, corner = [], 40
        angles = [6 * k for k in range(16)] if is_sculpted() else [0, 36, 72]
        shape = section(205, 26, out - 2, lambda share: 5 * (1 - share**2))
        for z, inset in [(low, 0), *((high - corner + corner * math.sin(math.radians(a)), corner * (1 - math.cos(math.radians(a)))) for a in angles)]:
            rings.append([(x * (1 - inset / 205), max(out + lift - 0.6 * inset + 0.6 * folds(x, z), 1), z) for x, lift in shape])
        surface(mesh, "regio_cloth", rings, (0, 2000, 800))
        mesh.patch("regio_cloth", rings[-1] if rings[-1][0][0] > 0 else rings[-1][::-1])
    return mesh


def folding_hard(level):
    mesh = FacetMesh()
    if level == 2:
        return nothing()
    pillow_box(mesh, level, "regio_shell", (-212, 212), (0, 104), (300, 585), 30, "x") if level == 0 else mesh.box("regio_shell", (-212, 212), (0, 100), (300, 560), without=("front",))
    if is_sculpted():
        screws(mesh, lambda a, b, depth: (-a, 104 - depth, b), [(-170, 340), (170, 340), (-170, 540), (170, 540)])
    return mesh


def turned_to_aisle(build):
    """The same on the left wall: it looks at the middle of the car."""
    return lambda level: build(level).mapped(lambda p: (-p[1], p[0], p[2]))


def table(level):
    """Table between two pairs face to face, on the left, on one foot."""
    mesh = FacetMesh()
    if level == 2:
        return nothing()
    x0, x1, half, top = 400, 1290, 190, 740
    if level:
        mesh.box("regio_table", (x0, x1), (-half, half), (top - 26, top))
        return mesh
    count = 12 if is_sculpted() else 4
    ring = lambda inset, z: [(x, s, z) for x, s in rounded_outline(x0 + inset, x1, -half + inset, half - inset, 90, count)]
    rings = [ring(14, top - 30), ring(0, top - 18), ring(0, top - 8), ring(7, top)]
    loft(mesh, "regio_table", rings)
    mesh.turned("regio_pedestal", "z", (560, 0, 0), [(0, 0), (0, 74), (14, 68), (34, 30), (top - 62, 30), (top - 30, 60), (top - 30, 0)], 20 if is_sculpted() else 10)
    return mesh


CLOTH = {"seat_cloth": seat_cloth, "folding_cloth": folding_cloth, "folding_side_cloth": turned_to_aisle(folding_cloth)}
HARD = {
    "seat_shell": seat_shell,
    "pair_to_rear": lambda level: pair_fittings(level, 1),
    "pair_to_front": lambda level: pair_fittings(level, -1),
    "folding_hard": folding_hard,
    "folding_side_hard": turned_to_aisle(folding_hard),
    "table": table,
}
