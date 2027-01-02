"""Faccns of 48 m³, for ballast and sand: open top, two pairs of chutes. Dimensions: REFERENCES.md."""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, rod, spindle, tube
from . import running_gear
from .inscriptions import Board, flat_side
from .running_gear import SIDES, skin

LENGTH, PIVOT = 11580, 3390
FACE, BEAM = -LENGTH / 2, -LENGTH / 2 + running_gear.BUFFER_LENGTH
PAINT, INSIDE = "hopper_grey", "hopper_inside"
SLOPE = (5115 - 3360) / (4098 - 2314)
end_at = lambda z: -3360 - (z - 2314) * SLOPE
OUTER = [(z, width, end_at(z)) for z, width in ((4098, 800), (3222, 1562), (2740, 1562), (2314, 1136))]
INNER = [(4098, 790, end_at(4098) + 12), (3222, 1550, end_at(3222) + 12), (2740, 1550, end_at(2740) + 12), (2330, 1120, end_at(2330) + 12), (2330, 1120, -2170), (1480, 640, -2170)]
SILL, SILL_HEIGHTS = 1330, (950, 1228)
# Shoulder above the side: from its foot, along the slope.
SHOULDER = math.hypot(1562 - 800, 4098 - 3222)


def on_shoulder(side):
    def place(along, up, depth):
        share = up / SHOULDER
        x, z = 1562 - 762 * share, 3222 + 876 * share
        return side * (x - depth * 876 / SHOULDER), side * along, z - depth * 762 / SHOULDER

    return place


def hopper(mesh, level):
    skin(mesh, PAINT, [*OUTER, (2314, 1136, -2187), (1228, 560, -2187)])
    skin(mesh, INSIDE, INNER, inside=True)
    mesh.polygon(INSIDE, [(-640, -2170, 1480), (640, -2170, 1480), (640, 0, 1480), (-640, 0, 1480)])
    for side in SIDES:
        mesh.box(PAINT, across(side, 772, 836), (end_at(4098) - 24, 0), (4058, 4112), without=("rear",))
    mesh.box(PAINT, (-772, 772), (end_at(4098) - 24, end_at(4098) + 34), (4058, 4112), without=("left", "right"))
    if level:
        return
    # Ribs of the ends and of the lower slope.
    for z in (3520, 2860):
        y, width = end_at(z), 1562 - max(0, z - 3222) * 0.87
        mesh.prism(PAINT, "x", [(y - 2, z - 70), (y - 95, z + 10), (y - 60, z + 62)], (-width, width))
    for x in (-420, 420):
        mesh.closed(PAINT, running_gear.slab(x - 6, x + 6, end_at(4020) - 40, 4020, end_at(2420) - 40, 2420, 90))
    if not detail_shapes.is_lean:
        for side in SIDES:
            for y in (0, -1560):
                place = on_shoulder(side)
                rod(mesh, PAINT, place(side * y, 0, 0), place(side * y, SHOULDER - 50, 0), 5, 6)
                rod(mesh, PAINT, (side * 1562, y, 2745), (side * 1562, y, 3222), 5, 6)
            bolts(mesh, PAINT, [(side * 836, y, 4085) for y in range(-4900, 0, 350)], (side, 0, 0), 22, 8)


def legs(mesh, level):
    """Two plates with a wide curve that carry each end of the hopper."""
    curve = [(-3560, 2420), (-3850, 2290), (-4080, 2060), (-4180, 1780), (-4140, 1500), (-3960, 1228)]
    outline = [(-4985, 1228), (-4985, 3950), (-3900, 2850), *(curve if level == 0 else curve[::2] + curve[-1:])]
    for side in SIDES:
        mesh.prism(PAINT, "x", outline[::-1], across(side, 1215, 1232))
        mesh.box(PAINT, across(side, 1180, 1270), (-5003, -4985), (1228, 3930), without=("rear",))
        # Wall of the machinery, between its posts.
        mesh.box(PAINT, across(side, 1130, 1150), (-2187, 0), (1228, 2330), without=("rear", "bottom"))
        if level == 2:
            continue
        for y in (-2150, -1420, -60):
            mesh.box(PAINT, across(side, 1150, 1290), (y - 45, y + 45), (1228, 2480), without=("bottom",))
        if level:
            continue
        mesh.box(PAINT, across(side, 1150, 1290), (-2190, 0), (2380, 2480), without=("rear",))
        # Jack of the chutes, its shaft, and the door of its cupboard.
        spindle(mesh, "wagon_grey", (side * 1420, -880, 2560), (side * 1330, -880, 1500), [(0, 40), (40, 62), (720, 62), (730, 34), (1063, 34)], 12)
        rod(mesh, "step_zinc", (side * 1270, -2120, 1440), (side * 1270, -80, 1440), 32, 9)
        for y in (-1800, -560):
            chamfered_box(mesh, "wagon_grey", across(side, 1230, 1320), (y - 70, y + 70), (1370, 1510), 8)
        chamfered_box(mesh, "marking_white", across(side, 1150, 1235), (-430, -190), (1640, 1960), 6)
    if level == 0:
        spindle(mesh, "wagon_grey", (-760, -3100, 1480), (760, -3100, 1480), [(0, 90), (70, 190), (1450, 190), (1520, 90)], 12)


def underframe(mesh, level):
    for side in SIDES:
        mesh.box(PAINT, across(side, SILL - 75, SILL), (BEAM + 60, 0), SILL_HEIGHTS, without=("rear", "front"))
        if level < 2:
            # Chute of this side, above the rail.
            y0, y1 = -1850, -740
            foot = [(side * 690, y0 + 130, 680), (side * 960, y0 + 130, 680), (side * 960, y1 - 130, 680), (side * 690, y1 - 130, 680)]
            head = [(side * 420, y0, 1100), (side * 1120, y0, 1100), (side * 1120, y1, 1100), (side * 420, y1, 1100)]
            detail_shapes.loft(mesh, "wagon_grey", [foot, head])
        if level == 0:
            running_gear.rope_hook(mesh, side, FACE + 1330)
    mesh.box(PAINT, (-SILL, SILL), (BEAM, BEAM + 80), (850, 1234))
    if level < 2:
        mesh.box("wagon_black", (-SILL + 75, SILL - 75), (-PIVOT - 250, -PIVOT + 250), (960, 1226))
        mesh.box("wagon_black", (-230, 230), (BEAM + 80, -2300), (905, 1150), without=("front",))
        mesh.box("step_zinc", (-1210, 1210), (-5000, -4250), (1214, 1232))
    if level == 0:
        bolts(mesh, PAINT, [(x, BEAM, z) for x in (-330, -250, 250, 330) for z in (930, 1040, 1150)], (0, -1, 0), 34, 13)


def markings(mesh):
    for side in SIDES:
        board = Board(mesh, on_shoulder(side), "quarry_green")
        centre = side * -2250
        board.text(centre, 430, 400, "GRAMIDI", is_centred=True, weight=0.04)
        board.text(centre, 260, 90, "GRANULATS DU MIDI", is_centred=True, weight=0.01)
        first, last = sorted((side * end_at(3290), 0))
        board.area([(first, 60), (last, 60), (last, 150), (first, 150)])
        sill = Board(mesh, flat_side(side, SILL))
        sill.text(side * -3100, 1060, 70, "11,58 m", "marking_dark", is_centred=True)
    # Behind the number of the game, 1.60 m long, then on its right.
    wall = Board(mesh, flat_side(1, 1562), "marking_dark")
    wall.identity(-1720, 2735, "GRAMI", "33876985204", "Faccns", 50)
    wall.loads(-1060, 2860, (("A", "37,1"), ("B2", "51,5"), ("C3", "61,5"), ("D4", "69,5")))
    wall.text(-1060, 2780, 40, "20 500 kg   48 m3")
    other = Board(mesh, flat_side(-1, 1232), "marking_dark")
    other.labels(4450, 1400, 300, 230)
    other.text(4300, 1700, 44, "VIDANGE PAR GRAVITE")


def half(level):
    mesh = FacetMesh()
    hopper(mesh, level)
    legs(mesh, level)
    underframe(mesh, level)
    mesh.add(running_gear.end_gear(FACE, level))
    if not detail_shapes.is_lean:
        markings(mesh)
    return mesh


def details(level):
    mesh = FacetMesh()
    running_gear.platform(mesh, FACE, level, 1290, "step_zinc")
    edges = (-180, 260)
    running_gear.ladder(mesh, "step_zinc", (FACE + 800, 1262), (end_at(4098) - 90, 4098), edges, level)
    if level == 0:
        sides = 5 if detail_shapes.is_lean else 12
        for x in (edges[0] - 70, edges[1] + 70):
            tube(mesh, "step_zinc", [(x, -5160, 2650), (x, -5480, 2750), (x, -5500, 3900), (x, -5300, 4160), (x, -5060, 4110)], 15, sides, 1)
        running_gear.hand_wheel(mesh, -1, SILL + 60, 3350, 1090, level)
    running_gear.air_brake(mesh, 620, -500, 420, 700, level)
    if not detail_shapes.is_lean:
        slope = lambda a, b, depth: (a, end_at(b) + depth * 0.71, b + depth * 0.69)
        Board(mesh, slope).warnings(700, 3000)
    return mesh
