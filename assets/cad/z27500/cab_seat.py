"""Seat of the driver. General shape and parts from the drawings of a railway driver's seat (REFERENCES.md); the
striped covers of the armrests are on the photos of the cab."""

import math

from ..shared.facets import FacetMesh
from .cab_frame import FLOOR
from .cab_shapes import at_height, body, collar, curve, disc, plate, rounded, socket_screw, stack, tilted

CUSHION = -318
AXIS = 740
# Half of the outline of a cushion: (share of the half width, share of the thickness). Cloth in the middle, a seam, leather at the side.
PADDING = [
    (0, 0.02), (0.2, 0.02), (0.38, 0.01), (0.5, -0.02), (0.545, -0.06), (0.565, -0.17), (0.585, -0.04), (0.63, 0.12), (0.7, 0.27),
    (0.78, 0.35), (0.86, 0.33), (0.92, 0.2), (0.965, -0.02), (0.99, -0.3), (1, -0.6), (0.98, -0.85), (0.93, -1),
]  # fmt: skip


def upholstery(mesh, stations):
    """Cushion through stations: ((s, z), half width, thickness, height of the sides, (ds, dz) out of the cushion)."""
    outline = [(-a, h) for a, h in PADDING[:0:-1]] + PADDING
    # A segment has the cover of its end that is nearer to the side.
    covers = [
        "seat_cloth" if max(abs(outline[k][0]), abs(outline[(k + 1) % len(outline)][0])) < 0.55 else "seat_side_leather"
        for k in range(len(outline))
    ]
    rings = []
    for (s, z), width, thickness, sides, (ds, dz) in stations:
        place = lambda a, h, s=s, z=z, width=width, thickness=thickness, sides=sides, ds=ds, dz=dz: (
            a * width, s + ds * thickness * (h * sides if h > 0 else h), z + dz * thickness * (h * sides if h > 0 else h),
        )  # fmt: skip
        rings.append([place(a, h) for a, h in outline])
    faces = []
    for low, high in zip(rings, rings[1:]):
        for k in range(len(low)):
            j = (k + 1) % len(low)
            faces += [(covers[k], (low[k], low[j], high[j])), (covers[k], (low[k], high[j], high[k]))]
    for face in (rings[0][::-1], rings[-1]):
        middle = tuple(sum(axis) / len(face) for axis in zip(*face))
        faces += [("seat_side_leather", (middle, face[k], face[(k + 1) % len(face)])) for k in range(len(face))]
    volume = sum(
        a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0]) for _, (a, b, c) in faces
    )
    for cover, face in faces:
        mesh.patch(cover, face if volume > 0 else face[::-1])


def seat_cushion(mesh):
    up = (0, 1)
    line = [(474, -46, 190, 0.1), (480, -24, 212, 0.2), (494, -8, 226, 0.4), (520, 0, 236, 0.7), (570, 0, 244, 0.95), (610, -3, 247, 1), (614, -10, 247, 1), (618, -3, 247, 1),
            (700, -8, 250, 1), (790, -14, 250, 1), (870, -16, 246, 0.9), (930, -10, 238, 0.7), (962, -6, 224, 0.4), (978, -20, 206, 0.2)]  # fmt: skip
    upholstery(mesh, [((s, CUSHION + drop), width, 92 if 480 < s < 970 else 50, sides, up) for s, drop, width, sides in line])


def backrest(mesh):
    lean = math.radians(12)
    out = (-math.cos(lean), math.sin(lean))
    line = [(-20, -20, 190, 0.2), (-8, -6, 212, 0.4), (14, 4, 226, 0.7), (60, 14, 236, 1), (130, 22, 240, 1), (134, 14, 240, 1), (138, 22, 240, 1), (220, 20, 244, 1.05),
            (300, 14, 246, 1.05), (304, 6, 246, 1.05), (308, 14, 246, 1.05), (400, 8, 240, 1), (480, 4, 226, 0.8), (540, 0, 204, 0.5), (570, -8, 184, 0.3), (584, -26, 160, 0.1)]  # fmt: skip
    foot = (968, CUSHION + 60)
    at = lambda along, forward: (foot[0] + along * math.sin(lean) - forward * math.cos(lean), foot[1] + along * math.cos(lean) + forward * math.sin(lean))
    upholstery(mesh, [(at(along, forward), width, 84 if -10 < along < 575 else 46, sides, out) for along, forward, width, sides in line])
    head = [(612, -26, 92, 0.1), (620, -10, 112, 0.3), (640, 2, 126, 0.6), (700, 8, 132, 0.7), (760, 4, 128, 0.6), (794, -8, 112, 0.3), (804, -26, 90, 0.1)]
    upholstery(mesh, [(at(along, forward), width, 72 if 615 < along < 800 else 36, sides * 0.6, out) for along, forward, width, sides in head])
    for x in (-52, 52):
        a, b = at(560, -44), at(650, -40)
        mesh.bar("brushed_steel", [(x, *a), (x, *b)], 13, 14)
    # Moulded shell behind the back.
    shell = [(-24, 150), (-10, 196), (60, 214), (220, 220), (380, 214), (500, 194), (556, 160), (566, 130)]
    sections = []
    for along, width in shell:
        s, z = at(along, -82)
        thick = 16 if -20 < along < 560 else 8
        sections.append(((0, s, z), (width, 0, 0), (0, thick * math.cos(lean), -thick * math.sin(lean))))
    body(mesh, "moulded_plastic", sections, 28, 0.5)


def armrest(mesh, side):
    """Padded arm in its striped cover, hinged on the back."""
    x = side * 292
    mesh.turned("moulded_plastic", "x", (0, 992, -104), [(value, radius) for value, radius in ((side * 226, 0), (side * 226, 40), (side * 262, 40), (side * 268, 34), (side * 268, 0))], 32)
    disc_mesh = FacetMesh()
    collar(disc_mesh, "satin_plastic", 0, 0, [(0, 15), (5, 15), (6.4, 13)], 24)
    disc(disc_mesh, "satin_plastic", 0, 0, 6.4, 13, 24)
    mesh.add(disc_mesh.mapped(lambda p: (side * (268 + p[2]), 992 - side * p[0], -104 + p[1])))
    body(mesh, "moulded_plastic", [((x, s, z), (30, 0, 0), (0, 0, 9)) for s, z in ((1002, -106), (940, -112), (760, -117), (600, -121), (572, -121))], 16, 0.6)
    stripes = 40
    rings = []
    for k in range(stripes + 1):
        share = k / stripes
        end = min(share, 1 - share) * 425
        round_end = math.sqrt(max(0.06, 1 - max(0, 1 - end / 40) ** 2))
        width, height = 37 * round_end, 30 * round_end
        s, z = 988 - 425 * share, -84 - 10 * share + 3 * math.sin(math.pi * share)
        ring = []
        for j in range(20):
            angle = math.tau * j / 20
            a, b = (math.copysign(abs(value) ** 0.8, value) for value in (math.cos(angle), math.sin(angle)))
            ring.append((x + width * a, s, z + height * b))
        rings.append(ring)
    for k, (low, high) in enumerate(zip(rings, rings[1:])):
        cover = "armrest_light" if k % 2 else "armrest_dark"
        for j in range(20):
            mesh.patch(cover, [low[j], low[(j + 1) % 20], high[(j + 1) % 20], high[j]])
    mesh.polygon("armrest_dark", rings[0][::-1])
    mesh.polygon("armrest_dark", rings[-1])


def pedestal(mesh):
    at = lambda outline, z: [(x, AXIS + s, z) for x, s in outline]
    ring = lambda width, depth, radius, z: at(rounded(width, depth, radius, 5), z)
    # Plate on the floor, with its bolts, and the two rails.
    rings = [ring(460, 470, 30, FLOOR), ring(460, 470, 30, FLOOR + 10)]
    stack(mesh, "black_steel", rings)
    mesh.polygon("black_steel", rings[-1])
    for x in (-205, 205):
        for s in (-210, 210):
            socket_screw(mesh, x, AXIS + s, FLOOR + 10, 11, "brushed_steel")
    for x in (-150, 150):
        mesh.box("pipe_steel", (x - 19, x + 19), (AXIS - 235, AXIS + 235), (FLOOR + 10, FLOOR + 34), without=("bottom",))
        mesh.box("black_steel", (x - 13, x + 13), (AXIS - 200, AXIS + 200), (FLOOR + 34, FLOOR + 48), without=("bottom",))
    mesh.box("black_steel", (-196, 196), (AXIS - 190, AXIS + 190), (FLOOR + 48, FLOOR + 90))
    # Bellows over the suspension.
    folds, low, high = 7, FLOOR + 90, CUSHION - 176
    pitch = (high - low) / folds
    rings = []
    for fold in range(folds):
        z = low + fold * pitch
        for width, share in ((352, 0.0), (352, 0.12), (394, 0.42), (400, 0.5), (394, 0.58), (352, 0.88)):
            rings.append(ring(width, width - 6, 46, z + share * pitch))
    rings.append(ring(352, 346, 46, high))
    stack(mesh, "bellows_rubber", rings)
    # Frame of the seat, with its side covers.
    mesh.box("black_steel", (-196, 196), (AXIS - 200, AXIS + 200), (high, high + 26))
    stations = [((0, s, CUSHION - 118), (width, 0, 0), (0, 0, height)) for s, width, height in ((486, 180, 20), (500, 214, 34), (560, 236, 42), (760, 244, 44), (920, 240, 46), (990, 214, 40), (1004, 180, 24))]
    body(mesh, "moulded_plastic", stations, 28, 0.5)


def adjustments(mesh):
    """Levers and wheels on both sides of the seat, and the loop of the rails."""
    for side in (-1, 1):
        cheek = FacetMesh()
        outline = [(-150, -26), (120, -30), (196, 10), (214, 90), (196, 128), (150, 130), (112, 60), (40, 26), (-130, 22), (-156, 2)]
        edge = curve([*outline, outline[0]], 3)[:-1]
        smaller = [(a * 0.95, b * 0.95 + 2) for a, b in edge]
        stack(cheek, "satin_plastic", [at_height(edge, 0), at_height(edge, 14), at_height(smaller, 20)])
        cheek.polygon("satin_plastic", at_height(smaller, 20))
        profile = [(20, 30), (30, 30), (34, 27), (34, 12)]
        collar(cheek, "moulded_plastic", 156, 74, profile, 36)
        disc(cheek, "moulded_plastic", 156, 74, 34, 12, 24)
        for k in range(12):
            rib = FacetMesh()
            rib.box("moulded_plastic", (29, 32), (-3, 3), (20, 32), without=("bottom", "right"))
            cheek.add(tilted(rib, 156, 74, k * 30))
        for k, colour in enumerate(("switch_plastic", "satin_plastic", "satin_plastic")):
            plate(cheek, colour, 30, 15, 4, 20, 26, -96 + k * 44, -4)
        body(cheek, "gloss_plastic", [((u, -30 + 2 * abs(u + 10) / 60, 28), (0, half, 0), (0, 0, half * 0.7)) for u, half in ((-70, 3), (-66, 6), (-20, 7), (30, 6), (36, 3))], 14)
        mesh.add(cheek.mapped(lambda p, k=side: (k * (240 + p[2]), 800 + p[0], CUSHION - 112 + p[1]), reverse=side < 0))
    loop = [(-150, 560, FLOOR + 40), (-150, 492, FLOOR + 40), (-140, 470, FLOOR + 62), (-128, 466, FLOOR + 66), (128, 466, FLOOR + 66), (140, 470, FLOOR + 62), (150, 492, FLOOR + 40), (150, 560, FLOOR + 40)]
    mesh.bar("black_steel", loop, 13, 12)


def seat(level):
    mesh = FacetMesh()
    if level:
        mesh.box("seat_cloth", (-235, 235), (480, 975), (CUSHION - 90, CUSHION))
        back = [(0, 960, CUSHION + 30), (0, 1080, CUSHION + 620)]
        body(mesh, "seat_cloth", [(centre, (225, 0, 0), (0, 45, 0)) for centre in back], 8, 0.4)
        body(mesh, "seat_cloth", [(centre, (125, 0, 0), (0, 40, 0)) for centre in ((0, 1090, CUSHION + 660), (0, 1125, CUSHION + 850))], 8, 0.4)
        mesh.box("bellows_rubber", (-190, 190), (550, 930), (FLOOR, CUSHION - 90), without=("bottom",))
        for side in (-1, 1):
            mesh.bar("armrest_dark", [(side * 292, 985, -84), (side * 292, 565, -94)], 66, 6)
        return mesh
    seat_cushion(mesh)
    backrest(mesh)
    for side in (-1, 1):
        armrest(mesh, side)
    pedestal(mesh)
    adjustments(mesh)
    return mesh
