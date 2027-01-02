"""Zags of 110 m³ for liquefied gas: white, with a sun shield. painting.py draws the orange belt. Dimensions:
REFERENCES.md."""

import math

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, spindle, tube
from . import running_gear, tank_wagon
from .inscriptions import Board, flat_side
from .running_gear import SIDES
from .tank_wagon import SILL, Tank

GAS = Tank(17900, 6000, 1515, 2700, 7340, 810, (), (-7100, -4700, -4100), (-7120, 1110), "gas_white", "gas_white")
ROWS = range(-1700, 2400, 60)
# The shield: a second sheet over the top, held 45 mm away.
SHIELD_GAP, SHIELD_ANGLE, SHIELD_END = 45, math.radians(57), 7450


def shield(mesh, level):
    steps = (12, 8, 4)[level] if detail_shapes.is_lean or level else 48
    radius = GAS.radius + SHIELD_GAP
    for surface, outwards in ((radius, True), (radius - 6, False)):
        points = [(surface * math.sin(a), GAS.axis + surface * math.cos(a)) for a in (SHIELD_ANGLE * (2 * k / steps - 1) for k in range(steps + 1))]
        for (xa, za), (xb, zb) in zip(points, points[1:]):
            face = [(xa, -SHIELD_END, za), (xb, -SHIELD_END, zb), (xb, 0, zb), (xa, 0, za)]
            mesh.polygon("gas_white", face if outwards else face[::-1])
    if level:
        return
    for side in SIDES:
        x, z = side * radius * math.sin(SHIELD_ANGLE), GAS.axis + radius * math.cos(SHIELD_ANGLE)
        # Rolled edge, on its brackets.
        mesh.box("gas_white", across(side, abs(x) - 30, abs(x) + 4), (-SHIELD_END, 0), (z - 22, z + 4), without=("rear",))
        for y in range(-7200, 0, 1200):
            mesh.box("gas_white", across(side, abs(x) - 70, abs(x) - 10), (y - 30, y + 30), (z - 60, z - 10), without=("top",))


def gas_board(board):
    board.text(1000, 730, 90, "GAZ DU MIDI", is_centred=True, weight=0.02)
    board.text(1000, 620, 52, "F-13110 PORT-DE-BOUC", is_centred=True)
    board.labels(50, 60)
    board.text(60, 440, 40, "110 000 l", weight=0.015)
    board.text(60, 370, 40, "34 000 kg", weight=0.015)
    board.identity(470, 62, "GAMID", "33877813067", "Zags")
    board.text(470, 60, 34, "REV 02.10.26")
    board.loads(1040, 400, (("A", "30,0"), ("B", "38,0"), ("C", "46,2")))
    board.flammable(1265, 200, "2")
    board.danger(1545, 60, "23", "1965")


def half(level):
    mesh = FacetMesh()
    tank_wagon.tank(mesh, GAS, level)
    tank_wagon.underframe(mesh, GAS, level)
    tank_wagon.panel(mesh, GAS, level, gas_board)
    shield(mesh, level)
    mesh.add(running_gear.end_gear(GAS.face, level))
    if detail_shapes.is_lean:
        return mesh
    for side in SIDES:
        board = Board(mesh, GAS.on_side(side), "marking_dark")
        start = -3100 if side > 0 else 3100
        board.text(start, 330, 300, "GAZ DU MIDI", "owner_blue", is_centred=True, weight=0.03, rows=ROWS)
        sill = Board(mesh, flat_side(side, SILL))
        sill.text(-5500 if side > 0 else 7300, 1020, 70, "17,9 m" if side > 0 else "R 35 m", is_centred=True)
    board = Board(mesh, GAS.on_side(-1), "marking_dark")
    board.text(4300, -330, 90, "P25BH", rows=ROWS)
    for row, words in enumerate(("PROPANE  42 kg/100 l", "BUTANE  51 kg/100 l", "EPREUVE 25 bar  10.26")):
        board.text(4300, -430 - 75 * row, 45, words, rows=ROWS)
    return mesh


def details(level):
    mesh = FacetMesh()
    running_gear.platform(mesh, GAS.face, level, paint="step_zinc")
    tank_wagon.equipment(mesh, GAS, level)
    if level == 0:
        x, y = 0, GAS.cap_y(0)
        # Socket of the tail lamp, and the guard of the valves.
        mesh.box("wagon_grey", (-75, 75), (y - 60, y + 40), (2560, 2760))
        for side in SIDES:
            tube(mesh, "step_zinc", [(side * 1320, -620, 950), (side * 1380, -620, 640), (side * 1380, 620, 640), (side * 1320, 620, 950)], 18, 5 if detail_shapes.is_lean else 12, 1)
            spindle(mesh, "danger_red", (side * 1290, 330, 830), (side * 1400, 330, 830), [(0, 30), (60, 30), (62, 75), (90, 75)], 9)
    if not detail_shapes.is_lean:
        end = Board(mesh, GAS.on_cap, "marking_dark")
        end.text(0, 3250, 110, "33 87 7813 067-0", is_centred=True, rows=ROWS)
        end.warnings(800, 3050 - 20, range(1300, 4200, 60))
    return mesh
