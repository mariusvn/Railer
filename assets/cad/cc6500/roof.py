"""Equipment of the roof: pantographs AM 18 B, covers of the motors, lightning arresters, and the large vent of the resistors.

`roof_half` is turned by half a turn for the rear. `roof_middle` is not the same at both ends.
"""

from ..z27500.detail_shapes import loft, shifted
from .shell import *

PAINT, METAL, PORCELAIN = "roof_slate", "gear_slate", "insulator_brown"
VENT_FIRST, VENT_LAST = -1790, 2690


def insulator(mesh, x, y, bottom, top, radius=92, sheds=3, level=0):
    height = top - bottom
    if level:
        spindle(mesh, PORCELAIN, (x, y, bottom), (x, y, top), [(0, radius * 0.7), (height, radius * 0.7)], 8)
        return
    profile, pitch = [(0, radius * 0.62)], height / sheds
    for k in range(sheds):
        z = k * pitch
        profile += [(z + pitch * 0.2, radius * 0.55), (z + pitch * 0.45, radius), (z + pitch * 0.62, radius * 0.96), (z + pitch * 0.9, radius * 0.55)] if not detail_shapes.is_lean else [(z + pitch * 0.2, radius * 0.55), (z + pitch * 0.5, radius), (z + pitch * 0.9, radius * 0.55)]
    spindle(mesh, PORCELAIN, (x, y, bottom), (x, y, top), [*profile, (height, radius * 0.5)], 16)


def frustum(mesh, paint, low, high, bottom, top, has_top=True):
    """Box with slanted sides: (x0, x1, y0, y1) at both heights."""
    ring = lambda box, z: [(box[0], box[2], z), (box[1], box[2], z), (box[1], box[3], z), (box[0], box[3], z)]
    a, b = ring(low, bottom), ring(high, top)
    for k in range(4):
        j = (k + 1) % 4
        mesh.patch(paint, [a[k], a[j], b[j], b[k]])
    if has_top:
        mesh.polygon(paint, b)


def motor_cover(mesh, level):
    """Cover of the outlets of the traction motor, open at its sides, in front of the pantograph."""
    base = 3660
    low, high = (-1120, 1120, -7200, -6240), (-1060, 1060, -7108, -6262)
    frustum(mesh, PAINT, low, high, base, 3922)
    if level:
        return
    for side in SIDES:
        at = lambda y, z, depth=0, side=side: (side * (1120 - 60 * (z - base) / 262 - depth), y, z)
        face = Face(at, side < 0)
        face.sheet(mesh, SHADOW, line(-7080, -6330, 3745, 3862), depth=-1.5)
        face.box(mesh, PAINT, (-7110, -6300), (3862, 3876), 46, 0)
    if not detail_shapes.is_lean:
        for x in (-430, 430):
            mesh.box(PAINT, (x - 100, x + 100), (-6790, -6620), (3922, 3926), without=("bottom",))
            bolts(mesh, "dirty_steel", [(x + a, -6705 + b, 3926) for a in (-80, 80) for b in (-66, 66)], (0, 0, 1), 26, 12)


def pantograph_base(mesh, level):
    """Frame on three insulators, raising springs and the air drive with its bellows."""
    y, z = PANTOGRAPH_HINGE
    roof = roof_height(0) - 6
    for x in (-470, 470):
        mesh.box(METAL, (x - 110, x + 110), (-5290, -5110), (roof_height(x) - 12, 3880), without=("bottom",))
        insulator(mesh, x, -5200, 3880, 3992, 96, 2, level)
    mesh.box(METAL, (-105, 105), (-6190, -5700), (roof, 3930), without=("bottom",))
    insulator(mesh, 0, -5775, 3930, 4040, 104, 2, level)
    if level == 2:
        return
    sides = 10 if level == 0 else 5
    for side in SIDES:
        rod(mesh, METAL, (side * 470, -5200, 4010), (side * 220, y, z), 30, sides)
        rod(mesh, METAL, (side * 220, y, z), (side * 36, -5775, 4056), 26, sides)
    rod(mesh, METAL, (-500, -5200, 4010), (500, -5200, 4010), 28, sides)
    if level:
        return
    chamfered_box(mesh, METAL, (-70, 70), (-5840, -5710), (4036, 4070), 6)
    for side in SIDES:
        cheek = [(y - 100, z - 64), (y + 86, z - 64), (y + 60, z + 62), (y - 60, z + 62)]
        mesh.prism(METAL, "x", cheek, across(side, 214, 240))
        ribs = [(9 * k, 44 if k % 2 else 32) for k in range(40)] if not detail_shapes.is_lean else [(0, 41), (360, 41)]
        spindle(mesh, "spring_steel", (side * 128, y - 70, z + 74), (side * 128, y - 440, z + 60), ribs, 11)
        rod(mesh, "galvanised", (side * 128, y - 20, z + 74), (side * 128, y - 500, z + 58), 10, 6)
        # Rests of the head.
        for shift in (-5520, -5770):
            rod(mesh, METAL, (side * 330, shift, roof_height(330)), (side * 330, shift, 4170), 17, 7)
            chamfered_box(mesh, METAL, (side * 330 - 50, side * 330 + 50), (shift - 44, shift + 44), (4170, 4196), 5)
    # Air drive on its own feet, its bellows and its insulated rod.
    x = -470
    start, end = (x, -3690, 3900), (x, -4080, 3948)
    chamfered_box(mesh, METAL, (x - 104, x + 104), (-4075, -3700), (3846, 3990), 14)
    for shift in (-4010, -3770):
        mesh.box(METAL, (x - 86, x + 86), (shift - 20, shift + 20), (3690, 3850), without=("top", "bottom"))
    bellows = [v for k in range(5) for v in ((20 * k, 52), (20 * k + 10, 74))] + [(104, 46)]
    spindle(mesh, "insulator_brown", end, (x, -4200, 3966), bellows if not detail_shapes.is_lean else [(0, 62), (104, 62)], 12)
    spindle(mesh, PORCELAIN, (x, -4190, 3964), (x, -4480, 3996), [(0, 24), (20, 44), (70, 56), (180, 56), (240, 40), (290, 18)], 12)
    rod(mesh, "galvanised", (x, -4470, 3995), (x + 150, y + 90, z + 40), 15, 7)
    rod(mesh, METAL, (x + 150, y + 90, z + 40), (x + 200, y, z), 24, 7)
    tube(mesh, "galvanised", [(x - 60, -3700, 3890), (x - 90, -3620, 3860), (x - 90, -3560, 3740)], 11, 6, 3)
    del start


def arrester(mesh, level):
    """Lightning arrester in its round case, beside the arms."""
    x, y, foot = 560, -4610, roof_height(560) - 8
    spindle(mesh, METAL, (x, y, foot), (x, y, 4064), [(0, 228), (100, 228), (102, 222), (4050 - foot, 222), (4050 - foot, 238), (4064 - foot, 238)] if level == 0 else [(0, 225), (4064 - foot, 225)], 22 if level == 0 else 10)
    if level:
        return
    spindle(mesh, "white_insulator", (x - 120, y - 210, 3930), (x - 190, y - 390, 3950), [(0, 40), (30, 56), (60, 40), (90, 56), (120, 40), (150, 52), (180, 26)], 10)
    tube(mesh, "galvanised", [(x - 190, y - 390, 3950), (x - 240, y - 470, 3980), (x - 290, y - 590, 4010)], 11, 6, 3)


def roof_line(mesh, level):
    """Bare bar at 1,500 V between both pantographs, along the right of the vent, on its three insulators."""
    x, z = -985, 3900
    for y in (-2580, 470, 3240):
        insulator(mesh, x, y, roof_height(x) - 8, z - 24, 84, 2, level)
        if level == 0:
            spindle(mesh, "galvanised", (x, y, z - 26), (x, y, z + 20), [(0, 62), (18, 62), (22, 30), (46, 30)], 10)
    path = [(-520, -5060, 4030), (-620, -4700, 4024), (x, -2580, z), (x, 470, z), (x, 3240, z), (-620, 4700, 4024), (-520, 5060, 4030)]
    for a, b in zip(path, path[1:]):
        rod(mesh, METAL, a, b, 17, 7 if level == 0 else 4)


def guard_rails(mesh):
    """Two hoops between the vent and the front pantograph."""
    for first, last in ((-2030, -1780), (-2590, -2440)):
        foot = roof_height(520) - 6
        bent_tube(mesh, METAL, [(-520, first, foot), (-520, first, 4130), (-520, last, 4130), (-520, last, foot)], 13, 60, 7)


def roof_half(level):
    mesh = FacetMesh()
    motor_cover(mesh, level)
    pantograph_base(mesh, level)
    arrester(mesh, level)
    return mesh


def vent(mesh, level):
    """Vent of the starting and braking resistors: slatted slopes under a wide cover."""
    first, last = VENT_FIRST, VENT_LAST
    low = (-930, 930, first, last)
    high = (-780, 780, first + 200, last - 200)
    cover_low, cover_high = (-805, 805, first + 176, last - 176), (-230, 230, first + 420, last - 420)
    foot, head, top = 3690, 4160, 4296
    frustum(mesh, "resistor_dark" if level == 0 else "gear_slate", low if level else (-905, 905, first + 25, last - 25), high if level else (-755, 755, first + 225, last - 225), foot, head, False)
    frustum(mesh, PAINT, cover_low, cover_high, head, top)
    if level:
        return
    # Underside of the cover.
    mesh.polygon(SHADOW, [(cover_low[0], cover_low[2], head), (cover_low[0], cover_low[3], head), (cover_low[1], cover_low[3], head), (cover_low[1], cover_low[2], head)])
    at = lambda side: lambda y, share, out=0: (side * (930 - 150 * share + out), y, foot + (head - foot) * share)
    bays = 6
    for side in SIDES:
        place = at(side)
        edge = lambda share: (first + 200 * share, last - 200 * share)
        for bay in range(bays + 1):
            # Uprights, which lean at both ends.
            ends = []
            for share in (0.0, 1.0):
                y0, y1 = edge(share)
                y = y0 + (y1 - y0) * bay / bays
                ends.append([place(y + a, share, b) for a, b in ((-16, -22), (16, -22), (16, 8), (-16, 8))])
            loft(mesh, PAINT, ends)
        count = 9
        for k in range(count):
            share = 0.16 + 0.82 * k / count
            y0, y1 = edge(share)
            a, b, c, d = place(y0, share, 6), place(y1, share, 6), place(y1, share + 0.07, -18), place(y0, share + 0.07, -18)
            outward(mesh, PAINT, [a, b, c, d], (0, 400, 3600))
            outward(mesh, PAINT, [(x - side * 2, y, z - 1) for x, y, z in (a, b, c, d)], (side * 3000, 400, 4600))
        rail = [place(edge(0.07)[0], 0.0, 10), place(edge(0.07)[1], 0.0, 10), place(edge(0.07)[1], 0.15, 10), place(edge(0.07)[0], 0.15, 10)]
        outward(mesh, PAINT, rail, (0, 400, 3600))
    for y, inner, way in ((first, first + 200, -1), (last, last - 200, 1)):
        outward(mesh, PAINT, [(-930, y, foot), (930, y, foot), (780, inner, head), (-780, inner, head)], (0, 400, 3800))
        if not detail_shapes.is_lean:
            for x in (-520, 0, 520):
                mesh.prism(PAINT, "y", [(x - 12, foot), (x + 12, foot), (x + 10, head), (x - 10, head)], sorted((y + way * 2, inner)))
    if not detail_shapes.is_lean:
        for y in (first + 620, 450, last - 620):
            mesh.prism(PAINT, "y", [(-790, head), (-230, top), (230, top), (790, head), (790, head + 8), (230, top + 8), (-230, top + 8), (-790, head + 8)], (y - 22, y + 22))
            bolts(mesh, "dirty_steel", [(x, y, top + 8) for x in (-180, 180)], (0, 0, 1), 20, 8, washer=False)


def roof_middle(level):
    """Vent, and what only cab 2 has: the aerial of the radio and the second arrester."""
    mesh = FacetMesh()
    vent(mesh, level)
    if level == 2:
        return mesh
    roof_line(mesh, level)
    # Square case of the arrester on the cover of motor 2, with its insulator.
    mesh.box(METAL, (300, 760), (6290, 6640), (3960, 4096), without=("bottom",))
    mesh.box(METAL, (280, 780), (6270, 6660), (4096, 4114))
    mesh.box(METAL, (330, 730), (6330, 6600), (3918, 3960), without=("bottom", "top"))
    if level:
        return mesh
    spindle(mesh, "white_insulator", (530, 6290, 4020), (530, 6110, 4010), [(0, 36), (30, 54), (60, 36), (90, 54), (120, 36), (150, 50), (180, 24)], 10)
    tube(mesh, "galvanised", [(530, 6110, 4010), (480, 6000, 4040), (380, 5800, 4050), (200, 5400, 4050)], 10, 6, 3)
    guard_rails(mesh)
    z = roof_height(0, 7560)
    spindle(mesh, METAL, (0, 7560, z - 4), (0, 7560, z + 262), [(0, 62), (10, 62), (14, 32), (250, 26), (266, 10)], 10)
    chamfered_box(mesh, METAL, (420, 620), (7960, 8200), (roof_height(520, 8080) - 8, roof_height(520, 8080) + 92), 8)
    return mesh


def lower_arm(level):
    """Origin: the shaft of the frame."""
    mesh = FacetMesh()
    y, z = elbow_offset()
    if level == 2:
        mesh.bar(METAL, [(0, 0, 0), (0, y, z)], 90, 3)
        return mesh
    spindle(mesh, METAL, (-215, 0, 0), (215, 0, 0), [(0, 44), (6, 54), (424, 54), (430, 44)], 14)
    length = math.hypot(y, z)
    spindle(mesh, METAL, (0, 0, 0), (0, y, z), [(0, 64), (160, 56), (length - 140, 42), (length - 40, 52), (length, 52)], 12)
    if level:
        return mesh
    for side in SIDES:
        mesh.prism(METAL, "z", [(side * 200, 22), (side * 38, 260), (side * 22, 260), (side * 22, 22)], (-8, 8))
    near, far = (86, -70, -56), (86, y + 58, z - 50)
    rod(mesh, "galvanised", near, far, 14, 8)
    for point in (near, far):
        spindle(mesh, METAL, shifted(point, (1, 0, 0), -20), shifted(point, (1, 0, 0), 20), [(0, 28), (40, 28)], 10)
    spindle(mesh, METAL, (-150, y, z), (150, y, z), [(0, 40), (4, 48), (296, 48), (300, 40)], 12)
    return mesh


def upper_arm(level):
    """Two tubes that open towards the head, crossed by two others, with the hoop between them."""
    mesh = FacetMesh()
    y, z = head_offset()
    if level == 2:
        mesh.bar(METAL, [(0, 0, 0), (0, y, z)], 60, 3)
        return mesh
    at = lambda x, share, lift=0: (x, y * share, z * share + lift)
    sides = 8 if level == 0 else 4
    for side in SIDES:
        rod(mesh, METAL, at(side * 104, 0), at(side * 262, 1), 19, sides)
        spindle(mesh, METAL, at(side * 76, 0), at(side * 132, 0), [(0, 50), (56, 50)], 12)
        if level == 0:
            rod(mesh, METAL, at(side * 262, 0.97), at(side * 30, 0.44), 13, sides)
            rod(mesh, METAL, at(side * 30, 0.44), at(side * 104, 0.02), 13, sides)
            spindle(mesh, "galvanised", at(side * 250, 1), at(side * 336, 1), [(0, 30), (26, 30), (30, 22), (86, 22)], 10)
    rod(mesh, METAL, at(-300, 1), at(300, 1), 17, sides)
    if level == 0:
        tube(mesh, METAL, [at(-170, 0.42, 0), at(-130, 0.42, 48), at(0, 0.42, 76), at(130, 0.42, 48), at(170, 0.42, 0)], 13, 7, 3)
        rod(mesh, "galvanised", at(0, 0.02, 50), at(0, 0.98, 30), 9, 7)
    return mesh


def pantograph_head(level):
    """Two bows with four strips: steel inside, copper outside. 1.96 m wide."""
    mesh = FacetMesh()
    top = HEAD_HEIGHT
    if level == 2:
        for y in (-125, 125):
            mesh.box("collector_copper", (-620, 620), (y - 70, y + 70), (top - 40, top))
        return mesh
    for y in (-125, 125):
        for shift, paint in ((-44, "collector_copper" if y < 0 else "bare_steel"), (44, "collector_copper" if y > 0 else "bare_steel")):
            strip = [(y + shift - 28, top - 22), (y + shift + 28, top - 22), (y + shift + 24, top), (y + shift - 24, top)]
            for a, b in ((-490, -166), (-162, 162), (166, 490)) if not detail_shapes.is_lean else ((-490, 490),):
                mesh.prism(paint, "x", strip, (a, b))
            path = [(480, top - 14), (620, top - 22), (760, top - 62), (880, top - 140), (980, top - 268)]
            for side in SIDES:
                tube(mesh, METAL, [(side * x, y + shift * (1 - 0.3 * k / 4), z) for k, (x, z) in enumerate(path)], 12, 6 if level == 0 else 4, 2 if level == 0 else 1)
        pan = [(y - 76, top - 52), (y + 76, top - 52), (y + 80, top - 22), (y - 80, top - 22)]
        mesh.prism(METAL, "x", pan, (-520, 520))
    if level:
        return mesh
    for side in SIDES:
        x = side * 330
        tube(mesh, METAL, [(x, -125, top - 60), (x, -70, 18), (x, 0, 0), (x, 70, 18), (x, 125, top - 60)], 12, 7, 3)
        spindle(mesh, METAL, (x - 26, 0, 0), (x + 26, 0, 0), [(0, 30), (52, 30)], 10)
        for y in (-125, 125):
            spindle(mesh, "spring_steel", (x, y, top - 92), (x, y, top - 48), [(0, 24), (44, 24)], 9)
    return mesh
