"""Front half of the middle of the body, from the cab joint to the middle of the locomotive.

The rear half is the same one turned by half a turn. The left side is modelled, then mirrored.
"""

import math

from shapely.geometry import Polygon

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolt, bolts, chamfered_box, rod, spindle, tube
from .bent_tube import bent_tube
from .locomotive_dimensions import *
from .sheets import ROWS, Sheet, rectangle, reveal, rounded, seam

OUT = (1, 0, 0)
LONG_GRILLE = rectangle(-2665, 1, 2282, 3292)
SHORT_GRILLE = rectangle(-5868, -3730, 2282, 3292)
RECESS = rectangle(-3718, -2746, 1150, 3252)
RECESS_DEPTH = 42
DOOR = (-3449, -2965, 1527, 3232)
STEP = rectangle(-3449, -2965, 1168, 1338)
RAILS = (-3596, -2834)
JACKING_HATCH = (-2152, -1965, 1294, 1528)
SLAT_PITCH = 40


def chamfered_door(margin=0):
    first, last, low, high = DOOR
    first, last, low, high = first + margin, last - margin, low + margin, high - margin
    cut = 120 - margin * 0.4
    return Polygon([(first, low), (last, low), (last, high - 230), (last - cut, high), (first + cut, high), (first, high - 230)])


def inwards(depth):
    return lambda y, z, extra=0: side(y, z, depth + extra)


def slats(mesh, level, shape, depth, pitch=SLAT_PITCH, material="louvre_paint", place=side):
    """Upright pressed blades: a flat, a slanted side, and a dark gap."""
    first, low, last, high = shape.bounds
    if level == 2:
        Sheet(material, shape).build(mesh, lambda y, z: place(y, z, depth * 0.4), ROWS)
        return
    pitch = pitch * (3 if level else 1)
    count = max(1, round((last - first) / pitch))
    pitch = (last - first) / count
    profile = [(0, 0), (0.6, 0), (0.7, 1), (0.96, 1), (1, 0)] if not level else [(0, 0.2), (0.3, 0), (0.6, 0.9), (1, 0.2)]
    ring = list(shape.exterior.coords)

    def limits(y):
        """Heights of the opening there."""
        crossings = [a[1] + (b[1] - a[1]) * (y - a[0]) / (b[0] - a[0]) for a, b in zip(ring, ring[1:]) if abs(a[0] - b[0]) > 1e-6 and min(a[0], b[0]) - 1e-6 <= y <= max(a[0], b[0]) + 1e-6]
        return min(crossings), max(crossings)

    for index in range(count):
        start = first + index * pitch
        for (a, deep_a), (b, deep_b) in zip(profile, profile[1:]):
            ya, yb = start + a * pitch, min(last, start + b * pitch)
            (low_a, high_a), (low_b, high_b) = limits(ya), limits(yb)
            name = "louvre_shadow" if deep_a == deep_b == 1 else material
            mesh.patch(name, [place(ya, low_a, deep_a * depth), place(yb, low_b, deep_b * depth), place(yb, high_b, deep_b * depth), place(ya, high_a, deep_a * depth)])


def cap_strip(mesh, first, last, low, high, level):
    """Folded sheet above a grille, held by screws."""
    points = lambda y: [side(y, low, 0), side(y, low + 2, -14), side(y, high - 16, -14), side(y, high, 0)]
    a, b = points(first), points(last)
    for k in range(3):
        mesh.patch("paint_light_grey", [a[k], b[k], b[k + 1], a[k + 1]])
    mesh.patch("paint_light_grey", a)
    mesh.patch("paint_light_grey", b[::-1])
    if level == 0:
        count = max(2, round((last - first) / 455))
        bolts(mesh, "galvanised", [side(first + (index + 0.5) * (last - first) / count, (low + high) / 2, -14) for index in range(count)], OUT, 22, 6, washer=False)


def grille(mesh, shape, level, is_open_end=False):
    first, low, last, high = shape.bounds
    last = min(last, 0)
    opening = rectangle(first, last, low, high)
    if level < 2:
        reveal(mesh, "paint_dark_grey", rectangle(first, last + (60 if is_open_end else 0), low, high), side, 45, rows=ROWS)
        # Lower frame, whose joints show on the photos.
        for depth, (a, b) in ((-7, (low - 8, low + 26)),):
            mesh.patch("paint_dark_grey", [side(first, a, depth), side(last, a, depth), side(last, b, depth), side(first, b, depth)])
            mesh.patch("paint_dark_grey", [side(first, b, depth), side(last, b, depth), side(last, b, 30), side(first, b, 30)])
            mesh.patch("paint_dark_grey", [side(first, a, 0), side(last, a, 0), side(last, a, depth), side(first, a, depth)])
    slats(mesh, level, opening, 36)
    cap_strip(mesh, first - 6, last, high - 6, CAP + 6, level)


def door(mesh, level):
    """Door to the machine room, in a recess between two long handrails."""
    recess = inwards(RECESS_DEPTH)
    reveal(mesh, "paint_light_grey", RECESS, side, RECESS_DEPTH, rows=ROWS)
    leaf, seal = chamfered_door(34), chamfered_door()
    first, last, low, high = DOOR
    upper = Polygon([(first + 62, 2125), (last - 62, 2125), (last - 62, high - 246), (last - 166, high - 66), (first + 166, high - 66), (first + 62, high - 246)])
    lower = rectangle(first + 62, last - 62, 1640, 2085)
    grooves = [rectangle(y - 42, y + 42, 1172, 3170) for y in RAILS]
    back = Sheet("paint_light_grey", RECESS).paint("paint_dark_grey", rectangle(-4000, 0, BAND, 3400))
    back.paint("door_seal", seal).paint("paint_dark_grey", leaf).paint("paint_light_grey", leaf.intersection(rectangle(-4000, 0, 0, BAND)))
    back.cut(upper, lower, STEP, *(grooves if level == 0 else ()))
    back.build(mesh, recess, ROWS)
    for opening in (upper, lower):
        if level < 2:
            reveal(mesh, "paint_dark_grey", opening, recess, 24, rows=ROWS)
        slats(mesh, level, opening, 22, 36, place=recess)
    reveal(mesh, "paint_light_grey", STEP, recess, 170)
    first_step, low_step, last_step, high_step = STEP.bounds
    mesh.patch("louvre_shadow", [side(y, z, RECESS_DEPTH + 170) for y, z in ((first_step, low_step), (last_step, low_step), (last_step, high_step), (first_step, high_step))])
    if level == 2:
        return
    # Tread of the step, sill and handle.
    x = half_width(1180) - RECESS_DEPTH
    chamfered_box(mesh, "step_steel", (x - 160, x + 2), (first_step + 4, last_step - 4), (low_step + 6, low_step + 22), 3)
    if level == 0 and not detail_shapes.is_lean:
        for index in range(12):
            y = first_step + 24 + index * (last_step - first_step - 48) / 11
            mesh.box("galvanised", (x - 150, x), (y - 3, y + 3), (low_step + 22, low_step + 28), without=("bottom",))
    x = half_width(1510) - RECESS_DEPTH
    chamfered_box(mesh, "horn_aluminium", (x, x + 26), (first - 8, last + 8), (low - 34, low - 8), 5)
    rod(mesh, "horn_aluminium", side(last - 70, 1592, RECESS_DEPTH), side(last - 70, 1592, RECESS_DEPTH - 34), 15, 12)
    tube(mesh, "horn_aluminium", [side(last - 70, 1592, RECESS_DEPTH - 30), side(last - 110, 1590, RECESS_DEPTH - 34), side(last - 178, 1580, RECESS_DEPTH - 30)], 9, 8, 3)
    if level == 0 and not detail_shapes.is_lean:
        for y in (first + 30, last - 30):
            for z in (1760, 2420, 2900):
                spindle(mesh, "paint_dark_grey", side(y, z, RECESS_DEPTH), side(y, z + 90, RECESS_DEPTH), [(0, 9), (90, 9)], 8)
    for groove, y in zip(grooves, RAILS):
        if level == 0:
            reveal(mesh, "paint_dark_grey", groove, recess, 26, rows=ROWS)
            Sheet("paint_dark_grey", groove).build(mesh, inwards(RECESS_DEPTH + 26), ROWS)
        handrail(mesh, [(y, 1196), (y, 3150)], RECESS_DEPTH + (26 if level == 0 else 0), "conduit", 62, level)


def handrail(mesh, ends, depth, material="step_steel", reach=44, level=0, radius=16):
    """Bent bar on two plates, along a side."""
    (y0, z0), (y1, z1) = ends
    along = math.dist(*ends)
    dy, dz = (y1 - y0) / along, (z1 - z0) / along
    at = lambda distance, out: side(y0 + dy * distance, z0 + dz * distance, depth - out)
    bends = [at(along * (row - z0) / (z1 - z0), reach) for row in ROWS if z0 < row < z1]
    bent_tube(mesh, material, [at(28, 2), at(28, reach), *bends, at(along - 28, reach), at(along - 28, 2)], radius, 44, 12)
    for distance in (28, along - 28):
        x, y, z = at(distance, 0)
        half_y, half_z = (52, 40) if abs(dy) > abs(dz) else (34, 44)
        chamfered_box(mesh, "horn_aluminium", (x - 3, x + 9), (y - half_y, y + half_y), (z - half_z, z + half_z), 3)
        for a, b in ((-1, -1), (-1, 1), (1, -1), (1, 1)):
            bolt(mesh, "galvanised", (x + 9, y + a * half_y * 0.72, z + b * half_z * 0.66), OUT, 15, 7, washer=False)


def small_hatch(mesh, first, last, low, high, level, place=side):
    """Cover with a sunken handle, a hinge at the top and a lock."""
    seam(mesh, place, [(first, low), (last, low), (last, high), (first, high)], 9, is_closed=True)
    if level or detail_shapes.is_lean:
        return
    middle, height = (first + last) / 2, (low + high) / 2
    grip = rounded(rectangle(middle - 58, middle + 58, height - 22, height + 8), 10)
    Sheet("body_seam", grip).build(mesh, lambda y, z: place(y, z, -1.2), ROWS)
    chamfered_box(mesh, "paint_light_grey", (half_width(height) - 2, half_width(height) + 9), (middle - 50, middle + 56), (height + 2, height + 12), 2)
    spindle(mesh, "body_seam", place(middle, low + 26, 0), place(middle, low + 26, -3), [(0, 9), (3, 9)], 12, is_open=True)
    for y in (first + 30, last - 30):
        rod(mesh, "paint_light_grey", place(y - 18, high - 4, -2), place(y + 18, high - 4, -2), 5, 6)


def gutter(mesh, first, last):
    """Long joint of the roof edge, with its drip."""
    a, b = [(side(y, GUTTER - 5, 0), side(y, GUTTER - 3, -9), side(y, GUTTER + 5, -9), side(y, GUTTER + 6, 0)) for y in (first, last)]
    for k in range(3):
        mesh.patch("body_seam" if k == 0 else "paint_orange", [a[k], b[k], b[k + 1], a[k + 1]])


def skirt_box(mesh, level):
    """Front half of the equipment box between the bogies, and the air tank below it."""
    x, back = 1392, 900
    outline = Polygon([(-2435, 750), (0, 750), (0, 1056), (-2570, 1056)])
    window = rounded(rectangle(-1998, -1789, 818, 890), 8)
    sheet = Sheet("skirt_blue_grey", outline)
    if level == 0:
        sheet.cut(window)
        reveal(mesh, "louvre_shadow", window, lambda y, z, depth=0: (x - depth, y, z), 90)
        mesh.box("louvre_shadow", (x - 92, x - 90), (-2010, -1780), (810, 900))
        for y, colour in ((-1945, "label_red"), (-1845, "horn_aluminium")):
            spindle(mesh, colour, (x - 90, y, 850), (x - 30, y, 850), [(0, 20), (40, 20), (44, 28), (60, 28)], 12)
    sheet.build(mesh, lambda y, z: (x, y, z))
    mesh.patch("skirt_blue_grey", [(x, -2570, 1056), (x, 0, 1056), (x - 60, 0, 1090), (x - 60, -2570, 1090)])
    mesh.patch("skirt_blue_grey", [(back, -2435, 750), (back, 0, 750), (x, 0, 750), (x, -2435, 750)])
    mesh.patch("skirt_blue_grey", [(back, -2570, 1056), (back, -2435, 750), (x, -2435, 750), (x, -2570, 1056)])
    if level == 0:
        seam(mesh, lambda y, z, depth=0: (x - depth, y, z), [(-846, 752), (-846, 1056)], 9)
        spots = [(y, z) for y in (-2440, -1560, -930, -760, -140) for z in (830, 975)]
        bolts(mesh, "galvanised", [(x, y, z) for y, z in spots], OUT, 22, 7, washer=False)
        if not detail_shapes.is_lean:
            chamfered_box(mesh, "marking_white", (x, x + 2), (-1990, -1930), (900, 918), 0.6)
            chamfered_box(mesh, "marking_white", (x, x + 2), (-1860, -1810), (900, 918), 0.6)


def underframe(mesh, level):
    """Longitudinal beams and floor, dark parts seen between the bogies."""
    mesh.box("locomotive_lining", (-1380, 1380), (CAB_JOINT, 0), (1085, 1094))
    for sign in (-1, 1):
        mesh.box("underframe_works", (sign * 760, sign * 900), (CAB_JOINT, 0), (960, 1088))
    if level == 2:
        return
    # Transformer between the bogies, in its tank.
    chamfered_box(mesh, "underframe_works", (-820, 820), (-2100, 0), (330, 1085), 20)
    for index in range(7):
        y = -1960 + index * 300
        for sign in (-1, 1):
            chamfered_box(mesh, "underframe_works", sorted((sign * 818, sign * 850)), (y - 14, y + 14), (380, 1040), 4)
    if level == 0:
        for sign in (-1, 1):
            for index in range(3):
                z = 960 - index * 46
                tube(mesh, "conduit", [(sign * 930, CAB_JOINT + 200, z), (sign * 940, -4400, z + 8), (sign * 935, -3000, z), (sign * 930, -2300, z - 6)], 18, 7, 3)
        bolts(mesh, "galvanised", [(side_x, y, 348) for side_x in (-700, 0, 700) for y in (-2000, -1200, -400)], (0, 0, -1), 34, 16)


def tank(mesh, level):
    """Main reservoirs, whole: they are not cut in the middle."""
    for sign in (-1, 1):
        ends = [(0, 40), (30, 86), (70, 112), (130, 122)]
        profile = ends + [(3340 - along, radius) for along, radius in reversed(ends)]
        spindle(mesh, "underframe_works", (sign * 1120, -1670, 605), (sign * 1120, 1670, 605), profile, 24)
        if level:
            continue
        for y in (-1000, -330, 330, 1000):
            spindle(mesh, "galvanised", (sign * 1120, y - 22, 605), (sign * 1120, y + 22, 605), [(0, 126), (44, 126)], 24)
            chamfered_box(mesh, "galvanised", sorted((sign * 1000, sign * 1240)), (y - 20, y + 20), (720, 752), 3)
        spindle(mesh, "brass", (sign * 1120, 700, 486), (sign * 1120, 700, 440), [(0, 16), (24, 16), (28, 9), (46, 9)], 8)


def left_side(level):
    mesh = FacetMesh()
    outline = Polygon([(CAB_JOINT, BODY_BOTTOM), (0, BODY_BOTTOM), (0, ROOF_EDGE), (CAB_JOINT, ROOF_EDGE)])
    if level == 2:
        skin = Sheet("paint_light_grey", outline).paint("paint_dark_grey", rectangle(-9000, 9, BAND, CAP)).paint("paint_orange", rectangle(-9000, 9, CAP, 4000))
        for shape in (LONG_GRILLE, SHORT_GRILLE, chamfered_door()):
            skin.paint("louvre_paint", shape)
        skin.build(mesh, side, ROWS)
        return mesh
    skin = Sheet("paint_light_grey", outline).paint("paint_dark_grey", rectangle(-9000, 9, BAND, CAP)).paint("paint_orange", rectangle(-9000, 9, CAP, 4000))
    skin.cut(LONG_GRILLE, SHORT_GRILLE, RECESS).build(mesh, side, ROWS)
    grille(mesh, LONG_GRILLE, level, is_open_end=True)
    grille(mesh, SHORT_GRILLE, level)
    door(mesh, level)
    small_hatch(mesh, *JACKING_HATCH, level)
    gutter(mesh, CAB_JOINT, 0)
    # Lower edge of the body, folded inwards.
    mesh.patch("paint_light_grey", [side(CAB_JOINT, BODY_BOTTOM, 60), side(0, BODY_BOTTOM, 60), side(0, BODY_BOTTOM), side(CAB_JOINT, BODY_BOTTOM)])
    # Joints of the roof edge.
    seam(mesh, side, [(-RADIATOR_END + 30, GUTTER + 4), (-RADIATOR_END - 60, ROOF_EDGE)], 14)
    if level == 0 and not detail_shapes.is_lean:
        for z in (GUTTER + 40, GUTTER + 90, GUTTER + 140):
            bolts(mesh, "body_seam", [side(-RADIATOR_END - 12 - (z - GUTTER) * 0.42, z)], OUT, 14, 5, washer=False)
        # Rubber strip over each opening of the recess, and lifting marks below.
        chamfered_box(mesh, "paint_light_grey", (half_width(3275) - 4, half_width(3275) + 16), (-3722, -2742), (3255, 3282), 4)
        for y in (-4500, -2330):
            mesh.patch("number_dark", [side(y - 20, 1112, -1), side(y + 20, 1112, -1), side(y, 1140, -1)])
            mesh.patch("number_dark", [side(y - 26, 1142, -1), side(y + 26, 1142, -1), side(y + 26, 1147, -1), side(y - 26, 1147, -1)])
    return mesh


def front_half(level):
    half = left_side(level)
    skirt_box(half, level)
    mesh = FacetMesh().add(half).add(half.mirrored())
    underframe(mesh, level)
    return mesh
