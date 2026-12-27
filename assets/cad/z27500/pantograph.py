"""Single-arm pantograph, modelled lowered. Angles are above the horizontal, in degrees.

The base is near the rear end of trailer R1 and the elbow points to the front of the train.
"""

import math

from ..shared.facets import FacetMesh
from .detail_shapes import bolt, chamfered_box, rod, shifted, spindle, tube
from .roof_equipment import insulator
from .train_dimensions import ROOF_DECK

HINGE = (6800, 3650)
LOWER_ARM, UPPER_ARM = 1600, 1950
HEAD_HEIGHT = 130
LOWERED = (3.0, 3.1)
HEAD_SETBACK = 350
PAINT = "pantograph_paint"
SIDES = (-1, 1)


def arm_heights(lower_angle, upper_angle):
    """Height of the elbow and of the head pivot above the hinge."""
    elbow = LOWER_ARM * math.sin(math.radians(lower_angle))
    return elbow, elbow + UPPER_ARM * math.sin(math.radians(upper_angle))


def raised_angles(wire_height):
    """Arm angles that bring the contact strips to the wire, straight above their lowered place."""
    rise = wire_height - HEAD_HEIGHT - HINGE[1]
    span = math.hypot(HEAD_SETBACK, rise)
    # Triangle hinge - elbow - head pivot. The head is behind the hinge, the elbow in front of it.
    direction = math.atan2(rise, -HEAD_SETBACK)
    at_hinge = math.acos((LOWER_ARM**2 + span**2 - UPPER_ARM**2) / (2 * LOWER_ARM * span))
    lower = direction - at_hinge
    upper = math.asin((rise - LOWER_ARM * math.sin(lower)) / UPPER_ARM)
    return math.degrees(lower), math.degrees(upper)


def elbow_offset():
    lower = math.radians(LOWERED[0])
    return -LOWER_ARM * math.cos(lower), LOWER_ARM * math.sin(lower)


def head_offset():
    upper = math.radians(LOWERED[1])
    return UPPER_ARM * math.cos(upper), UPPER_ARM * math.sin(upper)


def base():
    """Fixed frame on insulators, with its drive springs and air cylinder. Part of the car."""
    mesh = FacetMesh()
    y, z = HINGE
    for x in (-520, 520):
        for shift in (-650, 250):
            insulator(mesh, x, y + shift, z - 90)
            chamfered_box(mesh, PAINT, (x - 62, x + 62), (y + shift - 62, y + shift + 62), (z - 90, z - 76), 4)
            bolt(mesh, "galvanised", (x, y + shift, z - 28), (0, 0, 1), 32, 18)
        chamfered_box(mesh, PAINT, (x - 40, x + 40), (y - 750, y + 330), (z - 80, z - 28), 7)
    for shift in (-700, -300, 280):
        chamfered_box(mesh, PAINT, (-520, 520), (y + shift - 30, y + shift + 30), (z - 82, z - 34), 7)
    for side in SIDES:
        cheek = [(y - 90, z - 80), (y + 90, z - 80), (y + 46, z + 44), (y - 46, z + 44)]
        mesh.prism(PAINT, "x", cheek, sorted((side * 200, side * 224)))
        spindle(mesh, "galvanised", (side * 224, y, z), (side * 262, y, z), [(0, 40), (12, 40), (16, 28), (38, 28)], 14)
        # Raising springs on their rods.
        spindle(mesh, "spring_steel", (side * 130, y - 660, z - 20), (side * 130, y - 120, z - 6), [(8 * k, 34 if k % 2 else 25) for k in range(66)], 10)
        rod(mesh, "bare_steel", (side * 130, y - 690, z - 21), (side * 130, y - 40, z - 4), 10, 8)
        chamfered_box(mesh, PAINT, sorted((side * 90, side * 170)), (y - 716, y - 664), (z - 60, z + 22), 6)
        # Flexible leads from the frame to the arms.
        tube(mesh, "copper_braid", [(side * 236, y + 60, z - 30), (side * 262, y + 20, z + 40), (side * 240, y - 60, z + 58), (side * 196, y - 120, z + 24)], 9, 7, 4)
    chamfered_box(mesh, PAINT, (-224, 224), (y - 60, y + 60), (z - 82, z - 58), 5)
    spindle(mesh, "gutter_aluminium", (0, y - 660, z - 6), (0, y - 260, z - 6), [(0, 58), (18, 58), (22, 48), (330, 48), (334, 58), (356, 58), (358, 16), (400, 16)], 18)
    tube(mesh, "rubber", [(0, y - 660, z - 6), (60, y - 760, z - 60), (-120, y - 780, z - 150), (-300, y - 500, ROOF_DECK + 60)], 12, 7, 4)
    return mesh


def lower_arm(level):
    mesh = FacetMesh()
    y, z = elbow_offset()
    if level:
        mesh.bar(PAINT, [(0, 0, 0), (0, y, z)], 90, 7 - 2 * level)
        return mesh
    length = math.hypot(y, z)
    spindle(mesh, PAINT, (-196, 0, 0), (196, 0, 0), [(0, 44), (6, 52), (386, 52), (392, 44)], 18)
    spindle(mesh, PAINT, (0, 0, 0), (0, y, z), [(0, 70), (110, 62), (260, 48), (length - 180, 42), (length - 60, 50), (length, 50)], 16)
    for side in SIDES:
        gusset = [(side * 180, -24), (side * 34, -300), (side * 20, -300), (side * 20, -24)]
        mesh.prism(PAINT, "z", gusset, (-8, 8))
        chamfered_box(mesh, PAINT, sorted((side * 116, side * 140)), (-54, 54), (-62, 30), 5)
        spindle(mesh, "galvanised", (side * 150, y, z), (side * 178, y, z), [(0, 34), (14, 34), (16, 20), (28, 20)], 12)
        tube(mesh, "copper_braid", [(side * 60, y + 170, z - 30), (side * 96, y + 60, z - 62), (side * 120, y - 60, z - 20), (side * 104, y + 40, z + 46)], 8, 7, 4)
    # Rod below the arm that turns the upper one.
    ends = ((92, 70, -46), (92, y + 60, z - 46))
    rod(mesh, "bare_steel", *ends, 14, 10)
    for point, inwards in zip(ends, (-1, 1)):
        spindle(mesh, PAINT, shifted(point, (1, 0, 0), -20), shifted(point, (1, 0, 0), 20), [(0, 27), (40, 27)], 14)
        spindle(mesh, "brass", shifted(point, (0, inwards, 0), 34), shifted(point, (0, inwards, 0), 94), [(0, 19), (60, 19)], 6)
    spindle(mesh, PAINT, (-150, y, z), (150, y, z), [(0, 40), (4, 46), (296, 46), (300, 40)], 18)
    return mesh


def upper_arm(level):
    mesh = FacetMesh()
    y, z = head_offset()
    if level == 2:
        mesh.bar(PAINT, [(0, 0, 0), (0, y, z)], 60, 3)
        return mesh
    if level:
        for side in SIDES:
            mesh.bar(PAINT, [(side * 110, 0, 0), (side * 60, y * 0.5, z * 0.5), (side * 330, y, z)], 42, 4)
        return mesh

    def at(x, share, lift=0):
        return x, y * share, z * share + lift

    for side in SIDES:
        tube(mesh, PAINT, [at(side * 112, 0), at(side * 98, 0.16), at(side * 92, 0.42), at(side * 190, 0.72), at(side * 330, 1)], 22, 12, 4)
        spindle(mesh, PAINT, at(side * 84, 0), at(side * 138, 0), [(0, 48), (54, 48)], 16)
        spindle(mesh, "galvanised", at(side * 318, 1), at(side * 412, 1), [(0, 30), (24, 30), (28, 22), (94, 22)], 14)
        tube(mesh, "copper_braid", [at(side * 330, 0.93, -20), at(side * 372, 0.98, -54), at(side * 398, 1.02, -30), at(side * 392, 1, 20)], 7, 6, 4)
    for share, half in ((0.2, 94), (0.42, 92), (0.72, 190)):
        rod(mesh, PAINT, at(-half, share), at(half, share), 14, 10)
    rod(mesh, PAINT, at(-92, 0.42), at(94, 0.2), 9, 8)
    rod(mesh, PAINT, at(-188, 0.72), at(92, 0.42), 9, 8)
    rod(mesh, PAINT, at(-400, 1), at(400, 1), 17, 12)
    # Thin rod that keeps the head level.
    rod(mesh, "bare_steel", at(0, 0.02, 46), at(0, 0.98, 30), 8, 8)
    return mesh


def head(level):
    """Two carbon strips on their springs, and their horns. Local origin: the pivot on the upper arm."""
    mesh = FacetMesh()
    if level:
        for y in (-190, 190):
            mesh.box("carbon", (-560, 560), (y - 28, y + 28), (HEAD_HEIGHT - 45, HEAD_HEIGHT))
            if level == 1:
                for side in SIDES:
                    mesh.bar("bare_steel", [(side * 540, y, HEAD_HEIGHT - 32), (side * 800, y, HEAD_HEIGHT - 190)], 28, 3)
        return mesh
    for y in (-190, 190):
        strip = [(y - 30, HEAD_HEIGHT - 26), (y + 30, HEAD_HEIGHT - 26), (y + 27, HEAD_HEIGHT - 5), (y + 20, HEAD_HEIGHT), (y - 20, HEAD_HEIGHT), (y - 27, HEAD_HEIGHT - 5)]
        for first, last in ((-520, -174), (-172, 172), (174, 520)):
            mesh.prism("carbon", "x", strip, (first, last))
        carrier = [(y - 24, HEAD_HEIGHT - 52), (y + 24, HEAD_HEIGHT - 52), (y + 32, HEAD_HEIGHT - 26), (y - 32, HEAD_HEIGHT - 26)]
        mesh.prism("gutter_aluminium", "x", carrier, (-560, 560))
        for x in (-460, -230, 0, 230, 460):
            bolt(mesh, "galvanised", (x, y, HEAD_HEIGHT - 52), (0, 0, -1), 17, 10, washer=False)
        for side in SIDES:
            top = HEAD_HEIGHT - 32
            horn = [(side * 548, y, top), (side * 640, y, top - 6), (side * 730, y, top - 44), (side * 788, y, top - 116), (side * 815, y, top - 206)]
            tube(mesh, "gutter_aluminium", horn, 14, 9, 4)
    for x in (-340, 340):
        tube(mesh, PAINT, [(x, -190, HEAD_HEIGHT - 74), (x, -120, 18), (x, 0, 0), (x, 120, 18), (x, 190, HEAD_HEIGHT - 74)], 12, 9, 4)
        spindle(mesh, PAINT, (x - 26, 0, 0), (x + 26, 0, 0), [(0, 31), (52, 31)], 16)
        for y in (-190, 190):
            spindle(mesh, "spring_steel", (x, y, HEAD_HEIGHT - 76), (x, y, HEAD_HEIGHT - 50), [(0, 20), (5, 26), (10, 20), (15, 26), (20, 20), (26, 24)], 12)
            tube(mesh, "copper_braid", [(x + 24, y, HEAD_HEIGHT - 56), (x + 52, y * 0.7, 20), (x + 40, y * 0.25, -12), (x + 20, 0, -20)], 6, 6, 4)
    for y in (-150, 150):
        rod(mesh, "gutter_aluminium", (-340, y, 34), (340, y, 34), 9, 8)
    return mesh


def highest_point_when_lowered():
    return HINGE[1] + arm_heights(*LOWERED)[1] + HEAD_HEIGHT


assert ROOF_DECK < HINGE[1]
