"""Three-axle bogie with a single motor, and its wheelset. The front, towards the nose of cab 1, is towards -Y.

The bogie has its origin on the rail under its pivot, the wheelset in the middle of its axle. Read on the longitudinal
section of the maker: `ahead` is a distance from the pivot towards the nose.
"""

import shapely
from shapely.geometry import Polygon

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolt_circle, bolts, chamfered_box, coil_spring, damper, loft, rod, spindle, tube
from .dimensions import *
from ..bb63500.surfaces import *

FRAME, CAST, SPRING, STEEL, DARK = "gear_slate", "gear_slate", "gear_slate_dark", "wheel_steel", "gear_slate_dark"
BEAM = (1078, 1318)
BEAM_LOW, BEAM_HIGH = 862, 1090
REAR_END, FRONT_END = -2300, 2505
SPRING_X = 1196
BOX_X = 1100
TREAD = [(681, 560), (681, 586), (689, 598), (702, 598), (712, 581), (724, 572), (750, 570), (802, 568.5), (815, 562)]
WHEEL_BODY = [(815, 508), (800, 500), (778, 486), (768, 400), (776, 230), (806, 150), (850, 138), (850, 0), (640, 0), (640, 138), (700, 150), (736, 230), (728, 400), (718, 486), (696, 500), (681, 508)]


def wheelset(level):
    mesh = FacetMesh()
    sides = 12 if level == 2 else 16 if level else 24 if detail_shapes.is_lean else 84
    tread, body = TREAD, WHEEL_BODY
    if detail_shapes.is_lean:
        tread, body = [TREAD[k] for k in (0, 1, 3, 5, 7, 8)], [WHEEL_BODY[k] for k in (0, 2, 4, 6, 9, 13, 15)]
    for side in SIDES:
        profile = tread + body if level == 0 else [(681, 0), (681, 590), (702, 590), (720, 570), (815, 563), (815, 0)]
        wheel = FacetMesh()
        wheel.turned(STEEL, "x", (0, 0, 0), [(side * x, r) for x, r in profile], sides)
        for polygon in wheel.polygons[STEEL]:
            radius = min(math.hypot(y, z) for _, y, z in polygon)
            middle = sum(abs(x) for x, _, _ in polygon) / len(polygon)
            mesh.polygon("wheel_tread" if radius > 560 and 705 < middle < 812 else STEEL, polygon)
        if level == 0:
            # Ring of the drive, held by its two arms, behind the wheel.
            spindle(mesh, DARK, (side * 470, 0, 0), (side * 590, 0, 0), [(0, 300), (14, 330), (106, 330), (120, 300)] if not detail_shapes.is_lean else [(0, 325), (120, 325)], 16)
            for turn in (0.5, 3.64):
                y, z = 265 * math.cos(turn), 265 * math.sin(turn)
                spindle(mesh, DARK, (side * 450, y, z), (side * 660, y, z), [(0, 78), (210, 78)], 9)
    if level < 2:
        spindle(mesh, STEEL, (-650, 0, 0), (650, 0, 0), [(0, 105), (1300, 105)], 10)
    return mesh


def prism(mesh, paint, outline, x_range):
    """Side view as (ahead, z), extruded across."""
    mesh.prism(paint, "x", [(-a, z) for a, z in outline], x_range)


def side_beam(mesh, side, level):
    """Hollow beam, round at its front end, and its top stops."""
    x0, x1 = BEAM
    bend = [(FRONT_END - 190, 0), (FRONT_END - 60, 40), (FRONT_END - 8, 110), (FRONT_END, 190)] if level == 0 else [(FRONT_END - 150, 0), (FRONT_END, 150)]
    plan = [(REAR_END, x1), *[(a, x1 - inset) for a, inset in bend], (FRONT_END, x0), (REAR_END, x0)]
    if detail_shapes.is_lean or level:
        mesh.prism(FRAME, "z", [(side * x, -a) for a, x in plan], (BEAM_LOW, BEAM_HIGH))
    else:
        rings = []
        for z, inset in ((BEAM_LOW, 24), (BEAM_LOW + 8, 8), (BEAM_LOW + 26, 0), (BEAM_HIGH - 26, 0), (BEAM_HIGH - 8, 8), (BEAM_HIGH, 24)):
            shape = Polygon([(side * x, -a) for a, x in plan]).buffer(-inset, join_style="mitre")
            rings.append([(x, y, z) for x, y in shapely.geometry.polygon.orient(shape).exterior.coords[:-1]])
        loft(mesh, FRAME, rings)
        # Welds of both halves of the front end.
        for z in (BEAM_LOW + 70, BEAM_HIGH - 70):
            tube(mesh, FRAME, [(side * (x1 - 1), -FRONT_END + 560, z), (side * (x1 - 1), -FRONT_END + 200, z)], 6, 6, 1)
    if level:
        return
    face = side_face(side, x1)
    for a in (-1480, 2030, 1560):
        face.plate(mesh, FRAME, line(-a - 48, -a + 48, 920, 1030), 14)
    for a in (-880, 650):
        face.box(mesh, FRAME, (-a - 150, -a + 150), (BEAM_HIGH - 50, BEAM_HIGH + 2), 30)


def axle_box(mesh, side, axle, level):
    """Housing between its two springs, one above its front arm, the other on its low rear arm."""
    z = WHEEL_RADIUS
    wide = across(side, BOX_X, BOX_X + 120)
    if level:
        prism(mesh, CAST, [(axle - 420, 220), (axle + 60, 220), (axle + 200, 420), (axle + 180, 700), (axle - 180, 700), (axle - 190, 330), (axle - 420, 330)], wide)
        for ahead_, low, high in ((-290, 330, 670), (290, 440, 800)):
            spindle(mesh, SPRING, (side * SPRING_X, -axle - ahead_, low), (side * SPRING_X, -axle - ahead_, high), [(0, 92), (high - low, 92)], 8)
        return
    round_ = [(axle + 205 * math.cos(math.radians(t)), z + 205 * math.sin(math.radians(t))) for t in range(0, 181, 36 if detail_shapes.is_lean else 15)]
    prism(mesh, CAST, [(axle + 205, 430), *round_, (axle - 205, 440), (axle - 205, 320), (axle - 30, 210), (axle + 110, 300)], across(side, BOX_X - 60, BOX_X + 110))
    # Low arm below the rear spring, with its two holes, and its link towards the frame.
    low = [(axle + 90, 300), (axle - 120, 322), (axle - 430, 322), (axle - 520, 352), (axle - 528, 292), (axle - 450, 226), (axle - 300, 196), (axle - 20, 196), (axle + 60, 236)]
    prism(mesh, CAST, low, across(side, SPRING_X - 90, SPRING_X + 96))
    # Arm that carries the front spring, and its link.
    prism(mesh, CAST, [(axle + 190, 440), (axle + 560, 440), (axle + 600, 400), (axle + 560, 340), (axle + 430, 330), (axle + 250, 372), (axle + 90, 330)], across(side, SPRING_X - 80, SPRING_X + 70))
    x = side * (BOX_X + 110)
    cover = [(0, 172), (18, 172), (22, 150), (40, 148), (44, 84), (112, 78), (118, 60)]
    spindle(mesh, CAST, (x, -axle, z), (x + side * 118, -axle, z), cover if not detail_shapes.is_lean else [(0, 172), (30, 160), (40, 82), (116, 74)], 24)
    bolts(mesh, DARK, bolt_circle((x + side * 22, -axle, z), (side, 0, 0), 128, 8, 0.2), (side, 0, 0), 30, 14)
    bolts(mesh, DARK, bolt_circle((x, -axle, z), (side, 0, 0), 190, 6), (side, 0, 0), 34, 18)
    chamfered_box(mesh, CAST, across(side, BOX_X + 60, BOX_X + 140), (-axle - 60, -axle + 46), (690, 800), 8)
    if not detail_shapes.is_lean:
        for a in (-250, -390):
            spindle(mesh, SPRING, (side * (SPRING_X + 95), -axle - a, 262), (side * (SPRING_X + 98), -axle - a, 262), [(0, 26), (3, 26)], 14)
        bolts(mesh, DARK, [(side * (SPRING_X + 70), -axle - a, 384) for a in (430, 540)], (side, 0, 0), 46, 22)
    sides, steps = (4, 7) if detail_shapes.is_lean else (9, 26)
    for ahead_, low, high in ((-300, 322, 660), (295, 440, 796)):
        seat = (side * SPRING_X, -axle - ahead_)
        coil_spring(mesh, FRAME, seat, low + 8, high - 4, 82, 18, 5, sides, steps)
        for foot, height in ((low, 20), (high - 12, 20)):
            spindle(mesh, CAST, (*seat, foot), (*seat, foot + height), [(0, 104), (height, 104)], 9)
        spindle(mesh, SPRING, (*seat, low + 10), (*seat, high - 6), [(0, 52), (high - low - 16, 52)], 7)
    # Hanger over the rear spring, and the pot over the front one.
    chamfered_box(mesh, CAST, across(side, SPRING_X - 40, SPRING_X + 40), (-axle + 250, -axle + 350), (670, 760), 8)
    mesh.box(CAST, across(side, SPRING_X - 110, SPRING_X + 80), (-axle - 400, -axle - 190), (806, BEAM_LOW))
    prism(mesh, CAST, [(axle - 360, BEAM_LOW), (axle - 220, BEAM_LOW), (axle - 250, 742), (axle - 350, 742)], across(side, SPRING_X - 60, SPRING_X + 20))


def leg(mesh, side, axle, level):
    """Bracket welded under the beam, whose foot holds the links of the axle box, and the plate of the brake unit beside it."""
    x0, x1 = 1120, 1300
    outline = [(axle + 395, BEAM_LOW), (axle + 660, BEAM_LOW), (axle + 590, 440), (axle + 450, 440), (axle + 420, 700)]
    prism(mesh, FRAME, outline, across(side, x0, x1 - 20))
    mesh.box(FRAME, across(side, x0, x1 + 14), (-axle - 610, -axle - 400), (322, 446))
    if level:
        return
    if not detail_shapes.is_lean:
        for a in (430, 520, 590):
            bolts(mesh, DARK, [(side * (x1 + 14), -axle - a, 350)], (side, 0, 0), 40, 16)
        prism(mesh, FRAME, [(axle + 650, BEAM_LOW), (axle + 668, BEAM_LOW), (axle + 600, 446), (axle + 582, 446)], across(side, x0, x1 + 4))
    # Plate behind it, with its flange at the foot: it carries the brake unit.
    first, last = axle + 690, axle + 900
    mesh.box(FRAME, across(side, 900, 1210), (-last, -first), (330, BEAM_LOW), without=("top",))
    mesh.box(FRAME, across(side, 880, 1260), (-last - 20, -axle - 560), (308, 328))


def brake(mesh, side, axle, towards, level):
    """Brake unit with its shoe, on one side of a wheel."""
    y = -axle - towards * 690
    spindle(mesh, CAST, (side * 900, y, 690), (side * 1010, y, 690), [(0, 92), (90, 92), (110, 76)], 10)
    angles = [math.radians(a) for a in ((-22, 0, 22) if detail_shapes.is_lean else (-22, -11, 0, 11, 22))]
    shoe = lambda radius, order: [(-axle - towards * radius * math.cos(a), WHEEL_RADIUS + radius * math.sin(a)) for a in order]
    mesh.prism("brake_block", "x", shoe(WHEEL_RADIUS + 5, angles) + shoe(WHEEL_RADIUS + 56, angles[::-1]), across(side, 722, 806))
    mesh.box(CAST, across(side, 735, 905), sorted((-axle - towards * 622, -axle - towards * 790)), (480, 640))


def damper_bar(mesh, side, high, low, x, radius=44):
    """Hydraulic damper between two places (ahead, z)."""
    start, end = (side * x, -low[0], low[1]), (side * x, -high[0], high[1])
    length = math.dist(start, end)
    if not detail_shapes.is_lean:
        whole = FacetMesh()
        damper(whole, start, end, radius, FRAME, FRAME, DARK)
        whole.polygons.pop("label_red")
        mesh.add(whole)
        return
    for y, z in (start[1:], end[1:]):
        spindle(mesh, DARK, (side * x - 34, y, z), (side * x + 34, y, z), [(0, 30), (68, 30)], 9)
    spindle(mesh, FRAME, start, end, [(26, radius * 0.6), (40, radius), (length * 0.52, radius), (length * 0.53, radius * 1.15), (length - 40, radius * 1.15), (length - 26, radius * 0.5)], 11)


def middle(mesh, level):
    """Cross beams, gear case under the motor, and what hangs between the wheels."""
    for a0, a1 in ((FRONT_END - 300, FRONT_END - 60), (REAR_END + 40, REAR_END + 280), (560, 860), (-860, -560)):
        mesh.box(FRAME, (-BEAM[0], BEAM[0]), (-a1, -a0), (BEAM_LOW, BEAM_HIGH - 4), without=("left", "right"))
    case = [(-2050, 420), (-1850, 205), (1850, 205), (2050, 420), (2050, 800), (1700, 1010), (-1700, 1010), (-2050, 800)]
    prism(mesh, CAST, case, (-170, 290))
    if level:
        return
    for a in (-AXLE_SPACING, 0, AXLE_SPACING):
        mesh.box(CAST, (-200, 320), (-a - 260, -a + 260), (170, 214))
        spindle(mesh, CAST, (-330, -a, WHEEL_RADIUS), (440, -a, WHEEL_RADIUS), [(0, 210), (770, 210)], 14)
    # Hinge of the traction bar on both end beams.
    for a, way in ((FRONT_END - 60, 1), (REAR_END + 40, -1)):
        mesh.prism(CAST, "y", [(-150, 1130), (90, 1130), (150, 1050), (150, 950), (60, 870), (-120, 870), (-210, 950), (-210, 1050)], sorted((-a, -a - way * 34)))
        if not detail_shapes.is_lean:
            bolts(mesh, DARK, [(x, -a - way * 34, z) for x, z in ((-150, 970), (90, 970), (-110, 905), (50, 905))], (0, -way, 0), 48, 22)
        mesh.box(CAST, (-330, 330), sorted((-a, -a + way * 190)), (700, BEAM_LOW))


def ends(mesh, side, way, level):
    """Rail guard, sand pipe and the brake unit at one end of the bogie."""
    end = FRONT_END if way > 0 else REAR_END
    first = end - way * 70
    mesh.box(FRAME, across(side, 870, 1130), sorted((-first, -first + way * 150)), (330, BEAM_LOW), without=("top",))
    spindle(mesh, CAST, (side * 965, -first, 720), (side * 965, -first - way * 90, 720), [(0, 96), (70, 96), (90, 80)], 12)
    spindle(mesh, CAST, (side * 965, -first, 500), (side * 965, -first - way * 56, 500), [(0, 60), (30, 56), (34, 26), (56, 22)], 8)
    guard = [(first + way * 10, 330), (first + way * 26, 330), (first + way * 26, 60), (first + way * 10, 60)]
    prism(mesh, FRAME, guard, across(side, 790, 1010))
    sand = first - way * 30
    tube(mesh, DARK, [(side * 1180, -sand, 860), (side * 1200, -sand - way * 110, 640), (side * 1130, -sand - way * 90, 360), (side * 900, -sand + way * 40, 210), (side * 770, -sand + way * 130, 120)], 16, 6, 3)
    spindle(mesh, DARK, (side * 790, -sand + way * 110, 135), (side * 755, -sand + way * 175, 85), [(0, 30), (70, 24)], 7)


def bogie(level):
    mesh = FacetMesh()
    for side in SIDES:
        side_beam(mesh, side, level)
        for axle in (-AXLE_SPACING, 0, AXLE_SPACING):
            if level < 2:
                axle_box(mesh, side, axle, level)
                leg(mesh, side, axle, level)
            else:
                mesh.box(CAST, across(side, 1100, 1260), (-axle - 560, -axle + 420), (230, BEAM_LOW), without=("top",))
            if level == 0:
                for towards in SIDES:
                    brake(mesh, side, axle, towards, level)
        if level == 0:
            for way in SIDES:
                ends(mesh, side, way, level)
            for axle in (-AXLE_SPACING, AXLE_SPACING):
                damper_bar(mesh, side, (axle - 600, 840), (axle - 500, 318), 1250)
            # Damper of the yaw, from the bogie to a bracket of the body.
            damper_bar(mesh, side, (-240, 985), (420, 985), 1390, 62)
            mesh.box(CAST, across(side, 1316, 1440), (190, 300), (900, 1070))
            # Pipe of the brake along the beam.
            tube(mesh, FRAME, [(side * 1330, 700, 1100), (side * 1336, 700, 900), (side * 1330, 690, 830), (side * 1180, 640, 800)], 11, 6, 3)
    middle(mesh, level)
    return mesh


def wheelset_middle(level):
    """The third wheelset, where it stands in the bogie. The engine turns two of them only: this one is drawn with the bogie."""
    return wheelset(level).moved(z=WHEEL_RADIUS)
