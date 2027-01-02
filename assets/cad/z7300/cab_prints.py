"""Dial faces, labels and printed plates of the cab: one image, `cab_prints.png`.

python assets/cad/z7300/cab_prints.py IMAGE.png

Everything is our own drawing, with the words of the real desk: no brand, no logo.
"""

import math
import sys
from dataclasses import replace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.z27500 import cab_dials  # noqa: E402
from assets.cad.z27500.cab_dials import INK, WHITE, Canvas, Dial, Print, draw_kvb, draw_kvb_cap, packed  # noqa: E402
from assets.cad.z7300.cab_frame import *  # noqa: E402, F403
from assets.cad.z7300.cab_frame import (  # noqa: E402
    ACKNOWLEDGE, ALARM, BATTERY, BRAKE_LEVER, CLOCK, DIMMER, DIRECT, EMERGENCY, GAUGES, HORN, INDICATOR_COLUMNS, INDICATOR_ROWS, INDICATORS, KVB, KVB_BUTTONS, KVB_CAP_TOP,
    KVB_ROW, LAMP_KNOB, LAMP_TEST, LEFT, PANELS, RADIO, RIGHT_LAMPS, SANDING, SIGNAL, SPEED, SPEED_WINDOW, STRIPS, TEST, VOLUME, dot,
)  # fmt: skip

IMAGE_SIZE, OVERSAMPLING = cab_dials.IMAGE_SIZE, cab_dials.OVERSAMPLING
YELLOW, BLUE, FACE, PLATE = (226, 190, 44), (104, 182, 214), (18, 19, 20), (206, 190, 120)
DIALS = {"bar_10": Dial(225, 270, 10), "bar_6": Dial(225, 270, 6)}


def draw_gauge(canvas):
    dial, radius = DIALS[canvas.item.text], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, FACE)
    canvas.scale_ring(dial, radius * 0.94, 0.1 if dial.end_value == 6 else 0.2, 0.5, 1, 1, radius * 0.15, radius * 0.66)
    canvas.disc(0, 0, radius * 0.38, BLUE)
    canvas.disc(0, 0, radius * 0.17, FACE)
    canvas.text(0, radius * 0.47, "bar", radius * 0.12, WHITE)
    canvas.box(0, -radius * 0.62, radius * 0.44, radius * 0.14, (176, 178, 174))
    canvas.text(0, -radius * 0.62, "CL 1,6", radius * 0.08, INK)


def draw_clock(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, FACE)
    for index in range(60):
        long = index % 5 == 0
        canvas.line([canvas.polar(33, index * 6), canvas.polar(26 if long else 29.5, index * 6)], WHITE, 1.3 if long else 0.6)
    for text, angle in (("12", 0), ("3", 90), ("6", 180), ("9", 270)):
        canvas.text(*canvas.polar(19.5, angle), text, 5, WHITE)


def draw_speed(canvas):
    """Window of the speed indicator, from 0 to 160 km/h."""
    width, height = SPEED_WINDOW
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (20, 21, 22))
    canvas.box(0, 0, width, height, (12, 13, 14))
    start, step = -width / 2 + 8, (width - 16) / 160
    for value in range(0, 161, 2):
        length = 9 if value % 20 == 0 else 6.5 if value % 10 == 0 else 4
        x = start + value * step
        canvas.line([(x, 3), (x, 3 - length)], WHITE, 0.55)
        if value % 20 == 0:
            canvas.text(x, -10.4, str(value), 4.4, WHITE, bold=0.02)
    canvas.line([(start, 3), (start + 160 * step, 3)], WHITE, 0.5)
    canvas.text(0, -height / 2 - 4.6, "km/h", 5.2, WHITE, bold=0.03)


def draw_strip(canvas):
    """Upright scale on a curved face: its white bar stands for the needle, which is a part of its own."""
    end, unit_, marks = canvas.item.text.split("|")
    width, height = canvas.item.width, canvas.item.height
    canvas.box(0, 0, width, height, FACE)
    low, count = -height / 2 + 9, int(marks)
    for index in range(count + 1):
        y = low + index * (height - 18) / count
        is_long = index % 5 == 0
        canvas.line([(-3, y), (4.5 if is_long else 1.5, y)], WHITE, 0.7 if is_long else 0.45)
        if is_long:
            value = float(end) * index / count
            canvas.text(10.5, y, f"{value:g}".replace(".", ","), 3.6, WHITE)
    canvas.line([(-3, low), (-3, low + height - 18)], WHITE, 0.5)
    canvas.text(11, low + 9, unit_, 5.6, WHITE, bold=0.02)


def draw_battery(canvas):
    """Scale of the battery voltmeter."""
    width, height = canvas.item.width, canvas.item.height
    canvas.box(0, 0, width, height, FACE)
    start, step = -width / 2 + 8, (width - 16) / 100
    for value in range(0, 101, 2):
        canvas.line([(start + value * step, 12), (start + value * step, 5 if value % 10 == 0 else 8)], WHITE, 0.5)
        if value % 20 == 0 and value:
            canvas.text(start + value * step, 0.4, str(value), 4.2, WHITE)
    canvas.text(start + 3, -11, "V", 5, WHITE)


def draw_indicators(canvas):
    """Box of the faults. All are off here: those that the engine lights are parts of their own, laid over the print."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (25, 29, 30))
    names = (("DISJ", "PORTES"), ("URGENCE", "PATIN"), ("VACMA", "SF"))
    for y, row in zip(INDICATOR_ROWS, names):
        for x, name in zip(INDICATOR_COLUMNS, row):
            canvas.box(x, y, 47, 21, (38, 43, 44), (20, 22, 23), 0.8)
            canvas.text(x, y, name, 5, (70, 78, 79))


def draw_small(canvas):
    """Engraved plate: black letters on yellow, as everywhere on this desk."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, PLATE if item.panel in ("table", "fascia") else YELLOW)
    lines = item.text.split("\n")
    pitch = item.height / (len(lines) + 0.35)
    for index, text in enumerate(lines):
        size = min(pitch * 0.6, (item.width - 11) / max(len(text), 1) / 0.86)
        canvas.text(0, ((len(lines) - 1) / 2 - index) * pitch, text, size, INK, bold=0.02)


def draw_names(canvas):
    """Names of both rows of tumblers."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (16, 17, 18))
    upper = ("DISJONCTEUR", "ENCLENCH\nD.J.", "COMPRESSEURS", "REMISE\nEN SERVICE", "PANTO", "CHAUFFAGE", "VITRE\nCHAUFF", "ECLAIRAGE\nVOYAG", "MAINTIEN\nDE SERVICE")
    # One name for two tumblers joined by a bar.
    lower = ("CABINE", "FICHE\nHORAIRE", "PUPITRE", "FANAUX", "PROJECTEURS", "", "CHAUFF\nCABINE", "ANNUL\nALARME VA", "ESSAI\nV.A.")
    canvas.box(0, 0, item.width - 8, item.height - 7, None, WHITE, 0.5)
    canvas.line([(-item.width / 2 + 4, 0), (item.width / 2 - 4, 0)], WHITE, 0.5)
    for y, row in ((9, upper), (-9, lower)):
        for k, name in enumerate(row):
            is_double = name == "PROJECTEURS"
            x = -164 + k * 41
            if k and name:
                canvas.line([(x - 20.5, y - 9), (x - 20.5, y + 9)], WHITE, 0.4)
            lines = name.split("\n")
            for j, text in enumerate(lines):
                canvas.text(x + 20.5 * is_double, y + ((len(lines) - 1) / 2 - j) * 6.4, text, min(4.2, 38 / max(len(text), 1) / 0.9), WHITE, bold=0.02)


def draw_way(canvas):
    """On and off of a row of tumblers."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (16, 17, 18))
    canvas.box(0, 0, item.width - 2, item.height - 2, None, WHITE, 0.4)
    canvas.text(0, 12, "MARCHE", 3.4, WHITE)
    canvas.line([(0, 7), (0, -7)], WHITE, 0.8)
    for end, way in ((8, -1), (-8, 1)):
        canvas.shape([(-2, end + 3 * way), (2, end + 3 * way), (0, end)], WHITE)
    canvas.text(0, -13, "ARRET", 3.4, WHITE)


def draw_sector(canvas):
    """Dial below the wheel: traction to the left, brake to the right."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (26, 26, 27))
    # Its centre is the axis of the wheel, above the plate.
    canvas.centre = canvas.at(0, SECTOR_SHIFT)
    arc = lambda radius, first, last: [canvas.polar(radius, 180 + (last - first) * k / 40 + first) for k in range(41)]
    canvas.line(arc(166, -48, 48), WHITE, 0.7)
    for angle in range(-44, 45, 4):
        canvas.line([canvas.polar(166, 180 + angle), canvas.polar(161 if angle % 20 else 157, 180 + angle)], WHITE, 0.6)
    # Clockwise from the top: to the left of the driver is beyond 180 degrees.
    for text, angle, size in (("PR", 41.5, 4.6), ("+", 34, 6), ("TRACTION", 20, 6.2), ("0", 0, 6.4), ("FREINAGE", -20, 6.2), ("+", -34, 6), ("FR", -41.5, 4.6)):
        canvas.text(*canvas.polar(148, 180 + angle), text, size, WHITE, bold=0.03)
    for text, angle in (("STOP", 30), ("-", 9), ("P", -8), ("STOP", -30)):
        canvas.text(*canvas.polar(138, 180 + angle), text, 4.6, WHITE, bold=0.02)


SECTOR_SHIFT = 127


def draw_radio(canvas):
    """White front of the ground to train radio, with the words of its knobs."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (214, 216, 212))
    for y, text in ((84, "MARCHE"), (48, "TEST\nSIGNAL"), (16, "APPEL\nREGUL."), (-16, "APPEL\nGARE"), (-48, "CANAL"), (-92, "ALERTE")):
        for j, words in enumerate(text.split("\n")):
            canvas.text(-38, y - j * 6, words, 4.2, (80, 84, 84))
    canvas.text(28, -112, "RADIO SOL-TRAIN", 4.6, (80, 84, 84), bold=0.02)


def draw_sheet(canvas):
    """Instructions on the left wall, in words of our own."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (228, 227, 218))
    top = item.height / 2
    canvas.text(0, top - 16, "INCIDENTS EN LIGNE", 8, INK, bold=0.03)
    for index, name in enumerate(("DJ", "PT", "VA", "SF", "KVB", "CG", "FR")):
        y = top - 46 - index * 36
        canvas.box(-item.width / 2 + 20, y, 20, 20, (34, 35, 37))
        canvas.text(-item.width / 2 + 20, y, name, 6, YELLOW, bold=0.03)
        for j in range(4):
            canvas.line([(-item.width / 2 + 38, y + 9 - j * 6), (item.width / 2 - 10 - (24 if j == 3 else 0), y + 9 - j * 6)], (120, 120, 116), 0.9)


def draw_paper(canvas):
    """Yellow sheet of the repairs, on the post between the windscreens."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (226, 202, 92))
    canvas.text(0, item.height / 2 - 10, "FICHE DE REPARATION", 5, INK, bold=0.02)
    for index in range(15):
        y = item.height / 2 - 22 - index * 9
        canvas.line([(-item.width / 2 + 5, y), (item.width / 2 - 5, y)], (150, 128, 50), 0.5)
    for x in (-18, 12):
        canvas.line([(x, item.height / 2 - 22), (x, -item.height / 2 + 8)], (150, 128, 50), 0.5)


def draw_post(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (30, 31, 33))
    canvas.text(0, 0, canvas.item.text, canvas.item.height * 0.5, WHITE, bold=0.03)


def draw_breakers(canvas):
    """Front of the breaker cupboard on the rear wall."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (52, 55, 57))
    for row in range(6):
        for column in range(9):
            x, y = -item.width / 2 + 34 + column * 41, item.height / 2 - 46 - row * 62
            canvas.disc(x, y, 9, (14, 15, 16))
            canvas.disc(x, y, 5, (206, 206, 200) if (row * 5 + column * 3) % 7 else (200, 60, 44))
            canvas.box(x, y - 19, 32, 9, (200, 198, 186))
            canvas.text(x, y - 19, f"D{row * 9 + column + 1:02d}", 4.6, INK)


def small(name, panel, u, v, text, width=46, height=15, angle=0):
    return Print(f"label_{name}", panel, u, v, width, height, 1.5, draw_small, text, angle)


PRINTS = [
    Print("kvb", "main", *KVB, 172, 72, 4, draw_kvb),
    *(Print(f"kvb_{name.lower()}", "main", KVB[0] + x, KVB[1] + KVB_ROW, 14, 14, KVB_CAP_TOP, draw_kvb_cap, name) for name, x in KVB_BUTTONS.items() if name != "FC"),
    Print("indicators", "main", *INDICATORS, 100, 74, 5, draw_indicators),
    *(Print(f"gauge_{name}", "main", u, v, 2 * (r - 10), 2 * (r - 10), 6, draw_gauge, dial, outline="round") for (name, (u, v, r)), dial in zip(GAUGES.items(), ("bar_10", "bar_10", "bar_6"))),
    Print("clock", "main", *CLOCK, 68, 68, 4, draw_clock),
    Print("speed", "main", SPEED[0], SPEED[1] - 4, SPEED_WINDOW[0], SPEED_WINDOW[1] + 18, 5, draw_speed),
    Print("strip_voltage", "main", *STRIPS["voltage"], 34, 104, 5, draw_strip, "2|kV|20"), Print("strip_current", "main", *STRIPS["current"], 34, 104, 5, draw_strip, "1|kA|20"),
    Print("battery", "main", *BATTERY, 92, 40, 5, draw_battery),
    small("volume", "main", VOLUME[0] - 60, VOLUME[1], "V(R)Z SON KVB", 50, 12), small("gauge_main", "main", GAUGES["main"][0], -130, "ROUGE-CP\nBLANC-RE", 50, 16), small("gauge_pipe", "main", GAUGES["pipe"][0], -98, "CONDUITE\nGENERALE", 46, 15),
    small("gauge_cylinder", "main", GAUGES["cylinder"][0] + 14, -74, "CYLINDRES\nDE FREIN", 46, 15), small("voltage", "main", STRIPS["voltage"][0], -14, "VL\nTENS. LIGNE", 50, 16), small("current", "main", STRIPS["current"][0] + 2, -14, "A\nCOURANT MOT", 50, 16),
    small("battery", "main", BATTERY[0], -122, "V-BA\nBATTERIE", 50, 16), small("signal", "main", SIGNAL[0], 38, "LS(SF)\nSIGNAL", 46, 15),
    small("overcharge", "left", LEFT["overcharge"][0] + 10, 222, "BP(SUR)F\nSURCHARGE", 50, 15), small("neutral_lamp", "left", LEFT["neutral_lamp"][0], 222, "LS(N)\nNEUTRE", 52, 16),
    small("isolate", "left", LEFT["isolate"][0], 140, "ZO-FI", 52, 13), small("neutral_1", "left", LEFT["neutral"][0], 226, "ZENIF\nNEUTRE", 48, 16), small("neutral_2", "left", LEFT["neutral"][0], 146, "NORMAL", 48, 12),
    replace(small("lamp_test", "doors", 0, LAMP_TEST + 33, "LAMPES", 48, 12), lift=-4.5), small("doors", "doors", 0, 30, "OUVERT. PORTES G  -  ANNULATION  -  OUVERT. PORTES D", 210, 15),
    Print("radio", "right", *RADIO, 132, 246, 4, draw_radio),
    small("wipers", "right", RIGHT_LAMPS["wipers"][0], 78, "RHP-EG\nESSUIE-GLACE", 56, 16), small("heater", "right", RIGHT_LAMPS["heater"][0], 70, "RHP-CH\nCHAUFFAGE", 52, 16),
    small("emergency", "table", EMERGENCY[0] + 8, EMERGENCY[1] - 52, "BP(URG)", 46, 12, 24), small("brake", "table", BRAKE_LEVER[0] - 62, BRAKE_LEVER[1] - 2, "ROBINET\nPBA2SH", 58, 24, 8), small("release", "table", BRAKE_LEVER[0] + 8, BRAKE_LEVER[1] + 46, "DESSERRAGE", 56, 12), small("apply", "table", BRAKE_LEVER[0] - 6, BRAKE_LEVER[1] - 46, "SERRAGE", 52, 12),
    small("direct", "table", DIRECT[0] - 2, DIRECT[1] - 68, "FREIN DIRECT", 62, 13, 6), small("dimmer", "table", DIMMER[0] - 6, DIMMER[1] - 44, "RHP-LP PUPITRE", 64, 12),
    small("acknowledge", "table", ACKNOWLEDGE[0], ACKNOWLEDGE[1] - 36, "BP2(AC)SF", 62, 13), small("test", "table", TEST[0] + 14, TEST[1] - 30, "LT(AL)\nALERTE", 44, 15), small("alarm", "table", ALARM[0], ALARM[1] - 30, "Z(AL)\nALERTE", 44, 15),
    small("lamp_knob", "table", LAMP_KNOB[0], LAMP_KNOB[1] - 42, "RHP-LP\nECLAIRAGE", 56, 16), small("horn", "table", HORN[0], HORN[1] - 72, "VE(AVER)  COMM. AVERTISSEURS", 104, 13, -6),
    small("sand", "fascia", -SANDING, 46, "BP-SA\nSABLAGE", 50, 20), small("sand_off", "fascia", SANDING, 46, "BP(A)SA\nANNUL. SABL", 54, 20),
    Print("names", "switches", -18, 0, 376, 42, 4.2, draw_names), Print("way_up", "switches", 186, 56, 24, 38, 4.2, draw_way), Print("way_down", "switches", 186, -56, 24, 38, 4.2, draw_way),
    Print("sector", "console", 0, -SECTOR_SHIFT, 250, 94, 4, draw_sector),
    Print("paper", "post", -6, 40, 92, 168, 1.4, draw_paper, angle=2),
    Print("instructions", "left_wall", 190, -20, 190, 300, 1.4, draw_sheet),
    Print("number", "bulkhead", 0, 3402, 190, 52, 1.5, draw_post, "Z 7368"),
    Print("breakers", "bulkhead", -830, 2420, 400, 400, 152, draw_breakers),
]  # fmt: skip
# Pixels per millimetre: 16 for the small plates, read from close by. The rest shares what the image has left.
SCALES = {
    "kvb": 9.1, "gauge": 8.8, "clock": 8.3, "speed": 10.4, "strip": 9, "battery": 9, "names": 8.6, "way": 6.5, "label": 16, "label_doors": 13, "label_horn": 13,
    "indicators": 5, "radio": 5, "sector": 4.8, "paper": 2.9, "instructions": 2, "number": 2.5, "breakers": 1.3,
}  # fmt: skip
PRINTS = [replace(item, scale=SCALES.get(item.name) or SCALES[item.name.split("_")[0]]) for item in PRINTS]
PLACES = packed(PRINTS)


def texture_coordinates(node, position, centre, normal):
    """For assets/blender/optimize.py. Positions in the axes of the car, in millimetres."""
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
