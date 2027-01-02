"""The two single-arm pantographs, modelled lowered over cab 1: the elbow points to the middle of the locomotive.

The other one is the same by half a turn, and is the one that goes up. Every part has its origin on the joint that carries it.
Angles are above the horizontal, in degrees. Arms measured on a photo of BB 7379 with both of them up.
"""

import math

from ..bb26000.pantographs import horns
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolt, chamfered_box, rod, spindle, tube
from .dimensions import DECK, SIDES

HINGE = (-4500, 4010)
LOWER_ARM, UPPER_ARM = 1480, 2030
HEAD_HEIGHT = 120
LOWERED = (4.4, 0.3)
PAINT = "pantograph_black"


def insulator(mesh, x, y, bottom, top, radius, sheds, material="insulator_glaze", level=0):
    """Upright porcelain with its sheds, between two metal feet."""
    height = top - bottom
    if level:
        spindle(mesh, material, (x, y, bottom), (x, y, top), [(0, radius * 0.9), (20, radius * 0.85), (height, radius * 0.6)], 9)
        return
    pitch = (height - 50) / sheds
    profile = [(0, radius * 0.5)]
    for k in range(sheds):
        foot = 25 + k * pitch
        profile += [(foot, radius * 0.52), (foot + pitch * 0.3, radius), (foot + pitch * 0.46, radius * 0.97)]
        if not detail_shapes.is_lean:
            profile.append((foot + pitch * 0.95, radius * 0.52))
    spindle(mesh, material, (x, y, bottom), (x, y, top), [*profile, (height, radius * 0.5)], 11 if detail_shapes.is_lean else 22)
    spindle(mesh, "galvanised", (x, y, bottom), (x, y, bottom + 1), [(0, radius * 0.86), (24, radius * 0.8)], 10)


def elbow_offset():
    angle = math.radians(LOWERED[0])
    return LOWER_ARM * math.cos(angle), LOWER_ARM * math.sin(angle)


def head_offset():
    angle = math.radians(LOWERED[1])
    return -UPPER_ARM * math.cos(angle), UPPER_ARM * math.sin(angle)


def lowered_height():
    return HINGE[1] + elbow_offset()[1] + head_offset()[1] + HEAD_HEIGHT


def raised_angles(strip_height):
    """Angles of both arms that bring the strips straight up to a height."""
    setback = -(elbow_offset()[0] + head_offset()[0])
    rise = strip_height - HEAD_HEIGHT - HINGE[1]
    span = math.hypot(setback, rise)
    direction = math.atan2(rise, -setback)
    lower = direction - math.acos((LOWER_ARM**2 + span**2 - UPPER_ARM**2) / (2 * LOWER_ARM * span))
    upper = math.asin((rise - LOWER_ARM * math.sin(lower)) / UPPER_ARM)
    return math.degrees(lower), math.degrees(upper)


def engine_keys(heights=(4.6, 5.0, 5.5, 6.0, 6.5)):
    """Turns around the x axis of the engine for the rear pantograph, for each node: one relative to the part that carries it."""
    rows = {"lower_arm": [(round(lowered_height() / 1000, 2), 0)], "upper_arm": [(round(lowered_height() / 1000, 2), 0)], "head": [(round(lowered_height() / 1000, 2), 0)]}
    for height in heights:
        lower, upper = raised_angles(height * 1000)
        first, second = lower - LOWERED[0], upper - LOWERED[1]
        for name, turn in (("lower_arm", -first), ("upper_arm", first + second), ("head", -second)):
            rows[name].append((height, round(turn, 2)))
    return rows


def base(level):
    """Frame on three insulators, raising springs, and the air cylinder in its long box."""
    mesh = FacetMesh()
    y, z = HINGE
    foot = z - 120
    for x, py in ((-470, y + 420), (470, y + 420), (0, y - 520)):
        insulator(mesh, x, py, DECK, foot, 112, 4, material="insulator_glaze", level=level)
        chamfered_box(mesh, PAINT, (x - 80, x + 80), (py - 80, py + 80), (foot, foot + 16), 4)
        bolt(mesh, "galvanised", (x, py, foot + 16), (0, 0, 1), 36, 20)
    for side in SIDES:
        rod(mesh, PAINT, (side * 470, y + 420, foot + 32), (side * 250, y, foot + 40), 28, 10)
        rod(mesh, PAINT, (side * 250, y, foot + 40), (0, y - 520, foot + 32), 28, 10)
        cheek = [(y - 110, foot + 20), (y + 110, foot + 20), (y + 52, z + 56), (y - 52, z + 56)]
        mesh.prism(PAINT, "x", cheek, sorted((side * 238, side * 262)))
        spindle(mesh, "galvanised", (side * 262, y, z), (side * 298, y, z), [(0, 44), (12, 44), (16, 28), (36, 28)], 12)
        ribs = [(9 * k, 42 if k % 2 else 32) for k in range(54)] if level == 0 and not detail_shapes.is_lean else [(0, 38), (486, 38)]
        spindle(mesh, "spring_steel", (side * 135, y - 60, z - 44), (side * 135, y - 560, z - 54), ribs, 10)
        rod(mesh, "bare_steel", (side * 135, y + 30, z - 40), (side * 135, y - 600, z - 54), 10, 6)
        if level == 0:
            tube(mesh, "copper_braid", [(side * 268, y + 40, z - 40), (side * 306, y - 10, z + 46), (side * 278, y - 90, z + 58), (side * 218, y - 150, z + 26)], 10, 6, 4)
    rod(mesh, PAINT, (-470, y + 420, foot + 32), (470, y + 420, foot + 32), 28, 10)
    chamfered_box(mesh, PAINT, (-260, 260), (y - 66, y + 66), (foot + 16, foot + 42), 6)
    # Air cylinder, eight-sided in its cover, and its porcelain.
    x, height = 590, DECK + 290
    spindle(mesh, "roof_works", (x, y - 1590, height), (x, y - 1060, height), [(0, 92), (16, 128), (500, 128), (530, 100)], 8)
    ribbed = [(0, 42), *(v for k in range(6) for v in ((14 + k * 42, 46), (26 + k * 42, 84), (38 + k * 42, 84), (50 + k * 42, 46))), (290, 40)]
    spindle(mesh, "insulator_glaze", (x, y - 1060, height), (x - 60, y - 775, height), ribbed if level == 0 else [(0, 60), (290, 60)], 14)
    rod(mesh, "bare_steel", (x - 60, y - 780, height), (200, y - 40, z - 50), 15, 8)
    for py in (y - 1480, y - 1160):
        mesh.prism("roof_works", "y", [(x - 110, DECK + 40), (x + 110, DECK + 40), (x + 60, height - 90), (x - 60, height - 90)], (py - 14, py + 14))
    if level == 0:
        tube(mesh, "hose_rubber", [(x, y - 1590, height), (x - 10, y - 1670, height - 20), (x - 60, y - 1700, height - 110), (x - 70, y - 1700, DECK + 40)], 14, 7, 4)
    # Rests of the head.
    for side in SIDES:
        rod(mesh, PAINT, (side * 380, y - 554, foot + 40), (side * 60, y - 500, foot + 32), 18, 8)
        chamfered_box(mesh, PAINT, sorted((side * 340, side * 420)), (y - 589, y - 519), (foot + 20, z + 84), 6)
    return mesh


def lower_arm(level):
    mesh = FacetMesh()
    y, z = elbow_offset()
    if level == 2:
        mesh.bar(PAINT, [(0, 0, 0), (0, y, z)], 100, 3)
        return mesh
    length = math.hypot(y, z)
    spindle(mesh, PAINT, (-230, 0, 0), (230, 0, 0), [(0, 48), (6, 58), (454, 58), (460, 48)], 16)
    spindle(mesh, PAINT, (0, 0, 0), (0, y, z), [(0, 72), (160, 66), (length - 170, 50), (length - 60, 60), (length, 60)], 14)
    for side in SIDES:
        mesh.prism(PAINT, "z", [(side * 206, 24), (side * 40, 300), (side * 22, 300), (side * 22, 24)], (-9, 9))
        spindle(mesh, "galvanised", (side * 150, y, z), (side * 182, y, z), [(0, 40), (16, 40), (18, 24), (32, 24)], 12)
        if level == 0:
            tube(mesh, "copper_braid", [(side * 66, y - 180, z - 34), (side * 104, y - 60, z - 70), (side * 132, y + 66, z - 24), (side * 118, y - 40, z + 50)], 9, 6, 4)
    # Rod that lifts the upper arm, over the lower one.
    near, far = (-150, -330, 110), (-90, y - 40, z + 130)
    rod(mesh, "bare_steel", near, far, 21, 10)
    chamfered_box(mesh, PAINT, (-176, 176), (y - 72, y + 74), (z - 64, z + 150), 12)
    mesh.prism(PAINT, "x", [(-380, 60), (-290, 60), (-60, 20), (-60, -30), (-380, 20)], (-172, -128))
    spindle(mesh, PAINT, (-178, y, z), (178, y, z), [(0, 46), (4, 54), (352, 54), (356, 46)], 16)
    return mesh


def upper_arm(level):
    """Two tubes that open towards the head, crossed by two others, with a hoop at mid-length and the rod of the head."""
    mesh = FacetMesh()
    y, z = head_offset()
    if level == 2:
        mesh.bar(PAINT, [(0, 0, 0), (0, y, z)], 66, 3)
        return mesh
    at = lambda x, share, lift=0: (x, y * share, z * share + lift)
    for side in SIDES:
        rod(mesh, PAINT, at(side * 112, 0), at(side * 330, 1), 19, 8)
        rod(mesh, PAINT, at(side * 60, 0.03, 30), at(side * 318, 0.94, 14), 12, 7)
        spindle(mesh, PAINT, at(side * 92, 0), at(side * 148, 0), [(0, 54), (56, 54)], 14)
        spindle(mesh, "galvanised", at(side * 312, 1), at(side * 412, 1), [(0, 31), (26, 31), (30, 22), (100, 22)], 12)
        rod(mesh, PAINT, at(side * 318, 0.93), at(side * -190, 0.42), 11, 7)
        if level == 0:
            tube(mesh, "copper_braid", [at(side * 330, 0.93, -22), at(side * 372, 0.98, -54), at(side * 396, 1.02, -30), at(side * 390, 1, 20)], 8, 6, 4)
    hoop = [at(-214, 0.46), at(-196, 0.46, 46), at(-90, 0.46, 88), at(90, 0.46, 88), at(196, 0.46, 46), at(214, 0.46)]
    tube(mesh, PAINT, hoop, 15, 8, 3)
    rod(mesh, PAINT, at(-400, 1), at(400, 1), 18, 10)
    rod(mesh, "bare_steel", at(0, 0.02, 60), at(0, 0.98, 36), 9, 6)
    return mesh


def head(level):
    """1,500 V: two strips on narrow pans, black horns that end low."""
    mesh = FacetMesh()
    top = HEAD_HEIGHT
    if level == 2:
        for y in (-190, 190):
            mesh.box(PAINT, (-640, 640), (y - 45, y + 45), (top - 36, top))
        return mesh
    for y in (-190, 190):
        strip = [(y - 42, top - 24), (y + 42, top - 24), (y + 38, top - 3), (y + 28, top), (y - 28, top), (y - 38, top - 3)]
        for a, b in ((-560, -190), (-186, 186), (190, 560)):
            mesh.prism("carbon", "x", strip, (a, b))
        mesh.prism(PAINT, "x", [(y - 46, top - 52), (y + 46, top - 52), (y + 50, top - 24), (y - 50, top - 24)], (-610, 610))
        horns(mesh, y, 600, top - 34, level, PAINT, 17)
        if level == 0 and not detail_shapes.is_lean:
            for x in (-480, -240, 0, 240, 480):
                bolt(mesh, "galvanised", (x, y, top - 52), (0, 0, -1), 20, 11, washer=False)
    for x in (-340, 340):
        tube(mesh, PAINT, [(x, -190, top - 54), (x, -120, 24), (x, 0, 0), (x, 120, 24), (x, 190, top - 54)], 13, 7, 4)
        spindle(mesh, PAINT, (x - 28, 0, 0), (x + 28, 0, 0), [(0, 34), (56, 34)], 12)
        for y in (-190, 190):
            rod(mesh, PAINT, (x + 150, y, top - 50), (x + 150, y, top - 116), 9, 6)
    for x in (-540, 540):
        rod(mesh, PAINT, (x, -190, top - 60), (x, 190, top - 60), 11, 7)
    return mesh
