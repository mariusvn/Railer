"""Equipment hung under the floor, the same for all: converter, air conditioning, batteries, tanks."""

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolts, chamfered_box, rod, spindle, tube
from .dimensions import *

BOX, TOP = "box_grey", WHITE_BOTTOM + 19
# (from, to) along the coach, half width, lowest height, number of lids.
CASES = ((-7050, -5000, 1240, 420, 3), (-3750, -2700, 1190, 440, 1), (-560, 1480, 1260, 335, 2), (1950, 4020, 1270, 300, 3), (5250, 6600, 1200, 380, 2))


def underframe(level):
    mesh = FacetMesh()
    for index, (a, b, half, low, lids) in enumerate(CASES):
        mesh.box(BOX, (-half, half), (a, b), (low, TOP), without=("top",))
        if level:
            continue
        for side in SIDES:
            x = side * half
            for k in range(lids):
                step = (b - a) / lids
                y0, y1 = a + step * k + 40, a + step * (k + 1) - 40
                lid = tuple(sorted((x, x + side * 12)))
                mesh.box("coach_frame" if index == 1 else BOX, lid, (y0, y1), (low + 40, TOP - 240))
                if detail_shapes.is_lean:
                    continue
                bolts(mesh, "galvanised", [(x + side * 12, y, z) for y in (y0 + 60, y1 - 60) for z in (low + 70, TOP - 270)], (side, 0, 0), 24, 10)
                chamfered_box(mesh, "handle_steel", tuple(sorted((x + side * 12, x + side * 30))), ((y0 + y1) / 2 - 60, (y0 + y1) / 2 + 60), (TOP - 320, TOP - 295), 3)
                if index in (2, 3):
                    for j in range(int((TOP - 330 - low - 80) / 32)):
                        mesh.box("plate_black", tuple(sorted((x + side * 12, x + side * 14))), (y0 + 50, y1 - 50), (low + 80 + 32 * j, low + 96 + 32 * j))
    if level == 2:
        return mesh
    sides = 8 if level else 16
    for y, x, radius, length in ((-4300, 520, 190, 900), (-4300, -520, 190, 900), (4650, 0, 210, 1000)):
        ends = [(0, 0), (40, radius * 0.7), (110, radius), (length - 110, radius), (length - 40, radius * 0.7), (length, 0)] if level == 0 else [(0, radius), (length, radius)]
        turn = (lambda s: (x + s - length / 2, y, 760)) if x == 0 else (lambda s: (x, y + s - length / 2, 760))
        spindle(mesh, "coach_frame", turn(0), turn(length), ends, sides)
    # Longitudinal beams, and the pipe of the brake.
    for side in SIDES:
        mesh.box("hidden_steel", (side * 480 - 45, side * 480 + 45), (-7300, 7300), (900, TOP), without=("top",))
    if level == 0:
        for x, z in ((620, 900), (690, 930), (-640, 910)):
            for k in range(4):
                rod(mesh, "dirty_steel", (x, -7200 + 3600 * k, z), (x, -3601 + 3600 * k, z), 21, 6)
    return mesh
