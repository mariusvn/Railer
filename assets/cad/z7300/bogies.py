"""Bogies: welded frame with a deep middle, and on each axle a box between two coil springs that stand on its wings.

Read on side photos of the Z 9634 and Z 7365. The trailing bogie has the same frame here, a little lighter in its middle,
with brake discs in the place of the motors. Origin: on the rail under the pivot. The wheelset: in the middle of its axle.
"""

from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolt_circle, bolts, chamfered_box, coil_spring, rod, spindle, tube
from .dimensions import *

FRAME, CAST, SPRING, STEEL = "z2_bogie", "y25_cast", "y25_spring", "wheel_steel"
JOURNAL, AXLE = 1030, WHEELBASE / 2
SPRINGS = (-262, 262)
TREAD = [(681, 486), (681, 517), (689, 528), (702, 528), (712, 511), (724, 502), (750, 500), (802, 498.5), (815, 492)]
BODY = [(815, 440), (800, 432), (776, 418), (766, 340), (778, 190), (806, 122), (848, 116), (848, 0), (650, 0), (650, 116), (700, 122), (738, 190), (726, 340), (720, 418), (696, 432), (681, 440)]


def wheelset(level, has_discs=False):
    """The trailing one is smaller, with brake discs."""
    if has_discs:
        share = SMALL_RADIUS / WHEEL_RADIUS
        return driven(level, True).mapped(lambda point: (point[0], point[1] * share, point[2] * share))
    return driven(level, False)


def driven(level, has_discs):
    mesh, lean = FacetMesh(), detail_shapes.is_lean
    sides = 10 if level == 2 else 18 if level else 30 if lean else 80
    tread = [TREAD[k] for k in (0, 1, 3, 5, 7, 8)] if lean else TREAD
    body = [BODY[k] for k in (0, 2, 4, 6, 7, 8, 9, 11, 13, 15)] if lean else BODY
    for way in SIDES:
        profile = tread + body if level == 0 else [(681, 0), (681, 520), (702, 520), (720, 500), (815, 493), (815, 0)]
        wheel = FacetMesh()
        wheel.turned(STEEL, "x", (0, 0, 0), [(way * x, r) for x, r in profile], sides)
        for polygon in wheel.polygons[STEEL]:
            radius = min(math.hypot(y, z) for _, y, z in polygon)
            middle = sum(abs(x) for x, _, _ in polygon) / len(polygon)
            mesh.polygon("wheel_tread" if radius > 490 and 705 < middle < 812 else STEEL, polygon)
    if level < 2:
        spindle(mesh, STEEL, (-650, 0, 0), (650, 0, 0), [(0, 88), (1300, 88)], 10)
        if has_discs:
            for x in (-330, 330):
                spindle(mesh, "brake_block", (x - 60, 0, 0), (x + 60, 0, 0), [(0, 150), (10, 320), (110, 320), (120, 150)], 20 if level == 0 else 10)
    return mesh


def frame_plate(mesh, way, is_motor, level):
    """Side of the frame: a box section, arched over the axle boxes."""
    foot = 352 if is_motor else 470
    half = [(0, foot), (560, foot), (700, foot + 60), (730, 560), (800, 800), (1900, 812), (1930, 850), (1930, 930), (600, 930), (430, 860), (330, 760 if is_motor else 690), (0, 740 if is_motor else 670)]
    low = half[:7]
    top = half[len(low) :]
    outline = [(-y, z) for y, z in reversed(low) if y] + low + top + [(-y, z) for y, z in reversed(top) if y]
    mesh.prism(FRAME, "x", outline, across(way, 930, 1066))
    if level or detail_shapes.is_lean:
        return
    face = side_face(way, 1066)
    from shapely.geometry import LineString

    # Weld lines along the flanges.
    for points in ([(-690, foot + 40), (690, foot + 40)], [(-1880, 840), (-820, 830)], [(820, 830), (1880, 840)]):
        face.sheet(mesh, CAST, LineString(points).buffer(9, cap_style="flat"), depth=-5)


def axle_group(whole_mesh, way, axle, level, is_first, drop):
    """Box, its wings with a spring on each, and its round cover."""
    y, mesh, low = axle, FacetMesh(), 334
    wings = [(-395, 300), (-330, 268), (330, 268), (395, 300), (395, 330), (190, 352), (168, 620), (110, 668), (-110, 668), (-168, 620), (-190, 352), (-395, 330)]
    if level:
        wings = [(-395, 300), (395, 300), (150, 668), (-150, 668)]
    mesh.prism(CAST, "x", [(y + a, b) for a, b in wings], across(way, JOURNAL - 110, JOURNAL + 70))
    whole_mesh.add(mesh.moved(z=-drop))
    if level == 2:
        return
    # The springs reach the frame, whatever the height of the axle.
    mesh, low = whole_mesh, low - drop
    for shift in SPRINGS:
        centre = (way * JOURNAL, y + shift)
        if level or detail_shapes.is_lean:
            coil_spring(mesh, SPRING, centre, low, 790, 74, 17, 5.5, 5, 8) if level == 0 else spindle(mesh, SPRING, (*centre, low), (*centre, 800), [(0, 84), (800 - low, 84)], 7)
        else:
            coil_spring(mesh, SPRING, centre, low, 790, 74, 17, 5.5, 10, 28)
        if level == 0:
            spindle(mesh, CAST, (*centre, low - 8), (*centre, low + 10), [(0, 98), (18, 98)], finely(8, 20))
            spindle(mesh, FRAME, (*centre, 776), (*centre, 806), [(0, 98), (30, 98)], finely(8, 20))
    x, height = way * (JOURNAL + 70), WHEEL_RADIUS - drop
    cover = [(0, 146), (22, 142), (36, 120), (52, 108), (58, 40)] if not is_first else [(0, 146), (26, 140), (60, 128), (64, 86), (112, 82), (118, 40)]
    spindle(mesh, CAST, (x, y, height), (x + way * 130, y, height), cover if level == 0 else cover[::2], finely(14, 32) if level == 0 else 8)
    if level == 0:
        bolts(mesh, "galvanised", bolt_circle((x + way * 30, y, height), (way, 0, 0), 128, 6), (way, 0, 0), 22, 9, washer=False)
        # Link towards the middle of the bogie, and the lifting hook at the other end.
        inwards = -1 if axle > 0 else 1
        chamfered_box(mesh, CAST, across(way, JOURNAL - 40, JOURNAL + 50), sorted((y + inwards * 380, y + inwards * 520)), (292 - drop, 346 - drop), 6)
        chamfered_box(mesh, CAST, across(way, JOURNAL - 20, JOURNAL + 20), sorted((y - inwards * 400, y - inwards * 640)), (270 - drop, 330 - drop), 6)
        # Upright damper beside the outer spring.
        rod(mesh, CAST, (way * (JOURNAL + 30), y - inwards * 395, 350 - drop), (way * (JOURNAL + 30), y - inwards * 395, 620), 30, 7)
        rod(mesh, FRAME, (way * (JOURNAL + 30), y - inwards * 395, 620), (way * (JOURNAL + 30), y - inwards * 395, 815), 38, 7)


def middle(mesh, way, is_motor, level):
    """Secondary suspension on the frame, its dampers, and the cross beam."""
    x = way * 1000
    base = 740 if is_motor else 670
    if level:
        return
    coil_spring(mesh, SPRING, (x, 60), base, 1000, 165, 24, 3.2, *((5, 10) if detail_shapes.is_lean else (10, 30)))
    spindle(mesh, FRAME, (x, 60, 985), (x, 60, 1020), [(0, 205), (35, 205)], finely(10, 24))
    outer = way * 1150
    damper_y = -120
    spindle(mesh, CAST, (outer, damper_y, 400), (outer, damper_y, 960), [(0, 42), (250, 42), (254, 58), (540, 58), (560, 40)], finely(8, 18))
    chamfered_box(mesh, FRAME, across(way, 1060, 1180), (damper_y - 50, damper_y + 50), (372, 420), 5)
    # Lying damper against the hunting, on its bracket.
    spindle(mesh, CAST, (outer, 40, 560), (outer, 800, 600), [(0, 34), (40, 60), (330, 60), (336, 46), (700, 40), (760, 34)], finely(8, 18))
    chamfered_box(mesh, FRAME, across(way, 1060, 1185), (-10, 60), (500, 760), 6)
    chamfered_box(mesh, FRAME, across(way, 1060, 1185), (780, 850), (540, 670), 6)
    tube(mesh, "hose_rubber", [(way * 1090, 560, 900), (way * 1120, 640, 760), (way * 1110, 900, 720), (way * 1120, 1080, 560)], 13, 5, 4)
    if not detail_shapes.is_lean:
        bolts(mesh, "galvanised", [(way * 1066, y, z) for y in (-480, -360, 360, 480) for z in (560, 660)], (way, 0, 0), 30, 12)


def brakes(mesh, way, axle, level):
    """Shoes on the tread and their hangers."""
    angles = [math.radians(a) for a in (-22, 0, 22)]
    for towards in SIDES:
        arc_ = lambda radius, order: [(axle + towards * radius * math.cos(a), WHEEL_RADIUS - 20 + radius * math.sin(a)) for a in order]
        mesh.prism("brake_block", "x", arc_(WHEEL_RADIUS + 5, angles) + arc_(WHEEL_RADIUS + 58, angles[::-1]), across(way, 722, 806))
        y = axle + towards * 590
        mesh.prism(FRAME, "x", [(y - 24, 380), (y + 24, 380), (y + towards * 20 + 24, 880), (y + towards * 20 - 24, 880)], across(way, 744, 786))


def bogie(level, is_motor=True):
    mesh = FacetMesh()
    for way in SIDES:
        frame_plate(mesh, way, is_motor, level)
        for axle in (-AXLE, AXLE):
            axle_group(mesh, way, axle, level, axle < 0, 0 if is_motor else WHEEL_RADIUS - SMALL_RADIUS)
            if level == 0 and is_motor:
                brakes(mesh, way, axle, level)
        if level < 2:
            middle(mesh, way, is_motor, level)
    mesh.box(FRAME, (-935, 935), (-330, 330), (520, 860))
    if level == 2:
        return mesh
    spindle(mesh, CAST, (0, 0, 850), (0, 0, 960), [(0, 280), (110, 240)], 12)
    for end in SIDES:
        mesh.box(FRAME, (-935, 935), sorted((end * 1850, end * 1930)), (815, 925))
    if level:
        return mesh
    for end in SIDES:
        y = end * 640
        if is_motor:
            spindle(mesh, CAST, (-540, y, 560), (420, y, 560), [(0, 220), (30, 290), (920, 290), (960, 220)], 10)
            gear = [(end * 420, 470), (end * 640, 250), (end * 1300, 180), (end * 1600, 360), (end * 1600, 660), (end * 1300, 810), (end * 640, 840), (end * 420, 690)]
            mesh.prism(CAST, "x", gear, (480, 610))
        else:
            for x in (-330, 330):
                chamfered_box(mesh, CAST, (x - 130, x + 130), sorted((end * 860, end * 1060)), (420, 640), 8)
    # Sand pipes in front of the outer wheels.
    for way in SIDES:
        for end in SIDES if is_motor else ():
            tube(mesh, "hose_rubber", [(way * 900, end * 1900, 820), (way * 860, end * 1960, 500), (way * 760, end * 1880, 150)], 20, 5, 3)
    return mesh

