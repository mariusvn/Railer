"""Dial faces, labels and printed plates of the cab: one image, `cab_prints.png`.

python assets/cad/bb63500/cab_prints.py IMAGE.png

Everything is our own drawing: no brand, no logo.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb63500.cab_frame import AMMETER, BUTTONS, GAUGES, PANELS, RECORDER_DIAL, SWITCH_STEP, SWITCHES, dot  # noqa: E402
from assets.cad.z27500 import cab_dials  # noqa: E402
from assets.cad.z27500.cab_dials import INK, WHITE, Canvas, Dial, Print, packed  # noqa: E402

IMAGE_SIZE, OVERSAMPLING = cab_dials.IMAGE_SIZE, cab_dials.OVERSAMPLING
YELLOW, BLUE, FACE = (224, 196, 40), (96, 160, 190), (18, 19, 20)
DIALS = {
    "bar_10": Dial(225, 270, 10), "bar_6": Dial(225, 270, 6), "engine": Dial(225, 270, 20), "charge": Dial(230, 260, 10), "speed": Dial(232, 256, 150),
    # Its axis is below the window of the instrument.
    "ammeter": Dial(-32, 64, 15),
}  # fmt: skip


def draw_gauge(canvas):
    dial, radius = DIALS[canvas.item.text], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, FACE)
    canvas.scale_ring(dial, radius * 0.93, 0.1 if dial.end_value == 6 else 0.2, 0.5, 1, 1, radius * 0.15, radius * 0.66)
    canvas.disc(0, 0, radius * 0.34, BLUE)
    canvas.disc(0, 0, radius * 0.17, FACE)
    canvas.text(0, radius * 0.45, "bar", radius * 0.12, WHITE)


def draw_engine(canvas):
    """Revolutions of the engine, black on white."""
    dial, radius = DIALS["engine"], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, (214, 212, 200))
    canvas.scale_ring(dial, radius * 0.92, 0.5, 1, 2, 2, radius * 0.13, radius * 0.66, INK)
    canvas.text(0, -radius * 0.34, "tr/mn", radius * 0.11, INK)
    canvas.text(0, -radius * 0.55, "x 100", radius * 0.1, INK)


def draw_charge(canvas):
    dial, radius = DIALS["charge"], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, (30, 31, 32))
    canvas.scale_ring(dial, radius * 0.9, 1, 5, 5, 5, radius * 0.17, radius * 0.56)
    canvas.text(0, -radius * 0.45, "A", radius * 0.2, WHITE)


def draw_ammeter(canvas):
    """Wide window: an arc of hundreds of amperes."""
    dial, item = DIALS["ammeter"], canvas.item
    canvas.box(0, 0, item.width, item.height, (206, 204, 190))
    canvas.centre = canvas.at(0, -62)
    for value in range(0, 16):
        angle, length = dial.angle(value), 9 if value % 5 == 0 else 5
        canvas.line([canvas.polar(80, angle), canvas.polar(80 - length, angle)], (176, 30, 24) if value > 12 else INK, 1)
        if value % 5 == 0:
            canvas.text(*canvas.polar(66, angle), str(value), 5.4, INK, bold=0.02)
    canvas.line([canvas.polar(80, dial.angle(15 * k / 40)) for k in range(41)], INK, 0.6)
    canvas.text(0, 50, "A x 100", 4, INK)


def draw_speed(canvas):
    """Face of the speed recorder."""
    dial, radius = DIALS["speed"], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, FACE)
    canvas.scale_ring(dial, radius * 0.94, 2, 10, 10, 10, radius * 0.105, radius * 0.7)
    canvas.text(0, radius * 0.3, "km/h", radius * 0.1, WHITE)
    canvas.disc(0, -radius * 0.42, radius * 0.2, outline=WHITE, line=0.5)
    for k in range(12):
        a = k * 30
        x, y = 0, -radius * 0.42
        canvas.line([(x + radius * 0.2 * math.sin(math.radians(a)), y + radius * 0.2 * math.cos(math.radians(a))), (x + radius * 0.16 * math.sin(math.radians(a)), y + radius * 0.16 * math.cos(math.radians(a)))], WHITE, 0.5)


def draw_small(canvas):
    """Engraved plate: white letters on black."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (22, 22, 23))
    lines = item.text.split("\n")
    pitch = item.height / (len(lines) + 0.35)
    for index, text in enumerate(lines):
        size = min(pitch * 0.62, (item.width - 3) / max(len(text), 1) / 0.86)
        canvas.text(0, ((len(lines) - 1) / 2 - index) * pitch, text, size, WHITE, bold=0.02)


def draw_warning(canvas):
    """Yellow reminder of the largest currents."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, YELLOW)
    canvas.text(0, 17, "INTENSITE", 6.2, INK, bold=0.03)
    canvas.text(0, 7, "A NE PAS DEPASSER", 5, INK, bold=0.02)
    for y, text in ((-5, "AU DEMARRAGE : 1500 A"), (-15, "EN REGIME CONTINU : 1200 A")):
        canvas.text(0, y, text, 3.4, INK)


def draw_limit(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (189, 181, 156))
    canvas.text(0, 18, "Vitesse limite", 15, (150, 44, 30))
    canvas.text(0, -16, "90 km/h", 22, (150, 44, 30), bold=0.02)


def draw_number(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (189, 181, 156))
    canvas.text(0, 0, canvas.item.text, min(canvas.item.height * 0.62, canvas.item.width / len(canvas.item.text) / 0.95), INK, bold=0.03)


def draw_electric(canvas):
    """Red label of a door that hides live parts."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (176, 36, 28))
    for y, text, size in ((30, "APPAREILLAGE ELECTRIQUE", 5.4), (8, "DEFENSE D'OUVRIR", 8.6), (-14, "SANS AVOIR COUPE", 5), (-26, "LE COMMUTATEUR GENERAL", 5)):
        canvas.text(0, y, text, size, (236, 228, 216), bold=0.02)


def draw_sheet(canvas):
    """Instructions, in words of our own."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (26, 27, 29))
    top = item.height / 2
    canvas.text(0, top - 14, "VEILLE AUTOMATIQUE", 5.4, WHITE, bold=0.02)
    canvas.disc(-34, 20, 15, outline=WHITE, line=1.2)
    canvas.line([(-34, 20), (-10, 6), (24, 6)], WHITE, 1.2)
    canvas.box(34, 14, 26, 30, outline=WHITE, line=1)
    for index in range(7):
        canvas.line([(-44, -14 - index * 9), (44 - (18 if index % 3 == 2 else 0), -14 - index * 9)], (190, 190, 186), 1.1)


def draw_plate(canvas):
    """Small white plate of the recorder."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (222, 221, 212))
    lines = item.text.split("|")
    for index, text in enumerate(lines):
        canvas.text(0, item.height / 2 - (index + 0.7) * item.height / (len(lines) + 0.4), text, min(4.2, item.width / max(len(text), 1) / 0.9), INK, bold=0.01)


def small(name, panel, u, v, text, width=40, height=11, lift=4.4, angle=0):
    return Print(f"label_{name}", panel, u, v, width, height, lift, draw_small, text, angle, 17)


FACES = {"main": ("bar_10", draw_gauge), "equalising": ("bar_10", draw_gauge), "cylinder": ("bar_6", draw_gauge), "engine": ("engine", draw_engine), "charge": ("charge", draw_charge)}
PRINTS = [
    *(Print(f"gauge_{name}", "dials", u, v, 2 * (r - 8), 2 * (r - 8), 8, FACES[name][1], FACES[name][0], scale=11, outline="round") for name, (u, v, r) in GAUGES.items()),
    Print("ammeter", "dials", *AMMETER, 104, 46, 9, draw_ammeter, scale=10),
    Print("warning", "dials", -88, 62, 116, 56, 4.6, draw_warning, scale=10),
    Print("recorder_left", "recorder", -66, -96, 38, 56, 7.2, draw_plate, "VERIFIE|EN|ATELIER|63977", scale=10), Print("recorder_right", "recorder", 62, -84, 44, 30, 7.2, draw_plate, "ROUES|1050 mm", scale=10),
    Print("speed", "recorder", *RECORDER_DIAL, 156, 156, 2, draw_speed, scale=10, outline="round"),
    small("main", "dials", -250, -66, "CONDUITE GENERALE - RES. PRINCIPAL", 92, 11), small("equalising", "dials", -392, -112, "RES. EGALISATEUR", 56, 9), small("cylinder", "dials", -102, -117, "CYL. DE FREIN", 50, 9),
    small("engine", "dials", 72, -20, "MOTEUR DIESEL", 54, 9), small("charge", "dials", 252, -42, "CHARGE BATTERIE", 54, 9), small("ammeter", "dials", 176, -72, "TRACTION", 40, 10),
    small("fan", "dials", 404, 22, "VENTILATION", 48, 9), small("light", "dials", 404, -86, "ECLAIRAGE", 48, 9),
    *(small(f"{name}_left", "table", u, v - 27, text, 44, 10) for (name, (u, v)), text in zip(BUTTONS.items(), ("VIGILANCE", "POMPE GO", "LANCEMENT", "ARRET", "SHUNTAGE", "URGENCE"))),
    *(small(f"{name}_right", "table", -u, v - 27, text, 44, 10) for (name, (u, v)), text in zip(BUTTONS.items(), ("VIGILANCE", "POMPE GO", "LANCEMENT", "ARRET", "SHUNTAGE"))),
    *(small(f"switches_{side}", "table", u + 1.5 * SWITCH_STEP, v - 47, "FANAUX AV   FANAUX AR   PUPITRE   CABINE", 128, 11, 6.4) for side, (u, v) in SWITCHES.items()),
    small("lamp_slide", "table", -182, 36, "PATINAGE", 36, 9), small("lamp_signal", "table", -182, 86, "SIGNAL", 36, 9), small("lamp_urgent", "table", -128, 86, "FREIN URG.", 36, 9),
    small("lamp_slide_right", "table", 182, 36, "PATINAGE", 36, 9), small("lamp_defect_right", "table", 182, 86, "DEFAUTS", 36, 9),
    Print("electric_left", "left_side", -3240, 1960, 130, 84, 2, draw_electric, scale=6), Print("electric_right", "right_side", 3260, 1900, 130, 84, 2, draw_electric, scale=6),
    Print("limit", "front_wall", 340, 3214, 190, 76, 1, draw_limit, scale=5), Print("post_1", "front_wall", 700, 3246, 130, 30, 1, draw_number, "POSTE 1", scale=6),
    Print("number", "front_wall", 700, 3200, 130, 40, 1, draw_number, "63977", scale=6), Print("sheet", "front_wall", -482, 3180, 104, 140, 1, draw_sheet, scale=6),
    Print("post_2", "rear_wall", 720, 3210, 130, 30, 1, draw_number, "POSTE 2", scale=6),
]  # fmt: skip
PLACES = packed(PRINTS)


def texture_coordinates(node, position, centre, normal):
    """For assets/blender/optimize.py. Positions in the axes of the locomotive, in millimetres."""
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
    for item in PRINTS:
        item.draw(Canvas(image, *PLACES[item.name], item))
    image.resize(IMAGE_SIZE, Image.LANCZOS).save(sys.argv[1], optimize=True)
    print(f"{sys.argv[1]}: {len(PRINTS)} prints")
