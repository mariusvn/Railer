"""Motor bogie, Jacobs bogie and wheelset. Local origin: pivot axis at rail level."""

import math

from ..shared.facets import FacetMesh
from .train_dimensions import JACOBS_BOGIE_WHEELBASE, MOTOR_BOGIE_WHEELBASE, WHEEL_RADIUS

FRAME, DARK = "bogie_steel", "cast_iron"
FRAME_X = (940, 1080)
SIDES = (-1, 1)


def across(side, inner, outer):
    return tuple(sorted((side * inner, side * outer)))


def wheelset(level):
    """Local origin: centre of the axle. The brake discs are on the wheels."""
    mesh = FacetMesh()
    r = WHEEL_RADIUS
    if level:
        sides = 26 - 7 * level
        for side in SIDES:
            tyre = [(680, r + 28), (705, r + 28), (715, r), (815, r)] if level == 1 else [(690, r), (815, r)]
            mesh.turned(DARK, "x", (0, 0, 0), [(side * x, radius) for x, radius in [(tyre[0][0], 0), *tyre, (815, 0)]], sides)
        if level == 1:
            mesh.turned(DARK, "x", (0, 0, 0), [(-690, 0), (-690, 85), (690, 85), (690, 0)], 8)
        return mesh
    mesh.turned(DARK, "x", (0, 0, 0), [(-1060, 0), (-1060, 65), (-900, 85), (900, 85), (1060, 65), (1060, 0)], 12)
    for side in SIDES:
        tread = [(680, r + 28), (702, r + 28), (716, r + 6), (750, r), (815, r - 3), (815, r - 45)]
        web = [(815, r - 45), (795, r - 60), (795, 130), (840, 125), (840, 85), (660, 85), (660, 125), (700, 130), (700, r - 60), (680, r - 45), (680, r + 28)]
        bare, dark = FacetMesh(), FacetMesh()
        profile = tread + web[1:-1]
        whole = FacetMesh()
        whole.turned(DARK, "x", (0, 0, 0), [(side * x, radius) for x, radius in profile], 28)
        for polygon in whole.polygons[DARK]:
            radius = min(math.hypot(y, z) for _, y, z in polygon)
            target = bare if radius > r - 8 else dark
            target.polygon("bare_steel" if target is bare else DARK, polygon)
        mesh.add(bare).add(dark)
    return mesh


def coil_spring(mesh, x, y, bottom, top, radius):
    coils = 4
    pitch = (top - bottom) / coils
    profile = [(bottom, 0), (bottom, radius * 0.78)]
    for coil in range(coils):
        profile += [(bottom + (coil + 0.5) * pitch, radius), (bottom + (coil + 1) * pitch, radius * 0.78)]
    mesh.turned(FRAME, "z", (x, y, 0), profile + [(top, 0)], 10)


def damper(mesh, start, end, diameter=75):
    middle = tuple((a + 1.2 * b) / 2.2 for a, b in zip(start, end))
    mesh.bar(FRAME, [start, middle], diameter, 8)
    mesh.bar("bare_steel", [middle, end], diameter * 0.6, 6)


def axle_box(mesh, side, axle, inwards):
    """Box on a swinging arm, with its springs above. `inwards` points to the middle of the bogie."""
    mesh.turned(DARK, "x", (0, axle, WHEEL_RADIUS), [(side * 930, 0), (side * 930, 165), (side * 1090, 165), (side * 1120, 130), (side * 1130, 0)], 14)
    arm = [(axle + inwards * a, z) for a, z in ((60, 540), (520, 610), (520, 480), (60, 290))]
    mesh.prism(FRAME, "x", arm, across(side, 950, 1060))
    mesh.box(FRAME, across(side, 930, 1100), (axle - 190, axle + 190), (560, 590))
    for shift in (-105, 105):
        coil_spring(mesh, side * 1010, axle + shift, 590, 770, 88)
    for bolt in range(4):
        angle = math.pi / 4 + bolt * math.pi / 2
        y, z = axle + 105 * math.cos(angle), WHEEL_RADIUS + 105 * math.sin(angle)
        mesh.box(FRAME, across(side, 1085, 1135), (y - 14, y + 14), (z - 14, z + 14))


def frame(mesh, half_wheelbase, drop):
    """H-shaped welded frame, lower between the axles."""
    end = half_wheelbase + 330
    outline = [
        (-end, 860), (-half_wheelbase + 260, 860), (-half_wheelbase + 520, 860 - drop), (half_wheelbase - 520, 860 - drop),
        (half_wheelbase - 260, 860), (end, 860), (end, 770), (half_wheelbase - 200, 770), (half_wheelbase - 420, 520),
        (420 - half_wheelbase, 520), (200 - half_wheelbase, 770), (-end, 770),
    ]  # fmt: skip
    for side in SIDES:
        mesh.prism(FRAME, "x", outline, across(side, *FRAME_X))
    mesh.box(FRAME, (-940, 940), (-260, 260), (500, 860 - drop))


def brake_unit(mesh, side, axle, inwards):
    """Calliper that grips the discs mounted on the wheel."""
    y = sorted((axle + inwards * 300, axle + inwards * 560))
    mesh.box(DARK, across(side, 600, 930), y, (430, 600))
    for x in (655, 850):
        pads = sorted((axle + inwards * 170, axle + inwards * 330))
        mesh.box(DARK, across(side, x - 18, x + 18), pads, (360, 560))


def simple_bogie(motor):
    """Smallest level of detail: the masses only."""
    mesh = FacetMesh()
    half = (MOTOR_BOGIE_WHEELBASE if motor else JACOBS_BOGIE_WHEELBASE) / 2
    top = 860 if motor else 690
    for side in SIDES:
        mesh.box(FRAME, across(side, *FRAME_X), (-half - 200, half + 200), (560, top))
        for y in (-half, half):
            mesh.box(DARK, across(side, 940, 1120), (y - 150, y + 150), (280, 560))
        if motor:
            mesh.box(DARK, across(side, 700, 800), (-620, 620), (85, 195))
    if motor:
        for y in (-half + 480, half - 480):
            mesh.box(FRAME, (-600, 600), (y - 260, y + 260), (230, 740))
    else:
        mesh.box(FRAME, (-940, 940), (-260, 260), (500, top))
    return mesh


def motor_bogie():
    mesh = FacetMesh()
    half = MOTOR_BOGIE_WHEELBASE / 2
    frame(mesh, half, 130)
    for side in SIDES:
        for axle, inwards in ((-half, 1), (half, -1)):
            axle_box(mesh, side, axle, inwards)
            brake_unit(mesh, side, axle, inwards)
            damper(mesh, (side * 1130, axle - inwards * 250, 420), (side * 1130, axle - inwards * 250, 880))
            # Sand box and its pipe.
            mesh.box(FRAME, across(side, 1090, 1290), sorted((axle + inwards * 420, axle + inwards * 760)), (560, 850))
            mesh.bar("rubber", [(side * 1190, axle + inwards * 590, 560), (side * 1130, axle + inwards * 470, 330), (side * 800, axle + inwards * 455, 120)], 45, 6)
        mesh.turned("rubber", "z", (side * 1000, 0, 0), [(730, 0), (730, 200), (770, 265), (850, 265), (890, 200), (890, 0)], 16)
        mesh.box(FRAME, across(side, 850, 1180), (-240, 240), (885, 915))
        # Electromagnetic track brake, hanging between the wheels.
        mesh.box(DARK, across(side, 700, 800), (-620, 620), (85, 195))
        for y in (-520, 520):
            mesh.box(FRAME, across(side, 720, 780), (y - 35, y + 35), (195, 520))
        damper(mesh, (side * 1180, 330, 480), (side * 1180, 330, 905))
        damper(mesh, (side * 1170, -150, 540), (side * 1170, -900, 640), 65)
        hose = [(side * 1100, -half - 180, 880), (side * 1160, -half - 60, 560), (side * 1160, -half + 120, 380), (side * 1090, -half + 330, 420)]
        mesh.bar("rubber", hose, 50, 6)
    for axle, inwards in ((-half, 1), (half, -1)):
        motor = sorted((axle + inwards * 230, axle + inwards * 780))
        mesh.turned(FRAME, "x", (0, sum(motor) / 2, 480), [(-430, 0), (-430, 270), (330, 270), (330, 0)], 14)
        mesh.box(FRAME, (330, 600), sorted((axle - inwards * 230, axle + inwards * 640)), (230, 680))
        outside = axle - inwards * 520
        for side in SIDES:
            # Rail guard in front of the wheel.
            mesh.prism(DARK, "x", [(outside - 40, 770), (outside + 40, 770), (outside + 25, 90), (outside - 25, 90)], across(side, 735, 765))
    return mesh


def jacobs_bogie():
    """Trailer bogie under a gangway: each car rests on its own pair of air springs."""
    mesh = FacetMesh()
    half = JACOBS_BOGIE_WHEELBASE / 2
    frame(mesh, half, 270)
    for side in SIDES:
        for axle, inwards in ((-half, 1), (half, -1)):
            axle_box(mesh, side, axle, inwards)
            brake_unit(mesh, side, axle, inwards)
            damper(mesh, (side * 1190, -inwards * 160, 400), (side * 1190, -inwards * 160, 690), 70)
            damper(mesh, (side * 1150, -inwards * 420, 430), (side * 1150, -inwards * 420, 690), 60)
            mesh.turned("rubber", "z", (side * 860, -inwards * 330, 0), [(585, 0), (585, 160), (610, 205), (655, 205), (680, 160), (680, 0)], 14)
        mesh.bar("rubber", [(side * 1240, -520, 650), (side * 1250, -350, 330), (side * 1250, 50, 290), (side * 1240, 330, 640)], 45, 6)
        mesh.box(DARK, across(side, 1090, 1180), (-330, 330), (430, 500))
    mesh.turned(FRAME, "z", (0, 0, 0), [(590, 0), (590, 260), (690, 230), (690, 0)], 14)
    return mesh
