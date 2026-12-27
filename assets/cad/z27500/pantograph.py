"""Single-arm pantograph, modelled lowered. Angles are above the horizontal, in degrees.

The base is near the rear end of trailer R1 and the elbow points to the front of the train.
"""

import math

from ..shared.facets import FacetMesh
from .roof import insulator
from .train_dimensions import ROOF_DECK

HINGE = (6800, 3650)
LOWER_ARM, UPPER_ARM = 1600, 1950
HEAD_HEIGHT = 130
LOWERED = (3.0, 3.1)
HEAD_SETBACK = 350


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
    """Fixed frame on insulators, part of the car."""
    mesh = FacetMesh()
    y, z = HINGE
    for x in (-520, 520):
        for shift in (-650, 250):
            insulator(mesh, x, y + shift, z - 90)
        mesh.box("bogie_steel", (x - 40, x + 40), (y - 750, y + 330), (z - 90, z - 30))
    for shift in (-700, 0, 280):
        mesh.box("bogie_steel", (-520, 520), (y + shift - 30, y + shift + 30), (z - 85, z - 35))
    for side in (-1, 1):
        mesh.box("bogie_steel", sorted((side * 190, side * 230)), (y - 60, y + 60), (z - 40, z + 45))
    mesh.box("bogie_steel", (-120, 120), (y - 620, y - 250), (z - 60, z + 40))
    return mesh


def lower_arm(level):
    mesh = FacetMesh()
    y, z = elbow_offset()
    if level:
        mesh.bar("bogie_steel", [(0, 0, 0), (0, y, z)], 90, 7 - 2 * level)
        return mesh
    mesh.turned("bogie_steel", "x", (0, 0, 0), [(-190, 0), (-190, 45), (190, 45), (190, 0)], 10)
    mesh.bar("bogie_steel", [(0, 0, 0), (0, y, z)], 90, 8)
    mesh.bar("bogie_steel", [(90, 180, -35), (90, y + 60, z - 45)], 32, 6)
    mesh.turned("bogie_steel", "x", (0, y, z), [(-150, 0), (-150, 42), (150, 42), (150, 0)], 10)
    return mesh


def upper_arm(level):
    mesh = FacetMesh()
    y, z = head_offset()
    if level == 2:
        mesh.bar("bogie_steel", [(0, 0, 0), (0, y, z)], 60, 3)
        return mesh
    for side in (-1, 1):
        mesh.bar("bogie_steel", [(side * 110, 0, 0), (side * 60, y * 0.5, z * 0.5), (side * 330, y, z)], 42, 6 - 2 * level)
    if level:
        return mesh
    mesh.bar("bogie_steel", [(-85, y * 0.5, z * 0.5), (85, y * 0.5, z * 0.5)], 30, 6)
    mesh.bar("bogie_steel", [(-400, y, z), (400, y, z)], 40, 6)
    return mesh


def head(level):
    """Two carbon strips and their horns. Local origin: the pivot on the upper arm."""
    mesh = FacetMesh()
    if level:
        for y in (-190, 190):
            mesh.box("carbon", (-560, 560), (y - 28, y + 28), (HEAD_HEIGHT - 45, HEAD_HEIGHT))
            if level == 1:
                for side in (-1, 1):
                    mesh.bar("bare_steel", [(side * 540, y, HEAD_HEIGHT - 32), (side * 800, y, HEAD_HEIGHT - 190)], 28, 3)
        return mesh
    for y in (-190, 190):
        mesh.box("carbon", (-520, 520), (y - 28, y + 28), (HEAD_HEIGHT - 25, HEAD_HEIGHT))
        mesh.box("bare_steel", (-560, 560), (y - 22, y + 22), (HEAD_HEIGHT - 50, HEAD_HEIGHT - 25))
        for side in (-1, 1):
            mesh.bar("bare_steel", [(side * 540, y, HEAD_HEIGHT - 32), (side * 700, y, HEAD_HEIGHT - 60), (side * 800, y, HEAD_HEIGHT - 170), (side * 815, y, HEAD_HEIGHT - 230)], 28, 6)
    for x in (-340, 340):
        mesh.bar("bogie_steel", [(x, -190, HEAD_HEIGHT - 45), (x, 0, 0), (x, 190, HEAD_HEIGHT - 45)], 26, 6)
    return mesh


def highest_point_when_lowered():
    return HINGE[1] + arm_heights(*LOWERED)[1] + HEAD_HEIGHT


assert ROOF_DECK < HINGE[1]
