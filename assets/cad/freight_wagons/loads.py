"""What the wagons carry: heaps, logs, coils, containers. Each piece stands at its own origin: build.py places it.

The sculpted heaps are made of thousands of stones or scraps. The game only has their outline, with all of it baked.
"""

import math
import random

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from .running_gear import SIDES


def grid(mesh, material, half_width, half_length, height, columns, rows):
    """Surface seen from above, `height(x, y)`."""
    xs = [half_width * (2 * k / columns - 1) for k in range(columns + 1)]
    ys = [half_length * (2 * k / rows - 1) for k in range(rows + 1)]
    points = {(i, j): (x, y, height(x, y)) for i, x in enumerate(xs) for j, y in enumerate(ys)}
    for i in range(columns):
        for j in range(rows):
            mesh.patch(material(i, j) if callable(material) else material, [points[i, j], points[i + 1, j], points[i + 1, j + 1], points[i, j + 1]])


def turned_point(point, axes, centre):
    return tuple(c + sum(point[k] * axes[k][index] for k in range(3)) for index, c in enumerate(centre))


def random_axes(draw):
    """Three directions at right angles, turned at random."""
    a, b, c = (draw.uniform(0, math.tau) for _ in range(3))
    ca, sa, cb, sb, cc, sc = math.cos(a), math.sin(a), math.cos(b), math.sin(b), math.cos(c), math.sin(c)
    return ((ca * cb, sa * cb, -sb), (ca * sb * sc - sa * cc, sa * sb * sc + ca * cc, cb * sc), (ca * sb * cc + sa * sc, sa * sb * cc - ca * sc, cb * cc))


def stone(mesh, material, centre, size, draw):
    """Eight uneven faces."""
    axes = random_axes(draw)
    tips = [tuple(sign * size * draw.uniform(0.7, 1.25) if k == axis else size * draw.uniform(-0.3, 0.3) for k in range(3)) for axis in range(3) for sign in (1, -1)]
    px, nx, py, ny, pz, nz = (turned_point(tip, axes, centre) for tip in tips)
    mesh.closed(material, [[px, py, pz], [py, nx, pz], [nx, ny, pz], [ny, px, pz], [py, px, nz], [nx, py, nz], [ny, nx, nz], [px, ny, nz]])


def stones(mesh, materials, half_width, half_length, height, size, seed):
    draw = random.Random(seed)
    for _ in range(int(half_width * half_length * 4 / (size * 0.78) ** 2)):
        x, y = draw.uniform(-half_width, half_width), draw.uniform(-half_length, half_length)
        own = size * draw.uniform(0.45, 0.8)
        stone(mesh, draw.choice(materials), (x, y, height(x, y) + own * draw.uniform(-0.3, 0.25)), own, draw)


def heap(level, half_width, half_length, height, columns, rows, material):
    """Lean surface of a heap. Farther levels have fewer squares."""
    mesh = FacetMesh()
    divide = 2**level
    grid(mesh, material, half_width, half_length, height, max(2, columns // divide), max(3, rows // divide))
    return mesh


def ballast_height(x, y):
    """Two cones, as the loader leaves them, sunk below the edge of the hopper."""
    cone = math.exp(-(((abs(y) - 2300) / 1500) ** 2))
    return 3790 + 400 * cone * (1 - (x / 1050) ** 2) + 18 * math.sin(x / 130 + y / 210) * math.cos(y / 170)


def ballast(level):
    mesh = heap(level, 985, 4900, ballast_height, 8, 28, "stone_c")
    if not detail_shapes.is_lean:
        stones(mesh, ("stone_a", "stone_a", "stone_b", "stone_c", "stone_d"), 975, 4880, ballast_height, 62, 1)
    return mesh


def wheat_height(x, y):
    return 4050 + 55 * math.cos(y / 720) * (1 - (x / 560) ** 2) + 9 * math.sin(x / 90 + y / 140)


def wheat(level):
    if detail_shapes.is_lean:
        return heap(level, 470, 6380, wheat_height, 4, 24, "wheat_a")
    mesh, draw = FacetMesh(), random.Random(4)
    grid(mesh, lambda i, j: draw.choice(("wheat_a", "wheat_a", "wheat_b", "wheat_c")), 470, 6380, lambda x, y: wheat_height(x, y) + draw.uniform(-5, 5), 50, 640)
    return mesh


# ---------------------------------------------------------------- scrap and coal, in the open wagon
def coal_height(x, y):
    """Four heaps under the edge of the walls."""
    cone = math.cos((y % 3190 - 1595) / 1595 * math.pi / 2) ** 2
    return 2780 + 520 * cone * (1 - (x / 1700) ** 2) + 30 * math.sin(x / 210 + y / 330) * math.cos(y / 260)


def coal(level):
    mesh = heap(level, 1374, 6390, coal_height, 8, 32, "coal_b")
    if not detail_shapes.is_lean:
        stones(mesh, ("coal_a", "coal_a", "coal_b", "coal_c"), 1350, 6360, coal_height, 95, 2)
    return mesh


def scrap_height(x, y):
    bumps = math.sin(x / 330 + 1.3) * math.cos(y / 520) + 0.7 * math.sin(y / 210 + x / 260) + 0.5 * math.cos(y / 130 - x / 190)
    return 2950 + 150 * bumps + 150 * math.cos(y / 2100) * (1 - (x / 1500) ** 2)


def scrap_piece(mesh, material, centre, sizes, axes):
    corners = {signs: turned_point(tuple(s * size / 2 for s, size in zip(signs, sizes)), axes, centre) for signs in ((a, b, c) for a in SIDES for b in SIDES for c in SIDES)}
    faces = []
    for axis in range(3):
        for sign in SIDES:
            order = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
            face = [corners[tuple(sign if k == axis else pair[0 if k == (axis + 1) % 3 else 1] for k in range(3))] for pair in order]
            faces.append(face if sign > 0 else face[::-1])
    mesh.closed(material, faces)


def scrap(level):
    """Plates, beams and bars thrown in. The largest ones stand out of the heap in the game too."""
    mesh, draw = heap(level, 1374, 6390, scrap_height, 8, 32, "scrap_b"), random.Random(3)
    materials = ("scrap_a", "scrap_a", "scrap_a", "scrap_b", "scrap_b", "scrap_b", "scrap_c", "scrap_c", "scrap_e", "scrap_e", "scrap_d")
    for _ in range(34 if level < 2 else 0):
        x, y = draw.uniform(-760, 760), draw.uniform(-5700, 5700)
        sizes = draw.choice(((1100, 160, 130), (800, 420, 30), (1300, 90, 90), (600, 500, 40)))
        around, lean = draw.uniform(0, math.tau), draw.uniform(-0.35, 0.35)
        ca, sa, cl, sl = math.cos(around), math.sin(around), math.cos(lean), math.sin(lean)
        axes = ((ca * cl, sa * cl, sl), (-sa, ca, 0), (-ca * sl, -sa * sl, cl))
        scrap_piece(mesh, draw.choice(materials), (x, y, min(3330, scrap_height(x, y) + 60)), sizes, axes)
    if not detail_shapes.is_lean:
        for _ in range(4200):
            x, y = draw.uniform(-1290, 1290), draw.uniform(-6300, 6300)
            sizes = draw.choice(((380, 50, 46), (260, 190, 12), (480, 30, 30), (200, 150, 70), (330, 260, 10), (150, 130, 110)))
            around, lean, roll = draw.uniform(0, math.tau), draw.uniform(-0.3, 0.3), draw.uniform(-0.3, 0.3)
            ca, sa, cl, sl, cr, sr = math.cos(around), math.sin(around), math.cos(lean), math.sin(lean), math.cos(roll), math.sin(roll)
            first = (ca * cl, sa * cl, sl)
            second = (-sa * cr + ca * sl * sr, ca * cr + sa * sl * sr, -cl * sr)
            third = (first[1] * second[2] - first[2] * second[1], first[2] * second[0] - first[0] * second[2], first[0] * second[1] - first[1] * second[0])
            scrap_piece(mesh, draw.choice(materials), (x, y, scrap_height(x, y) + draw.uniform(-10, 22)), sizes, (first, second, third))
    return mesh


# ---------------------------------------------------------------- logs, lying along the wagon around their own axis
LOG_LENGTH = 5700


def log(seed):
    def build(level):
        mesh, draw = FacetMesh(), random.Random(seed)
        radius, taper = draw.uniform(305, 325), draw.uniform(0.86, 0.93)
        phase, oval = draw.uniform(0, 6), draw.uniform(0.02, 0.05)
        sides, parts = ((10, 2), (10, 1), (5, 1))[level] if detail_shapes.is_lean or level else (130, 110)
        ridges = [draw.uniform(0, 6) for _ in range(6)]

        def bark_tone(angle, share):
            """Dark at the bottom of the furrows, moss on one side, in soft patches."""
            y = LOG_LENGTH * (share - 0.5)
            twist = angle + 0.10 * math.sin(y / 260 + ridges[0]) + 0.05 * math.sin(y / 90 + ridges[1])
            if abs(math.sin(13 * twist + ridges[2])) < 0.38:
                return "bark_dark"
            patch = math.sin(2.3 * angle + y / 420 + ridges[3]) + math.sin(y / 610 - angle + ridges[4])
            return "bark_moss" if patch > 0.95 else "bark"

        def point(k, share):
            angle, y = math.tau * k / sides, LOG_LENGTH * (share - 0.5)
            own = radius * (1 - (1 - taper) * share) * (1 + oval * math.cos(2 * angle + phase))
            if not detail_shapes.is_lean:
                # Ridges of the bark: long, broken, and crooked.
                twist = angle + 0.10 * math.sin(y / 260 + ridges[0]) + 0.05 * math.sin(y / 90 + ridges[1])
                own += 9 * abs(math.sin(13 * twist + ridges[2])) ** 0.6 * (0.6 + 0.4 * math.sin(y / 70 + 9 * angle)) - 5 + 3 * math.sin(31 * angle + y / 45)
            return own * math.cos(angle), y, own * math.sin(angle)

        for j in range(parts):
            for k in range(sides):
                a, b = point(k, j / parts), point(k + 1, j / parts)
                c, d = point(k + 1, (j + 1) / parts), point(k, (j + 1) / parts)
                mesh.patch("bark" if detail_shapes.is_lean else bark_tone(math.tau * k / sides, j / parts), [a, d, c, b])
        for share, away in ((0, 1), (1, -1)):
            rings = 1 if detail_shapes.is_lean else 22
            edge = [point(k, share) for k in range(sides)]
            y = edge[0][1]
            scaled = lambda ring: [(x * ring / rings, y, z * ring / rings) for x, _, z in edge]
            for ring in range(1, rings + 1):
                # Rings of the years, paler at their outside.
                tone = "wood_cut" if detail_shapes.is_lean else "wood_heart" if ring < 9 and ring % 2 else ("wood_cut", "wood_ring")[ring % 2]
                inner, outer = scaled(ring - 1), scaled(ring)
                for k in range(sides):
                    j = (k + 1) % sides
                    face = [outer[k], outer[j], inner[j], inner[k]] if ring > 1 else [outer[k], outer[j], (0, y, 0)]
                    mesh.patch(tone, face if away > 0 else face[::-1])
        return mesh

    return build


# ---------------------------------------------------------------- coil of sheet steel, its axis across the wagon
def coil(level):
    mesh, outer, bore, half = FacetMesh(), 800, 305, 650
    sides = (28, 16, 10)[level] if detail_shapes.is_lean or level else 96
    profile = [(-half, bore), (-half, outer), (half, outer), (half, bore)]
    if not detail_shapes.is_lean:
        # The edges of the turns never line up.
        draw = random.Random(8)
        face = [(half + draw.uniform(-5, 4), bore + (outer - bore) * k / 40) for k in range(41)]
        profile = [(-x, r) for x, r in face] + face[::-1]
    mesh.turned("steel_coil", "x", (0, 0, 0), profile, sides)
    if not detail_shapes.is_lean:
        for x in (-330, 0, 330):
            mesh.turned("coil_strap", "x", (0, 0, 0), [(x - 17, outer - 2), (x - 17, outer + 2.5), (x + 17, outer + 2.5), (x + 17, outer - 2)], sides)
        mesh.box("marking_white", (half + 3, half + 6), (-620, -420), (-60, 90))
        for z in (-30, 10, 50):
            mesh.box("plate_black", (half + 6, half + 7), (-600, -440), (z, z + 14))
    return mesh


# ---------------------------------------------------------------- containers, their front towards -Y
def corrugated(mesh, paint, place, length, low, high, pitch=278, depth=36):
    """Sheet folded in trapezoids, sunk behind the frame. `place(along, height, depth)`."""
    count = round(length / pitch)
    step, points = length / count, []
    for k in range(count):
        start = k * step
        points += [(start, 0), (start + step * 0.25, 0), (start + step * 0.5, depth), (start + step * 0.75, depth)]
    points.append((length, 0))
    for (a, da), (b, db) in zip(points, points[1:]):
        mesh.patch(paint, [place(a, low, 6 + da), place(b, low, 6 + db), place(b, high, 6 + db), place(a, high, 6 + da)])


def container(length, paint, roof, name, code, is_cold=False):
    half_length, half_width, height = length / 2, 1219, 2591

    def build(level):
        mesh = FacetMesh()
        if detail_shapes.is_lean or level:
            mesh.box(paint, (-half_width, half_width), (-half_length, half_length), (0, height), without=("top", "bottom"))
            mesh.polygon(roof, [(-half_width, -half_length, height), (half_width, -half_length, height), (half_width, half_length, height), (-half_width, half_length, height)])
            mesh.polygon("hidden_steel", [(-half_width, half_length, 0), (half_width, half_length, 0), (half_width, -half_length, 0), (-half_width, -half_length, 0)])
            return mesh
        from .inscriptions import Board

        post, rail, low, high = 150, 110, 160, height - 110
        for x in SIDES:
            for y in SIDES:
                mesh.box(paint, sorted((x * half_width, x * (half_width - post))), sorted((y * half_length, y * (half_length - post))), (0, height))
                for z in (0, height - 118):
                    mesh.box("step_zinc", sorted((x * (half_width + 2), x * (half_width - 160))), sorted((y * (half_length + 2), y * (half_length - 176))), (z, z + 118))
            mesh.box(paint, sorted((x * half_width, x * (half_width - 60))), (-half_length, half_length), (0, low))
            mesh.box(paint, sorted((x * half_width, x * (half_width - 60))), (-half_length, half_length), (high, height))
            inner = half_length - post
            place = (lambda a, b, d: (half_width - d, a - inner, b)) if x > 0 else (lambda a, b, d: (d - half_width, inner - a, b))
            corrugated(mesh, paint, place, 2 * inner, low, high, *((120, 7) if is_cold else ()))
            board = Board(mesh, (lambda a, b, d: (half_width - 5 - d, a, b)) if x > 0 else (lambda a, b, d: (5 + d - half_width, -a, b)), "marking_dark" if is_cold else "marking_white")
            board.text(-half_length + 500 if length > 9000 else -half_length + 350, 950, 760 if length > 9000 else 480, name, weight=0.03)
            board.text(half_length - 1500, 2150, 130, code, weight=0.02)
            board.text(half_length - 1000, 1980, 110, "45R1" if is_cold else "42G1" if length > 9000 else "22G1")
        place = lambda a, b, d: (-half_width + 60 + b, a - half_length + post, height - d)
        for k in range(round(length / 278)):
            y = -half_length + 150 + k * (length - 300) / round(length / 278)
            mesh.box(roof, (-half_width + 60, half_width - 60), (y, y + 130), (height - 30, height - 5), without=("bottom",))
        mesh.polygon(roof, [(-half_width, -half_length, height - 30), (half_width, -half_length, height - 30), (half_width, half_length, height - 30), (-half_width, half_length, height - 30)])
        mesh.polygon("hidden_steel", [(-half_width, half_length, 0), (half_width, half_length, 0), (half_width, -half_length, 0), (-half_width, -half_length, 0)])
        for y in SIDES:
            mesh.box(paint, (-half_width, half_width), sorted((y * half_length, y * (half_length - 60))), (0, low))
            mesh.box(paint, (-half_width, half_width), sorted((y * half_length, y * (half_length - 60))), (high, height))
        inner = half_width - post
        front = lambda a, b, d: (a - inner, d - half_length, b)
        rear = lambda a, b, d: (inner - a, half_length - d, b)
        if is_cold:
            cooling_unit(mesh, front, 2 * inner, low, high)
        else:
            corrugated(mesh, paint, front, 2 * inner, low, high)
        # Doors: two leaves, four locking bars.
        mesh.patch(paint, [rear(0, low, 14), rear(2 * inner, low, 14), rear(2 * inner, high, 14), rear(0, high, 14)])
        mesh.patch("hose_rubber", [rear(inner - 14, low, 12), rear(inner + 14, low, 12), rear(inner + 14, high, 12), rear(inner - 14, high, 12)])
        for a in (190, 760, 2 * inner - 760, 2 * inner - 190):
            x = inner - a
            detail_shapes.rod(mesh, "step_zinc", (x, half_length + 8, low - 60), (x, half_length + 8, high + 60), 17, 8)
            for z in (420, 1290, 2160):
                mesh.box(paint, (x - 60, x + 60), (half_length - 14, half_length + 16), (z - 30, z + 30))
            mesh.box("step_zinc", sorted((x, x + 330 * (1 if a < inner else -1))), (half_length + 6, half_length + 20), (1080, 1120))
        board = Board(mesh, lambda a, b, d: (-a, half_length - 14 - d, b), "marking_dark" if is_cold else "marking_white")
        board.text(260, 2150, 110, code)
        for row, words in enumerate(("MAX. GROSS  30 480 KG", "TARE  3 750 KG", "NET  26 730 KG")):
            board.text(260, 1850 - 110 * row, 62, words)
        return mesh

    return build


def cooling_unit(mesh, place, width, low, high):
    """Front of a refrigerated container: fan, grilles and the cupboard of the controls."""
    panel = lambda material, a0, a1, b0, b1, depth: mesh.patch(material, [place(a0, b0, depth), place(a1, b0, depth), place(a1, b1, depth), place(a0, b1, depth)])
    panel("gas_white", 0, width, low, high, 40)
    middle, height = width * 0.62, 1420
    for radius, material, depth in ((430, "step_zinc", 30), (395, "plate_black", 28), (120, "step_zinc", 20)):
        points = [place(middle + radius * math.cos(math.tau * k / 40), height + radius * math.sin(math.tau * k / 40), depth) for k in range(40)]
        mesh.patch(material, points)
    for k in range(1, 5):
        detail_shapes.swept(mesh, "step_zinc", [place(middle + 84 * k * math.cos(math.tau * j / 40), height + 84 * k * math.sin(math.tau * j / 40), 14) for j in range(41)], [6] * 41, 5)
    panel("wagon_grey", 90, 560, 900, 1900, 16)
    panel("sign_blue", 150, 500, 1500, 1800, 12)
    panel("marking_white", 180, 400, 1180, 1300, 12)
    for k in range(11):
        panel("plate_black", 120, width - 120, 260 + k * 46, 282 + k * 46, 30)
    for b in (2020, 2230):
        panel("step_zinc", 60, width - 60, b, b + 12, 34)
    panel("danger_red", width - 420, width - 250, 2080, 2200, 30)


CONTAINERS = {
    "container_40": container(12192, "container_rust", "container_rust_roof", "MEDITAINER", "MDTU 418 207 6"),
    "container_20": container(6058, "container_blue", "container_blue_roof", "OCCITRANS", "OCTU 220 964 1"),
    "reefer_40": container(12192, "gas_white", "reefer_roof", "FRIOSUD", "FRSU 731 558 0", True),
    "reefer_20": container(6058, "gas_white", "reefer_roof", "FRIOSUD", "FRSU 204 117 3", True),
}
