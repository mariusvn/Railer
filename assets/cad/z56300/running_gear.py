"""Bogies, wheels and pantographs. A bogie has its origin on the track under its pivot, a wheelset on its axis."""

import math

from ..bb26000 import pantographs
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import chamfered_box, coil_spring, rod, spindle, tube
from ..z27500.detail_shapes import damper as full_damper
from . import roof
from .dimensions import *

FRAME = "gear_grey"
WHEEL = [(682, 300), (682, 452), (692, 460), (704, 458), (716, 436), (726, 431), (812, 427), (818, 420), (818, 372), (778, 352), (770, 190), (812, 130), (812, 96), (690, 96), (690, 130), (722, 190), (728, 330), (688, 360)]
FAR_WHEEL = [(690, 0), (690, 430), (812, 427), (812, 0)]


def damper(mesh, start, end, radius, **finishes):
    if detail_shapes.is_coarse:
        rod(mesh, finishes["body"], start, end, radius, 6)
    else:
        full_damper(mesh, start, end, radius, **finishes)


def wheelset(level):
    mesh = FacetMesh()
    if level == 2:
        for side in SIDES:
            mesh.turned("gear_grey", "x", (0, 0, 0), [(side * x, r) for x, r in FAR_WHEEL], 8)
        return mesh
    profile = WHEEL if level == 0 else [WHEEL[k] for k in (1, 5, 7, 9, 11, 12, 13, 15)]
    sides = 26 if level == 0 else 12
    for side in SIDES:
        points = [(side * x, r) for x, r in profile]
        if level:
            mesh.turned("wheel_steel", "x", (0, 0, 0), points, sides)
            continue
        # The tread shines, the web is dusty.
        tread = points[4:8]
        mesh.turned("wheel_steel", "x", (0, 0, 0), points, sides)
        if not detail_shapes.is_lean:
            rings = [[(x, (r + 0.8) * math.cos(a), (r + 0.8) * math.sin(a)) for a in (math.tau * k / sides for k in range(sides))] for x, r in tread]
            for first, second in zip(rings, rings[1:]):
                for k in range(sides):
                    corners = [first[k], first[(k + 1) % sides], second[(k + 1) % sides], second[k]]
                    mesh.patch("wheel_tread", corners if side > 0 else corners[::-1])
        # Brake disc on the web.
        mesh.turned("disc_steel", "x", (0, 0, 0), [(side * 832, 180), (side * 832, 345), (side * 782, 345), (side * 782, 180)], 22)
    mesh.turned(FRAME, "x", (0, 0, 0), [(-960, 0), (-960, 78), (-690, 92), (-400, 82), (400, 82), (690, 92), (960, 78), (960, 0)], 12 if level == 0 else 6)
    return mesh


def beam(mesh, side, half_base, is_jacobs):
    """Side beam: high over the axle boxes, low between them."""
    top = [(0, 585), (half_base - 720, 590), (half_base - 520, 700), (half_base - 330, 800), (half_base + 330, 800), (half_base + 430, 740)]
    bottom = [(half_base + 430, 690), (half_base - 230, 690), (half_base - 430, 560), (half_base - 640, 420), (0, 415)]
    outline = [*top, *bottom]
    whole = [*outline, *[(-y, z) for y, z in reversed(outline) if y]]
    mesh.prism(FRAME, "x", whole, sorted((side * 985, side * 1085)))
    if not detail_shapes.is_lean:
        for y in (-half_base + 700, 0, half_base - 700):
            mesh.box("gear_dust", sorted((side * 1084, side * 1090)), (y - 90, y + 90), (440, 560), without=("left",) if side < 0 else ("right",))


def axle_box(mesh, side, y, level):
    box = chamfered_box
    if level == 1:
        mesh.box("cast_iron", sorted((side * 940, side * 1160)), (y - 135, y + 135), (WHEEL_RADIUS - 130, WHEEL_RADIUS + 140))
        mesh.box("cast_iron", sorted((side * 965, side * 1105)), (y - 400, y + 400), (WHEEL_RADIUS - 110, WHEEL_RADIUS - 50))
        for shift in (-290, 290):
            mesh.box("gear_spring", sorted((side * 970, side * 1100)), (y + shift - 65, y + shift + 65), (WHEEL_RADIUS - 50, 695), without=("top", "bottom"))
        return
    box(mesh, "cast_iron", sorted((side * 940, side * 1125)), (y - 135, y + 135), (WHEEL_RADIUS - 130, WHEEL_RADIUS + 140), 14)
    spindle(mesh, "gear_dust", (side * 1120, y, WHEEL_RADIUS), (side * 1170, y, WHEEL_RADIUS), [(0, 112), (34, 108), (46, 84), (50, 0)], 14)
    box(mesh, "cast_iron", sorted((side * 965, side * 1105)), (y - 400, y + 400), (WHEEL_RADIUS - 110, WHEEL_RADIUS - 50), 10)
    for shift in (-290, 290):
        coil_spring(mesh, "gear_spring", (side * 1035, y + shift), WHEEL_RADIUS - 50, 695, 72, 15, 4.5)
        spindle(mesh, "gear_spring", (side * 1035, y + shift, WHEEL_RADIUS - 50), (side * 1035, y + shift, 695), [(0, 44), (265, 44)], 8)
    if not detail_shapes.is_lean:
        for a in range(6):
            angle = math.tau * a / 6
            spindle(mesh, "galvanised", (side * 1160, y + 88 * math.cos(angle), WHEEL_RADIUS + 88 * math.sin(angle)), (side * 1180, y + 88 * math.cos(angle), WHEEL_RADIUS + 88 * math.sin(angle)), [(0, 12), (16, 12), (16.5, 0)], 6)


def far_bogie(half_base, is_jacobs):
    mesh = FacetMesh()
    for side in SIDES:
        mesh.box("gear_grey", sorted((side * 940, side * 1120)), (-half_base - 420, half_base + 420), (360, 790))
    mesh.box("roof_shadow", (-940, 940), (-half_base + 300, half_base - 300), (350, 860), without=("left", "right"))
    return mesh


def common(level, half_base, is_jacobs):
    mesh = FacetMesh()
    for side in SIDES:
        beam(mesh, side, half_base, is_jacobs)
        for y in (-half_base, half_base):
            axle_box(mesh, side, y, level)
            # Caliper of the disc brake.
            inwards = -math.copysign(1, y)
            chamfered_box(mesh, "gear_dust", sorted((side * 760, side * 930)), sorted((y + inwards * 320, y + inwards * 560)), (360, 560), 10)
            chamfered_box(mesh, FRAME, sorted((side * 700, side * 985)), sorted((y + inwards * 540, y + inwards * 640)), (430, 640), 10)
        # Track brake, hanging over the rail.
        chamfered_box(mesh, "cast_iron", sorted((side * 690, side * 810)), (-560, 560), (70, 190), 12)
        mesh.box("gear_dust", sorted((side * 700, side * 800)), (-470, 470), (190, 230))
        for y in (-400, 400):
            rod(mesh, "gear_dust", (side * 750, y, 220), (side * 750, y, 470), 34, 8)
        chamfered_box(mesh, FRAME, sorted((side * 700, side * 990)), (-470, 470), (450, 540), 10)
        if level == 0:
            tube(mesh, "gear_hose", [(side * 1095, -half_base + 330, 720), (side * 1120, -half_base + 560, 600), (side * 1110, -200, 520), (side * 1120, 300, 640)], 15, 6, 3)
            tube(mesh, "gear_hose", [(side * 1000, half_base - 300, 810), (side * 1090, half_base - 520, 760), (side * 1100, half_base - 700, 560), (side * 900, half_base - 760, 420)], 13, 6, 3)
    for y in (-420, 420):
        mesh.box(FRAME, (-985, 985), (y - 110, y + 110), (480, 640), without=("left", "right"))
    return mesh


def end_bogie(level):
    """Motor bogie below a cab. Its front is towards -Y."""
    half_base = END_WHEELBASE / 2
    if level == 2:
        return far_bogie(half_base, False)
    mesh = common(level, half_base, False)
    for y in (-half_base, half_base):
        inwards = -math.copysign(1, y)
        rod(mesh, "gear_dust", (-420, y + inwards * 430, 500), (420, y + inwards * 430, 500), 235, 12 if level == 0 else 7)
        chamfered_box(mesh, FRAME, (430, 640), sorted((y - inwards * 150, y + inwards * 560)), (290, 640), 12)
    for side in SIDES:
        # Air spring, then the long damper that holds the body, clear on the photos.
        spindle(mesh, "rubber", (side * 900, 0, 640), (side * 900, 0, 950), [(0, 250), (60, 250), (80, 285), (190, 285), (210, 240), (310, 240)], 18)
        damper(mesh, (side * 1290, 1330, 800), (side * 1240, -40, 610), 62, body="gear_damper", stem="bare_steel", eye="cast_iron")
        chamfered_box(mesh, FRAME, sorted((side * 1080, side * 1230)), (-120, 40), (560, 680), 10)
        # Box of the flange greasing and of the sand, with its pipe.
        chamfered_box(mesh, "gear_damper", sorted((side * 1120, side * 1330)), (-820, -520), (560, 900), 14)
        rod(mesh, "gear_hose", (side * 1180, -700, 560), (side * 800, -half_base - 360, 130), 22, 6)
        # Spring and damper under the cab.
        coil_spring(mesh, "gear_spring", (side * 1010, -half_base - 20), 830, 1000, 105, 20, 2.5) if level == 0 else None
        rod(mesh, "gear_damper", (side * 1190, -half_base + 330, 420), (side * 1190, -half_base + 330, 880), 40, 8)
    chamfered_box(mesh, FRAME, (-850, 850), (-half_base - 500, -half_base - 430), (560, 640), 10)
    for side in SIDES:
        mesh.prism(FRAME, "x", [(-half_base - 510, 640), (-half_base - 460, 110), (-half_base - 520, 90), (-half_base - 580, 130), (-half_base - 570, 640)], sorted((side * 715, side * 795)))
    return mesh


def jacobs_bogie(level):
    """Bogie shared by two bodies."""
    half_base = JACOBS_WHEELBASE / 2
    if level == 2:
        return far_bogie(half_base, True)
    mesh = common(level, half_base, True)
    for side in SIDES:
        for direction in (-1, 1):
            spindle(mesh, "rubber", (side * 800, direction * 420, 640), (side * 800, direction * 420, 945), [(0, 200), (60, 200), (80, 235), (180, 235), (200, 190), (305, 190)], 16)
            damper(mesh, (side * 1290, direction * 1250, 830), (side * 1180, direction * 120, 560), 46, body="gear_damper", stem="bare_steel", eye="cast_iron")
            chamfered_box(mesh, FRAME, sorted((side * 1180, side * 1330)), sorted((direction * 1200, direction * 1480)), (790, 940), 10)
            rod(mesh, "gear_damper", (side * 1180, direction * (half_base - 520), 400), (side * 1210, direction * (half_base - 480), 860), 36, 8)
        chamfered_box(mesh, FRAME, sorted((side * 1085, side * 1190)), (-170, 170), (500, 620), 10)
    chamfered_box(mesh, FRAME, (-320, 320), (-310, 310), (600, 900), 16)
    return mesh


# Height of the foot of the lower arm.
HINGE_Z = 3960


def raised_angles(strip_height):
    """Angles that bring the strips straight up to a height."""
    lower_arm, upper_arm = pantographs.LOWER_ARM, pantographs.UPPER_ARM
    setback = -(pantographs.elbow_offset()[0] + pantographs.head_offset()[0])
    rise = strip_height - pantographs.HEAD_HEIGHT - HINGE_Z
    span = math.hypot(setback, rise)
    direction = math.atan2(rise, -setback)
    lower = direction - math.acos((lower_arm**2 + span**2 - upper_arm**2) / (2 * lower_arm * span))
    upper = math.asin((rise - lower_arm * math.sin(lower)) / upper_arm)
    return math.degrees(lower), math.degrees(upper)


def pantograph_base(level):
    """Frame on four insulators, its origin under the hinge, at the height of the rails."""
    mesh = FacetMesh()
    paint, foot = pantographs.PAINT, HINGE_Z - 110
    if level == 2:
        mesh.box(paint, (-450, 450), (-500, 500), (roof.DECK + 250, foot))
        return mesh
    if level == 1:
        for x in (-430, 430):
            mesh.box(paint, (x - 40, x + 40), (-560, 560), (foot, foot + 60))
        for y in (-480, 480):
            mesh.box(paint, (-430, 430), (y - 35, y + 35), (roof.DECK, foot + 56))
        mesh.box(paint, (-430, 430), (-70, 70), (foot, foot + 50))
        return mesh
    for x in (-430, 430):
        for y in (-480, 480):
            roof.insulator(mesh, level, x, y, roof.DECK, foot, 78)
        chamfered_box(mesh, paint, (x - 40, x + 40), (-560, 560), (foot, foot + 60), 6)
    for y in (-480, 480):
        chamfered_box(mesh, paint, (-430, 430), (y - 35, y + 35), (foot, foot + 56), 6)
    chamfered_box(mesh, paint, (-430, 430), (-70, 70), (foot, foot + 50), 6)
    for side in SIDES:
        mesh.prism(paint, "x", [(-110, foot + 40), (110, foot + 40), (56, HINGE_Z + 60), (-56, HINGE_Z + 60)], sorted((side * 236, side * 264)))
        rod(mesh, "spring_steel", (side * 130, 40, HINGE_Z - 40), (side * 130, 470, HINGE_Z - 46), 38, 10)
    spindle(mesh, "gutter_aluminium", (0, -470, HINGE_Z - 34), (0, -60, HINGE_Z - 34), [(0, 62), (18, 62), (22, 52), (320, 52), (326, 62), (350, 62), (352, 18), (410, 18)], 12)
    if level == 0:
        tube(mesh, "gear_hose", [(-250, 470, foot), (-320, 700, foot - 120), (-320, 900, roof.DECK + 40), (-300, 1200, roof.DECK + 20)], 24, 6, 3)
    for side in SIDES:
        rod(mesh, paint, (side * 365, 560, foot + 30), (side * 365, 620, HINGE_Z + 30), 18, 6)
    return mesh


def head(level):
    if level == 1:
        mesh = FacetMesh()
        for y in (-230, 230):
            mesh.box("collector_copper", (-540, 540), (y - 72, y + 72), (pantographs.HEAD_HEIGHT - 60, pantographs.HEAD_HEIGHT))
            for side in SIDES:
                mesh.bar("horn_aluminium", [(side * 540, y, pantographs.HEAD_HEIGHT - 30), (side * 760, y, pantographs.HEAD_HEIGHT - 80), (side * 850, y, pantographs.HEAD_HEIGHT - 230)], 40, 4)
        for x in (-345, 345):
            mesh.box(pantographs.PAINT, (x - 20, x + 20), (-230, 230), (0, 60))
        return mesh
    return pantographs.wide_head(level)


lower_arm, upper_arm = pantographs.lower_arm, pantographs.upper_arm


def pantograph_parts():
    """(node, place from the node that carries it, build)."""
    return (
        ("pantograph_lower_arm", (0, 0, HINGE_Z), lower_arm),
        ("pantograph_upper_arm", (0, *pantographs.elbow_offset()), upper_arm),
        ("pantograph_head", (0, *pantographs.head_offset()), head),
    )
