"""Shimmns with its tarpaulin pushed to one end, so that three of its five cradles are open. Dimensions: REFERENCES.md."""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, chamfered_box, rod, swept, tube
from . import running_gear
from .flat_wagons import beam_bolts
from .inscriptions import Board, flat_side
from .running_gear import SIDES, belly

LENGTH, PIVOT = 12040, 3500
FACE, BEAM = -LENGTH / 2, -LENGTH / 2 + running_gear.BUFFER_LENGTH
PAINT, CLOTH = "shimmns_brown", "tarpaulin_red"
SILL = 1330
CRADLES = (-4230, -2115, 0)
WALL = [(1500, 1250), (1548, 2000), (1548, 2950), (1440, 3450), (1140, 3850), (690, 4110), (0, 4230)]
ARCH = [(1556, 1130), (1564, 2100), (1564, 2950), (1470, 3430), (1190, 3830), (730, 4130), (0, 4262)]
CLOTH_END, FOLDS = -1440, 11


def half(level):
    mesh = FacetMesh()
    for side in SIDES:
        belly(mesh, PAINT, side, (SILL - 16, SILL), 1250, (BEAM + 40, (-2400, 1060)), (-1480, 510), (SILL - 100, SILL + 14) if level < 2 else None)
        # Rail on which the hoops run.
        mesh.box("wagon_black", across(side, 1440, 1480), (BEAM + 60, 0), (1100, 1160), without=("rear", "front"))
        if level == 0:
            for y in (-5200, -3700, -2200, -700):
                mesh.box(PAINT, across(side, SILL, 1440), (y - 40, y + 40), (1105, 1155), without=("left", "right"))
            running_gear.rope_hook(mesh, side, FACE + 1330)
    mesh.box(PAINT, (-SILL, SILL), (BEAM, BEAM + 70), (850, 1250))
    wall = WALL if level < 2 else WALL[::2]
    mesh.prism(PAINT, "y", wall + [(-x, z) for x, z in wall[::-1] if x], (BEAM + 10, BEAM + 50))
    mesh.box(PAINT, (-1300, 1300), (BEAM + 50, 0), (1180, 1250), without=("rear", "front"))
    for centre in CRADLES:
        line = [(-1040, 1250), (-960, 1570), (-250, 1335), (250, 1335), (960, 1570), (1040, 1250)]
        outline = [(centre + y, z) for y, z in line]
        if centre == 0:
            outline = [*outline[:3], (0, 1335), (0, 1250)]
        mesh.prism("cradle_steel", "x", outline[::-1], (-1200, 1200))
        if level == 0:
            for side in SIDES:
                for y in (-880, 880) if centre else (-880,):
                    # Arm that holds the coil sideways.
                    chamfered_box(mesh, PAINT, across(side, 668, 740), (centre + y - 60, centre + y + 60), (1520, 2030), 8)
    if level < 2:
        mesh.box("wagon_black", (-SILL + 90, SILL - 90), (-PIVOT - 250, -PIVOT + 250), (945, 1180), without=("top",))
        mesh.box("wagon_black", (-230, 230), (BEAM + 70, -PIVOT - 250), (905, 1180), without=("front", "rear", "top"))
    if level == 0:
        for x in (-1150, -400, 400, 1150):
            mesh.box(PAINT, (x - 40, x + 40), (BEAM - 50, BEAM + 10), (1250, 3780 if abs(x) > 1000 else 4080), without=("rear",))
        mesh.box(PAINT, (-1500, 1500), (BEAM - 40, BEAM + 10), (2560, 2640), without=("rear",))
        for side in SIDES:
            tube(mesh, "hook_yellow", [(side * 1500, BEAM - 20, 1350), (side * 1560, BEAM - 70, 1400), (side * 1560, BEAM - 70, 2250), (side * 1500, BEAM - 20, 2300)], 16, 4 if detail_shapes.is_lean else 12, 1)
        beam_bolts(mesh, PAINT, BEAM)
    mesh.add(running_gear.end_gear(FACE, level))
    if not detail_shapes.is_lean:
        for side in SIDES:
            sill = Board(mesh, flat_side(side, SILL))
            sill.text(side * -4600, 1120, 62, "12,04 m", is_centred=True)
            for centre in CRADLES[:2]:
                mesh.box("hose_rubber", (-1190, 1190), (centre - 940, centre - 300), (1352, 1356))
        board = Board(mesh, flat_side(1, SILL))
        board.identity(-1440, 540, "SIDER", "33874668253", "Shimmns", 52)
        board.loads(-840, 580, (("A", "37,0"), ("B2", "49,0"), ("C3", "59,0"), ("D4", "67,0")), 1.1)
        Board(mesh, lambda a, b, depth: (a, BEAM + 10 + depth, b)).warnings(780, 2900)
    return mesh


def cloth_ring(y, level):
    """Section of the tarpaulin. Between two hoops it sags, all the more on the sides."""
    first = BEAM + 60
    share = (y - first) / (CLOTH_END - first) * FOLDS
    sag = 26 * math.sin(math.pi * (share % 1)) if not detail_shapes.is_lean else 12
    arch = ARCH if level < 2 else ARCH[::2]
    points = []
    for x, z in arch:
        lean = min(1, max(0, (z - 1130) / 500))
        points.append((x - sag * lean * min(1, x / 900), y, z - sag * lean * (1 if x < 1200 else 0.3)))
    return points + [(-x, y, z) for x, y, z in points[::-1] if x]


def details(level):
    mesh = FacetMesh()
    first = BEAM + 60
    count = 1 if detail_shapes.is_lean else FOLDS * 8
    rings = [cloth_ring(first + (CLOTH_END - first) * k / count, level) for k in range(count + 1)]
    for a, b in zip(rings, rings[1:]):
        for k in range(len(a) - 1):
            # From the left foot over the top: outside, then inside.
            corners = [b[k], b[k + 1], a[k + 1], a[k]]
            mesh.patch(CLOTH, corners)
            mesh.patch("tarpaulin_inside", [tuple(c * (0.992 if i != 1 else 1) for i, c in enumerate(p)) for p in corners[::-1]])
    if level == 0:
        # The last hoop, with its locks.
        ring = [(x * 1.004, CLOTH_END, z + 4) for x, _, z in cloth_ring(CLOTH_END, 0)]
        swept(mesh, "step_zinc", ring, [26] * len(ring), 4 if detail_shapes.is_lean else 8)
        for side in SIDES:
            chamfered_box(mesh, "hook_yellow", across(side, 1560, 1600), (CLOTH_END - 150, CLOTH_END - 30), (1180, 1420), 8)
            running_gear.hand_wheel(mesh, side, SILL + 70, side * 1900, 860, level, 200)
    if not detail_shapes.is_lean:
        for k in range(FOLDS):
            y = first + (CLOTH_END - first) * k / FOLDS
            ring = [(x + math.copysign(3, x), y, z + 3) for x, _, z in cloth_ring(y + 0.1, 0)]
            swept(mesh, CLOTH, ring, [14] * len(ring), 6)
        for side in SIDES:
            board = Board(mesh, flat_side(side, 1580))
            board.text(side * -3400, 2250, 420, "SIDERMED", is_centred=True, weight=0.04)
            board.text(side * -3400, 2050, 90, "ACIERS DE FOS", is_centred=True)
    running_gear.air_brake(mesh, 700, -700, 350, 740, level)
    return mesh
