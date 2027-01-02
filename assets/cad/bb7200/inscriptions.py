"""Numbers and small texts. Only the sculpted model has them, but for the number of each cab: both ends share their texture."""

from ..freight_wagons.inscriptions import Board
from ..shared.facets import FacetMesh
from .dimensions import *

NUMBER = "7338"
INK = "ink"


def board(mesh, side, ink=INK):
    """A long side, read from outside: along the locomotive to the right, height."""
    return Board(mesh, lambda along, height, depth: (side * (HALF_WIDTH - depth), side * along, height), ink)


def on_middle():
    """Number near the cab on the left of the reader, masses and brakes beside the door, maker's plate."""
    mesh = FacetMesh()
    left, right = board(mesh, 1), board(mesh, -1)
    left.text(-4640, 1508, 218, f"40{NUMBER}", lift=1, weight=-0.004)
    for row, words in enumerate(("V   81 t", "M  57 t", "R E 103 t")):
        left.text(-5900, 1590 - 56 * row, 38, words, lift=1, weight=0.01)
    left.text(-5900, 1396, 64, "84 t", lift=1, weight=0.01)
    for at, along in ((left, -4790), (right, 4790)):
        at.text(along, 1246, 40, "TRACTION", lift=6.5, is_centred=True, weight=0.01)
    for at in (left, right):
        sign = -1 if at is left else 1
        for along in (sign * 4480, sign * 760):
            at.text(along, 1092, 34, "7", lift=1)
    return mesh


def on_shell():
    mesh = FacetMesh()
    plate = Board(mesh, lambda a, b, depth: (a, -8398 + depth, b), INK)
    plate.text(0, 1900, 152, NUMBER, lift=1, is_centred=True, weight=0.02)
    for side in SIDES:
        at = board(mesh, side)
        sign = -side
        # Home depot on its dark label, and the sign of the jacking points.
        first = sign * 7078 - 120
        at.area([(first, 1165), (first + 240, 1165), (first + 240, 1241), (first, 1241)], "ink", 1)
        at.text(first + 120, 1184, 38, "Toulouse", "sign_white", 2, is_centred=True, weight=0.015)
        at.text(sign * 7858, 945, 40, "7", "sign_white", 1)
    beam = Board(mesh, lambda a, b, depth: (a, BOX_FRONT + depth, b), INK)
    beam.text(-1330, 1310, 30, "REV 12.11.15", lift=1)
    beam.frame(-1345, -1080, 1296, 1352, 3)
    return mesh


def cab_number(number, level):
    """On both sides of the cab, on the body itself: it stands 1.5 mm out."""
    mesh = FacetMesh()
    for side in SIDES:
        board(mesh, side).text(-side * 7480, 1690, 165, number, lift=1.5, is_centred=True, weight=0.01)
    return mesh
