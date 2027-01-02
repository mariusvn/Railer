"""What hangs below the body: steps under the doors, hoppers of the sand and oil, cables, and the large box in the middle."""

from .shell import *

PAINT, DARK = "gear_slate", "gear_slate_dark"


def door_steps(mesh, side, level):
    """Two curved cheeks and their treads, below the door."""
    inner, outer = 1290, half_width(7750) - 8
    for d in (7512, 7992):
        outline = [(inner, 1104), (inner + 70, 1104), (outer - 40, 1010), (outer, 880), (outer, 420), (outer - 92, 420), (outer - 96, 850), (outer - 130, 940), (inner, 1000)]
        if level:
            outline = [outline[k] for k in (0, 1, 3, 4, 5, 6)]
        mesh.prism(PAINT, "y", [(side * x, z) for x, z in outline], (-d - 6, -d + 6))
    for z, x in ((848, outer - 96), (436, outer - 92)):
        mesh.box("step_zinc", across(side, x - 20, outer - 4), (-7986, -7518), (z - 14, z + 6))
        if not detail_shapes.is_lean:
            for k in range(6):
                mesh.box("step_zinc", across(side, x - 16 + 18 * k, x - 10 + 18 * k), (-7980, -7524), (z + 6, z + 11), without=("bottom",))


def hopper(mesh, side, level):
    """Collector with its funnel and its drain cock, behind the bogie."""
    x0, x1 = across(side, 920, 1400)
    low = across(side, 1060, 1260)
    top = [(x0, -3757), (x1, -3757), (x1, -3281), (x0, -3281)]
    foot = [(low[0], -3610), (low[1], -3610), (low[1], -3440), (low[0], -3440)]
    rings = [[(x, y, z) for x, y in ring] for ring, z in ((top, 1176), (top, 868), (foot, 690))]
    for a, b in zip(rings, rings[1:]):
        for k in range(4):
            outward(mesh, PAINT, [a[k], a[(k + 1) % 4], b[(k + 1) % 4], b[k]], (side * 1160, -3520, 950))
    outward(mesh, PAINT, rings[-1], (side * 1160, -3520, 950))
    if level:
        return
    spindle(mesh, DARK, (side * 1160, -3525, 692), (side * 1160, -3525, 628), [(0, 34), (24, 34), (26, 48), (48, 48), (64, 20)], 9)
    tube(mesh, "galvanised", [(side * 1180, -3525, 660), (side * 1250, -3640, 600), (side * 1290, -3760, 640), (side * 1330, -3830, 800), (side * 1340, -3840, 1110)], 13, 6, 4)


def cables(mesh, side):
    """Braids from the body to the axles, which bring the current back to the rails."""
    for axle in (-AXLE_SPACING, 0, AXLE_SPACING):
        d = PIVOT + axle - 300
        chamfered_box(mesh, DARK, across(side, 1330, 1420), (-d - 46, -d + 46), (1010, 1116), 6)
        x = side * 1392
        path = [(x, -d, 1030), (x + side * 16, -d - 20, 880), (x + side * 4, -d - 90, 660), (x - side * 30, -d - 190, 560), (side * 1300, -d - 278, 590)]
        tube(mesh, "earth_braid", path, 15, 5, 4)
        if not detail_shapes.is_lean:
            tube(mesh, "galvanised", [(x, -d + 20, 1030), (x + side * 10, -d + 60, 900), (x, -d - 10, 740), (x - side * 40, -d - 120, 690)], 7, 6, 5)


def underframe(level):
    """Of the front half. The rear one is the same, turned."""
    mesh = FacetMesh()
    for side in SIDES:
        if level < 2:
            door_steps(mesh, side, level)
            hopper(mesh, side, level)
        if level == 0:
            cables(mesh, side)
            # Bracket of the yaw damper.
            outline = [(-6480, 1116), (-6350, 1116), (-6370, 930), (-6400, 900), (-6460, 900), (-6480, 930)]
            mesh.prism(PAINT, "x", outline, across(side, 1432, 1446))
            mesh.prism(PAINT, "x", outline, across(side, 1330, 1344))
        # Longitudinal beams, in the shadow.
        mesh.box(DARK, across(side, 560, 700), (-3250, 0), (960, 1178), without=("top",))
    return mesh


def tank(level):
    """Box of the batteries and the main reservoirs, with its slanted ends."""
    mesh = FacetMesh()
    half = 1330
    outline = [(-1120, 1178), (-1120, 1060), (-810, 360), (810, 360), (1120, 1060), (1120, 1178)]
    mesh.prism(PAINT, "x", outline, (-half, half))
    if level:
        return mesh
    for side in SIDES:
        face = side_face(side, half)
        for y in (-560, 0, 560):
            face.box(mesh, PAINT, (y - 7, y + 7), (380, 1110), 9)
        for y in (-1180, 1180):
            spindle(mesh, PAINT, (side * 1180, y - 50, 880), (side * 1180, y + 50, 880), [(0, 60), (20, 78), (80, 78), (100, 60)], 12)
        if not detail_shapes.is_lean:
            seam(mesh, face, [(-1060, 1040), (1060, 1040)], 6)
            spots = [(y, z) for y in (-760, -300, 300, 760) for z in (400, 1070)]
            bolts(mesh, DARK, [face.place(y, z) for y, z in spots], (side, 0, 0), 24, 10)
    for x in (-700, 700):
        # Main reservoirs on both sides of the box.
        for way in SIDES:
            spindle(mesh, DARK, (x, way * 1260, 830), (x, way * 2760, 830), [(0, 60), (70, 200), (130, 232), (1370, 232), (1430, 200), (1500, 60)], 14)
    return mesh
