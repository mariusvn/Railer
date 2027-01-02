"""Roof between the cabs: deck, hood over the filters and the fans, high voltage line and its breaker.

Made once for the whole locomotive: both ends of the hood differ. y to the rear: the closed end is that of cab 2.
"""

import math

from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolts, chamfered_box, tube
from . import pantographs
from .body import CAB_JOINT
from .dimensions import *
from .pantographs import insulator

UP = (0, 0, 1)
WORKS, GREY = "roof_works", "hood_grey"
# Hood in the middle of the roof: half width and height of its foot and of its top, then its louvres and its closed part.
FOOT, LOUVRE_TOP = (440, DECK), (370, 4296)
FIRST, LAST, CLOSED_END, BAYS, SLATS = -1680, 1560, 2450, 4, 9


def deck(mesh, level):
    """Floor between both edges of the roof, which stand a little over it."""
    y0, y1, x = CAB_JOINT, -CAB_JOINT, ROOF_HALF_WIDTH - 26
    mesh.polygon("roof_deck", [(-x, y0, DECK), (x, y0, DECK), (x, y1, DECK), (-x, y1, DECK)])
    for sign in SIDES:
        side = [(sign * x, y0, DECK), (sign * x, y0, ROOF_EDGE), (sign * x, y1, ROOF_EDGE), (sign * x, y1, DECK)]
        mesh.patch("roof_slate", side[::-1] if sign < 0 else side)
        end = [(-x, sign * y1, DECK), (-x, sign * y1, ROOF_EDGE - 2), (x, sign * y1, ROOF_EDGE - 2), (x, sign * y1, DECK)]
        mesh.patch("roof_slate", end[::-1] if sign > 0 else end)
    if level or detail_shapes.is_lean:
        return
    for y in range(-5700, 5800, 620):
        mesh.box("roof_deck", (-x, x), (y - 20, y + 20), (DECK, DECK + 6), without=("bottom",))
        bolts(mesh, "galvanised", [(a, y, DECK + 6) for a in (-1180, -820, -420, 420, 820, 1180)], UP, 20, 10, washer=False)


def hood(mesh, level):
    """Narrow case with louvres on both sides, closed towards cab 2, slanted at both ends."""
    half = FacetMesh()
    at = lambda share, out=0: (FOOT[0] + (LOUVRE_TOP[0] - FOOT[0]) * share + out, FOOT[1] + (LOUVRE_TOP[1] - FOOT[1]) * share)
    line = lambda y, share, out=0: (at(share, out)[0], y, at(share, out)[1])
    top, edge = LOUVRE_TOP[1] + 12, LOUVRE_TOP[0] + 8
    half.patch(GREY, [(edge, FIRST, LOUVRE_TOP[1]), (edge, CLOSED_END, LOUVRE_TOP[1]), (0, CLOSED_END, top), (0, FIRST, top)])
    half.patch(GREY, [line(LAST, 0), line(CLOSED_END, 0), (edge, CLOSED_END, LOUVRE_TOP[1]), (edge, LAST, LOUVRE_TOP[1])])
    if level == 2:
        half.patch("hood_slat", [line(FIRST, 0), line(LAST, 0), line(LAST, 1), line(FIRST, 1)])
    else:
        half.patch("deep_shadow", [line(FIRST, 0, -70), line(LAST, 0, -70), line(LAST, 1, -70), line(FIRST, 1, -70)])
        pitch = (LAST - FIRST) / BAYS
        for k in range(BAYS + 1):
            y = min(max(FIRST + k * pitch, FIRST + 24), LAST - 24)
            half.closed("hood_slat", prism_between(*([line(y - 24, share, 6), line(y + 24, share, 6), line(y + 24, share, -72), line(y - 24, share, -72)] for share in (0, 1))))
        half.patch("hood_slat", [line(FIRST, 0.93, 7), line(LAST, 0.93, 7), line(LAST, 1, 8), line(FIRST, 1, 8)])
        half.patch("deep_shadow", [line(FIRST, 0.94, 5), line(FIRST, 0.94, -70), line(LAST, 0.94, -70), line(LAST, 0.94, 5)])
        count = SLATS if level == 0 else 5
        for k in range(BAYS):
            a, b = FIRST + k * pitch + 24, FIRST + (k + 1) * pitch - 24
            for row in range(count):
                low = 0.02 + row * 0.92 / count
                blade = [line(a, low, 2), line(b, low, 2), line(b, low + 0.07, -52), line(a, low + 0.07, -52)]
                half.patch("hood_slat", blade)
                half.patch("hood_slat", [(x - 5, y, z - 2) for x, y, z in blade[::-1]])
    for end, foot in ((FIRST, FIRST - 290), (CLOSED_END, CLOSED_END + 640)):
        slope = [(0, foot, DECK), (FOOT[0] - 30, foot, DECK), (edge, end, LOUVRE_TOP[1]), (0, end, top)]
        cheek = [(FOOT[0] - 30, foot, DECK), (FOOT[0], end, DECK), (edge, end, LOUVRE_TOP[1])]
        half.patch(GREY, slope if foot < end else slope[::-1])
        half.patch(GREY, cheek if foot < end else cheek[::-1])
    mesh.add(half).add(half.mirrored())
    if level:
        return
    for y in (-900, 300, 1400):
        tube(mesh, WORKS, [(0, y + 26 * math.cos(math.radians(a)), LOUVRE_TOP[1] + 22 + 26 * math.sin(math.radians(a))) for a in range(-50, 231, 56)], 7, 6, 1)
    if not detail_shapes.is_lean:
        for x in (-300, 300):
            bolts(mesh, "galvanised", [(x, y, LOUVRE_TOP[1]) for y in range(-1300, 1600, 290)], UP, 15, 5, washer=False)


def bus_bar(mesh, points, radius):
    """Copper bar that bends at its supports."""
    tube(mesh, "copper_bar", points, radius, 8, 1 if detail_shapes.is_lean else 3)


def prism_between(first, second):
    return [first[::-1], second, *([first[k], first[(k + 1) % 4], second[(k + 1) % 4], second[k]] for k in range(4))]


def high_voltage(mesh, is_far):
    """Bar from one pantograph to the other along the right side, its small insulators, and the breaker over cab 2."""
    x, height = -590, DECK + 365
    spots = (-3270, -2280, -200, 1840, 2280)
    for y in spots:
        insulator(mesh, x, y, DECK, height - 20, 66, 2, material="insulator_pale", level=int(is_far))
        if not is_far:
            chamfered_box(mesh, WORKS, (x - 26, x + 26), (y - 26, y + 26), (height - 22, height + 24), 4)
    bus_bar(mesh, [(x, -3300, height), (x, -1000, height), (x, 1000, height), (x, 2290, height)], 13)
    for sign, start in ((-1, -3270), (1, 2280)):
        bus_bar(mesh, [(x, start, height), (-780, sign * 4620, DECK + 560)], 13)
        insulator(mesh, -780, sign * 4690, DECK, DECK + 480, 78, 6, level=int(is_far))
        chamfered_box(mesh, WORKS, (-830, -730), sorted((sign * 4620, sign * 4760)), (DECK + 480, DECK + 620), 12)
        bus_bar(mesh, [(-740, sign * 4690, DECK + 540), (-520, sign * 4600, DECK + 480), (-300, sign * 4520, pantographs.HINGE[1] - 60)], 12)
    if is_far:
        return
    # Breaker: a case on two insulators, its blow-out box and its drive.
    for y in (3340, 3760):
        insulator(mesh, 560, y, DECK, DECK + 230, 84, 4)
    chamfered_box(mesh, WORKS, (380, 760), (3200, 3900), (DECK + 230, DECK + 420), 14)
    chamfered_box(mesh, "roof_steel", (430, 710), (3260, 3600), (DECK + 420, DECK + 560), 10)
    bus_bar(mesh, [(420, 3880, DECK + 330), (200, 4020, DECK + 400), (60, 4080, pantographs.HINGE[1] - 90)], 12)
    # Lightning arrester and the cable that goes down.
    insulator(mesh, 760, 2980, DECK, DECK + 420, 74, 6)
    bus_bar(mesh, [(760, 2980, DECK + 430), (720, 3120, DECK + 470), (620, 3260, DECK + 380)], 11)
    insulator(mesh, 720, -3000, DECK, DECK + 380, 80, 5)
    bus_bar(mesh, [(720, -3000, DECK + 392), (620, -3300, DECK + 420), (420, -3800, DECK + 380), (200, -4060, pantographs.HINGE[1] - 90)], 12)
    # Cases beside the pantographs.
    for sign, x0, x1 in ((1, 420, 800), (-1, -820, -380)):
        chamfered_box(mesh, WORKS, (x0, x1), sorted((sign * 5840, sign * 5440)), (DECK, DECK + 250), 10)
    # Bent bars that keep people away from the line.
    for y in (3000, 3260):
        tube(mesh, WORKS, [(-1160, y, DECK), (-1160, y, DECK + 300), (-1130, y, DECK + 340), (-860, y, DECK + 340), (-830, y, DECK + 300), (-830, y, DECK)], 13, 7, 2)
    for side in SIDES:
        tube(mesh, "galvanised", [(side * 1190, -5800, DECK + 22), (side * 1196, 0, DECK + 26), (side * 1190, 5800, DECK + 22)], 11, 6, 1)


def equipment(level):
    """Everything fixed: the arms of the pantographs are apart."""
    mesh = FacetMesh()
    deck(mesh, level)
    hood(mesh, level)
    high_voltage(mesh, level > 0)
    if level < 2:
        foot = pantographs.base(level)
        mesh.add(foot).add(foot.half_turned())
    return mesh
