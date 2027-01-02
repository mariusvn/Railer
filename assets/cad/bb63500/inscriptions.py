"""Numbers and small signs, only in the sculpted model."""

from ..freight_wagons.inscriptions import Board
from ..shared.facets import FacetMesh
from .dimensions import *
from .surfaces import *

NUMBER = "63977"
INK = "shunter_number"


def board(mesh, face, ink=INK):
    """Read from outside: `a` goes to the right of the reader."""
    sign = -1 if face.is_reversed else 1
    return Board(mesh, lambda a, b, depth: face.place(sign * a, b, depth), ink)


def on_hoods():
    mesh = FacetMesh()
    for side in SIDES:
        face = side_face(side, HOOD_HALF_WIDTH)
        sign = -1 if face.is_reversed else 1
        # On the first panel of the large hood.
        board(mesh, face).text(sign * -5735, 2330, 150, NUMBER, lift=1, is_centred=True, weight=0.03)
        board(mesh, face).area(line(*sorted((sign * -5840, sign * -5640)), 2890, 2990), "sign_white", 1)
        for z, words in ((2952, "ATTENTION"), (2908, "AU GABARIT")):
            board(mesh, face).text(sign * -5740, z, 24, words, "danger_red", 2, is_centred=True)
    sign_face = front_face(LARGE_FRONT)
    board(mesh, sign_face).area(line(-90, 90, 2772, 2848), "sign_white", 1)
    board(mesh, sign_face).text(0, 2796, 28, "ATTENTION", "danger_red", 2, is_centred=True)
    return mesh


def on_end():
    mesh = FacetMesh()
    board(mesh, front_face(-FRAME_END)).text(0, 1180, 165, NUMBER, lift=1, is_centred=True, weight=0.03)
    return mesh


def on_chassis():
    mesh = FacetMesh()
    for side in SIDES:
        face = side_face(side, BEAM_WEB)
        sign = -1 if face.is_reversed else 1
        board(mesh, face).area(line(*sorted((sign * -1250, sign * -1130)), 1290, 1350), "sign_red", 1)
        board(mesh, face).area(line(*sorted((sign * -1100, sign * -1010)), 1220, 1260), "sign_white", 1)
    return mesh


def on_cab():
    mesh = FacetMesh()
    for side in SIDES:
        face = side_face(side, HALF_WIDTH)
        sign = -1 if face.is_reversed else 1
        middle = sign * (CAB_FRONT + CAB_REAR) / 2
        board(mesh, face).text(middle, 2150, 150, NUMBER, lift=1, is_centred=True, weight=0.03)
        # Home depot in its frame, and the masses.
        board(mesh, face, "marking_white").frame(middle - 130, middle + 130, 1664, 1730, 7)
        board(mesh, face, "marking_white").text(middle, 1680, 36, "NIMES", lift=1, is_centred=True)
        edge = (CAB_REAR if sign < 0 else CAB_FRONT) * sign + 90
        for row, (words, size) in enumerate((("V 90", 50), ("M 39 t", 50), ("68 t", 80))):
            board(mesh, face, "marking_white").text(edge, 2010 - 75 * row - (30 if row == 2 else 0), size, words, lift=1)
    return mesh
