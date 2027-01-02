"""Single-motor bogie and its wheelsets. Local origin: pivot axis at rail level, the outer axle towards -y.

The BB 26000 took over the bogie of this family: same wheelbase, wheels, twin coil springs and rubber springs of the body at 605 mm
from the pivot. Its frame, motor and brakes are shared; the axle boxes and what hangs between the springs are measured here.
"""

import math

from ..bb26000 import bogies as family
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolt_circle, bolts, chamfered_box, coil_spring, spindle, tube
from .dimensions import SIDES, WHEEL_RADIUS

FRAME, DUST, CAST, PLATE, CASE = "bogie_frame", "bogie_dust", "dirty_steel", "bogie_plate", "underframe_grey_dirty"
HALF, COLUMN = family.HALF, family.COLUMN
TREAD = [(681, 637), (691, 653), (706, 643), (721, 626), (816, 621)]
WHEEL_BODY = [(816, 562), (784, 535), (768, 300), (800, 160), (842, 146), (842, 0), (660, 0), (660, 146), (727, 260), (706, 535), (681, 562)]


def wheelset(level):
    """Origin: centre of the axle. Brake discs are bolted on both sides of each wheel."""
    if level == 2 or not detail_shapes.is_lean:
        return family.wheelset(level)
    if level:
        mesh = FacetMesh()
        for side in SIDES:
            mesh.turned("wheel_steel", "x", (0, 0, 0), [(side * x, r) for x, r in ((690, 0), (690, 648), (720, 625), (816, 621), (816, 540), (780, 480), (800, 150), (1080, 92), (1080, 0))], 16)
        return mesh
    mesh, sides = FacetMesh(), 24
    for side in SIDES:
        whole = FacetMesh()
        whole.turned("wheel_steel", "x", (0, 0, 0), [(side * x, r) for x, r in TREAD + WHEEL_BODY], sides)
        for polygon in whole.polygons["wheel_steel"]:
            radius = min(math.hypot(y, z) for _, y, z in polygon)
            middle = sum(abs(x) for x, _, _ in polygon) / len(polygon)
            if radius > 1:
                mesh.polygon("wheel_tread" if radius > 618 and 700 < middle < 812 else "wheel_steel", polygon)
        mesh.turned("disc_steel", "x", (0, 0, 0), [(side * x, r) for x, r in [(768, 250), (798, 252), (798, 474), (768, 476)]], 18)
        spindle(mesh, "wheel_steel", (side * 842, 0, 0), (side * 1080, 0, 0), [(0, 98), (238, 90)], 12)
    spindle(mesh, "wheel_steel", (-660, 0, 0), (660, 0, 0), [(0, 108), (1320, 108)], 14)
    return mesh


def axle_box(mesh, side, axle, inwards, level):
    """Round housing between two coil springs, on a cast cradle that hangs below them."""
    z = WHEEL_RADIUS
    y = lambda reach: axle + inwards * reach
    cradle = [(-500, 440), (-200, 450), (200, 450), (500, 440), (500, 404), (240, 340), (110, 318), (-110, 318), (-240, 340), (-500, 404)]
    mesh.prism(DUST, "x", [(y(a), b) for a, b in cradle], across(side, 1080, 1265))
    housing = [(195 * math.cos(math.radians(a)), z + 195 * math.sin(math.radians(a))) for a in range(-30, 211, 30)] + [(-165, 450), (165, 450)]
    mesh.prism(CAST, "x", [(y(a), b) for a, b in housing], across(side, 1065, 1246))
    cover = [(0, 184), (20, 184), (22, 150), (36, 146), (38, 104), (56, 98), (58, 58), (80, 50)] if level == 0 else [(0, 184), (60, 90)]
    spindle(mesh, DUST, (side * 1244, axle, z), (side * 1322, axle, z), cover, 22)
    if level == 0:
        bolts(mesh, "galvanised", bolt_circle((side * 1264, axle, z), (side, 0, 0), 167, 8, 0.39), (side, 0, 0), 32, 18)
        bolts(mesh, "galvanised", bolt_circle((side * 1280, axle, z), (side, 0, 0), 125, 6), (side, 0, 0), 20, 10, washer=False)
    for reach in (-340, 340):
        seat = side * 1172, y(reach)
        if level == 0:
            coil_spring(mesh, "spring_steel", seat, 446, 812, 98, 17, 4.5, 3 if detail_shapes.is_lean else 7, 8 if detail_shapes.is_lean else 18)
            spindle(mesh, "deep_shadow", (*seat, 446), (*seat, 812), [(0, 62), (366, 62)], 6)
        else:
            spindle(mesh, "spring_steel", (*seat, 446), (*seat, 812), [(0, 104), (366, 104)], 8)
        spindle(mesh, FRAME, (*seat, 808), (*seat, 880), [(0, 116), (20, 116), (28, 84), (72, 84)], 14)
    chamfered_box(mesh, FRAME, across(side, 1120, 1262), sorted((y(-455), y(455))), (850, 886), 6)
    # Upright damper beside the far spring.
    far = y(-505)
    spindle(mesh, CASE, (side * 1215, far, 430), (side * 1215, far, 850), [(0, 28), (30, 42), (230, 42), (232, 50), (400, 50), (420, 26)], 10)
    if level == 0:
        cable = [(side * 1256, y(120), z + 110), (side * 1310, y(170), z + 70), (side * 1316, y(250), z - 90), (side * 1300, y(420), z - 20), (side * 1240, y(470), z + 300)]
        tube(mesh, "conduit", cable, 12, 6, 4)
        # Linkage that leads the box: a flat arm to the frame, towards the middle.
        mesh.prism(CAST, "x", [(y(190), 560), (y(480), 500), (y(480), 560), (y(190), 640)], across(side, 1100, 1130))


def middle(mesh, side, level):
    """Deep plate between both springs of the body, its case with a slanted foot, and the long horizontal damper above."""
    plate = [(-470, 240), (470, 240), (490, 470), (440, 690), (-440, 690), (-490, 470)]
    mesh.prism(PLATE, "x", plate, across(side, 1120, 1160))
    mesh.prism(CASE, "x", [(-205, 690), (205, 690), (205, 470), (60, 410), (-205, 470)], across(side, 1162, 1372))
    spindle(mesh, "damper_paint", (side * 1290, -400, 900), (side * 1290, 400, 900), [(0, 34), (40, 34), (44, 56), (430, 56), (434, 68), (700, 68), (704, 34), (800, 34)], 12)
    if level:
        return
    for end in (-400, 400):
        chamfered_box(mesh, FRAME, across(side, 1120, 1330), (end - 30, end + 30), (860, 950), 5)
    tube(mesh, "conduit", [(side * 1300, 80, 420), (side * 1310, 60, 340), (side * 1300, -120, 310), (side * 1180, -260, 330)], 12, 6, 3)
    if not detail_shapes.is_lean:
        chamfered_box(mesh, PLATE, across(side, 1159, 1166), (-420, -260), (276, 344), 3)
        for y in (-420, 420):
            bolts(mesh, "galvanised", [(side * 1160, y, z) for z in (290, 400, 600)], (side, 0, 0), 30, 14)


def rubber_spring(mesh, side, y, level):
    """Stack of rubber and steel plates that carries the body, on a bracket of the frame."""
    x0, x1, bottom, top = 1200, 1400, 482, 728
    layers = 1 if level else 5 if detail_shapes.is_lean else 11
    pitch = (top - bottom) / layers
    for k in range(layers):
        low = bottom + k * pitch
        mesh.box("rubber", across(side, x0 + 8, x1 - 8), (y - 104, y + 104), (low, low + pitch * (0.62 if not level else 1)))
        if not level:
            mesh.box(CASE, across(side, x0, x1), (y - 113, y + 113), (low + pitch * 0.62, low + pitch))
    mesh.prism(PLATE, "y", [(side * 1100, 452), (side * 1100, 300), (side * 1300, 380), (side * 1412, 452), (side * 1412, 482), (side * 1100, 482)], (y - 122, y + 122))
    chamfered_box(mesh, PLATE, across(side, 1085, 1175), (y - 140, y + 140), (236, 900), 8)


def bogie(level):
    if level == 2:
        return family.bogie(2)
    mesh = FacetMesh()
    for side in SIDES:
        family.side_beam(mesh, side, level)
        middle(mesh, side, level)
        for y in (-COLUMN, COLUMN):
            rubber_spring(mesh, side, y, level)
        for axle, inwards in ((-HALF, 1), (HALF, -1)):
            axle_box(mesh, side, axle, inwards, level)
            if level == 0:
                family.ends(mesh, side, axle, inwards, level)
    family.motor_and_gears(mesh, level)
    family.cross_members(mesh, level)
    # Dust covers the bolts and the labels too.
    for clean, dirty in (("galvanised", CAST), ("label_red", "damper_paint")):
        if clean in mesh.polygons:
            mesh.polygons.setdefault(dirty, []).extend(mesh.polygons.pop(clean))
    return mesh
