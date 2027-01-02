"""Y 32 bogie, read on a photo from the side where its wheelbase is painted: 2.56 m for 665 pixels.

The origin is on the rail under the pivot, the wheelset in the middle of its axle. Made for the front.
"""

from ..freight_wagons import running_gear
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolt_circle, bolts, chamfered_box, coil_spring, damper, rod, spindle, tube
from .dimensions import *

FRAME, CAST, STEEL = "coach_bogie", "coach_cast", "wheel_steel"
AXLE, BEAM = WHEELBASE / 2, 1000
# Half of a side beam: (distance from the pivot, height).
TOP = [(0, 600), (370, 600), (690, 895), (960, 912), (1290, 900)]
LOW = [(1290, 745), (960, 742), (800, 690), (590, 450), (440, 335), (0, 335)]
LEAN_LOW = [(1290, 745), (880, 735), (440, 335), (0, 335)]
ARM = 785
DISC = 470


def whole(half):
    return [(-y, z) for y, z in reversed(half) if y] + half


def wheelset(level):
    mesh = running_gear.wheelset(level)
    if level == 2:
        return mesh
    sides = 12 if level else 20 if detail_shapes.is_lean else 64
    for side in SIDES:
        profile = [(-55, 90), (-55, 305), (-18, 305), (-14, 292), (14, 292), (18, 305), (55, 305), (55, 90)] if level == 0 else [(-55, 90), (-55, 305), (55, 305), (55, 90)]
        mesh.turned("disc_dull", "x", (0, 0, 0), [(side * DISC + a, r) for a, r in profile], sides)
        if level == 0:
            spindle(mesh, STEEL, (side * DISC - 80, 0, 0), (side * DISC + 80, 0, 0), [(0, 125), (160, 125)], 14)
    return mesh


def side_beam(mesh, side, level):
    low = LOW if not detail_shapes.is_lean and not level else LEAN_LOW
    outline = whole(TOP) + [(y, z) for y, z in low] + [(-y, z) for y, z in low[-2::-1]]
    if level == 2:
        half = [(0, 900), (1290, 900), (1290, 740), (440, 335), (0, 335)]
        outline = whole(half[:2]) + half[2:] + [(-y, z) for y, z in half[3:1:-1]]
    mesh.prism(FRAME, "x", outline, across(side, BEAM - 75, BEAM + 75))
    if level or detail_shapes.is_lean:
        return
    # Edges of the plates, and the covers pressed in them.
    face = side * (BEAM + 75)
    for a, b in zip(whole(TOP), whole(TOP)[1:]):
        rod(mesh, FRAME, (face, *a), (face, *b), 5, 6)
    for way in SIDES:
        for y, z, r in ((620, 640, 82), (905, 825, 52)):
            spindle(mesh, FRAME, (face, way * y, z), (face + side * 6, way * y, z), [(0, r), (6, r - 4)], 24)


def secondary(mesh, side, level):
    """Spring under the body, between a cup on the beam and a plate."""
    x = side * BEAM
    sides = 6 if level == 2 else 10 if level else 18
    spindle(mesh, FRAME, (x, 0, 340), (x, 0, 530), [(0, 190), (190, 235)], sides)
    cup = [(0, 292), (20, 318), (140, 322), (146, 300)] if level == 0 else [(0, 318), (140, 318)]
    spindle(mesh, CAST, (x, 0, 520), (x, 0, 670), cup, sides)
    if level == 2:
        return
    folds = 1 if level else 4 if detail_shapes.is_lean else 7
    height = 275 / folds
    profile = [(k * height + a * height, r) for k in range(folds) for a, r in ((0, 248), (0.3, 276), (0.7, 276))] + [(275, 248)] if level == 0 else [(0, 268), (275, 268)]
    spindle(mesh, "spring_rubber", (x, 0, 664), (x, 0, 939), profile, sides)
    spindle(mesh, FRAME, (x, 0, 938), (x, 0, 1017), [(0, 300), (40, 312), (79, 312)], sides)


def axle(mesh, side, way, level):
    """Swinging arm, axle box, and the spring above it."""
    y, z, x = way * AXLE, WHEEL_RADIUS, side * 1130
    if level == 2:
        mesh.box(CAST, across(side, 930, 1120), (y - 160, y + 160), (300, 745))
        return
    sides = 8 if level else 16
    spindle(mesh, CAST, (side * 925, y, z), (x, y, z), [(0, 165), (205, 165)], sides)
    spindle(mesh, CAST, (x - side * 2, y, z), (x + side * 44, y, z), [(0, 142), (30, 138), (46, 118)] if level == 0 else [(0, 140), (46, 125)], sides)
    arm = [(ARM - 90, 395), (ARM - 90, 525), (ARM + 60, 560), (AXLE - 120, 590), (AXLE - 120, 350), (ARM + 40, 380)]
    mesh.prism(CAST, "x", [(way * a, b) for a, b in arm], across(side, BEAM - 60, BEAM + 82))
    mesh.box(CAST, across(side, 920, 1075), (y - 125, y + 125), (580, 640))
    if level:
        return
    spindle(mesh, CAST, (side * 920, way * ARM, 455), (side * 1104, way * ARM, 455), [(0, 112), (184, 112)], sides)
    spindle(mesh, "spring_rubber", (x - side * 28, way * ARM, 455), (x + side * 2, way * ARM, 455), [(0, 74), (30, 70)], 12)
    if detail_shapes.is_lean:
        spindle(mesh, "spring_rubber", (side * BEAM, y, 636), (side * BEAM, y, 748), [(0, 104), (112, 104)], 12)
    else:
        coil_spring(mesh, "y25_spring", (side * BEAM, y), 632, 752, 92, 15, 3, 10, 28)
        spindle(mesh, "plate_black", (side * BEAM, y, 634), (side * BEAM, y, 750), [(0, 76), (116, 76)], 20)
    bolts(mesh, "galvanised", bolt_circle((x + side * 36, y, z), (side, 0, 0), 104, 6), (side, 0, 0), 26, 14)
    bolts(mesh, "galvanised", bolt_circle((x - side * 26, way * ARM, 455), (side, 0, 0), 92, 4, 0.6), (side, 0, 0), 26, 14)
    # Speed sensor and earth cables.
    tube(mesh, "hose_rubber", [(x + side * 30, y - way * 60, z + 90), (x + side * 40, y - way * 190, z + 70), (x + side * 30, y - way * 300, z + 150), (side * (BEAM + 84), y - way * 330, 720)], 11, 6, 4)
    # Lifting lug below the beam.
    lug = [(way * 455, 345), (way * 640, 345), (way * 640, 205), (way * 540, 205)]
    mesh.prism(FRAME, "x", lug, across(side, BEAM + 20, BEAM + 44))


def middle(mesh, level):
    mesh.box(FRAME, (-930, 930), (-230, 230), (350, 590))
    for way in SIDES:
        y = way * 590
        if level == 2:
            continue
        mesh.box(FRAME, (-925, 925), (y - 60, y + 60), (420, 560))
        if level:
            continue
        for side in SIDES:
            # Calliper over each disc, its cylinder and its hangers.
            x = side * DISC
            mesh.box(CAST, (x - 130, x + 130), (way * 640 - 50, way * 640 + 50), (540, 680))
            for lean_ in SIDES:
                mesh.prism(CAST, "z", [(x + lean_ * 62, way * 690), (x + lean_ * 92, way * 690), (x + lean_ * 92, way * 1120), (x + lean_ * 62, way * 1120)], (430, 500))
                mesh.box("brake_block", tuple(sorted((x + lean_ * 57, x + lean_ * 84))), (way * 1120 - 90, way * 1120 + 90), (340, 580))
    if level == 0:
        spindle(mesh, CAST, (0, 0, 580), (0, 0, 900), [(0, 170), (320, 120)], 12)


def bogie(level):
    mesh = FacetMesh()
    for side in SIDES:
        side_beam(mesh, side, level)
        secondary(mesh, side, level)
        for way in SIDES:
            axle(mesh, side, way, level)
        if level == 0:
            x = side * 1235
            part = FacetMesh()
            damper(part, (x, -330, 385), (x, -425, 960), 40, CAST, "handle_steel", CAST)
            part.polygons.pop("label_red")
            mesh.add(part)
            mesh.box(FRAME, across(side, BEAM + 70, 1235), (-360, -300), (360, 410))
            mesh.box(FRAME, across(side, BEAM, 1235), (-470, -380), (935, 1000))
    if level == 0:
        rod(mesh, FRAME, (-1010, 330, 400), (1010, 330, 400), 30, 8)
    middle(mesh, level)
    return mesh
