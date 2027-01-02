"""Class plates, numbers and data of the coaches, only in the sculpted model. No brand: plain texts."""

from ..bb26000.sheets import Sheet, rectangle, rounded
from ..freight_wagons.inscriptions import Board
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from .dimensions import *

WHITE, DARK = "marking_white", "marking_dark"


def left_board(mesh, ink=WHITE, x=HALF_WIDTH):
    """On the left side a reader goes towards the rear."""
    return Board(mesh, lambda a, b, depth: (x - depth, a, b), ink)


PLATE = (165, 2280, 2880)


def plate(mesh, y, number, places, kind):
    """Number of the class over the seats it holds, in the frame of the real ones."""
    half, low, high = PLATE
    x = HALF_WIDTH + 2
    mesh.box("panel_black", (HALF_WIDTH - 4, x), (y - half, y + half), (low, high), without=("right",))
    if detail_shapes.is_lean:
        return
    board = left_board(mesh, WHITE, x)
    board.frame(y - half + 6, y + half - 6, low + 6, high - 6, 6)
    for z in (low + 110, low + 250, high - 290):
        board.area(rectangle(y - half + 6, y + half - 6, z - 3, z + 3))
    board.text(y, high - 262, 205, number, lift=1, is_centred=True, weight=0.03)
    board.text(y - half + 22, low + 275, 24, "Places", lift=1)
    board.text(y + 4, low + 272, 28, places, lift=1)
    for row, words in enumerate(kind):
        board.text(y - half + 22, low + 190 - 48 * row, 34, words, lift=1)


def class_plates(number, places, kind):
    def build(level):
        mesh = FacetMesh()
        for s in SIDES:
            plate(mesh, s * 9965, number, places, kind)
        return mesh

    return build


def grid(board, a, b, words, size=34, step=62):
    board.frame(a, a + step * len(words), b, b + 62, 4)
    for k, word in enumerate(words):
        board.text(a + step * (k + 0.5), b + 15, size if len(word) < 3 else size * 0.7, word, lift=1, is_centred=True)


def skirt_board(mesh, lift=0):
    """Below the white, where the side comes in."""
    return Board(mesh, lambda a, b, depth: (1352 + (b - SKIRT_BOTTOM) * 44 / 260 - (depth - lift) * 0.98, a, b), WHITE)


def number_panel(number, seats, is_apart):
    """Number of the coach and what it carries. On a saloon coach, whose sides serve both classes, they are on two thin
    panels that belong to the class."""

    def build(level):
        mesh, lift = FacetMesh(), 1.5 if is_apart else 0
        if is_apart:
            low = lambda z: 1396 + (z - WHITE_BOTTOM) * 16.5 / 170 + lift
            for paint, x, (y0, y1), (z0, z1) in (("coach_light", low, (-420, 420), (1035, 1138)), ("coach_dark", lambda z: 1352 + (z - SKIRT_BOTTOM) * 44 / 260 + lift, (285, 420), (822, 915))):
                mesh.polygon(paint, [(x(z0), y0, z0), (x(z0), y1, z0), (x(z1), y1, z1), (x(z1), y0, z1)])
        if detail_shapes.is_lean:
            return mesh
        Board(mesh, lambda a, b, depth: (1396 + (b - WHITE_BOTTOM) * 16.5 / 170 + lift - depth, a, b), DARK).text(0, 1056, 62, number, lift=1, is_centred=True, weight=0.01)
        board = skirt_board(mesh, lift)
        board.text(300, 878, 30, "42 t", lift=1)
        board.text(300, 838, 30, f"{seats} pl", lift=1)
        return mesh

    return build


def side_data(kind, pivot):
    """Data along the skirt, signs near the bogies."""
    mesh = FacetMesh()
    board, low = left_board(mesh, DARK), skirt_board(mesh)
    grid(low, -3650, 850, ("160", "S", "F", "R", "P", "A"))
    low.frame(-1500, -1180, 850, 912, 4)
    low.text(-1480, 865, 34, "26,40 m", lift=1)
    low.text(-700, 865, 40, kind, lift=1)
    for k, ink in enumerate(("sign_yellow", "marking_white", "sign_yellow")):
        low.area(rectangle(900 + 90 * k, 960 + 90 * k, 850, 910), ink, 1)
    for s in SIDES:
        # Lifting points and the numbers of the axles.
        y = s * pivot
        board.area([(y - 45, 1032), (y + 45, 1032), (y, 1062)], DARK, 1)
        for a, word in ((y - s * 1480, "6"), (y + s * 980, "8")):
            board.text(a, 1040, 44, word, lift=1, is_centred=True)
    return mesh


def reservation(mesh, y):
    """Holder of the plate with the number of the coach in the train."""
    board = left_board(mesh, WHITE)
    board.area(rectangle(y - 65, y + 65, 1610, 1750), "marking_dark", 1)
    board.area(rectangle(y - 52, y + 52, 1622, 1680), WHITE, 2)
    return mesh


def on_vtu_half():
    return reservation(side_data("Corail Vtu", VTU.pivot), 9965)


def on_vu_half():
    mesh = side_data("Corail Vu", VU.pivot)
    mesh.add(number_panel("50 87 50-70 126-9", 60, False)(0))
    plate(mesh, 10370, "2", "11 - 106", ("Couchettes", "Non fumeurs"))
    plate(mesh, -10370, "2", "11 - 106", ("Couchettes", "Non fumeurs"))
    return mesh
