"""Y 169 bogie, from the drawing of Brissonneau et Lotz: double side beams that carry the frame on eight coil springs.

The origin is on the rail under the pivot, the wheelset in the middle of its axle.
"""

from shapely.geometry import Polygon

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, coil_spring, rod, spindle, tube
from .dimensions import *
from .surfaces import *

FRAME, CAST, SPRING, STEEL = "shunter_bogie", "shunter_box", "y25_spring", "wheel_steel"
JOURNAL = 1002
AXLE = WHEELBASE / 2
# Left half of the side beam, towards the end: (distance from the pivot, height).
BEAM_TOP = [(0, 475), (800, 475), (850, 505), (872, 600), (890, 730), (945, 835), (1050, 905), (1230, 938), (1400, 938), (1650, 930)]
BEAM_LOW = [(1650, 228), (1545, 222), (1078, 222), (0, 222)]
AXLE_HOLE = [(1095, 222), (1095, 420), (1060, 560), (1075, 700), (1135, 770), (1190, 800), (1190, 880), (1410, 880), (1410, 800), (1465, 770), (1525, 700), (1540, 560), (1505, 420), (1505, 222)]
SPRINGS = (547.5, 742.5)
TREAD = [(681, 512), (681, 541), (689, 553), (702, 553), (712, 536), (724, 527), (750, 525), (802, 523.5), (815, 517)]
WHEEL_BODY = [(815, 462), (800, 455), (776, 440), (768, 360), (780, 190), (806, 130), (850, 122), (850, 0), (640, 0), (640, 122), (700, 130), (738, 190), (728, 360), (720, 440), (696, 455), (681, 462)]


def whole(half):
    """Out of the points from the middle to one end, those from end to end."""
    return [(-y, z) for y, z in reversed(half) if y] + half


def wheelset(level):
    mesh = FacetMesh()
    sides = 10 if level == 2 else 18 if level else 32 if detail_shapes.is_lean else 80
    tread = TREAD if not detail_shapes.is_lean else [TREAD[k] for k in (0, 1, 3, 5, 7, 8)]
    body = WHEEL_BODY if not detail_shapes.is_lean else [WHEEL_BODY[k] for k in (0, 2, 4, 6, 7, 8, 9, 11, 13, 15)]
    for side in SIDES:
        profile = tread + body if level == 0 else [(681, 0), (681, 545), (702, 545), (720, 525), (815, 518), (815, 0)]
        wheel = FacetMesh()
        wheel.turned(STEEL, "x", (0, 0, 0), [(side * x, r) for x, r in profile], sides)
        for polygon in wheel.polygons[STEEL]:
            radius = min(math.hypot(y, z) for _, y, z in polygon)
            middle = sum(abs(x) for x, _, _ in polygon) / len(polygon)
            mesh.polygon("wheel_tread" if radius > 515 and 705 < middle < 812 else STEEL, polygon)
    if level < 2:
        spindle(mesh, STEEL, (-650, 0, 0), (650, 0, 0), [(0, 95), (1300, 95)], 12)
        # Gear case on one end of the axle, hung on the motor: it does not turn on the real one, and hides in the shadow.
    return mesh


def side_plates(mesh, side, level):
    """Both plates of the side beam, with the opening of the axle boxes."""
    outline = whole(BEAM_TOP) + [*BEAM_LOW, *((-y, z) for y, z in BEAM_LOW[-2::-1])]
    if level:
        half = [(0, 475), (850, 505), (945, 835), (1230, 938), (1650, 930), (1650, 228), (0, 222)]
        outline = whole(half[:5]) + [*half[5:], (-1650, 228)]
    plate = Polygon(outline).buffer(0)
    rough = [AXLE_HOLE[k] for k in (0, 2, 4, 9, 11, 13)]
    holes = [Polygon([(way * y, z) for y, z in (rough if level else AXLE_HOLE)]).buffer(0).buffer(0.5) for way in SIDES] if level < 2 else []
    for hole in holes:
        plate = plate.difference(hole)
    for centre in (JOURNAL + 62, JOURNAL - 62):
        x = side * centre
        face, back = side_face(side, abs(centre) + 14), Face(lambda y, z, depth=0, x=x: (x - side * (14 - depth), y, z), side > 0)
        face.plate(mesh, FRAME, plate, 28, 28)
        back.sheet(mesh, FRAME, plate)
        if level:
            break
    if level:
        for way in SIDES:
            mesh.box(CAST, across(side, JOURNAL - 150, JOURNAL + 130), (way * AXLE - 180, way * AXLE + 180), (330, 700))
            for y in SPRINGS if level == 1 else ():
                spindle(mesh, SPRING, (side * JOURNAL, way * y, 475), (side * JOURNAL, way * y, 775), [(0, 92), (300, 92)], 12)
        return
    # Cross pieces between both plates, and the tie under each axle box.
    low, high = across(side, JOURNAL - 62, JOURNAL + 62)
    mesh.box(FRAME, (low, high), (-780, 780), (440, 468))
    for way in SIDES:
        y = way * AXLE
        mesh.box(FRAME, across(side, JOURNAL - 84, JOURNAL + 96), (y - 290, y + 290), (186, 224))
        for shift in (-245, 245):
            chamfered_box(mesh, FRAME, across(side, JOURNAL + 76, JOURNAL + 112), (y + shift - 42, y + shift + 42), (224, 284), 6)


def axle_box(mesh, side, way):
    """Housing with its hinged lid, and the speed sensor or earth cable on some."""
    y, z = way * AXLE, WHEEL_RADIUS
    body = [(-178, 330), (178, 330), (196, 420), (196, 640), (150, 700), (-150, 700), (-196, 640), (-196, 420)]
    mesh.prism(CAST, "x", [(y + a, b) for a, b in body], across(side, JOURNAL - 130, JOURNAL + 130))
    lid = [(-140, 345), (140, 345), (172, 380), (172, 615), (128, 672), (-128, 672), (-172, 615), (-172, 380)]
    x = JOURNAL + 130
    side_face(side, x).plate(mesh, CAST, [(y + a, b) for a, b in lid], 26)
    # Hinge over the lid.
    chamfered_box(mesh, CAST, across(side, x - 20, x + 34), (y - 74, y + 74), (668, 752), 6)
    chamfered_box(mesh, CAST, across(side, JOURNAL - 90, JOURNAL + 90), (y - 88, y + 88), (700, 868), 6)
    rod(mesh, "dirty_steel", (side * (x + 22), y - 92, 700), (side * (x + 22), y + 92, 700), 15, 8)
    spindle(mesh, "dirty_steel", (side * (x + 24), y, 372), (side * (x + 44), y, 372), [(0, 17), (20, 15)], 8)
    for shift in (-204, 204):
        for b in (400, 590):
            chamfered_box(mesh, CAST, across(side, JOURNAL + 84, JOURNAL + 120), (y + shift - 14, y + shift + 14), (b - 16, b + 16), 3)
    # Hook that lifts the axle with the beam.
    tube(mesh, FRAME, [(side * (JOURNAL + 92), y + way * 262, 470), (side * (JOURNAL + 104), y + way * 276, 440), (side * (JOURNAL + 104), y + way * 276, 330), (side * (JOURNAL + 92), y + way * 262, 300)], 20, 7, 2)


def frame_side(mesh, side, level):
    """Frame between the side beams: its deep plate in the middle, and the caps of the springs."""
    inner, outer = JOURNAL - 74, JOURNAL + 78
    top = [(-975, 920), (-975, 772), (975, 772), (975, 920)]
    mesh.prism(FRAME, "x", top, across(side, inner + 10, outer + 24))
    mesh.box(FRAME, across(side, inner + 20, outer + 2), (-430, 430), (475, 775))
    mesh.box(FRAME, across(side, inner, outer + 40), (-980, 980), (918, 938))
    if level:
        return
    face = side_face(side, outer + 24)
    for way in SIDES:
        for y in (440, 645, 860):
            mesh.prism(FRAME, "z", [(side * (outer + 24), way * y - 6), (side * (outer + 66), way * y - 6), (side * (outer + 66), way * y + 6), (side * (outer + 24), way * y + 6)], (778, 905))
        mesh.box(FRAME, across(side, outer + 20, outer + 74), sorted((way * 425, way * 985)), (762, 780))
    for way in SIDES:
        for y in SPRINGS:
            centre = (side * JOURNAL, way * y)
            sides, steps = (5, 9) if detail_shapes.is_lean else (10, 28)
            coil_spring(mesh, SPRING, centre, 478, 764, 78, 17, 5.2, sides, steps)
            chamfered_box(mesh, CAST, (centre[0] - 88, centre[0] + 88), (centre[1] - 66, centre[1] + 66), (466, 490), 4)
            chamfered_box(mesh, CAST, across(side, JOURNAL + 76, JOURNAL + 116), (centre[1] - 60, centre[1] + 60), (436, 486), 5)
    bolts(mesh, FRAME, [(side * (outer + 2), y, z) for y in (-370, -270, 270, 370) for z in (570, 680)], (side, 0, 0), 34, 14, washer=False)
    # Stops that keep the body from swinging, and the friction blocks under it.
    for way in SIDES:
        mesh.prism(FRAME, "x", [(way * 300, 938), (way * 470, 938), (way * 300, 1040)], across(side, JOURNAL - 20, JOURNAL + 10))
    chamfered_box(mesh, FRAME, across(side, 850, 1090), (-190, 190), (938, 1004), 6)
    if not detail_shapes.is_lean:
        for y in (-140, -50, 50, 140):
            rod(mesh, FRAME, (side * (JOURNAL + 92), y, 800), (side * (JOURNAL + 92), y, 1010), 12, 8)
    del face


def motors(mesh, level):
    """Two traction motors hung on the axles by their nose, and the cross beam between them."""
    mesh.box(FRAME, (-930, 930), (-300, 300), (420, 905))
    for way in SIDES:
        y = way * 820
        if level:
            mesh.box(CAST, (-560, 560), (y - 330, y + 330), (230, 840))
            continue
        spindle(mesh, CAST, (-560, y, 545), (480, y, 545), [(0, 250), (30, 300), (1000, 300), (1040, 250)], 12)
        mesh.box(CAST, (-430, 330), (y - 290, y + 290), (270, 830))
        # Gear case.
        gear = [(way * 560, 430), (way * 700, 250), (way * 1300, 130), (way * 1620, 260), (way * 1680, 560), (way * 1500, 860), (way * 1250, 920), (way * 700, 810), (way * 560, 660)]
        mesh.prism("dirty_steel", "x", gear, (495, 625))


def brakes(mesh, side, way, level):
    """Shoes on both sides of a wheel, their hangers, and the cylinder beside the cross beam."""
    axle = way * AXLE
    for towards in SIDES:
        angles = [math.radians(a) for a in ((-24, 0, 24) if detail_shapes.is_lean else (-24, -12, 0, 12, 24))]
        arc_ = lambda radius, order: [(axle + towards * radius * math.cos(a), WHEEL_RADIUS - 30 + radius * math.sin(a)) for a in order]
        mesh.prism("brake_block", "x", arc_(WHEEL_RADIUS + 5, angles) + arc_(WHEEL_RADIUS + 58, angles[::-1]), across(side, 722, 806))
        y = axle + towards * 600
        if towards == way:
            mesh.prism(FRAME, "x", [(y - 25, 330), (y + 25, 330), (y + towards * 30 + 22, 900), (y + towards * 30 - 22, 900)], across(side, 742, 786))
            if side > 0:
                # Beam between both shoes, and its rod towards the middle.
                rod(mesh, FRAME, (-800, y, 400), (800, y, 400), 34, 10)
                rod(mesh, FRAME, (-180, y, 400), (-180, way * 900, 300), 18, 7)


def end_brackets(mesh, side, way):
    """Arm in front of the wheel with the sand pipe and the rail guard."""
    x = JOURNAL - 14
    arm = [(1650, 640), (1980, 560), (1980, 330), (1900, 300), (1650, 240)]
    mesh.prism(FRAME, "x", [(way * y, z) for y, z in arm], across(side, x, x + 24))
    mesh.box(FRAME, across(side, 720, x + 60), sorted((way * 1860, way * 1972)), (180, 320))
    mesh.box("hose_rubber", across(side, 700, 800), sorted((way * 1890, way * 1925)), (70, 190))
    tube(mesh, "hose_rubber", [(side * (x + 40), way * 1700, 960), (side * (x + 48), way * 2070, 830), (side * (x + 44), way * 2110, 560), (side * (x + 20), way * 1990, 360), (side * 790, way * 1880, 250), (side * 770, way * 1800, 130)], 19, 7, 5)
    if not detail_shapes.is_lean:
        for y, z in ((1860, 430), (1740, 380)):
            bolts(mesh, "dirty_steel", [(side * (x + 24), way * y, z)], (side, 0, 0), 40, 18)


def bogie(level):
    mesh = FacetMesh()
    for side in SIDES:
        side_plates(mesh, side, level)
        if level < 2:
            frame_side(mesh, side, level)
        for way in SIDES if level == 0 else ():
            axle_box(mesh, side, way)
            brakes(mesh, side, way, level)
            end_brackets(mesh, side, way)
    motors(mesh, level)
    if level == 0:
        spindle(mesh, CAST, (0, 0, 900), (0, 0, 1040), [(0, 330), (60, 330), (64, 260), (140, 250)], 18)
        # Rubber ducts that bring air to the motors.
        for way in SIDES:
            spindle(mesh, "hose_rubber", (way * 200, way * 300, 700), (way * 200, way * 520, 700), [(0, 110), (50, 128), (110, 112), (170, 128), (220, 110)], 12)
    return mesh
