"""Motor bogie, Jacobs bogie and wheelset. Local origin: pivot axis at rail level.

`inwards` points from an axle to the middle of the bogie, and `reach` is a distance along it.
"""

import math
from functools import lru_cache

from ..shared.facets import FacetMesh
from . import lettering
from .detail_shapes import (
    across, band, bolt, bolt_circle, bolts, chamfered_box, coil_spring, corrugated_hose, damper, loft, rod, smooth_path, spindle, swept, tube,
)  # fmt: skip
from .train_dimensions import JACOBS_BOGIE_WHEELBASE, MOTOR_BOGIE_WHEELBASE, WHEEL_RADIUS

FRAME, DUST, CAST = "bogie_frame", "bogie_dust", "dirty_steel"
SIDES = (-1, 1)
WEB_X = (955, 1065)
FLANGE_X = (938, 1092)
# Side beam, from the middle of the bogie outwards: (distance, height).
MOTOR_BEAM_TOP = [(0, 560), (330, 560), (420, 585), (520, 660), (620, 750), (720, 810), (840, 838), (1470, 838)]
MOTOR_BEAM_BOTTOM = [(0, 330), (400, 330), (500, 355), (590, 420), (700, 540), (810, 635), (930, 690), (1080, 705), (1470, 705)]
JACOBS_BEAM_TOP = [(0, 385), (400, 385), (520, 415), (640, 480), (760, 565), (870, 630), (980, 660), (1100, 672), (1625, 672)]
JACOBS_BEAM_BOTTOM = [(0, 190), (540, 190), (650, 215), (740, 275), (860, 395), (980, 490), (1110, 550), (1260, 580), (1625, 580)]
TREAD = [(681, 432), (685, 443), (691, 448), (698, 447), (706, 438), (713, 425), (721, 421), (750, 420), (803, 417), (815, 409)]  # fmt: skip
WHEEL_BODY = [(815, 366), (786, 352), (769, 335), (762, 250), (768, 175), (790, 140), (839, 126), (839, 88), (661, 88), (661, 126), (706, 140), (726, 175), (730, 250), (722, 335), (704, 352), (681, 366)]  # fmt: skip

COARSE_TREAD = [(681, 432), (691, 448), (706, 438), (721, 421), (815, 416.5)]
COARSE_WHEEL_BODY = [(815, 366), (769, 335), (768, 175), (839, 126), (839, 0), (661, 0), (661, 126), (726, 175), (722, 335), (681, 366)]


def smooth_outline(points, steps=3):
    return [(y, z) for _, y, z in smooth_path([(0, *point) for point in points], steps)]


def wheel(mesh, side, sides, tread, body):
    whole = FacetMesh()
    whole.turned("wheel_steel", "x", (0, 0, 0), [(side * x, radius) for x, radius in tread + body], sides)
    for polygon in whole.polygons["wheel_steel"]:
        radius = min(math.hypot(y, z) for _, y, z in polygon)
        middle = sum(abs(x) for x, _, _ in polygon) / len(polygon)
        mesh.polygon("wheel_tread" if radius > 416 and 700 < middle < 805 else "wheel_steel", polygon)


def wheel_disc(mesh, side, inner, outer):
    """Friction ring bolted on a face of the wheel, with its cooling ribs."""
    away = 1 if outer > inner else -1
    profile = [(inner, 172), (outer - away * 3, 172), (outer, 176), (outer, 326), (outer - away * 3, 330), (inner, 330)]
    mesh.turned("disc_steel", "x", (0, 0, 0), [(side * x, radius) for x, radius in profile], 28)
    for point in bolt_circle((side * outer, 0, 0), (side, 0, 0), 192, 8, 0.2):
        bolt(mesh, "galvanised", point, (side * away, 0, 0), 20, 9, washer=False)


@lru_cache(maxsize=None)
def wheelset(level, is_motor):
    """Local origin: centre of the axle. The brake discs are on the wheels."""
    mesh = FacetMesh()
    if level == 2:
        for side in SIDES:
            mesh.turned("wheel_steel", "x", (0, 0, 0), [(side * x, radius) for x, radius in ((690, 0), (690, 420), (815, 420), (815, 0))], 12)
        return mesh
    if level == 1:
        for side in SIDES:
            wheel(mesh, side, 24, COARSE_TREAD, COARSE_WHEEL_BODY)
            for face, away in ((792, 1), (700, -1)):
                rings = [(face - away * 30, 172), (face, 172), (face, 330), (face - away * 30, 330)]
                mesh.turned("disc_steel", "x", (0, 0, 0), [(side * x, radius) for x, radius in rings], 18)
        mesh.turned("dirty_steel", "x", (0, 0, 0), [(-661, 0), (-661, 95), (661, 95), (661, 0)], 10)
        return mesh
    axle = [(0, 92), (560, 92), (580, 98), (661, 98)]
    profile = [(-x, r) for x, r in reversed(axle[1:])] + axle[1:]
    mesh.turned("dirty_steel", "x", (0, 0, 0), [(-661, 0), *profile, (661, 0)], 20)
    for side in SIDES:
        wheel(mesh, side, 32, TREAD, WHEEL_BODY)
        wheel_disc(mesh, side, 762, 792)
        wheel_disc(mesh, side, 730, 700)
        journal = [(839, 0), (839, 86), (880, 84), (884, 66), (985, 65), (985, 0)]
        mesh.turned("dirty_steel", "x", (0, 0, 0), [(side * x, radius) for x, radius in journal], 16)
        for point in bolt_circle((side * 836, 0, 0), (side, 0, 0), 107, 3, 0.5):
            bolt(mesh, "galvanised", point, (side, 0, 0), 20, 8, washer=False)
    if is_motor:
        # Axle gear hub and seal rings of the gearbox.
        for start, end, radius in ((300, 330, 150), (560, 590, 150), (270, 300, 118)):
            mesh.turned("dirty_steel", "x", (0, 0, 0), [(start, 90), (start, radius), (end, radius), (end, 90)], 20)
    else:
        for x in (-220, 220):
            mesh.turned("dirty_steel", "x", (0, 0, 0), [(x - 40, 90), (x - 40, 112), (x + 40, 112), (x + 40, 90)], 18)
    return mesh


def side_beam(mesh, side, top, bottom, middle_flange=0):
    """Welded box beam bent like a swan neck, with its flanges, welds and stiffeners."""
    top, bottom = smooth_outline(top), smooth_outline(bottom)
    upper = [(-y, z) for y, z in reversed(top[1:])] + top
    lower = [(-y, z) for y, z in reversed(bottom[1:])] + bottom
    end = upper[-1][0]
    count = len(upper) - 1

    def height(line, y):
        for (a, low), (b, high) in zip(line, line[1:]):
            if a <= y <= b:
                return low + (high - low) * (y - a) / (b - a)
        return line[-1][1]

    # The web is cut in slices: its outline is hollow.
    positions = [-end + 2 * end * index / count for index in range(count + 1)]
    rings = []
    for y in positions:
        x0, x1 = side * WEB_X[0], side * WEB_X[1]
        rings.append([(x0, y, height(lower, y)), (x1, y, height(lower, y)), (x1, y, height(upper, y)), (x0, y, height(upper, y))])
    loft(mesh, FRAME, rings)
    band(mesh, FRAME, upper, across(side, *FLANGE_X), 16)
    band(mesh, FRAME, lower[::-1], across(side, *FLANGE_X), 16)
    if middle_flange:
        # The top flange gets wider in the middle, over the levers of the anti-roll bar.
        z = upper[count // 2][1]
        plate = [(side * 1000, -430), (side * 1150, -300), (side * 1168, -110), (side * 1168, 110), (side * 1150, 300), (side * 1000, 430)]
        mesh.prism(FRAME, "z", plate, (z + 1, z + 18))
    for line, lift in ((upper, -5), (lower, 5)):
        path = [(side * (WEB_X[1] + 2), y, z + lift) for y, z in line]
        swept(mesh, DUST, path, [8] * len(path), 5)
    for y in (-end + 6, end - 6):
        chamfered_box(mesh, FRAME, across(side, *FLANGE_X), (y - 8, y + 8), (height(lower, y) - 30, height(upper, y) + 30), 3)


def axle_box(mesh, side, axle, inwards, frame_bottom, is_motor):
    """Housing on a cast arm: rubber guide on one side of the axle, coil spring on the other."""
    z = WHEEL_RADIUS

    def y(reach):
        return axle + inwards * reach

    arm = [
        (400, 372), (400, 268), (330, 246), (238, 240), (170, 212), (60, 204), (-150, 214), (-262, 238), (-300, 272),
        (-300, 330), (-250, 372), (-150, 380), (-110, 500), (-60, 560), (60, 560), (110, 500), (150, 400), (190, 372),
    ]  # fmt: skip
    mesh.prism(DUST, "x", [(y(a), b) for a, b in arm], across(side, 948, 1078))
    mesh.prism(DUST, "x", [(y(a), b) for a, b in ((330, 262), (240, 258), (170, 232), (60, 226), (-150, 236), (-250, 258), (-270, 290), (330, 290))], across(side, 1070, 1096))
    chamfered_box(mesh, DUST, across(side, 925, 1105), (y(395), y(170)), (330, 398), 16)
    spindle(mesh, "rubber", (side * 1010, y(285), 398), (side * 1010, y(285), 500), [(0, 92), (22, 92), (26, 84), (48, 84), (52, 76), (74, 76), (78, 66), (100, 66)], 14)
    spindle(mesh, CAST, (side * 1010, y(285), 494), (side * 1010, y(285), 560), [(0, 98), (18, 98), (24, 60), (66, 60)], 16)
    # Bracket of the frame that rests on the guide, with its ribs.
    chamfered_box(mesh, FRAME, across(side, 930, 1094), (y(385), y(190)), (540, 566), 5)
    for reach in (205, 370):
        chamfered_box(mesh, FRAME, across(side, 945, 1085), (y(reach - 8), y(reach + 8)), (560, frame_bottom + 40), 3)
    bolts(mesh, "galvanised", [(side * 1094, y(a), 352) for a in (225, 350)], (side, 0, 0), 26, 14)
    bolts(mesh, "galvanised", [(side * 1000, y(a), 246) for a in (350, 212)], (0, 0, -1), 30, 18)
    # Coil spring in its seats, and the stop that holds it.
    seat = y(-205)
    spindle(mesh, DUST, (side * 1010, seat, 360), (side * 1010, seat, 420), [(0, 108), (22, 108), (26, 70), (44, 70)], 18)
    coil_spring(mesh, "spring_steel", (side * 1010, seat), 380, frame_bottom - 4, 88, 15, 4.6, 6, 14)
    coil_spring(mesh, "spring_steel", (side * 1010, seat), 380, frame_bottom - 4, 50, 9, 5.5, 4, 7)
    spindle(mesh, FRAME, (side * 1010, seat, frame_bottom - 22), (side * 1010, seat, frame_bottom), [(0, 104), (20, 104), (24, 112)], 18)
    stop = [(-300, frame_bottom + 90), (-170, frame_bottom + 90), (-170, frame_bottom - 40), (-245, frame_bottom - 40), (-245, 480), (-160, 480), (-160, 430), (-300, 430)]
    mesh.prism(FRAME, "x", [(y(a), b) for a, b in stop], across(side, 1112, 1134))
    bolts(mesh, "galvanised", [(side * 1134, y(-272), b) for b in (460, 520, 580)], (side, 0, 0), 22, 12)
    # Housing of the bearings.
    spindle(mesh, DUST, (side * 925, axle, z), (side * 1100, axle, z), [(0, 132), (10, 142), (110, 142), (118, 156), (164, 156), (172, 148)], 24)
    bolts(mesh, "galvanised", bolt_circle((side * 1097, axle, z), (side, 0, 0), 128, 6, 0.3), (side, 0, 0), 26, 13, washer=False)
    if is_motor:
        spindle(mesh, DUST, (side * 1096, axle, z), (side * 1160, axle, z), [(0, 108), (8, 108), (14, 88), (18, 86)], 20)
        spindle(mesh, "rubber", (side * 1096, axle, z), (side * 1176, axle, z), [(10, 76), (58, 74), (70, 64), (74, 40)], 20)
        mark = [(side * 1171, axle + a, z + b) for a, b in ((-20, 14), (0, -20), (20, 14))]
        mesh.polygon("marking_white", mark if side > 0 else mark[::-1])
        # Return of the current to the rail, through the axle.
        cable = [(side * 1130, y(255), 800), (side * 1168, y(262), 660), (side * 1172, y(232), 520), (side * 1164, y(160), 432), (side * 1150, y(92), 400)]
        tube(mesh, "earth_cable", cable, 16, 8, 4)
        spindle(mesh, "marking_yellow", cable[-1], cable[-2], [(8, 20), (62, 20)], 10)
        chamfered_box(mesh, "galvanised", across(side, 1120, 1146), (y(62), y(100)), (384, 418), 4)
        tube(mesh, "conduit", [(side * 1100, y(-40), 540), (side * 1130, y(-70), 610), (side * 1120, y(-20), 690), (side * 1100, y(60), 740)], 10, 6, 3)
    else:
        cover = [(math.sin(t) * 112, math.cos(t) * 112) for t in (math.radians(a) for a in range(-140, 141, 20))] + [(52, -152), (-52, -152)]
        mesh.prism(DUST, "x", [(axle + a, z + b) for a, b in cover], across(side, 1096, 1128))
        mesh.prism(DUST, "x", [(axle + a * 0.93, z + b * 0.95) for a, b in cover], across(side, 1126, 1134))
        bolts(mesh, "galvanised", [(side * 1133, axle + a, z + b) for a, b in ((-86, 6), (86, 6), (0, 84))], (side, 0, 0), 24, 12, washer=False)
        sensor = [(side * 1122, y(120), 424), (side * 1130, y(230), 438), (side * 1138, y(300), 500), (side * 1138, y(262), 590), (side * 1132, y(140), 618), (side * 1130, y(0), 580), (side * 1130, y(-110), 520), (side * 1122, y(-190), 520)]
        corrugated_hose(mesh, "bogie_dust", sensor, 17, 24, 6)
        chamfered_box(mesh, CAST, across(side, 1090, 1130), (y(104), y(150)), (404, 444), 5)
    # Lift stop above the box, shaped like a T.
    tee = [(-26, 560), (26, 560), (26, frame_bottom + 60), (62, frame_bottom + 60), (62, frame_bottom + 100), (-62, frame_bottom + 100), (-62, frame_bottom + 60), (-26, frame_bottom + 60)]
    mesh.prism(DUST, "x", [(axle + a, b) for a, b in tee], across(side, 1080, 1112))
    chamfered_box(mesh, DUST, across(side, 1050, 1112), (axle - 78, axle + 78), (548, 584), 6)
    bolts(mesh, "galvanised", [(side * 1112, axle + a, 566) for a in (-56, 56)], (side, 0, 0), 24, 12, washer=False)
    top = frame_bottom + (92 if is_motor else 28)
    damper(mesh, (side * 1150, y(-315), 285), (side * 1150, y(-315), top), 34, axis=(0, 1, 0))
    chamfered_box(mesh, DUST, across(side, 1070, 1185), (y(-345), y(-285)), (262, 280), 5)
    chamfered_box(mesh, FRAME, across(side, 1060, 1190), (y(-365), y(-265)), (top + 30, top + 44), 4)
    mesh.prism(FRAME, "y", [(side * 1070, top - 60), (side * 1180, top + 30), (side * 1070, top + 30)], (y(-358), y(-348)))


def brake_unit(mesh, side, axle, inwards):
    """Compact calliper that grips the discs mounted on the wheel."""

    def y(reach):
        return axle + inwards * reach

    actuator = side * 770
    chamfered_box(mesh, CAST, across(side, 690, 850), (y(400), y(540)), (300, 440), 14)
    spindle(mesh, CAST, (side * 850, y(470), 370), (side * 925, y(470), 370), [(0, 74), (40, 74), (46, 64), (56, 62), (60, 40)], 18)
    bolts(mesh, "galvanised", bolt_circle((side * 893, y(470), 370), (side, 0, 0), 66, 6), (side, 0, 0), 14, 8, washer=False)
    for x in (678, 814):
        lever = [(450, 330), (450, 420), (330, 424), (258, 398), (258, 352), (330, 326)]
        mesh.prism(CAST, "x", [(y(a), b) for a, b in lever], across(side, x - 10, x + 10))
        shoe = x + (12 if x < 750 else -12)
        chamfered_box(mesh, CAST, across(side, shoe - 9, shoe + 9), (y(170), y(320)), (300, 470), 6)
        spindle(mesh, "galvanised", (side * x, y(420), 315), (side * x, y(420), 440), [(0, 14), (125, 14)], 8)
    # Bracket under the frame, air pipe and the red isolating handle.
    chamfered_box(mesh, FRAME, across(side, 700, 940), (y(430), y(520)), (440, 470), 6)
    tube(mesh, "galvanised", [(actuator, y(470), 440), (actuator, y(520), 520), (side * 900, y(600), 560)], 9, 6, 4)


def anti_roll_bar(mesh, side, y, direction, height, link_top):
    """Lever, hub and link of the bar that keeps the body level. `direction` goes from hub to link."""
    hub, pin = (side * 1088, y, height), y + direction * 190
    chamfered_box(mesh, FRAME, across(side, 1060, 1100), (y - 105, y + 105), (height - 78, height + 70), 8)
    spindle(mesh, CAST, hub, (side * 1200, y, height), [(0, 70), (20, 70), (24, 80), (92, 80), (100, 74)], 22)
    bolts(mesh, "galvanised", bolt_circle((side * 1188, y, height), (side, 0, 0), 56, 3, 0.4), (side, 0, 0), 22, 11, washer=False)
    bolt(mesh, "galvanised", (side * 1188, y, height), (side, 0, 0), 40, 18)
    lever = [(-10, 76), (120, 58), (230, 46), (330, 14), (330, -10), (230, -40), (120, -52), (-10, -76)]
    mesh.prism(CAST, "x", [(y + direction * a, height + b) for a, b in lever], across(side, 1128, 1170))
    spindle(mesh, CAST, (side * 1120, pin, height + 4), (side * 1210, pin, height + 4), [(0, 44), (86, 44), (90, 38)], 18)
    bolt(mesh, "galvanised", (side * 1209, pin, height + 4), (side, 0, 0), 40, 20)
    top = (side * 1186, pin - direction * 22, link_top)
    bottom = (side * 1186, pin, height + 4)
    length = math.dist(top, bottom)
    spindle(mesh, DUST, bottom, top, [(30, 26), (60, 24), (length - 60, 24), (length - 36, 28)], 12)
    for start in (52, length - 190):
        ribs = [(start + 18 * index, 32 if index % 2 else 26) for index in range(8)]
        spindle(mesh, "rubber", bottom, top, ribs, 10)
    spindle(mesh, CAST, (side * 1154, *top[1:]), (side * 1218, *top[1:]), [(0, 50), (4, 56), (60, 56), (64, 50)], 20)
    spindle(mesh, "rubber", (side * 1150, *top[1:]), (side * 1222, *top[1:]), [(0, 38), (72, 38)], 16)
    bolt(mesh, "galvanised", (side * 1222, *top[1:]), (side, 0, 0), 38, 18)
    return top


def air_spring(mesh, x, y, bottom, top, radius):
    """Bellows between two plates, with a rubber stack below."""
    middle = (bottom + top) / 2
    height = top - bottom
    spindle(mesh, FRAME, (x, y, bottom - 2), (x, y, top), [(0, radius * 1.04), (16, radius * 1.04)], 28)
    spindle(mesh, "rubber", (x, y, bottom), (x, y, top), [(14, radius * 0.72), (height * 0.24, radius * 0.72), (height * 0.27, radius * 0.86)], 24)
    bulge = []
    for angle in range(-80, 81, 20):
        turn = math.radians(angle)
        bulge.append((middle - bottom + height * 0.12 + height * 0.3 * math.sin(turn), radius * (0.8 + 0.2 * math.cos(turn))))
    spindle(mesh, "rubber", (x, y, bottom), (x, y, top), bulge, 24)
    spindle(mesh, FRAME, (x, y, bottom), (x, y, top + 1), [(height - 24, radius * 0.86), (height - 20, radius * 0.92), (height, radius * 0.92)], 28)


def simple_bogie(motor):
    """Smallest level of detail: the masses only."""
    mesh = FacetMesh()
    half = (MOTOR_BOGIE_WHEELBASE if motor else JACOBS_BOGIE_WHEELBASE) / 2
    top = 838 if motor else 672
    for side in SIDES:
        x = across(side, *WEB_X)
        middle = (330, 560) if motor else (190, 385)
        mesh.box(FRAME, x, (-560, 560), middle)
        for direction in SIDES:
            mesh.box(FRAME, x, sorted((direction * 560, direction * (half + 280))), (top - 200, top))
            mesh.box(DUST, across(side, 940, 1130), (direction * half - 180, direction * half + 180), (230, 560))
        if motor:
            mesh.box(CAST, across(side, 700, 800), (-620, 620), (85, 195))
    if motor:
        for y in (-half + 480, half - 480):
            mesh.box(FRAME, (-600, 600), (y - 260, y + 260), (230, 740))
    else:
        mesh.box(FRAME, (-940, 940), (-430, 430), (200, 385))
    return mesh


def track_brake(mesh, side):
    """Electromagnetic brake hanging above the rail, with its pole shoes and lifting springs."""
    chamfered_box(mesh, CAST, across(side, 694, 806), (-610, 610), (128, 205), 10)
    for index in range(9):
        y = -544 + index * 136
        chamfered_box(mesh, CAST, across(side, 712, 790), (y - 58, y + 58), (92, 132), 6)
        bolt(mesh, "galvanised", (side * 806, y, 168), (side, 0, 0), 24, 12)
        mesh.box("wheel_tread", across(side, 716, 786), (y - 52, y + 52), (86, 92))
    for end in SIDES:
        nose = [(end * 610, 128), (end * 665, 150), (end * 665, 190), (end * 610, 205)]
        mesh.prism(CAST, "x", nose, across(side, 706, 794))
        y = end * 470
        spindle(mesh, "damper_paint", (side * 750, y, 205), (side * 750, y, 540), [(0, 30), (20, 48), (150, 48), (160, 26), (335, 26)], 12)
        coil_spring(mesh, "spring_steel", (side * 750, y), 360, 520, 40, 6, 6, 4, 9)
        chamfered_box(mesh, FRAME, across(side, 700, 960), (y - 45, y + 45), (520, 545), 6)
        tube(mesh, "conduit", [(side * 720, end * 380, 205), (side * 700, end * 350, 300), (side * 760, end * 330, 420), (side * 940, end * 330, 500)], 13, 7, 4)


def sand_box(mesh, side, axle, inwards):
    """Box of dry sand with its filler, its blower and the pipe that ends in front of the wheel."""

    def y(reach):
        return axle + inwards * reach

    chamfered_box(mesh, "underframe_grey", across(side, 1100, 1300), (y(345), y(640)), (560, 850), 14)
    lid = [(1112, 850), (1288, 850), (1288, 862), (1240, 884), (1150, 884), (1112, 862)]
    mesh.prism("underframe_grey", "y", [(side * a, b) for a, b in lid], sorted((y(360), y(625))))
    spindle(mesh, "galvanised", (side * 1230, y(490), 868), (side * 1275, y(490), 905), [(0, 44), (20, 44), (24, 52), (38, 52), (44, 40)], 18)
    chamfered_box(mesh, "galvanised", across(side, 1284, 1302), (y(470), y(510)), (842, 896), 5)
    hopper = [(side * 1130, y(400)), (side * 1270, y(400)), (side * 1270, y(585)), (side * 1130, y(585))]
    lower = [(side * 1160, y(455)), (side * 1240, y(455)), (side * 1240, y(530)), (side * 1160, y(530))]
    loft(mesh, "underframe_grey", [[(*point, 470) for point in lower], [(*point, 562) for point in hopper]])
    spindle(mesh, CAST, (side * 1200, y(492), 474), (side * 1200, y(492), 380), [(0, 34), (50, 34), (56, 26), (94, 26)], 14)
    for reach in (372, 612):
        chamfered_box(mesh, FRAME, across(side, 1064, 1106), (y(reach - 12), y(reach + 12)), (500, 820), 4)
        bolts(mesh, "galvanised", [(side * 1301, y(reach), z) for z in (590, 820)], (side, 0, 0), 20, 10)
    chamfered_box(mesh, "marking_white", across(side, 1299, 1301.5), (y(420), y(560)), (680, 760), 0.8)
    pipe = [(side * 1200, y(492), 390), (side * 1140, y(420), 300), (side * 900, y(330), 232), (side * 640, y(120), 250), (side * 620, y(-250), 250), (side * 700, y(-460), 180), (side * 750, y(-500), 80)]
    tube(mesh, "rubber", pipe, 21, 9, 4)
    chamfered_box(mesh, "galvanised", across(side, 600, 650), (y(-40), y(0)), (222, 280), 6)
    spindle(mesh, "brass", (side * 742, y(-496), 100), (side * 756, y(-504), 55), [(0, 27), (40, 27), (47, 22)], 12)


def traction_motor(mesh, axle, inwards):
    """Motor across the bogie, and the gearbox it drives on the axle."""

    def y(reach):
        return axle + inwards * reach

    shaft = y(520)
    body = [(-440, 0), (-440, 120), (-425, 190), (-400, 232), (-300, 238)]
    for rib in range(6):
        x = -290 + rib * 88
        body += [(x, 238), (x, 262), (x + 40, 262), (x + 40, 238)]
    body += [(262, 238), (290, 215), (300, 150), (300, 0)]
    mesh.turned("underframe_grey", "x", (0, shaft, 480), body, 16)
    chamfered_box(mesh, "underframe_grey", (-250, 40), (shaft - 120, shaft + 120), (700, 790), 12)
    bolts(mesh, "galvanised", [(x, shaft + end * 96, 790) for x in (-225, -105, 15) for end in SIDES], (0, 0, 1), 18, 9)
    for index in range(3):
        x = -190 + index * 75
        corrugated_hose(mesh, "conduit", [(x, shaft + inwards * 118, 745), (x, shaft + inwards * 210, 760), (x + 40, shaft + inwards * 250, 860), (x + 60, shaft + inwards * 230, 925)], 24, 40, 5)
    chamfered_box(mesh, "roof_grille", (-436, -300), (shaft - 150, shaft + 150), (236, 262), 6)
    spindle(mesh, CAST, (298, shaft, 480), (372, shaft, 480), [(0, 96), (24, 96), (26, 110), (52, 110), (54, 90), (74, 90)], 20)

    def casing(growth):
        """Outline around the axle and the shaft of the motor."""
        points = []
        for centre, height, radius, start, end in ((axle, WHEEL_RADIUS, 205 + growth, 90, 270), (shaft, 480, 150 + growth, -90, 90)):
            for angle in range(start, end + 1, 20):
                turn = math.radians(angle)
                points.append((centre + inwards * radius * math.cos(turn), height + radius * math.sin(turn)))
        return points

    mesh.prism(DUST, "x", casing(0), (372, 552))
    mesh.prism(DUST, "x", casing(22), (452, 472))
    outline = casing(12)
    bolts(mesh, "galvanised", [(472, a, b) for a, b in outline[::3]], (1, 0, 0), 20, 14, washer=False)
    for x, end in ((552, 566), (358, 372)):
        spindle(mesh, DUST, (x, axle, WHEEL_RADIUS), (end, axle, WHEEL_RADIUS), [(0, 176), (14, 176)], 24)
    spindle(mesh, "brass", (470, y(300), 625), (470, y(310), 668), [(0, 24), (18, 24), (22, 30), (36, 30)], 6)
    spindle(mesh, "galvanised", (500, y(40), 222), (500, y(40), 190), [(0, 30), (24, 30), (28, 20)], 6)
    # Reaction rod of the gearbox.
    spindle(mesh, CAST, (420, y(720), 560), (420, y(660), 400), [(0, 40), (30, 40), (40, 22), (130, 22), (140, 40), (170, 40)], 12)


def motor_bogie():
    """The leading axle is the first one: it has the sand boxes and the rail guards."""
    mesh = FacetMesh()
    half = MOTOR_BOGIE_WHEELBASE / 2
    for side in SIDES:
        side_beam(mesh, side, MOTOR_BEAM_TOP, MOTOR_BEAM_BOTTOM)
        for axle, inwards in ((-half, 1), (half, -1)):
            axle_box(mesh, side, axle, inwards, 700, True)
            brake_unit(mesh, side, axle, inwards)
        sand_box(mesh, side, -half, 1)
        track_brake(mesh, side)
        air_spring(mesh, side * 1000, 0, 578, 905, 235)
        anti_roll_bar(mesh, side, 330, -1, 445, 870)
        chamfered_box(mesh, "underframe_grey", across(side, 1140, 1232), (110, 220), (905, 928), 6)
        damper(mesh, (side * 1270, -78, 440), (side * 1270, -78, 890), 40)
        chamfered_box(mesh, FRAME, across(side, 1060, 1290), (-110, -46), (404, 424), 5)
        # Maker's plate, wheelbase and plug sockets.
        chamfered_box(mesh, "galvanised", across(side, 1064, 1068), (500, 620), (500, 570), 1)
        write_wheelbase(mesh, side, 800 if side > 0 else -800, 758, "> 2,30m <", 44)
        for index in range(3):
            path = [(side * 1100, 420 + index * 30, 560), (side * 1130, 380 + index * 30, 700), (side * 1110, 300 + index * 34, 830), (side * 1080, 260 + index * 34, 928)]
            corrugated_hose(mesh, "conduit", path, 14, 22, 5)
        for y in (-900, 900):
            tube(mesh, "galvanised", [(side * 940, y, 860), (side * 930, y * 0.72, 800), (side * 930, y * 0.5, 610), (side * 930, 0, 590)], 8, 6, 4)
    for y in (-205, 205):
        rod(mesh, FRAME, (-956, y, 440), (956, y, 440), 84, 20)
        for x in (-945, 945):
            rod(mesh, DUST, (x - 6, y, 440), (x + 6, y, 440), 96, 20)
    chamfered_box(mesh, FRAME, (-230, 230), (-300, 300), (360, 540), 16)
    spindle(mesh, CAST, (0, 0, 535), (0, 0, 900), [(0, 130), (30, 130), (40, 88), (330, 88), (365, 70)], 20)
    for axle, inwards in ((-half, 1), (half, -1)):
        traction_motor(mesh, axle, inwards)
        chamfered_box(mesh, FRAME, (-946, 946), sorted((axle - inwards * 296, axle - inwards * 316)), (730, 800), 6)
    for side in SIDES:
        # Rail guard in front of the wheel.
        guard = [(-half - 470, 800), (-half - 370, 800), (-half - 462, 460), (-half - 506, 85), (-half - 538, 85), (-half - 522, 460)]
        mesh.prism(FRAME, "x", guard, across(side, 738, 762))
        chamfered_box(mesh, "rubber", across(side, 715, 785), (-half - 534, -half - 508), (62, 190), 4)
        bolts(mesh, "galvanised", [(side * 762, -half - 519, z) for z in (120, 165)], (side, 0, 0), 20, 10)
    return mesh


def write_wheelbase(mesh, side, y, z, string, height):
    place = lambda s, height, depth: (side * (WEB_X[1] + 1 - depth), s, height)
    drawn = FacetMesh()
    lettering.text(drawn, place, y, z, height, string, reading=side)
    mesh.add(drawn if side > 0 else drawn.reversed())


def jacobs_bogie():
    """Trailer bogie under a gangway: each car rests on its own pair of air springs."""
    mesh = FacetMesh()
    half = JACOBS_BOGIE_WHEELBASE / 2
    for side in SIDES:
        side_beam(mesh, side, JACOBS_BEAM_TOP, JACOBS_BEAM_BOTTOM, middle_flange=1)
        for axle, inwards in ((-half, 1), (half, -1)):
            axle_box(mesh, side, axle, inwards, 575, False)
            brake_unit(mesh, side, axle, inwards)
            chamfered_box(mesh, CAST, across(side, 1064, 1084), sorted((axle + inwards * 660, axle + inwards * 700)), (505, 545), 4)
            bolt(mesh, "galvanised", (side * 1084, axle + inwards * 680, 525), (side, 0, 0), 24, 12)
            braid = [(side * 1086, axle + inwards * 690, 530), (side * 1130, axle + inwards * 640, 545), (side * 1120, axle + inwards * 600, 610), (side * 1096, axle + inwards * 590, 660)]
            tube(mesh, "copper_braid", braid, 11, 6, 4)
        for direction in SIDES:
            air_spring(mesh, side * 800, direction * 450, 402, 690, 235)
            anti_roll_bar(mesh, side, direction * 355, -direction, 300, 700)
            damper(mesh, (side * 1040, direction * 52, 445), (side * 1130, direction * 96, 1000), 40)
            chamfered_box(mesh, FRAME, across(side, 985, 1100), (direction * 52 - 34, direction * 52 + 34), (400, 425), 5)
        body_support(mesh, side, -side)
        # Air pipes with their unions and isolating cock.
        for index, z in enumerate((418, 440)):
            path = [(side * (1100 + 14 * index), y, z + lift) for y, lift in ((-300, 0), (300, 0), (430, 20), (560, 70), (640, 110))]
            tube(mesh, "galvanised", path, 8, 7, 3)
            for y in (-180, 60, 240):
                spindle(mesh, "brass", (side * (1100 + 14 * index), y, z), (side * (1100 + 14 * index), y + 34, z), [(0, 14), (34, 14)], 6)
        chamfered_box(mesh, "brass", across(side, 1088, 1130), (128, 172), (412, 446), 5)
        chamfered_box(mesh, "label_red", across(side, 1104, 1114), (112, 190), (452, 462), 3)
        chamfered_box(mesh, "galvanised", across(side, 1064, 1068), (590 * side - 70, 590 * side + 70), (270, 340), 1)
        write_wheelbase(mesh, side, 880 if side > 0 else -880, 566, "> 2,80m <", 30)
        stiffener = [(-8, 206), (8, 206), (8, 372), (-8, 372)]
        mesh.prism(FRAME, "x", stiffener, across(side, 1060, 1090))
    chamfered_box(mesh, FRAME, (-960, 960), (-520, 520), (235, 372), 14)
    chamfered_box(mesh, FRAME, (-946, 946), (-470, 470), (372, 402), 5)
    spindle(mesh, CAST, (0, 0, 400), (0, 0, 690), [(0, 190), (40, 190), (52, 130), (220, 130), (228, 170), (288, 170)], 24)
    bolts(mesh, "galvanised", bolt_circle((0, 0, 440), (0, 0, 1), 165, 8), (0, 0, 1), 26, 14)
    for y in (-half - 210, half + 210):
        chamfered_box(mesh, FRAME, (-946, 946), (y - 12, y + 12), (585, 655), 6)
    return mesh


def body_support(mesh, side, direction):
    """Casting under the end of a car: lifts the bogie with the body and limits its movements."""
    y = lambda reach: direction * reach

    chamfered_box(mesh, CAST, across(side, 960, 1175), (y(190), y(520)), (676, 698), 5)
    chamfered_box(mesh, CAST, across(side, 960, 1120), (y(205), y(500)), (470, 680), 12)
    for reach in (212, 330, 460):
        rib = [(1110, 470), (1172, 520), (1172, 684), (1110, 684)]
        mesh.prism(CAST, "y", [(side * a, b) for a, b in rib], sorted((y(reach), y(reach + 20))))
    for z in (560, 620):
        chamfered_box(mesh, CAST, across(side, 1115, 1165), (y(345), y(462)), (z, z + 14), 3)
    chamfered_box(mesh, CAST, across(side, 1118, 1176), (y(200), y(475)), (462, 482), 5)
    bolts(mesh, "galvanised", [(side * 1120, y(a), b) for a in (270, 420) for b in (505, 540)], (side, 0, 0), 26, 14)
    spindle(mesh, "body_seam", (side * 1119, y(280), 610), (side * 1122, y(280), 610), [(0, 26), (3, 26)], 14)
