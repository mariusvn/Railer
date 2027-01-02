"""Dial faces, labels and printed plates of the cab: one image, `cab_prints.png`.

python assets/cad/bb7200/cab_prints.py IMAGE.png

Everything is our own drawing: words as on the real desk, no brand, no logo.
"""

import math
import sys
from dataclasses import replace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb7200.cab_frame import *  # noqa: E402, F403
from assets.cad.z27500 import cab_dials  # noqa: E402
from assets.cad.z27500.cab_dials import INK, WHITE, Canvas, Dial, Print, draw_kvb, draw_kvb_cap, packed  # noqa: E402

IMAGE_SIZE, OVERSAMPLING = cab_dials.IMAGE_SIZE, cab_dials.OVERSAMPLING
LABEL, LABEL_INK, YELLOW, BLUE, FACE = (214, 190, 104), (44, 36, 18), (226, 186, 52), (104, 176, 206), (17, 18, 19)
CREAM = (186, 176, 156)
DIALS = {"bar_10": Dial(212, 296, 10), "bar_6": Dial(212, 296, 6), "speed": Dial(240, 240, 220)}


def draw_gauge(canvas):
    dial, radius = DIALS[canvas.item.text], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, FACE)
    canvas.scale_ring(dial, radius * 0.95, 0.1, 0.5, 1, 1, radius * 0.15, radius * 0.66)
    canvas.disc(0, 0, radius * 0.37, BLUE)
    canvas.disc(0, 0, radius * 0.18, FACE)
    canvas.text(0, radius * 0.47, "bar", radius * 0.11, WHITE)
    canvas.box(0, -radius * 0.72, radius * 0.42, radius * 0.14, (190, 192, 188))
    canvas.text(0, -radius * 0.72, "CL 1", radius * 0.08, INK)


def draw_speed(canvas):
    dial, radius = DIALS["speed"], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, (30, 36, 44))
    canvas.scale_ring(dial, radius * 0.95, 5, 10, 20, 20, radius * 0.1, radius * 0.72)
    canvas.disc(0, 0, radius * 0.24, outline=WHITE, line=0.8)
    canvas.text(0, -radius * 0.62, "km/h", radius * 0.14, WHITE, bold=0.02)


def draw_clock(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (24, 25, 26))
    reach = canvas.item.width / 2 - 4
    for index in range(60):
        angle, length = index * 6, 5 if index % 5 == 0 else 3
        canvas.line([canvas.polar(reach, angle), canvas.polar(reach - length, angle)], WHITE, 1 if index % 5 == 0 else 0.5)
    for text, angle in (("12", 0), ("3", 90), ("6", 180), ("9", 270)):
        canvas.text(*canvas.polar(reach - 10, angle), text, 4, WHITE)


def draw_wheels(canvas):
    """Settings of the train for the speed control. The wheels themselves are parts."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (17, 18, 19))
    for x, text in ((-70, "V"), (-36, "L"), (-2, "D")):
        canvas.text(x, 13, text, 4, WHITE, bold=0.03)
    for x, _ in DRUMS.values():
        canvas.box(x, -4, 10, 18, (6, 6, 7), (70, 72, 72), 0.4)
    for x, text in ((56, "VO"), (72, "ME"), (88, "MA")):
        canvas.text(x, 13, text, 3.6, WHITE, bold=0.03)
        canvas.line([(x, 10), (x * 0.5 + 36, 6)], WHITE, 0.8)
    for x in range(26, 46, 4):
        for y in range(-11, 8, 4):
            canvas.disc(x, y, 1.1, (4, 4, 4))


def draw_drum(canvas):
    """The ten digits of a wheel of the KVB, side by side."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (28, 29, 31))
    for digit in range(10):
        canvas.text((digit - 4.5) * canvas.item.width / 10, 0, str(digit), 6.6, WHITE, bold=0.02)


def draw_digits(canvas):
    """Front of the digital speedometer. Its window is a part of its own."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (19, 20, 21))
    canvas.box(0, 5, 94, 36, (9, 10, 11), (44, 46, 47), 0.6)
    for x, text in ((-58, "-"), (58, "+")):
        canvas.draw.ellipse([*canvas.at(x - 7, 8 + 11), *canvas.at(x + 7, 8 - 11)], fill=(214, 216, 214))
        canvas.box(x, 8, 8, 2, INK)
        if text == "+":
            canvas.box(x, 8, 2, 8, INK)
    canvas.draw.ellipse([*canvas.at(-6, -22 + 3), *canvas.at(6, -22 - 3)], fill=(196, 200, 204))
    for x in (-16, 16):
        canvas.disc(x, -22, 2.4, (58, 60, 60))


def draw_strip(canvas):
    """Upright measuring instrument: a scale on both sides of its slot."""
    end, unit_ = canvas.item.text.split("|")
    height, half = canvas.item.height, canvas.item.width / 2
    canvas.box(0, 0, canvas.item.width, height, (11, 11, 12))
    for index in range(31):
        y = -height / 2 + 8 + index * (height - 14) / 30
        canvas.line([(-half + 4, y), (-half + (11 if index % 5 == 0 else 7.5), y)], WHITE, 0.55)
        if index % 10 == 0:
            canvas.text(-half + 16, y, f"{float(end) * index / 30:.1f}".rstrip("0").rstrip("."), 3, WHITE)
    canvas.box(half - 7, 0, 3, height - 14, (70, 74, 78))
    canvas.text(half - 12, -height / 2 + 4, unit_, 4.4, WHITE, bold=0.02)


def draw_small(canvas):
    """Engraved plate: black letters on yellow, as everywhere on this desk."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, LABEL)
    lines = item.text.split("\n")
    pitch = item.height / (len(lines) + 0.35)
    for index, line in enumerate(lines):
        size = min(pitch * 0.6, (item.width - 9) / max(len(line), 1) / 0.86)
        canvas.text(0, ((len(lines) - 1) / 2 - index) * pitch, line, size, LABEL_INK, bold=0.02)


def draw_grid(canvas):
    """Holes of a loudspeaker, in a round pattern."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (35, 36, 39))
    reach = canvas.item.width / 2 - 3
    for row in range(-7, 8):
        for column in range(-7, 8):
            x, y = (column + (row % 2) / 2) * 7.4, row * 6.4
            if math.hypot(x, y) < reach:
                canvas.disc(x, y, 2.7, (5, 5, 6), (96, 96, 94), 0.5)


def draw_signals(canvas):
    """Every lamp is off here. Those the engine lights are parts of their own, laid over the print."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (34, 40, 40))
    names = {"line_breaker": "DJ", "emergency_brake": "URG", "ventilation": "VE", "doors": "P", "brake_applied": "(O)", "sanding": "SA", "wheel_slide": "-II-", "fep": "FEP"}
    for name, text in names.items():
        canvas.text(*SIGNAL_SQUARES[name], text, 4.6, (70, 54, 40))


def draw_screen(canvas):
    """Radio of the ground to the train: keys around a dark display."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (25, 27, 30))
    canvas.box(8, 2, 78, 104, (15, 19, 26), (196, 198, 198), 0.8)
    for index in range(9):
        y = 50 - index * 12
        canvas.box(-46, y, 9, 9, outline=WHITE, line=0.7)
        canvas.text(-46, y, f"S{index + 1}", 2.6, WHITE)
    for index in range(5):
        x = -14 + index * 13
        canvas.box(x, -66, 10, 9, outline=WHITE, line=0.7)
        canvas.text(x, -66, f"F{index + 1}", 2.6, WHITE)
    orange = (206, 116, 40)
    for x, y, colour in ((-44, 72, orange), (-31, 72, orange), (-18, 72, orange), (-18, 87, orange), (-5, 72, WHITE), (8, 80, WHITE), (8, 65, WHITE)):
        canvas.box(x, y, 10, 11, outline=colour, line=0.9)
        canvas.line([(x - 2.5, y), (x + 2.5, y)], colour, 0.8)
    canvas.disc(-46, -66, 6, outline=WHITE, line=0.9)
    canvas.line([(-46, -69), (-46, -63)], WHITE, 0.9)
    for index in range(4):
        canvas.line([(-22, 42 - index * 6), (34 - 9 * (index % 3), 42 - index * 6)], (62, 72, 84), 1)
    canvas.box(8, -41, 70, 8, (30, 36, 46))


def draw_switch_names(canvas):
    """Plate between both rows of tumblers."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (16, 17, 18))
    top = ("DISJONCTEUR", "ENCLENCH. D.J.", "COMPR. AUTO.", "COMPR. DIRECT", "VENTILATEUR", "CHAUFFAGE", "VITRE CHAUFF.", "FEUX ROUGES", "")
    low = ("CABINE", "FICHE HORAIRE", "PUPITRE", "FANAL GAUCHE", "FANAL DROIT", "PROJECTEURS", None, "ANNUL.ALARME V.A.", "ESSAI V.A.")
    for row, names in ((1, top), (-1, low)):
        for index, name in enumerate(names):
            if name is None:
                continue
            is_double = index + 1 < len(names) and names[index + 1] is None
            x, width = (index - 4 + is_double / 2) * SWITCH_STEP, SWITCH_STEP * (1 + is_double)
            canvas.box(x, row * 6.5, width, 12, outline=(170, 196, 214), line=0.35)
            words = name.split(" ")
            for line, word in enumerate(words):
                canvas.text(x, row * 6.5 + (len(words) - 1) * 2 - line * 4, word, min(2.5, (width - 4) / max(len(word), 1) / 0.9), WHITE)


def draw_intensity(canvas):
    """Scale of the wheel, seen through the slot of its housing."""
    half = canvas.item.width / 2
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (22, 23, 24))
    canvas.shape([(-half + 4, -5), (half - 4, -5), (half - 4, 7), (-half + 4, -2)], (206, 208, 206))
    canvas.shape([(half - 22, -5), (half - 4, -5), (half - 4, 7), (half - 22, 5)], (196, 222, 26))
    canvas.text(26, -1, "INTENSITE", 4.4, INK, bold=0.02)


def draw_gate(canvas):
    """Plate of the reverser."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (17, 18, 19))
    for x, y, text in ((0, 38, "AVANT"), (36, 0, "0"), (0, -38, "ARRIERE")):
        canvas.text(x, y, text, 4.6, WHITE, bold=0.02)


def draw_set_speed(canvas):
    """Scale of the set speed: brake, zero, traction, then tens of km/h."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (40, 40, 42))
    canvas.text(-26, 40, "MOTEUR CONTINU", 6, (196, 198, 198), bold=0.03)
    for index, text in enumerate(("F", "0", "T", "20", "40", "60", "80", "100", "120", "140", "160")):
        angle = 118 + index * 11.6
        canvas.line([canvas.polar(42, angle), canvas.polar(38, angle)], (190, 192, 192), 1)
        canvas.text(*canvas.polar(47, angle), text, 3.6, (214, 216, 214), bold=0.02)


def draw_board(canvas):
    """Board on the left wall: cab, number, speed limit, brake regime, and a sheet of reminders."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, CREAM, (120, 112, 98), 1)
    canvas.box(70, 104, 76, 22, (226, 224, 214))
    canvas.text(70, 104, "POSTE 1", 13, INK, bold=0.03)
    canvas.text(70, 62, "407338", 33, INK, bold=0.05)
    canvas.box(70, 18, 116, 42, (226, 224, 214))
    canvas.text(70, 28, "VITESSE LIMITE", 9, (176, 40, 32), bold=0.02)
    canvas.text(70, 8, "160 km/h", 14, (176, 40, 32), bold=0.03)
    canvas.box(70, -32, 200, 38, (28, 28, 30))
    for y, text in ((-24, "NOMBRE MAXIMAL DE"), (-41, "PERSONNES ADMISES : 4")):
        canvas.text(70, y, text, 9, WHITE, bold=0.02)
    canvas.disc(70, -92, 34, outline=YELLOW, line=5)
    canvas.text(70, -92, "K", 34, YELLOW, bold=0.05)
    canvas.box(-108, -14, 148, 210, (232, 232, 226), (150, 150, 144), 0.8)
    for row in range(12):
        y = 74 - row * 16
        canvas.box(-170, y, 9, 8, (50, 50, 52) if row % 3 else (190, 60, 48))
        for line in range(2):
            canvas.line([(-156, y + 3 - line * 6), (-46 - 20 * ((row + line) % 3), y + 3 - line * 6)], (130, 130, 128), 1)


def draw_failure(canvas):
    """What to do when the driver is taken ill. Layout as on the photo, words of our own."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (18, 18, 19))
    canvas.text(0, 84, "MALAISE DU CONDUCTEUR", 5.6, WHITE, bold=0.03)
    canvas.text(0, 74, "POUR ARRETER LE TRAIN", 4.4, WHITE)
    canvas.box(0, 38, 92, 46, outline=WHITE, line=1)
    canvas.disc(-22, 38, 12, outline=WHITE, line=1.2)
    canvas.disc(4, 38, 9, outline=WHITE, line=1.2)
    canvas.line([(18, 24), (40, 52)], WHITE, 1.4)
    for index, lines in enumerate((("ENFONCER LE", "BOUTON ROUGE"), ("BAISSER LES", "PANTOGRAPHES"), ("SERRER A FOND", "LE FREIN"))):
        y = -4 - index * 32
        canvas.disc(-44, y, 7, outline=WHITE, line=1.2)
        canvas.text(-44, y, str(index + 1), 6, WHITE)
        for line, text in enumerate(lines):
            canvas.text(8, y + 5 - line * 10, text, 5.4, WHITE)


def draw_parking(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (36, 52, 128), (224, 226, 230), 2)
    canvas.disc(-26, 16, 13, outline=(224, 196, 60), line=3)
    canvas.disc(22, 14, 17, (200, 204, 214))
    canvas.box(0, -22, canvas.item.width - 8, 24, (224, 226, 230))
    canvas.text(0, -17, "AVEZ-VOUS DESSERRE", 5, (36, 52, 128), bold=0.03)
    canvas.text(0, -27, "LE FREIN A MAIN ?", 5, (36, 52, 128), bold=0.03)


def draw_no_smoking(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (24, 24, 25))
    canvas.disc(0, 0, 25, (230, 228, 222), (186, 42, 36), 5)
    canvas.box(0, 0, 26, 5, (40, 40, 42))
    canvas.line([(-15, 15), (15, -15)], (186, 42, 36), 4)


def draw_ring(canvas):
    """Yellow crown around a knob, with its figures."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (214, 184, 84))
    reach = canvas.item.width / 2 - 5
    for index in range(7):
        canvas.text(*canvas.polar(reach, -100 + index * 32), str(index), 5, LABEL_INK, bold=0.03)


def draw_button_plate(canvas):
    """Black plate behind a chromed button, with its name at the top."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (17, 18, 19), (150, 152, 152), 0.5)
    for line, word in enumerate(item.text.split("|")):
        canvas.text(0, item.height / 2 - 7 - 6 * line, word, 3.8, WHITE, bold=0.02)


def small(name, panel, u, v, text, width=46, height=14, angle=0):
    return Print(f"label_{name}", panel, u, v, width, height, 1.5, draw_small, text, angle, 11)


def on_table(x, y):
    """Coordinates of the table for a place of the cab."""
    return -x, -y


# The desk turns towards the driver on the left: so do its labels, all by the same angle.
WING_TURN = 17
TABLE_LABELS = (
    ("release", 1199, -7103, "DESSERRAGE", 60, 14, WING_TURN), ("neutral", 1284, -6956, "NEUTRE", 54, 14, WING_TURN), ("apply", 1194, -6932, "SERRAGE", 50, 13, WING_TURN),
    ("direct_release", 1036, -7034, "MP.F DIRECT\nDESSERRAGE", 56, 20, WING_TURN), ("direct_apply", 1036, -6938, "SERRAGE", 50, 13, WING_TURN), ("overcharge", 1106, -6969, "Z SUR FPB\nSURCHARGE FPB", 58, 16, WING_TURN), ("great", 1108, -6892, "BP (GD) FPB\nGRAND DEBIT", 58, 19, WING_TURN),
    ("emergency", 1322, -6970, "URGENCE", 50, 13, WING_TURN), ("acknowledge", 322, -6900, "REARMEMENT", 50, 13, 0), ("horn", 112, -6964, "AVERTISSEUR", 50, 13, 0), ("brake_release", 224, -6920, "DESSER. FREIN", 50, 13, 0),
    ("set_speed", -64, -6876, "V.I.  VITESSE IMPOSEE", 84, 12, 0), ("keys", 334, -7072, "PANTO", 40, 12, 0), ("fep_isolation", 922, -7112, "Z (IS) FEP\nISOL - FEP", 50, 16, 0), ("fep_reset", 922, -6973, "BP-FEP", 40, 12, 0),
)  # fmt: skip
STRIP_UNITS = {(0, 0): "2.1|kV", (1, 0): "1.5|kA", (2, 0): "1.5|kA", (1, 1): "0.9|kA", (2, 1): "3.3|kA"}
PRINTS = [
    *(Print(f"gauge_{name}", "gauges", u, v, 2 * (r - 8), 2 * (r - 8), 5, draw_gauge, dial, scale=12, outline="round") for (name, (u, v, r)), dial in zip(GAUGES.items(), ("bar_10", "bar_10", "bar_6"))),
    small("main", "gauges", 12, 40, "RES. PRINCIPAL\nCOND. GENERALE", 54, 17), small("pipe", "gauges", 50, 66, "RES.\nEGALISATEUR", 46, 17), small("cylinder", "gauges", 116, 98, "CYLINDRE\nDE FREIN", 44, 17),
    Print("kvb", "gauges", *KVB, 172, 72, 4, draw_kvb, scale=10), Print("wheels", "gauges", *WHEELS, 190, 34, 5, draw_wheels, scale=9),
    Print("signals", "gauges", *SIGNAL_BOX, 70, 78, 7, draw_signals, scale=9),
    Print("clock", "speed", *CLOCK, 62, 62, 4, draw_clock, scale=10), Print("digits", "speed", *DIGITS, 134, 62, 16, draw_digits, scale=8),
    Print("dial", "meters", *SPEED_DIAL[:2], 2 * (SPEED_DIAL[2] - 8), 2 * (SPEED_DIAL[2] - 8), 5, draw_speed, scale=13, outline="round"),
    *(Print(f"strip_{column}_{row}", "meters", STRIP_COLUMNS[column], STRIP_ROWS[row], 36, 92, 4, draw_strip, text, scale=11) for (column, row), text in STRIP_UNITS.items()),
    small("line", "meters", 20, 187, "U(L)\nLIGNE", 44, 16), small("m1", "meters", 76, 187, "I(M1)\nAMP. MOT 1", 44, 16), small("m2", "meters", 132, 187, "I(M2)\nAMP. MOT 2", 44, 16),
    small("excitation_1", "meters", 76, 25, "I(E1)\nEXCIT. 1", 44, 16), small("excitation_2", "meters", 130, 25, "I(E2)\nEXCIT. 2", 44, 16),
    Print("screen", "screen", *SCREEN, 118, 190, 12, draw_screen, scale=8),
    *(Print(f"grid_{index}", "speakers", u, v, 104, 104, 0.6, draw_grid, scale=6, outline="round") for index, (u, v) in enumerate(GRIDS)),
    small("isolate", "switches", 0, 306, "ISOLEMENT  BLOC 1    BLOC 2    AUXIL.", 170, 13), small("marker", "switches", 46, 176, "CHAUFFAGE\nTRAIN", 50, 17), small("blower", "switches", 30, 62, "DEGIVRAGE\nVITRES", 50, 17),
    Print("ring_switches", "switches", -18, 122, 76, 76, 1, draw_ring, scale=7, outline="round"),
    small("wash", "wing", 46, 236, "ESSUIE\nVITRES", 46, 18), small("light", "wing", 32, 280, "ECLAIRAGE PUPITRE", 76, 13), small("cock", "wing", 46, 40, "RH\nDEGIVR.", 42, 17), small("breaker", "wing", -28, 24, "DJ (ISOLEMENT)", 62, 13),
    Print("ring_light", "wing", -58, 278, 64, 64, 1, draw_ring, scale=7, outline="round"), Print("ring_wipers", "wing", -28, 186, 88, 88, 1, draw_ring, scale=7, outline="round"),
    Print("switch_names", "box", SWITCH_FIRST + 4 * SWITCH_STEP, 0, 252, 26, 2.4, draw_switch_names, scale=12),
    Print("intensity", "lid", 0, -128, 196, 24, 1.6, draw_intensity, scale=9),
    Print("gate", "table", *on_table(*REVERSER), 92, 96, 3, draw_gate, scale=8), Print("set_speed", "table", -SET_SPEED[0], -SET_SPEED[1] + 2, 168, 104, 3, draw_set_speed, scale=6),
    *(replace(small(name, "table", *on_table(x, y), text, width, height, angle), lift=4.5 if name.startswith("fep") else 1.5) for name, x, y, text, width, height, angle in TABLE_LABELS),
    Print("sanding", "sanding", 0, 0, 44, 58, 0.6, draw_button_plate, "SABLAGE", scale=8), Print("sanding_off", "sanding_off", 0, 0, 44, 58, 0.6, draw_button_plate, "ANNULATION|SABLAGE", scale=8),
    Print("no_smoking", "edge", -84, 6, 60, 62, 1.5, draw_no_smoking, scale=8),
    Print("board", "left_wall", 6864, 3010, 360, 260, 4, draw_board, scale=4),
    Print("failure", "post_middle", 0, 44, 124, 196, 1.5, draw_failure, scale=6), Print("parking", "post_middle", 0, -110, 108, 74, 1.5, draw_parking, scale=6),
]  # fmt: skip
PRINTS += [Print(f"kvb_{name.lower()}", "gauges", KVB[0] + x, KVB[1] + KVB_ROW, 14, 14, KVB_CAP_TOP, draw_kvb_cap, name, scale=11) for name, x in KVB_BUTTONS.items() if name != "FC"]
# Small labels are read from close by: 16 pixels per millimetre. The large faces share what is left of the image.
LARGE = {"dial": 11.5, "gauge_main": 11, "screen": 6.5, "board": 3.6, "failure": 5.5, "parking": 5.5, "grid_0": 4.5, "set_speed": 7, "switch_names": 17.5}
PRINTS = [replace(item, scale=16 if item.draw is draw_small else LARGE.get(item.name, item.scale) * 0.67) for item in PRINTS]
# Same picture as another one.
SAME = {"grid_1": "grid_0", "label_direct_apply": "label_apply"}
PRINTS = [replace(item, scale=next((other.scale for other in PRINTS if other.name == SAME.get(item.name)), item.scale)) for item in PRINTS]
# Wrapped around the wheels of the KVB: not a flat face.
DRUM = Print("kvb_drum", "gauges", 0, 0, 90, DRUM_FACE, 0, draw_drum, scale=16)
PLACES = packed([item for item in (*PRINTS, DRUM) if item.name not in SAME])
PLACES |= {name: PLACES[other] for name, other in SAME.items()}


def drum_coordinates(name, position, centre):
    """A wheel has ten flat sides, one for each digit. At rest, one of them faces the driver."""
    along, shown = DRUMS[name]
    local = lambda point: [a - b for a, b in zip(PANELS["gauges"].local(tuple(point)), (WHEELS[0] + along, WHEELS[1] - 4, DRUM_LIFT - DRUM_RADIUS))]
    _, v, w = local(centre)
    turn = round(math.degrees(math.atan2(-v, w)) / 36)
    angle = math.radians(turn * 36)
    u, v, w = local(position)
    across, up = u + 4.5, v * math.cos(angle) + w * math.sin(angle)
    digit, (left, top) = (shown + turn) % 10, PLACES[DRUM.name]
    return (left + (digit * 9 + min(max(across, 0.1), 8.9)) * DRUM.scale) / IMAGE_SIZE[0], (top + min(max(DRUM_FACE / 2 - up, 0.1), DRUM_FACE - 0.1) * DRUM.scale) / IMAGE_SIZE[1]


def texture_coordinates(node, position, centre, normal):
    """For assets/blender/optimize.py. Positions in the axes of the locomotive, in millimetres."""
    if "kvb_wheel" in node:
        return drum_coordinates(node.rsplit("_", 1)[-1], position, centre)
    for item in PRINTS:
        panel = PANELS[item.panel]
        if dot(normal, panel.w) < 0.9:
            continue
        turn = math.radians(-item.angle)
        to_print = lambda a, b: ((a - item.u) * math.cos(turn) - (b - item.v) * math.sin(turn), (a - item.u) * math.sin(turn) + (b - item.v) * math.cos(turn))
        u, v, w = panel.local(tuple(centre))
        x, y = to_print(u, v)
        if abs(w - item.lift) < 0.4 and abs(x) <= item.width / 2 and abs(y) <= item.height / 2:
            x, y = to_print(*panel.local(tuple(position))[:2])
            left, top = PLACES[item.name]
            # Half a pixel inside, so that the neighbours never show.
            column = min(max((x + item.width / 2) * item.scale, 0.5), item.width * item.scale - 0.5)
            row = min(max((item.height / 2 - y) * item.scale, 0.5), item.height * item.scale - 0.5)
            return (left + column) / IMAGE_SIZE[0], (top + row) / IMAGE_SIZE[1]
    raise ValueError(f"no print at {tuple(round(value) for value in centre)}")


if __name__ == "__main__":
    from PIL import Image

    image = Image.new("RGB", [size * OVERSAMPLING for size in IMAGE_SIZE], (60, 60, 60))
    for item in (*PRINTS, DRUM):
        item.draw(Canvas(image, *PLACES[item.name], item))
    image.resize(IMAGE_SIZE, Image.LANCZOS).save(sys.argv[1], optimize=True)
    print(f"{sys.argv[1]}: {len(PRINTS)} prints")
