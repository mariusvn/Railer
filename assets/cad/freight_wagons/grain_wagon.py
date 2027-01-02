"""Tagnpps of 95 m³ for cereals, with its roof swung open on its shoulder. Dimensions: REFERENCES.md."""

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, rod, spindle, swept, tube
from . import running_gear
from .inscriptions import Board, flat_side
from .running_gear import SIDES, skin

LENGTH, PIVOT = 14800, 5000
FACE, BEAM = -LENGTH / 2, -LENGTH / 2 + running_gear.BUFFER_LENGTH
PAINT, INSIDE = "grain_slate", "grain_inside"
ROOF = [(4150, 560, -6500), (4020, 950, -6500), (3760, 1280, -6505), (3400, 1480, -6510), (2900, 1549, -6520)]
SIDE = [ROOF[-1], (2620, 1549, -6200), (2300, 1530, -5990), (2000, 1500, -5930), (1600, 1440, -6060), (1228, 1350, -6450)]
SILL, SILL_HEIGHTS = 1400, (960, 1230)
# The floor of each end goes down at 34 degrees under the grain.
floor_at = lambda z: -6480 + (2900 - z) * 1.483
# The open roof rests on the shoulder of the right side.
LID = [(640, 4232), (850, 4185), (1050, 4108), (1230, 3990), (1390, 3830)]


def shell(mesh, level):
    roof, side_levels = (ROOF, SIDE) if level == 0 else (ROOF[::2], [SIDE[0], SIDE[3], SIDE[5]])
    skin(mesh, PAINT, roof)
    skin(mesh, PAINT, side_levels, ends="")
    for (z1, w1, e1), (z2, w2, e2) in zip(side_levels, side_levels[1:]):
        for side in SIDES:
            # The sides stand out of the floor like wings: their inner face.
            wing = [(side * (w2 - 12), e2, z2), (side * (w2 - 12), floor_at(z2), z2), (side * (w1 - 12), floor_at(z1), z1), (side * (w1 - 12), e1, z1)]
            mesh.patch(PAINT, wing[::-1] if side > 0 else wing)
    mesh.patch(PAINT, [(-1340, floor_at(1228), 1228), (1340, floor_at(1228), 1228), (1540, -6480, 2900), (-1540, -6480, 2900)])
    # Edge of the opening, and the inside as far as one can see.
    for side in SIDES:
        mesh.box(PAINT, across(side, 400, 560), (-6500, 0), (4120, 4196), without=("rear", "bottom"))
    mesh.box(PAINT, (-400, 400), (-6500, -6365), (4120, 4196), without=("left", "right", "bottom"))
    skin(mesh, INSIDE, [(4190, 400, -6365), (3950, 860, -6400), (3200, 1450, -6420), (1700, 300, -3000)], inside=True)
    mesh.polygon(INSIDE, [(-300, -3000, 1700), (300, -3000, 1700), (300, 0, 1700), (-300, 0, 1700)])
    if level:
        return
    for z, out in ((2905, 1549), (1240, 1352)):
        for side in SIDES:
            mesh.box(PAINT, across(side, out, out + 14), (-6440, 0), (z - 30, z + 30), without=("rear",))
    mesh.box(PAINT, (-1510, 1510), (-6560, -6500), (2850, 2950))
    for side in SIDES:
        tube(mesh, PAINT, [(side * 1180, floor_at(1400) - 120, 1260), (side * 1180, -6430, 2820)], 45, 5 if detail_shapes.is_lean else 12, 1)
    if not detail_shapes.is_lean:
        for y in (-1, -2150, -4300):
            for side in SIDES:
                path = [(side * w, y, z) for z, w, _ in (*ROOF, *SIDE[1:])]
                swept(mesh, PAINT, path, [5] * len(path), 5)


def underframe(mesh, level):
    for side in SIDES:
        mesh.box(PAINT, across(side, SILL - 90, SILL), (BEAM + 60, 0), SILL_HEIGHTS, without=("rear", "front"))
        if level == 0:
            running_gear.rope_hook(mesh, side, FACE + 1330)
            # Frame that holds the sliders, and its shaft.
            for y in (-2750, -1100):
                mesh.prism("wagon_black", "x", [(y - 60, 960), (y + 60, 960), (y + 170, 420), (y - 170, 420)][::-1], across(side, 1010, 1040))
            rod(mesh, "step_zinc", (side * 1080, -2900, 520), (side * 1080, -950, 520), 28, 8)
            spindle(mesh, "hook_yellow", (side * 1080, -1925, 520), (side * 1190, -1925, 520), [(0, 60), (110, 60)], 9)
    mesh.box(PAINT, (-SILL, SILL), (BEAM, BEAM + 80), (850, 1234))
    funnel = [(-3400, 1150), (-2400, 420), (-1450, 420), (-450, 1150)]
    mesh.prism(PAINT, "x", funnel, (-960, 960) if level < 2 else (-900, 900))
    if level < 2:
        mesh.box("wagon_black", (-SILL + 90, SILL - 90), (-PIVOT - 250, -PIVOT + 250), (960, 1226))
        mesh.box("wagon_black", (-230, 230), (BEAM + 80, -3500), (905, 1150), without=("front",))
        mesh.box("step_zinc", (-1300, 1300), (-6700, -5300), (1214, 1232))
    if level == 0:
        chamfered_box(mesh, "wagon_black", (-880, 880), (-2380, -1470), (385, 422), 5)
        spindle(mesh, "wagon_grey", (-500, -5650, 1420), (500, -5650, 1420), [(0, 80), (60, 165), (940, 165), (1000, 80)], 11)
        bolts(mesh, PAINT, [(x, BEAM, z) for x in (-330, -250, 250, 330) for z in (930, 1040, 1150)], (0, -1, 0), 34, 13)


def markings(mesh):
    for side in SIDES:
        board = Board(mesh, flat_side(side, 1549), "marking_grain")
        left = -5650 if side > 0 else 3100
        for row, (english, french) in enumerate((("ROOF AND DISCHARGE", "LE COUVERCLE ET LES TRAPPES"), ("DOORS MUST BE CLOSED AND", "DOIVENT ETRE FERMES"), ("LOCKED BEFORE RUNNING", "ET VERROUILLES AVANT DE CIRCULER"))):
            board.text(left, 2800 - 62 * row, 42, english, weight=0.01)
            board.text(left + 950, 2800 - 62 * row, 42, french, weight=0.01)
        sill = Board(mesh, flat_side(side, SILL))
        sill.text(side * -5000, 1060, 70, "14,80 m", is_centred=True)
        # Ear of wheat of the owner, and its name.
        middle = side * -1900
        name = Board(mesh, flat_side(side, 1549))
        name.text(middle, 2690, 190, "OCCIGRAIN", is_centred=True, weight=0.03)
    # The side leans inwards below 2300 mm.
    lean = lambda along, height, depth: (1500 - (2000 - height) * 0.15 - depth, along, height)
    board = Board(mesh, lean)
    board.identity(-5500, 1570, "OCCIG", "33870762318", "Tagnpps", 58)
    board.loads(-4550, 1620, (("A", "44,3"), ("B", "52,3"), ("C", "60,3"), ("D", "70,3")))
    board.text(-4550, 1800, 42, "TRANSPORT DE CEREALES")
    board.text(-3950, 1560, 40, "95 m3   19 700 kg")


def half(level):
    mesh = FacetMesh()
    shell(mesh, level)
    underframe(mesh, level)
    mesh.add(running_gear.end_gear(FACE, level))
    if not detail_shapes.is_lean:
        markings(mesh)
    return mesh


def details(level):
    mesh = FacetMesh()
    running_gear.platform(mesh, FACE, level, 1290, "step_zinc")
    line = LID if level == 0 else LID[::2]
    outer = [(-x, z) for x, z in line]
    inner = [(-x + 22, z - 28) for x, z in line]
    mesh.prism(PAINT, "y", outer + inner[::-1], (-6440, 6440))
    if level == 0:
        for end in SIDES:
            # Arm that swings the roof, and the handle that the shunter pulls.
            y = end * 6590
            detail_shapes.loft(mesh, "wagon_grey", [[(x - 45, y + d, z - 20), (x + 45, y + d, z + 20), (x + 45, y + d + 24, z + 20), (x - 45, y + d + 24, z - 20)] for x, z, d in ((-1010, 4110, -12), (-60, 3050, -12))])
            spindle(mesh, "wagon_grey", (-60, y - end * 90, 3050), (-60, y + end * 50, 3050), [(0, 60), (140, 60)], 10)
            rod(mesh, "hook_yellow", (-60, y, 3050), (-60, y, 2100), 20, 7)
        for y in range(-6000, 6001, 1500):
            mesh.box("wagon_grey", (-690, -640), (y - 30, y + 30), (4160, 4238))
        running_gear.hand_wheel(mesh, 1, SILL + 60, -4500, 900, level)
        if not detail_shapes.is_lean:
            for y in range(-6300, 6400, 420):
                path = [(-x - 4, y, z + 4) for x, z in LID]
                swept(mesh, PAINT, path, [9] * len(path), 6)
    running_gear.air_brake(mesh, 650, 250, 1250, 760, level)
    if not detail_shapes.is_lean:
        end = lambda a, b, depth: (a, -6505 + depth, b)
        Board(mesh, end).warnings(850, 3080)
    return mesh
