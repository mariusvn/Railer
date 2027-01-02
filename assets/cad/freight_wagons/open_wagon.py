"""Eaos, open wagon for scrap and coal. Dimensions: ../eaos_wagon/REFERENCES.md, the first version of this wagon."""

from ..eaos_wagon.wagon_dimensions import (
    BUFFER_FACE, CHORD_BOTTOM, CHORD_END, DOOR_CENTRE, DOOR_HALF_WIDTH, DOOR_HEIGHTS, DOOR_JAMBS, FLOOR_HEIGHT,
    HALF_LOADING_WIDTH, HALF_WIDTH_OVER_CHORD, PIVOT_DISTANCE, RIB_FACE, SIDE_RIBS, SILL_FACE, SILL_HEIGHTS, TOP_HEIGHT, UNDERFRAME_END,
)  # fmt: skip
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, rod, spindle
from . import running_gear
from .flat_wagons import beam_bolts
from .inscriptions import Board, flat_side
from .running_gear import SIDES

PAINT, INSIDE = "eaos_brown", "eaos_rust"
END, PIVOT, SHEET = -UNDERFRAME_END, PIVOT_DISTANCE / 2, HALF_LOADING_WIDTH + 6


def walls(mesh, level):
    low, high = FLOOR_HEIGHT - 20, TOP_HEIGHT - 20
    for side in SIDES:
        sheet = lambda x: [(side * x, END, low), (side * x, 0, low), (side * x, 0, high), (side * x, END, high)]
        for material, points in ((PAINT, sheet(SHEET)), (INSIDE, sheet(HALF_LOADING_WIDTH)[::-1])):
            mesh.polygon(material, points if side > 0 else points[::-1])
        chord = [(HALF_LOADING_WIDTH - 8, CHORD_BOTTOM), (HALF_WIDTH_OVER_CHORD, CHORD_BOTTOM), (HALF_WIDTH_OVER_CHORD, TOP_HEIGHT - 55), (HALF_WIDTH_OVER_CHORD - 63, TOP_HEIGHT), (HALF_LOADING_WIDTH - 8, TOP_HEIGHT)]
        mesh.prism(PAINT, "y", [(side * x, z) for x, z in chord], (-CHORD_END, 0))
        mesh.box(PAINT, across(side, SILL_FACE - 90, SILL_FACE), (END, 0), SILL_HEIGHTS, without=("rear",))
        if level == 2:
            continue
        for y in [*(rib for rib in SIDE_RIBS if rib < 0), *(jamb for jamb in DOOR_JAMBS if jamb < 0)]:
            outline = [(SHEET, 1015), (RIB_FACE, 1015), (RIB_FACE, CHORD_BOTTOM), (SHEET, CHORD_BOTTOM)]
            mesh.prism(PAINT, "y", [(side * x, z) for x, z in outline], (y - 48, y + 48))
        mesh.box(PAINT, across(side, SHEET, RIB_FACE), (-48, 0), (1235, CHORD_BOTTOM), without=("rear",))
        if level:
            continue
        # Two doors of the front half: frames, hinges and the bar that locks both leaves.
        bottom, top = DOOR_HEIGHTS
        for y0, y1 in ((-DOOR_CENTRE - DOOR_HALF_WIDTH, -DOOR_CENTRE - 30), (-DOOR_CENTRE + 30, -DOOR_CENTRE + DOOR_HALF_WIDTH)):
            for z0, z1 in ((bottom + 20, bottom + 110), (2120, 2200), (top - 90, top)):
                mesh.box(PAINT, across(side, SHEET, SHEET + 42), (y0, y1), (z0, z1), without=("front", "rear"))
        mesh.box(PAINT, across(side, SHEET, SHEET + 72), (-DOOR_CENTRE - 42, -DOOR_CENTRE + 42), (bottom, top), without=("bottom", "top"))
        rod(mesh, "dirty_steel", (side * (SHEET + 92), -DOOR_CENTRE, bottom - 60), (side * (SHEET + 92), -DOOR_CENTRE, top), 17, 7)
        for z in (1480, 2160, 2920):
            for y in (-DOOR_CENTRE - DOOR_HALF_WIDTH - 4, -DOOR_CENTRE + DOOR_HALF_WIDTH + 4):
                spindle(mesh, "dirty_steel", (side * (RIB_FACE - 30), y, z - 70), (side * (RIB_FACE - 30), y, z + 70), [(0, 24), (140, 24)], 7)
        running_gear.rope_hook(mesh, side, -5645)
    face = lambda y: [(-SHEET, y, low), (SHEET, y, low), (SHEET, y, high), (-SHEET, y, high)]
    mesh.polygon(PAINT, face(END - 6))
    mesh.polygon(INSIDE, face(END)[::-1])
    mesh.polygon(INSIDE, [(-HALF_LOADING_WIDTH, END, FLOOR_HEIGHT), (HALF_LOADING_WIDTH, END, FLOOR_HEIGHT), (HALF_LOADING_WIDTH, 0, FLOOR_HEIGHT), (-HALF_LOADING_WIDTH, 0, FLOOR_HEIGHT)])
    mesh.polygon("wagon_black", [(-SHEET, 0, 1180), (SHEET, 0, 1180), (SHEET, END, 1180), (-SHEET, END, 1180)])
    mesh.box(PAINT, (-HALF_WIDTH_OVER_CHORD, HALF_WIDTH_OVER_CHORD), (-CHORD_END, END + 8), (CHORD_BOTTOM, TOP_HEIGHT))
    if level < 2:
        for x in (-1330, -480, 480, 1330):
            mesh.box(PAINT, (x - 50, x + 50), (END - 125, END - 6), (1235, CHORD_BOTTOM), without=("rear", "top"))
        mesh.box(PAINT, (-1380, 1380), (END - 90, END - 6), (2120, 2210), without=("rear", "left", "right"))


def underframe(mesh, level):
    mesh.box(PAINT, (-SILL_FACE, SILL_FACE), (END - 4, END + 80), (850, 1235))
    if level == 2:
        return
    mesh.box("wagon_black", (-SILL_FACE + 100, SILL_FACE - 100), (-PIVOT - 250, -PIVOT + 250), (945, 1180), without=("top",))
    mesh.box("wagon_black", (-230, 230), (END + 80, 0), (905, 1180), without=("front", "rear", "top"))
    for y in (-3000, -1100):
        mesh.box("wagon_black", (-1370, 1370), (y - 60, y + 60), (1010, 1180), without=("top",))
    if level == 0:
        beam_bolts(mesh, PAINT, END - 4)


def markings(mesh):
    for side in SIDES:
        sill = Board(mesh, flat_side(side, SILL_FACE))
        sill.text(side * -3170, 1090, 62, "14,04 m", is_centred=True)
        place = Board(mesh, flat_side(side, SHEET))
        place.text(side * -1560, 2450, 160, "FERMED", is_centred=True, weight=0.04)
    board = Board(mesh, flat_side(1, SHEET))
    # Under the number of the game.
    board.identity(-5110, 1290, "FERME", "33875334271", "Eaos", 44)
    board.loads(-4690, 1330, (("A", "42,0"), ("B", "50,0"), ("C", "58,0")), 0.95)
    Board(mesh, flat_side(-1, SHEET)).labels(4500, 1380, 420, 300)
    if not detail_shapes.is_lean:
        for side in SIDES:
            for y in (*SIDE_RIBS[:2], *DOOR_JAMBS[:2]):
                bolts(mesh, PAINT, [(side * RIB_FACE, y, z) for z in range(1080, 3100, 190)], (side, 0, 0), 20, 7, washer=False)


def half(level):
    mesh = FacetMesh()
    walls(mesh, level)
    underframe(mesh, level)
    mesh.add(running_gear.end_gear(-BUFFER_FACE, level))
    if not detail_shapes.is_lean:
        markings(mesh)
    return mesh


def details(level):
    mesh = FacetMesh()
    running_gear.air_brake(mesh, 750, -800, 300, 730, level)
    rod(mesh, "wagon_black", (480, -6300, 880), (480, 6300, 880), 19, 6)
    for side in SIDES:
        running_gear.hand_wheel(mesh, side, SILL_FACE + 60, side * -1650, 980, level, 200)
    return mesh
