"""Single-arm pantographs, modelled lowered and in the front well: the elbow points to the rear.

The rear one, for 1,500 V, is the same frame turned by half a turn with two wide strips. Angles are
above the horizontal, in degrees. Every part has its origin on the joint that carries it.
"""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolt, chamfered_box, rod, shifted, spindle, tube
from .locomotive_dimensions import WELL_FLOOR
from .roof import insulator

HINGE = (-4750, 3965)
LOWER_ARM, UPPER_ARM = 1500, 2040
HEAD_HEIGHT = 125
# Lowered: the lower arm goes down a little towards the elbow, the upper one comes back over it.
LOWERED = (1.5, 2.0)
SIDES = (-1, 1)
PAINT = "pantograph_paint"


def elbow_offset():
    angle = math.radians(LOWERED[0])
    return LOWER_ARM * math.cos(angle), LOWER_ARM * math.sin(angle)


def head_offset():
    angle = math.radians(LOWERED[1])
    return -UPPER_ARM * math.cos(angle), UPPER_ARM * math.sin(angle)


def raised_angles(strip_height):
    """Angles that bring the strips straight up to a height."""
    setback = -(elbow_offset()[0] + head_offset()[0])
    rise = strip_height - HEAD_HEIGHT - HINGE[1]
    span = math.hypot(setback, rise)
    direction = math.atan2(rise, -setback)
    lower = direction - math.acos((LOWER_ARM**2 + span**2 - UPPER_ARM**2) / (2 * LOWER_ARM * span))
    upper = math.asin((rise - LOWER_ARM * math.sin(lower)) / UPPER_ARM)
    return math.degrees(lower), math.degrees(upper)


def lowered_height():
    return HINGE[1] + elbow_offset()[1] + head_offset()[1] + HEAD_HEIGHT


def base(level):
    """Frame on three insulators, raising springs, air drive."""
    mesh = FacetMesh()
    y, z = HINGE
    foot = z - 96
    for x, py in ((-430, y + 560), (430, y + 560), (0, y - 560)):
        insulator(mesh, x, py, WELL_FLOOR, foot, 118, 4, level=level)
        chamfered_box(mesh, PAINT, (x - 90, x + 90), (py - 90, py + 90), (foot, foot + 16), 4)
        bolt(mesh, "galvanised", (x, py, foot + 16), (0, 0, 1), 38, 22)
    for side in SIDES:
        rod(mesh, PAINT, (side * 430, y + 560, foot + 34), (side * 250, y, foot + 40), 30, 12)
        rod(mesh, PAINT, (side * 250, y, foot + 40), (0, y - 560, foot + 34), 30, 12)
        cheek = [(y - 120, foot + 20), (y + 120, foot + 20), (y + 56, z + 60), (y - 56, z + 60)]
        mesh.prism(PAINT, "x", cheek, sorted((side * 236, side * 264)))
        spindle(mesh, "galvanised", (side * 264, y, z), (side * 304, y, z), [(0, 46), (12, 46), (16, 30), (40, 30)], 14)
        ribs = [(9 * k, 42 if k % 2 else 32) for k in range(58)] if level == 0 and not detail_shapes.is_lean else [(0, 38), (520, 38)]
        spindle(mesh, "spring_steel", (side * 130, y + 60, z - 40), (side * 130, y + 620, z - 48), ribs, 12)
        rod(mesh, "bare_steel", (side * 130, y - 30, z - 38), (side * 130, y + 690, z - 50), 11, 8)
        chamfered_box(mesh, PAINT, sorted((side * 80, side * 180)), (y + 590, y + 640), (foot, z + 10), 6)
        if level == 0:
            tube(mesh, "copper_braid", [(side * 270, y - 40, z - 40), (side * 310, y + 10, z + 50), (side * 280, y + 90, z + 64), (side * 220, y + 150, z + 30)], 10, 8, 4)
    rod(mesh, PAINT, (-430, y + 560, foot + 34), (430, y + 560, foot + 34), 30, 12)
    chamfered_box(mesh, PAINT, (-262, 262), (y - 70, y + 70), (foot + 16, foot + 44), 6)
    spindle(mesh, "gutter_aluminium", (0, y - 500, z - 34), (0, y - 90, z - 34), [(0, 62), (18, 62), (22, 52), (320, 52), (326, 62), (350, 62), (352, 18), (410, 18)], 18)
    if level == 0:
        ribbed = [v for k in range(9) for v in ((20 + k * 34, 34), (28 + k * 34, 62), (38 + k * 34, 62), (48 + k * 34, 34))]
        spindle(mesh, "porcelain", (-330, y - 420, WELL_FLOOR + 130), (-330, y - 40, WELL_FLOOR + 170), ribbed, 14)
        tube(mesh, "rubber", [(-330, y - 420, WELL_FLOOR + 130), (-340, y - 560, WELL_FLOOR + 100), (-300, y - 720, WELL_FLOOR + 40), (-300, y - 800, WELL_FLOOR + 6)], 16, 9, 4)
    # Rests of the head.
    for side in SIDES:
        chamfered_box(mesh, PAINT, sorted((side * 330, side * 400)), (y - 660, y - 600), (foot - 100, z + 10), 6)
        rod(mesh, PAINT, (side * 365, y - 630, foot - 90), (0, y - 560, foot + 20), 20, 8)
    return mesh


def lower_arm(level):
    mesh = FacetMesh()
    y, z = elbow_offset()
    if level == 2:
        mesh.bar(PAINT, [(0, 0, 0), (0, y, z)], 100, 3)
        return mesh
    length = math.hypot(y, z)
    spindle(mesh, PAINT, (-232, 0, 0), (232, 0, 0), [(0, 50), (6, 60), (458, 60), (464, 50)], 20)
    spindle(mesh, PAINT, (0, 0, 0), (0, y, z), [(0, 84), (120, 78), (240, 58), (length - 170, 52), (length - 60, 62), (length, 62)], 18)
    for side in SIDES:
        mesh.prism(PAINT, "z", [(side * 210, 24), (side * 44, 320), (side * 24, 320), (side * 24, 24)], (-9, 9))
        chamfered_box(mesh, PAINT, sorted((side * 128, side * 154)), (-60, 60), (-68, 34), 5)
        spindle(mesh, "galvanised", (side * 176, y, z), (side * 208, y, z), [(0, 40), (16, 40), (18, 24), (32, 24)], 14)
        if level == 0:
            tube(mesh, "copper_braid", [(side * 70, y - 190, z - 34), (side * 110, y - 60, z - 72), (side * 140, y + 70, z - 24), (side * 124, y - 40, z + 52)], 9, 8, 4)
    near, far = (100, -76, -52), (100, y + 66, z - 52)
    rod(mesh, "bare_steel", near, far, 17, 12)
    for point, inwards in ((near, 1), (far, -1)):
        spindle(mesh, PAINT, shifted(point, (1, 0, 0), -24), shifted(point, (1, 0, 0), 24), [(0, 32), (48, 32)], 14)
        spindle(mesh, "brass", shifted(point, (0, inwards, 0), 40), shifted(point, (0, inwards, 0), 110), [(0, 23), (70, 23)], 6)
    spindle(mesh, PAINT, (-176, y, z), (176, y, z), [(0, 46), (4, 54), (348, 54), (352, 46)], 20)
    return mesh


def upper_arm(level):
    """Two tubes that open towards the head, their braces, and the rod that keeps the head level."""
    mesh = FacetMesh()
    y, z = head_offset()
    if level == 2:
        mesh.bar(PAINT, [(0, 0, 0), (0, y, z)], 66, 3)
        return mesh
    at = lambda x, share, lift=0: (x, y * share, z * share + lift)
    for side in SIDES:
        tube(mesh, PAINT, [at(side * 130, 0), at(side * 122, 0.2), at(side * 170, 0.5), at(side * 262, 0.78), at(side * 330, 1)], 23, 12, 4)
        spindle(mesh, PAINT, at(side * 98, 0), at(side * 158, 0), [(0, 56), (60, 56)], 16)
        spindle(mesh, "galvanised", at(side * 312, 1), at(side * 420, 1), [(0, 32), (26, 32), (30, 24), (108, 24)], 14)
        if level == 0:
            tube(mesh, "copper_braid", [at(side * 330, 0.93, -22), at(side * 378, 0.98, -58), at(side * 404, 1.02, -32), at(side * 396, 1, 22)], 8, 7, 4)
    # Bent hoop across the tubes, clear on the photos.
    hoop = [at(-158, 0.44, 0), at(-150, 0.44, 40), at(-70, 0.44, 78), at(70, 0.44, 78), at(150, 0.44, 40), at(158, 0.44, 0)]
    tube(mesh, PAINT, hoop, 17, 10, 4)
    for share, half in ((0.2, 122), (0.62, 208), (0.86, 290)):
        rod(mesh, PAINT, at(-half, share), at(half, share), 15, 10)
    rod(mesh, PAINT, at(-208, 0.62), at(126, 0.24), 10, 8)
    rod(mesh, PAINT, at(-286, 0.86), at(208, 0.62), 10, 8)
    rod(mesh, PAINT, at(-404, 1), at(404, 1), 19, 12)
    rod(mesh, "bare_steel", at(0, 0.02, 54), at(0, 0.98, 34), 9, 8)
    return mesh


def horns(mesh, y, start, height, level, material="horn_aluminium", radius=15):
    for side in SIDES:
        path = [(side * start, y, height), (side * (start + 110), y, height - 8), (side * (start + 210), y, height - 50), (side * (start + 280), y, height - 130), (side * (start + 310), y, height - 230)]
        tube(mesh, material, path, radius, 10 if level == 0 else 6, 4)


def suspension(mesh, spread, level):
    for x in (-345, 345):
        tube(mesh, PAINT, [(x, -spread, HEAD_HEIGHT - 70), (x, -spread * 0.6, 20), (x, 0, 0), (x, spread * 0.6, 20), (x, spread, HEAD_HEIGHT - 70)], 13, 9, 4)
        spindle(mesh, PAINT, (x - 28, 0, 0), (x + 28, 0, 0), [(0, 34), (56, 34)], 16)
        for y in (-spread, spread):
            spindle(mesh, "spring_steel", (x, y, HEAD_HEIGHT - 74), (x, y, HEAD_HEIGHT - 44), [(0, 22), (6, 29), (12, 22), (18, 29), (24, 22), (30, 27)] if level == 0 else [(0, 25), (30, 25)], 12)


def narrow_head(level):
    """25 kV: one light frame of aluminium with a single wide strip of carbon."""
    mesh = FacetMesh()
    if level == 2:
        mesh.box("horn_aluminium", (-560, 560), (-120, 120), (HEAD_HEIGHT - 40, HEAD_HEIGHT))
        return mesh
    for y in (-150, 150):
        mesh.prism("horn_aluminium", "x", [(y - 24, HEAD_HEIGHT - 44), (y + 24, HEAD_HEIGHT - 44), (y + 24, HEAD_HEIGHT - 12), (y - 24, HEAD_HEIGHT - 12)], (-540, 540))
        horns(mesh, y, 530, HEAD_HEIGHT - 26, level)
    mesh.prism("carbon", "x", [(-34, HEAD_HEIGHT - 26), (34, HEAD_HEIGHT - 26), (30, HEAD_HEIGHT - 4), (22, HEAD_HEIGHT), (-22, HEAD_HEIGHT), (-30, HEAD_HEIGHT - 4)], (-470, 470))
    mesh.prism("roof_metal", "x", [(-44, HEAD_HEIGHT - 48), (44, HEAD_HEIGHT - 48), (44, HEAD_HEIGHT - 26), (-44, HEAD_HEIGHT - 26)], (-480, 480))
    for x in (-500, -200, 200, 500):
        chamfered_box(mesh, "horn_aluminium", (x - 30, x + 30), (-150, 150), (HEAD_HEIGHT - 58, HEAD_HEIGHT - 44), 3)
        if level == 0:
            for y in (-150, 0, 150):
                bolt(mesh, "galvanised", (x, y, HEAD_HEIGHT - 58), (0, 0, -1), 18, 10, washer=False)
    suspension(mesh, 150, level)
    return mesh


def wide_head(level):
    """1,500 V: two double strips of copper and carbon on steel pans."""
    mesh = FacetMesh()
    if level == 2:
        for y in (-230, 230):
            mesh.box("collector_copper", (-620, 620), (y - 80, y + 80), (HEAD_HEIGHT - 40, HEAD_HEIGHT))
        return mesh
    for y in (-230, 230):
        for a, b in ((-540, -182), (-178, 178), (182, 540)):
            for shift in (-40, 40):
                strip = [(y + shift - 32, HEAD_HEIGHT - 24), (y + shift + 32, HEAD_HEIGHT - 24), (y + shift + 28, HEAD_HEIGHT - 3), (y + shift + 20, HEAD_HEIGHT), (y + shift - 20, HEAD_HEIGHT), (y + shift - 28, HEAD_HEIGHT - 3)]
                mesh.prism("collector_copper", "x", strip, (a, b))
        pan = [(y - 86, HEAD_HEIGHT - 60), (y + 86, HEAD_HEIGHT - 60), (y + 92, HEAD_HEIGHT - 24), (y - 92, HEAD_HEIGHT - 24)]
        mesh.prism("roof_metal", "x", pan, (-600, 600))
        if level == 0:
            for x in (-480, -240, 0, 240, 480):
                for shift in (-50, 50):
                    bolt(mesh, "galvanised", (x, y + shift, HEAD_HEIGHT - 60), (0, 0, -1), 20, 11, washer=False)
        for shift in (-52, 52):
            horns(mesh, y + shift, 590, HEAD_HEIGHT - 34, level, "horn_aluminium", 16)
        for side in SIDES:
            rod(mesh, "horn_aluminium", (side * 806, y - 52, HEAD_HEIGHT - 92), (side * 806, y + 52, HEAD_HEIGHT - 92), 11, 8)
    suspension(mesh, 230, level)
    return mesh
