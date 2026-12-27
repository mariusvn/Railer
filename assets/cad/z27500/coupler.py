"""Automatic coupler of the nose: faceplate with cone and cup, electric head above, hoses.

`y` is the distance behind the coupler face. Seen from the front, the cone is on the left, so on the
right side of the train.
"""

import math

from ..shared.facets import FacetMesh
from .detail_shapes import bolt, bolt_circle, bolts, chamfered_box, coil_spring, corrugated_hose, loft, rod, spindle, tube
from .lettering import electric_warning

STEEL, DARK, ALUMINIUM = "coupler_steel", "dirty_steel", "gutter_aluminium"
AXIS = 1020
CONE, CUP = -140, 142


def ellipse(x, y, z, across, up, sides=28):
    turns = (2 * math.pi * index / sides for index in range(sides))
    return [(x + across * math.cos(turn), y, z + up * math.sin(turn)) for turn in turns]


def face_half(mesh, x_range, centre, radius):
    """Half of the faceplate, flat, with a round hole."""
    sides = 28
    ring = ellipse(centre, 20, AXIS, radius, radius, sides)
    (x0, x1), (z0, z1) = x_range, (845, 1200)
    for index in range(sides):
        following = (index + 1) % sides

        def border(point):
            """Point of the plate edge in the same direction from the middle of the hole."""
            dx, dz = point[0] - centre, point[2] - AXIS
            shares = [(limit - origin) / step for origin, step, limits in ((centre, dx, (x0, x1)), (AXIS, dz, (z0, z1))) for limit in limits if step * (limit - origin) > 1e-6]
            share = min(shares)
            return (centre + dx * share, 20, AXIS + dz * share)

        a, b = border(ring[index]), border(ring[following])
        mesh.patch(STEEL, [ring[index], a, b, ring[following]])
        if abs(a[0] - b[0]) > 1 and abs(a[2] - b[2]) > 1:
            corner = (x1 if (a[0] + b[0]) / 2 > centre else x0, 20, z1 if (a[2] + b[2]) / 2 > AXIS else z0)
            mesh.patch(STEEL, [a, corner, b])


def faceplate(mesh):
    face_half(mesh, (-290, 1), CONE, 128)
    face_half(mesh, (1, 290), CUP, 128)
    mesh.box(STEEL, (-290, 290), (20.5, 70), (845, 1200), without=("front",))
    chamfered_box(mesh, STEEL, (-262, 262), (70, 200), (868, 1180), 14)
    for x in (-276, 276):
        for z in (890, 960, 1080, 1150):
            bolt(mesh, "galvanised", (x, 70, z), (0, 1, 0), 22, 12)
            bolt(mesh, "galvanised", (math.copysign(290, x), 46, z), (x, 0, 0), 20, 11)
    # Cone: a dome that narrows to an upright nose, with its slot and two grease holes.
    rings = [ellipse(CONE, *ring) for ring in ((20, AXIS, 128, 128), (8, AXIS, 126, 127), (-22, AXIS, 112, 118), (-50, AXIS, 86, 102), (-72, AXIS, 58, 84), (-86, AXIS, 34, 64), (-90, AXIS, 20, 50))]
    loft(mesh, "wheel_steel", rings, is_open=True)
    chamfered_box(mesh, STEEL, (CONE - 104, CONE - 30), (-56, 10), (AXIS - 16, AXIS + 16), 5)
    spindle(mesh, STEEL, (CONE - 86, -48, AXIS - 44), (CONE - 86, -48, AXIS + 44), [(0, 15), (88, 15)], 12)
    # Cup, with the hook plate and its pin inside.
    cup = [ellipse(CUP, y, AXIS, radius, radius) for y, radius in ((20, 128), (24, 120), (70, 112), (120, 84), (150, 50))]
    for first, second in zip(cup, cup[1:]):
        for index in range(len(first)):
            following = (index + 1) % len(first)
            mesh.patch(DARK, [first[index], first[following], second[following], second[index]])
    mesh.patch(DARK, cup[-1])
    chamfered_box(mesh, STEEL, (CUP - 92, CUP + 70), (56, 90), (AXIS - 18, AXIS + 18), 5)
    spindle(mesh, "bare_steel", (CUP - 6, 58, AXIS - 62), (CUP - 6, 58, AXIS + 62), [(0, 13), (20, 13), (22, 22), (102, 22), (104, 13), (124, 13)], 12)
    # Air ports of the brake pipe and of the main pipe.
    for x, z in ((0, 1160), (0, 882)):
        spindle(mesh, "bare_steel", (x, 24, z), (x, 8, z), [(0, 34), (12, 34), (16, 28)], 20)
        spindle(mesh, "brass", (x, 12, z), (x, 4, z), [(0, 22), (6, 22), (8, 14)], 16)
        spindle(mesh, "rubber", (x, 5, z), (x, 2.5, z), [(0, 13), (2.5, 13)], 12)
    # Gathering horn, on the side of the cone.
    horn = [(-240, 40), (-300, 28), (-470, -8), (-484, 4), (-478, 30), (-300, 78), (-240, 84)]
    mesh.prism(STEEL, "z", horn, (846, 884))


def electric_head(mesh):
    """Box of the electric contacts, its cover and the levers that push it forwards."""
    outline = [(46, 1222), (230, 1222), (230, 1432), (96, 1432), (46, 1412)]
    mesh.prism(STEEL, "x", outline, (-290, 290))
    chamfered_box(mesh, STEEL, (-298, 298), (36, 60), (1232, 1406), 7)
    chamfered_box(mesh, STEEL, (-250, 250), (88, 236), (1430, 1442), 4)
    bolts(mesh, "galvanised", [(x, y, 1442) for x in (-225, 0, 225) for y in (110, 214)], (0, 0, 1), 18, 9)
    front = lambda s, z, depth: (s, 35 + depth, z)
    electric_warning(mesh, front, 10, 1272, 84)
    for side in (-1, 1):
        arm = [(74, 1424), (112, 1430), (170, 1330), (178, 1120), (206, 1080), (196, 1060), (150, 1070), (138, 1120), (128, 1310)]
        mesh.prism(STEEL, "x", arm, sorted((side * 318, side * 332)))
        link = [(60, 1396), (120, 1360), (150, 1296), (136, 1284), (104, 1336), (52, 1372)]
        mesh.prism(STEEL, "x", link, sorted((side * 300, side * 314)))
        for y, z in ((92, 1412), (142, 1292), (178, 1090)):
            spindle(mesh, "galvanised", (side * 288, y, z), (side * 346, y, z), [(0, 15), (42, 15), (44, 22), (58, 22)], 10)
        # Rings to lift the cover, and the return springs.
        ring = [(side * 322, 60 + 46 * math.cos(t), 1448 + 26 * math.sin(t)) for t in (math.radians(a) for a in range(-30, 211, 30))]
        tube(mesh, "galvanised", ring, 6, 6, 1)
        rod(mesh, "galvanised", (side * 306, 100, 1250), (side * 306, 300, 1250), 6, 6)
        for index in range(9):
            spindle(mesh, "spring_steel", (side * 306, 130 + index * 16, 1250), (side * 306, 138 + index * 16, 1250), [(0, 12), (8, 12)], 8)
        chamfered_box(mesh, DARK, sorted((side * 180, side * 296)), (228, 330), (1240, 1330), 8)
        chamfered_box(mesh, DARK, sorted((side * 90, side * 170)), (120, 260), (1196, 1224), 6)
    spindle(mesh, STEEL, (-210, 150, 1206), (210, 150, 1206), [(0, 18), (150, 18), (152, 28), (268, 28), (270, 18), (420, 18)], 12)


def draft_gear(mesh, end):
    """Tube of the coupler, its collars, its supports and the centring cylinder."""
    profile = [(200, 128), (330, 128), (336, 110), (560, 110), (564, 134), (640, 134), (644, 112), (860, 112), (864, 146), (960, 146), (966, 124), (end, 124)]
    spindle(mesh, DARK, (0, 0, AXIS), (0, end, AXIS), profile, 24)
    for y in (602, 912):
        for x in (-1, 1):
            chamfered_box(mesh, DARK, sorted((x * 120, x * 168)), (y - 34, y + 34), (AXIS - 24, AXIS + 24), 5)
            bolt(mesh, "galvanised", (x * 144, y - 34, AXIS), (0, -1, 0), 26, 16)
    # Compressed air cylinder with its tie rods and fork.
    x, z = 262, 1010
    chamfered_box(mesh, ALUMINIUM, (x - 48, x + 48), (300, 326), (z - 48, z + 48), 5)
    chamfered_box(mesh, ALUMINIUM, (x - 48, x + 48), (470, 500), (z - 48, z + 48), 5)
    spindle(mesh, ALUMINIUM, (x, 320, z), (x, 476, z), [(0, 42), (156, 42)], 20)
    for dx in (-38, 38):
        for dz in (-38, 38):
            rod(mesh, "galvanised", (x + dx, 294, z + dz), (x + dx, 506, z + dz), 6, 6)
    rod(mesh, "bare_steel", (x, 230, z), (x, 302, z), 11, 10)
    chamfered_box(mesh, "galvanised", (x - 18, x + 18), (190, 236), (z - 22, z + 22), 5)
    spindle(mesh, "galvanised", (x, 208, z - 36), (x, 208, z + 36), [(0, 9), (72, 9)], 8)
    # Support with its springs, under the tube.
    chamfered_box(mesh, DARK, (-210, 210), (700, 790), (820, 868), 8)
    for side in (-1, 1):
        spindle(mesh, "spring_steel", (side * 150, 745, 868), (side * 150, 745, 930), [(0, 38), (62, 38)], 14)
        coil_spring(mesh, "spring_steel", (side * 235, 760), 760, 960, 34, 8, 6)
        chamfered_box(mesh, DARK, sorted((side * 205, side * 300)), (735, 785), (744, 764), 4)
        rod(mesh, DARK, (side * 235, 760, 700), (side * 235, 760, 1100), 12, 8)


def valves(mesh):
    """Isolating valves beside the faceplate, with the yellow cap and the red pull ring."""
    chamfered_box(mesh, DARK, (-392, -312), (96, 172), (870, 968), 8)
    spindle(mesh, "marking_yellow", (-352, 98, 922), (-352, 56, 922), [(0, 36), (8, 38), (12, 34), (16, 38), (20, 34), (24, 38), (28, 34), (32, 38), (40, 34)], 16)
    spindle(mesh, "brass", (-352, 134, 872), (-352, 134, 800), [(0, 30), (30, 30), (34, 22), (72, 22)], 6)
    spindle(mesh, "galvanised", (-352, 134, 966), (-352, 134, 1150), [(0, 20), (184, 20)], 12)
    chamfered_box(mesh, DARK, (-420, -322), (240, 360), (1010, 1150), 10)
    for index in range(3):
        spindle(mesh, "brass", (-420, 262 + 36 * index, 1100), (-446, 262 + 36 * index, 1100), [(0, 13), (14, 13), (16, 9), (26, 9)], 6)
    ring = [(-400, 180 + 42 * math.cos(t), 1172 + 24 * math.sin(t)) for t in (math.radians(a) for a in range(0, 361, 30))]
    tube(mesh, "label_red", ring, 5, 6, 1)
    tube(mesh, "earth_cable", [(-352, 96, 1130), (-376, 70, 1060), (-372, 74, 980), (-340, 92, 868), (-300, 120, 850)], 5, 6, 4)
    # Hand lever that uncouples, hanging below the faceplate.
    chamfered_box(mesh, DARK, (-60, 30), (40, 110), (806, 848), 6)
    tube(mesh, STEEL, [(10, 70, 824), (-70, 40, 812), (-130, 10, 788), (-150, -8, 720), (-144, -14, 620)], 17, 10, 4)


def fitting(mesh, point, towards):
    """Crimped end of a hose, with its nut."""
    spindle(mesh, "galvanised", point, towards, [(0, 26), (22, 26), (24, 33), (52, 33), (54, 27), (110, 27)], 8)


def hoses(mesh):
    for side, shift in ((1, 0), (1, 62), (-1, 30)):
        x = side * (330 + shift * 0.8)
        path = [(side * 250, 300, 1290 + shift * 0.3), (x, 420, 1320), (x + side * 50, 520, 1200), (x + side * 62, 540, 900), (x + side * 44, 600, 640 - shift * 0.8), (x + side * 40, 760, 560 - shift), (x + side * 56, 920, 660 - shift), (x + side * 76, 1010, 900), (x + side * 80, 1160, 1060)]
        corrugated_hose(mesh, "conduit", path, 33, 28, 8, depth=0.24)
        spindle(mesh, "conduit", path[0], (side * 330, 390, 1318), [(-20, 42), (26, 42), (30, 38)], 12)
        for index in (2, 5):
            x, y, z = path[index]
            chamfered_box(mesh, "rubber", (x - 38, x + 38), (y - 38, y + 38), (z - 5, z + 5), 3)
    for points, radius in (
        ([(-352, 134, 800), (-356, 150, 690), (-330, 220, 560), (-250, 380, 470), (-120, 620, 480), (40, 860, 640), (120, 1100, 860)], 27),
        ([(262, 150, 860), (276, 170, 740), (250, 250, 560), (150, 420, 470), (20, 620, 500), (-90, 840, 640), (-150, 1080, 880)], 27),
        ([(60, 160, 862), (70, 180, 700), (110, 300, 560), (210, 500, 540), (330, 760, 700), (400, 980, 940)], 22),
        ([(-420, 300, 1080), (-470, 360, 940), (-480, 480, 760), (-420, 700, 690), (-400, 940, 820), (-430, 1150, 1000)], 17),
        ([(-446, 298, 1100), (-500, 380, 1040), (-520, 560, 880), (-500, 800, 860), (-480, 1040, 1020)], 11),
    ):  # fmt: skip
        tube(mesh, "rubber", points, radius, 8, 4)
        fitting(mesh, points[0], points[1])
        fitting(mesh, points[-1], points[-2])


def coupler(level, end):
    """`end` is the back of the recess the coupler comes out of."""
    mesh = FacetMesh()
    if level == 2:
        mesh.box(STEEL, (-290, 290), (20, 260), (830, 1420))
        return mesh
    if level == 1:
        mesh.box(STEEL, (-300, 300), (40, 230), (1215, 1425))
        mesh.box(STEEL, (-290, 290), (20, 130), (845, 1200))
        mesh.turned(DARK, "y", (0, 0, AXIS), [(130, 0), (130, 120), (end, 120), (end, 0)], 10)
        mesh.turned("bare_steel", "y", (CONE, 0, AXIS), [(20, 0), (20, 128), (-50, 95), (-90, 0)], 10)
        mesh.turned("roof_dark", "y", (CUP, 0, AXIS), [(19, 0), (19, 128), (12, 128), (12, 0)], 10)
        for x0, x1 in ((-350, -120), (260, -90), (400, 440)):
            mesh.bar("rubber", [(x0, 180, 820), (x0, 260, 560), ((x0 + x1) / 2, 500, 480), (x1, 900, 700)], 60, 5)
        return mesh
    faceplate(mesh)
    electric_head(mesh)
    draft_gear(mesh, end)
    valves(mesh)
    hoses(mesh)
    bolts(mesh, "galvanised", bolt_circle((0, 640, AXIS), (0, -1, 0), 122, 8), (0, -1, 0), 22, 12)
    return mesh
