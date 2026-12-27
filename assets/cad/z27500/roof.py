"""Where the equipment is on the roofs. The parts themselves are in roof_equipment.py."""

from ..shared.facets import FacetMesh
from .car_body import flat
from .detail_shapes import chamfered_box
from .roof_equipment import (
    SIDES, brake_resistor, cable_tray, compressor_group, high_voltage, hood, jumper_cables, lifting_eyes, reservoir, simple_hood,
)  # fmt: skip
from .train_dimensions import *

BRAKE_RESISTORS = ((4650, 6200), (6350, 7900))
# Plain finish closest to the painted hoods, for the reduced levels.
FAR_HOOD = "roof_steel"
END_CABLES = (-440, -300, -160, -20, 120, 260, 400)
MIDDLE_CABLES = (-240, -200, -160, 160, 200)


def deck(mesh, level, start, end):
    flat(mesh, "roof_deck", 1180, start, end, ROOF_DECK)
    if level == 0:
        for index in range(round((end - start) / 950) + 1):
            y = min(max(start + index * 950, start + 30), end - 30)
            chamfered_box(mesh, "roof_deck", (-1160, 1160), (y - 22, y + 22), (ROOF_DECK - 4, ROOF_DECK + 16), 5)


def motor_car_roof(level):
    """`y` is the distance from the coupler face."""
    mesh = FacetMesh()
    end = MOTOR_CAR_LENGTH - HALF_GANGWAY
    deck(mesh, level, CAB_SEAM, end)
    if level:
        for start, stop in BRAKE_RESISTORS:
            mesh.prism("roof_dark", "x", [(start, 3560), (stop, 3560), (stop - 130, TOP_HEIGHT), (start + 130, TOP_HEIGHT)], (-880, 880))
        simple_hood(mesh, 11500, 15700, 3950, material=FAR_HOOD)
        simple_hood(mesh, 16000, 19900, 3950, material=FAR_HOOD)
        return mesh
    for start, stop in BRAKE_RESISTORS:
        brake_resistor(mesh, start, stop)
    hood(mesh, 11500, 15700, 3950, [(11750, 12750), (13000, 13800), (14100, 15400)], [12500, 14300])
    hood(mesh, 16000, 19900, 3950, [(16300, 17300), (17500, 18400), (18700, 19600)], [17900])
    reservoir(mesh, 8200, 9980, -520, 230)
    reservoir(mesh, 8200, 9980, 340, 200)
    compressor_group(mesh, 10150)
    cable_tray(mesh, 3980, 11480, [-70, -30, 10, 50, 90])
    cable_tray(mesh, 8000, 11480, [945, 985, 1025])
    cable_tray(mesh, 8000, 11480, [-1025, -985])
    cable_tray(mesh, 19920, end - 340, END_CABLES)
    jumper_cables(mesh, end, 1)
    lifting_eyes(mesh, (8050, 11380, 15850, 20250))
    return mesh


def trailer_roof(level, pantograph):
    """`y` is measured from the middle of the car."""
    mesh = FacetMesh()
    half = TRAILER_LENGTH / 2 - HALF_GANGWAY
    deck(mesh, level, -half, half)
    if level:
        for start, stop, top in [(-6700, -2700, 3950), (-2100, 1500, 3860)] + ([] if pantograph else [(2200, 6600, 3930)]):
            simple_hood(mesh, start, stop, top, material=FAR_HOOD)
        return mesh
    hood(mesh, -6700, -2700, 3950, [(-6400, -5400), (-5100, -4300), (-4000, -3000)], [-5400, -4000])
    hood(mesh, -2100, 1500, 3860, [(-1850, -950), (300, 1250)], [-300])
    for direction in SIDES:
        jumper_cables(mesh, direction * half, direction)
    cable_tray(mesh, -half + 340, -6720, END_CABLES)
    cable_tray(mesh, -2680, -2120, MIDDLE_CABLES)
    if pantograph:
        high_voltage(mesh)
        cable_tray(mesh, 1520, half - 340, [-1040, -1000, -960])
        cable_tray(mesh, 1520, half - 340, [950, 990, 1030])
    else:
        hood(mesh, 2200, 6600, 3930, [(2500, 3400), (3700, 4900), (5200, 6300)], [3000, 5700])
        cable_tray(mesh, 1520, 2180, MIDDLE_CABLES)
        cable_tray(mesh, 6620, half - 340, END_CABLES)
    lifting_eyes(mesh, (-6850, -2400, 1850))
    return mesh
