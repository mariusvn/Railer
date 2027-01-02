"""The wagons that only carry: Sgnss for containers, Snps for logs, Samms for what is very heavy. Dimensions: REFERENCES.md."""

from types import SimpleNamespace

from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, rod, tube
from . import running_gear
from .inscriptions import Board, flat_side
from .running_gear import SIDES, belly

BUFFER = running_gear.BUFFER_LENGTH


def beam_bolts(mesh, paint, beam):
    bolts(mesh, paint, [(x, beam, z) for x in (-330, -250, 250, 330) for z in (930, 1040, 1150)], (0, -1, 0), 34, 13)


# ---------------------------------------------------------------- containers
SGNSS_FACE, SGNSS_BEAM, SGNSS_PIVOT, SGNSS_PAINT = -9800, -9180, 7030, "sgnss_blue"
# Where the corners of a 40 foot and of a 20 foot container stand.
CORNERS = (-9070, -3214, -2912)


def sgnss_half(level):
    mesh, paint = FacetMesh(), SGNSS_PAINT
    for side in SIDES:
        belly(mesh, paint, side, (1150, 1164), 1140, (SGNSS_BEAM + 40, (-5760, 960)), (-3400, 350), (1060, 1200) if level < 2 else None)
        if level < 2:
            for y in CORNERS:
                # Plate and folding pin of a corner.
                mesh.box("hook_yellow", across(side, 1045, 1225), (y - 90, y + 90), (1128, 1156))
                if level == 0:
                    chamfered_box(mesh, "hook_yellow", across(side, 1095, 1165), (y - 40, y + 40), (1156, 1200), 14)
        if level == 0:
            for y in (-5000, -3300, -2050, -700):
                mesh.box(paint, across(side, 1164, 1196), (y - 7, y + 7), (366 if y > -3400 else 800, 1124), without=("top", "bottom"))
            x = side * 1390
            tube(mesh, "step_zinc", [(x, SGNSS_BEAM + 60, 1120), (x, SGNSS_BEAM + 60, 2180), (x, SGNSS_BEAM + 340, 2180), (x, SGNSS_BEAM + 340, 1120)], 17, 4 if detail_shapes.is_lean else 12, 1)
            mesh.box(paint, across(side, 1200, 1410), (SGNSS_BEAM + 30, SGNSS_BEAM + 380), (1090, 1124))
    mesh.box(paint, (-1310, 1310), (SGNSS_BEAM, SGNSS_BEAM + 70), (850, 1140))
    if level < 2:
        for y in (-5300, -3060, -1000):
            mesh.box(paint, (-1150, 1150), (y - 60, y + 60), (900, 1100), without=("left", "right"))
        mesh.box(paint, (-1150, 1150), (-SGNSS_PIVOT - 260, -SGNSS_PIVOT + 260), (945, 1135), without=("left", "right"))
        mesh.box(paint, (-210, 210), (SGNSS_BEAM + 70, -SGNSS_PIVOT - 260), (900, 1130), without=("front", "rear"))
    if level == 0:
        for side in SIDES:
            for y0, y1 in ((-5240, -3120), (-3000, -1060)):
                mesh.closed(paint, running_gear.slab(940, 1000, y0, 960, y1, 960, 60) if side > 0 else running_gear.slab(-1000, -940, y0, 960, y1, 960, 60))
        beam_bolts(mesh, paint, SGNSS_BEAM)
    mesh.add(running_gear.end_gear(SGNSS_FACE, level))
    if not detail_shapes.is_lean:
        for side in SIDES:
            board = Board(mesh, flat_side(side, 1164))
            board.text(side * -7030, 1010, 62, "19,6 m", is_centred=True)
        board = Board(mesh, flat_side(1, 1164))
        # The number of the game hangs on the left of this.
        board.identity(-620, 590, "MEDIT", "33874575118", "Sgnss 60'", 64)
        board.loads(-3240, 640, (("A", "45,0"), ("B", "53,0"), ("C", "63,0"), ("D", "71,0")), 1.15)
        Board(mesh, flat_side(-1, 1164)).labels(700, 560, 340, 250)
    return mesh


def sgnss_details(level):
    mesh = FacetMesh()
    running_gear.air_brake(mesh, 560, -2600, -1500, 640, level)
    rod(mesh, "wagon_black", (330, -9000, 860), (330, 9000, 860), 19, 6)
    running_gear.hand_wheel(mesh, 1, 1230, 2400, 760, level)
    running_gear.hand_wheel(mesh, -1, 1230, 2400, 760, level)
    return mesh


# ---------------------------------------------------------------- logs
SNPS_FACE, SNPS_BEAM, SNPS_PIVOT, SNPS_PAINT = -10420, -9800, 7900, "snps_brown"
STAKES = (-7900, -5625, -3375, -1125)


def snps_half(level):
    mesh, paint = FacetMesh(), SNPS_PAINT
    for side in SIDES:
        belly(mesh, paint, side, (1316, 1330), 1280, (SNPS_BEAM + 40, (-5900, 1060)), (-4400, 576), (1240, 1352) if level < 2 else None)
        for y in STAKES:
            for shift in (-88, 88) if level < 2 else (0,):
                wide = 52 if level < 2 else 130
                # Posts of steel, narrower at their top, and the pocket that holds both.
                mesh.prism(paint, "y", [(side * 1362, 900), (side * 1482, 900), (side * 1476, 3200), (side * 1420, 3280), (side * 1362, 3280)], (y + shift - wide, y + shift + wide))
            if level == 0:
                mesh.box(paint, across(side, 1352, 1500), (y - 175, y + 175), (960, 1180))
                mesh.closed("hook_yellow", running_gear.slab(*across(side, 1500, 1516), y + 150, 1130, y + 420, 860, 46))
        if level == 0:
            running_gear.rope_hook(mesh, side, SNPS_FACE + 1330)
            for y in (-9000, -6700, -4500, -2250, -150):
                mesh.box(paint, across(side, 1330, 1350), (y - 7, y + 7), (592 if y > -4400 else 1076, 1264), without=("top", "bottom"))
    mesh.box(paint, (-1330, 1330), (SNPS_BEAM, SNPS_BEAM + 70), (850, 1280))
    for y in STAKES:
        # Bolster under the logs.
        mesh.box(paint, (-1316, 1316), (y - 110, y + 110), (1100, 1290), without=("left", "right"))
    if level < 2:
        for side in SIDES:
            mesh.box(paint, across(side, 330, 430), (SNPS_BEAM + 70, 0), (960, 1262), without=("front", "rear"))
        mesh.box(paint, (-1316, 1316), (-SNPS_PIVOT - 260, -SNPS_PIVOT + 260), (945, 1100), without=("left", "right", "top"))
        for y in (-9100, -6750, -4500, -2250):
            mesh.box(paint, (-1316, 1316), (y - 45, y + 45), (1120, 1262), without=("left", "right"))
    if level == 0:
        beam_bolts(mesh, paint, SNPS_BEAM)
    mesh.add(running_gear.end_gear(SNPS_FACE, level))
    if not detail_shapes.is_lean:
        for side in SIDES:
            sill = Board(mesh, flat_side(side, 1330))
            sill.text(side * -9300, 1140, 62, "20,84 m", is_centred=True)
        board = Board(mesh, flat_side(1, 1330))
        board.identity(-860, 650, "SYLVA", "33874723089", "Snps", 66)
        board.loads(-4260, 690, (("A", "39,0"), ("B", "47,0"), ("C", "57,0"), ("D", "63,0")), 1.25)
        board.text(-4260, 860, 62, "24 990 kg")
        Board(mesh, flat_side(-1, 1330)).labels(300, 700, 380, 300)
    return mesh


def snps_details(level):
    mesh = FacetMesh()
    running_gear.air_brake(mesh, 700, -3000, -1900, 780, level)
    rod(mesh, "wagon_black", (560, -9700, 900), (560, 9700, 900), 19, 6)
    for side in SIDES:
        running_gear.hand_wheel(mesh, side, 1400, side * -4760, 950, level, 200)
    return mesh


# ---------------------------------------------------------------- very heavy
SAMMS_FACE, SAMMS_BEAM, SAMMS_PIVOT, SAMMS_PAINT = -8200, -7580, 4200, "samms_dark"


def samms_half(level):
    mesh, paint = FacetMesh(), SAMMS_PAINT
    for side in SIDES:
        belly(mesh, paint, side, (1484, 1500), 1292, (SAMMS_BEAM + 40, (-7000, 1050)), (-4480, 690), (1400, 1516) if level < 2 else None)
        if level == 0:
            for y in (-6400, -4230, -2130):
                # Pocket of a stake, empty under the tracks.
                mesh.box("step_zinc", across(side, 1500, 1560), (y - 70, y + 70), (1120, 1290))
            for y in range(-7200, 0, 900):
                # Ring for the chains.
                chamfered_box(mesh, "hook_yellow", across(side, 1500, 1530), (y - 30, y + 30), (1040, 1100), 6)
            running_gear.rope_hook(mesh, side, SAMMS_FACE + 1330)
    mesh.box(paint, (-1484, 1484), (SAMMS_BEAM, SAMMS_BEAM + 80), (850, 1292))
    mesh.box("deck_wood", (-1490, 1490), (SAMMS_BEAM, 0), (1262, 1300), without=("rear",))
    # Low board of the end.
    mesh.box(paint, (-1440, 1440), (SAMMS_BEAM + 10, SAMMS_BEAM + 60), (1300, 1710), without=("bottom",))
    if level == 0:
        for x in (-1300, -650, 0, 650, 1300):
            mesh.box(paint, (x - 40, x + 40), (SAMMS_BEAM - 22, SAMMS_BEAM + 10), (1180, 1700), without=("rear",))
        beam_bolts(mesh, paint, SAMMS_BEAM)
    if level < 2:
        mesh.box("wagon_black", (-1400, 1400), (-SAMMS_PIVOT - 300, -SAMMS_PIVOT + 300), (950, 1262), without=("top",))
        for side in SIDES:
            mesh.box("wagon_black", across(side, 500, 640), (SAMMS_BEAM + 80, 0), (960, 1262), without=("front", "rear", "top"))
    if not detail_shapes.is_lean:
        for k in range(38):
            y = SAMMS_BEAM + 200 * k
            wood = ("deck_wood", "deck_wood_old", "deck_wood", "deck_wood_pale")[(k * 7 + k // 3) % 4]
            mesh.box(wood, (-1486, 1486), (y + 4, min(y + 196, -1)), (1300, 1306), without=("bottom",))
            bolts(mesh, "dirty_steel", [(x, y + 100, 1306) for x in (-1380, -570, 570, 1380)], (0, 0, 1), 24, 5, washer=False)
        for side in SIDES:
            sill = Board(mesh, flat_side(side, 1500))
            sill.text(side * -6000, 1130, 62, "16,4 m", is_centred=True)
        board = Board(mesh, flat_side(1, 1500))
        board.identity(-1240, 750, "ARMEE", "33874862947", "Samms", 62)
        board.loads(-3900, 1090, (("A", "44,0"), ("B2", "56,0"), ("C", "65,0"), ("D", "74,0")))
        board.text(-3330, 1090, 44, "31 000 kg")
        Board(mesh, flat_side(-1, 1500)).labels(600, 800, 380, 300)
    mesh.add(running_gear.end_gear(SAMMS_FACE, level))
    return mesh


def samms_details(level):
    mesh = FacetMesh()
    running_gear.air_brake(mesh, 950, -650, 450, 760, level)
    for side in SIDES:
        running_gear.hand_wheel(mesh, side, 1560, side * -300, 1000, level)
    return mesh


SGNSS = SimpleNamespace(half=sgnss_half, details=sgnss_details)
SNPS = SimpleNamespace(half=snps_half, details=snps_details)
SAMMS = SimpleNamespace(half=samms_half, details=samms_details)
